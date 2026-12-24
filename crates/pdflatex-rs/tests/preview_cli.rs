//! Focused subprocess CLI tests for `pdflatex-rs preview` and unchanged one-shot `pdflatex-rs`.

#[cfg(target_os = "linux")]
#[path = "support/format_path.rs"]
mod format_path;

#[cfg(target_os = "linux")]
use std::io::{BufRead as _, BufReader, Read as _};
#[cfg(target_os = "linux")]
use std::path::Path;
use std::path::PathBuf;
#[cfg(target_os = "linux")]
use std::process::{Child, Stdio};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
#[cfg(target_os = "linux")]
use std::sync::mpsc;
#[cfg(target_os = "linux")]
use std::time::{Duration, Instant};
use std::time::{SystemTime, UNIX_EPOCH};

#[cfg(target_os = "linux")]
const PROTOTYPE_WORKER: &str =
    "/var/tmp/lrs-warm-poppler-worker-2026-12-05/lrs-poppler-worker";
#[cfg(target_os = "linux")]
const PDFTOPPM: &str = "/usr/bin/pdftoppm";

static SCRATCH_SEQ: AtomicU64 = AtomicU64::new(0);

fn pdflatex_rs_bin() -> &'static str {
    env!("CARGO_BIN_EXE_pdflatex-rs")
}

fn scratch_dir(tag: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let seq = SCRATCH_SEQ.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "lrs-preview-cli-{tag}-{}-{nanos}-{seq}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).expect("create scratch dir");
    dir
}

#[cfg(target_os = "linux")]
fn resolve_format() -> Option<PathBuf> {
    if pdflatex_rs_kpse::default_selfdir().is_none() {
        eprintln!("skipping preview_cli test: TeX selfdir missing");
        return None;
    }
    let format = format_path::format_path("LRS_SESSION_FORMAT");
    if format.is_none() {
        eprintln!("skipping preview_cli test: set LRS_SESSION_FORMAT or build the schema-34 cache");
    }
    format
}

#[cfg(target_os = "linux")]
fn resolve_worker() -> Option<PathBuf> {
    if let Some(path) = std::env::var_os("LRS_POPPLER_WORKER") {
        let p = PathBuf::from(path);
        return p.is_file().then_some(p);
    }
    let p = PathBuf::from(PROTOTYPE_WORKER);
    p.is_file().then_some(p)
}

#[cfg(target_os = "linux")]
struct ChildGuard {
    child: Option<Child>,
}

#[cfg(target_os = "linux")]
impl ChildGuard {
    fn new(child: Child) -> Self {
        Self { child: Some(child) }
    }

    fn id(&self) -> u32 {
        self.child.as_ref().expect("child live").id()
    }

