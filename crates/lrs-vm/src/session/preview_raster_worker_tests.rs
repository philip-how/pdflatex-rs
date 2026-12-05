//! Focused reuse, exact viewport pixel parity, fault/cleanup, continuity, and
//! paired release timing tests for the optional warm Poppler preview worker.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use super::preview_tests::{
    assert_committed_matches_oracle, build_article_template, disk_request, hex_sha256,
    median_u128, require_format, run_clean_oracle, start_warm_continuity_chain, ARTICLE_SOURCE,
    EDITED_MARKERS, EXPECTED_PAIR1_PREVIEW_SHA256, ORIGINAL_MARKER, PDFTOPPM,
};
use super::snapshot::{RunUntil, ShippedPageTarget};
use super::snapshot_tests::{record_files, scratch, terminal, verify_inventory};
use super::*;

const PROTOTYPE_WORKER_PATH: &str = "/var/tmp/lrs-warm-poppler-worker-2026-12-05/lrs-poppler-worker";

fn resolve_worker_binary() -> Option<PathBuf> {
    if let Some(path) = std::env::var_os("LRS_POPPLER_WORKER") {
        let path = PathBuf::from(path);
        assert!(
            path.is_file(),
            "LRS_POPPLER_WORKER points to missing file: {}",
            path.display()
        );
        return Some(path);
    }
    let proto = PathBuf::from(PROTOTYPE_WORKER_PATH);
    if proto.is_file() {
        return Some(proto);
    }
    eprintln!(
        "skipping warm worker native test: set LRS_POPPLER_WORKER or provide {PROTOTYPE_WORKER_PATH}"
    );
    None
}

#[cfg(target_os = "linux")]
fn assert_pid_reaped(pid: u32, context: &str) {
    let rc = unsafe { libc::kill(pid as libc::pid_t, 0) };
    assert_eq!(rc, -1, "{context}: child pid {pid} must be reaped");
}

