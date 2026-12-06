//! Focused unit and in-process integration tests for `lrs-vm preview`.

use std::io::Read as _;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::shellescape::ShellEscapeMode;

use super::cli_preview::{
    DEFAULT_PREVIEW_DPI, ParsedCliAction, PreviewConfig, PreviewMode, PreviewRunError,
    PreviewRunner, encode_rgba_as_rgb_png, parse_preview_args, plan_initial_checkpoints,
    summarize_tex_error, validate_output_path, write_file_atomic,
};
use super::preview_raster::{PreviewRasterLimits, PreviewRasterRequest, parse_p6_to_rgba};
use super::preview_tests::{
    ARTICLE_SOURCE, EDITED_MARKERS, ORIGINAL_MARKER, PDFTOPPM, build_article_template,
    require_format, run_clean_oracle,
};
use super::snapshot::ShippedPageTarget;
use super::snapshot_tests::{copy_tree_preserving, scratch};

const PROTOTYPE_WORKER_PATH: &str = "/var/tmp/lrs-warm-poppler-worker-2026-12-05/lrs-poppler-worker";

fn resolve_worker_binary() -> Option<PathBuf> {
    if let Some(path) = std::env::var_os("LRS_POPPLER_WORKER") {
        let path = PathBuf::from(path);
        return path.is_file().then_some(path);
    }
    let proto = PathBuf::from(PROTOTYPE_WORKER_PATH);
    proto.is_file().then_some(proto)
}

fn s(items: &[&str]) -> Vec<String> {
    items.iter().map(|item| (*item).to_string()).collect()
}

/// Minimal test PNG decoder verifying signature, CRCs, IHDR, zlib IDAT, IEND.
fn decode_rgb_png(bytes: &[u8]) -> (u32, u32, Vec<u8>) {
    assert!(bytes.len() >= 8, "PNG shorter than signature");
    assert_eq!(
        &bytes[..8],
        &[137, 80, 78, 71, 13, 10, 26, 10],
        "invalid PNG signature"
    );
    let mut pos = 8usize;
    let mut width = 0u32;
    let mut height = 0u32;
    let mut saw_ihdr = false;
    let mut saw_iend = false;
    let mut idat = Vec::new();

    while pos < bytes.len() {
        assert!(pos + 12 <= bytes.len(), "truncated PNG chunk header");
        let len = u32::from_be_bytes([
            bytes[pos],
            bytes[pos + 1],
            bytes[pos + 2],
            bytes[pos + 3],
        ]) as usize;
        let kind = &bytes[pos + 4..pos + 8];
        pos += 8;
        assert!(pos + len + 4 <= bytes.len(), "truncated PNG chunk body");
        let body = &bytes[pos..pos + len];
        let stored_crc = u32::from_be_bytes([
            bytes[pos + len],
            bytes[pos + len + 1],
            bytes[pos + len + 2],
            bytes[pos + len + 3],
        ]);
        let mut crc = flate2::Crc::new();
        crc.update(kind);
        crc.update(body);
        assert_eq!(crc.sum(), stored_crc, "PNG CRC mismatch on chunk {kind:?}");
        pos += len + 4;

        match kind {
            b"IHDR" => {
                assert!(!saw_ihdr && len == 13);
                saw_ihdr = true;
                width = u32::from_be_bytes([body[0], body[1], body[2], body[3]]);
                height = u32::from_be_bytes([body[4], body[5], body[6], body[7]]);
                assert_eq!(body[8], 8, "expected 8-bit depth");
                assert_eq!(body[9], 2, "expected RGB color type 2");
                assert_eq!(body[10], 0);
                assert_eq!(body[11], 0);
                assert_eq!(body[12], 0);
            }
            b"IDAT" => idat.extend_from_slice(body),
            b"IEND" => {
                assert_eq!(len, 0);
                saw_iend = true;
                break;
            }
            _ => {}
        }
    }
    assert!(saw_ihdr && saw_iend, "missing IHDR or IEND");

    let mut raw = Vec::new();
    flate2::read::ZlibDecoder::new(idat.as_slice())
        .read_to_end(&mut raw)
        .expect("inflate IDAT");
    let stride = 1 + (width as usize) * 3;
    assert_eq!(raw.len(), stride * (height as usize));
    let mut rgb = Vec::with_capacity((width as usize) * (height as usize) * 3);
    for row in raw.chunks_exact(stride) {
        assert_eq!(row[0], 0, "expected filter type 0");
        rgb.extend_from_slice(&row[1..]);
    }
    (width, height, rgb)
}

