//! Focused unit and in-process integration tests for `pdflatex-rs preview`.

use std::io::Read as _;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::shellescape::ShellEscapeMode;

use super::cli_preview::{
    AttemptWatchFacts, BaselineChangeCheck, DEFAULT_PREVIEW_DPI, DiskWatchSnapshot,
    ObservedInputFact, ObservedStat, ParsedCliAction, PngDeflateCache, PreviewConfig, PreviewMode,
    PreviewRunError, PreviewRunner, WatchBaseline, WatchLoopState, WatchStepOutcome,
    encode_preview_raster_as_png, encode_rgba_as_rgb_png, parse_preview_args,
    plan_initial_checkpoints, summarize_tex_error, validate_job_name, validate_output_path,
    write_file_atomic,
};
#[cfg(target_os = "linux")]
use super::cli_preview::WatchEventState;
use super::preview_raster::{
    PreviewCompactPixels, PreviewRasterLimits, PreviewRasterRegion, PreviewRasterRequest,
    PreviewRasterResult, parse_p6_to_rgba,
};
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
    let mut color_type = 0u8;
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
                color_type = body[9];
                assert!(
                    color_type == 0 || color_type == 2,
                    "expected Grayscale (0) or RGB (2) color type, got {color_type}"
                );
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
    let channels = if color_type == 0 { 1usize } else { 3usize };
    let stride = 1 + (width as usize) * channels;
    assert_eq!(raw.len(), stride * (height as usize));
    let mut rgb = Vec::with_capacity((width as usize) * (height as usize) * 3);
    for row in raw.chunks_exact(stride) {
        assert_eq!(row[0], 0, "expected filter type 0");
        if color_type == 0 {
            for &g in &row[1..] {
                rgb.extend_from_slice(&[g, g, g]);
            }
        } else {
            rgb.extend_from_slice(&row[1..]);
        }
    }
    (width, height, rgb)
}

