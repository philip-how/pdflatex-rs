//! Focused validation, bounded-runner, exact parity, and paired release
//! measurement tests for in-memory Poppler preview rasterization.

use std::path::Path;
use std::time::{Duration, Instant};

use super::preview_raster::parse_p6_to_rgba;
use super::preview_tests::{
    assert_committed_matches_oracle, build_article_template, disk_request, hex_sha256,
    median_u128, render_preview_pdf_p6_rgba, require_format, run_clean_oracle,
    start_warm_continuity_chain, write_preview_file_synced, ARTICLE_SOURCE, EDITED_MARKERS,
    EXPECTED_PAIR1_PREVIEW_SHA256, ORIGINAL_MARKER, PDFTOPPM,
};
use super::snapshot::{RunUntil, ShippedPageTarget};
use super::snapshot_tests::{record_files, scratch, terminal, verify_inventory};
use super::*;

fn crop_rgba(full_rgba: &[u8], full_w: u32, full_h: u32, vp: PixelViewport) -> Vec<u8> {
    assert!(vp.x + vp.width <= full_w && vp.y + vp.height <= full_h);
    let mut out = Vec::with_capacity((vp.width as usize) * (vp.height as usize) * 4);
    let stride = (full_w as usize) * 4;
    let row_bytes = (vp.width as usize) * 4;
    let x_off = (vp.x as usize) * 4;
    for row in vp.y..(vp.y + vp.height) {
        let start = (row as usize) * stride + x_off;
        out.extend_from_slice(&full_rgba[start..start + row_bytes]);
    }
    out
}

#[test]
fn preview_raster_validates_inputs_geometry_and_p6() {
    let rasterizer = PopplerPreviewRasterizer::with_limits(PreviewRasterLimits {
        max_pdf_bytes: 64,
        max_dpi: 300,
        max_width: 1000,
        max_height: 1000,
        max_pixels: 500_000,
        max_stdout_bytes: 500_000 * 3 + 4096,
        max_stderr_bytes: 1024,
        timeout: Duration::from_secs(2),
    });

    // Input PDF validation.
    assert!(matches!(
        rasterizer.rasterize_pdf_bytes(b"", PreviewRasterRequest::full_page(150)),
        Err(PreviewRasterError::InvalidInput(_))
    ));
    assert!(matches!(
        rasterizer.rasterize_pdf_bytes(b"NOTPDF", PreviewRasterRequest::full_page(150)),
        Err(PreviewRasterError::InvalidInput(_))
    ));
    assert!(matches!(
        rasterizer.rasterize_pdf_bytes(&[b'%' ; 65], PreviewRasterRequest::full_page(150)),
        Err(PreviewRasterError::InvalidInput(_))
    ));

    // DPI and viewport coordinate / limit validation.
    let valid_pdf = b"%PDF-1.7\n%%EOF\n";
    assert!(matches!(
        rasterizer.rasterize_pdf_bytes(valid_pdf, PreviewRasterRequest::full_page(0)),
        Err(PreviewRasterError::InvalidGeometry(_))
    ));
    assert!(matches!(
        rasterizer.rasterize_pdf_bytes(valid_pdf, PreviewRasterRequest::full_page(301)),
        Err(PreviewRasterError::InvalidGeometry(_))
    ));
    for bad_vp in [
        PixelViewport { x: 0, y: 0, width: 0, height: 10 },
        PixelViewport { x: 0, y: 0, width: 10, height: 0 },
        PixelViewport { x: i32::MAX as u32, y: 0, width: 1, height: 1 },
        PixelViewport { x: 0, y: i32::MAX as u32, width: 1, height: 1 },
        PixelViewport { x: (i32::MAX as u32) + 1, y: 0, width: 1, height: 1 },
        PixelViewport { x: 0, y: 0, width: 1001, height: 10 },
        PixelViewport { x: 0, y: 0, width: 10, height: 1001 },
        PixelViewport { x: 0, y: 0, width: 800, height: 800 }, // 640_000 > max_pixels 500_000
    ] {
        assert!(
            matches!(
                rasterizer.rasterize_pdf_bytes(valid_pdf, PreviewRasterRequest::viewport(150, bad_vp)),
                Err(PreviewRasterError::InvalidGeometry(_))
            ),
            "expected InvalidGeometry for {bad_vp:?}"
        );
    }

    // P6 parser validation: valid P6 with comment and '#' as first payload byte.
    let limits = PreviewRasterLimits::default();
    let req_2x1 = PreviewRasterRequest::viewport(
        150,
        PixelViewport { x: 5, y: 6, width: 2, height: 1 },
    );
    let mut valid_p6 = b"P6\n# generated\n2 1\n255\n".to_vec();
    valid_p6.extend_from_slice(&[b'#', 0x10, 0x20, 0xAA, 0xBB, 0xCC]);
    let parsed = parse_p6_to_rgba(&valid_p6, req_2x1, limits).expect("valid P6");
    assert_eq!((parsed.width, parsed.height), (2, 1));
    assert_eq!(
        parsed.rgba,
        vec![b'#', 0x10, 0x20, 255, 0xAA, 0xBB, 0xCC, 255]
    );

    // Malformed P6 streams.
    for bad_p6 in [
        b"".as_slice(),
        b"P5\n1 1\n255\n\x00\x00\x00".as_slice(),
        b"P61 1\n255\n\x00\x00\x00".as_slice(),
        b"P6\n0 1\n255\n".as_slice(),
        b"P6\n1 1\n65535\n\x00\x00\x00".as_slice(),
        b"P6\n1 1\n255#nope\n\x00\x00\x00".as_slice(),
        b"P6\n2 1\n255\n\x01\x02\x03".as_slice(),             // truncated
        b"P6\n2 1\n255\n\x01\x02\x03\x04\x05\x06\x07".as_slice(), // trailing byte
    ] {
        assert!(
            matches!(
                parse_p6_to_rgba(bad_p6, req_2x1, limits),
                Err(PreviewRasterError::MalformedP6(_))
            ),
            "expected MalformedP6 for {bad_p6:?}"
        );
    }

    // Wrong crop dimensions rejected with UnexpectedDimensions.
    let wrong_dim_p6 = b"P6\n1 1\n255\n\x01\x02\x03";
    assert!(matches!(
        parse_p6_to_rgba(wrong_dim_p6, req_2x1, limits),
        Err(PreviewRasterError::UnexpectedDimensions {
            expected: Some((2, 1)),
            actual: (1, 1),
            ..
        })
    ));
}