    fn wait_timeout(&mut self, timeout: Duration) -> std::process::ExitStatus {
        let deadline = Instant::now() + timeout;
        let child = self.child.as_mut().expect("child live");
        loop {
            if let Some(status) = child.try_wait().expect("try_wait") {
                self.child = None;
                return status;
            }
            if Instant::now() >= deadline {
                let _ = child.kill();
                let status = child.wait().expect("wait after kill");
                self.child = None;
                panic!("child did not exit cleanly within {timeout:?} (status: {status:?})");
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }
}

#[cfg(target_os = "linux")]
impl Drop for ChildGuard {
    fn drop(&mut self) {
        if let Some(mut child) = self.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

#[cfg(target_os = "linux")]
fn decode_rgb_png(bytes: &[u8]) -> (u32, u32, Vec<u8>) {
    assert!(bytes.len() >= 8 && &bytes[..8] == &[137, 80, 78, 71, 13, 10, 26, 10]);
    let mut pos = 8usize;
    let mut width = 0u32;
    let mut height = 0u32;
    let mut channels = 0usize;
    let mut idat = Vec::new();
    while pos + 12 <= bytes.len() {
        let len = u32::from_be_bytes([
            bytes[pos],
            bytes[pos + 1],
            bytes[pos + 2],
            bytes[pos + 3],
        ]) as usize;
        let kind = &bytes[pos + 4..pos + 8];
        let body = &bytes[pos + 8..pos + 8 + len];
        pos += 12 + len;
        match kind {
            b"IHDR" => {
                width = u32::from_be_bytes([body[0], body[1], body[2], body[3]]);
                height = u32::from_be_bytes([body[4], body[5], body[6], body[7]]);
                assert_eq!(body[8], 8, "expected 8-bit PNG samples");
                channels = match body[9] {
                    0 => 1,
                    2 => 3,
                    value => panic!("unexpected PNG color type {value}"),
                };
            }
            b"IDAT" => idat.extend_from_slice(body),
            b"IEND" => break,
            _ => {}
        }
    }
    let mut raw = Vec::new();
    flate2::read::ZlibDecoder::new(idat.as_slice())
        .read_to_end(&mut raw)
        .expect("inflate PNG IDAT");
    assert_ne!(channels, 0, "missing PNG IHDR");
    let stride = 1 + (width as usize) * channels;
    assert_eq!(raw.len(), stride * (height as usize));
    let mut rgb = Vec::with_capacity((width as usize) * (height as usize) * 3);
    for row in raw.chunks_exact(stride) {
        assert_eq!(row[0], 0);
        if channels == 1 {
            for &gray in &row[1..] {
                rgb.extend_from_slice(&[gray; 3]);
            }
        } else {
            rgb.extend_from_slice(&row[1..]);
        }
    }
    (width, height, rgb)
}

#[cfg(target_os = "linux")]
fn pdftoppm_page_rgb(pdf_path: &Path, page: usize, dpi: u32) -> (u32, u32, Vec<u8>) {
    let page_str = page.to_string();
    let dpi_str = dpi.to_string();
    let out = Command::new(PDFTOPPM)
        .args(["-r", &dpi_str, "-f", &page_str, "-l", &page_str, "-singlefile"])
        .arg(pdf_path)
        .output()
        .expect("pdftoppm");
    assert!(
        out.status.success(),
        "pdftoppm failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let data = &out.stdout;
    assert!(data.starts_with(b"P6"));
    let mut pos = 2usize;
    let next_u32 = |buf: &[u8], idx: &mut usize| -> u32 {
        while *idx < buf.len() && buf[*idx].is_ascii_whitespace() {
            *idx += 1;
        }
        let start = *idx;
        while *idx < buf.len() && buf[*idx].is_ascii_digit() {
            *idx += 1;
        }
        std::str::from_utf8(&buf[start..*idx])
            .unwrap()
            .parse::<u32>()
            .unwrap()
    };
    let w = next_u32(data, &mut pos);
    let h = next_u32(data, &mut pos);
    let maxval = next_u32(data, &mut pos);
    assert_eq!(maxval, 255);
    pos += 1;
    let rgb = data[pos..].to_vec();
    assert_eq!(rgb.len(), (w as usize) * (h as usize) * 3);
    (w, h, rgb)
}

#[cfg(target_os = "linux")]
fn assert_png_matches_pdf_page(
    png_path: &Path,
    pdf_path: &Path,
    page: usize,
    dpi: u32,
    using_worker: bool,
    label: &str,
) {
    let png_bytes = std::fs::read(png_path).expect("read png");
    let (w, h, rgb) = decode_rgb_png(&png_bytes);
    let (ow, oh, orgb) = pdftoppm_page_rgb(pdf_path, page, dpi);
    if using_worker {
        assert!(w.abs_diff(ow) <= 1 && h.abs_diff(oh) <= 1, "{label}: dims {w}x{h} vs {ow}x{oh}");
    } else {
        assert_eq!((w, h), (ow, oh), "{label}: dims mismatch");
    }
    let min_w = w.min(ow) as usize;
    let min_h = h.min(oh) as usize;
    let mut diff_px = 0usize;
    for y in 0..min_h {
        let a = &rgb[y * (w as usize) * 3..y * (w as usize) * 3 + min_w * 3];
        let b = &orgb[y * (ow as usize) * 3..y * (ow as usize) * 3 + min_w * 3];
        if a != b {
            for (pa, pb) in a.chunks_exact(3).zip(b.chunks_exact(3)) {
                if pa != pb {
                    diff_px += 1;
                }
            }
        }
    }
    assert_eq!(diff_px, 0, "{label}: {diff_px} differing RGB pixels vs oracle PDF");
}

#[test]
fn preview_cli_help_shell_escape_and_output_guardrails() {
    let help = Command::new(pdflatex_rs_bin())
        .args(["preview", "--help"])
        .output()
        .expect("run help");
    assert!(help.status.success());
    let stdout = String::from_utf8_lossy(&help.stdout);
    assert!(stdout.contains("--watch"));
    assert!(stdout.contains("--page-only"));
    assert!(stdout.contains("--fmt"));
    assert!(stdout.contains("--page"));
    assert!(stdout.contains("--output"));
    assert!(stdout.contains("--worker"));

    // Unrestricted shell escape must be refused (no widening).
    let root = scratch_dir("guardrails");
    let doc_dir = root.join("doc");
    std::fs::create_dir_all(&doc_dir).unwrap();
    let fake_fmt = root.join("fake.lfmt");
    std::fs::write(&fake_fmt, b"not-a-format").unwrap();
    std::fs::write(doc_dir.join("main.tex"), b"\\bye\n").unwrap();

    let shell_err = Command::new(pdflatex_rs_bin())
        .current_dir(&doc_dir)
        .args([
            "preview",
            "--fmt",
            &fake_fmt.display().to_string(),
            "--shell-escape",
            "main.tex",
        ])
        .output()
        .expect("run shell-escape check");
    assert!(!shell_err.status.success());
    let stderr = String::from_utf8_lossy(&shell_err.stderr);
    assert!(
        stderr.contains("unrestricted shell escape"),
        "expected shell-escape refusal, got: {stderr}"
    );

    // Output inside document directory must be refused cleanly.
    let inside_err = Command::new(pdflatex_rs_bin())
        .current_dir(&doc_dir)
        .args([
            "preview",
            "--fmt",
            &fake_fmt.display().to_string(),
            "--output",
            "inside.png",
            "main.tex",
        ])
        .output()
        .expect("run output guardrail");
    assert!(!inside_err.status.success());
    let stderr = String::from_utf8_lossy(&inside_err.stderr);
    assert!(
        stderr.contains("outside the document directory"),
        "expected outside-directory refusal, got: {stderr}"
    );

    // --page-only without --watch must be refused cleanly.
    let page_only_err = Command::new(pdflatex_rs_bin())
        .current_dir(&doc_dir)
        .args([
            "preview",
            "--page-only",
            "--fmt",
            &fake_fmt.display().to_string(),
            "main.tex",
        ])
        .output()
        .expect("run --page-only without --watch check");
    assert!(!page_only_err.status.success());
    let stderr = String::from_utf8_lossy(&page_only_err.stderr);
    assert!(
        stderr.contains("--watch"),
        "expected --page-only requires --watch refusal, got: {stderr}"
    );

    // Invalid jobnames (traversal, separators, backslash, dot/parent) must be
    // rejected before constructing any paths or creating any files.
    for bad_job in ["../escape", "sub/job", "sub\\job", "..", "."] {
        let bad = Command::new(pdflatex_rs_bin())
            .current_dir(&doc_dir)
            .args([
                "preview",
                "--fmt",
                &fake_fmt.display().to_string(),
                "--jobname",
                bad_job,
                "main.tex",
            ])
            .output()
            .expect("run jobname guardrail");
        assert!(
            !bad.status.success(),
            "expected --jobname {bad_job:?} to be rejected"
        );
        let stderr = String::from_utf8_lossy(&bad.stderr);
        assert!(
            stderr.contains("jobname"),
            "expected jobname diagnostic for {bad_job:?}, got: {stderr}"
        );
    }

    let _ = std::fs::remove_dir_all(&root);
}

#[cfg(target_os = "linux")]
#[test]
fn preview_cli_watch_multiple_edits_error_preservation_and_oneshot_pdf() {
    let Some(format) = resolve_format() else {
        return;
    };
    if !Path::new(PDFTOPPM).is_file() {
        eprintln!("skipping preview_cli test: pdftoppm missing");
        return;
    }

    let root = scratch_dir("watch-e2e");
    let doc_dir = root.join("doc");
    let out_dir = root.join("out");
    std::fs::create_dir_all(&doc_dir).unwrap();
    std::fs::create_dir_all(&out_dir).unwrap();

    let doc_v0 = "\
\\documentclass{article}
\\begin{document}
\\section{First}
Page one body text.
\\newpage
\\section{Second}
Page two ORIGINAL marker text.
\\newpage
\\section{Third}
Page three tail text.
\\end{document}
";
    let main_tex = doc_dir.join("main.tex");
    std::fs::write(&main_tex, doc_v0).unwrap();

    // 1. Verify ordinary one-shot CLI PDF compilation is completely unchanged
    //    (and settles main.aux cleanly for the warm watch test).
    for pass in 1..=2 {
        let oneshot = Command::new(pdflatex_rs_bin())
            .current_dir(&doc_dir)
            .args([
                &format!("-fmt={}", format.display()),
                "-progname=pdflatex",
                "-interaction=nonstopmode",
                "main.tex",
            ])
            .output()
            .expect("run one-shot pdflatex-rs");
        assert!(
            oneshot.status.success(),
            "one-shot pass {pass} failed: {}",
            String::from_utf8_lossy(&oneshot.stderr)
        );
    }
    let main_pdf = doc_dir.join("main.pdf");
    let pdf_bytes = std::fs::read(&main_pdf).expect("one-shot main.pdf");
    assert!(pdf_bytes.starts_with(b"%PDF-"), "one-shot must write valid PDF");
    assert!(doc_dir.join("main.aux").is_file(), "one-shot must write main.aux");
    assert!(doc_dir.join("main.log").is_file(), "one-shot must write main.log");

    // 2. Launch `pdflatex-rs preview --watch` in one persistent process.
    let output_png = out_dir.join("page2.png");
    let worker = resolve_worker();
    let using_worker = worker.is_some();

    let mut cmd = Command::new(pdflatex_rs_bin());
    cmd.current_dir(&doc_dir)
        .args([
            "preview",
            "--watch",
            "--fmt",
            &format.display().to_string(),
            "--page",
            "2",
            "--dpi",
            "120",
            "--output",
            &output_png.display().to_string(),
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit());
    if let Some(ref w) = worker {
        cmd.args(["--worker", &w.display().to_string()]);
    }
    cmd.arg("main.tex");

    let mut child = cmd.spawn().expect("spawn pdflatex-rs preview --watch");
    let stdout = child.stdout.take().expect("piped stdout");
    let mut guard = ChildGuard::new(child);

    let (tx, rx) = mpsc::channel::<String>();
    let reader_handle = std::thread::spawn(move || {
        let reader = BufReader::new(stdout);
        for line in reader.lines() {
            match line {
                Ok(line) => {
                    if tx.send(line).is_err() {
                        break;
                    }
                }
                Err(_) => break,
            }
        }
    });

    let next_line = |label: &str| -> String {
        rx.recv_timeout(Duration::from_secs(30))
            .unwrap_or_else(|e| panic!("timed out waiting for preview status ({label}): {e}"))
    };

    // Initial render
    let line1 = next_line("initial");
    assert!(
        line1.starts_with("ok rev=1 mode=fresh page=2 ")
            && line1.contains(" render_ms=")
            && line1.contains(" total_ms="),
        "unexpected rev 1 line: {line1}"
    );
    assert_png_matches_pdf_page(&output_png, &main_pdf, 2, 120, using_worker, "watch rev 1");
    let png_v0 = std::fs::read(&output_png).expect("read png v0");

    // Edit 1: page-2 body edit -> fast retained path from p1 checkpoint
    let doc_v1 = doc_v0.replace("ORIGINAL", "EDITED01");
    std::fs::write(&main_tex, &doc_v1).unwrap();
    let line2 = next_line("page-2 edit");
    assert!(
        line2.starts_with("ok rev=2 mode=fast page=2 checkpoint=p1 "),
        "expected fast p1 edit, got: {line2}"
    );
    assert_png_matches_pdf_page(&output_png, &main_pdf, 2, 120, using_worker, "watch rev 2");
    let png_v1 = std::fs::read(&output_png).expect("read png v1");
    assert_ne!(png_v1, png_v0, "edit 1 must visibly update PNG");

    // Edit 2: TeX error -> error line once (no spin), prior PNG preserved byte-for-byte
    let doc_broken = doc_v1.replace("EDITED01", "\\undefinedwatchcmd{}");
    std::fs::write(&main_tex, &doc_broken).unwrap();
    let line3 = next_line("tex error");
    assert!(
        line3.starts_with("error rev=3 reason=tex-error preserved=true"),
        "expected tex-error status line, got: {line3}"
    );
    assert_eq!(
        std::fs::read(&output_png).expect("read png after error"),
        png_v1,
        "prior PNG must stay byte-identical on TeX error"
    );
    assert!(
        rx.recv_timeout(Duration::from_millis(350)).is_err(),
        "stable error must not spin or emit duplicate error lines"
    );

    // Edit 3: recovery edit -> fast path again, updated PNG matches clean one-shot oracle
    let doc_v2 = doc_v0.replace("ORIGINAL", "RECOVER2");
    std::fs::write(&main_tex, &doc_v2).unwrap();
    let line4 = next_line("recovery edit");
    assert!(
        line4.starts_with("ok rev=4 mode=fast page=2 checkpoint=p1 "),
        "expected fast recovery edit, got: {line4}"
    );
    let oracle_dir = root.join("oracle-v2");
    std::fs::create_dir_all(&oracle_dir).unwrap();
    std::fs::write(oracle_dir.join("main.tex"), &doc_v2).unwrap();
    std::fs::copy(doc_dir.join("main.aux"), oracle_dir.join("main.aux")).unwrap();
    let oracle_run = Command::new(pdflatex_rs_bin())
        .current_dir(&oracle_dir)
        .args([
            &format!("-fmt={}", format.display()),
            "-progname=pdflatex",
            "-interaction=nonstopmode",
            "main.tex",
        ])
        .output()
        .expect("run one-shot oracle");
    assert!(oracle_run.status.success(), "one-shot oracle failed");
    assert_png_matches_pdf_page(
        &output_png,
        &oracle_dir.join("main.pdf"),
        2,
        120,
        using_worker,
        "watch rev 4 vs clean one-shot oracle",
    );
    let png_v2 = std::fs::read(&output_png).expect("read png v2");
    assert_ne!(png_v2, png_v1, "recovery edit must update PNG pixels");
    assert_ne!(png_v2, png_v0, "recovery edit must differ from initial PNG");

    // Clean teardown via SIGTERM
    let pid = guard.id() as libc::pid_t;
    let rc = unsafe { libc::kill(pid, libc::SIGTERM) };
    assert_eq!(rc, 0, "SIGTERM failed");
    let status = guard.wait_timeout(Duration::from_secs(5));
    assert!(status.success(), "expected clean exit on SIGTERM, got: {status:?}");
    let _ = reader_handle.join();

    let _ = std::fs::remove_dir_all(&root);
}

#[cfg(target_os = "linux")]
#[test]
fn preview_cli_watch_page_only_freshness_errors_and_complete_parity() {
    let Some(format) = resolve_format() else {
        return;
    };
    if !Path::new(PDFTOPPM).is_file() {
        eprintln!("skipping preview_cli page-only test: pdftoppm missing");
        return;
    }

    let root = scratch_dir("watch-page-only-e2e");
    let complete_dir = root.join("complete");
    let page_only_dir = root.join("page-only");
    let out_dir = root.join("out");
    std::fs::create_dir_all(&complete_dir).unwrap();
    std::fs::create_dir_all(&page_only_dir).unwrap();
    std::fs::create_dir_all(&out_dir).unwrap();

    let doc_v0 = "\
\\documentclass{article}
\\begin{document}
\\section{First}
Page one body text.
\\newpage
\\section{Second}
Page two BASELINE marker text.
\\newpage
\\section{Third}
Page three tail text.
\\end{document}
";
    for dir in [&complete_dir, &page_only_dir] {
        std::fs::write(dir.join("main.tex"), doc_v0).unwrap();
        for pass in 1..=2 {
            let oneshot = Command::new(pdflatex_rs_bin())
                .current_dir(dir)
                .args([
                    &format!("-fmt={}", format.display()),
                    "-progname=pdflatex",
                    "-interaction=nonstopmode",
                    "main.tex",
                ])
                .output()
                .expect("run one-shot baseline");
            assert!(
                oneshot.status.success(),
                "baseline pass {pass} failed: {}",
                String::from_utf8_lossy(&oneshot.stderr)
            );
        }
    }

    let worker = resolve_worker();
    let spawn_watch = |doc_dir: &Path, out_png: &Path, page_only: bool| {
        let mut cmd = Command::new(pdflatex_rs_bin());
        cmd.current_dir(doc_dir).args(["preview", "--watch"]);
        if page_only {
            cmd.arg("--page-only");
        }
        cmd.args([
            "--fmt",
            &format.display().to_string(),
            "--page",
            "2",
            "--dpi",
            "120",
            "--output",
            &out_png.display().to_string(),
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit());
        if let Some(ref w) = worker {
            cmd.args(["--worker", &w.display().to_string()]);
        }
        cmd.arg("main.tex");
        let mut child = cmd.spawn().expect("spawn pdflatex-rs preview --watch");
        let stdout = child.stdout.take().expect("piped stdout");
        let guard = ChildGuard::new(child);
        let (tx, rx) = mpsc::channel::<String>();
        let handle = std::thread::spawn(move || {
            let reader = BufReader::new(stdout);
            for line in reader.lines() {
                match line {
                    Ok(line) => {
                        if tx.send(line).is_err() {
                            break;
                        }
                    }
                    Err(_) => break,
                }
            }
        });
        (guard, rx, handle)
    };

    let complete_png = out_dir.join("complete-p2.png");
    let page_only_png = out_dir.join("page-only-p2.png");
    let (complete_guard, complete_rx, complete_reader) =
        spawn_watch(&complete_dir, &complete_png, false);
    let (po_guard, po_rx, po_reader) = spawn_watch(&page_only_dir, &page_only_png, true);

    let recv = |rx: &mpsc::Receiver<String>, label: &str| -> String {
        rx.recv_timeout(Duration::from_secs(30))
            .unwrap_or_else(|e| panic!("timed out waiting for status ({label}): {e}"))
    };

    // Rev 1: both complete and page-only start with full committed fresh baseline.
    let c_line1 = recv(&complete_rx, "complete rev 1");
    let p_line1 = recv(&po_rx, "page-only rev 1");
    assert!(c_line1.starts_with("ok rev=1 mode=fresh page=2 "), "{c_line1}");
    assert!(p_line1.starts_with("ok rev=1 mode=fresh page=2 "), "{p_line1}");
    assert!(!p_line1.contains("commit=skipped"), "{p_line1}");
    let png_c0 = std::fs::read(&complete_png).unwrap();
    let png_p0 = std::fs::read(&page_only_png).unwrap();
    assert_eq!(png_p0, png_c0, "rev 1 PNG must match complete warm run");

    let po_pdf = page_only_dir.join("main.pdf");
    let po_aux = page_only_dir.join("main.aux");
    let po_log = page_only_dir.join("main.log");
    let base_pdf = std::fs::read(&po_pdf).unwrap();
    let base_aux = std::fs::read(&po_aux).unwrap();
    let base_log = std::fs::read(&po_log).unwrap();
    let base_pdf_mtime = std::fs::metadata(&po_pdf).unwrap().modified().unwrap();
    let base_aux_mtime = std::fs::metadata(&po_aux).unwrap().modified().unwrap();

    // Edit 1: page-2 body edit -> page-only publishes exact same PNG as complete warm run
    // without touching persistent .pdf/.aux/.log.
    let doc_v1 = doc_v0.replace("BASELINE", "EDITONE1");
    std::fs::write(complete_dir.join("main.tex"), &doc_v1).unwrap();
    std::fs::write(page_only_dir.join("main.tex"), &doc_v1).unwrap();
    let c_line2 = recv(&complete_rx, "complete edit 1");
    let p_line2 = recv(&po_rx, "page-only edit 1");
    assert!(c_line2.starts_with("ok rev=2 mode=fast page=2 checkpoint=p1 "), "{c_line2}");
    assert!(
        p_line2.starts_with("ok rev=2 mode=page-only page=2 checkpoint=p1 ")
            && p_line2.contains(" commit=skipped "),
        "unexpected page-only status: {p_line2}"
    );
    let png_c1 = std::fs::read(&complete_png).unwrap();
    let png_p1 = std::fs::read(&page_only_png).unwrap();
    assert_eq!(png_p1, png_c1, "page-only PNG must equal complete warm run PNG");
    assert_ne!(png_p1, png_p0, "edit 1 must visibly update PNG");
    assert_eq!(std::fs::read(&po_pdf).unwrap(), base_pdf);
    assert_eq!(std::fs::read(&po_aux).unwrap(), base_aux);
    assert_eq!(std::fs::read(&po_log).unwrap(), base_log);
    assert_eq!(
        std::fs::metadata(&po_pdf).unwrap().modified().unwrap(),
        base_pdf_mtime,
        "page-only warm edit must not rewrite main.pdf"
    );
    assert_eq!(
        std::fs::metadata(&po_aux).unwrap().modified().unwrap(),
        base_aux_mtime,
        "page-only warm edit must not rewrite main.aux"
    );

    // Edit 2: concurrent / rapid back-to-back saves (v2 then v3 after 20ms so v3 overlaps
    // active compile/raster/settle) -> final settled PNG MUST match complete warm run on v3.
    let doc_v2 = doc_v0.replace("BASELINE", "RAPIDTWO");
    let doc_v3 = doc_v0.replace("BASELINE", "FINAL003");
    std::fs::write(complete_dir.join("main.tex"), &doc_v3).unwrap();
    let c_line3 = recv(&complete_rx, "complete v3");
    assert!(c_line3.starts_with("ok rev=3 mode=fast page=2 checkpoint=p1 "), "{c_line3}");
    let png_c3 = std::fs::read(&complete_png).unwrap();

    std::fs::write(page_only_dir.join("main.tex"), &doc_v2).unwrap();
    std::thread::sleep(Duration::from_millis(20));
    std::fs::write(page_only_dir.join("main.tex"), &doc_v3).unwrap();
    // Wait for first status line, then drain any second status line until settled.
    let mut last_po_line = recv(&po_rx, "page-only rapid save 1");
    while let Ok(next) = po_rx.recv_timeout(Duration::from_millis(400)) {
        last_po_line = next;
    }
    assert!(
        last_po_line.contains(" mode=page-only page=2 checkpoint=p1 ")
            && last_po_line.contains(" commit=skipped "),
        "unexpected final rapid-save status: {last_po_line}"
    );
    let png_p3 = std::fs::read(&page_only_png).unwrap();
    assert_eq!(
        png_p3, png_c3,
        "concurrent/rapid save must settle on final v3 PNG matching complete warm run"
    );

    // Edit 3: in-scope TeX error on page 2 preserves prior PNG byte-for-byte without spinning.
    let doc_broken = doc_v3.replace("FINAL003", "\\undefinedpoerror{}");
    std::fs::write(page_only_dir.join("main.tex"), &doc_broken).unwrap();
    let p_err = recv(&po_rx, "page-only tex error");
    assert!(
        p_err.contains(" reason=tex-error preserved=true"),
        "expected tex-error status line, got: {p_err}"
    );
    assert_eq!(
        std::fs::read(&page_only_png).unwrap(),
        png_p3,
        "prior PNG must stay byte-identical on in-scope TeX error"
    );
    assert!(
        po_rx.recv_timeout(Duration::from_millis(300)).is_err(),
        "stable in-scope error must not spin"
    );

    // Edit 4: in-scope document shortened before target page 2 preserves prior PNG byte-for-byte.
    let doc_short = "\
\\documentclass{article}
\\begin{document}
\\section{First}
Page one body text.
\\end{document}
";
    std::fs::write(page_only_dir.join("main.tex"), doc_short).unwrap();
    let p_missing = recv(&po_rx, "page-only missing page");
    assert!(
        p_missing.contains(" reason=page-missing preserved=true"),
        "expected page-missing status line, got: {p_missing}"
    );
    assert_eq!(
        std::fs::read(&page_only_png).unwrap(),
        png_p3,
        "prior PNG must stay byte-identical when target page disappears"
    );

    // Edit 5: recovery edit v4 hits fast PageOnly and matches complete warm run PNG,
    // with persistent files still untouched from rev 1.
    let doc_v4 = doc_v0.replace("BASELINE", "RECOV004");
    std::fs::write(complete_dir.join("main.tex"), &doc_v4).unwrap();
    std::fs::write(page_only_dir.join("main.tex"), &doc_v4).unwrap();
    let c_line4 = recv(&complete_rx, "complete recovery v4");
    let p_line4 = recv(&po_rx, "page-only recovery v4");
    assert!(c_line4.starts_with("ok rev=4 mode=fast page=2 checkpoint=p1 "), "{c_line4}");
    assert!(
        p_line4.contains(" mode=page-only page=2 checkpoint=p1 ")
            && p_line4.contains(" commit=skipped "),
        "expected fast page-only recovery, got: {p_line4}"
    );
    assert_eq!(
        std::fs::read(&page_only_png).unwrap(),
        std::fs::read(&complete_png).unwrap(),
        "recovered page-only PNG must equal complete warm run PNG"
    );
    assert_eq!(std::fs::read(&po_pdf).unwrap(), base_pdf);
    assert_eq!(std::fs::read(&po_aux).unwrap(), base_aux);
    assert_eq!(std::fs::read(&po_log).unwrap(), base_log);

    for (mut guard, reader) in [(complete_guard, complete_reader), (po_guard, po_reader)] {
        let pid = guard.id() as libc::pid_t;
        let rc = unsafe { libc::kill(pid, libc::SIGTERM) };
        assert_eq!(rc, 0, "SIGTERM failed");
        let status = guard.wait_timeout(Duration::from_secs(5));
        assert!(status.success(), "expected clean SIGTERM exit, got: {status:?}");
        let _ = reader.join();
    }

    let _ = std::fs::remove_dir_all(&root);
}

#[cfg(target_os = "linux")]
#[test]
fn preview_cli_watch_close_rename_and_partial_write_coalescing() {
    use std::io::Write as _;

    let Some(format) = resolve_format() else {
        return;
    };
    if !Path::new(PDFTOPPM).is_file() {
        eprintln!("skipping preview_cli watch event test: pdftoppm missing");
        return;
    }

    let root = scratch_dir("watch-events");
    let doc_dir = root.join("doc");
    let out_dir = root.join("out");
    std::fs::create_dir_all(&doc_dir).unwrap();
    std::fs::create_dir_all(&out_dir).unwrap();

    let doc_v0 = "\
\\documentclass{article}
\\begin{document}
\\section{First}
Page one body text.
\\newpage
\\section{Second}
Page two INITIAL marker text.
\\newpage
\\section{Third}
Page three tail text.
\\end{document}
";
    let main_tex = doc_dir.join("main.tex");
    std::fs::write(&main_tex, doc_v0).unwrap();
    for pass in 1..=2 {
        let oneshot = Command::new(pdflatex_rs_bin())
            .current_dir(&doc_dir)
            .args([
                &format!("-fmt={}", format.display()),
                "-progname=pdflatex",
                "-interaction=nonstopmode",
                "main.tex",
            ])
            .output()
            .expect("baseline oneshot");
        assert!(
            oneshot.status.success(),
            "baseline pass {pass} failed: {}",
            String::from_utf8_lossy(&oneshot.stderr)
        );
    }

    let output_png = out_dir.join("page2.png");
    let worker = resolve_worker();
    let mut cmd = Command::new(pdflatex_rs_bin());
    cmd.current_dir(&doc_dir)
        .args([
            "preview",
            "--watch",
            "--page-only",
            "--fmt",
            &format.display().to_string(),
            "--page",
            "2",
            "--dpi",
            "120",
            "--output",
            &output_png.display().to_string(),
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit());
    if let Some(ref w) = worker {
        cmd.args(["--worker", &w.display().to_string()]);
    }
    cmd.arg("main.tex");

    let mut child = cmd
        .spawn()
        .expect("spawn pdflatex-rs preview --watch --page-only");
    let stdout = child.stdout.take().expect("piped stdout");
    let mut guard = ChildGuard::new(child);
    let (tx, rx) = mpsc::channel::<String>();
    let reader = std::thread::spawn(move || {
        let reader = BufReader::new(stdout);
        for line in reader.lines() {
            match line {
                Ok(line) => {
                    if tx.send(line).is_err() {
                        break;
                    }
                }
                Err(_) => break,
            }
        }
    });
    let recv = |label: &str| -> String {
        rx.recv_timeout(Duration::from_secs(30))
            .unwrap_or_else(|e| panic!("timed out waiting for status ({label}): {e}"))
    };

    let line1 = recv("initial");
    assert!(line1.starts_with("ok rev=1 mode=fresh page=2 "), "{line1}");
    let png_v0 = std::fs::read(&output_png).unwrap();

    // 1. Ordinary in-place write + close (IN_MODIFY + IN_CLOSE_WRITE).
    let doc_v1 = doc_v0.replace("INITIAL", "INPLACE1");
    std::fs::write(&main_tex, &doc_v1).unwrap();
    let line2 = recv("in-place close-write");
    assert!(
        line2.starts_with("ok rev=2 mode=page-only page=2 checkpoint=p1 ")
            && line2.contains(" commit=skipped "),
        "unexpected in-place status: {line2}"
    );
    let png_v1 = std::fs::read(&output_png).unwrap();
    assert_ne!(png_v1, png_v0);

    // 2. Atomic editor save (write sibling temp file -> close -> rename onto main.tex -> IN_MOVED_TO).
    let doc_v2 = doc_v0.replace("INITIAL", "ATOMIC02");
    let tmp_tex = doc_dir.join(".main.tex.editor.tmp");
    {
        let mut f = std::fs::File::create(&tmp_tex).unwrap();
        f.write_all(doc_v2.as_bytes()).unwrap();
        f.flush().unwrap();
    }
    // Writing/closing the unrelated temp file must not trigger a spurious rebuild.
    assert!(
        rx.recv_timeout(Duration::from_millis(60)).is_err(),
        "unrelated temp file close must not wake watch loop"
    );
    std::fs::rename(&tmp_tex, &main_tex).unwrap();
    let line3 = recv("atomic rename");
    assert!(
        line3.starts_with("ok rev=3 mode=page-only page=2 checkpoint=p1 ")
            && line3.contains(" commit=skipped "),
        "unexpected atomic rename status: {line3}"
    );
    let png_v2 = std::fs::read(&output_png).unwrap();
    assert_ne!(png_v2, png_v1);

    // 3. Chunked partial write: truncate and write first half (missing \end{document}),
    //    pause 20ms while fd remains open (IN_MODIFY without IN_CLOSE_WRITE), then write
    //    remainder and close -> watcher must coalesce until close and emit clean ok rev=4
    //    with no premature TeX error.
    let doc_v3 = doc_v0.replace("INITIAL", "PARTIAL3");
    let split = doc_v3.find("PARTIAL3").expect("marker") + 4;
    let (head, tail) = doc_v3.split_at(split);
    {
        let mut f = std::fs::OpenOptions::new()
            .write(true)
            .truncate(true)
            .open(&main_tex)
            .unwrap();
        f.write_all(head.as_bytes()).unwrap();
        f.flush().unwrap();
        std::thread::sleep(Duration::from_millis(20));
        f.write_all(tail.as_bytes()).unwrap();
        f.flush().unwrap();
    }
    let line4 = recv("chunked partial write");
    assert!(
        line4.starts_with("ok rev=4 mode=page-only page=2 checkpoint=p1 ")
            && line4.contains(" commit=skipped "),
        "partial write must coalesce until close without premature error, got: {line4}"
    );
    let png_v3 = std::fs::read(&output_png).unwrap();
    assert_ne!(png_v3, png_v2);
    assert!(
        rx.recv_timeout(Duration::from_millis(200)).is_err(),
        "no duplicate status line after settled partial write"
    );

    let pid = guard.id() as libc::pid_t;
    let rc = unsafe { libc::kill(pid, libc::SIGTERM) };
    assert_eq!(rc, 0, "SIGTERM failed");
    let status = guard.wait_timeout(Duration::from_secs(5));
    assert!(status.success(), "expected clean SIGTERM exit, got: {status:?}");
    let _ = reader.join();

    let _ = std::fs::remove_dir_all(&root);
}

#[cfg(target_os = "linux")]
#[test]
fn preview_cli_watch_complete_mode_coalesces_partial_write_after_aux_commit() {
    use std::io::Write as _;

    let Some(format) = resolve_format() else {
        return;
    };
    if !Path::new(PDFTOPPM).is_file() {
        eprintln!("skipping preview_cli complete-mode coalesce test: pdftoppm missing");
        return;
    }

    let root = scratch_dir("watch-complete-aux-coalesce");
    let doc_dir = root.join("doc");
    let out_dir = root.join("out");
    std::fs::create_dir_all(&doc_dir).unwrap();
    std::fs::create_dir_all(&out_dir).unwrap();

    let doc_v0 = "\
\\documentclass{article}
\\begin{document}
\\section{First}
Page one body text.
\\newpage
\\section{Second}
Page two INITIAL marker text.
\\newpage
\\section{Third}
Page three tail text.
\\end{document}
";
    let main_tex = doc_dir.join("main.tex");
    std::fs::write(&main_tex, doc_v0).unwrap();
    for pass in 1..=2 {
        let oneshot = Command::new(pdflatex_rs_bin())
            .current_dir(&doc_dir)
            .args([
                &format!("-fmt={}", format.display()),
                "-progname=pdflatex",
                "-interaction=nonstopmode",
                "main.tex",
            ])
            .output()
            .expect("run one-shot baseline");
        assert!(
            oneshot.status.success(),
            "baseline pass {pass} failed: {}",
            String::from_utf8_lossy(&oneshot.stderr)
        );
    }

    let output_png = out_dir.join("complete-coalesce-p2.png");
    let mut cmd = Command::new(pdflatex_rs_bin());
    cmd.current_dir(&doc_dir)
        .args([
            "preview",
            "--watch",
            "--fmt",
            &format.display().to_string(),
            "--page",
            "2",
            "--dpi",
            "120",
            "--output",
            &output_png.display().to_string(),
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit());
    if let Some(worker) = resolve_worker() {
        cmd.args(["--worker", &worker.display().to_string()]);
    }
    cmd.arg("main.tex");

    let mut child = cmd.spawn().expect("spawn pdflatex-rs preview --watch");
    let stdout = child.stdout.take().expect("piped stdout");
    let mut guard = ChildGuard::new(child);
    let (tx, rx) = mpsc::channel::<String>();
    let reader = std::thread::spawn(move || {
        let reader = BufReader::new(stdout);
        for line in reader.lines() {
            match line {
                Ok(line) => {
                    if tx.send(line).is_err() {
                        break;
                    }
                }
                Err(_) => break,
            }
        }
    });
    let recv = |label: &str| -> String {
        rx.recv_timeout(Duration::from_secs(30))
            .unwrap_or_else(|e| panic!("timed out waiting for status ({label}): {e}"))
    };

    let line1 = recv("initial");
    assert!(line1.starts_with("ok rev=1 mode=fresh page=2 "), "{line1}");

    // Edit 1 in complete watch mode commits main.pdf/main.aux/main.log, leaving
    // our own completion event on main.aux in inotify.
    let doc_v1 = doc_v0.replace("INITIAL", "EDITONE1");
    std::fs::write(&main_tex, &doc_v1).unwrap();
    let line2 = recv("complete edit 1");
    assert!(
        line2.starts_with("ok rev=2 mode=fast page=2 checkpoint=p1 "),
        "unexpected edit 1 status: {line2}"
    );
    let png_v1 = std::fs::read(&output_png).unwrap();

    // Immediately start a chunked partial write on main.tex right after complete's
    // own main.aux commit: stale main.aux IN_MOVED_TO must NOT bypass coalescing
    // for main.tex or trigger a premature error / duplicate revision.
    let doc_v2 = doc_v0.replace("INITIAL", "PARTIAL2");
    let split = doc_v2.find("PARTIAL2").expect("marker") + 4;
    let (head, tail) = doc_v2.split_at(split);
    {
        let mut f = std::fs::OpenOptions::new()
            .write(true)
            .truncate(true)
            .open(&main_tex)
            .unwrap();
        f.write_all(head.as_bytes()).unwrap();
        f.flush().unwrap();
        std::thread::sleep(Duration::from_millis(20));
        f.write_all(tail.as_bytes()).unwrap();
        f.flush().unwrap();
    }
    let line3 = recv("chunked partial write after aux commit");
    assert!(
        line3.starts_with("ok rev=3 mode=fast page=2 checkpoint=p1 "),
        "partial write after aux commit must coalesce cleanly to rev=3, got: {line3}"
    );
    let png_v2 = std::fs::read(&output_png).unwrap();
    assert_ne!(png_v2, png_v1);
    assert!(
        rx.recv_timeout(Duration::from_millis(200)).is_err(),
        "no duplicate status line after settled complete-mode partial write"
    );

    // Follow immediately with another in-place write to confirm rev=4 tracks cleanly.
    let doc_v3 = doc_v0.replace("INITIAL", "FINAL003");
    std::fs::write(&main_tex, &doc_v3).unwrap();
    let line4 = recv("follow-up in-place write");
    assert!(
        line4.starts_with("ok rev=4 mode=fast page=2 checkpoint=p1 "),
        "unexpected follow-up status: {line4}"
    );
    let png_v3 = std::fs::read(&output_png).unwrap();
    assert_ne!(png_v3, png_v2);
    assert!(
        rx.recv_timeout(Duration::from_millis(200)).is_err(),
        "no duplicate status line after follow-up complete-mode write"
    );

    let pid = guard.id() as libc::pid_t;
    let rc = unsafe { libc::kill(pid, libc::SIGTERM) };
    assert_eq!(rc, 0, "SIGTERM failed");
    let status = guard.wait_timeout(Duration::from_secs(5));
    assert!(status.success(), "expected clean SIGTERM exit, got: {status:?}");
    let _ = reader.join();

    let _ = std::fs::remove_dir_all(&root);
}