fn oracle_full_page_rgb(pdf_bytes: &[u8], page: usize, dpi: u32, tmp_pdf: &Path) -> (u32, u32, Vec<u8>) {
    std::fs::write(tmp_pdf, pdf_bytes).expect("write oracle pdf");
    let page_str = page.to_string();
    let dpi_str = dpi.to_string();
    let output = Command::new(PDFTOPPM)
        .args(["-r", &dpi_str, "-f", &page_str, "-l", &page_str, "-singlefile"])
        .arg(tmp_pdf)
        .output()
        .expect("pdftoppm oracle");
    assert!(
        output.status.success(),
        "pdftoppm failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let parsed = parse_p6_to_rgba(
        &output.stdout,
        PreviewRasterRequest::full_page(dpi),
        PreviewRasterLimits::default(),
    )
    .expect("parse oracle P6");
    let mut rgb = Vec::with_capacity((parsed.width as usize) * (parsed.height as usize) * 3);
    for px in parsed.rgba.chunks_exact(4) {
        rgb.extend_from_slice(&px[..3]);
    }
    (parsed.width, parsed.height, rgb)
}

fn assert_png_matches_oracle(
    png_path: &Path,
    oracle: &(u32, u32, Vec<u8>),
    using_warm_worker: bool,
    label: &str,
) {
    let png_bytes = std::fs::read(png_path).expect("read published PNG");
    let (w, h, rgb) = decode_rgb_png(&png_bytes);
    let (ow, oh, ref orgb) = *oracle;
    if using_warm_worker {
        assert!(
            w.abs_diff(ow) <= 1 && h.abs_diff(oh) <= 1,
            "{label}: warm worker dims {w}x{h} differ by >1px from oracle {ow}x{oh}"
        );
    } else {
        assert_eq!((w, h), (ow, oh), "{label}: single-shot dims mismatch");
    }
    let min_w = w.min(ow) as usize;
    let min_h = h.min(oh) as usize;
    let mut diff_px = 0usize;
    for y in 0..min_h {
        let row_a = &rgb[y * (w as usize) * 3..y * (w as usize) * 3 + min_w * 3];
        let row_b = &orgb[y * (ow as usize) * 3..y * (ow as usize) * 3 + min_w * 3];
        if row_a != row_b {
            for (pa, pb) in row_a.chunks_exact(3).zip(row_b.chunks_exact(3)) {
                if pa != pb {
                    diff_px += 1;
                }
            }
        }
    }
    assert_eq!(diff_px, 0, "{label}: {diff_px} differing RGB pixels vs oracle");
}