#[cfg(target_os = "linux")]
#[test]
fn preview_raster_runner_enforces_timeout_limits_and_reaps() {
    use std::os::unix::fs::PermissionsExt;

    let root = scratch("preview-raster-runner");
    let write_probe = |name: &str, body: &str| {
        let path = root.join(name);
        std::fs::write(&path, format!("#!/usr/bin/python3\n{body}")).expect("write probe");
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o700))
            .expect("chmod probe");
        path
    };

    let sample_pdf = b"%PDF-1.7\n1 0 obj\n<<>>\nendobj\n%%EOF\n";
    let base_limits = PreviewRasterLimits {
        max_pdf_bytes: 1024 * 1024,
        max_dpi: 300,
        max_width: 1024,
        max_height: 1024,
        max_pixels: 1024 * 1024,
        max_stdout_bytes: 1024,
        max_stderr_bytes: 128,
        timeout: Duration::from_millis(250),
    };
    let req_2x2 = PreviewRasterRequest::viewport(
        150,
        PixelViewport { x: 10, y: 20, width: 2, height: 2 },
    );

    // 1. Seekable anonymous memfd check + exact argv check.
    let verify_memfd = write_probe(
        "verify_memfd.py",
        "import os, sys\n\
         assert sys.argv[1:] == ['-r','150','-f','1','-l','1','-singlefile','-x','10','-y','20','-W','2','-H','2','-'], sys.argv\n\
         size = os.lseek(0, 0, os.SEEK_END)\n\
         assert size > 0\n\
         os.lseek(0, 0, os.SEEK_SET)\n\
         data = os.read(0, size + 16)\n\
         assert data.startswith(b'%PDF-1.7') and len(data) == size\n\
         sys.stdout.buffer.write(b'P6\\n2 2\\n255\\n' + bytes([1,2,3, 4,5,6, 7,8,9, 10,11,12]))\n",
    );
    let ok = PopplerPreviewRasterizer::with_binary(&verify_memfd, base_limits)
        .rasterize_pdf_bytes(sample_pdf, req_2x2)
        .expect("memfd probe succeeds");
    assert_eq!((ok.width, ok.height), (2, 2));
    assert_eq!(ok.rgba.len(), 16);

    // 2. Hang while stdout open -> Timeout, child killed and reaped (no zombie).
    let pid_file = root.join("hang.pid");
    let hang_open = write_probe(
        "hang_open.py",
        &format!(
            "import os, time\n\
             open({:?}, 'w').write(str(os.getpid()))\n\
             time.sleep(30)\n",
            pid_file.to_string_lossy()
        ),
    );
    let t0 = Instant::now();
    let err = PopplerPreviewRasterizer::with_binary(&hang_open, base_limits)
        .rasterize_pdf_bytes(sample_pdf, req_2x2)
        .expect_err("hang must time out");
    assert!(matches!(err, PreviewRasterError::Timeout { .. }), "got {err:?}");
    assert!(t0.elapsed() < Duration::from_secs(3), "timeout took too long");
    if let Ok(pid_str) = std::fs::read_to_string(&pid_file) {
        let pid: i32 = pid_str.trim().parse().expect("pid");
        assert_eq!(
            unsafe { libc::kill(pid, 0) },
            -1,
            "timed-out child {pid} must be reaped"
        );
    }

    // 3. Child closes stdout/stderr immediately, then hangs -> still hits Timeout and reaps.
    let hang_after_eof = write_probe(
        "hang_after_eof.py",
        "import os, time\n\
         os.close(1)\n\
         os.close(2)\n\
         time.sleep(30)\n",
    );
    let err = PopplerPreviewRasterizer::with_binary(&hang_after_eof, base_limits)
        .rasterize_pdf_bytes(sample_pdf, req_2x2)
        .expect_err("post-EOF hang must time out");
    assert!(matches!(err, PreviewRasterError::Timeout { .. }), "got {err:?}");

    // 4. Unbounded stdout -> OutputLimitExceeded.
    let spam_stdout = write_probe(
        "spam_stdout.py",
        "import sys\nchunk = b'X' * 4096\nfor _ in range(1000):\n    sys.stdout.buffer.write(chunk)\n    sys.stdout.buffer.flush()\n",
    );
    let err = PopplerPreviewRasterizer::with_binary(&spam_stdout, base_limits)
        .rasterize_pdf_bytes(sample_pdf, req_2x2)
        .expect_err("oversized stdout must fail");
    assert!(
        matches!(err, PreviewRasterError::OutputLimitExceeded { .. }),
        "got {err:?}"
    );

    // 5. Unbounded stderr -> StderrLimitExceeded (no pipe deadlock).
    let spam_stderr = write_probe(
        "spam_stderr.py",
        "import sys\nchunk = b'E' * 4096\nfor _ in range(1000):\n    sys.stderr.buffer.write(chunk)\n    sys.stderr.buffer.flush()\n",
    );
    let err = PopplerPreviewRasterizer::with_binary(&spam_stderr, base_limits)
        .rasterize_pdf_bytes(sample_pdf, req_2x2)
        .expect_err("oversized stderr must fail");
    assert!(
        matches!(err, PreviewRasterError::StderrLimitExceeded { limit: 128 }),
        "got {err:?}"
    );

    // 6. Non-zero exit -> ProcessFailed with stderr.
    let fail_exit = write_probe(
        "fail_exit.py",
        "import sys\n\
         sys.stderr.write('synthetic failure\\n')\n\
         sys.exit(7)\n",
    );
    let err = PopplerPreviewRasterizer::with_binary(&fail_exit, base_limits)
        .rasterize_pdf_bytes(sample_pdf, req_2x2)
        .expect_err("non-zero exit must fail");
    assert!(
        matches!(
            err,
            PreviewRasterError::ProcessFailed {
                status_code: Some(7),
                signal: None,
                ref stderr,
            } if stderr.contains("synthetic failure")
        ),
        "got {err:?}"
    );

    // 7. Wrong crop dimensions returned by child -> UnexpectedDimensions.
    let wrong_dims = write_probe(
        "wrong_dims.py",
        "import sys\n\
         sys.stdout.buffer.write(b'P6\\n1 1\\n255\\n\\x00\\x00\\x00')\n",
    );
    let err = PopplerPreviewRasterizer::with_binary(&wrong_dims, base_limits)
        .rasterize_pdf_bytes(sample_pdf, req_2x2)
        .expect_err("wrong crop dimensions must fail");
    assert!(
        matches!(
            err,
            PreviewRasterError::UnexpectedDimensions {
                expected: Some((2, 2)),
                actual: (1, 1),
                ..
            }
        ),
        "got {err:?}"
    );

    // 8. Missing executable -> Spawn error.
    let err = PopplerPreviewRasterizer::with_binary(root.join("no-such-pdftoppm"), base_limits)
        .rasterize_pdf_bytes(sample_pdf, req_2x2)
        .expect_err("missing binary must fail");
    assert!(matches!(err, PreviewRasterError::Spawn(_)), "got {err:?}");

    let _ = std::fs::remove_dir_all(&root);
}