fn oracle_full_page_rgb(
    pdf_bytes: &[u8],
    page: usize,
    dpi: u32,
    tmp_pdf: &Path,
) -> (u32, u32, Vec<u8>) {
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

fn make_watch_runner(
    format: &Path,
    doc_dir: &Path,
    output_png: &Path,
    page: i32,
    dpi: u32,
    worker_bin: Option<&Path>,
) -> PreviewRunner {
    let mut raw_args = vec![
        "--watch".to_string(),
        "--fmt".to_string(),
        format.display().to_string(),
        "--page".to_string(),
        page.to_string(),
        "--dpi".to_string(),
        dpi.to_string(),
        "--output".to_string(),
        output_png.display().to_string(),
    ];
    if let Some(worker) = worker_bin {
        raw_args.push("--worker".to_string());
        raw_args.push(worker.display().to_string());
    }
    raw_args.push("main.tex".to_string());

    let opts = match parse_preview_args(&raw_args).expect("parse opts") {
        ParsedCliAction::Run(opts) => opts,
        ParsedCliAction::Help => panic!("unexpected help"),
    };
    let config = PreviewConfig::resolve(opts, doc_dir).expect("resolve config");
    PreviewRunner::new(config).expect("create runner")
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
fn cli_preview_jobname_validation_rejects_traversal_and_separators() {
    for valid in ["paper", "main-2026_v1", "doc.v2", "a"] {
        assert!(
            validate_job_name(valid).is_ok(),
            "expected valid jobname {valid:?}"
        );
    }

    let invalid_cases = [
        "",
        ".",
        "..",
        "../escape",
        "sub/job",
        "sub\\job",
        "/abs",
        "\\abs",
        "./job",
        "job/",
        "job\\",
        "a/../b",
        "job\0nul",
        "job\nnl",
        "job\rtab",
    ];
    for bad in invalid_cases {
        assert!(
            validate_job_name(bad).is_err(),
            "expected invalid jobname {bad:?} to be rejected"
        );
        assert!(
            parse_preview_args(&s(&["--fmt", "a.lfmt", "--jobname", bad, "main.tex"])).is_err(),
            "parse_preview_args must reject --jobname {bad:?}"
        );
        assert!(
            parse_preview_args(&s(&[
                "--fmt",
                "a.lfmt",
                &format!("-jobname={bad}"),
                "main.tex",
            ]))
            .is_err(),
            "parse_preview_args must reject -jobname={bad:?}"
        );
    }

    // Even if constructed directly, PreviewConfig::resolve rejects bad jobnames
    // before touching any format/output/aux paths.
    let root = scratch("cli-preview-jobname-resolve");
    let doc_dir = root.join("doc");
    std::fs::create_dir_all(&doc_dir).unwrap();
    let opts = match parse_preview_args(&s(&["--fmt", "missing.lfmt", "main.tex"])).unwrap() {
        ParsedCliAction::Run(mut opts) => {
            opts.job_name = Some("../escape".to_string());
            opts
        }
        ParsedCliAction::Help => unreachable!(),
    };
    let err = PreviewConfig::resolve(opts, &doc_dir).unwrap_err();
    assert!(
        err.contains("jobname"),
        "expected jobname rejection before path resolution, got: {err}"
    );
    let _ = std::fs::remove_dir_all(&root);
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

    // Grayscale preview page encodes losslessly as standard color_type=0 (compact)
    // and decodes to exact RGB triples; introducing a single non-gray pixel anywhere
    // (including off the sampled probe rows) switches cleanly to color_type=2 RGB.
    let (gw, gh) = (65u32, 35u32);
    let mut gray_rgba = vec![255u8; (gw * gh * 4) as usize];
    for y in 0..gh {
        for x in 0..gw {
            if (x + y * 3) % 11 == 0 {
                let g = ((x * 7 + y * 13) & 0xFF) as u8;
                let idx = ((y * gw + x) * 4) as usize;
                gray_rgba[idx] = g;
                gray_rgba[idx + 1] = g;
                gray_rgba[idx + 2] = g;
                gray_rgba[idx + 3] = 255;
            }
        }
    }
    let gray_png = encode_rgba_as_rgb_png(gw, gh, &gray_rgba).expect("encode grayscale PNG");
    let parsed_gray =
        crate::pdf::image::parse_image(&gray_png, Some(crate::pdf::PdfImageKind::Png))
            .expect("valid grayscale PNG");
    assert_eq!(parsed_gray.png.as_ref().unwrap().color_type, 0);
    let (dw, dh, decoded_gray_rgb) = decode_rgb_png(&gray_png);
    assert_eq!((dw, dh), (gw, gh));
    let expected_gray_rgb: Vec<u8> = gray_rgba
        .chunks_exact(4)
        .flat_map(|px| [px[0], px[1], px[2]])
        .collect();
    assert_eq!(decoded_gray_rgb, expected_gray_rgb);

    // Put a single non-gray pixel on an unprobed row (row 1, last pixel).
    let mut tinted_rgba = gray_rgba.clone();
    let tint_idx = ((1 * gw + (gw - 1)) * 4) as usize;
    tinted_rgba[tint_idx] = 10;
    tinted_rgba[tint_idx + 1] = 20;
    tinted_rgba[tint_idx + 2] = 200;
    let rgb_png = encode_rgba_as_rgb_png(gw, gh, &tinted_rgba).expect("encode tinted RGB PNG");
    let parsed_rgb =
        crate::pdf::image::parse_image(&rgb_png, Some(crate::pdf::PdfImageKind::Png))
            .expect("valid RGB PNG");
    assert_eq!(parsed_rgb.png.as_ref().unwrap().color_type, 2);
    assert!(
        gray_png.len() < rgb_png.len(),
        "expected grayscale PNG ({}) to be smaller than RGB PNG ({})",
        gray_png.len(),
        rgb_png.len()
    );
    let (rw, rh, decoded_rgb) = decode_rgb_png(&rgb_png);
    assert_eq!((rw, rh), (gw, gh));
    let expected_tinted_rgb: Vec<u8> = tinted_rgba
        .chunks_exact(4)
        .flat_map(|px| [px[0], px[1], px[2]])
        .collect();
    assert_eq!(decoded_rgb, expected_tinted_rgb);

    // Dense multi-color gradient RGBA stays valid, lossless, and compact.
    let mut dense_rgba = Vec::with_capacity((gw * gh * 4) as usize);
    for y in 0..gh {
        for x in 0..gw {
            dense_rgba.extend_from_slice(&[
                (x * 4) as u8,
                (y * 7) as u8,
                ((x ^ y) * 3) as u8,
                255,
            ]);
        }
    }
    let dense_png = encode_rgba_as_rgb_png(gw, gh, &dense_rgba).expect("encode dense RGB PNG");
    let parsed_dense =
        crate::pdf::image::parse_image(&dense_png, Some(crate::pdf::PdfImageKind::Png))
            .expect("valid dense PNG");
    assert_eq!(parsed_dense.png.as_ref().unwrap().color_type, 2);
    assert!(dense_png.len() < dense_rgba.len());
    let (_, _, decoded_dense) = decode_rgb_png(&dense_png);
    let expected_dense: Vec<u8> = dense_rgba
        .chunks_exact(4)
        .flat_map(|px| [px[0], px[1], px[2]])
        .collect();
    assert_eq!(decoded_dense, expected_dense);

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

    // Add an included local dependency loaded in the preamble and rendered on
    // page 2 so body edits stay on the fast retained path while dependency edits
    // trigger a guarded dependency-changed rebuild that visibly updates page 2.
    std::fs::write(
        doc_dir.join("snippet.tex"),
        "\\newcommand{\\snippettext}{Initial snippet.}\n",
    )
    .expect("write snippet");
    let base_source = ARTICLE_SOURCE
        .replace("\\begin{document}", "\\input{snippet}\n\\begin{document}")
        .replace("Ref \\ref{sec:one}.", "Ref \\ref{sec:one}. \\snippettext");
    std::fs::write(doc_dir.join("main.tex"), &base_source).expect("write base main.tex");

    let output_png = out_dir.join("page2.png");
    let worker_bin = resolve_worker_binary();
    let using_warm_worker = worker_bin.is_some();

    let mut runner = make_watch_runner(&format, &doc_dir, &output_png, 2, 120, worker_bin.as_deref());
    let initial_worker_pid = runner.worker_pid();

    // 0. Initial fresh build -> PNG matches clean oracle.
    let r0 = runner.render_revision().expect("initial fresh render");
    assert_eq!(r0.mode, PreviewMode::Fresh);
    assert_eq!(r0.page, 2);
    assert!(r0.wrote_output);
    assert!(r0.total_elapsed >= r0.render_elapsed);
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

    // 2. Early edit on page 1 -> refresh promotes [EndPreamble, p1, p2] to generation 1.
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
    std::fs::write(
        doc_dir.join("snippet.tex"),
        "\\newcommand{\\snippettext}{Updated snippet text.}\n",
    )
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

#[cfg(target_os = "linux")]
#[test]
fn cli_preview_refused_commit_preserves_prior_png_and_rerenders_queued_edit() {
    let Some(format) = require_format() else {
        return;
    };
    assert!(Path::new(PDFTOPPM).is_file(), "pdftoppm missing at {PDFTOPPM}");

    let root = scratch("cli-preview-refused-commit");
    let template = build_article_template(&format, &root);
    let doc_dir = root.join("doc");
    let out_dir = root.join("out");
    std::fs::create_dir_all(&out_dir).unwrap();
    copy_tree_preserving(&template, &doc_dir);

    let output_png = out_dir.join("page2.png");
    let worker_bin = resolve_worker_binary();
    let using_warm_worker = worker_bin.is_some();

    let mut runner = make_watch_runner(&format, &doc_dir, &output_png, 2, 120, worker_bin.as_deref());
    let mut watch = WatchLoopState::new(runner.main_entry_path().to_path_buf());

    // Initial render publishes good PNG v0.
    match watch.run_initial(&mut runner) {
        WatchStepOutcome::Ok(rep) => assert_eq!(rep.mode, PreviewMode::Fresh),
        other => panic!("expected Ok initial render, got {other:?}"),
    }
    assert!(!watch.has_pending_change());
    let png_v0 = std::fs::read(&output_png).expect("read png v0");

    // Edit 1 starts rendering on the retained fast path; right after page-2
    // rasterization and BEFORE commit(), a concurrent save writes Edit 2.
    let edit_v1 = ARTICLE_SOURCE.replace(ORIGINAL_MARKER, EDITED_MARKERS[0]);
    let edit_v2 = ARTICLE_SOURCE.replace(ORIGINAL_MARKER, EDITED_MARKERS[1]);
    let main_path = doc_dir.join("main.tex");
    std::fs::write(&main_path, &edit_v1).unwrap();
    assert!(watch.has_pending_change());

    let main_for_hook = main_path.clone();
    let edit_v2_for_hook = edit_v2.clone();
    runner.set_on_after_raster_before_tail(Some(Box::new(move || {
        std::fs::write(&main_for_hook, &edit_v2_for_hook).expect("concurrent edit v2");
    })));

    // Commit MUST be refused (MainSourceChanged), prior PNG MUST survive
    // untouched, and watch MUST immediately show a pending change for Edit 2.
    match watch.run_next_step(&mut runner) {
        WatchStepOutcome::Error {
            error: PreviewRunError::TailCommit(_),
            superseded_by_concurrent_edit,
            ..
        } => {
            assert!(
                superseded_by_concurrent_edit,
                "concurrent mid-tail edit must be marked superseded"
            );
        }
        other => panic!("expected refused TailCommit error, got {other:?}"),
    }
    assert_eq!(
        std::fs::read(&output_png).expect("read png after refused commit"),
        png_v0,
        "prior PNG must survive a refused commit byte-for-byte"
    );
    assert!(
        watch.has_pending_change(),
        "queued concurrent edit must remain pending after refused commit"
    );

    // Next watch step immediately compiles Edit 2 cleanly and publishes its PNG.
    match watch.run_next_step(&mut runner) {
        WatchStepOutcome::Ok(rep) => {
            assert_eq!(rep.mode, PreviewMode::Fast);
            assert_eq!(rep.checkpoint_pages, Some(1));
        }
        other => panic!("expected clean rerender of edit v2, got {other:?}"),
    }
    assert!(!watch.has_pending_change());
    let oracle_v2 = run_clean_oracle(&format, &doc_dir, &root, "oracle-v2");
    let oracle_v2_rgb = oracle_full_page_rgb(&oracle_v2.pdf_bytes, 2, 120, &root.join("ov2.pdf"));
    assert_png_matches_oracle(&output_png, &oracle_v2_rgb, using_warm_worker, "queued v2");
    assert_ne!(std::fs::read(&output_png).unwrap(), png_v0);

    runner.shutdown().expect("shutdown");
    let _ = std::fs::remove_dir_all(&root);
}

#[cfg(target_os = "linux")]
#[test]
fn cli_preview_mid_render_dependency_save_on_initial_and_subsequent_passes_rerenders() {
    let Some(format) = require_format() else {
        return;
    };
    assert!(Path::new(PDFTOPPM).is_file(), "pdftoppm missing at {PDFTOPPM}");

    let root = scratch("cli-preview-mid-render-dep");
    let template = build_article_template(&format, &root);
    let doc_dir = root.join("doc");
    let out_dir = root.join("out");
    std::fs::create_dir_all(&out_dir).unwrap();
    copy_tree_preserving(&template, &doc_dir);

    let snippet_path = doc_dir.join("snippet.tex");
    std::fs::write(&snippet_path, "\\newcommand{\\snippettext}{DEP-V0}\n").unwrap();
    let base_source = ARTICLE_SOURCE
        .replace("\\begin{document}", "\\input{snippet}\n\\begin{document}")
        .replace("Ref \\ref{sec:one}.", "Ref \\ref{sec:one}. \\snippettext");
    std::fs::write(doc_dir.join("main.tex"), &base_source).unwrap();

    let output_png = out_dir.join("page2.png");
    let worker_bin = resolve_worker_binary();
    let using_warm_worker = worker_bin.is_some();

    let mut runner = make_watch_runner(&format, &doc_dir, &output_png, 2, 120, worker_bin.as_deref());
    let mut watch = WatchLoopState::new(runner.main_entry_path().to_path_buf());

    // (a) Mid-render save to newly discovered dependency during INITIAL run:
    //     snippet.tex is updated right after page-2 rasterization, before commit.
    let snippet_for_init = snippet_path.clone();
    runner.set_on_after_raster_before_tail(Some(Box::new(move || {
        std::fs::write(&snippet_for_init, "\\newcommand{\\snippettext}{DEP-V1}\n")
            .expect("mid-initial dep save");
    })));

    // Commit refuses because local world changed (snippet.tex), AND the
    // baseline retains DEP-V0 (from ObservationLedger), never swallowing DEP-V1.
    let init_outcome = watch.run_initial(&mut runner);
    assert!(
        matches!(
            init_outcome,
            WatchStepOutcome::Error {
                error: PreviewRunError::TailCommit(_),
                superseded_by_concurrent_edit: true,
                ..
            } | WatchStepOutcome::Ok(_)
        ),
        "unexpected initial outcome: {init_outcome:?}"
    );
    assert!(
        watch.has_pending_change(),
        "mid-initial dependency save must NOT be swallowed"
    );

    // Rerender immediately compiles DEP-V1 and settles cleanly.
    match watch.run_next_step(&mut runner) {
        WatchStepOutcome::Ok(_) => {}
        other => panic!("expected clean DEP-V1 render, got {other:?}"),
    }
    assert!(!watch.has_pending_change());
    let oracle_dep1 = run_clean_oracle(&format, &doc_dir, &root, "dep1");
    let oracle_dep1_rgb =
        oracle_full_page_rgb(&oracle_dep1.pdf_bytes, 2, 120, &root.join("dep1.pdf"));
    assert_png_matches_oracle(&output_png, &oracle_dep1_rgb, using_warm_worker, "DEP-V1");
    let png_dep1 = std::fs::read(&output_png).unwrap();

    // (b) Mid-render save to ALREADY-WATCHED dependency during subsequent edit:
    let edit_main = base_source.replace(ORIGINAL_MARKER, EDITED_MARKERS[0]);
    std::fs::write(doc_dir.join("main.tex"), &edit_main).unwrap();
    let snippet_for_edit = snippet_path.clone();
    runner.set_on_after_raster_before_tail(Some(Box::new(move || {
        std::fs::write(&snippet_for_edit, "\\newcommand{\\snippettext}{DEP-V2}\n")
            .expect("mid-edit dep save");
    })));

    match watch.run_next_step(&mut runner) {
        WatchStepOutcome::Error {
            error: PreviewRunError::TailCommit(_),
            superseded_by_concurrent_edit: true,
            ..
        } => {}
        other => panic!("expected refused commit on mid-render dep edit, got {other:?}"),
    }
    assert_eq!(
        std::fs::read(&output_png).unwrap(),
        png_dep1,
        "prior PNG must be preserved when mid-render dependency edit refuses commit"
    );
    assert!(
        watch.has_pending_change(),
        "mid-edit dependency save must NOT be swallowed"
    );

    // Next watch step rebuilds with both edit_main and DEP-V2 cleanly.
    match watch.run_next_step(&mut runner) {
        WatchStepOutcome::Ok(rep) => {
            assert_eq!(rep.mode, PreviewMode::Rebuild);
            assert_eq!(rep.rebuild_reason, Some("dependency-changed"));
        }
        other => panic!("expected dependency rebuild for DEP-V2, got {other:?}"),
    }
    assert!(!watch.has_pending_change());
    let oracle_dep2 = run_clean_oracle(&format, &doc_dir, &root, "dep2");
    let oracle_dep2_rgb =
        oracle_full_page_rgb(&oracle_dep2.pdf_bytes, 2, 120, &root.join("dep2.pdf"));
    assert_png_matches_oracle(&output_png, &oracle_dep2_rgb, using_warm_worker, "DEP-V2");
    assert_ne!(std::fs::read(&output_png).unwrap(), png_dep1);

    runner.shutdown().expect("shutdown");
    let _ = std::fs::remove_dir_all(&root);
}

#[cfg(target_os = "linux")]
#[test]
fn cli_preview_mid_prime_save_on_brand_new_doc_rerenders_and_warms_pool() {
    let Some(format) = require_format() else {
        return;
    };
    assert!(Path::new(PDFTOPPM).is_file(), "pdftoppm missing at {PDFTOPPM}");

    let root = scratch("cli-preview-mid-prime");
    let doc_dir = root.join("doc");
    let out_dir = root.join("out");
    std::fs::create_dir_all(&doc_dir).unwrap();
    std::fs::create_dir_all(&out_dir).unwrap();

    // Brand-new LaTeX document with NO pre-existing main.aux -> triggers watch pool prime.
    let v0 = "\
\\documentclass{article}
\\begin{document}
\\section{One}
Fresh doc INITIAL text.
\\end{document}
";
    let v1 = v0.replace("INITIAL", "PRIMED1");
    let main_path = doc_dir.join("main.tex");
    std::fs::write(&main_path, v0).unwrap();
    assert!(!doc_dir.join("main.aux").exists());

    let output_png = out_dir.join("page1.png");
    let worker_bin = resolve_worker_binary();
    let using_warm_worker = worker_bin.is_some();

    let mut runner = make_watch_runner(&format, &doc_dir, &output_png, 1, 120, worker_bin.as_deref());
    let mut watch = WatchLoopState::new(runner.main_entry_path().to_path_buf());

    // Inject a save to main.tex right as the watch-pool prime pass starts.
    let main_for_prime = main_path.clone();
    let v1_for_prime = v1.clone();
    runner.set_on_before_prime(Some(Box::new(move || {
        std::fs::write(&main_for_prime, &v1_for_prime).expect("save during prime");
    })));

    match watch.run_initial(&mut runner) {
        WatchStepOutcome::Ok(_) => {}
        other => panic!("expected Ok initial run, got {other:?}"),
    }
    assert!(doc_dir.join("main.aux").is_file(), "pass 1 must create main.aux");
    assert!(
        watch.has_pending_change(),
        "edit saved during prime pass must NOT be swallowed by prime baseline"
    );

    // Next step renders v1 cleanly with a warmed EndPreamble pool.
    match watch.run_next_step(&mut runner) {
        WatchStepOutcome::Ok(_) => {}
        other => panic!("expected clean render of v1 after mid-prime edit, got {other:?}"),
    }
    assert!(!watch.has_pending_change());
    assert!(runner.has_end_preamble(), "warm pool must contain EndPreamble");
    let oracle_v1 = run_clean_oracle(&format, &doc_dir, &root, "prime-v1");
    let oracle_v1_rgb = oracle_full_page_rgb(&oracle_v1.pdf_bytes, 1, 120, &root.join("pv1.pdf"));
    assert_png_matches_oracle(&output_png, &oracle_v1_rgb, using_warm_worker, "post-prime v1");

    runner.shutdown().expect("shutdown");
    let _ = std::fs::remove_dir_all(&root);
}

#[cfg(target_os = "linux")]
#[test]
fn cli_preview_stable_error_no_spin_and_mid_failure_fix_rerenders() {
    let Some(format) = require_format() else {
        return;
    };
    assert!(Path::new(PDFTOPPM).is_file(), "pdftoppm missing at {PDFTOPPM}");

    let root = scratch("cli-preview-stable-error");
    let template = build_article_template(&format, &root);
    let doc_dir = root.join("doc");
    let out_dir = root.join("out");
    std::fs::create_dir_all(&out_dir).unwrap();
    copy_tree_preserving(&template, &doc_dir);

    let output_png = out_dir.join("page2.png");
    let worker_bin = resolve_worker_binary();
    let using_warm_worker = worker_bin.is_some();

    let mut runner = make_watch_runner(&format, &doc_dir, &output_png, 2, 120, worker_bin.as_deref());
    let mut watch = WatchLoopState::new(runner.main_entry_path().to_path_buf());

    match watch.run_initial(&mut runner) {
        WatchStepOutcome::Ok(_) => {}
        other => panic!("expected initial Ok, got {other:?}"),
    }
    let good_png = std::fs::read(&output_png).unwrap();

    // 1. Stable TeX error on page 2 -> handled ONCE, prior PNG preserved, no spin.
    let broken_p2 = ARTICLE_SOURCE.replace(ORIGINAL_MARKER, "\\badstablecmd{}");
    std::fs::write(doc_dir.join("main.tex"), &broken_p2).unwrap();
    assert!(watch.has_pending_change());
    match watch.run_next_step(&mut runner) {
        WatchStepOutcome::Error {
            error: PreviewRunError::TexError(_),
            superseded_by_concurrent_edit: false,
            ..
        } => {}
        other => panic!("expected stable TexError, got {other:?}"),
    }
    assert_eq!(std::fs::read(&output_png).unwrap(), good_png);
    assert!(
        !watch.has_pending_change(),
        "stable error with unchanged inputs must NOT spin"
    );

    // 2. Failing tail (page 3 broken) while user concurrently saves a valid fix
    //    to main.tex mid-attempt -> prior PNG preserved AND queued fix preserved!
    let broken_p3 = ARTICLE_SOURCE
        .replace(ORIGINAL_MARKER, EDITED_MARKERS[0])
        .replace("Page three text. No preview.", "\\badtailcmd{}");
    let fixed_doc = ARTICLE_SOURCE.replace(ORIGINAL_MARKER, EDITED_MARKERS[2]);
    let main_path = doc_dir.join("main.tex");
    std::fs::write(&main_path, &broken_p3).unwrap();
    assert!(watch.has_pending_change());

    let main_for_fix = main_path.clone();
    let fixed_for_hook = fixed_doc.clone();
    runner.set_on_after_raster_before_tail(Some(Box::new(move || {
        std::fs::write(&main_for_fix, &fixed_for_hook).expect("save fix mid-failing-attempt");
    })));

    match watch.run_next_step(&mut runner) {
        WatchStepOutcome::Error {
            error: PreviewRunError::TailTexError(_),
            ..
        } => {}
        other => panic!("expected TailTexError, got {other:?}"),
    }
    assert_eq!(
        std::fs::read(&output_png).unwrap(),
        good_png,
        "prior PNG must be preserved on TailTexError (commit-gated publish)"
    );
    assert!(
        watch.has_pending_change(),
        "queued fix saved during failed attempt must remain pending"
    );

    // Next watch step immediately renders the queued fix cleanly.
    match watch.run_next_step(&mut runner) {
        WatchStepOutcome::Ok(rep) => {
            assert_eq!(rep.mode, PreviewMode::Fast);
            assert_eq!(rep.checkpoint_pages, Some(1));
        }
        other => panic!("expected clean recovery render, got {other:?}"),
    }
    assert!(!watch.has_pending_change());
    let oracle_fix = run_clean_oracle(&format, &doc_dir, &root, "fix");
    let oracle_fix_rgb = oracle_full_page_rgb(&oracle_fix.pdf_bytes, 2, 120, &root.join("fix.pdf"));
    assert_png_matches_oracle(&output_png, &oracle_fix_rgb, using_warm_worker, "queued fix");
    assert_ne!(std::fs::read(&output_png).unwrap(), good_png);

    runner.shutdown().expect("shutdown");
    let _ = std::fs::remove_dir_all(&root);
}

#[cfg(unix)]
fn overwrite_in_place_preserving_metadata(path: &Path, new_bytes: &[u8]) {
    use std::ffi::CString;
    use std::io::Write as _;
    use std::os::unix::ffi::OsStrExt as _;
    use std::os::unix::fs::MetadataExt as _;

    let before = std::fs::metadata(path).expect("stat before overwrite");
    assert_eq!(
        before.len() as usize,
        new_bytes.len(),
        "in-place metadata-preserving overwrite requires equal byte length"
    );

    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .open(path)
        .expect("open in-place");
    file.write_all(new_bytes).expect("write in-place");
    file.flush().expect("flush in-place");
    drop(file);

    let c_path = CString::new(path.as_os_str().as_bytes()).expect("cstr path");
    let times = [
        libc::timespec {
            tv_sec: before.atime(),
            tv_nsec: before.atime_nsec(),
        },
        libc::timespec {
            tv_sec: before.mtime(),
            tv_nsec: before.mtime_nsec(),
        },
    ];
    let rc = unsafe { libc::utimensat(libc::AT_FDCWD, c_path.as_ptr(), times.as_ptr(), 0) };
    assert_eq!(rc, 0, "utimensat failed to restore timestamps");

    let after = std::fs::metadata(path).expect("stat after overwrite");
    assert_eq!(before.dev(), after.dev());
    assert_eq!(before.ino(), after.ino());
    assert_eq!(before.len(), after.len());
    assert_eq!(before.mtime(), after.mtime());
    assert_eq!(before.mtime_nsec(), after.mtime_nsec());
}

#[test]
fn cli_preview_watch_hash_budget_reconciles_own_written_stat_only_and_observed_bytes() {
    let root = scratch("cli-preview-watch-hash-budget");
    std::fs::create_dir_all(&root).unwrap();

    let main_tex = root.join("main.tex");
    let a0 = root.join("a_0.dat");
    let a1 = root.join("a_1.dat");
    let main_aux = root.join("main.aux");
    let z_stat = root.join("z_stat.dat");
    let snippet = root.join("snippet.tex");

    std::fs::write(&main_tex, b"\\documentclass{article}\n").unwrap();
    std::fs::write(&a0, vec![b'A'; 512]).unwrap();
    std::fs::write(&a1, vec![b'B'; 512]).unwrap();
    std::fs::write(&main_aux, vec![b'X'; 1500]).unwrap();
    std::fs::write(&z_stat, vec![b'Z'; 1600]).unwrap();

    // Shared budget of 1024 bytes is 100% consumed by a_0.dat (512 B) + a_1.dat (512 B)
    // ahead of own-written main.aux (1500 B) and newly discovered StatOnly z_stat.dat (1600 B).
    let budget: u64 = 1024;
    let deps = vec![a0.clone(), a1.clone(), main_aux.clone()];
    let pre_inputs = DiskWatchSnapshot::capture_with_budget(&main_tex, &deps, budget);

    // Simulate a commit writing a new main.aux and discovering z_stat.dat via StatOnly.
    std::fs::write(&main_aux, vec![b'Y'; 1520]).unwrap();
    let facts = AttemptWatchFacts {
        observed_inputs: vec![(z_stat.clone(), ObservedInputFact::StatOnly)],
        own_written_paths: vec![main_aux.clone()],
        stale_warm_local_world: false,
    };
    let baseline = WatchBaseline::after_attempt_with_budget(&pre_inputs, &facts, &main_tex, budget);

    assert!(
        baseline.budgeted_hash_bytes(&main_tex) <= budget,
        "after_attempt must respect the shared budget"
    );
    assert!(baseline.has_tracked_digest(&a0));
    assert!(baseline.has_tracked_digest(&a1));
    assert!(
        !baseline.has_tracked_digest(&main_aux),
        "over-budget own-written main.aux must not use a private budget"
    );
    assert!(
        !baseline.has_tracked_digest(&z_stat),
        "over-budget StatOnly path must not use a private budget"
    );

    let (matched, hashed) = baseline.matches_current_disk_counting(&main_tex);
    assert!(
        matched,
        "over-budget own-written aux and StatOnly must settle without spinning"
    );
    assert!(hashed <= budget, "matches_current_disk exceeded hash budget");

    // Real change to over-budget own-written main.aux must be detected.
    std::fs::write(&main_aux, vec![b'W'; 1525]).unwrap();
    assert!(
        !baseline.matches_current_disk(&main_tex),
        "real edit to over-budget main.aux must trigger change"
    );
    // Re-capture clean baseline with new main.aux.
    let pre_inputs2 = DiskWatchSnapshot::capture_with_budget(&main_tex, &deps, budget);
    let baseline2 = WatchBaseline::after_attempt_with_budget(
        &pre_inputs2,
        &AttemptWatchFacts {
            observed_inputs: vec![(z_stat.clone(), ObservedInputFact::StatOnly)],
            own_written_paths: vec![main_aux.clone()],
            stale_warm_local_world: false,
        },
        &main_tex,
        budget,
    );
    assert!(baseline2.matches_current_disk(&main_tex));

    // Real change to over-budget StatOnly z_stat.dat must be detected.
    std::fs::write(&z_stat, vec![b'Q'; 1605]).unwrap();
    assert!(
        !baseline2.matches_current_disk(&main_tex),
        "real edit to over-budget StatOnly file must trigger change"
    );

    // Known-digest file with UNCHANGED metadata (same dev/ino/len/mtime_sec/mtime_nsec)
    // must STILL be detected as changed (never discard tracked digest changes).
    #[cfg(unix)]
    {
        let pre_meta = DiskWatchSnapshot::capture_with_budget(&main_tex, &deps, budget);
        let base_meta = WatchBaseline::after_attempt_with_budget(
            &pre_meta,
            &AttemptWatchFacts::default(),
            &main_tex,
            budget,
        );
        assert!(base_meta.has_tracked_digest(&a0));
        assert!(base_meta.matches_current_disk(&main_tex));

        overwrite_in_place_preserving_metadata(&a0, &vec![b'C'; 512]);
        assert!(
            !base_meta.matches_current_disk(&main_tex),
            "tracked digest change must be detected even when stat metadata is identical"
        );
    }

    // Newly discovered ObservedBytes file (16 B) under an already-exhausted 1024 B budget:
    // evicts one larger Captured digest (keeping its pre-attempt stat) so in-flight
    // mid-render edits are NEVER swallowed while total budgeted bytes stay <= 1024 B.
    let pre_full = DiskWatchSnapshot::capture_with_budget(&main_tex, &deps, budget);
    let before_bytes = b"DEP-BEFORE-EDIT!";
    let after_bytes = b"DEP-AFTER-EDIT!!";
    std::fs::write(&snippet, after_bytes).unwrap(); // mid-render save already landed on disk
    let obs_facts = AttemptWatchFacts {
        observed_inputs: vec![(
            snippet.clone(),
            ObservedInputFact::Bytes {
                sha256: crate::checkpoint::sha256(before_bytes),
                stat: None,
            },
        )],
        own_written_paths: vec![main_aux.clone()],
        stale_warm_local_world: false,
    };
    let obs_base =
        WatchBaseline::after_attempt_with_budget(&pre_full, &obs_facts, &main_tex, budget);
    assert!(obs_base.budgeted_hash_bytes(&main_tex) <= budget);
    assert!(obs_base.has_tracked_digest(&snippet));
    assert!(
        !obs_base.matches_current_disk(&main_tex),
        "mid-render edit to newly discovered ObservedBytes must not be swallowed under full budget"
    );

    // When disk still matches ObservedBytes, baseline settles cleanly within budget.
    std::fs::write(&snippet, before_bytes).unwrap();
    let (obs_matched, obs_hashed) = obs_base.matches_current_disk_counting(&main_tex);
    assert!(obs_matched, "unchanged ObservedBytes must settle cleanly");
    assert!(obs_hashed <= budget);

    let _ = std::fs::remove_dir_all(&root);
}

#[cfg(target_os = "linux")]
#[test]
fn cli_preview_watch_budget_exhaustion_with_real_aux_write_settles_and_reacts() {
    let Some(format) = require_format() else {
        return;
    };
    assert!(Path::new(PDFTOPPM).is_file(), "pdftoppm missing at {PDFTOPPM}");

    let root = scratch("cli-preview-watch-budget-real-aux");
    let template = build_article_template(&format, &root);
    let doc_dir = root.join("doc");
    let out_dir = root.join("out");
    std::fs::create_dir_all(&out_dir).unwrap();
    copy_tree_preserving(&template, &doc_dir);

    // Part 1: Real default 16 MiB MAX_WATCH_HASH_BYTES budget with two preceding
    // watched files totaling 18 MiB (> 16 MiB), alphabetically before main.aux.
    // Sparse files via set_len(9 MiB) consume 0 disk blocks while reporting 9 MiB.
    let pad1 = doc_dir.join("a_pad_1.bin");
    let pad2 = doc_dir.join("a_pad_2.bin");
    for pad in [&pad1, &pad2] {
        let f = std::fs::File::create(pad).expect("create sparse pad");
        f.set_len(9 * 1024 * 1024).expect("set_len 9 MiB");
    }
    // Small watched file (64 B) used in Part 2 to exhaust a 64 B budget before main.aux.
    let small_dep = doc_dir.join("a_small.tex");
    let small_content = format!("{:<63}\n", "% small watched dep");
    assert_eq!(small_content.len(), 64);
    std::fs::write(&small_dep, &small_content).unwrap();

    let base_source = ARTICLE_SOURCE.replace(
        "\\begin{document}",
        "\\input{a_small}\n\\edef\\padone{\\pdffilesize{a_pad_1.bin}}\n\\edef\\padtwo{\\pdffilesize{a_pad_2.bin}}\n\\begin{document}",
    );
    let main_path = doc_dir.join("main.tex");
    std::fs::write(&main_path, &base_source).unwrap();

    let output_png = out_dir.join("page2.png");
    let worker_bin = resolve_worker_binary();
    let using_warm_worker = worker_bin.is_some();

    let mut runner = make_watch_runner(&format, &doc_dir, &output_png, 2, 120, worker_bin.as_deref());
    let mut watch = WatchLoopState::new(runner.main_entry_path().to_path_buf());
    let main_canon = runner.main_entry_path().to_path_buf();
    let aux_canon = main_canon.with_extension("aux");

    match watch.run_initial(&mut runner) {
        WatchStepOutcome::Ok(_) => {}
        other => panic!("expected initial Ok under >16 MiB watched set, got {other:?}"),
    }
    let (matched0, hashed0) = watch.baseline().matches_current_disk_counting(&main_canon);
    assert!(matched0, "initial run under >16 MiB preceding files must settle");
    assert!(hashed0 <= 16 * 1024 * 1024);
    assert!(watch.baseline().budgeted_hash_bytes(&main_canon) <= 16 * 1024 * 1024);

    // Edit main.tex so real pdflatex-rs commit rewrites main.aux -> must settle cleanly (no spin).
    let edit1 = base_source.replace(ORIGINAL_MARKER, EDITED_MARKERS[0]);
    std::fs::write(&main_path, &edit1).unwrap();
    assert!(watch.has_pending_change());
    match watch.run_next_step(&mut runner) {
        WatchStepOutcome::Ok(rep) => {
            assert_eq!(rep.mode, PreviewMode::Fast);
            assert_eq!(rep.checkpoint_pages, Some(1));
        }
        other => panic!("expected fast Ok after edit1, got {other:?}"),
    }
    let (matched1, hashed1) = watch.baseline().matches_current_disk_counting(&main_canon);
    assert!(
        matched1,
        "watch loop must settle after real own main.aux write with >16 MiB preceding files"
    );
    assert!(hashed1 <= 16 * 1024 * 1024);

    let oracle1 = run_clean_oracle(&format, &doc_dir, &root, "budget-o1");
    let oracle1_rgb = oracle_full_page_rgb(&oracle1.pdf_bytes, 2, 120, &root.join("bo1.pdf"));
    assert_png_matches_oracle(&output_png, &oracle1_rgb, using_warm_worker, "budget edit1");

    // Known-digest real main.aux mutated in-place with UNCHANGED stat metadata must be caught.
    assert!(
        watch.baseline().has_tracked_digest(&aux_canon),
        "small main.aux should be digest-tracked under smallest-first 16 MiB budget"
    );
    let aux_orig = std::fs::read(&aux_canon).expect("read main.aux");
    let mut aux_mutated = aux_orig.clone();
    assert!(!aux_mutated.is_empty());
    aux_mutated[0] = if aux_mutated[0] == b'\\' { b'%' } else { b'\\' };
    overwrite_in_place_preserving_metadata(&aux_canon, &aux_mutated);
    assert!(
        watch.has_pending_change(),
        "real main.aux mutation with identical stat metadata must be detected"
    );
    // Restore main.aux and verify real size change to over-budget a_pad_2.bin is detected.
    std::fs::write(&aux_canon, &aux_orig).unwrap();
    match watch.run_next_step(&mut runner) {
        WatchStepOutcome::Ok(_) => {}
        other => panic!("expected clean rebuild after aux restore, got {other:?}"),
    }
    assert!(!watch.has_pending_change());

    let f2 = std::fs::OpenOptions::new().write(true).open(&pad2).unwrap();
    f2.set_len(9 * 1024 * 1024 + 1).unwrap();
    drop(f2);
    assert!(
        watch.has_pending_change(),
        "real change to over-budget preceding file must be detected"
    );
    match watch.run_next_step(&mut runner) {
        WatchStepOutcome::Ok(_) => {}
        other => panic!("expected rebuild after pad2 change, got {other:?}"),
    }
    assert!(!watch.has_pending_change());

    // Part 2: Exhaust the entire shared budget (64 B) with a_small.tex (64 B)
    // strictly ahead of real own-written main.aux (~150+ B), so main.aux itself
    // is forced stat-only across pre_inputs, after_attempt, and matches_current_disk.
    let mut tight_watch = WatchLoopState::with_hash_budget(main_canon.clone(), 64);
    let edit2 = base_source.replace(ORIGINAL_MARKER, EDITED_MARKERS[1]);
    std::fs::write(&main_path, &edit2).unwrap();
    match tight_watch.run_next_step(&mut runner) {
        WatchStepOutcome::Ok(_) => {}
        other => panic!("expected Ok under tight 64 B budget, got {other:?}"),
    }
    assert!(
        !tight_watch.baseline().has_tracked_digest(&aux_canon),
        "real main.aux (>64 B) must stay stat-only when 64 B budget is exhausted by a_small.tex"
    );
    assert!(tight_watch.baseline().budgeted_hash_bytes(&main_canon) <= 64);
    let (tight_matched, tight_hashed) =
        tight_watch.baseline().matches_current_disk_counting(&main_canon);
    assert!(
        tight_matched,
        "tight budget with over-budget real own main.aux write must settle without spinning"
    );
    assert!(tight_hashed <= 64);

    // Real external edit to over-budget main.aux must trigger a rebuild.
    let mut aux_edited = std::fs::read(&aux_canon).unwrap();
    aux_edited.extend_from_slice(b"% external aux edit\n");
    std::fs::write(&aux_canon, &aux_edited).unwrap();
    assert!(
        tight_watch.has_pending_change(),
        "real edit to over-budget main.aux must be detected"
    );
    match tight_watch.run_next_step(&mut runner) {
        WatchStepOutcome::Ok(_) => {}
        other => panic!("expected clean Ok after external aux edit, got {other:?}"),
    }
    assert!(!tight_watch.has_pending_change());

    // Stable TeX error under exhausted budget must also settle once without spinning,
    // and fixing main.tex must immediately re-render.
    let broken = edit2.replace(EDITED_MARKERS[1], "\\budgetstableerr{}");
    std::fs::write(&main_path, &broken).unwrap();
    assert!(tight_watch.has_pending_change());
    match tight_watch.run_next_step(&mut runner) {
        WatchStepOutcome::Error {
            error: PreviewRunError::TexError(_),
            superseded_by_concurrent_edit: false,
            ..
        } => {}
        other => panic!("expected stable TexError under tight budget, got {other:?}"),
    }
    assert!(
        !tight_watch.has_pending_change(),
        "stable error under exhausted budget must not spin"
    );

    let recovered = base_source.replace(ORIGINAL_MARKER, EDITED_MARKERS[2]);
    std::fs::write(&main_path, &recovered).unwrap();
    assert!(tight_watch.has_pending_change());
    match tight_watch.run_next_step(&mut runner) {
        WatchStepOutcome::Ok(_) => {}
        other => panic!("expected recovery Ok under tight budget, got {other:?}"),
    }
    assert!(!tight_watch.has_pending_change());

    runner.shutdown().expect("shutdown");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn cli_preview_page_only_arg_parsing_and_resolve_guardrail() {
    let default_opts = match parse_preview_args(&s(&[
        "--watch",
        "--fmt",
        "/tmp/pdflatex.lfmt",
        "main.tex",
    ]))
    .expect("default watch args")
    {
        ParsedCliAction::Run(opts) => opts,
        ParsedCliAction::Help => panic!("unexpected help"),
    };
    assert!(!default_opts.page_only);

    let page_only_opts = match parse_preview_args(&s(&[
        "--watch",
        "--page-only",
        "--fmt",
        "/tmp/pdflatex.lfmt",
        "main.tex",
    ]))
    .expect("page-only watch args")
    {
        ParsedCliAction::Run(opts) => opts,
        ParsedCliAction::Help => panic!("unexpected help"),
    };
    assert!(page_only_opts.watch);
    assert!(page_only_opts.page_only);

    let err = parse_preview_args(&s(&[
        "--page-only",
        "--fmt",
        "/tmp/pdflatex.lfmt",
        "main.tex",
    ]))
    .unwrap_err();
    assert!(
        err.contains("--watch"),
        "expected --page-only without --watch rejection, got: {err}"
    );

    let root = scratch("cli-preview-page-only-resolve");
    let doc_dir = root.join("doc");
    std::fs::create_dir_all(&doc_dir).unwrap();
    let mut direct_opts = default_opts;
    direct_opts.watch = false;
    direct_opts.page_only = true;
    let resolve_err = PreviewConfig::resolve(direct_opts, &doc_dir).unwrap_err();
    assert!(
        resolve_err.contains("--watch"),
        "PreviewConfig::resolve must reject page_only without watch, got: {resolve_err}"
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[cfg(target_os = "linux")]
#[test]
fn cli_preview_page_only_warm_edits_freshness_errors_and_no_persistent_writes() {
    let Some(format) = require_format() else {
        return;
    };
    assert!(Path::new(PDFTOPPM).is_file(), "pdftoppm missing at {PDFTOPPM}");

    let root = scratch("cli-preview-page-only");
    let template = build_article_template(&format, &root);
    let doc_dir = root.join("doc");
    let out_dir = root.join("out");
    std::fs::create_dir_all(&out_dir).unwrap();
    copy_tree_preserving(&template, &doc_dir);

    let output_png = out_dir.join("page2.png");
    let worker_bin = resolve_worker_binary();
    let using_warm_worker = worker_bin.is_some();

    let mut raw_args = vec![
        "--watch".to_string(),
        "--page-only".to_string(),
        "--fmt".to_string(),
        format.display().to_string(),
        "--page".to_string(),
        "2".to_string(),
        "--dpi".to_string(),
        "120".to_string(),
        "--output".to_string(),
        output_png.display().to_string(),
    ];
    if let Some(worker) = worker_bin.as_deref() {
        raw_args.push("--worker".to_string());
        raw_args.push(worker.display().to_string());
    }
    raw_args.push("main.tex".to_string());
    let opts = match parse_preview_args(&raw_args).expect("parse opts") {
        ParsedCliAction::Run(opts) => opts,
        ParsedCliAction::Help => panic!("unexpected help"),
    };
    let config = PreviewConfig::resolve(opts, &doc_dir).expect("resolve config");
    let mut runner = PreviewRunner::new(config).expect("create page-only runner");
    let mut watch = WatchLoopState::new(runner.main_entry_path().to_path_buf());

    // Rev 1: initial fresh baseline commits durable files and establishes pool.
    match watch.run_initial(&mut runner) {
        WatchStepOutcome::Ok(rep) => {
            assert_eq!(rep.mode, PreviewMode::Fresh);
            assert!(!rep.format_status_line().contains("commit=skipped"));
        }
        other => panic!("expected Ok fresh initial render, got {other:?}"),
    }
    assert!(!watch.has_pending_change());
    let png_v0 = std::fs::read(&output_png).expect("read png v0");
    let pdf_path = doc_dir.join("main.pdf");
    let aux_path = doc_dir.join("main.aux");
    let log_path = doc_dir.join("main.log");
    let baseline_pdf = std::fs::read(&pdf_path).expect("baseline pdf");
    let baseline_aux = std::fs::read(&aux_path).expect("baseline aux");
    let baseline_log = std::fs::read(&log_path).expect("baseline log");
    let baseline_pdf_mtime = std::fs::metadata(&pdf_path).unwrap().modified().unwrap();
    let baseline_aux_mtime = std::fs::metadata(&aux_path).unwrap().modified().unwrap();

    // Rev 2: page-2 body edit publishes via PageOnly without committing/writing durable files.
    let main_path = doc_dir.join("main.tex");
    let edit_v1 = ARTICLE_SOURCE.replace(ORIGINAL_MARKER, EDITED_MARKERS[0]);
    std::fs::write(&main_path, &edit_v1).unwrap();
    match watch.run_next_step(&mut runner) {
        WatchStepOutcome::Ok(rep) => {
            assert_eq!(rep.mode, PreviewMode::PageOnly);
            assert_eq!(rep.checkpoint_pages, Some(1));
            assert!(rep.wrote_output);
            let line = rep.format_status_line();
            assert!(line.contains("mode=page-only "), "status: {line}");
            assert!(line.contains("commit=skipped "), "status: {line}");
        }
        other => panic!("expected PageOnly Ok, got {other:?}"),
    }
    assert!(!watch.has_pending_change());
    let png_v1 = std::fs::read(&output_png).expect("read png v1");
    assert_ne!(png_v1, png_v0);
    assert_eq!(std::fs::read(&pdf_path).unwrap(), baseline_pdf);
    assert_eq!(std::fs::read(&aux_path).unwrap(), baseline_aux);
    assert_eq!(std::fs::read(&log_path).unwrap(), baseline_log);
    assert_eq!(
        std::fs::metadata(&pdf_path).unwrap().modified().unwrap(),
        baseline_pdf_mtime,
        "page-only warm edit must not touch main.pdf"
    );
    assert_eq!(
        std::fs::metadata(&aux_path).unwrap().modified().unwrap(),
        baseline_aux_mtime,
        "page-only warm edit must not touch main.aux"
    );
    let oracle_v1 = run_clean_oracle(&format, &doc_dir, &root, "oracle-po-v1");
    let oracle_v1_rgb = oracle_full_page_rgb(&oracle_v1.pdf_bytes, 2, 120, &root.join("opo1.pdf"));
    assert_png_matches_oracle(&output_png, &oracle_v1_rgb, using_warm_worker, "page-only v1");

    // Rev 3: concurrent save mid-rasterization must refuse stale PNG publish and mark superseded.
    let edit_v2 = ARTICLE_SOURCE.replace(ORIGINAL_MARKER, EDITED_MARKERS[1]);
    let edit_v3 = ARTICLE_SOURCE.replace(ORIGINAL_MARKER, EDITED_MARKERS[2]);
    std::fs::write(&main_path, &edit_v2).unwrap();
    let main_for_hook = main_path.clone();
    let edit_v3_for_hook = edit_v3.clone();
    runner.set_on_after_raster_before_tail(Some(Box::new(move || {
        std::fs::write(&main_for_hook, &edit_v3_for_hook).expect("concurrent edit v3");
    })));
    match watch.run_next_step(&mut runner) {
        WatchStepOutcome::Error {
            error: PreviewRunError::PageOnlyFreshness(_),
            superseded_by_concurrent_edit: true,
            ..
        } => {}
        other => panic!("expected superseded PageOnlyFreshness error, got {other:?}"),
    }
    assert_eq!(
        std::fs::read(&output_png).unwrap(),
        png_v1,
        "stale PNG must not overwrite prior published PNG on concurrent save"
    );
    assert!(watch.has_pending_change());

    // Rev 4: immediate rerender publishes v3 cleanly.
    match watch.run_next_step(&mut runner) {
        WatchStepOutcome::Ok(rep) => {
            assert_eq!(rep.mode, PreviewMode::PageOnly);
            assert_eq!(rep.checkpoint_pages, Some(1));
        }
        other => panic!("expected PageOnly Ok for concurrent v3, got {other:?}"),
    }
    assert!(!watch.has_pending_change());
    let png_v3 = std::fs::read(&output_png).expect("read png v3");
    let oracle_v3 = run_clean_oracle(&format, &doc_dir, &root, "oracle-po-v3");
    let oracle_v3_rgb = oracle_full_page_rgb(&oracle_v3.pdf_bytes, 2, 120, &root.join("opo3.pdf"));
    assert_png_matches_oracle(&output_png, &oracle_v3_rgb, using_warm_worker, "page-only v3");

    // Rev 5 & 6: off-page edits on page 3 hit PageOnlyExact (first updates PNG from v3 -> v0;
    // second hits last-frame cache and skips redundant disk write).
    let edit_p3_a = ARTICLE_SOURCE.replace(
        "Page three text. No preview.",
        "Page three OFF-PAGE edit one.",
    );
    std::fs::write(&main_path, &edit_p3_a).unwrap();
    match watch.run_next_step(&mut runner) {
        WatchStepOutcome::Ok(rep) => {
            assert_eq!(rep.mode, PreviewMode::PageOnlyExact);
            assert_eq!(rep.checkpoint_pages, Some(2));
            assert!(rep.wrote_output, "must not reuse stale v3 pixels when p2 changed back");
            let line = rep.format_status_line();
            assert!(line.contains("mode=page-only-exact "), "status: {line}");
            assert!(line.contains("commit=skipped "), "status: {line}");
        }
        other => panic!("expected PageOnlyExact Ok (first), got {other:?}"),
    }
    assert_eq!(std::fs::read(&output_png).unwrap(), png_v0);

    let edit_p3_b = ARTICLE_SOURCE.replace(
        "Page three text. No preview.",
        "Page three OFF-PAGE edit two.",
    );
    std::fs::write(&main_path, &edit_p3_b).unwrap();
    match watch.run_next_step(&mut runner) {
        WatchStepOutcome::Ok(rep) => {
            assert_eq!(rep.mode, PreviewMode::PageOnlyExact);
            assert_eq!(rep.checkpoint_pages, Some(2));
            assert!(rep.raster_cache_hit, "identical p2 must hit raster cache");
            assert!(!rep.wrote_output, "identical cached p2 skips redundant PNG write");
        }
        other => panic!("expected PageOnlyExact Ok (cached), got {other:?}"),
    }
    assert!(!watch.has_pending_change());
    assert_eq!(std::fs::read(&pdf_path).unwrap(), baseline_pdf);
    let png_after_p3 = std::fs::read(&output_png).unwrap();

    // Rev 7: in-scope TeX error on page 2 preserves prior PNG byte-for-byte without spinning.
    let broken_p2 = edit_v3.replace(EDITED_MARKERS[2], "\\undefinedpageonlycmd{}");
    std::fs::write(&main_path, &broken_p2).unwrap();
    match watch.run_next_step(&mut runner) {
        WatchStepOutcome::Error {
            error: PreviewRunError::TexError(_),
            superseded_by_concurrent_edit: false,
            ..
        } => {}
        other => panic!("expected TexError, got {other:?}"),
    }
    assert_eq!(std::fs::read(&output_png).unwrap(), png_after_p3);
    assert!(!watch.has_pending_change(), "stable error must not spin");

    // Rev 8: recovery edit immediately uses PageOnly from p1 checkpoint.
    std::fs::write(&main_path, &edit_v3).unwrap();
    match watch.run_next_step(&mut runner) {
        WatchStepOutcome::Ok(rep) => {
            assert_eq!(rep.mode, PreviewMode::PageOnly);
            assert_eq!(rep.checkpoint_pages, Some(1));
        }
        other => panic!("expected PageOnly recovery Ok, got {other:?}"),
    }
    assert_eq!(std::fs::read(&output_png).unwrap(), png_v3);
    assert_eq!(std::fs::read(&pdf_path).unwrap(), baseline_pdf);
    assert_eq!(std::fs::read(&aux_path).unwrap(), baseline_aux);

    // Rev 9: preamble change triggers full Rebuild and commits updated baseline.
    let preamble_edit = edit_v3.replace(
        "\\begin{document}",
        "\\newcommand{\\pobuildtag}{REBUILT}\n\\begin{document}",
    );
    std::fs::write(&main_path, &preamble_edit).unwrap();
    match watch.run_next_step(&mut runner) {
        WatchStepOutcome::Ok(rep) => {
            assert_eq!(rep.mode, PreviewMode::Rebuild);
            assert_eq!(rep.rebuild_reason, Some("prefix-changed"));
            assert!(!rep.format_status_line().contains("commit=skipped"));
        }
        other => panic!("expected Rebuild on preamble edit, got {other:?}"),
    }
    assert!(!watch.has_pending_change());

    runner.shutdown().expect("shutdown");
    let _ = std::fs::remove_dir_all(&root);
}

#[cfg(target_os = "linux")]
#[test]
fn cli_preview_watch_event_state_classifies_close_rename_partial_and_overflow() {
    use std::collections::BTreeSet;
    let main = PathBuf::from("/doc/main.tex");
    let dep = PathBuf::from("/doc/chap1.tex");
    let tmp = PathBuf::from("/doc/.main.tex.tmp");
    let mut watched = BTreeSet::new();
    watched.insert(main.clone());
    watched.insert(dep.clone());

    // Unrelated temp-file activity during atomic save does not wake or coalesce.
    let mut st = WatchEventState::default();
    st.record_event(Some(tmp.clone()), libc::IN_CREATE, &watched);
    st.record_event(Some(tmp.clone()), libc::IN_MODIFY, &watched);
    st.record_event(Some(tmp), libc::IN_CLOSE_WRITE, &watched);
    assert!(!st.is_ready_immediately());
    assert!(!st.needs_coalesce());

    // Atomic rename onto watched file is immediately ready.
    st.record_event(Some(main.clone()), libc::IN_MOVED_TO, &watched);
    assert!(st.is_ready_immediately());
    assert!(!st.needs_coalesce());

    // Partial in-place write (IN_MODIFY alone) requires coalescing until IN_CLOSE_WRITE.
    let mut st2 = WatchEventState::default();
    st2.record_event(Some(main.clone()), libc::IN_MODIFY, &watched);
    assert!(!st2.is_ready_immediately());
    assert!(st2.needs_coalesce());
    st2.record_event(Some(main.clone()), libc::IN_CLOSE_WRITE, &watched);
    assert!(st2.is_ready_immediately());
    assert!(!st2.needs_coalesce());

    // A newer IN_MODIFY after IN_CLOSE_WRITE in the same batch re-enters coalesce.
    st2.record_event(Some(main.clone()), libc::IN_MODIFY, &watched);
    assert!(!st2.is_ready_immediately());
    assert!(st2.needs_coalesce());

    // Queue overflow forces uncertain bounded coalescing even if completed exists.
    let mut st3 = WatchEventState::default();
    st3.record_event(Some(dep), libc::IN_CLOSE_WRITE, &watched);
    assert!(st3.is_ready_immediately());
    st3.record_event(None, libc::IN_Q_OVERFLOW, &watched);
    assert!(!st3.is_ready_immediately());
    assert!(st3.needs_coalesce());
}

#[cfg(target_os = "linux")]
#[test]
fn cli_preview_watch_stale_aux_completion_does_not_bypass_uncompleted_main_edit() {
    use std::collections::BTreeSet;

    let root = scratch("cli-preview-watch-stale-aux-completion");
    std::fs::create_dir_all(&root).unwrap();
    let main_tex = root.join("main.tex");
    let main_aux = root.join("main.aux");
    let large_tex = root.join("large.tex");
    std::fs::write(&main_tex, b"\\documentclass{article}\\begin{document}V1\\end{document}\n")
        .unwrap();
    std::fs::write(&main_aux, b"\\relax\n").unwrap();
    std::fs::write(&large_tex, vec![b'%'; 512 * 1024]).unwrap();

    let deps = vec![main_aux.clone(), large_tex.clone()];
    let pre = DiskWatchSnapshot::capture(&main_tex, &deps);
    let baseline = WatchBaseline::after_attempt(&pre, &AttemptWatchFacts::default(), &main_tex);
    assert_eq!(
        baseline.check_changes_against_completed(&main_tex, |_| false),
        BaselineChangeCheck::Unchanged
    );

    // 1. In-progress non-atomic write truncating main.tex while a stale
    //    IN_MOVED_TO on main.aux (from our own prior commit) sits in inotify:
    //    must detect Uncompleted([main.tex]) in Pass 1 with 0 bytes hashed.
    std::fs::write(&main_tex, b"").unwrap();
    let mut watched = BTreeSet::new();
    watched.insert(main_tex.clone());
    watched.insert(main_aux.clone());
    watched.insert(large_tex.clone());

    let mut st = WatchEventState::default();
    st.record_event(Some(main_aux.clone()), libc::IN_MOVED_TO, &watched);
    assert!(st.is_ready_immediately());
    let (check, hashed) =
        baseline.check_changes_against_completed_counting(&main_tex, |p| st.has_completed(p));
    assert_eq!(check, BaselineChangeCheck::Uncompleted(vec![main_tex.clone()]));
    assert_eq!(hashed, 0, "Pass 1 stat mismatch must not hash unchanged large.tex");

    // 2. Once main.tex finishes writing and closes, Pass 1 returns Ready with
    //    0 non-main bytes hashed (never re-hashing unchanged large.tex).
    std::fs::write(&main_tex, b"\\documentclass{article}\\begin{document}V2\\end{document}\n")
        .unwrap();
    st.record_event(Some(main_tex.clone()), libc::IN_MODIFY, &watched);
    assert!(!st.is_ready_immediately());
    st.record_event(Some(main_tex.clone()), libc::IN_CLOSE_WRITE, &watched);
    assert!(st.is_ready_immediately());
    let (check2, hashed2) =
        baseline.check_changes_against_completed_counting(&main_tex, |p| st.has_completed(p));
    assert_eq!(check2, BaselineChangeCheck::Ready);
    assert_eq!(hashed2, 0, "completed main.tex stat change must not hash unchanged large.tex");

    // 3. Same-stat in-place overwrite preserving exact nanosecond mtime is still
    //    detected via Pass 2 without hashing unchanged large.tex when main.tex
    //    is completed, and still detected when uncompleted (and on a dependency
    //    within budget).
    let pre2 = DiskWatchSnapshot::capture(&main_tex, &deps);
    let baseline2 = WatchBaseline::after_attempt(&pre2, &AttemptWatchFacts::default(), &main_tex);
    overwrite_in_place_preserving_metadata(
        &main_tex,
        b"\\documentclass{article}\\begin{document}V3\\end{document}\n",
    );
    let (same_stat_ready, hashed3) =
        baseline2.check_changes_against_completed_counting(&main_tex, |p| p == main_tex);
    assert_eq!(same_stat_ready, BaselineChangeCheck::Ready);
    assert_eq!(hashed3, 0, "completed same-stat main.tex change must short-circuit before large.tex");

    let (same_stat_uncompleted, _) =
        baseline2.check_changes_against_completed_counting(&main_tex, |_| false);
    assert_eq!(
        same_stat_uncompleted,
        BaselineChangeCheck::Uncompleted(vec![main_tex.clone()])
    );

    let _ = std::fs::remove_dir_all(&root);
}

#[cfg(target_os = "linux")]
#[test]
fn cli_preview_watch_staggered_multi_path_deadlines_and_episode_cap() {
    use std::collections::BTreeSet;
    use std::time::{Duration, Instant};

    let a = PathBuf::from("/doc/a.tex");
    let b = PathBuf::from("/doc/b.tex");
    let mut watched = BTreeSet::new();
    watched.insert(a.clone());
    watched.insert(b.clone());

    let mut st = WatchEventState::default();
    let t0 = Instant::now();

    // Writer 1 modifies a.tex at t0.
    st.record_event_at(Some(a.clone()), libc::IN_MODIFY, &watched, t0);
    assert!(st.needs_coalesce());

    // Writer 2 modifies b.tex at t0 + 37ms; writer 1 closes a.tex at t0 + 37ms.
    let t37 = t0 + Duration::from_millis(37);
    st.record_event_at(Some(b.clone()), libc::IN_MODIFY, &watched, t37);
    st.record_event_at(Some(a.clone()), libc::IN_CLOSE_WRITE, &watched, t37);
    assert!(st.needs_coalesce());
    assert!(!st.is_ready_immediately());

    // At t0 + 55ms (past a.tex's original 50ms window!), b.tex must STILL have
    // its own remaining grace (until t0 + 87ms) and must NOT expire early.
    assert!(!st.expire_deadlines(t0 + Duration::from_millis(55)));
    assert!(st.needs_coalesce());

    // When writer 2 closes b.tex at t0 + 80ms, readiness becomes immediate.
    let t80 = t0 + Duration::from_millis(80);
    st.record_event_at(Some(b.clone()), libc::IN_CLOSE_WRITE, &watched, t80);
    assert!(st.is_ready_immediately());
    assert!(!st.needs_coalesce());

    // Staggered writes across many files must still be hard-capped at
    // MAX_TOTAL_COALESCE_MS (250ms) so rendering can never be starved.
    let mut many_watched = BTreeSet::new();
    let files: Vec<PathBuf> = (0..8)
        .map(|i| PathBuf::from(format!("/doc/f{i}.tex")))
        .collect();
    for f in &files {
        many_watched.insert(f.clone());
    }
    let mut st_cap = WatchEventState::default();
    for (i, f) in files.iter().enumerate() {
        let ti = t0 + Duration::from_millis((i as u64) * 35);
        st_cap.record_event_at(Some(f.clone()), libc::IN_MODIFY, &many_watched, ti);
    }
    assert!(!st_cap.expire_deadlines(t0 + Duration::from_millis(240)));
    assert!(st_cap.expire_deadlines(t0 + Duration::from_millis(250)));
    assert!(!st_cap.needs_coalesce());
}

#[cfg(target_os = "linux")]
#[test]
fn cli_preview_watch_modify_after_close_reenters_bounded_coalesce() {
    use std::collections::BTreeSet;
    use std::time::{Duration, Instant};

    let b = PathBuf::from("/doc/b.tex");
    let mut watched = BTreeSet::new();
    watched.insert(b.clone());

    let mut st = WatchEventState::default();
    let t0 = Instant::now();

    // If an IN_MODIFY follows an earlier IN_CLOSE_WRITE in the same drain
    // (e.g., an active writer writes right after an older fd closed), the path
    // leaves `completed` and re-enters bounded per-path coalescing.
    st.record_event_at(Some(b.clone()), libc::IN_CLOSE_WRITE, &watched, t0);
    assert!(st.is_ready_immediately());
    st.record_event_at(Some(b.clone()), libc::IN_MODIFY, &watched, t0);
    assert!(!st.is_ready_immediately());
    assert!(st.needs_coalesce());

    // Repeated IN_MODIFY chatter on the same path must not push its deadline
    // past the original 50ms grace.
    for ms in [10u64, 20, 30, 40] {
        st.record_event_at(
            Some(b.clone()),
            libc::IN_MODIFY,
            &watched,
            t0 + Duration::from_millis(ms),
        );
    }
    assert!(!st.expire_deadlines(t0 + Duration::from_millis(49)));
    assert!(st.expire_deadlines(t0 + Duration::from_millis(50)));
    assert!(!st.needs_coalesce());

    // Final IN_CLOSE_WRITE settles immediately with zero extra wait.
    let t60 = t0 + Duration::from_millis(60);
    st.record_event_at(Some(b.clone()), libc::IN_MODIFY, &watched, t60);
    st.record_event_at(Some(b.clone()), libc::IN_CLOSE_WRITE, &watched, t60);
    assert!(st.is_ready_immediately());
}

#[cfg(target_os = "linux")]
#[test]
fn cli_preview_page_only_save_during_png_preparation_refuses_rename_and_rerenders() {
    let Some(format) = require_format() else {
        return;
    };
    assert!(Path::new(PDFTOPPM).is_file(), "pdftoppm missing at {PDFTOPPM}");

    let root = scratch("cli-preview-page-only-before-rename");
    let template = build_article_template(&format, &root);
    let doc_dir = root.join("doc");
    let out_dir = root.join("out");
    std::fs::create_dir_all(&out_dir).unwrap();
    copy_tree_preserving(&template, &doc_dir);

    let output_png = out_dir.join("page2.png");
    let worker_bin = resolve_worker_binary();
    let using_warm_worker = worker_bin.is_some();

    let mut raw_args = vec![
        "--watch".to_string(),
        "--page-only".to_string(),
        "--fmt".to_string(),
        format.display().to_string(),
        "--page".to_string(),
        "2".to_string(),
        "--dpi".to_string(),
        "120".to_string(),
        "--output".to_string(),
        output_png.display().to_string(),
    ];
    if let Some(worker) = worker_bin.as_deref() {
        raw_args.push("--worker".to_string());
        raw_args.push(worker.display().to_string());
    }
    raw_args.push("main.tex".to_string());
    let opts = match parse_preview_args(&raw_args).expect("parse opts") {
        ParsedCliAction::Run(opts) => opts,
        ParsedCliAction::Help => panic!("unexpected help"),
    };
    let config = PreviewConfig::resolve(opts, &doc_dir).expect("resolve config");
    let mut runner = PreviewRunner::new(config).expect("create page-only runner");
    let mut watch = WatchLoopState::new(runner.main_entry_path().to_path_buf());

    match watch.run_initial(&mut runner) {
        WatchStepOutcome::Ok(rep) => assert_eq!(rep.mode, PreviewMode::Fresh),
        other => panic!("expected Ok initial render, got {other:?}"),
    }
    let png_v0 = std::fs::read(&output_png).expect("read png v0");

    // Write edit v1, and inject concurrent save v2 AFTER PNG encoding + staging
    // temp-file write, immediately BEFORE rename(2).
    let main_path = doc_dir.join("main.tex");
    let edit_v1 = ARTICLE_SOURCE.replace(ORIGINAL_MARKER, EDITED_MARKERS[0]);
    let edit_v2 = ARTICLE_SOURCE.replace(ORIGINAL_MARKER, EDITED_MARKERS[1]);
    std::fs::write(&main_path, &edit_v1).unwrap();

    let main_for_hook = main_path.clone();
    let edit_v2_for_hook = edit_v2.clone();
    runner.set_on_before_page_only_rename(Some(Box::new(move || {
        std::fs::write(&main_for_hook, &edit_v2_for_hook).expect("concurrent save during PNG prep");
    })));

    match watch.run_next_step(&mut runner) {
        WatchStepOutcome::Error {
            error: PreviewRunError::PageOnlyFreshness(_),
            superseded_by_concurrent_edit: true,
            ..
        } => {}
        other => panic!("expected superseded PageOnlyFreshness before rename, got {other:?}"),
    }
    assert_eq!(
        std::fs::read(&output_png).unwrap(),
        png_v0,
        "stale staged PNG must not overwrite prior published PNG"
    );
    let leftover_tmps: Vec<_> = std::fs::read_dir(&out_dir)
        .unwrap()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_name().to_string_lossy().ends_with(".tmp"))
        .collect();
    assert!(
        leftover_tmps.is_empty(),
        "rejected staging temp file must be cleaned up: {leftover_tmps:?}"
    );
    assert!(watch.has_pending_change());

    // Next watch step cleanly renders and publishes v2.
    match watch.run_next_step(&mut runner) {
        WatchStepOutcome::Ok(rep) => {
            assert_eq!(rep.mode, PreviewMode::PageOnly);
            assert_eq!(rep.checkpoint_pages, Some(1));
        }
        other => panic!("expected clean PageOnly rerender for v2, got {other:?}"),
    }
    assert!(!watch.has_pending_change());
    let oracle_v2 = run_clean_oracle(&format, &doc_dir, &root, "oracle-po-before-rename-v2");
    let oracle_v2_rgb = oracle_full_page_rgb(&oracle_v2.pdf_bytes, 2, 120, &root.join("opbr2.pdf"));
    assert_png_matches_oracle(&output_png, &oracle_v2_rgb, using_warm_worker, "before-rename v2");

    runner.shutdown().expect("shutdown");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn cli_preview_viewport_arg_parsing_and_geometry_refusal() {
    use crate::session::preview_raster::{PixelViewport, PreviewRasterRequest};

    // Absent flag defaults to full-page.
    let opts_full = match parse_preview_args(&s(&["--fmt", "pdflatex.lfmt", "paper.tex"]))
        .expect("parse full-page args")
    {
        ParsedCliAction::Run(opts) => opts,
        ParsedCliAction::Help => panic!("unexpected help"),
    };
    assert_eq!(opts_full.viewport, None);

    // Both `--viewport X,Y,W,H` and `--viewport=X,Y,W,H` parse cleanly.
    let opts_sep = match parse_preview_args(&s(&[
        "--fmt",
        "pdflatex.lfmt",
        "--dpi",
        "150",
        "--viewport",
        "150,700,900,600",
        "paper.tex",
    ]))
    .expect("parse --viewport X,Y,W,H")
    {
        ParsedCliAction::Run(opts) => opts,
        ParsedCliAction::Help => panic!("unexpected help"),
    };
    assert_eq!(
        opts_sep.viewport,
        Some(PixelViewport {
            x: 150,
            y: 700,
            width: 900,
            height: 600,
        })
    );

    let opts_eq = match parse_preview_args(&s(&[
        "--fmt=pdflatex.lfmt",
        "--viewport=0,0,640,480",
        "paper.tex",
    ]))
    .expect("parse --viewport=X,Y,W,H")
    {
        ParsedCliAction::Run(opts) => opts,
        ParsedCliAction::Help => panic!("unexpected help"),
    };
    assert_eq!(
        opts_eq.viewport,
        Some(PixelViewport {
            x: 0,
            y: 0,
            width: 640,
            height: 480,
        })
    );

    // Wrong syntax, zero dimensions, signed/float values, or limit violations are refused.
    for bad in [
        "",
        "10,20,30",
        "10,20,30,40,50",
        "10,20,30,",
        "-1,0,100,100",
        "+1,0,100,100",
        "0,0,100.5,100",
        "0,0, 100,100",
        "0,0,0,100",
        "0,0,100,0",
        "2147483647,0,1,1",
        "0,2147483647,1,1",
        "0,0,8193,10",
        "0,0,10,8193",
        "0,0,5000,5000",
    ] {
        let err = parse_preview_args(&s(&["--fmt", "pdflatex.lfmt", "--viewport", bad, "paper.tex"]))
            .expect_err(&format!("expected --viewport {bad:?} to be rejected"));
        assert!(
            err.contains("--viewport") || err.contains("viewport"),
            "unexpected error for {bad:?}: {err}"
        );
    }
    assert!(parse_preview_args(&s(&["--fmt", "pdflatex.lfmt", "paper.tex", "--viewport"])).is_err());

    // Direct PreviewConfig::resolve also enforces viewport geometry bounds and builds
    // the expected PreviewRasterRequest.
    let root = scratch("cli-preview-viewport-resolve");
    let fmt = root.join("pdflatex.lfmt");
    let tex = root.join("paper.tex");
    std::fs::write(&fmt, b"dummy").unwrap();
    std::fs::write(&tex, b"dummy").unwrap();

    let mut bad_opts = opts_eq.clone();
    bad_opts.format = fmt.display().to_string();
    bad_opts.source = "paper.tex".to_string();
    bad_opts.viewport = Some(PixelViewport {
        x: 0,
        y: 0,
        width: 0,
        height: 100,
    });
    assert!(PreviewConfig::resolve(bad_opts, &root).is_err());

    let mut good_opts = opts_sep;
    good_opts.format = fmt.display().to_string();
    good_opts.source = "paper.tex".to_string();
    let cfg = PreviewConfig::resolve(good_opts, &root).expect("resolve valid viewport");
    assert_eq!(
        cfg.raster_request(),
        PreviewRasterRequest::viewport(
            150,
            PixelViewport {
                x: 150,
                y: 700,
                width: 900,
                height: 600,
            }
        )
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[cfg(target_os = "linux")]
fn crop_rgb_slice(full: &[u8], full_w: u32, x: u32, y: u32, w: u32, h: u32) -> Vec<u8> {
    let mut out = Vec::with_capacity((w * h * 3) as usize);
    for row in y..(y + h) {
        let start = ((row * full_w + x) * 3) as usize;
        let end = start + (w * 3) as usize;
        out.extend_from_slice(&full[start..end]);
    }
    out
}

#[cfg(target_os = "linux")]
#[inline(never)]
fn resolve_viewport_test_config(
    format: &Path,
    doc_dir: &Path,
    extra: &[&str],
    out: &Path,
) -> PreviewConfig {
    let mut args = vec![
        "--fmt".to_string(),
        format.display().to_string(),
        "--page".to_string(),
        "2".to_string(),
        "--dpi".to_string(),
        "150".to_string(),
        "--output".to_string(),
        out.display().to_string(),
    ];
    args.extend(extra.iter().map(|s| (*s).to_string()));
    args.push("main.tex".to_string());
    let opts = match parse_preview_args(&args).expect("parse preview args") {
        ParsedCliAction::Run(o) => o,
        ParsedCliAction::Help => panic!("unexpected help"),
    };
    PreviewConfig::resolve(opts, doc_dir).expect("resolve preview config")
}

#[cfg(target_os = "linux")]
#[inline(never)]
fn run_single_shot_preview_status(
    format: &Path,
    doc_dir: &Path,
    extra: &[&str],
    out: &Path,
) -> String {
    let mut runner = Box::new(
        PreviewRunner::new(resolve_viewport_test_config(format, doc_dir, extra, out))
            .expect("create single-shot viewport runner"),
    );
    let rep = runner.render_revision().expect("render single-shot page");
    let line = rep.format_status_line();
    runner.shutdown().expect("shutdown single-shot runner");
    line
}

#[cfg(target_os = "linux")]
#[inline(never)]
fn verify_viewport_oob_refusal(format: &Path, doc_dir: &Path, crop_png: &Path) {
    use crate::session::preview_raster::PreviewRasterError;

    let prior_bytes = std::fs::read(crop_png).expect("read prior crop png");
    let mut oob_runner = Box::new(
        PreviewRunner::new(resolve_viewport_test_config(
            format,
            doc_dir,
            &["--viewport", "1000,1500,600,400"],
            crop_png,
        ))
        .expect("oob runner"),
    );
    match oob_runner.render_revision() {
        Err(PreviewRunError::Raster(PreviewRasterError::InvalidGeometry(_))) => {}
        other => panic!("expected InvalidGeometry for out-of-bounds viewport, got {other:?}"),
    }
    oob_runner.shutdown().expect("shutdown oob runner");
    assert_eq!(
        std::fs::read(crop_png).unwrap(),
        prior_bytes,
        "out-of-bounds viewport error must leave prior PNG untouched"
    );
}

#[cfg(target_os = "linux")]
#[inline(never)]
fn verify_viewport_watch_page_only(
    format: &Path,
    root: &Path,
    doc_dir: &Path,
    out_dir: &Path,
    crop_decoded: &[u8],
) {
    let watch_png = out_dir.join("p2-watch-crop.png");
    let worker_bin = resolve_worker_binary();
    let using_warm_worker = worker_bin.is_some();
    let mut watch_args = vec![
        "--watch".to_string(),
        "--page-only".to_string(),
        "--fmt".to_string(),
        format.display().to_string(),
        "--page".to_string(),
        "2".to_string(),
        "--dpi".to_string(),
        "150".to_string(),
        "--viewport".to_string(),
        "150,300,600,400".to_string(),
        "--output".to_string(),
        watch_png.display().to_string(),
    ];
    if let Some(worker) = worker_bin.as_deref() {
        watch_args.push("--worker".to_string());
        watch_args.push(worker.display().to_string());
    }
    watch_args.push("main.tex".to_string());
    let watch_opts = match parse_preview_args(&watch_args).expect("parse watch viewport args") {
        ParsedCliAction::Run(o) => o,
        ParsedCliAction::Help => panic!("unexpected help"),
    };
    let watch_cfg = PreviewConfig::resolve(watch_opts, doc_dir).expect("resolve watch viewport");
    let mut runner = Box::new(PreviewRunner::new(watch_cfg).expect("create watch viewport runner"));
    let mut watch = WatchLoopState::new(runner.main_entry_path().to_path_buf());

    match watch.run_initial(&mut runner) {
        WatchStepOutcome::Ok(rep) => {
            assert_eq!(rep.mode, PreviewMode::Fresh);
            assert_eq!((rep.width, rep.height), (600, 400));
            assert!(rep.format_status_line().contains("viewport=150,300,600,400"));
        }
        other => panic!("expected Fresh initial viewport watch pass, got {other:?}"),
    }
    let (_, _, watch_v0_rgb) = decode_rgb_png(&std::fs::read(&watch_png).unwrap());
    if !using_warm_worker {
        assert_eq!(watch_v0_rgb, crop_decoded);
    } else {
        let oracle_v0 = run_clean_oracle(format, doc_dir, root, "oracle-vp-v0");
        let (ow, _, orgb) =
            oracle_full_page_rgb(&oracle_v0.pdf_bytes, 2, 150, &root.join("ovp0.pdf"));
        assert_eq!(watch_v0_rgb, crop_rgb_slice(&orgb, ow, 150, 300, 600, 400));
    }

    // Edit 1: modify page-2 marker text -> warm page-only rerender matches oracle crop.
    let main_path = doc_dir.join("main.tex");
    let edit_v1 = ARTICLE_SOURCE.replace(ORIGINAL_MARKER, EDITED_MARKERS[0]);
    std::fs::write(&main_path, &edit_v1).unwrap();
    match watch.run_next_step(&mut runner) {
        WatchStepOutcome::Ok(rep) => {
            assert_eq!(rep.mode, PreviewMode::PageOnly);
            assert!(!rep.raster_cache_hit);
            assert!(rep.wrote_output);
            assert_eq!((rep.width, rep.height), (600, 400));
        }
        other => panic!("expected PageOnly viewport rerender, got {other:?}"),
    }
    let oracle_v1 = run_clean_oracle(format, doc_dir, root, "oracle-vp-v1");
    let (ow1, _, orgb1) =
        oracle_full_page_rgb(&oracle_v1.pdf_bytes, 2, 150, &root.join("ovp1.pdf"));
    let (ww1, wh1, watch_v1_rgb) = decode_rgb_png(&std::fs::read(&watch_png).unwrap());
    assert_eq!((ww1, wh1), (600, 400));
    assert_eq!(watch_v1_rgb, crop_rgb_slice(&orgb1, ow1, 150, 300, 600, 400));

    // Edit 2: comment-only edit -> viewport-keyed cache hit, wrote_output=false.
    let edit_v2 = format!("{edit_v1}\n% viewport cache-hit comment\n");
    std::fs::write(&main_path, &edit_v2).unwrap();
    match watch.run_next_step(&mut runner) {
        WatchStepOutcome::Ok(rep) => {
            assert_eq!(rep.mode, PreviewMode::PageOnly);
            assert!(rep.raster_cache_hit);
            assert!(!rep.wrote_output);
            assert_eq!((rep.width, rep.height), (600, 400));
        }
        other => panic!("expected PageOnly viewport cache hit, got {other:?}"),
    }

    runner.shutdown().expect("shutdown watch viewport runner");
}

#[cfg(target_os = "linux")]
#[test]
fn cli_preview_viewport_crop_parity_bounds_refusal_and_watch() {
    let Some(format) = require_format() else {
        return;
    };
    assert!(Path::new(PDFTOPPM).is_file(), "pdftoppm missing at {PDFTOPPM}");

    let root = scratch("cli-preview-viewport-e2e");
    let template = build_article_template(&format, &root);
    let doc_dir = root.join("doc");
    let out_dir = root.join("out");
    std::fs::create_dir_all(&out_dir).unwrap();
    copy_tree_preserving(&template, &doc_dir);

    // 1. Single-shot pdftoppm subprocess: full-page vs `--viewport 150,300,600,400` exact crop parity.
    let full_png = out_dir.join("p2-full.png");
    let crop_png = out_dir.join("p2-crop.png");
    let full_line = run_single_shot_preview_status(&format, &doc_dir, &[], &full_png);
    assert!(!full_line.contains("viewport="));

    let crop_line = run_single_shot_preview_status(
        &format,
        &doc_dir,
        &["--viewport", "150,300,600,400"],
        &crop_png,
    );
    assert!(
        crop_line.contains("viewport=150,300,600,400 size=600x400"),
        "expected viewport and crop size in status line: {crop_line}"
    );

    let (fw, fh, full_rgb) = decode_rgb_png(&std::fs::read(&full_png).expect("read full png"));
    let (cw, ch, crop_decoded) = decode_rgb_png(&std::fs::read(&crop_png).expect("read crop png"));
    assert_eq!((cw, ch), (600, 400));
    assert!(150 + cw <= fw && 300 + ch <= fh);
    assert_eq!(
        crop_decoded,
        crop_rgb_slice(&full_rgb, fw, 150, 300, 600, 400),
        "single-shot pdftoppm viewport PNG must match exact full-page pixel slice"
    );

    // 2. Out-of-page-bounds geometry is refused without overwriting prior PNG.
    verify_viewport_oob_refusal(&format, &doc_dir, &crop_png);

    // 3. Iterative `--watch --page-only --viewport` (using warm worker when available):
    //    verifies warm edits update cropped PNG pixels identically to full-page crop,
    //    and no-op edits hit the viewport-keyed raster cache without rewriting the PNG.
    verify_viewport_watch_page_only(&format, &root, &doc_dir, &out_dir, &crop_decoded);

    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn cli_preview_compact_png_encoding_matches_rgba_across_gray_and_color() {
    let mut cache = PngDeflateCache::new();
    // Non-multiple-of-8 width and >16 rows so sampled probe, 8-pixel white fast
    // path, tail pixels, and unsampled color rows are all exercised.
    let width = 19u32;
    let height = 35u32;
    let n = (width * height) as usize;

    // 1. Monochrome image (mostly white with dark ink pixels across rows).
    let mut gray = vec![255u8; n];
    gray[0] = 0;
    gray[18] = 42;
    gray[19 * 17 + 11] = 128;
    gray[n - 1] = 7;
    let mut gray_rgb = Vec::with_capacity(n * 3);
    let mut gray_rgba = Vec::with_capacity(n * 4);
    for &g in &gray {
        gray_rgb.extend_from_slice(&[g, g, g]);
        gray_rgba.extend_from_slice(&[g, g, g, 255]);
    }
    let expected_png = encode_rgba_as_rgb_png(width, height, &gray_rgba).expect("rgba gray png");
    let (_, _, expected_rgb) = decode_rgb_png(&expected_png);
    assert_eq!(expected_rgb, gray_rgb);

    let from_gray8 = PreviewRasterResult {
        width,
        height,
        dpi: 150,
        region: PreviewRasterRegion::FullPage,
        rgba: Vec::new(),
        compact: Some(PreviewCompactPixels::Gray8(gray.clone())),
    };
    let png_gray8 = encode_preview_raster_as_png(&from_gray8, &mut cache).expect("gray8 png");
    assert_eq!(png_gray8[25], 0, "Gray8 must emit PNG color type 0");
    assert_eq!(decode_rgb_png(&png_gray8), (width, height, gray_rgb.clone()));

    let from_rgb_probe = PreviewRasterResult {
        width,
        height,
        dpi: 150,
        region: PreviewRasterRegion::FullPage,
        rgba: Vec::new(),
        compact: Some(PreviewCompactPixels::Rgb24 {
            bytes: gray_rgb.clone(),
            known_non_gray: false,
        }),
    };
    let png_rgb_probe =
        encode_preview_raster_as_png(&from_rgb_probe, &mut cache).expect("rgb24 gray png");
    assert_eq!(png_rgb_probe[25], 0, "monochrome RGB24 must emit PNG color type 0");
    assert_eq!(decode_rgb_png(&png_rgb_probe), (width, height, gray_rgb));

    // 2. Color image where the ONLY non-gray pixel sits on a non-sampled row (row 1).
    let mut color_rgb = vec![255u8; n * 3];
    let idx = (1 * (width as usize) + 13) * 3;
    color_rgb[idx] = 200;
    color_rgb[idx + 1] = 20;
    color_rgb[idx + 2] = 40;
    let mut color_rgba = Vec::with_capacity(n * 4);
    for px in color_rgb.chunks_exact(3) {
        color_rgba.extend_from_slice(&[px[0], px[1], px[2], 255]);
    }

    for known_non_gray in [false, true] {
        let frame = PreviewRasterResult {
            width,
            height,
            dpi: 150,
            region: PreviewRasterRegion::FullPage,
            rgba: Vec::new(),
            compact: Some(PreviewCompactPixels::Rgb24 {
                bytes: color_rgb.clone(),
                known_non_gray,
            }),
        };
        let png = encode_preview_raster_as_png(&frame, &mut cache).expect("color rgb24 png");
        assert_eq!(png[25], 2, "color RGB24 must emit PNG color type 2");
        assert_eq!(decode_rgb_png(&png), (width, height, color_rgb.clone()));
    }

    // 3. Reusing the same Deflate cache back on RGBA8888 stays exact.
    let from_rgba = PreviewRasterResult {
        width,
        height,
        dpi: 150,
        region: PreviewRasterRegion::FullPage,
        rgba: color_rgba,
        compact: None,
    };
    let png_rgba = encode_preview_raster_as_png(&from_rgba, &mut cache).expect("rgba color png");
    assert_eq!(png_rgba[25], 2);
    assert_eq!(decode_rgb_png(&png_rgba), (width, height, color_rgb));
}

#[cfg(target_os = "linux")]
#[test]
fn cli_preview_watch_local_includegraphics_uses_fast_path_and_invalidates_on_image_change() {
    use std::io::Write;
    use std::os::unix::fs::symlink;

    let Some(format) = require_format() else {
        return;
    };
    if !Path::new(PDFTOPPM).is_file() {
        return;
    }

    let push_chunk = |out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]| {
        out.extend_from_slice(&(data.len() as u32).to_be_bytes());
        out.extend_from_slice(kind);
        out.extend_from_slice(data);
        let mut crc = flate2::Crc::new();
        crc.update(kind);
        crc.update(data);
        out.extend_from_slice(&crc.sum().to_be_bytes());
    };
    let make_rgb_png = |r: u8, g: u8, b: u8| -> Vec<u8> {
        let mut raw = Vec::new();
        for _ in 0..24 {
            raw.push(0);
            for _ in 0..24 {
                raw.extend_from_slice(&[r, g, b]);
            }
        }
        let mut enc = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::fast());
        enc.write_all(&raw).unwrap();
        let idat = enc.finish().unwrap();
        let mut png = vec![137, 80, 78, 71, 13, 10, 26, 10];
        let mut ihdr = Vec::new();
        ihdr.extend_from_slice(&24u32.to_be_bytes());
        ihdr.extend_from_slice(&24u32.to_be_bytes());
        ihdr.extend_from_slice(&[8, 2, 0, 0, 0]);
        push_chunk(&mut png, b"IHDR", &ihdr);
        push_chunk(&mut png, b"IDAT", &idat);
        push_chunk(&mut png, b"IEND", &[]);
        png
    };

    let root = scratch("watch-local-includegraphics-fast");
    let doc_dir = root.join("doc");
    std::fs::create_dir_all(doc_dir.join("figures")).unwrap();
    std::fs::write(doc_dir.join("figures/plot.png"), make_rgb_png(20, 120, 220)).unwrap();
    let tex = |marker: &str| {
        format!(
            "\\documentclass{{article}}\n\
             \\usepackage{{graphicx}}\n\
             \\begin{{document}}\n\
             Page one intro.\n\
             \\clearpage\n\
             Page two {marker}.\n\
             \\includegraphics[width=1in]{{./figures/plot.png}}\n\
             \\end{{document}}\n"
        )
    };
    std::fs::write(doc_dir.join("main.tex"), tex("alpha")).unwrap();
    let out_png = root.join("preview.png");

    // Prime stable .aux once, then start watch runner.
    let mut runner = make_watch_runner(&format, &doc_dir, &out_png, 2, 72, None);
    let r1 = runner.render_revision().expect("rev 1");
    assert_eq!(r1.mode, PreviewMode::Fresh);
    if runner.needs_watch_pool_prime() {
        let _ = runner.run_watch_pool_prime().expect("pool prime");
    }

    // Ordinary body save after page 1 must take the fast retained path (not Rebuild).
    std::fs::write(doc_dir.join("main.tex"), tex("beta")).unwrap();
    let r2 = runner.render_revision().expect("rev 2");
    assert!(
        matches!(
            r2.mode,
            PreviewMode::Fast | PreviewMode::FastRefresh | PreviewMode::FastExact
        ),
        "expected fast warm mode for local includegraphics body save, got {:?} ({:?})",
        r2.mode,
        r2.rebuild_reason
    );
    let fast_png = std::fs::read(&out_png).unwrap();
    let fast_pdf = std::fs::read(doc_dir.join("main.pdf")).unwrap();

    // Mutating the local PNG on disk must invalidate and rebuild with updated pixels & PDF.
    std::fs::write(doc_dir.join("figures/plot.png"), make_rgb_png(220, 40, 30)).unwrap();
    let r3 = runner.render_revision().expect("rev 3");
    assert_eq!(r3.mode, PreviewMode::Rebuild);
    assert_eq!(r3.rebuild_reason, Some("dependency-changed"));
    let updated_png = std::fs::read(&out_png).unwrap();
    let updated_pdf = std::fs::read(doc_dir.join("main.pdf")).unwrap();
    assert_ne!(updated_png, fast_png, "edited local PNG must change rendered pixels");
    assert_ne!(updated_pdf, fast_pdf, "edited local PNG must change durable PDF");

    // Subsequent body edit after rebuild re-enters fast path cleanly.
    std::fs::write(doc_dir.join("main.tex"), tex("gamma")).unwrap();
    let r4 = runner.render_revision().expect("rev 4");
    assert!(
        matches!(
            r4.mode,
            PreviewMode::Fast | PreviewMode::FastRefresh | PreviewMode::FastExact
        ),
        "expected fast path after rebuilt baseline, got {:?} ({:?})",
        r4.mode,
        r4.rebuild_reason
    );

    // Local symlinked image must fail closed from the fast path and gracefully
    // fall back to a fresh rebuild (preserving success rather than erroring).
    let sym_dir = root.join("symdoc");
    std::fs::create_dir_all(&sym_dir).unwrap();
    std::fs::write(sym_dir.join("real.png"), make_rgb_png(40, 180, 60)).unwrap();
    symlink("real.png", sym_dir.join("link.png")).unwrap();
    let sym_tex = |marker: &str| {
        format!(
            "\\documentclass{{article}}\n\
             \\usepackage{{graphicx}}\n\
             \\begin{{document}}\n\
             Page one intro.\n\
             \\clearpage\n\
             Page two {marker}.\n\
             \\includegraphics[width=1in]{{link.png}}\n\
             \\end{{document}}\n"
        )
    };
    std::fs::write(sym_dir.join("main.tex"), sym_tex("one")).unwrap();
    let sym_out = root.join("sym.png");
    let mut sym_runner = make_watch_runner(&format, &sym_dir, &sym_out, 2, 72, None);
    let _ = sym_runner.render_revision().expect("sym rev 1");
    if sym_runner.needs_watch_pool_prime() {
        let _ = sym_runner.run_watch_pool_prime().expect("sym prime");
    }
    std::fs::write(sym_dir.join("main.tex"), sym_tex("two")).unwrap();
    let sr2 = sym_runner.render_revision().expect("sym rev 2 must rebuild cleanly");
    assert_eq!(sr2.mode, PreviewMode::Rebuild);
    assert_eq!(sr2.rebuild_reason, Some("nonadmissible"));

    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn watch_baseline_preserves_event_time_meta_probe_stat_without_post_failure_absorption() {
    let root = scratch("watch-baseline-meta-probe-stat");
    std::fs::create_dir_all(&root).unwrap();
    let main_tex = root.join("main.tex");
    let data_txt = root.join("data.txt");
    let sub_dir = root.join("sub");
    std::fs::create_dir_all(&sub_dir).unwrap();
    std::fs::write(&main_tex, b"main").unwrap();
    std::fs::write(&data_txt, b"data").unwrap();
    let orig_meta = std::fs::metadata(&data_txt).unwrap();
    let orig_mtime = orig_meta.modified().unwrap();
    let orig_mtime_sec = orig_mtime
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64;
    #[cfg(unix)]
    let orig_inode = {
        use std::os::unix::fs::MetadataExt;
        Some((orig_meta.dev(), orig_meta.ino()))
    };
    #[cfg(not(unix))]
    let orig_inode = None;

    // Pre-attempt snapshot only tracks main.tex (data.txt is newly discovered).
    let pre = DiskWatchSnapshot::capture(&main_tex, &[]);

    // 1. Newly probed size (4B), then file grows 4 -> 11B restoring mtime.
    std::fs::write(&data_txt, b"longer data").unwrap();
    let f = std::fs::OpenOptions::new().write(true).open(&data_txt).unwrap();
    f.set_times(std::fs::FileTimes::new().set_modified(orig_mtime)).unwrap();
    drop(f);
    let size_facts = AttemptWatchFacts {
        observed_inputs: vec![(
            data_txt.clone(),
            ObservedInputFact::Stat(ObservedStat {
                len: Some(4),
                mtime_sec: None,
                inode: orig_inode,
            }),
        )],
        own_written_paths: Vec::new(),
        stale_warm_local_world: false,
    };
    let size_base = WatchBaseline::after_attempt(&pre, &size_facts, &main_tex);
    assert!(
        !size_base.matches_current_disk(&main_tex),
        "event-time size=4 must detect 4->11 growth even with restored mtime"
    );

    // 2. Newly probed moddate (orig_mtime_sec), then mtime advances with same 4B len.
    std::fs::write(&data_txt, b"data").unwrap();
    let f = std::fs::OpenOptions::new().write(true).open(&data_txt).unwrap();
    f.set_times(
        std::fs::FileTimes::new()
            .set_modified(orig_mtime + std::time::Duration::from_secs(3600)),
    )
    .unwrap();
    drop(f);
    let mod_facts = AttemptWatchFacts {
        observed_inputs: vec![(
            data_txt.clone(),
            ObservedInputFact::Stat(ObservedStat {
                len: None,
                mtime_sec: Some(Some(orig_mtime_sec)),
                inode: orig_inode,
            }),
        )],
        own_written_paths: Vec::new(),
        stale_warm_local_world: false,
    };
    let mod_base = WatchBaseline::after_attempt(&pre, &mod_facts, &main_tex);
    assert!(
        !mod_base.matches_current_disk(&main_tex),
        "event-time moddate must detect mtime change"
    );

    // A pre-epoch fallback is a date observation, not a wildcard.
    #[cfg(unix)]
    {
        let file = std::fs::OpenOptions::new().write(true).open(&data_txt).unwrap();
        file.set_modified(std::time::UNIX_EPOCH - std::time::Duration::from_secs(86400))
            .unwrap();
        let mut fallback = mod_facts;
        fallback.observed_inputs[0].1 = ObservedInputFact::Stat(ObservedStat {
            len: None,
            mtime_sec: Some(None),
            inode: orig_inode,
        });
        let baseline = WatchBaseline::after_attempt(&pre, &fallback, &main_tex);
        assert!(baseline.matches_current_disk(&main_tex));
        file.set_modified(orig_mtime).unwrap();
        assert!(!baseline.matches_current_disk(&main_tex));
    }

    // 3. Directory moddate probe settles when unchanged and detects mtime change.
    let sub_mtime = std::fs::metadata(&sub_dir).unwrap().modified().unwrap();
    let sub_mtime_sec = sub_mtime
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64;
    let dir_facts = AttemptWatchFacts {
        observed_inputs: vec![(
            sub_dir.clone(),
            ObservedInputFact::Stat(ObservedStat {
                len: None,
                mtime_sec: Some(Some(sub_mtime_sec)),
                inode: None,
            }),
        )],
        own_written_paths: Vec::new(),
        stale_warm_local_world: false,
    };
    let dir_base = WatchBaseline::after_attempt(&pre, &dir_facts, &main_tex);
    assert!(dir_base.matches_current_disk(&main_tex));
    let _ = std::fs::write(sub_dir.join("touch.txt"), b"x");
    let f = std::fs::File::open(&sub_dir).unwrap();
    let _ = f.set_times(
        std::fs::FileTimes::new()
            .set_modified(sub_mtime + std::time::Duration::from_secs(120)),
    );
    drop(f);
    assert!(
        !dir_base.matches_current_disk(&main_tex),
        "directory moddate change must be detected"
    );

    // 4. Stale warm local world flag marks pending change even when tracked stats match.
    let stale_facts = AttemptWatchFacts {
        observed_inputs: Vec::new(),
        own_written_paths: Vec::new(),
        stale_warm_local_world: true,
    };
    let stale_base = WatchBaseline::after_attempt(&pre, &stale_facts, &main_tex);
    assert!(!stale_base.matches_current_disk(&main_tex));

    let _ = std::fs::remove_dir_all(&root);
}

#[cfg(target_os = "linux")]
#[test]
fn cli_preview_watch_new_local_scalar_probe_mid_render_race_recovers_in_both_modes() {
    let Some(format) = require_format() else {
        return;
    };
    if !Path::new(PDFTOPPM).is_file() {
        return;
    }

    for page_only in [false, true] {
        for scenario in ["new-len-size", "mtime-on-size", "moddate", "dir-moddate", "alias-and-parent"] {
            let root = scratch(&format!(
                "watch-scalar-race-{}-{scenario}",
                if page_only { "po" } else { "committed" }
            ));
            let doc_dir = root.join("doc");
            let sub_dir = doc_dir.join("sub");
            std::fs::create_dir_all(&sub_dir).unwrap();
            let dep = doc_dir.join("data.txt");
            std::fs::write(&dep, b"data").unwrap();
            std::fs::write(doc_dir.join("main.aux"), b"\\relax \n\\gdef \\@abspage@last{2}\n")
                .unwrap();

            let make_tex = |marker: &str, expr: &str| {
                format!(
                    "\\documentclass{{article}}\n\
                     \\begin{{document}}\n\
                     Page one.\n\
                     \\clearpage\n\
                     Page two {marker}. Val [{expr}].\n\
                     \\end{{document}}\n"
                )
            };
            std::fs::write(doc_dir.join("main.tex"), make_tex("initial", "None")).unwrap();
            let out_png = root.join("preview.png");

            let mut raw_args = vec![
                "--watch".to_string(),
                "--fmt".to_string(),
                format.display().to_string(),
                "--page".to_string(),
                "2".to_string(),
                "--dpi".to_string(),
                "72".to_string(),
                "--output".to_string(),
                out_png.display().to_string(),
                "main.tex".to_string(),
            ];
            if page_only {
                raw_args.insert(1, "--page-only".to_string());
            }
            let opts = match parse_preview_args(&raw_args).expect("parse") {
                ParsedCliAction::Run(o) => o,
                ParsedCliAction::Help => panic!("help"),
            };
            let cfg = PreviewConfig::resolve(opts, &doc_dir).expect("cfg");
            let mut runner = PreviewRunner::new(cfg).expect("runner");
            let mut watch = WatchLoopState::new(runner.main_entry_path().to_path_buf());

            match watch.run_initial(&mut runner) {
                WatchStepOutcome::Ok(rep) => assert_eq!(rep.mode, PreviewMode::Fresh),
                other => panic!("{scenario}/{page_only}: initial failed: {other:?}"),
            }
            assert!(!watch.has_pending_change());
            let png_v0 = std::fs::read(&out_png).unwrap();
            let pdf_v0 = std::fs::read(doc_dir.join("main.pdf")).unwrap();

            if scenario == "alias-and-parent" {
                // 1) `./data.txt` (CurDir alias) runs on fast/page-only path.
                std::fs::write(
                    doc_dir.join("main.tex"),
                    make_tex("curdir", "\\pdffilesize{./data.txt}"),
                )
                .unwrap();
                match watch.run_next_step(&mut runner) {
                    WatchStepOutcome::Ok(rep) => {
                        if page_only {
                            assert!(matches!(
                                rep.mode,
                                PreviewMode::PageOnly | PreviewMode::PageOnlyExact
                            ));
                        } else {
                            assert!(matches!(
                                rep.mode,
                                PreviewMode::Fast
                                    | PreviewMode::FastExact
                                    | PreviewMode::FastRefresh
                            ));
                        }
                    }
                    other => panic!("curdir alias should use fast path: {other:?}"),
                }
                assert!(!watch.has_pending_change());

                // 2) `sub/../data.txt` (ParentDir spelling) falls back cleanly to
                //    nonadmissible fresh rebuild (never terminal error) and tracks data.txt.
                std::fs::write(
                    doc_dir.join("main.tex"),
                    make_tex("parent", "\\pdffilesize{sub/../data.txt}"),
                )
                .unwrap();
                match watch.run_next_step(&mut runner) {
                    WatchStepOutcome::Ok(rep) => {
                        assert_eq!(rep.mode, PreviewMode::Rebuild);
                        assert_eq!(rep.rebuild_reason, Some("nonadmissible"));
                    }
                    other => panic!("parent spelling should rebuild cleanly: {other:?}"),
                }
                assert!(!watch.has_pending_change());

                // 3) Mutating data.txt afterwards is detected via canonical dependency tracking.
                std::fs::write(&dep, b"longer data").unwrap();
                assert!(
                    watch.has_pending_change(),
                    "canonical target data.txt must be watched after sub/../data.txt"
                );
                match watch.run_next_step(&mut runner) {
                    WatchStepOutcome::Ok(_) => {}
                    other => panic!("data.txt update after parent probe failed: {other:?}"),
                }
                assert!(!watch.has_pending_change());
                let _ = std::fs::remove_dir_all(&root);
                continue;
            }

            let expr = match scenario {
                "new-len-size" | "mtime-on-size" => "\\pdffilesize{data.txt}",
                "moddate" => "\\pdffilemoddate{data.txt}",
                "dir-moddate" => "\\pdffilemoddate{sub}",
                _ => unreachable!(),
            };
            std::fs::write(doc_dir.join("main.tex"), make_tex("edited", expr)).unwrap();

            // Inject mid-render mutation after TeX probed the dependency and before publish.
            let dep_hook = dep.clone();
            let sub_hook = sub_dir.clone();
            let scenario_owned = scenario.to_string();
            let mutate = move || match scenario_owned.as_str() {
                "new-len-size" => {
                    let orig_mtime = std::fs::metadata(&dep_hook).unwrap().modified().unwrap();
                    std::fs::write(&dep_hook, b"longer data").unwrap();
                    let f = std::fs::OpenOptions::new().write(true).open(&dep_hook).unwrap();
                    f.set_times(std::fs::FileTimes::new().set_modified(orig_mtime))
                        .unwrap();
                }
                "mtime-on-size" | "moddate" => {
                    let orig_mtime = std::fs::metadata(&dep_hook).unwrap().modified().unwrap();
                    let f = std::fs::OpenOptions::new().write(true).open(&dep_hook).unwrap();
                    f.set_times(
                        std::fs::FileTimes::new()
                            .set_modified(orig_mtime + std::time::Duration::from_secs(3600)),
                    )
                    .unwrap();
                }
                "dir-moddate" => {
                    let orig_mtime = std::fs::metadata(&sub_hook).unwrap().modified().unwrap();
                    let f = std::fs::File::open(&sub_hook).unwrap();
                    let _ = f.set_times(
                        std::fs::FileTimes::new()
                            .set_modified(orig_mtime + std::time::Duration::from_secs(3600)),
                    );
                }
                _ => unreachable!(),
            };
            if page_only {
                runner.set_on_before_page_only_rename(Some(Box::new(mutate)));
            } else {
                runner.set_on_after_raster_before_tail(Some(Box::new(mutate)));
            }

            // Step 1: stale publication MUST be refused, prior outputs preserved,
            // AND watch MUST report superseded + pending change for immediate retry.
            match watch.run_next_step(&mut runner) {
                WatchStepOutcome::Error {
                    error: PreviewRunError::TailCommit(_) | PreviewRunError::PageOnlyFreshness(_),
                    superseded_by_concurrent_edit: true,
                    ..
                } => {}
                other => panic!(
                    "{scenario}/{page_only}: expected superseded freshness/commit refusal, got {other:?}"
                ),
            }
            assert_eq!(
                std::fs::read(&out_png).unwrap(),
                png_v0,
                "{scenario}/{page_only}: prior PNG must survive refused publication"
            );
            assert_eq!(
                std::fs::read(doc_dir.join("main.pdf")).unwrap(),
                pdf_v0,
                "{scenario}/{page_only}: prior PDF must survive refused publication"
            );
            assert!(
                watch.has_pending_change(),
                "{scenario}/{page_only}: watch must schedule immediate recovery retry"
            );

            // Step 2: retry publishes updated output cleanly and settles with ZERO spin!
            match watch.run_next_step(&mut runner) {
                WatchStepOutcome::Ok(_) => {}
                other => panic!("{scenario}/{page_only}: recovery retry failed: {other:?}"),
            }
            assert!(
                !watch.has_pending_change(),
                "{scenario}/{page_only}: recovered watch must settle without spinning"
            );
            let recovered_png = std::fs::read(&out_png).unwrap();
            assert_ne!(
                recovered_png, png_v0,
                "{scenario}/{page_only}: recovered PNG must reflect edited document"
            );

            // Step 3: existing dependency mutation after recovery is detected cleanly
            // AND stable TeX error settles once without spinning.
            if scenario == "new-len-size" {
                std::fs::write(&dep, b"even longer data!").unwrap();
                assert!(watch.has_pending_change());
                match watch.run_next_step(&mut runner) {
                    WatchStepOutcome::Ok(_) => {}
                    other => panic!("existing dep update failed: {other:?}"),
                }
                assert!(!watch.has_pending_change());

                // Stable TeX error must not spin.
                std::fs::write(doc_dir.join("main.tex"), make_tex("broken", "\\badcmd")).unwrap();
                match watch.run_next_step(&mut runner) {
                    WatchStepOutcome::Error {
                        error: PreviewRunError::TexError(_),
                        superseded_by_concurrent_edit: false,
                        ..
                    } => {}
                    other => panic!("expected stable TexError, got {other:?}"),
                }
                assert!(!watch.has_pending_change(), "stable error must not spin");
            }

            let _ = std::fs::remove_dir_all(&root);
        }
    }
}

#[cfg(target_os = "linux")]
#[test]
fn complete_watch_endpreamble_best_effort_staging_avoids_retry_and_no_unread_suffix_failure() {
    let Some(format) = require_format() else {
        return;
    };
    let root = scratch("complete-watch-endpreamble-best-effort");
    let worker_bin = resolve_worker_binary();
    let using_warm_worker = worker_bin.is_some();

    // 1. Multi-file \input document spanning pages 1..2, previewing page 2:
    //    both p1 (pre_target) and p2 (target_page) pause inside body.tex
    //    (MalformedMainPrefix). Complete watch must finish in one pass from
    //    EndPreamble without discarding owner or promoting [EndPreamble] alone,
    //    match clean oracle byte-for-byte, and still fail closed on concurrent edits.
    {
        let doc_dir = root.join("multifile_doc");
        let out_dir = root.join("multifile_out");
        std::fs::create_dir_all(&doc_dir).unwrap();
        std::fs::create_dir_all(&out_dir).unwrap();
        std::fs::write(
            doc_dir.join("body.tex"),
            "Body page one.\n\\clearpage\nBody page two.\n\\clearpage\n",
        )
        .unwrap();
        let make_main = |tail: &str| {
            format!(
                "\\documentclass{{article}}\n\\begin{{document}}\nLead line.\n\\input{{body}}\n{tail}\n\\end{{document}}\n"
            )
        };
        std::fs::write(doc_dir.join("main.tex"), make_main("Initial tail.")).unwrap();
        // Prime .aux so fresh watch captures EndPreamble.
        let prime_png = out_dir.join("prime.png");
        let mut prime = make_watch_runner(&format, &doc_dir, &prime_png, 2, 120, worker_bin.as_deref());
        let _ = prime.render_revision().expect("prime multifile");
        drop(prime);

        let out_png = out_dir.join("p2.png");
        let mut runner = make_watch_runner(&format, &doc_dir, &out_png, 2, 120, worker_bin.as_deref());
        let r0 = runner.render_revision().expect("fresh multifile");
        assert_eq!(r0.mode, PreviewMode::Fresh);
        assert_eq!(runner.pool_len(), 1, "only EndPreamble is snapshotable");

        std::fs::write(doc_dir.join("main.tex"), make_main("Edited tail A.")).unwrap();
        let r1 = runner.render_revision().expect("warm multifile edit");
        assert_eq!(r1.mode, PreviewMode::Fast);
        assert_eq!(r1.checkpoint_pages, Some(0));
        assert_eq!(r1.pool_generation, Some(0));
        assert_eq!(runner.pool_len(), 1);
        let oracle = run_clean_oracle(&format, &doc_dir, &root, "mf-oracle-1");
        assert_eq!(std::fs::read(doc_dir.join("main.aux")).unwrap(), oracle.published["main.aux"]);
        let oracle_rgb = oracle_full_page_rgb(&oracle.pdf_bytes, 2, 120, &root.join("mf-o1.pdf"));
        assert_png_matches_oracle(&out_png, &oracle_rgb, using_warm_worker, "multifile edit");
        let committed_p2 = oracle_full_page_rgb(
            &std::fs::read(doc_dir.join("main.pdf")).unwrap(),
            2,
            120,
            &root.join("mf-c1.pdf"),
        );
        assert_eq!(committed_p2, oracle_rgb, "committed PDF page 2 must match oracle");

        // Concurrent edit before tail commit must still fail closed and preserve prior outputs.
        let png_before = std::fs::read(&out_png).unwrap();
        let pdf_before = std::fs::read(doc_dir.join("main.pdf")).unwrap();
        std::fs::write(doc_dir.join("main.tex"), make_main("Edited tail B.")).unwrap();
        let main_hook = doc_dir.join("main.tex");
        let stale_body = make_main("Concurrent tail C.");
        runner.set_on_after_raster_before_tail(Some(Box::new(move || {
            std::fs::write(&main_hook, &stale_body).unwrap();
        })));
        match runner.render_revision() {
            Err(PreviewRunError::TailCommit(_)) => {}
            other => panic!("expected TailCommit refusal on concurrent edit, got {other:?}"),
        }
        assert_eq!(std::fs::read(&out_png).unwrap(), png_before);
        assert_eq!(std::fs::read(doc_dir.join("main.pdf")).unwrap(), pdf_before);
    }

    // 2. Two-page single-file document previewing the last page (page 2):
    //    p2 has NoUnreadSuffix, while EndPreamble and p1 are snapshotable.
    //    An early edit on page 1 must NOT fail with TailCommit(NoUnreadSuffix);
    //    it must promote [EndPreamble, p1] to gen=1 so follow-up page-2 edits
    //    resume from p1 (gen=1).
    {
        let doc_dir = root.join("lastpage_doc");
        let out_dir = root.join("lastpage_out");
        std::fs::create_dir_all(&doc_dir).unwrap();
        std::fs::create_dir_all(&out_dir).unwrap();
        let make_doc = |p1: &str, p2: &str| {
            format!(
                "\\documentclass{{article}}\n\\begin{{document}}\nLead line.\n\n{p1}\n\\clearpage\n{p2}\n\\end{{document}}\n"
            )
        };
        std::fs::write(doc_dir.join("main.tex"), make_doc("Page one v0.", "Page two v0.")).unwrap();
        let prime_png = out_dir.join("prime.png");
        let mut prime = make_watch_runner(&format, &doc_dir, &prime_png, 2, 120, worker_bin.as_deref());
        let _ = prime.render_revision().expect("prime lastpage");
        drop(prime);

        let out_png = out_dir.join("p2.png");
        let mut runner = make_watch_runner(&format, &doc_dir, &out_png, 2, 120, worker_bin.as_deref());
        let r0 = runner.render_revision().expect("fresh lastpage");
        assert_eq!(r0.mode, PreviewMode::Fresh);
        assert_eq!(runner.pool_len(), 2, "expected [EndPreamble, p1]");

        // Edit page 1 -> selects EndPreamble, captures p1, skips p2 (NoUnreadSuffix), promotes gen=1!
        std::fs::write(doc_dir.join("main.tex"), make_doc("Page one v1.", "Page two v0.")).unwrap();
        let r1 = runner.render_revision().expect("early edit on last-page preview");
        assert_eq!(r1.mode, PreviewMode::FastRefresh);
        assert_eq!(r1.checkpoint_pages, Some(0));
        assert_eq!(r1.pool_generation, Some(1));
        assert_eq!(runner.pool_generation(), Some(1));
        let oracle1 = run_clean_oracle(&format, &doc_dir, &root, "lp-oracle-1");
        assert_eq!(std::fs::read(doc_dir.join("main.aux")).unwrap(), oracle1.published["main.aux"]);
        let oracle1_rgb = oracle_full_page_rgb(&oracle1.pdf_bytes, 2, 120, &root.join("lp-o1.pdf"));
        assert_png_matches_oracle(&out_png, &oracle1_rgb, using_warm_worker, "lastpage early edit");
        let committed1_p1 = oracle_full_page_rgb(
            &std::fs::read(doc_dir.join("main.pdf")).unwrap(),
            1,
            120,
            &root.join("lp-c1-p1.pdf"),
        );
        let oracle1_p1 = oracle_full_page_rgb(&oracle1.pdf_bytes, 1, 120, &root.join("lp-o1-p1.pdf"));
        assert_eq!(committed1_p1, oracle1_p1, "committed PDF page 1 must match oracle");

        // Follow-up edit on page 2 -> must hit refreshed p1 checkpoint at gen=1!
        std::fs::write(doc_dir.join("main.tex"), make_doc("Page one v1.", "Page two v2.")).unwrap();
        let r2 = runner.render_revision().expect("page-2 edit after gen=1 refresh");
        assert_eq!(r2.mode, PreviewMode::Fast);
        assert_eq!(r2.checkpoint_pages, Some(1));
        assert_eq!(r2.pool_generation, Some(1));
        let oracle2 = run_clean_oracle(&format, &doc_dir, &root, "lp-oracle-2");
        assert_eq!(std::fs::read(doc_dir.join("main.aux")).unwrap(), oracle2.published["main.aux"]);
        let oracle2_rgb = oracle_full_page_rgb(&oracle2.pdf_bytes, 2, 120, &root.join("lp-o2.pdf"));
        assert_png_matches_oracle(&out_png, &oracle2_rgb, using_warm_worker, "lastpage p2 gen1");
    }

    // 3. Single-page LaTeX document edited after line 1 (hits EndPreamble; p1 has NoUnreadSuffix):
    //    must commit cleanly with exact parity instead of failing with TailCommit(NoUnreadSuffix).
    {
        let doc_dir = root.join("onepage_doc");
        let out_dir = root.join("onepage_out");
        std::fs::create_dir_all(&doc_dir).unwrap();
        std::fs::create_dir_all(&out_dir).unwrap();
        let make_one = |line2: &str| {
            format!(
                "\\documentclass{{article}}\n\\begin{{document}}\nFirst line.\n\n{line2}\n\\end{{document}}\n"
            )
        };
        std::fs::write(doc_dir.join("main.tex"), make_one("Second line v0.")).unwrap();
        let prime_png = out_dir.join("prime.png");
        let mut prime = make_watch_runner(&format, &doc_dir, &prime_png, 1, 120, worker_bin.as_deref());
        let _ = prime.render_revision().expect("prime onepage");
        drop(prime);

        let out_png = out_dir.join("p1.png");
        let mut runner = make_watch_runner(&format, &doc_dir, &out_png, 1, 120, worker_bin.as_deref());
        let r0 = runner.render_revision().expect("fresh onepage");
        assert_eq!(r0.mode, PreviewMode::Fresh);

        std::fs::write(doc_dir.join("main.tex"), make_one("Second line v1.")).unwrap();
        let r1 = runner.render_revision().expect("warm edit on 1-page doc");
        assert_eq!(r1.mode, PreviewMode::Fast);
        assert_eq!(r1.checkpoint_pages, Some(0));
        assert_eq!(r1.pool_generation, Some(0));
        let oracle = run_clean_oracle(&format, &doc_dir, &root, "op-oracle-1");
        assert_eq!(std::fs::read(doc_dir.join("main.aux")).unwrap(), oracle.published["main.aux"]);
        let oracle_rgb = oracle_full_page_rgb(&oracle.pdf_bytes, 1, 120, &root.join("op-o1.pdf"));
        assert_png_matches_oracle(&out_png, &oracle_rgb, using_warm_worker, "onepage edit");
    }

    let _ = std::fs::remove_dir_all(&root);
}

#[cfg(target_os = "linux")]
#[test]
fn multifile_main_input_return_nested_edits_generation_invalidation_and_recovery() {
    let Some(format) = require_format() else {
        return;
    };
    let root = scratch("multifile-main-input-return");
    let worker_bin = resolve_worker_binary();
    let using_warm_worker = worker_bin.is_some();

    for page_only in [false, true] {
        let tag = if page_only { "po" } else { "complete" };
        let doc_dir = root.join(format!("doc_{tag}"));
        let out_dir = root.join(format!("out_{tag}"));
        std::fs::create_dir_all(&doc_dir).unwrap();
        std::fs::create_dir_all(&out_dir).unwrap();

        // Nested inputs: main.tex -> outer.tex -> inner.tex.
        // Page 1 ships inside inner.tex; page 2 ships inside outer.tex;
        // page 3 ships at \end{document} after outer.tex returns to main.tex.
        std::fs::write(
            doc_dir.join("inner.tex"),
            "Inner page one v0.\n\\clearpage\nInner page two lead.\n",
        )
        .unwrap();
        std::fs::write(
            doc_dir.join("outer.tex"),
            "\\input{inner}\nOuter page two v0.\n\\clearpage\nOuter page three lead.\n",
        )
        .unwrap();
        let make_main = |before: &str, after: &str| {
            format!(
                "\\documentclass{{article}}\n\\begin{{document}}\nLead line.\n\n{before}\n\\input{{outer}}\n{after}\n\\end{{document}}\n"
            )
        };
        std::fs::write(doc_dir.join("main.tex"), make_main("Before v0.", "After v0.")).unwrap();

        // Prime .aux so fresh watch captures EndPreamble + MainInputReturn(p2).
        let prime_png = out_dir.join("prime.png");
        let mut prime = make_watch_runner(&format, &doc_dir, &prime_png, 3, 120, worker_bin.as_deref());
        let _ = prime.render_revision().expect("prime nested multifile");
        drop(prime);

        let out_png = out_dir.join("p3.png");
        let mut raw_args = vec![
            "--watch".to_string(),
            "--fmt".to_string(),
            format.display().to_string(),
            "--page".to_string(),
            "3".to_string(),
            "--dpi".to_string(),
            "120".to_string(),
            "--output".to_string(),
            out_png.display().to_string(),
        ];
        if page_only {
            raw_args.push("--page-only".to_string());
        }
        if let Some(worker) = worker_bin.as_deref() {
            raw_args.push("--worker".to_string());
            raw_args.push(worker.display().to_string());
        }
        raw_args.push("main.tex".to_string());
        let opts = match parse_preview_args(&raw_args).expect("parse nested opts") {
            ParsedCliAction::Run(opts) => opts,
            ParsedCliAction::Help => panic!("unexpected help"),
        };
        let cfg = PreviewConfig::resolve(opts, &doc_dir).expect("resolve nested cfg");
        let mut runner = PreviewRunner::new(cfg).expect("nested runner");

        // 0. Fresh run captures [EndPreamble, MainInputReturn(p2)] (never mid-inner/outer).
        let r0 = runner.render_revision().expect("fresh nested");
        assert_eq!(r0.mode, PreviewMode::Fresh);
        assert_eq!(runner.pool_len(), 2, "{tag}: expected [EndPreamble, p2 MainInputReturn]");
        let pdf_after_fresh = std::fs::read(doc_dir.join("main.pdf")).unwrap();
        let aux_after_fresh = std::fs::read(doc_dir.join("main.aux")).unwrap();

        // 1. Main-source suffix edit AFTER \input{outer} -> resumes at MainInputReturn (p2)!
        std::fs::write(doc_dir.join("main.tex"), make_main("Before v0.", "After v1.")).unwrap();
        let r1 = runner.render_revision().expect("after-input suffix edit");
        assert_eq!(r1.checkpoint_pages, Some(2), "{tag}: must resume at p2 MainInputReturn");
        assert_eq!(
            r1.mode,
            if page_only { PreviewMode::PageOnly } else { PreviewMode::Fast }
        );
        let o1 = run_clean_oracle(&format, &doc_dir, &root, &format!("{tag}-o1"));
        let o1_rgb = oracle_full_page_rgb(&o1.pdf_bytes, 3, 120, &root.join(format!("{tag}-o1.pdf")));
        assert_png_matches_oracle(&out_png, &o1_rgb, using_warm_worker, &format!("{tag} after-input"));
        if page_only {
            assert_eq!(std::fs::read(doc_dir.join("main.pdf")).unwrap(), pdf_after_fresh);
            assert_eq!(std::fs::read(doc_dir.join("main.aux")).unwrap(), aux_after_fresh);
        } else {
            assert_eq!(std::fs::read(doc_dir.join("main.aux")).unwrap(), o1.published["main.aux"]);
        }

        // 2. Main-source edit BEFORE \input{outer} (in body) -> falls back to EndPreamble.
        //    In complete mode, promotes [EndPreamble, p2(MainInputReturn)] to gen=1!
        std::fs::write(doc_dir.join("main.tex"), make_main("Before v1.", "After v1.")).unwrap();
        let r2 = runner.render_revision().expect("before-input body edit");
        assert_eq!(r2.checkpoint_pages, Some(0), "{tag}: edit before \\input must use EndPreamble");
        if !page_only {
            assert_eq!(r2.mode, PreviewMode::FastRefresh);
            assert_eq!(r2.pool_generation, Some(1));
            assert_eq!(runner.pool_generation(), Some(1));
        } else {
            assert_eq!(r2.mode, PreviewMode::PageOnly);
            assert_eq!(std::fs::read(doc_dir.join("main.pdf")).unwrap(), pdf_after_fresh);
        }
        let o2 = run_clean_oracle(&format, &doc_dir, &root, &format!("{tag}-o2"));
        let o2_rgb = oracle_full_page_rgb(&o2.pdf_bytes, 3, 120, &root.join(format!("{tag}-o2.pdf")));
        assert_png_matches_oracle(&out_png, &o2_rgb, using_warm_worker, &format!("{tag} before-input"));

        // 3. Follow-up edit AFTER \input{outer} -> in complete mode hits gen=1 p2 MainInputReturn!
        std::fs::write(doc_dir.join("main.tex"), make_main("Before v1.", "After v2.")).unwrap();
        let r3 = runner.render_revision().expect("after-input gen1 edit");
        if !page_only {
            assert_eq!(r3.mode, PreviewMode::Fast);
            assert_eq!(r3.checkpoint_pages, Some(2));
            assert_eq!(r3.pool_generation, Some(1));
        } else {
            // page-only did not promote gen=1, so Before v1 still requires EndPreamble.
            assert_eq!(r3.checkpoint_pages, Some(0));
            assert_eq!(std::fs::read(doc_dir.join("main.pdf")).unwrap(), pdf_after_fresh);
        }

        // 4. Nested child input edit (inner.tex) -> MUST NOT reuse MainInputReturn; must rebuild!
        std::fs::write(
            doc_dir.join("inner.tex"),
            "Inner page one v1.\n\\clearpage\nInner page two lead.\n",
        )
        .unwrap();
        let r4 = runner.render_revision().expect("nested inner.tex edit");
        assert_eq!(r4.mode, PreviewMode::Rebuild, "{tag}: inner.tex edit must rebuild");
        assert_eq!(r4.rebuild_reason, Some("dependency-changed"));
        assert_eq!(runner.pool_len(), 2, "{tag}: rebuilt pool retains [EndPreamble, p2]");

        // 5. Outer child input edit (outer.tex, never observed before EndPreamble) ->
        //    MUST NOT reuse MainInputReturn (p2), safely reuses EndPreamble (p0) and
        //    reflects new text on page 3!
        std::fs::write(
            doc_dir.join("outer.tex"),
            "\\input{inner}\nOuter page two v1.\n\\clearpage\nOuter page three UPDATED.\n",
        )
        .unwrap();
        let r5 = runner.render_revision().expect("outer.tex edit");
        assert_eq!(
            r5.mode,
            if page_only {
                PreviewMode::PageOnly
            } else {
                PreviewMode::Fast
            },
            "{tag}: unobserved outer.tex edit must reuse EndPreamble"
        );
        assert_eq!(
            r5.checkpoint_pages,
            Some(0),
            "{tag}: outer.tex edit must NEVER reuse p2 MainInputReturn"
        );
        let o5 = run_clean_oracle(&format, &doc_dir, &root, &format!("{tag}-o5"));
        let o5_rgb = oracle_full_page_rgb(&o5.pdf_bytes, 3, 120, &root.join(format!("{tag}-o5.pdf")));
        assert_png_matches_oracle(&out_png, &o5_rgb, using_warm_worker, &format!("{tag} outer edit"));

        // 6. TeX error & recovery: after outer.tex changed relative to p2's observation
        //    ledger, main.tex edit must NEVER reuse stale p2; broken TeX preserves prior
        //    PNG/PDF before recovering cleanly!
        let png_before_err = std::fs::read(&out_png).unwrap();
        let pdf_before_err = std::fs::read(doc_dir.join("main.pdf")).unwrap();
        std::fs::write(
            doc_dir.join("main.tex"),
            make_main("Before v1.", "Broken \\undefinednestedcmd"),
        )
        .unwrap();
        match runner.render_revision() {
            Err(PreviewRunError::TexError(_)) => {}
            other => panic!("{tag}: expected TexError, got {other:?}"),
        }
        assert_eq!(std::fs::read(&out_png).unwrap(), png_before_err);
        assert_eq!(std::fs::read(doc_dir.join("main.pdf")).unwrap(), pdf_before_err);

        std::fs::write(doc_dir.join("main.tex"), make_main("Before v1.", "Recovered v3.")).unwrap();
        let r6 = runner.render_revision().expect("recovery after error");
        if page_only {
            // In page-only mode, outer.tex was not committed to world, so the error step
            // attempted a guarded rebuild (dropping warm) and recovery does a clean Fresh build.
            assert_eq!(r6.mode, PreviewMode::Fresh);
        } else {
            // Complete mode committed outer.tex into world; p2 observed old outer.tex so
            // recovery safely uses EndPreamble (p0) and refreshes gen=1 with new outer.tex!
            assert_eq!(r6.mode, PreviewMode::FastRefresh);
            assert_eq!(r6.checkpoint_pages, Some(0));
        }
        let o6 = run_clean_oracle(&format, &doc_dir, &root, &format!("{tag}-o6"));
        let o6_rgb = oracle_full_page_rgb(&o6.pdf_bytes, 3, 120, &root.join(format!("{tag}-o6.pdf")));
        assert_png_matches_oracle(&out_png, &o6_rgb, using_warm_worker, &format!("{tag} recovery"));
    }

    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn cli_preview_parallel_png_matches_single_thread_and_bounds_cache() {
    use super::cli_preview::{
        PngDeflateCache, encode_preview_raster_as_png_with_workers,
    };
    use super::preview_raster::{PreviewCompactPixels, PreviewRasterRegion, PreviewRasterResult};

    // Non-multiple-of-12 height and mixed white margins + dense anti-aliased / colored bands.
    // Width=720, height=517 gives 1.12 MiB RGB (>= 1 MiB parallel threshold) and 372 KiB Gray8
    // (< 4 MiB gray threshold, exercising single-thread fast path for 150-DPI grayscale pages).
    let (w, h) = (720u32, 517u32);
    let mut gray_bytes = vec![255u8; (w * h) as usize];
    let mut color_rgb = vec![255u8; (w * h * 3) as usize];
    let mut gray_rgb = vec![255u8; (w * h * 3) as usize];
    let mut color_rgba = vec![255u8; (w * h * 4) as usize];
    let mut gray_rgba = vec![255u8; (w * h * 4) as usize];

    for y in 40u32..470 {
        for x in 32u32..688 {
            if ((x * 13 + y * 29) & 7) < 3 {
                let g = ((x.wrapping_mul(37) ^ y.wrapping_mul(17)) & 0xFF) as u8;
                let p = (y * w + x) as usize;
                gray_bytes[p] = g;
                gray_rgb[p * 3..p * 3 + 3].copy_from_slice(&[g, g, g]);
                gray_rgba[p * 4..p * 4 + 4].copy_from_slice(&[g, g, g, 255]);

                let (r, gg, b) = if (y / 48) % 3 == 1 && x > 300 {
                    (g / 4, g / 2, 220u8.saturating_sub(g / 3))
                } else {
                    (g, g, g)
                };
                color_rgb[p * 3..p * 3 + 3].copy_from_slice(&[r, gg, b]);
                color_rgba[p * 4..p * 4 + 4].copy_from_slice(&[r, gg, b, 255]);
            }
        }
    }

    let make_frame = |rgba: Vec<u8>, compact: Option<PreviewCompactPixels>| PreviewRasterResult {
        width: w,
        height: h,
        dpi: 150,
        region: PreviewRasterRegion::FullPage,
        rgba,
        compact,
    };

    let cases: Vec<(&str, PreviewRasterResult, u8)> = vec![
        (
            "gray8",
            make_frame(Vec::new(), Some(PreviewCompactPixels::Gray8(gray_bytes.clone()))),
            0,
        ),
        (
            "rgb24_known_color",
            make_frame(
                Vec::new(),
                Some(PreviewCompactPixels::Rgb24 {
                    bytes: color_rgb.clone(),
                    known_non_gray: true,
                }),
            ),
            2,
        ),
        (
            "rgb24_scanned_gray",
            make_frame(
                Vec::new(),
                Some(PreviewCompactPixels::Rgb24 {
                    bytes: gray_rgb.clone(),
                    known_non_gray: false,
                }),
            ),
            0,
        ),
        (
            "rgb24_scanned_color",
            make_frame(
                Vec::new(),
                Some(PreviewCompactPixels::Rgb24 {
                    bytes: color_rgb.clone(),
                    known_non_gray: false,
                }),
            ),
            2,
        ),
        ("rgba_gray", make_frame(gray_rgba.clone(), None), 0),
        ("rgba_color", make_frame(color_rgba.clone(), None), 2),
    ];

    let mut single_cache = PngDeflateCache::new();
    let mut par_cache = PngDeflateCache::new();
    for (name, frame, expected_color_type) in &cases {
        let png_1 = encode_preview_raster_as_png_with_workers(frame, &mut single_cache, 1)
            .unwrap_or_else(|e| panic!("{name} 1T encode failed: {e}"));
        let png_4 = encode_preview_raster_as_png_with_workers(frame, &mut par_cache, 4)
            .unwrap_or_else(|e| panic!("{name} 4T encode failed: {e}"));

        let parsed_1 =
            crate::pdf::image::parse_image(&png_1, Some(crate::pdf::PdfImageKind::Png))
                .expect("1T valid PNG");
        let parsed_4 =
            crate::pdf::image::parse_image(&png_4, Some(crate::pdf::PdfImageKind::Png))
                .expect("4T valid PNG");
        assert_eq!(parsed_1.png.as_ref().unwrap().color_type, *expected_color_type, "{name} 1T color_type");
        assert_eq!(parsed_4.png.as_ref().unwrap().color_type, *expected_color_type, "{name} 4T color_type");

        let (w1, h1, rgb1) = decode_rgb_png(&png_1);
        let (w4, h4, rgb4) = decode_rgb_png(&png_4);
        assert_eq!((w1, h1), (w, h), "{name} 1T dims");
        assert_eq!((w4, h4), (w, h), "{name} 4T dims");
        assert_eq!(rgb1, rgb4, "{name} decoded RGB parity mismatch");

        // No size blowup: parallel sync-flush boundaries stay within 3% + 256 bytes of 1T.
        let max_allowed = png_1.len() + (png_1.len() / 33) + 256;
        assert!(
            png_4.len() <= max_allowed,
            "{name} parallel PNG size ({}) blew up vs 1T ({})",
            png_4.len(),
            png_1.len()
        );
    }

    // Also exercise the parallel Gray8 path (>= 4 MiB, e.g., high-DPI grayscale preview).
    let (hw, hh) = (2048u32, 2053u32);
    let mut hi_gray = vec![255u8; (hw * hh) as usize];
    for y in 100u32..1950 {
        for x in (64u32..1984).step_by(9) {
            hi_gray[(y * hw + x) as usize] = ((x ^ y) & 0xFF) as u8;
        }
    }
    let hi_gray_frame = PreviewRasterResult {
        width: hw,
        height: hh,
        dpi: 300,
        region: PreviewRasterRegion::FullPage,
        rgba: Vec::new(),
        compact: Some(PreviewCompactPixels::Gray8(hi_gray)),
    };
    let hi_1 = encode_preview_raster_as_png_with_workers(&hi_gray_frame, &mut single_cache, 1)
        .expect("hi-dpi gray 1T");
    let hi_4 = encode_preview_raster_as_png_with_workers(&hi_gray_frame, &mut par_cache, 4)
        .expect("hi-dpi gray 4T");
    let (_, _, hi_rgb1) = decode_rgb_png(&hi_1);
    let (_, _, hi_rgb4) = decode_rgb_png(&hi_4);
    assert_eq!(hi_rgb1, hi_rgb4, "hi-dpi gray parallel parity mismatch");
    assert!(
        hi_4.len() <= hi_1.len() + (hi_1.len() / 33) + 256,
        "hi-dpi gray parallel size ({}) blew up vs 1T ({})",
        hi_4.len(),
        hi_1.len()
    );

    // Bounded worker slots and bounded batch retention after a wide frame + error recovery.
    #[cfg(not(target_arch = "wasm32"))]
    {
        assert!(par_cache.parallel_slot_count() <= 4);
        let wide_w = 100_000u32;
        let wide_h = 4u32;
        let wide_frame = PreviewRasterResult {
            width: wide_w,
            height: wide_h,
            dpi: 150,
            region: PreviewRasterRegion::FullPage,
            rgba: Vec::new(),
            compact: Some(PreviewCompactPixels::Rgb24 {
                bytes: vec![255u8; (wide_w * wide_h * 3) as usize],
                known_non_gray: true,
            }),
        };
        let wide_png =
            encode_preview_raster_as_png_with_workers(&wide_frame, &mut par_cache, 4).unwrap();
        let (ww, wh, _) = decode_rgb_png(&wide_png);
        assert_eq!((ww, wh), (wide_w, wide_h));
        assert!(
            par_cache.max_retained_batch_capacity() <= 256 * 1024,
            "oversized batch buffer must be trimmed, got {}",
            par_cache.max_retained_batch_capacity()
        );

        // Error followed by valid encode on the same cache must recover cleanly.
        let bad_frame = PreviewRasterResult {
            width: 100,
            height: 100,
            dpi: 150,
            region: PreviewRasterRegion::FullPage,
            rgba: Vec::new(),
            compact: Some(PreviewCompactPixels::Gray8(vec![0u8; 10])),
        };
        assert!(encode_preview_raster_as_png_with_workers(&bad_frame, &mut par_cache, 4).is_err());
        let recovered =
            encode_preview_raster_as_png_with_workers(&cases[1].1, &mut par_cache, 4).unwrap();
        let (_, _, rec_rgb) = decode_rgb_png(&recovered);
        assert_eq!(rec_rgb, color_rgb);
    }
}

#[test]
fn cli_preview_publish_frame_skips_only_same_live_arc_and_stat() {
    use super::cli_preview::{PngDeflateCache, PublishedPreviewRecord, publish_frame_with_check};
    use super::preview::PausedPagePreview;
    use super::preview_raster::{PreviewCompactPixels, PreviewRasterRegion, PreviewRasterResult};
    use std::sync::Arc;

    let dir = scratch("publish-arc-skip");
    let out_png = dir.join("preview.png");
    let preview = PausedPagePreview {
        page_number: 1,
        bytes: b"%PDF-1.4 dummy".to_vec(),
        page_object: crate::pdf::PdfObjId(1),
        parent_object: crate::pdf::PdfObjId(2),
        continuity_request_epoch: None,
        continuity_head: None,
        continuity_generation: None,
        viewport_size_bp: Some([612, 792]),
        monochrome_only: true,
        requires_tail_verification: false,
    };
    let raster_a = Arc::new(PreviewRasterResult {
        width: 16,
        height: 16,
        dpi: 150,
        region: PreviewRasterRegion::FullPage,
        rgba: Vec::new(),
        compact: Some(PreviewCompactPixels::Gray8(vec![240u8; 256])),
    });
    let raster_b = Arc::new(PreviewRasterResult {
        width: 16,
        height: 16,
        dpi: 150,
        region: PreviewRasterRegion::FullPage,
        rgba: Vec::new(),
        compact: Some(PreviewCompactPixels::Gray8(vec![200u8; 256])),
    });

    let mut last_published: Option<PublishedPreviewRecord> = None;
    let mut cache = PngDeflateCache::new();

    // 1. Initial publish writes output.
    let wrote1 = publish_frame_with_check(
        &out_png,
        150,
        &preview,
        &raster_a,
        false,
        &mut last_published,
        &mut cache,
        || Ok(()),
    )
    .ok()
    .expect("initial publish");
    assert!(wrote1);
    let png_a = std::fs::read(&out_png).unwrap();

    // 2. Same live Arc + raster_cache_hit + unchanged file stat skips rewrite but runs check.
    let mut check_ran = false;
    let wrote2 = publish_frame_with_check(
        &out_png,
        150,
        &preview,
        &raster_a,
        true,
        &mut last_published,
        &mut cache,
        || {
            check_ran = true;
            Ok(())
        },
    )
    .ok()
    .expect("cached publish");
    // Non-Unix builds lack a file identity witness and always republish.
    assert_eq!(wrote2, cfg!(not(unix)));
    assert!(check_ran);

    // 3. Different Arc even with raster_cache_hit=true must re-encode and overwrite.
    let wrote3 = publish_frame_with_check(
        &out_png,
        150,
        &preview,
        &raster_b,
        true,
        &mut last_published,
        &mut cache,
        || Ok(()),
    )
    .ok()
    .expect("different arc publish");
    assert!(wrote3);
    let png_b = std::fs::read(&out_png).unwrap();
    assert_ne!(png_a, png_b);

    // 4. External output deletion forces rewrite even for same Arc + raster_cache_hit=true.
    std::fs::remove_file(&out_png).unwrap();
    let wrote4 = publish_frame_with_check(
        &out_png,
        150,
        &preview,
        &raster_b,
        true,
        &mut last_published,
        &mut cache,
        || Ok(()),
    )
    .ok()
    .expect("deleted output rewrite");
    assert!(wrote4);
    assert_eq!(std::fs::read(&out_png).unwrap(), png_b);

    // 5. Rejected before_rename preserves prior file and prior record.
    let rejected = publish_frame_with_check(
        &out_png,
        150,
        &preview,
        &raster_a,
        false,
        &mut last_published,
        &mut cache,
        || Err(()),
    );
    assert!(rejected.is_err());
    assert_eq!(std::fs::read(&out_png).unwrap(), png_b);

    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn cli_preview_parallel_png_memory_cap_boundaries_and_large_to_small_reuse() {
    use super::cli_preview::{
        PngDeflateCache, encode_preview_raster_as_png_with_workers, parallel_png_worst_case_bytes,
        plan_parallel_png_encode,
    };
    use super::preview_raster::{PreviewCompactPixels, PreviewRasterRegion, PreviewRasterResult};

    // Ordinary dense 150-DPI A4 and Letter RGB24 pages stay eligible for parallel encoding
    // and strictly within the 16 MiB conservative worst-case memory cap.
    for (label, w, h) in [
        ("a4_150dpi", 1240usize, 1754usize),
        ("letter_150dpi", 1275, 1650),
        ("legal_150dpi", 1275, 2100),
        ("worst_eligible_rgb", 1700, 1700),
    ] {
        let stride = 1 + w * 3;
        let plan = plan_parallel_png_encode(2, stride, h, 4)
            .unwrap_or_else(|| panic!("{label} ({w}x{h}) should be parallel-eligible"));
        let worst = parallel_png_worst_case_bytes(stride, h, plan.0, plan.1);
        assert!(
            worst <= 16 * 1024 * 1024,
            "{label} worst-case bytes ({worst}) exceeded 16 MiB cap"
        );
    }

    // Oversized frames (including 1900x1900 and 4096x4096 RGB24) and huge-stride
    // degenerate frames MUST route to the direct serial encoder before allocating
    // any parallel slots.
    for (label, color_type, stride, h) in [
        // Charging just the current batch length and 300 KiB per deflater
        // incorrectly admitted this frame after a 2300-wide RGB frame.
        ("reused_batch_over_cap", 2u8, 1 + 5461 * 3, 614),
        ("over_cap_1900", 2, 1 + 1900 * 3, 1900usize),
        ("oversized_4096", 2, 1 + 4096 * 3, 4096),
        ("huge_stride_wide", 2, 1 + 100_000 * 3, 64),
        ("150dpi_gray_a4", 0, 1 + 1240, 1754),
        ("single_core", 2, 1 + 1240 * 3, 1754),
    ] {
        let workers = if label == "single_core" { 1 } else { 4 };
        assert!(
            plan_parallel_png_encode(color_type, stride, h, workers).is_none(),
            "{label} must route to direct serial encoder"
        );
    }

    // Large (eligible incompressible) -> oversized (serial) -> small (600x600) reuse on
    // one PngDeflateCache: verify exact RGBA parity, valid zlib, and released parallel slots!
    let mut cache = PngDeflateCache::new();
    let make_noise = |w: u32, h: u32, seed: u64| -> Vec<u8> {
        let mut s = seed;
        let len = (w as usize) * (h as usize) * 3;
        let mut out = vec![0u8; len];
        for chunk in out.chunks_mut(8) {
            s ^= s << 13;
            s ^= s >> 7;
            s ^= s << 17;
            let b = s.to_le_bytes();
            chunk.copy_from_slice(&b[..chunk.len()]);
        }
        out
    };

    // 1. Eligible parallel incompressible RGB frame (1240x1754) -> uses parallel slots.
    let eligible_rgb = make_noise(1240, 1754, 0x9e37_79b9_7f4a_7c15);
    let eligible_frame = PreviewRasterResult {
        width: 1240,
        height: 1754,
        dpi: 150,
        region: PreviewRasterRegion::FullPage,
        rgba: Vec::new(),
        compact: Some(PreviewCompactPixels::Rgb24 {
            bytes: eligible_rgb.clone(),
            known_non_gray: true,
        }),
    };
    let png_par = encode_preview_raster_as_png_with_workers(&eligible_frame, &mut cache, 4)
        .expect("eligible parallel incompressible encode");
    assert!(cache.parallel_slot_count() > 0);
    let (ew, eh, edec) = decode_rgb_png(&png_par);
    assert_eq!((ew, eh), (1240, 1754));
    assert_eq!(edec, eligible_rgb);

    // 2. Oversized incompressible RGB frame (1900x1900 > 16 MiB worst-case cap) ->
    //    must route to direct serial encoder and release all parallel slots!
    let oversized_rgb = make_noise(1900, 1900, 0xdead_beef_cafe_babe);
    let oversized_frame = PreviewRasterResult {
        width: 1900,
        height: 1900,
        dpi: 300,
        region: PreviewRasterRegion::FullPage,
        rgba: Vec::new(),
        compact: Some(PreviewCompactPixels::Rgb24 {
            bytes: oversized_rgb.clone(),
            known_non_gray: true,
        }),
    };
    let png_over = encode_preview_raster_as_png_with_workers(&oversized_frame, &mut cache, 4)
        .expect("oversized serial fallback encode");
    assert_eq!(
        cache.parallel_slot_count(),
        0,
        "oversized frame must release parallel slots and use direct serial encoder"
    );
    let (ow, oh, odec) = decode_rgb_png(&png_over);
    assert_eq!((ow, oh), (1900, 1900));
    assert_eq!(odec, oversized_rgb);

    // 3. Re-enter parallel on eligible frame, then downsize to small 600x600 Gray8
    //    (matching a small text page) and small 400x400 RGB24 (< 1 MiB): both must
    //    route to serial and release all parallel slots cleanly!
    let _ = encode_preview_raster_as_png_with_workers(&eligible_frame, &mut cache, 4)
        .expect("re-enter parallel");
    assert!(cache.parallel_slot_count() > 0);

    let small_gray: Vec<u8> = make_noise(600, 600, 0x1234_5678_9abc_def0)
        .into_iter()
        .step_by(3)
        .collect();
    let small_gray_frame = PreviewRasterResult {
        width: 600,
        height: 600,
        dpi: 600,
        region: PreviewRasterRegion::FullPage,
        rgba: Vec::new(),
        compact: Some(PreviewCompactPixels::Gray8(small_gray.clone())),
    };
    let png_small_gray =
        encode_preview_raster_as_png_with_workers(&small_gray_frame, &mut cache, 4)
            .expect("small 600x600 gray frame after parallel");
    assert_eq!(
        cache.parallel_slot_count(),
        0,
        "downsizing to small 600x600 gray frame must release parallel slots"
    );
    let (sgw, sgh, sgdec) = decode_rgb_png(&png_small_gray);
    assert_eq!((sgw, sgh), (600, 600));
    let expected_sg: Vec<u8> = small_gray.iter().flat_map(|&g| [g, g, g]).collect();
    assert_eq!(sgdec, expected_sg);

    let _ = encode_preview_raster_as_png_with_workers(&eligible_frame, &mut cache, 4)
        .expect("re-enter parallel before small RGB");
    assert!(cache.parallel_slot_count() > 0);

    let small_rgb = make_noise(400, 400, 0xfeed_face_0123_4567);
    let small_rgb_frame = PreviewRasterResult {
        width: 400,
        height: 400,
        dpi: 150,
        region: PreviewRasterRegion::FullPage,
        rgba: Vec::new(),
        compact: Some(PreviewCompactPixels::Rgb24 {
            bytes: small_rgb.clone(),
            known_non_gray: true,
        }),
    };
    let png_small_rgb =
        encode_preview_raster_as_png_with_workers(&small_rgb_frame, &mut cache, 4)
            .expect("small 400x400 rgb frame after parallel");
    assert_eq!(
        cache.parallel_slot_count(),
        0,
        "downsizing to small RGB frame must release parallel slots"
    );
    let (sw, sh, sdec) = decode_rgb_png(&png_small_rgb);
    assert_eq!((sw, sh), (400, 400));
    assert_eq!(sdec, small_rgb);
}

#[test]
fn cli_preview_unobserved_child_edit_both_modes_safety_and_invalidation() {
    use std::os::unix::fs::symlink;

    let Some(format) = require_format() else {
        return;
    };
    let worker_bin = resolve_worker_binary();
    let using_warm_worker = worker_bin.is_some();

    for page_only in [false, true] {
        let tag = if page_only { "po" } else { "complete" };
        let root = scratch(&format!("child-edit-{tag}"));
        let doc_dir = root.join("doc");
        let out_dir = root.join("out");
        std::fs::create_dir_all(doc_dir.join("sub")).unwrap();
        std::fs::create_dir_all(&out_dir).unwrap();

        std::fs::write(doc_dir.join("pre_defs.tex"), "\\def\\premark{PRE0}\n").unwrap();
        std::fs::write(doc_dir.join("sec1.tex"), "Section one initial text AAAA.\n").unwrap();
        std::fs::write(doc_dir.join("sec2.tex"), "Section two initial text BBBB.\n").unwrap();
        std::fs::write(
            doc_dir.join("sub/subsec.tex"),
            "Subdir child initial text CCCC.\n",
        )
        .unwrap();
        let main_tex = "\\documentclass{article}\n\
\\input{pre_defs}\n\
\\begin{document}\n\
Page one: \\premark\\ \\input{sec1}\n\
\\clearpage\n\
Page two: \\input{sec2}\\ \\input{sub/subsec}\n\
\\clearpage\n\
Page three trailing content.\n\
\\end{document}\n";
        std::fs::write(doc_dir.join("main.tex"), main_tex).unwrap();

        // Prime stable .aux once so fresh watch captures [EndPreamble, p1, p2].
        let prime_png = out_dir.join("prime.png");
        let mut prime =
            make_watch_runner(&format, &doc_dir, &prime_png, 2, 120, worker_bin.as_deref());
        let _ = prime.render_revision().expect("prime child doc");
        drop(prime);

        let out_png = out_dir.join("p2.png");
        let mut raw_args = vec![
            "--watch".to_string(),
            "--fmt".to_string(),
            format.display().to_string(),
            "--page".to_string(),
            "2".to_string(),
            "--dpi".to_string(),
            "120".to_string(),
            "--output".to_string(),
            out_png.display().to_string(),
        ];
        if page_only {
            raw_args.push("--page-only".to_string());
        }
        if let Some(worker) = worker_bin.as_deref() {
            raw_args.push("--worker".to_string());
            raw_args.push(worker.display().to_string());
        }
        raw_args.push("main.tex".to_string());
        let opts = match parse_preview_args(&raw_args).expect("parse child opts") {
            ParsedCliAction::Run(opts) => opts,
            ParsedCliAction::Help => panic!("unexpected help"),
        };
        let cfg = PreviewConfig::resolve(opts, &doc_dir).expect("resolve child cfg");
        let mut runner = PreviewRunner::new(cfg).expect("child runner");
        let mut watch = WatchLoopState::new(runner.main_entry_path().to_path_buf());

        // 0. Fresh render builds [EndPreamble, p1, p2].
        let r0 = match watch.run_initial(&mut runner) {
            WatchStepOutcome::Ok(rep) => rep,
            other => panic!("{tag}: fresh failed: {other:?}"),
        };
        assert_eq!(r0.mode, PreviewMode::Fresh);
        assert_eq!(runner.pool_len(), 3);
        let pdf_fresh = std::fs::read(doc_dir.join("main.pdf")).unwrap();
        let log_fresh = std::fs::read(doc_dir.join("main.log")).unwrap();
        let aux_fresh = std::fs::read(doc_dir.join("main.aux")).unwrap();
        let png_fresh = std::fs::read(&out_png).unwrap();

        // 1. Visible edit to sec2.tex (only read on page 2 -> never observed before p1!):
        //    MUST reuse p1 checkpoint, match clean oracle pixels & durable PDF/log/aux,
        //    and perform ZERO durable writes in --page-only mode!
        std::fs::write(doc_dir.join("sec2.tex"), "Section two VISIBLE EDIT 1111.\n").unwrap();
        assert!(
            watch.has_pending_change(),
            "{tag}: watch must see sec2 edit"
        );
        let r1 = match watch.run_next_step(&mut runner) {
            WatchStepOutcome::Ok(rep) => rep,
            other => panic!("{tag}: sec2 edit 1 failed: {other:?}"),
        };
        assert_eq!(
            r1.mode,
            if page_only {
                PreviewMode::PageOnly
            } else {
                PreviewMode::Fast
            },
            "{tag}: sec2 edit 1 must use fast path"
        );
        assert_eq!(r1.checkpoint_pages, Some(1), "{tag}: sec2 must reuse p1");
        let o1 = run_clean_oracle(&format, &doc_dir, &root, &format!("{tag}-o1"));
        let o1_rgb =
            oracle_full_page_rgb(&o1.pdf_bytes, 2, 120, &root.join(format!("{tag}-o1.pdf")));
        assert_png_matches_oracle(
            &out_png,
            &o1_rgb,
            using_warm_worker,
            &format!("{tag} sec2 v1"),
        );
        assert_ne!(std::fs::read(&out_png).unwrap(), png_fresh);
        if page_only {
            assert_eq!(std::fs::read(doc_dir.join("main.pdf")).unwrap(), pdf_fresh);
            assert_eq!(std::fs::read(doc_dir.join("main.log")).unwrap(), log_fresh);
            assert_eq!(std::fs::read(doc_dir.join("main.aux")).unwrap(), aux_fresh);
        } else {
            assert_ne!(std::fs::read(doc_dir.join("main.pdf")).unwrap(), pdf_fresh);
            assert_eq!(
                std::fs::read(doc_dir.join("main.aux")).unwrap(),
                o1.published["main.aux"]
            );
        }

        // 2. Same-stat edit on sec2.tex (identical byte length + preserved mtime, new bytes):
        //    MUST be detected, admitted from p1, and visibly update pixels & durable PDF!
        let png_v1 = std::fs::read(&out_png).unwrap();
        let orig_mtime = std::fs::metadata(doc_dir.join("sec2.tex"))
            .unwrap()
            .modified()
            .unwrap();
        std::fs::write(doc_dir.join("sec2.tex"), "Section two VISIBLE EDIT 2222.\n").unwrap();
        std::fs::OpenOptions::new()
            .write(true)
            .open(doc_dir.join("sec2.tex"))
            .unwrap()
            .set_times(std::fs::FileTimes::new().set_modified(orig_mtime))
            .unwrap();
        assert!(
            watch.has_pending_change(),
            "{tag}: same-stat sec2 edit must be detected by watch"
        );
        let r2 = match watch.run_next_step(&mut runner) {
            WatchStepOutcome::Ok(rep) => rep,
            other => panic!("{tag}: same-stat sec2 edit failed: {other:?}"),
        };
        assert_eq!(
            r2.mode,
            if page_only {
                PreviewMode::PageOnly
            } else {
                PreviewMode::Fast
            }
        );
        assert_eq!(r2.checkpoint_pages, Some(1));
        assert_ne!(std::fs::read(&out_png).unwrap(), png_v1);
        let o2 = run_clean_oracle(&format, &doc_dir, &root, &format!("{tag}-o2"));
        let o2_rgb =
            oracle_full_page_rgb(&o2.pdf_bytes, 2, 120, &root.join(format!("{tag}-o2.pdf")));
        assert_png_matches_oracle(
            &out_png,
            &o2_rgb,
            using_warm_worker,
            &format!("{tag} same-stat"),
        );
        if page_only {
            assert_eq!(std::fs::read(doc_dir.join("main.pdf")).unwrap(), pdf_fresh);
        } else {
            assert_ne!(std::fs::read(doc_dir.join("main.pdf")).unwrap(), pdf_fresh);
            assert_eq!(
                std::fs::read(doc_dir.join("main.aux")).unwrap(),
                o2.published["main.aux"]
            );
        }

        // 3. Atomic rename replacement of sec2.tex in cwd -> still fast & exact!
        let tmp_sec2 = doc_dir.join(".sec2.tmp");
        std::fs::write(&tmp_sec2, "Section two ATOMIC RENAME 3333.\n").unwrap();
        std::fs::rename(&tmp_sec2, doc_dir.join("sec2.tex")).unwrap();
        let r3 = match watch.run_next_step(&mut runner) {
            WatchStepOutcome::Ok(rep) => rep,
            other => panic!("{tag}: atomic rename sec2 failed: {other:?}"),
        };
        assert_eq!(
            r3.mode,
            if page_only {
                PreviewMode::PageOnly
            } else {
                PreviewMode::Fast
            }
        );
        assert_eq!(r3.checkpoint_pages, Some(1));
        let o3 = run_clean_oracle(&format, &doc_dir, &root, &format!("{tag}-o3"));
        let o3_rgb =
            oracle_full_page_rgb(&o3.pdf_bytes, 2, 120, &root.join(format!("{tag}-o3.pdf")));
        assert_png_matches_oracle(
            &out_png,
            &o3_rgb,
            using_warm_worker,
            &format!("{tag} atomic"),
        );

        // 4. Edit sec1.tex (read on page 1 -> observed BEFORE p1, unobserved before EndPreamble):
        //    In complete mode (world has sec2=3333), MUST reject p1 and reuse EndPreamble (p0)!
        //    In page-only mode (world still has sec2=BBBB), 2 children differ -> MUST rebuild!
        std::fs::write(doc_dir.join("sec1.tex"), "Section one edited 4444.\n").unwrap();
        let r4 = match watch.run_next_step(&mut runner) {
            WatchStepOutcome::Ok(rep) => rep,
            other => panic!("{tag}: sec1 edit failed: {other:?}"),
        };
        if page_only {
            assert_eq!(r4.mode, PreviewMode::Rebuild);
            assert_eq!(r4.rebuild_reason, Some("dependency-changed"));
        } else {
            assert_eq!(r4.mode, PreviewMode::Fast);
            assert_eq!(
                r4.checkpoint_pages,
                Some(0),
                "sec1 observed before p1 -> must use EndPreamble"
            );
        }

        // 5. Edit sub/subsec.tex in-place -> reuses p1 in complete mode (and in page-only
        //    mode right after step 4's fresh rebuild)!
        std::fs::write(
            doc_dir.join("sub/subsec.tex"),
            "Subdir child in-place edit 5555.\n",
        )
        .unwrap();
        let r5 = match watch.run_next_step(&mut runner) {
            WatchStepOutcome::Ok(rep) => rep,
            other => panic!("{tag}: sub/subsec edit failed: {other:?}"),
        };
        assert_eq!(
            r5.mode,
            if page_only {
                PreviewMode::PageOnly
            } else {
                PreviewMode::Fast
            }
        );
        assert_eq!(
            r5.checkpoint_pages,
            if page_only { Some(1) } else { Some(0) },
            "{tag}: complete mode must NOT reuse stale p1 (which observed old sec1.tex)"
        );
        let o5 = run_clean_oracle(&format, &doc_dir, &root, &format!("{tag}-o5"));
        let o5_rgb =
            oracle_full_page_rgb(&o5.pdf_bytes, 2, 120, &root.join(format!("{tag}-o5.pdf")));
        assert_png_matches_oracle(
            &out_png,
            &o5_rgb,
            using_warm_worker,
            &format!("{tag} subdir"),
        );

        // 5b. Follow-up edit to main.tex after child edits:
        //     In complete mode (world has all committed child edits), hits EndPreamble fast-refresh
        //     and promotes gen=1 with updated child observations!
        if !page_only {
            let main_v2 = main_tex.replace("Page two:", "Page two MAIN-V2:");
            std::fs::write(doc_dir.join("main.tex"), &main_v2).unwrap();
            let r5b = match watch.run_next_step(&mut runner) {
                WatchStepOutcome::Ok(rep) => rep,
                other => panic!("{tag}: main.tex follow-up after child edits failed: {other:?}"),
            };
            assert_eq!(r5b.mode, PreviewMode::FastRefresh);
            assert_eq!(r5b.checkpoint_pages, Some(0));
            assert_eq!(r5b.pool_generation, Some(1));
            let o5b = run_clean_oracle(&format, &doc_dir, &root, &format!("{tag}-o5b"));
            let o5b_rgb =
                oracle_full_page_rgb(&o5b.pdf_bytes, 2, 120, &root.join(format!("{tag}-o5b.pdf")));
            assert_png_matches_oracle(
                &out_png,
                &o5b_rgb,
                using_warm_worker,
                &format!("{tag} main after child"),
            );
        }

        // 6. TeX syntax error in sec2.tex -> prior PNG (and durable PDF in complete mode)
        //    preserved byte-for-byte, and fixing sec2.tex recovers cleanly!
        let png_before_err = std::fs::read(&out_png).unwrap();
        let pdf_before_err = std::fs::read(doc_dir.join("main.pdf")).unwrap();
        std::fs::write(doc_dir.join("sec2.tex"), "Broken \\undefinedchildmacro\n").unwrap();
        match watch.run_next_step(&mut runner) {
            WatchStepOutcome::Error {
                error: PreviewRunError::TexError(_),
                ..
            } => {}
            other => panic!("{tag}: expected TexError on broken sec2, got {other:?}"),
        }
        assert_eq!(std::fs::read(&out_png).unwrap(), png_before_err);
        assert_eq!(
            std::fs::read(doc_dir.join("main.pdf")).unwrap(),
            pdf_before_err
        );
        std::fs::write(doc_dir.join("sec2.tex"), "Section two RECOVERED 6666.\n").unwrap();
        let _ = match watch.run_next_step(&mut runner) {
            WatchStepOutcome::Ok(rep) => rep,
            other => panic!("{tag}: recovery failed: {other:?}"),
        };
        let o6 = run_clean_oracle(&format, &doc_dir, &root, &format!("{tag}-o6"));
        let o6_rgb =
            oracle_full_page_rgb(&o6.pdf_bytes, 2, 120, &root.join(format!("{tag}-o6.pdf")));
        assert_png_matches_oracle(
            &out_png,
            &o6_rgb,
            using_warm_worker,
            &format!("{tag} recover"),
        );

        // 7. Concurrent save to sec2.tex mid-render (before tail commit / before page-only rename) ->
        //    refuses stale publish, preserves prior PNG, and next watch step publishes latest bytes!
        let png_before_race = std::fs::read(&out_png).unwrap();
        let sec2_race_path = doc_dir.join("sec2.tex");
        std::fs::write(&sec2_race_path, "Section two RACE-A 7777.\n").unwrap();
        let race_target = sec2_race_path.clone();
        let race_hook = Box::new(move || {
            std::fs::write(&race_target, "Section two RACE-B 8888.\n").unwrap();
        });
        if page_only {
            runner.set_on_before_page_only_rename(Some(race_hook));
        } else {
            runner.set_on_after_raster_before_tail(Some(race_hook));
        }
        match watch.run_next_step(&mut runner) {
            WatchStepOutcome::Error {
                superseded_by_concurrent_edit: true,
                ..
            } => {}
            other => panic!("{tag}: expected superseded concurrent race error, got {other:?}"),
        }
        assert_eq!(
            std::fs::read(&out_png).unwrap(),
            png_before_race,
            "{tag}: prior PNG must be preserved on concurrent child save"
        );
        assert!(
            watch.has_pending_change(),
            "{tag}: concurrent child save must stay pending"
        );
        let _ = match watch.run_next_step(&mut runner) {
            WatchStepOutcome::Ok(rep) => rep,
            other => panic!("{tag}: post-race rerender failed: {other:?}"),
        };
        let o7 = run_clean_oracle(&format, &doc_dir, &root, &format!("{tag}-o7"));
        let o7_rgb =
            oracle_full_page_rgb(&o7.pdf_bytes, 2, 120, &root.join(format!("{tag}-o7.pdf")));
        assert_png_matches_oracle(
            &out_png,
            &o7_rgb,
            using_warm_worker,
            &format!("{tag} post-race"),
        );

        // 8. Preamble-observed child (pre_defs.tex) MUST fail closed to rebuild:dependency-changed!
        std::fs::write(doc_dir.join("pre_defs.tex"), "\\def\\premark{PRE1}\n").unwrap();
        let r8 = match watch.run_next_step(&mut runner) {
            WatchStepOutcome::Ok(rep) => rep,
            other => panic!("{tag}: pre_defs rebuild failed: {other:?}"),
        };
        assert_eq!(r8.mode, PreviewMode::Rebuild);
        assert_eq!(r8.rebuild_reason, Some("dependency-changed"));

        // 9. Hardlink added to sec2.tex (nlink == 2) MUST fail closed to rebuild:dependency-changed!
        std::fs::hard_link(doc_dir.join("sec2.tex"), doc_dir.join("sec2_hl.tex")).unwrap();
        std::fs::write(doc_dir.join("sec2.tex"), "Section two HARDLINKED 9999.\n").unwrap();
        let r9 = match watch.run_next_step(&mut runner) {
            WatchStepOutcome::Ok(rep) => rep,
            other => panic!("{tag}: hardlink rebuild failed: {other:?}"),
        };
        assert_eq!(r9.mode, PreviewMode::Rebuild);
        assert_eq!(r9.rebuild_reason, Some("dependency-changed"));
        std::fs::remove_file(doc_dir.join("sec2_hl.tex")).unwrap();

        // 10. Symlinked child MUST fail closed cleanly!
        std::fs::write(doc_dir.join("sec2_real.tex"), "Symlink target text.\n").unwrap();
        std::fs::remove_file(doc_dir.join("sec2.tex")).unwrap();
        symlink("sec2_real.tex", doc_dir.join("sec2.tex")).unwrap();
        let r10 = match watch.run_next_step(&mut runner) {
            WatchStepOutcome::Ok(rep) => rep,
            other => panic!("{tag}: symlink rebuild failed: {other:?}"),
        };
        assert_eq!(r10.mode, PreviewMode::Rebuild);

        runner.shutdown().expect("shutdown child runner");
        let _ = std::fs::remove_dir_all(&root);
    }
}

#[test]
fn cli_preview_child_probed_before_checkpoint_must_refuse_and_rebuild() {
    let Some(format) = require_format() else {
        return;
    };
    let root = scratch("child-probed-before-checkpoint");
    let doc_dir = root.join("doc");
    let out_dir = root.join("out");
    std::fs::create_dir_all(&doc_dir).unwrap();
    std::fs::create_dir_all(&out_dir).unwrap();

    // Probe child.tex metadata (\pdffilesize) in the preamble BEFORE EndPreamble,
    // and only \input{child} in the body. Editing child.tex MUST rebuild!
    std::fs::write(doc_dir.join("child.tex"), "Child text v0.\n").unwrap();
    let main_tex = "\\documentclass{article}\n\
\\edef\\childsize{\\pdffilesize{child.tex}}\n\
\\begin{document}\n\
Size=\\childsize. \\input{child}\n\
\\end{document}\n";
    std::fs::write(doc_dir.join("main.tex"), main_tex).unwrap();

    let out_png = out_dir.join("p1.png");
    let mut runner = make_watch_runner(&format, &doc_dir, &out_png, 1, 120, None);
    let _ = runner.render_revision().expect("prime");
    if runner.needs_watch_pool_prime() {
        let _ = runner.run_watch_pool_prime().expect("pool prime");
    }

    std::fs::write(doc_dir.join("child.tex"), "Child text v1 longer.\n").unwrap();
    let r = runner.render_revision().expect("probed child edit");
    assert_eq!(r.mode, PreviewMode::Rebuild);
    assert_eq!(r.rebuild_reason, Some("dependency-changed"));
    let oracle = run_clean_oracle(&format, &doc_dir, &root, "o-probed");
    let oracle_rgb = oracle_full_page_rgb(&oracle.pdf_bytes, 1, 120, &root.join("o-probed.pdf"));
    assert_png_matches_oracle(&out_png, &oracle_rgb, false, "probed child");
    runner.shutdown().expect("shutdown");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn cli_preview_child_output_collision_rebuilds_once_matches_oracle_no_spin_both_modes() {
    let Some(format) = require_format() else {
        return;
    };

    // 1. Complete mode across direct path and `./` alias:
    //    document probes \pdffilesize{side.dat} on page 2 and writes side.dat
    //    on page 3. External edits on rev 2 & rev 3 must rebuild ONCE cleanly
    //    (nonadmissible), publish exact oracle pixels, leave zero pending spin,
    //    and allow subsequent main.tex and other-child edits on the warm path.
    for (tag, openout_target) in [("direct", "side.dat"), ("dotslash", "./side.dat")] {
        let root = scratch(&format!("child-collision-complete-{tag}"));
        let doc_dir = root.join("doc");
        let out_dir = root.join("out");
        std::fs::create_dir_all(&doc_dir).unwrap();
        std::fs::create_dir_all(&out_dir).unwrap();

        std::fs::write(doc_dir.join("other.tex"), "Other child initial.\n").unwrap();
        std::fs::write(doc_dir.join("side.dat"), "initial side\n").unwrap();
        let main_tex = format!(
            "\\documentclass{{article}}\n\
\\newwrite\\lateoutput\n\
\\begin{{document}}\n\
Page one stable.\n\
\\newpage\n\
Page two size=\\pdffilesize{{side.dat}} other=\\input{{other}}\n\
\\newpage\n\
Page three writes side.dat.\n\
\\immediate\\openout\\lateoutput={openout_target}\n\
\\immediate\\write\\lateoutput{{TeX output}}\n\
\\immediate\\closeout\\lateoutput\n\
\\end{{document}}\n"
        );
        std::fs::write(doc_dir.join("main.tex"), &main_tex).unwrap();

        let out_png = out_dir.join("p2.png");
        let mut runner = make_watch_runner(&format, &doc_dir, &out_png, 2, 120, None);
        let mut watch = WatchLoopState::new(doc_dir.join("main.tex"));
        let r1 = match watch.run_initial(&mut runner) {
            WatchStepOutcome::Ok(rep) => rep,
            other => panic!("{tag}: initial failed: {other:?}"),
        };
        assert_eq!(r1.mode, PreviewMode::Fresh);
        assert!(!watch.has_pending_change(), "{tag}: rev1 must not spin");
        assert_eq!(
            std::fs::read_to_string(doc_dir.join("side.dat")).unwrap(),
            "TeX output\n"
        );

        for (step, payload) in [
            ("rev2", "0123456789012345678901234567890123456789\n"),
            (
                "rev3",
                "abcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyz012345678901234567890123456789\n",
            ),
        ] {
            std::fs::write(doc_dir.join("side.dat"), payload).unwrap();
            let oracle_dir = root.join(format!("oracle-src-{step}"));
            std::fs::create_dir_all(&oracle_dir).unwrap();
            std::fs::write(oracle_dir.join("main.tex"), &main_tex).unwrap();
            std::fs::write(oracle_dir.join("other.tex"), "Other child initial.\n").unwrap();
            std::fs::write(oracle_dir.join("side.dat"), payload).unwrap();
            let oracle = run_clean_oracle(&format, &oracle_dir, &root, &format!("o-{step}"));
            let oracle_rgb = oracle_full_page_rgb(
                &oracle.pdf_bytes,
                2,
                120,
                &root.join(format!("o-{step}.pdf")),
            );

            assert!(
                watch.has_pending_change(),
                "{tag}/{step}: edit must be pending"
            );
            let rep = match watch.run_next_step(&mut runner) {
                WatchStepOutcome::Ok(rep) => rep,
                other => panic!("{tag}/{step}: expected clean rebuild Ok, got {other:?}"),
            };
            assert_eq!(rep.mode, PreviewMode::Rebuild, "{tag}/{step}");
            assert_eq!(
                rep.rebuild_reason,
                Some("nonadmissible"),
                "{tag}/{step}: expected nonadmissible fallback"
            );
            assert_png_matches_oracle(&out_png, &oracle_rgb, false, &format!("{tag}/{step}"));
            assert_eq!(
                std::fs::read_to_string(doc_dir.join("side.dat")).unwrap(),
                "TeX output\n",
                "{tag}/{step}: fresh rebuild must write TeX output"
            );
            assert!(!watch.has_pending_change(), "{tag}/{step}: must not spin");
        }

        // Subsequent edit to a DIFFERENT unobserved child (other.tex) hits Fast!
        std::fs::write(doc_dir.join("other.tex"), "Other child WARM-FAST.\n").unwrap();
        let r_other = match watch.run_next_step(&mut runner) {
            WatchStepOutcome::Ok(rep) => rep,
            other => panic!("{tag}: other.tex edit failed: {other:?}"),
        };
        assert_eq!(
            r_other.mode,
            PreviewMode::Fast,
            "{tag}: other.tex warm fast"
        );
        assert_eq!(r_other.checkpoint_pages, Some(1), "{tag}: other.tex p1");
        assert!(!watch.has_pending_change(), "{tag}: other.tex no spin");

        // Subsequent edit to main.tex on page 2 hits FastRefresh!
        let main_v2 = main_tex.replace("Page two size=", "Page two MAIN-V2 size=");
        std::fs::write(doc_dir.join("main.tex"), &main_v2).unwrap();
        let r_main = match watch.run_next_step(&mut runner) {
            WatchStepOutcome::Ok(rep) => rep,
            other => panic!("{tag}: main.tex edit failed: {other:?}"),
        };
        assert!(
            matches!(r_main.mode, PreviewMode::Fast | PreviewMode::FastRefresh),
            "{tag}: main.tex warm fast, got {:?}",
            r_main.mode
        );
        assert!(!watch.has_pending_change(), "{tag}: main.tex no spin");

        runner
            .shutdown()
            .expect("shutdown complete collision runner");
        let _ = std::fs::remove_dir_all(&root);
    }

    // 2. `--page-only` mode on page 2 (zero durable writes, exact updated pixels)
    //    AND on page 3 (where \openout=side.dat runs on page 3 -> poisons
    //    AdmittedChildAliasedByOutput -> clean single Rebuild, exact pixels, no spin).
    for page in [2i32, 3i32] {
        let root = scratch(&format!("child-collision-page-only-p{page}"));
        let doc_dir = root.join("doc");
        let out_dir = root.join("out");
        std::fs::create_dir_all(&doc_dir).unwrap();
        std::fs::create_dir_all(&out_dir).unwrap();

        std::fs::write(doc_dir.join("side.dat"), "initial side\n").unwrap();
        let main_tex = "\\documentclass{article}\n\
\\newwrite\\lateoutput\n\
\\begin{document}\n\
Page one stable.\n\
\\newpage\n\
Page two size=\\pdffilesize{side.dat}.\n\
\\newpage\n\
Page three writes side.dat after size=\\pdffilesize{side.dat}.\n\
\\immediate\\openout\\lateoutput=side.dat\n\
\\immediate\\write\\lateoutput{TeX output}\n\
\\immediate\\closeout\\lateoutput\n\
\\end{document}\n";
        std::fs::write(doc_dir.join("main.tex"), main_tex).unwrap();

        let out_png = out_dir.join(format!("p{page}.png"));
        let raw_args = vec![
            "--watch".to_string(),
            "--fmt".to_string(),
            format.display().to_string(),
            "--page".to_string(),
            page.to_string(),
            "--dpi".to_string(),
            "120".to_string(),
            "--output".to_string(),
            out_png.display().to_string(),
            "--page-only".to_string(),
            "main.tex".to_string(),
        ];
        let opts = match parse_preview_args(&raw_args).expect("parse po collision opts") {
            ParsedCliAction::Run(opts) => opts,
            ParsedCliAction::Help => panic!("unexpected help"),
        };
        let cfg = PreviewConfig::resolve(opts, &doc_dir).expect("resolve po collision cfg");
        let mut runner = PreviewRunner::new(cfg).expect("po collision runner");
        let mut watch = WatchLoopState::new(runner.main_entry_path().to_path_buf());
        let _ = match watch.run_initial(&mut runner) {
            WatchStepOutcome::Ok(rep) => rep,
            other => panic!("p{page} page-only initial failed: {other:?}"),
        };
        assert!(!watch.has_pending_change());
        let pdf_after_init = std::fs::read(doc_dir.join("main.pdf")).unwrap();

        let payload = "0123456789012345678901234567890123456789\n";
        std::fs::write(doc_dir.join("side.dat"), payload).unwrap();
        let oracle_dir = root.join("oracle-src");
        std::fs::create_dir_all(&oracle_dir).unwrap();
        std::fs::write(oracle_dir.join("main.tex"), main_tex).unwrap();
        std::fs::write(oracle_dir.join("side.dat"), payload).unwrap();
        let oracle = run_clean_oracle(&format, &oracle_dir, &root, "o-po");
        let oracle_rgb = oracle_full_page_rgb(
            &oracle.pdf_bytes,
            page as usize,
            120,
            &root.join("o-po.pdf"),
        );

        let rep = match watch.run_next_step(&mut runner) {
            WatchStepOutcome::Ok(rep) => rep,
            other => panic!("p{page} page-only rev2 failed: {other:?}"),
        };
        assert_png_matches_oracle(&out_png, &oracle_rgb, false, &format!("page-only p{page}"));
        assert!(
            !watch.has_pending_change(),
            "p{page} page-only must not spin"
        );
        if page == 2 {
            assert_eq!(rep.mode, PreviewMode::PageOnly);
            assert_eq!(
                std::fs::read_to_string(doc_dir.join("side.dat")).unwrap(),
                payload,
                "p2 page-only must perform zero durable writes"
            );
            assert_eq!(
                std::fs::read(doc_dir.join("main.pdf")).unwrap(),
                pdf_after_init,
                "p2 page-only must not touch main.pdf"
            );
        } else {
            assert_eq!(rep.mode, PreviewMode::Rebuild);
            assert_eq!(rep.rebuild_reason, Some("nonadmissible"));
            assert_eq!(
                std::fs::read_to_string(doc_dir.join("side.dat")).unwrap(),
                "TeX output\n"
            );
        }

        runner
            .shutdown()
            .expect("shutdown page-only collision runner");
        let _ = std::fs::remove_dir_all(&root);
    }
}

#[test]
fn cli_preview_subdir_atomic_child_replace_both_modes_safety_and_invalidation() {
    use std::time::{Duration, SystemTime};

    let Some(format) = require_format() else {
        return;
    };
    let set_dir_mtime_past = |dir: &Path, secs_ago: u64| {
        let past = SystemTime::now() - Duration::from_secs(secs_ago);
        let f = std::fs::File::open(dir).unwrap();
        f.set_times(std::fs::FileTimes::new().set_modified(past))
            .unwrap();
    };
    let atomic_replace = |path: &Path, text: &str| {
        let tmp = path.parent().unwrap().join(format!(
            ".{}.edtmp",
            path.file_name().unwrap().to_string_lossy()
        ));
        std::fs::write(&tmp, text).unwrap();
        std::fs::rename(&tmp, path).unwrap();
    };

    for page_only in [false, true] {
        let tag = if page_only { "po" } else { "comp" };
        let root = scratch(&format!("subdir-atomic-watch-{tag}"));
        let doc_dir = root.join("doc");
        let out_dir = root.join("out");
        std::fs::create_dir_all(doc_dir.join("sub")).unwrap();
        std::fs::create_dir_all(doc_dir.join("pre")).unwrap();
        std::fs::create_dir_all(&out_dir).unwrap();

        std::fs::write(doc_dir.join("pre/defs.tex"), "\\def\\pretag{P0}\n").unwrap();
        std::fs::write(doc_dir.join("sub/sec1.tex"), "Section one.\n").unwrap();
        std::fs::write(doc_dir.join("sub/sec2.tex"), "Section two INIT.\n").unwrap();
        std::fs::write(doc_dir.join("sub/sec3.tex"), "Section three INIT.\n").unwrap();
        let main_tex = "\\documentclass{article}\n\
\\input{pre/defs}\n\
\\begin{document}\n\
Page one \\pretag: \\input{sub/sec1}\n\
\\newpage\n\
Page two: \\input{sub/sec2}\n\
\\newpage\n\
Page three: \\input{sub/sec3}\n\
\\end{document}\n";
        std::fs::write(doc_dir.join("main.tex"), main_tex).unwrap();

        // Prime .aux once so watch captures [EndPreamble, p1, p2].
        let prime_png = out_dir.join("prime.png");
        let mut prime = make_watch_runner(&format, &doc_dir, &prime_png, 2, 120, None);
        let _ = prime.render_revision().expect("prime");
        drop(prime);
        set_dir_mtime_past(&doc_dir.join("sub"), 30);
        set_dir_mtime_past(&doc_dir.join("pre"), 30);

        let out_png = out_dir.join("p2.png");
        let mut raw_args = vec![
            "--watch".to_string(),
            "--fmt".to_string(),
            format.display().to_string(),
            "--page".to_string(),
            "2".to_string(),
            "--dpi".to_string(),
            "120".to_string(),
            "--output".to_string(),
            out_png.display().to_string(),
        ];
        if page_only {
            raw_args.push("--page-only".to_string());
        }
        raw_args.push("main.tex".to_string());
        let opts = match parse_preview_args(&raw_args).expect("parse opts") {
            ParsedCliAction::Run(opts) => opts,
            ParsedCliAction::Help => panic!("unexpected help"),
        };
        let cfg = PreviewConfig::resolve(opts, &doc_dir).expect("resolve cfg");
        let mut runner = PreviewRunner::new(cfg).expect("runner");
        let mut watch = WatchLoopState::new(runner.main_entry_path().to_path_buf());

        let r0 = match watch.run_initial(&mut runner) {
            WatchStepOutcome::Ok(rep) => rep,
            other => panic!("{tag}: initial failed: {other:?}"),
        };
        assert_eq!(r0.mode, PreviewMode::Fresh);
        let pdf_fresh = std::fs::read(doc_dir.join("main.pdf")).unwrap();
        let log_fresh = std::fs::read(doc_dir.join("main.log")).unwrap();
        let aux_fresh = std::fs::read(doc_dir.join("main.aux")).unwrap();
        let png_fresh = std::fs::read(&out_png).unwrap();

        // 0. Off-page atomic replace of sub/sec3.tex before any page-2 edit
        //    hits FastExact / PageOnlyExact from p2 (unchanged page-2 preview!).
        //    In complete mode this advances the world so subsequent sub/sec2.tex
        //    edits stay single-child; in page-only mode (which keeps world_0),
        //    we test the off-page exact check in a separate fresh page-only step
        //    so sub/sec2.tex edits below remain single-child against world_0.
        if !page_only {
            atomic_replace(
                &doc_dir.join("sub/sec3.tex"),
                "Section three OFF-PAGE V0.\n",
            );
            let r_off = match watch.run_next_step(&mut runner) {
                WatchStepOutcome::Ok(rep) => rep,
                other => panic!("{tag}: off-page failed: {other:?}"),
            };
            assert_eq!(r_off.mode, PreviewMode::FastExact);
            assert_eq!(r_off.checkpoint_pages, Some(2));
            assert_eq!(std::fs::read(&out_png).unwrap(), png_fresh);
            assert!(!watch.has_pending_change());
        }

        // Keep the baseline inode allocated for this positive test. The rapid
        // replacement test below separately exercises inode reuse and rebuilds.
        let _original_child = std::fs::File::open(doc_dir.join("sub/sec2.tex")).unwrap();

        // 1. Two consecutive genuine editor-style atomic replaces of sub/sec2.tex:
        //    MUST hit Fast/PageOnly from p1, visibly update PNG matching oracle,
        //    and perform ZERO durable writes in --page-only mode!
        let mut prev_png = png_fresh.clone();
        for (step, body) in [
            ("v1", "Section two ATOMIC-V1 1111.\n"),
            ("v2", "Section two ATOMIC-V2 2222.\n"),
        ] {
            atomic_replace(&doc_dir.join("sub/sec2.tex"), body);
            assert!(watch.has_pending_change(), "{tag}/{step}: pending");
            let rep = match watch.run_next_step(&mut runner) {
                WatchStepOutcome::Ok(rep) => rep,
                other => panic!("{tag}/{step}: failed: {other:?}"),
            };
            assert_eq!(
                rep.mode,
                if page_only {
                    PreviewMode::PageOnly
                } else {
                    PreviewMode::Fast
                },
                "{tag}/{step}: expected warm fast path"
            );
            assert_eq!(rep.checkpoint_pages, Some(1), "{tag}/{step}: p1");
            assert!(!watch.has_pending_change(), "{tag}/{step}: no spin");
            let cur_png = std::fs::read(&out_png).unwrap();
            assert_ne!(
                cur_png, prev_png,
                "{tag}/{step}: pixels must visibly change"
            );
            prev_png = cur_png;

            let o = run_clean_oracle(&format, &doc_dir, &root, &format!("{tag}-o-{step}"));
            let o_rgb = oracle_full_page_rgb(
                &o.pdf_bytes,
                2,
                120,
                &root.join(format!("{tag}-o-{step}.pdf")),
            );
            assert_png_matches_oracle(&out_png, &o_rgb, false, &format!("{tag}/{step}"));
            if page_only {
                assert_eq!(std::fs::read(doc_dir.join("main.pdf")).unwrap(), pdf_fresh);
                assert_eq!(std::fs::read(doc_dir.join("main.log")).unwrap(), log_fresh);
                assert_eq!(std::fs::read(doc_dir.join("main.aux")).unwrap(), aux_fresh);
            } else {
                assert_ne!(std::fs::read(doc_dir.join("main.pdf")).unwrap(), pdf_fresh);
                assert_eq!(
                    std::fs::read(doc_dir.join("main.aux")).unwrap(),
                    o.published["main.aux"]
                );
            }
        }

        // 3. Mid-render concurrent atomic replace inside sub/ MUST refuse stale
        //    publish, preserve prior PNG byte-for-byte, and rerender latest!
        let png_before_race = std::fs::read(&out_png).unwrap();
        let sec2_path = doc_dir.join("sub/sec2.tex");
        atomic_replace(&sec2_path, "Section two RACE-A 3333.\n");
        let race_target = sec2_path.clone();
        let race_hook = Box::new(move || {
            let tmp = race_target.parent().unwrap().join(".sec2.tex.race.tmp");
            std::fs::write(&tmp, "Section two RACE-B 4444.\n").unwrap();
            std::fs::rename(&tmp, &race_target).unwrap();
        });
        if page_only {
            runner.set_on_before_page_only_rename(Some(race_hook));
        } else {
            runner.set_on_after_raster_before_tail(Some(race_hook));
        }
        match watch.run_next_step(&mut runner) {
            WatchStepOutcome::Error {
                superseded_by_concurrent_edit: true,
                ..
            } => {}
            other => panic!("{tag}: expected superseded concurrent race, got {other:?}"),
        }
        assert_eq!(std::fs::read(&out_png).unwrap(), png_before_race);
        assert!(watch.has_pending_change());
        let _ = match watch.run_next_step(&mut runner) {
            WatchStepOutcome::Ok(rep) => rep,
            other => panic!("{tag}: post-race rerender failed: {other:?}"),
        };
        let o_race = run_clean_oracle(&format, &doc_dir, &root, &format!("{tag}-o-race"));
        let o_race_rgb = oracle_full_page_rgb(
            &o_race.pdf_bytes,
            2,
            120,
            &root.join(format!("{tag}-o-race.pdf")),
        );
        assert_png_matches_oracle(&out_png, &o_race_rgb, false, &format!("{tag} post-race"));

        // 4. Syntax error via atomic replace -> preserves prior PNG, no spin,
        //    and atomic recovery edit succeeds cleanly!
        let png_before_err = std::fs::read(&out_png).unwrap();
        atomic_replace(&sec2_path, "Broken \\undefinedsubatomiccmd\n");
        match watch.run_next_step(&mut runner) {
            WatchStepOutcome::Error {
                error: PreviewRunError::TexError(_),
                ..
            } => {}
            other => panic!("{tag}: expected TexError, got {other:?}"),
        }
        assert_eq!(std::fs::read(&out_png).unwrap(), png_before_err);
        assert!(!watch.has_pending_change());
        atomic_replace(&sec2_path, "Section two RECOVERED 5555.\n");
        let _ = match watch.run_next_step(&mut runner) {
            WatchStepOutcome::Ok(rep) => rep,
            other => panic!("{tag}: recovery failed: {other:?}"),
        };
        let o_rec = run_clean_oracle(&format, &doc_dir, &root, &format!("{tag}-o-rec"));
        let o_rec_rgb = oracle_full_page_rgb(
            &o_rec.pdf_bytes,
            2,
            120,
            &root.join(format!("{tag}-o-rec.pdf")),
        );
        assert_png_matches_oracle(&out_png, &o_rec_rgb, false, &format!("{tag} recover"));

        // 5. Preamble subdir atomic replace (pre/defs.tex) MUST fail closed to
        //    Rebuild("dependency-changed")!
        atomic_replace(&doc_dir.join("pre/defs.tex"), "\\def\\pretag{P1}\n");
        let r_pre = match watch.run_next_step(&mut runner) {
            WatchStepOutcome::Ok(rep) => rep,
            other => panic!("{tag}: preamble subdir rebuild failed: {other:?}"),
        };
        assert_eq!(r_pre.mode, PreviewMode::Rebuild);
        assert_eq!(r_pre.rebuild_reason, Some("dependency-changed"));
        assert!(!watch.has_pending_change());

        runner.shutdown().expect("shutdown subdir atomic runner");
        let _ = std::fs::remove_dir_all(&root);
    }

    // 6. Late parent-dir observation on page 2 (both \IfFileExists{sub/missing.tex}
    //    and \pdffilemoddate{sub}) after an atomic replace inside sub/ MUST fail
    //    closed ONCE cleanly to Rebuild("nonadmissible") with exact oracle pixels!
    for (tag, late_probe, check_watch_no_spin) in [
        (
            "late-neg-lookup",
            "\\IfFileExists{sub/missing.tex}{}{}",
            true,
        ),
        ("late-dir-moddate", "\\pdffilemoddate{sub}", false),
    ] {
        let root = scratch(&format!("subdir-atomic-{tag}"));
        let doc_dir = root.join("doc");
        let out_dir = root.join("out");
        std::fs::create_dir_all(doc_dir.join("sub")).unwrap();
        std::fs::create_dir_all(&out_dir).unwrap();
        std::fs::write(doc_dir.join("sub/sec2.tex"), "Sec2 v0.\n").unwrap();
        let main_tex = format!(
            "\\documentclass{{article}}\n\
\\begin{{document}}\n\
Page one.\n\
\\newpage\n\
Page two probe={late_probe} body=\\input{{sub/sec2}}\n\
\\end{{document}}\n"
        );
        std::fs::write(doc_dir.join("main.tex"), &main_tex).unwrap();

        let prime_png = out_dir.join("prime.png");
        let mut prime = make_watch_runner(&format, &doc_dir, &prime_png, 2, 120, None);
        let _ = prime.render_revision().expect("prime");
        drop(prime);
        set_dir_mtime_past(&doc_dir.join("sub"), 30);

        let out_png = out_dir.join("p2.png");
        let mut runner = make_watch_runner(&format, &doc_dir, &out_png, 2, 120, None);
        if check_watch_no_spin {
            let mut watch = WatchLoopState::new(doc_dir.join("main.tex"));
            let _ = match watch.run_initial(&mut runner) {
                WatchStepOutcome::Ok(rep) => rep,
                other => panic!("{tag} init failed: {other:?}"),
            };
            assert!(!watch.has_pending_change(), "{tag}: init no spin");
            atomic_replace(&doc_dir.join("sub/sec2.tex"), "Sec2 v1 ATOMIC.\n");
            let rep = match watch.run_next_step(&mut runner) {
                WatchStepOutcome::Ok(rep) => rep,
                other => panic!("{tag} rev2 failed: {other:?}"),
            };
            assert_eq!(rep.mode, PreviewMode::Rebuild, "{tag}");
            assert_eq!(rep.rebuild_reason, Some("nonadmissible"), "{tag}");
            assert!(!watch.has_pending_change(), "{tag}: rev2 no spin");
        } else {
            let _ = runner.render_revision().expect("init");
            if runner.needs_watch_pool_prime() {
                let _ = runner.run_watch_pool_prime().expect("pool prime");
            }
            atomic_replace(&doc_dir.join("sub/sec2.tex"), "Sec2 v1 ATOMIC.\n");
            let rep = runner.render_revision().expect("rev2");
            assert_eq!(rep.mode, PreviewMode::Rebuild, "{tag}");
            assert_eq!(rep.rebuild_reason, Some("nonadmissible"), "{tag}");
        }
        let o = run_clean_oracle(&format, &doc_dir, &root, &format!("o-{tag}"));
        let o_rgb = oracle_full_page_rgb(&o.pdf_bytes, 2, 120, &root.join(format!("o-{tag}.pdf")));
        assert_png_matches_oracle(&out_png, &o_rgb, false, tag);

        runner.shutdown().expect("shutdown late dir probe runner");
        let _ = std::fs::remove_dir_all(&root);
    }
}

#[test]
fn cli_preview_subdir_atomic_rapid_page_only_and_same_second_and_collisions() {
    use std::time::{Duration, SystemTime};

    let Some(format) = require_format() else {
        return;
    };
    let set_dir_mtime_past = |dir: &Path, secs_ago: u64| {
        let past = SystemTime::now() - Duration::from_secs(secs_ago);
        let f = std::fs::File::open(dir).unwrap();
        f.set_times(std::fs::FileTimes::new().set_modified(past))
            .unwrap();
    };
    let atomic_replace = |path: &Path, text: &str| {
        let tmp = path.parent().unwrap().join(format!(
            ".{}.edtmp",
            path.file_name().unwrap().to_string_lossy()
        ));
        std::fs::write(&tmp, text).unwrap();
        std::fs::rename(&tmp, path).unwrap();
    };

    // 1. Rapid consecutive atomic replacements in --page-only mode (including
    //    same-second replacements and potential ext4 inode recycling back to
    //    world_0's inode): every step MUST succeed with exact oracle pixels and
    //    ZERO durable writes!
    {
        let root = scratch("subdir-atomic-rapid-po");
        let doc_dir = root.join("doc");
        let out_dir = root.join("out");
        std::fs::create_dir_all(doc_dir.join("sub")).unwrap();
        std::fs::create_dir_all(&out_dir).unwrap();
        std::fs::write(doc_dir.join("sub/sec2.tex"), "Rapid INIT.\n").unwrap();
        std::fs::write(
            doc_dir.join("main.tex"),
            "\\documentclass{article}\n\\begin{document}\nPage one.\n\\newpage\n\\input{sub/sec2}\n\\end{document}\n",
        )
        .unwrap();
        let prime_png = out_dir.join("prime.png");
        let mut prime = make_watch_runner(&format, &doc_dir, &prime_png, 2, 120, None);
        let _ = prime.render_revision().expect("prime");
        drop(prime);

        let out_png = out_dir.join("p2.png");
        let raw_args = vec![
            "--watch".to_string(),
            "--page-only".to_string(),
            "--fmt".to_string(),
            format.display().to_string(),
            "--page".to_string(),
            "2".to_string(),
            "--dpi".to_string(),
            "120".to_string(),
            "--output".to_string(),
            out_png.display().to_string(),
            "main.tex".to_string(),
        ];
        let opts = match parse_preview_args(&raw_args).expect("parse opts") {
            ParsedCliAction::Run(opts) => opts,
            ParsedCliAction::Help => panic!("unexpected help"),
        };
        let cfg = PreviewConfig::resolve(opts, &doc_dir).expect("resolve cfg");
        let mut runner = PreviewRunner::new(cfg).expect("runner");
        let mut watch = WatchLoopState::new(runner.main_entry_path().to_path_buf());
        let r0 = match watch.run_initial(&mut runner) {
            WatchStepOutcome::Ok(rep) => rep,
            other => panic!("rapid po init failed: {other:?}"),
        };
        assert_eq!(r0.mode, PreviewMode::Fresh);
        let pdf_fresh = std::fs::read(doc_dir.join("main.pdf")).unwrap();
        let log_fresh = std::fs::read(doc_dir.join("main.log")).unwrap();
        let aux_fresh = std::fs::read(doc_dir.join("main.aux")).unwrap();
        let mut prev_png = std::fs::read(&out_png).unwrap();

        for i in 1..=5 {
            atomic_replace(
                &doc_dir.join("sub/sec2.tex"),
                &format!("Rapid V{i} {i}{i}{i}{i}.\n"),
            );
            assert!(watch.has_pending_change(), "rapid step {i}: pending");
            let rep = match watch.run_next_step(&mut runner) {
                WatchStepOutcome::Ok(rep) => rep,
                other => panic!("rapid step {i} failed: {other:?}"),
            };
            assert!(
                matches!(rep.mode, PreviewMode::PageOnly | PreviewMode::Rebuild),
                "rapid step {i}: unexpected mode {:?}",
                rep.mode
            );
            assert!(!watch.has_pending_change(), "rapid step {i}: no spin");
            let cur_png = std::fs::read(&out_png).unwrap();
            assert_ne!(cur_png, prev_png, "rapid step {i}: pixels must change");
            prev_png = cur_png;
            let o = run_clean_oracle(&format, &doc_dir, &root, &format!("o-rapid-{i}"));
            let o_rgb =
                oracle_full_page_rgb(&o.pdf_bytes, 2, 120, &root.join(format!("o-rapid-{i}.pdf")));
            assert_png_matches_oracle(&out_png, &o_rgb, false, &format!("rapid-{i}"));
            // Only Rebuild writes durable outputs in --page-only mode; PageOnly writes ZERO!
            if rep.mode == PreviewMode::PageOnly {
                assert_eq!(std::fs::read(doc_dir.join("main.pdf")).unwrap(), pdf_fresh);
                assert_eq!(std::fs::read(doc_dir.join("main.log")).unwrap(), log_fresh);
                assert_eq!(std::fs::read(doc_dir.join("main.aux")).unwrap(), aux_fresh);
            }
        }
        runner.shutdown().expect("shutdown rapid po");
        let _ = std::fs::remove_dir_all(&root);
    }

    // 2. Sibling output creation (\openout=sub/new.dat) in both complete and
    //    --page-only watch modes: must fail closed to Rebuild with exact
    //    oracle parity and zero stale/partial writes on --page-only.
    for page_only in [false, true] {
        let tag = if page_only { "po" } else { "comp" };
        let root = scratch(&format!("subdir-atomic-sibling-out-{tag}"));
        let doc_dir = root.join("doc");
        let out_dir = root.join("out");
        std::fs::create_dir_all(doc_dir.join("sub")).unwrap();
        std::fs::create_dir_all(&out_dir).unwrap();
        std::fs::write(doc_dir.join("sub/sec2.tex"), "Initial body.\n").unwrap();
        std::fs::write(
            doc_dir.join("main.tex"),
            "\\documentclass{article}\n\\newwrite\\outf\n\\begin{document}\nPage one.\n\\newpage\n\\input{sub/sec2}\n\\end{document}\n",
        )
        .unwrap();
        let prime_png = out_dir.join("prime.png");
        let mut prime = make_watch_runner(&format, &doc_dir, &prime_png, 2, 120, None);
        let _ = prime.render_revision().expect("prime");
        drop(prime);
        set_dir_mtime_past(&doc_dir.join("sub"), 30);

        let out_png = out_dir.join("p2.png");
        let mut raw_args = vec![
            "--watch".to_string(),
            "--fmt".to_string(),
            format.display().to_string(),
            "--page".to_string(),
            "2".to_string(),
            "--dpi".to_string(),
            "120".to_string(),
            "--output".to_string(),
            out_png.display().to_string(),
        ];
        if page_only {
            raw_args.push("--page-only".to_string());
        }
        raw_args.push("main.tex".to_string());
        let opts = match parse_preview_args(&raw_args).expect("parse opts") {
            ParsedCliAction::Run(opts) => opts,
            ParsedCliAction::Help => panic!("unexpected help"),
        };
        let cfg = PreviewConfig::resolve(opts, &doc_dir).expect("resolve cfg");
        let mut runner = PreviewRunner::new(cfg).expect("runner");
        let mut watch = WatchLoopState::new(runner.main_entry_path().to_path_buf());
        let _ = match watch.run_initial(&mut runner) {
            WatchStepOutcome::Ok(rep) => rep,
            other => panic!("{tag}: init failed: {other:?}"),
        };
        let parent = doc_dir.join("sub");
        let original_time = std::fs::metadata(&parent).unwrap().modified().unwrap();
        atomic_replace(
            &doc_dir.join("sub/sec2.tex"),
            "Sibling write body.\n\\immediate\\openout\\outf=sub/new.dat\n\\immediate\\write\\outf{hello}\n\\immediate\\closeout\\outf\n",
        );
        // Exercise the same-second path as well as a visible directory change.
        if page_only {
            std::fs::File::open(&parent)
                .unwrap()
                .set_modified(original_time)
                .unwrap();
        }
        let rep = match watch.run_next_step(&mut runner) {
            WatchStepOutcome::Ok(rep) => rep,
            other => panic!("{tag}: sibling output step failed: {other:?}"),
        };
        assert_eq!(
            rep.mode,
            PreviewMode::Rebuild,
            "{tag}: sibling output must rebuild"
        );
        let o = run_clean_oracle(&format, &doc_dir, &root, &format!("o-sib-{tag}"));
        let o_rgb =
            oracle_full_page_rgb(&o.pdf_bytes, 2, 120, &root.join(format!("o-sib-{tag}.pdf")));
        assert_png_matches_oracle(&out_png, &o_rgb, false, &format!("sib-{tag}"));
        if !page_only {
            assert_eq!(
                std::fs::read_to_string(doc_dir.join("sub/new.dat"))
                    .unwrap()
                    .trim(),
                "hello"
            );
        }
        runner.shutdown().expect("shutdown sibling out");
        let _ = std::fs::remove_dir_all(&root);
    }
}