#[test]
fn cli_preview_arg_parsing_and_shell_escape_policy() {
    assert_eq!(parse_preview_args(&s(&["--help"])), Ok(ParsedCliAction::Help));
    assert_eq!(parse_preview_args(&s(&["-h"])), Ok(ParsedCliAction::Help));

    let parsed = match parse_preview_args(&s(&[
        "--watch",
        "--fmt",
        "/tmp/pdflatex.lfmt",
        "--page",
        "2",
        "--dpi=120",
        "-o",
        "/tmp/out.png",
        "--worker=/tmp/worker",
        "--jobname=paper",
        "--progname",
        "pdflatex",
        "--no-shell-escape",
        "main.tex",
    ]))
    .expect("valid args")
    {
        ParsedCliAction::Run(opts) => opts,
        ParsedCliAction::Help => panic!("unexpected help"),
    };
    assert!(parsed.watch);
    assert_eq!(parsed.format, "/tmp/pdflatex.lfmt");
    assert_eq!(parsed.page.get(), 2);
    assert_eq!(parsed.dpi, 120);
    assert_eq!(parsed.output, Some(PathBuf::from("/tmp/out.png")));
    assert_eq!(parsed.worker, Some(PathBuf::from("/tmp/worker")));
    assert_eq!(parsed.job_name.as_deref(), Some("paper"));
    assert_eq!(parsed.progname, "pdflatex");
    assert_eq!(parsed.shell_escape.mode(), ShellEscapeMode::Disabled);
    assert_eq!(parsed.source, "main.tex");

    // Defaults
    let defaults = match parse_preview_args(&s(&["-fmt=/tmp/pdflatex.lfmt", "doc.tex"]))
        .expect("default args")
    {
        ParsedCliAction::Run(opts) => opts,
        ParsedCliAction::Help => panic!("unexpected help"),
    };
    assert!(!defaults.watch);
    assert_eq!(defaults.page.get(), 1);
    assert_eq!(defaults.dpi, DEFAULT_PREVIEW_DPI);
    assert_eq!(defaults.shell_escape.mode(), ShellEscapeMode::Restricted);

    // Rejections (no shell-escape widening, unknown flags, invalid bounds)
    assert!(parse_preview_args(&s(&["--fmt", "a.lfmt", "--shell-escape", "main.tex"])).is_err());
    assert!(parse_preview_args(&s(&["--fmt", "a.lfmt", "-shell-escape", "main.tex"])).is_err());
    assert!(parse_preview_args(&s(&["--fmt", "a.lfmt", "--page", "0", "main.tex"])).is_err());
    assert!(parse_preview_args(&s(&["--fmt", "a.lfmt", "--page", "-3", "main.tex"])).is_err());
    assert!(parse_preview_args(&s(&["--fmt", "a.lfmt", "--dpi", "0", "main.tex"])).is_err());
    assert!(parse_preview_args(&s(&["--fmt", "a.lfmt", "--dpi", "601", "main.tex"])).is_err());
    assert!(parse_preview_args(&s(&["--fmt", "a.lfmt", "--unknown", "main.tex"])).is_err());
    assert!(parse_preview_args(&s(&["main.tex"])).is_err());
    assert!(parse_preview_args(&s(&["--fmt", "a.lfmt"])).is_err());
    assert!(parse_preview_args(&s(&["--fmt", "a.lfmt", "a.tex", "b.tex"])).is_err());
    assert!(parse_preview_args(&s(&["--fmt", "a.lfmt", "&pdflatex"])).is_err());
}