#[cfg(target_os = "linux")]
#[test]
fn warm_worker_framing_bounds_deadline_and_cleanup_controls() {
    use std::os::unix::fs::PermissionsExt;

    let root = scratch("preview-raster-worker-controls");
    let probe_path = root.join("probe_worker.py");
    let probe_src = r#"#!/usr/bin/python3
import os, struct, sys, time

mode = sys.argv[1] if len(sys.argv) > 1 else "ok"
stdin = sys.stdin.buffer
stdout = sys.stdout.buffer
stderr = sys.stderr.buffer

def read_exact(n):
    buf = bytearray()
    while len(buf) < n:
        chunk = stdin.read(n - len(buf))
        if not chunk:
            return None if len(buf) == 0 else bytes(buf)
        buf.extend(chunk)
    return bytes(buf)

def send_hello(magic=b"LRSH", ver=1, maj=25, minv=3, mic=0, flags=1):
    stdout.write(magic + struct.pack("<HHHHI", ver, maj, minv, mic, flags))
    stdout.flush()

def send_resp(req_id, status, w, h, payload, magic=b"LRSR", ver=1, override_len=None):
    plen = len(payload) if override_len is None else override_len
    stdout.write(magic + struct.pack("<HHIIII", ver, status, req_id, w, h, plen))
    if payload:
        stdout.write(payload)
    stdout.flush()

if mode == "hello-bad-magic":
    send_hello(magic=b"NOPE")
    sys.exit(0)
elif mode == "hello-bad-ver":
    send_hello(ver=2)
    sys.exit(0)
elif mode == "hello-bad-poppler":
    send_hello(maj=24, minv=2, mic=0)
    sys.exit(0)
elif mode == "hello-no-render":
    send_hello(flags=0)
    sys.exit(0)
elif mode == "hello-unknown-flag":
    send_hello(flags=3)
    sys.exit(0)
elif mode == "hello-eof":
    stderr.write(b"startup failed early\n")
    stderr.flush()
    sys.exit(4)

send_hello()

if mode == "unsolicited-stdout":
    stdout.write(b"X")
    stdout.flush()
    time.sleep(5)
    sys.exit(0)

while True:
    hdr = read_exact(36)
    if hdr is None:
        sys.exit(0)
    if len(hdr) != 36:
        sys.exit(10)
    magic, ver, flags, req_id, dpi, x, y, w, h, pdf_len = struct.unpack("<4sHHIIIIIII", hdr)
    pdf = read_exact(pdf_len)
    if pdf is None or len(pdf) != pdf_len:
        sys.exit(11)

    if mode == "recoverable":
        if b"BAD_INPUT" in pdf:
            send_resp(req_id, 2, 0, 0, b"synthetic invalid input")
        elif b"BAD_GEOM" in pdf:
            send_resp(req_id, 3, 0, 0, b"synthetic invalid geometry")
        elif b"RENDER_FAIL" in pdf:
            send_resp(req_id, 4, 0, 0, b"synthetic render failure")
        else:
            rgba = bytes([1, 2, 3, 255, 4, 5, 6, 255, 7, 8, 9, 255, 10, 11, 12, 255])
            send_resp(req_id, 0, 2, 2, rgba)
    elif mode == "bad-magic":
        send_resp(req_id, 0, 2, 2, b"", magic=b"BAD!")
        sys.exit(0)
    elif mode == "wrong-id":
        send_resp(req_id + 1, 0, 2, 2, b"\x00" * 16)
        sys.exit(0)
    elif mode == "wrong-ver":
        send_resp(req_id, 0, 2, 2, b"\x00" * 16, ver=99)
        sys.exit(0)
    elif mode == "oversized-len":
        send_resp(req_id, 0, 2, 2, b"", override_len=(64 * 1024 * 1024 + 4))
        sys.exit(0)
    elif mode == "wrong-dims":
        send_resp(req_id, 0, 1, 1, b"\x00" * 4)
        sys.exit(0)
    elif mode == "bad-payload-len":
        send_resp(req_id, 0, 2, 2, b"\x00" * 12)
        sys.exit(0)
    elif mode == "truncate":
        send_resp(req_id, 0, 2, 2, b"\x01\x02\x03\x04", override_len=16)
        sys.exit(0)
    elif mode == "spam-stderr":
        chunk = b"E" * 256
        for _ in range(100):
            stderr.write(chunk)
            stderr.flush()
        time.sleep(5)
        sys.exit(0)
    elif mode == "hang":
        time.sleep(30)
        sys.exit(0)
    elif mode == "ok":
        rgba = bytes([1, 2, 3, 255] * 4)
        send_resp(req_id, 0, 2, 2, rgba)
"#;
    std::fs::write(&probe_path, probe_src).expect("write probe");
    std::fs::set_permissions(&probe_path, std::fs::Permissions::from_mode(0o700))
        .expect("chmod probe");

    let limits = PreviewRasterLimits {
        max_pdf_bytes: 1024 * 1024,
        max_dpi: 300,
        max_width: 1024,
        max_height: 1024,
        max_pixels: 1024 * 1024,
        max_stdout_bytes: 1024 * 1024,
        max_stderr_bytes: 128,
        timeout: Duration::from_millis(250),
    };
    let sample_pdf = b"%PDF-1.7\n1 0 obj\n<<>>\nendobj\n%%EOF\n";
    let req_2x2 = PreviewRasterRequest::viewport(
        150,
        PixelViewport {
            x: 10,
            y: 20,
            width: 2,
            height: 2,
        },
    );

    // 1. Missing binary -> Spawn error.
    let err = WarmPopplerPreviewRasterizer::start(root.join("no-such-worker"), limits)
        .err()
        .expect("missing binary must fail");
    assert!(matches!(err, PreviewRasterError::Spawn(_)), "got {err:?}");

    // 2. Startup handshake rejections.
    for mode in [
        "hello-bad-magic",
        "hello-bad-ver",
        "hello-bad-poppler",
        "hello-no-render",
        "hello-unknown-flag",
        "hello-eof",
    ] {
        let err = WarmPopplerPreviewRasterizer::start_with_args(&probe_path, &[mode], limits)
            .err()
            .expect("bad handshake must fail");
        assert!(
            matches!(err, PreviewRasterError::WorkerHandshake(_)),
            "mode={mode}: got {err:?}"
        );
    }

    // 3. Recoverable worker errors preserve the same warm PID, and clean shutdown reaps.
    {
        let mut worker =
            WarmPopplerPreviewRasterizer::start_with_args(&probe_path, &["recoverable"], limits)
                .expect("start recoverable probe");
        assert_eq!(worker.poppler_version(), SUPPORTED_POPPLER_VERSION);
        let pid = worker.worker_pid().expect("live pid");

        assert!(matches!(
            worker.rasterize_pdf_bytes(b"%PDF-1.7 BAD_INPUT", req_2x2),
            Err(PreviewRasterError::InvalidInput(msg)) if msg.contains("invalid input")
        ));
        assert_eq!(worker.worker_pid(), Some(pid));

        assert!(matches!(
            worker.rasterize_pdf_bytes(b"%PDF-1.7 BAD_GEOM", req_2x2),
            Err(PreviewRasterError::InvalidGeometry(msg)) if msg.contains("invalid geometry")
        ));
        assert_eq!(worker.worker_pid(), Some(pid));

        assert!(matches!(
            worker.rasterize_pdf_bytes(b"%PDF-1.7 RENDER_FAIL", req_2x2),
            Err(PreviewRasterError::WorkerRenderFailed(msg)) if msg.contains("render failure")
        ));
        assert_eq!(worker.worker_pid(), Some(pid));

        let ok = worker
            .rasterize_pdf_bytes(sample_pdf, req_2x2)
            .expect("warm recovery after typed errors");
        assert_eq!((ok.width, ok.height), (2, 2));
        assert_eq!(ok.rgba.len(), 16);
        assert_eq!(worker.worker_pid(), Some(pid));

        worker.shutdown().expect("clean shutdown");
        assert!(!worker.is_alive());
        assert_pid_reaped(pid, "clean shutdown");
        assert!(matches!(
            worker.rasterize_pdf_bytes(sample_pdf, req_2x2),
            Err(PreviewRasterError::WorkerUnavailable(_))
        ));
    }

    // 4. Material framing, limit, stderr, idle-desync, and deadline failures:
    //    must kill+reap and poison the client so automatic reuse is impossible.
    let fault_cases: [(&str, fn(&PreviewRasterError) -> bool); 10] = [
        ("bad-magic", |e| matches!(e, PreviewRasterError::WorkerProtocol(_))),
        ("wrong-id", |e| matches!(e, PreviewRasterError::WorkerProtocol(_))),
        ("wrong-ver", |e| matches!(e, PreviewRasterError::WorkerProtocol(_))),
        ("oversized-len", |e| matches!(e, PreviewRasterError::OutputLimitExceeded { .. })),
        ("wrong-dims", |e| {
            matches!(
                e,
                PreviewRasterError::UnexpectedDimensions {
                    expected: Some((2, 2)),
                    actual: (1, 1),
                    ..
                }
            )
        }),
        ("bad-payload-len", |e| matches!(e, PreviewRasterError::WorkerProtocol(_))),
        ("truncate", |e| matches!(e, PreviewRasterError::WorkerProtocol(_))),
        ("spam-stderr", |e| {
            matches!(e, PreviewRasterError::StderrLimitExceeded { limit: 128 })
        }),
        ("hang", |e| matches!(e, PreviewRasterError::Timeout { .. })),
        ("unsolicited-stdout", |e| {
            matches!(e, PreviewRasterError::WorkerProtocol(_))
        }),
    ];

    for (mode, check) in fault_cases {
        let mut worker =
            WarmPopplerPreviewRasterizer::start_with_args(&probe_path, &[mode], limits)
                .expect("start fault probe");
        let pid = worker.worker_pid().expect("live pid");
        if mode == "unsolicited-stdout" {
            std::thread::sleep(Duration::from_millis(20));
        }
        let t0 = Instant::now();
        let err = worker
            .rasterize_pdf_bytes(sample_pdf, req_2x2)
            .expect_err("fault mode must fail");
        assert!(check(&err), "mode={mode}: unexpected error {err:?}");
        if mode == "hang" {
            assert!(t0.elapsed() < Duration::from_secs(3), "hang exceeded bound");
        }
        assert!(!worker.is_alive(), "mode={mode}: worker must be dead");
        assert_pid_reaped(pid, mode);
        // No unsafe automatic reuse after framing/timeout/limit failure.
        let second = worker
            .rasterize_pdf_bytes(sample_pdf, req_2x2)
            .expect_err("poisoned client must refuse reuse");
        assert!(
            matches!(second, PreviewRasterError::WorkerUnavailable(_)),
            "mode={mode}: expected WorkerUnavailable, got {second:?}"
        );
    }

    // 5. Dropping a live client kills and reaps its child.
    let drop_pid = {
        let worker = WarmPopplerPreviewRasterizer::start_with_args(&probe_path, &["ok"], limits)
            .expect("start drop probe");
        worker.worker_pid().expect("drop pid")
    };
    assert_pid_reaped(drop_pid, "drop cleanup");

    let _ = std::fs::remove_dir_all(&root);
}