#[cfg(target_os = "linux")]
#[test]
fn preview_raster_exact_parity_on_accepted_article_preview() {
    let Some(format) = require_format() else {
        return;
    };
    assert!(
        Path::new(PDFTOPPM).is_file(),
        "pdftoppm missing at {PDFTOPPM}"
    );

    let root = scratch("preview-raster-parity");
    let template = build_article_template(&format, &root);
    let chain = start_warm_continuity_chain(&format, &template, &root, "live");

    let edited_source = ARTICLE_SOURCE.replace(ORIGINAL_MARKER, EDITED_MARKERS[0]);
    std::fs::write(chain.run_dir.join("main.tex"), &edited_source).expect("write edit1");
    let oracle = run_clean_oracle(&format, &chain.run_dir, &root, "edit1");

    chain
        .session
        .request_source_revision(&disk_request())
        .expect("request edit1");
    let admission = chain
        .capture
        .admit_main_suffix_edit(&chain.session, EditedInput::Disk)
        .expect("admit edit1");
    let mut owner = chain
        .capture
        .instantiate_edited(admission)
        .expect("instantiate edit1");
    match owner
        .try_continue_until(ShippedPageTarget::new(2).expect("target 2"))
        .expect("continue to page 2")
    {
        RunUntil::Paused(status) => assert_eq!(status.pages, 2),
        RunUntil::Finished(status) => panic!("finished early: {status:?}"),
    }

    let pre_files = record_files(&chain.run_dir);
    let preview = owner
        .export_last_shipped_page_preview()
        .expect("export paused preview");
    assert_eq!(preview.page_number, 2);
    assert_eq!(
        hex_sha256(&preview.bytes),
        EXPECTED_PAIR1_PREVIEW_SHA256,
        "preview PDF must match accepted pair-1 article fixture"
    );

    // Baseline file + full-page rasterization.
    let baseline_pdf = root.join("baseline-page2.pdf");
    write_preview_file_synced(&baseline_pdf, &preview.bytes);
    let (full_w, full_h, baseline_full_rgba) = render_preview_pdf_p6_rgba(&baseline_pdf);
    assert_eq!((full_w, full_h), (1241, 1754));

    let rasterizer = PopplerPreviewRasterizer::new();

    // 1. Exact full-page in-memory parity.
    let mem_full = rasterizer
        .rasterize_preview(&preview, PreviewRasterRequest::full_page(150))
        .expect("in-memory full-page raster");
    assert_eq!((mem_full.width, mem_full.height), (full_w, full_h));
    assert_eq!(
        mem_full.rgba, baseline_full_rgba,
        "in-memory full-page RGBA must match file-backed pdftoppm bit-for-bit"
    );

    // 2. Exact top-left 900x600 viewport parity.
    let vp_top_left = PixelViewport {
        x: 0,
        y: 0,
        width: 900,
        height: 600,
    };
    let mem_top_left = rasterizer
        .rasterize_preview(&preview, PreviewRasterRequest::viewport(150, vp_top_left))
        .expect("in-memory top-left viewport raster");
    assert_eq!((mem_top_left.width, mem_top_left.height), (900, 600));
    let expected_top_left = crop_rgba(&baseline_full_rgba, full_w, full_h, vp_top_left);
    assert_eq!(
        mem_top_left.rgba, expected_top_left,
        "top-left 900x600 viewport must match cropped full-page RGBA bit-for-bit"
    );

    // 3. Exact off-origin 900x600 viewport parity covering text + loom.png + embedded.pdf Form.
    let vp_off_origin = PixelViewport {
        x: 180,
        y: 260,
        width: 900,
        height: 600,
    };
    let mem_off_origin = rasterizer
        .rasterize_preview(&preview, PreviewRasterRequest::viewport(150, vp_off_origin))
        .expect("in-memory off-origin viewport raster");
    assert_eq!((mem_off_origin.width, mem_off_origin.height), (900, 600));
    let expected_off_origin = crop_rgba(&baseline_full_rgba, full_w, full_h, vp_off_origin);
    assert_eq!(
        mem_off_origin.rgba, expected_off_origin,
        "off-origin 900x600 viewport must match cropped full-page RGBA bit-for-bit"
    );
    let non_white_pixels = mem_off_origin
        .rgba
        .chunks_exact(4)
        .filter(|px| px[0] != 255 || px[1] != 255 || px[2] != 255)
        .count();
    assert!(
        non_white_pixels > 10_000,
        "off-origin viewport should cover substantial rendered content (got {non_white_pixels} non-white pixels)"
    );

    // 4. Partial out-of-bounds crop on real Poppler rejected with UnexpectedDimensions.
    let oob_vp = PixelViewport {
        x: 1100,
        y: 1600,
        width: 300,
        height: 400,
    };
    let oob_err = rasterizer
        .rasterize_preview(&preview, PreviewRasterRequest::viewport(150, oob_vp))
        .expect_err("partial out-of-bounds crop must fail closed");
    assert!(
        matches!(
            oob_err,
            PreviewRasterError::UnexpectedDimensions {
                expected: Some((300, 400)),
                actual: (141, 154),
                ..
            }
        ),
        "unexpected error for partial OOB crop: {oob_err:?}"
    );

    // 5. No files written into live owner workspace, and same-owner continuation + commit unchanged.
    verify_inventory(&pre_files, &chain.run_dir, "live workspace untouched by raster");
    let final_status = owner.try_continue().expect("continue after raster");
    assert!(!final_status.exit_failure && final_status.pages == 3);
    let cand_terminal = terminal(&owner);
    let committed = owner.commit().expect("commit after raster");
    assert_eq!(committed.continuity_head, Some(2));
    assert_committed_matches_oracle(&committed, &cand_terminal, &oracle, "edit1 after raster");

    let _ = std::fs::remove_dir_all(&root);
}