#[test]
fn cli_preview_output_validation_and_atomic_write() {
    let root = scratch("cli-preview-output-validation");
    let doc_dir = root.join("doc");
    let out_dir = root.join("out");
    std::fs::create_dir_all(&doc_dir).expect("doc dir");
    std::fs::create_dir_all(&out_dir).expect("out dir");
    let doc_canon = std::fs::canonicalize(&doc_dir).expect("canon doc");

    // Output inside document directory must be refused.
    let inside = doc_canon.join("preview.png");
    let err = validate_output_path(&inside, &doc_canon).unwrap_err();
    assert!(
        err.contains("outside the document directory"),
        "unexpected error: {err}"
    );

    // Output outside document directory succeeds.
    let outside = out_dir.join("preview.png");
    let validated = validate_output_path(&outside, &doc_canon).expect("valid outside output");

    // Atomic write publishes bytes cleanly and leaves no sibling temp files.
    write_file_atomic(&validated, b"first-image").expect("atomic write 1");
    assert_eq!(std::fs::read(&validated).unwrap(), b"first-image");
    write_file_atomic(&validated, b"second-image").expect("atomic write 2");
    assert_eq!(std::fs::read(&validated).unwrap(), b"second-image");
    let entries: Vec<_> = std::fs::read_dir(&out_dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(entries, vec!["preview.png".to_string()]);

    // Symlink target is refused and does not overwrite its target.
    #[cfg(unix)]
    {
        let target = out_dir.join("real.png");
        std::fs::write(&target, b"keep-me").unwrap();
        let link = out_dir.join("link.png");
        std::os::unix::fs::symlink(&target, &link).unwrap();
        assert!(validate_output_path(&link, &doc_canon).is_err());
        assert!(write_file_atomic(&link, b"bad").is_err());
        assert_eq!(std::fs::read(&target).unwrap(), b"keep-me");
    }

    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn cli_preview_png_encoder_roundtrip_and_helpers() {
    // 3x2 RGBA synthetic image
    let rgba: Vec<u8> = vec![
        255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, // row 0
        10, 20, 30, 255, 40, 50, 60, 255, 250, 251, 252, 255, // row 1
    ];
    let png = encode_rgba_as_rgb_png(3, 2, &rgba).expect("encode PNG");
    let (w, h, rgb) = decode_rgb_png(&png);
    assert_eq!((w, h), (3, 2));
    assert_eq!(
        rgb,
        vec![255, 0, 0, 0, 255, 0, 0, 0, 255, 10, 20, 30, 40, 50, 60, 250, 251, 252]
    );
    assert!(encode_rgba_as_rgb_png(0, 2, &[]).is_err());
    assert!(encode_rgba_as_rgb_png(2, 2, &[0u8; 8]).is_err());

    // Error summarizer extracts TeX `! ` and `l.<N>` cleanly.
    let term = b"This is pdfTeX\n! Undefined control sequence.\n<recently read> \\bogus\nl.14 \\bogus{} text\n";
    let summary = summarize_tex_error(Some(term));
    assert!(summary.contains("! Undefined control sequence."));
    assert!(summary.contains("l.14 \\bogus{} text"));

    // Checkpoint planner stays bounded (<= 4 page checkpoints) and includes page-1 and page.
    let p1: Vec<i32> = plan_initial_checkpoints(ShippedPageTarget::new(1).unwrap())
        .into_iter()
        .map(ShippedPageTarget::get)
        .collect();
    assert_eq!(p1, vec![1]);

    let p2: Vec<i32> = plan_initial_checkpoints(ShippedPageTarget::new(2).unwrap())
        .into_iter()
        .map(ShippedPageTarget::get)
        .collect();
    assert_eq!(p2, vec![1, 2]);

    let p27: Vec<i32> = plan_initial_checkpoints(ShippedPageTarget::new(27).unwrap())
        .into_iter()
        .map(ShippedPageTarget::get)
        .collect();
    assert_eq!(p27, vec![9, 18, 26, 27]);
}

#[cfg(target_os = "linux")]
#[test]
fn cli_preview_runner_warm_edits_refresh_rebuild_errors_and_oracle_pixels() {
    let Some(format) = require_format() else {
        return;
    };
    assert!(Path::new(PDFTOPPM).is_file(), "pdftoppm missing at {PDFTOPPM}");

    let root = scratch("cli-preview-runner-e2e");
    let template = build_article_template(&format, &root);
    let doc_dir = root.join("doc");
    let out_dir = root.join("out");
    std::fs::create_dir_all(&out_dir).expect("out dir");
    copy_tree_preserving(&template, &doc_dir);

    // Add an included local dependency on page 2 so dependency edits visibly change the preview.
    std::fs::write(doc_dir.join("snippet.tex"), "Initial snippet.").expect("write snippet");
    let base_source = ARTICLE_SOURCE.replace(
        "Ref \\ref{sec:one}.",
        "Ref \\ref{sec:one}. \\input{snippet}",
    );
    std::fs::write(doc_dir.join("main.tex"), &base_source).expect("write base main.tex");

    let output_png = out_dir.join("page2.png");
    let worker_bin = resolve_worker_binary();
    let using_warm_worker = worker_bin.is_some();

    let mut raw_args = vec![
        "--watch".to_string(),
        "--fmt".to_string(),
        format.display().to_string(),
        "--page".to_string(),
        "2".to_string(),
        "--dpi".to_string(),
        "120".to_string(),
        "--output".to_string(),
        output_png.display().to_string(),
    ];
    if let Some(worker) = &worker_bin {
        raw_args.push("--worker".to_string());
        raw_args.push(worker.display().to_string());
    }
    raw_args.push("main.tex".to_string());

    let opts = match parse_preview_args(&raw_args).expect("parse opts") {
        ParsedCliAction::Run(opts) => opts,
        ParsedCliAction::Help => panic!("unexpected help"),
    };
    let config = PreviewConfig::resolve(opts, &doc_dir).expect("resolve config");
    let mut runner = PreviewRunner::new(config).expect("create runner");
    let initial_worker_pid = runner.worker_pid();

    // 0. Initial fresh build -> PNG matches clean oracle.
    let r0 = runner.render_revision().expect("initial fresh render");
    assert_eq!(r0.mode, PreviewMode::Fresh);
    assert_eq!(r0.page, 2);
    assert!(r0.wrote_output);
    assert_eq!(runner.pool_len(), 3, "expected [EndPreamble, p1, p2]");
    let oracle_0 = run_clean_oracle(&format, &doc_dir, &root, "o0");
    let oracle_0_rgb = oracle_full_page_rgb(&oracle_0.pdf_bytes, 2, 120, &root.join("o0.pdf"));
    assert_png_matches_oracle(&output_png, &oracle_0_rgb, using_warm_worker, "initial");
    let png_0_bytes = std::fs::read(&output_png).expect("read png 0");

    // 1. Body edit on viewed page 2 -> fast retained path from page-1 checkpoint.
    let edit_p2 = base_source.replace(ORIGINAL_MARKER, EDITED_MARKERS[0]);
    std::fs::write(doc_dir.join("main.tex"), &edit_p2).expect("write p2 edit");
    let r1 = runner.render_revision().expect("page-2 fast edit");
    assert_eq!(r1.mode, PreviewMode::Fast);
    assert_eq!(r1.checkpoint_pages, Some(1));
    assert!(!r1.raster_cache_hit);
    assert!(r1.wrote_output);
    let oracle_1 = run_clean_oracle(&format, &doc_dir, &root, "o1");
    let oracle_1_rgb = oracle_full_page_rgb(&oracle_1.pdf_bytes, 2, 120, &root.join("o1.pdf"));
    assert_png_matches_oracle(&output_png, &oracle_1_rgb, using_warm_worker, "p2 fast edit");
    let png_1_bytes = std::fs::read(&output_png).expect("read png 1");
    assert_ne!(png_1_bytes, png_0_bytes, "page-2 edit must change PNG pixels");

    // 2. Off-page edit on page 3 (starting from base_source so p2 checkpoint matches) ->
    //    first write back base_source? No, let's test an early edit on page 1 FIRST so
    //    refresh promotes [EndPreamble, p1, p2] to generation 1, then test off-page!
    let edit_p1 = edit_p2.replace("Page one text A B a.", "Page one EARLY text A B a.");
    std::fs::write(doc_dir.join("main.tex"), &edit_p1).expect("write p1 edit");
    let r2 = runner.render_revision().expect("page-1 refresh edit");
    assert_eq!(r2.mode, PreviewMode::FastRefresh);
    assert_eq!(r2.checkpoint_pages, Some(0));
    assert_eq!(r2.pool_generation, Some(1));
    assert_eq!(runner.pool_generation(), Some(1));
    let oracle_2 = run_clean_oracle(&format, &doc_dir, &root, "o2");
    let oracle_2_rgb = oracle_full_page_rgb(&oracle_2.pdf_bytes, 2, 120, &root.join("o2.pdf"));
    assert_png_matches_oracle(&output_png, &oracle_2_rgb, using_warm_worker, "p1 refresh");

    // 3. Off-page edit on page 3 after generation-1 refresh -> exact-target + raster cache hit!
    let reqs_before_offpage = runner.worker_requests_sent();
    let edit_p3 = edit_p1.replace(
        "Page three text. No preview.",
        "Page three OFF-PAGE edited text.",
    );
    std::fs::write(doc_dir.join("main.tex"), &edit_p3).expect("write p3 edit");
    let r3 = runner.render_revision().expect("page-3 off-page edit");
    assert_eq!(r3.mode, PreviewMode::FastExact);
    assert_eq!(r3.checkpoint_pages, Some(2));
    assert!(r3.raster_cache_hit, "off-page edit must hit raster cache");
    assert!(!r3.wrote_output, "identical cached frame skips redundant disk write");
    assert_eq!(
        runner.worker_requests_sent(),
        reqs_before_offpage,
        "cache hit must not dispatch a warm worker request"
    );
    let oracle_3 = run_clean_oracle(&format, &doc_dir, &root, "o3");
    let oracle_3_rgb = oracle_full_page_rgb(&oracle_3.pdf_bytes, 2, 120, &root.join("o3.pdf"));
    assert_png_matches_oracle(&output_png, &oracle_3_rgb, using_warm_worker, "p3 exact-target");

    // 4. Page-2 edit after generation-1 refresh -> hits refreshed p1 checkpoint at gen 1!
    let edit_p2_gen1 = edit_p3.replace(EDITED_MARKERS[0], EDITED_MARKERS[1]);
    std::fs::write(doc_dir.join("main.tex"), &edit_p2_gen1).expect("write p2 gen1 edit");
    let r4 = runner.render_revision().expect("page-2 edit on gen 1");
    assert_eq!(r4.mode, PreviewMode::Fast);
    assert_eq!(r4.checkpoint_pages, Some(1));
    assert_eq!(r4.pool_generation, Some(1));
    let oracle_4 = run_clean_oracle(&format, &doc_dir, &root, "o4");
    let oracle_4_rgb = oracle_full_page_rgb(&oracle_4.pdf_bytes, 2, 120, &root.join("o4.pdf"));
    assert_png_matches_oracle(&output_png, &oracle_4_rgb, using_warm_worker, "p2 gen1");

    // 5. Preamble edit -> guarded fresh rebuild (`prefix-changed`), same warm worker PID.
    let edit_preamble = edit_p2_gen1.replace(
        "\\pdfglyphtounicode{a}{0061}",
        "\\pdfglyphtounicode{a}{0062}",
    );
    std::fs::write(doc_dir.join("main.tex"), &edit_preamble).expect("write preamble edit");
    let r5 = runner.render_revision().expect("preamble rebuild");
    assert_eq!(r5.mode, PreviewMode::Rebuild);
    assert_eq!(r5.rebuild_reason, Some("prefix-changed"));
    assert_eq!(
        runner.worker_pid(),
        initial_worker_pid,
        "warm worker must stay alive across guarded fresh rebuilds"
    );
    let oracle_5 = run_clean_oracle(&format, &doc_dir, &root, "o5");
    let oracle_5_rgb = oracle_full_page_rgb(&oracle_5.pdf_bytes, 2, 120, &root.join("o5.pdf"));
    assert_png_matches_oracle(&output_png, &oracle_5_rgb, using_warm_worker, "preamble rebuild");

    // 6. External dependency edit (`snippet.tex`) -> guarded fresh rebuild (`dependency-changed`).
    let png_before_dep = std::fs::read(&output_png).expect("read png before dep edit");
    std::fs::write(doc_dir.join("snippet.tex"), "Updated snippet text.")
        .expect("update snippet");
    let r6 = runner.render_revision().expect("dependency rebuild");
    assert_eq!(r6.mode, PreviewMode::Rebuild);
    assert_eq!(r6.rebuild_reason, Some("dependency-changed"));
    assert_eq!(runner.worker_pid(), initial_worker_pid);
    let oracle_6 = run_clean_oracle(&format, &doc_dir, &root, "o6");
    let oracle_6_rgb = oracle_full_page_rgb(&oracle_6.pdf_bytes, 2, 120, &root.join("o6.pdf"));
    assert_png_matches_oracle(&output_png, &oracle_6_rgb, using_warm_worker, "dep rebuild");
    let png_before_error = std::fs::read(&output_png).expect("read png before error");
    assert_ne!(
        png_before_error, png_before_dep,
        "dependency edit on page 2 must visibly update published PNG"
    );

    // 7. TeX error on page 2 -> simple diagnostic, prior PNG preserved byte-for-byte.
    let broken_tex = edit_preamble.replace(EDITED_MARKERS[1], "\\undefinedpreviewmacro{}");
    std::fs::write(doc_dir.join("main.tex"), &broken_tex).expect("write broken tex");
    match runner.render_revision() {
        Err(PreviewRunError::TexError(msg)) => {
            assert!(
                msg.contains("Undefined control sequence"),
                "expected simple TeX error summary, got: {msg}"
            );
        }
        other => panic!("expected TexError, got {other:?}"),
    }
    assert_eq!(
        std::fs::read(&output_png).expect("read png after error"),
        png_before_error,
        "prior PNG must be preserved byte-for-byte on TeX error"
    );

    // 8. Document shrinks to 1 page (< requested page 2) -> clear error, prior PNG preserved.
    let short_doc = edit_preamble
        .split("\\newpage")
        .next()
        .expect("page 1")
        .to_string()
        + "\n\\end{document}\n";
    std::fs::write(doc_dir.join("main.tex"), short_doc).expect("write short doc");
    match runner.render_revision() {
        Err(PreviewRunError::DocumentEndedBeforeTarget {
            requested_page: 2,
            actual_pages: 1,
            ..
        }) => {}
        other => panic!("expected DocumentEndedBeforeTarget(2, 1), got {other:?}"),
    }
    assert_eq!(
        std::fs::read(&output_png).expect("read png after short doc"),
        png_before_error,
        "prior PNG must be preserved when document ends before target page"
    );

    // 9. Recovery edit -> hits preserved warm page-1 checkpoint and matches oracle bit-for-bit.
    let recovered = edit_preamble.replace(EDITED_MARKERS[1], EDITED_MARKERS[2]);
    std::fs::write(doc_dir.join("main.tex"), &recovered).expect("write recovered tex");
    let r9 = runner.render_revision().expect("recovery render");
    assert_eq!(r9.mode, PreviewMode::Fast);
    assert_eq!(r9.checkpoint_pages, Some(1));
    let oracle_9 = run_clean_oracle(&format, &doc_dir, &root, "o9");
    let oracle_9_rgb = oracle_full_page_rgb(&oracle_9.pdf_bytes, 2, 120, &root.join("o9.pdf"));
    assert_png_matches_oracle(&output_png, &oracle_9_rgb, using_warm_worker, "recovery");
    assert_ne!(
        std::fs::read(&output_png).expect("read recovered png"),
        png_before_error,
        "recovery edit must publish new pixels, never stale image"
    );

    // 10. Clean worker teardown.
    assert_eq!(runner.worker_pid(), initial_worker_pid);
    runner.shutdown().expect("clean worker shutdown");

    let _ = std::fs::remove_dir_all(&root);
}