#[cfg(target_os = "linux")]
#[test]
fn warm_worker_reuse_parity_and_continuity_on_accepted_article() {
    let Some(format) = require_format() else {
        return;
    };
    let Some(worker_bin) = resolve_worker_binary() else {
        return;
    };
    assert!(
        Path::new(PDFTOPPM).is_file(),
        "pdftoppm missing at {PDFTOPPM}"
    );

    let root = scratch("preview-raster-worker-parity");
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
    assert_eq!(hex_sha256(&preview.bytes), EXPECTED_PAIR1_PREVIEW_SHA256);

    let single_shot = PopplerPreviewRasterizer::new();
    let mut warm =
        WarmPopplerPreviewRasterizer::start(&worker_bin, PreviewRasterLimits::default())
            .expect("start warm Poppler worker");
    assert_eq!(warm.poppler_version(), SUPPORTED_POPPLER_VERSION);
    let warm_pid = warm.worker_pid().expect("warm pid");

    // 1. Full-page render on warm worker: `poppler-cpp` rounds fractional A4
    //    width (1240.16 -> 1240) whereas `pdftoppm` ceils (1241); every pixel
    //    in the overlapping 1240x1754 extent must match bit-for-bit.
    let ss_full = single_shot
        .rasterize_preview(&preview, PreviewRasterRequest::full_page(150))
        .expect("single-shot full page");
    let warm_full = warm
        .rasterize_preview(&preview, PreviewRasterRequest::full_page(150))
        .expect("warm full page");
    assert_eq!((ss_full.width, ss_full.height), (1241, 1754));
    assert_eq!((warm_full.width, warm_full.height), (1240, 1754));
    for row in 0..(warm_full.height as usize) {
        let w_start = row * (warm_full.width as usize) * 4;
        let w_end = w_start + (warm_full.width as usize) * 4;
        let s_start = row * (ss_full.width as usize) * 4;
        let s_end = s_start + (warm_full.width as usize) * 4;
        assert_eq!(
            &warm_full.rgba[w_start..w_end],
            &ss_full.rgba[s_start..s_end],
            "warm full-page row {row} diverged from single-shot"
        );
    }
    assert_eq!(warm.worker_pid(), Some(warm_pid));

    // 2. Exact top-left 900x600 viewport parity on same warm PID.
    let vp_top_left = PixelViewport {
        x: 0,
        y: 0,
        width: 900,
        height: 600,
    };
    let ss_tl = single_shot
        .rasterize_preview(&preview, PreviewRasterRequest::viewport(150, vp_top_left))
        .expect("single-shot top-left");
    let warm_tl = warm
        .rasterize_preview(&preview, PreviewRasterRequest::viewport(150, vp_top_left))
        .expect("warm top-left");
    assert_eq!(warm_tl, ss_tl, "warm top-left viewport must match single-shot");
    assert_eq!(warm.worker_pid(), Some(warm_pid));

    // 3. Exact off-origin 900x600 viewport parity covering text + loom.png + embedded.pdf.
    let vp_off = PixelViewport {
        x: 180,
        y: 260,
        width: 900,
        height: 600,
    };
    let ss_off = single_shot
        .rasterize_preview(&preview, PreviewRasterRequest::viewport(150, vp_off))
        .expect("single-shot off-origin");
    let warm_off = warm
        .rasterize_preview(&preview, PreviewRasterRequest::viewport(150, vp_off))
        .expect("warm off-origin");
    assert_eq!(warm_off, ss_off, "warm off-origin viewport must match single-shot");
    let non_white = warm_off
        .rgba
        .chunks_exact(4)
        .filter(|px| px[0] != 255 || px[1] != 255 || px[2] != 255)
        .count();
    assert!(non_white > 10_000, "expected substantial content (got {non_white})");
    assert_eq!(warm.worker_pid(), Some(warm_pid));

    // 4. Conservative MediaBox bounds reject out-of-bounds viewports client-side
    //    without disturbing the warm worker.
    for bad_vp in [
        PixelViewport { x: 1100, y: 1600, width: 300, height: 400 },
        PixelViewport { x: 1241, y: 0, width: 1, height: 1 },
        PixelViewport { x: 1242, y: 0, width: 1241, height: 1754 },
    ] {
        assert!(
            matches!(
                warm.rasterize_preview(&preview, PreviewRasterRequest::viewport(150, bad_vp)),
                Err(PreviewRasterError::InvalidGeometry(reason)) if reason.contains("outside")
            ),
            "expected client-side bounds rejection for {bad_vp:?}"
        );
        assert_eq!(warm.worker_pid(), Some(warm_pid));
    }

    // 5. Recoverable worker-side InvalidInput (corrupt PDF body with %PDF- prefix)
    //    preserves the same warm PID, followed by exact parity via PreviewRasterBackend.
    assert!(matches!(
        warm.rasterize_pdf_bytes(b"%PDF-1.7\nnot valid pdf body\n", PreviewRasterRequest::viewport(150, vp_off)),
        Err(PreviewRasterError::InvalidInput(_))
    ));
    assert_eq!(warm.worker_pid(), Some(warm_pid));

    let mut ss_backend = PreviewRasterBackend::SingleShot(single_shot);
    let mut warm_backend = PreviewRasterBackend::WarmWorker(warm);
    let via_ss = ss_backend
        .rasterize_preview(&preview, PreviewRasterRequest::viewport(150, vp_off))
        .expect("single-shot via backend");
    let via_warm = warm_backend
        .rasterize_preview(&preview, PreviewRasterRequest::viewport(150, vp_off))
        .expect("warm via backend after recovery");
    assert_eq!(via_warm, via_ss);

    let PreviewRasterBackend::WarmWorker(mut warm) = warm_backend else {
        unreachable!();
    };
    assert_eq!(warm.worker_pid(), Some(warm_pid));

    // 6. Live workspace untouched; same-owner continuation + commit matches oracle.
    verify_inventory(&pre_files, &chain.run_dir, "workspace untouched by warm worker");
    let final_status = owner.try_continue().expect("continue after warm raster");
    assert!(!final_status.exit_failure && final_status.pages == 3);
    let cand_terminal = terminal(&owner);
    let committed = owner.commit().expect("commit after warm raster");
    assert_eq!(committed.continuity_head, Some(2));
    assert_committed_matches_oracle(&committed, &cand_terminal, &oracle, "edit1 after warm raster");

    // 7. Stale-work semantics preserved: advancing source request epoch invalidates
    //    a paused attempt's preview export without disturbing the warm worker.
    let edit2 = ARTICLE_SOURCE.replace(ORIGINAL_MARKER, EDITED_MARKERS[1]);
    std::fs::write(chain.run_dir.join("main.tex"), &edit2).expect("write edit2");
    chain
        .session
        .request_source_revision(&disk_request())
        .expect("request edit2");
    let adm2 = chain
        .capture
        .admit_main_suffix_edit(&chain.session, EditedInput::Disk)
        .expect("admit edit2");
    let mut stale_owner = chain
        .capture
        .instantiate_edited(adm2)
        .expect("instantiate edit2");
    match stale_owner
        .try_continue_until(ShippedPageTarget::new(2).expect("target 2"))
        .expect("pause edit2")
    {
        RunUntil::Paused(status) => assert_eq!(status.pages, 2),
        RunUntil::Finished(status) => panic!("finished early: {status:?}"),
    }
    let edit3 = ARTICLE_SOURCE.replace(ORIGINAL_MARKER, EDITED_MARKERS[2]);
    std::fs::write(chain.run_dir.join("main.tex"), &edit3).expect("write edit3");
    chain
        .session
        .request_source_revision(&disk_request())
        .expect("advance epoch to edit3");
    assert!(matches!(
        stale_owner.export_last_shipped_page_preview(),
        Err(PreviewExportError::Continuity(_))
    ));
    assert_eq!(warm.worker_pid(), Some(warm_pid));

    // 8. Clean shutdown reaps child and blocks further calls.
    warm.shutdown().expect("warm worker clean shutdown");
    assert!(!warm.is_alive());
    assert_pid_reaped(warm_pid, "warm worker shutdown");
    assert!(matches!(
        warm.rasterize_preview(&preview, PreviewRasterRequest::viewport(150, vp_off)),
        Err(PreviewRasterError::WorkerUnavailable(_))
    ));

    // 9. When the prototype executable with test fault modes is available, verify
    //    real binary hang timeout + bad-magic cleanup as well.
    let proto = Path::new(PROTOTYPE_WORKER_PATH);
    if proto.is_file() {
        let short_limits = PreviewRasterLimits {
            timeout: Duration::from_millis(120),
            ..PreviewRasterLimits::default()
        };
        let mut hang_worker = WarmPopplerPreviewRasterizer::start_with_args(
            proto,
            &["--fault-mode=hang"],
            short_limits,
        )
        .expect("start prototype hang worker");
        let hang_pid = hang_worker.worker_pid().expect("hang pid");
        let err = hang_worker
            .rasterize_preview(&preview, PreviewRasterRequest::viewport(150, vp_off))
            .expect_err("hang must time out");
        assert!(matches!(err, PreviewRasterError::Timeout { .. }), "got {err:?}");
        assert!(!hang_worker.is_alive());
        assert_pid_reaped(hang_pid, "prototype hang");
        assert!(matches!(
            hang_worker.rasterize_preview(&preview, PreviewRasterRequest::viewport(150, vp_off)),
            Err(PreviewRasterError::WorkerUnavailable(_))
        ));

        let mut bad_worker = WarmPopplerPreviewRasterizer::start_with_args(
            proto,
            &["--fault-mode=bad-magic"],
            short_limits,
        )
        .expect("start prototype bad-magic worker");
        let bad_pid = bad_worker.worker_pid().expect("bad pid");
        let err = bad_worker
            .rasterize_preview(&preview, PreviewRasterRequest::viewport(150, vp_off))
            .expect_err("bad-magic must fail");
        assert!(
            matches!(err, PreviewRasterError::WorkerProtocol(_)),
            "got {err:?}"
        );
        assert!(!bad_worker.is_alive());
        assert_pid_reaped(bad_pid, "prototype bad-magic");
    }

    let _ = std::fs::remove_dir_all(&root);
}