/// Single paired release measurement on the approved three-page article fixture
/// (`EDITED1`..`EDITED9`, pairs 1..2 warmup, pairs 3..9 measured n=7, alternating
/// order) comparing:
/// - Primary viewport pair (same exported preview bytes, same off-origin 900x600
///   viewport at 150 DPI):
///   - Arm A: existing file write + fsync + full-page `pdftoppm` (1241x1754) + RGBA + crop
///   - Arm B: new in-memory `memfd` + viewport `pdftoppm` (`-x 180 -y 260 -W 900 -H 600`) + RGBA
/// - Separate full-page pair (kept distinct from viewport claims):
///   - Full-page Arm A: file write + fsync + full-page `pdftoppm` + RGBA
///   - Full-page Arm B: in-memory `memfd` + full-page `pdftoppm` + RGBA
#[cfg(target_os = "linux")]
#[test]
#[ignore]
fn paired_release_in_memory_viewport_vs_file_full_page_crop_perf() {
    let Some(format) = require_format() else {
        return;
    };
    assert!(
        Path::new(PDFTOPPM).is_file(),
        "pdftoppm missing at {PDFTOPPM}"
    );

    let root = scratch("preview-raster-paired-perf");
    let template = build_article_template(&format, &root);
    let chain = start_warm_continuity_chain(&format, &template, &root, "live");
    let preview_dir = root.join("previews");
    std::fs::create_dir_all(&preview_dir).expect("previews dir");

    let vp = PixelViewport {
        x: 180,
        y: 260,
        width: 900,
        height: 600,
    };
    let rasterizer = PopplerPreviewRasterizer::new();

    println!(
        "SECTION=VIEWPORT_900x600_AT_180_260\n\
         pair\tedit\trole\torder\t\
         edit_to_pdf_ms\t\
         a_file_sync_ms\ta_full_raster_ms\ta_crop_ms\ta_viewport_wall_ms\t\
         b_viewport_wall_ms\tviewport_save_ms\t\
         a_e2e_ms\tb_e2e_ms\te2e_save_ms\t\
         matching_pixels\ttotal_pixels\tnon_white_pixels"
    );

    let mut previews = Vec::with_capacity(EDITED_MARKERS.len());
    let mut edit_to_pdf_m = Vec::new();
    let mut a_sync_m = Vec::new();
    let mut a_full_raster_m = Vec::new();
    let mut a_crop_m = Vec::new();
    let mut a_vp_wall_m = Vec::new();
    let mut b_vp_wall_m = Vec::new();
    let mut vp_save_m = Vec::new();
    let mut a_e2e_m = Vec::new();
    let mut b_e2e_m = Vec::new();
    let mut e2e_save_m = Vec::new();

    for (idx, marker) in EDITED_MARKERS.iter().enumerate() {
        let pair = idx + 1;
        let measured = pair >= 3;
        let role = if measured { "measured" } else { "warmup" };
        let a_first = pair % 2 == 1;
        let order = if a_first { "A_then_B" } else { "B_then_A" };
        let edited_source = ARTICLE_SOURCE.replace(ORIGINAL_MARKER, marker);

        let t_edit = Instant::now();
        std::fs::write(chain.run_dir.join("main.tex"), &edited_source).expect("write edit");
        chain
            .session
            .request_source_revision(&disk_request())
            .expect("request edit");
        let admission = chain
            .capture
            .admit_main_suffix_edit(&chain.session, EditedInput::Disk)
            .expect("admit edit");
        let mut owner = chain
            .capture
            .instantiate_edited(admission)
            .expect("instantiate edit");
        match owner
            .try_continue_until(ShippedPageTarget::new(2).expect("target 2"))
            .expect("continue to page 2")
        {
            RunUntil::Paused(status) => assert_eq!(status.pages, 2),
            RunUntil::Finished(status) => panic!("finished early: {status:?}"),
        }
        let preview = owner
            .export_last_shipped_page_preview()
            .expect("export paused preview");
        let edit_to_pdf_ns = t_edit.elapsed().as_nanos();
        assert_eq!(preview.page_number, 2);

        let pdf_path = preview_dir.join(format!("pair-{pair:02}-vp-a.pdf"));
        let run_arm_a = || {
            let t0 = Instant::now();
            write_preview_file_synced(&pdf_path, &preview.bytes);
            let t1 = Instant::now();
            let (fw, fh, full_rgba) = render_preview_pdf_p6_rgba(&pdf_path);
            let t2 = Instant::now();
            assert_eq!((fw, fh), (1241, 1754));
            let cropped = crop_rgba(&full_rgba, fw, fh, vp);
            let t3 = Instant::now();
            (
                t1.duration_since(t0).as_nanos(),
                t2.duration_since(t1).as_nanos(),
                t3.duration_since(t2).as_nanos(),
                t3.duration_since(t0).as_nanos(),
                cropped,
            )
        };
        let run_arm_b = || {
            let t0 = Instant::now();
            let res = rasterizer
                .rasterize_preview(&preview, PreviewRasterRequest::viewport(150, vp))
                .expect("in-memory viewport raster");
            let dt = t0.elapsed().as_nanos();
            assert_eq!((res.width, res.height), (vp.width, vp.height));
            (dt, res.rgba)
        };

        let ((a_sync_ns, a_full_ns, a_crop_ns, a_wall_ns, a_rgba), (b_wall_ns, b_rgba)) =
            if a_first {
                let a = run_arm_a();
                let b = run_arm_b();
                (a, b)
            } else {
                let b = run_arm_b();
                let a = run_arm_a();
                (a, b)
            };

        let total_pixels = (vp.width as usize) * (vp.height as usize);
        let matching_pixels = a_rgba
            .chunks_exact(4)
            .zip(b_rgba.chunks_exact(4))
            .filter(|(a, b)| a == b)
            .count();
        assert_eq!(
            matching_pixels, total_pixels,
            "pair {pair}: viewport pixels diverged"
        );
        let non_white_pixels = b_rgba
            .chunks_exact(4)
            .filter(|px| px[0] != 255 || px[1] != 255 || px[2] != 255)
            .count();

        // Continue and commit the same paused owner against clean oracle.
        let oracle = run_clean_oracle(&format, &chain.run_dir, &root, &format!("p{pair}"));
        let final_status = owner.try_continue().expect("continue");
        assert!(!final_status.exit_failure && final_status.pages == 3);
        let cand_term = terminal(&owner);
        let committed = owner.commit().expect("commit");
        assert_eq!(committed.continuity_head, Some((pair + 1) as u64));
        assert_committed_matches_oracle(&committed, &cand_term, &oracle, &format!("pair {pair}"));

        let vp_save_ns = a_wall_ns as i128 - b_wall_ns as i128;
        let a_e2e_ns = edit_to_pdf_ns + a_wall_ns;
        let b_e2e_ns = edit_to_pdf_ns + b_wall_ns;
        let e2e_save_ns = a_e2e_ns as i128 - b_e2e_ns as i128;

        let ms = |ns: u128| ns as f64 / 1_000_000.0;
        let msi = |ns: i128| ns as f64 / 1_000_000.0;
        println!(
            "{pair}\tEDITED{pair}\t{role}\t{order}\t\
             {:.3}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t\
             {:.3}\t{:+.3}\t\
             {:.3}\t{:.3}\t{:+.3}\t\
             {matching_pixels}\t{total_pixels}\t{non_white_pixels}",
            ms(edit_to_pdf_ns),
            ms(a_sync_ns),
            ms(a_full_ns),
            ms(a_crop_ns),
            ms(a_wall_ns),
            ms(b_wall_ns),
            msi(vp_save_ns),
            ms(a_e2e_ns),
            ms(b_e2e_ns),
            msi(e2e_save_ns),
        );

        if measured {
            edit_to_pdf_m.push(edit_to_pdf_ns);
            a_sync_m.push(a_sync_ns);
            a_full_raster_m.push(a_full_ns);
            a_crop_m.push(a_crop_ns);
            a_vp_wall_m.push(a_wall_ns);
            b_vp_wall_m.push(b_wall_ns);
            vp_save_m.push(vp_save_ns);
            a_e2e_m.push(a_e2e_ns);
            b_e2e_m.push(b_e2e_ns);
            e2e_save_m.push(e2e_save_ns);
        }
        previews.push(preview);
    }

    let median_i128 = |values: &[i128]| -> i128 {
        let mut s = values.to_vec();
        s.sort_unstable();
        s[s.len() / 2]
    };
    let ms = |ns: u128| ns as f64 / 1_000_000.0;
    let msi = |ns: i128| ns as f64 / 1_000_000.0;

    let full_pixels = 1241usize * 1754usize;
    let vp_pixels = (vp.width as usize) * (vp.height as usize);
    let avoided_pixels = full_pixels - vp_pixels;
    println!(
        "VIEWPORT_SUMMARY (measured n=7, 900x600 at 180,260 vs 1241x1754 full+crop): \
         viewport_wall A={:.3}ms B={:.3}ms paired_save={:+.3}ms ({:.2}x) \
         [A breakdown: file_sync={:.3}ms full_raster_rgba={:.3}ms crop={:.3}ms] | \
         e2e (edit_to_pdf={:.3}ms + raster): A={:.3}ms B={:.3}ms paired_save={:+.3}ms ({:.2}x) | \
         work_avoided: {avoided_pixels}/{full_pixels} pixels ({:.2}%), 1 file create+fsync -> 0",
        ms(median_u128(&a_vp_wall_m)),
        ms(median_u128(&b_vp_wall_m)),
        msi(median_i128(&vp_save_m)),
        median_u128(&a_vp_wall_m) as f64 / median_u128(&b_vp_wall_m).max(1) as f64,
        ms(median_u128(&a_sync_m)),
        ms(median_u128(&a_full_raster_m)),
        ms(median_u128(&a_crop_m)),
        ms(median_u128(&edit_to_pdf_m)),
        ms(median_u128(&a_e2e_m)),
        ms(median_u128(&b_e2e_m)),
        msi(median_i128(&e2e_save_m)),
        median_u128(&a_e2e_m) as f64 / median_u128(&b_e2e_m).max(1) as f64,
        (avoided_pixels as f64 / full_pixels as f64) * 100.0,
    );

    // Separate full-page comparison (file+fsync+full vs memfd+full, same 1241x1754 pixels).
    println!(
        "SECTION=FULL_PAGE_1241x1754_ONLY\n\
         pair\trole\torder\ta_full_wall_ms\tb_full_wall_ms\tfull_save_ms\tmatching_pixels\ttotal_pixels"
    );
    let mut a_fp_m = Vec::new();
    let mut b_fp_m = Vec::new();
    let mut fp_save_m = Vec::new();

    for (idx, preview) in previews.iter().enumerate() {
        let pair = idx + 1;
        let measured = pair >= 3;
        let role = if measured { "measured" } else { "warmup" };
        let a_first = pair % 2 == 1;
        let order = if a_first { "A_then_B" } else { "B_then_A" };
        let pdf_path = preview_dir.join(format!("pair-{pair:02}-full-a.pdf"));

        let run_full_a = || {
            let t0 = Instant::now();
            write_preview_file_synced(&pdf_path, &preview.bytes);
            let (fw, fh, rgba) = render_preview_pdf_p6_rgba(&pdf_path);
            let dt = t0.elapsed().as_nanos();
            assert_eq!((fw, fh), (1241, 1754));
            (dt, rgba)
        };
        let run_full_b = || {
            let t0 = Instant::now();
            let res = rasterizer
                .rasterize_preview(preview, PreviewRasterRequest::full_page(150))
                .expect("in-memory full-page raster");
            let dt = t0.elapsed().as_nanos();
            assert_eq!((res.width, res.height), (1241, 1754));
            (dt, res.rgba)
        };

        let ((a_ns, a_rgba), (b_ns, b_rgba)) = if a_first {
            let a = run_full_a();
            let b = run_full_b();
            (a, b)
        } else {
            let b = run_full_b();
            let a = run_full_a();
            (a, b)
        };
        assert_eq!(a_rgba, b_rgba, "pair {pair}: full-page pixels diverged");
        let save_ns = a_ns as i128 - b_ns as i128;
        println!(
            "{pair}\t{role}\t{order}\t{:.3}\t{:.3}\t{:+.3}\t{full_pixels}\t{full_pixels}",
            ms(a_ns),
            ms(b_ns),
            msi(save_ns),
        );
        if measured {
            a_fp_m.push(a_ns);
            b_fp_m.push(b_ns);
            fp_save_m.push(save_ns);
        }
    }

    println!(
        "FULL_PAGE_SUMMARY (measured n=7, 1241x1754 file+fsync vs memfd): \
         full_wall A={:.3}ms B={:.3}ms paired_save={:+.3}ms ({:.2}x)",
        ms(median_u128(&a_fp_m)),
        ms(median_u128(&b_fp_m)),
        msi(median_i128(&fp_save_m)),
        median_u128(&a_fp_m) as f64 / median_u128(&b_fp_m).max(1) as f64,
    );

    let _ = std::fs::remove_dir_all(&root);
}