/// Short paired release edit-to-viewport timing on the accepted three-page
/// article (`EDITED1`..`EDITED9`, 2 warmup + 7 measured, alternating order):
/// - Shared live Rust edit-to-preview-PDF wall (`edit_to_pdf_ms`).
/// - Arm A: existing explicit single-shot `PopplerPreviewRasterizer` (`memfd` + `pdftoppm` viewport).
/// - Arm B: new explicit `WarmPopplerPreviewRasterizer` (single warm child reused across all 9 edits).
/// Scope: real Rust edit-to-viewport (article fixture, 150 DPI, 900x600 at 180,260),
/// with same-owner continuation + oracle commit verified on every pair.
#[cfg(target_os = "linux")]
#[test]
#[ignore]
fn paired_release_warm_worker_vs_single_shot_viewport_perf() {
    let Some(format) = require_format() else {
        return;
    };
    let Some(worker_bin) = resolve_worker_binary() else {
        return;
    };
    assert!(
        Path::new(PDFTOPPM).is_file(),
        "pdftoppm missing at {PDFTOPPM}"
    );

    let root = scratch("preview-raster-warm-paired-perf");
    let template = build_article_template(&format, &root);
    let chain = start_warm_continuity_chain(&format, &template, &root, "live");

    let vp = PixelViewport {
        x: 180,
        y: 260,
        width: 900,
        height: 600,
    };
    let single_shot = PopplerPreviewRasterizer::new();

    let t_start = Instant::now();
    let mut warm =
        WarmPopplerPreviewRasterizer::start(&worker_bin, PreviewRasterLimits::default())
            .expect("start warm Poppler worker");
    let startup_ns = t_start.elapsed().as_nanos();
    let warm_pid = warm.worker_pid().expect("warm pid");
    let (pmaj, pmin, pmic) = warm.poppler_version();

    println!(
        "SCOPE=REAL_RUST_EDIT_TO_VIEWPORT_ARTICLE_150DPI_900x600_AT_180_260\n\
         WORKER_BIN={}\tPOPPLER={pmaj}.{pmin}.{pmic}\tWORKER_PID={warm_pid}\tSTARTUP_MS={:.3}\n\
         pair\tedit\trole\torder\tedit_to_pdf_ms\ta_single_shot_ms\tb_warm_worker_ms\traster_save_ms\ta_e2e_ms\tb_e2e_ms\te2e_save_ms\tmatching_pixels\ttotal_pixels\tnon_white_pixels",
        worker_bin.display(),
        startup_ns as f64 / 1_000_000.0,
    );

    let mut edit_to_pdf_m = Vec::new();
    let mut a_raster_m = Vec::new();
    let mut b_raster_m = Vec::new();
    let mut raster_save_m = Vec::new();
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

        let req = PreviewRasterRequest::viewport(150, vp);
        let (a_ns, a_rgba, b_ns, b_rgba) = if a_first {
            let t0 = Instant::now();
            let a = single_shot
                .rasterize_preview(&preview, req)
                .expect("single-shot viewport");
            let a_ns = t0.elapsed().as_nanos();

            let t1 = Instant::now();
            let b = warm.rasterize_preview(&preview, req).expect("warm viewport");
            let b_ns = t1.elapsed().as_nanos();
            (a_ns, a.rgba, b_ns, b.rgba)
        } else {
            let t1 = Instant::now();
            let b = warm.rasterize_preview(&preview, req).expect("warm viewport");
            let b_ns = t1.elapsed().as_nanos();

            let t0 = Instant::now();
            let a = single_shot
                .rasterize_preview(&preview, req)
                .expect("single-shot viewport");
            let a_ns = t0.elapsed().as_nanos();
            (a_ns, a.rgba, b_ns, b.rgba)
        };
        assert_eq!(warm.worker_pid(), Some(warm_pid), "warm worker must keep same PID");

        let total_pixels = (vp.width as usize) * (vp.height as usize);
        let matching_pixels = a_rgba
            .chunks_exact(4)
            .zip(b_rgba.chunks_exact(4))
            .filter(|(a, b)| a == b)
            .count();
        assert_eq!(matching_pixels, total_pixels, "pair {pair}: RGBA diverged");
        let non_white_pixels = b_rgba
            .chunks_exact(4)
            .filter(|px| px[0] != 255 || px[1] != 255 || px[2] != 255)
            .count();

        let oracle = run_clean_oracle(&format, &chain.run_dir, &root, &format!("p{pair}"));
        let final_status = owner.try_continue().expect("continue");
        assert!(!final_status.exit_failure && final_status.pages == 3);
        let cand_term = terminal(&owner);
        let committed = owner.commit().expect("commit");
        assert_eq!(committed.continuity_head, Some((pair + 1) as u64));
        assert_committed_matches_oracle(&committed, &cand_term, &oracle, &format!("pair {pair}"));

        let raster_save_ns = a_ns as i128 - b_ns as i128;
        let a_e2e_ns = edit_to_pdf_ns + a_ns;
        let b_e2e_ns = edit_to_pdf_ns + b_ns;
        let e2e_save_ns = a_e2e_ns as i128 - b_e2e_ns as i128;

        let ms = |ns: u128| ns as f64 / 1_000_000.0;
        let msi = |ns: i128| ns as f64 / 1_000_000.0;
        println!(
            "{pair}\tEDITED{pair}\t{role}\t{order}\t{:.3}\t{:.3}\t{:.3}\t{:+.3}\t{:.3}\t{:.3}\t{:+.3}\t{matching_pixels}\t{total_pixels}\t{non_white_pixels}",
            ms(edit_to_pdf_ns),
            ms(a_ns),
            ms(b_ns),
            msi(raster_save_ns),
            ms(a_e2e_ns),
            ms(b_e2e_ns),
            msi(e2e_save_ns),
        );

        if measured {
            edit_to_pdf_m.push(edit_to_pdf_ns);
            a_raster_m.push(a_ns);
            b_raster_m.push(b_ns);
            raster_save_m.push(raster_save_ns);
            a_e2e_m.push(a_e2e_ns);
            b_e2e_m.push(b_e2e_ns);
            e2e_save_m.push(e2e_save_ns);
        }
    }

    let t_shut = Instant::now();
    warm.shutdown().expect("clean shutdown");
    let shutdown_ns = t_shut.elapsed().as_nanos();
    assert_pid_reaped(warm_pid, "perf clean shutdown");

    let median_i128 = |values: &[i128]| -> i128 {
        let mut s = values.to_vec();
        s.sort_unstable();
        s[s.len() / 2]
    };
    let ms = |ns: u128| ns as f64 / 1_000_000.0;
    let msi = |ns: i128| ns as f64 / 1_000_000.0;

    println!(
        "SUMMARY (measured n=7, real Rust edit-to-viewport, article 150 DPI 900x600 at 180,260): \
         raster_wall A_single_shot={:.3}ms B_warm_worker={:.3}ms paired_save={:+.3}ms ({:.2}x) | \
         edit_to_viewport (edit_to_pdf={:.3}ms + raster): A={:.3}ms B={:.3}ms paired_save={:+.3}ms ({:.2}x) | \
         worker_lifecycle: startup={:.3}ms shutdown={:.3}ms (pid={warm_pid})",
        ms(median_u128(&a_raster_m)),
        ms(median_u128(&b_raster_m)),
        msi(median_i128(&raster_save_m)),
        median_u128(&a_raster_m) as f64 / median_u128(&b_raster_m).max(1) as f64,
        ms(median_u128(&edit_to_pdf_m)),
        ms(median_u128(&a_e2e_m)),
        ms(median_u128(&b_e2e_m)),
        msi(median_i128(&e2e_save_m)),
        median_u128(&a_e2e_m) as f64 / median_u128(&b_e2e_m).max(1) as f64,
        ms(startup_ns),
        ms(shutdown_ns),
    );

    let _ = std::fs::remove_dir_all(&root);
}
