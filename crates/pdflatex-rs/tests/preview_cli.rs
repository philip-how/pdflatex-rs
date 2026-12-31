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

#[cfg(target_os = "linux")]
#[test]
fn preview_cli_admits_safe_viewer_catalog_and_refuses_unsafe_catalog_in_cli_and_worker_modes() {
    let Some(fmt) = resolve_format() else {
        return;
    };
    if !Path::new(PDFTOPPM).is_file() {
        return;
    }

    let root = scratch_dir("preview-cli-catalog");
    let safe_dir = root.join("safe");
    let oracle_dir = root.join("oracle");
    let unsafe_dir = root.join("unsafe");
    std::fs::create_dir_all(&safe_dir).unwrap();
    std::fs::create_dir_all(&oracle_dir).unwrap();
    std::fs::create_dir_all(&unsafe_dir).unwrap();

    let safe_tex = "\\documentclass{article}\n\
         \\pdfcatalog{/PageMode/UseOutlines}\n\
         \\begin{document}\n\
         Page one.\n\\clearpage\n\
         Page two safe viewer catalog.\n\
         \\end{document}\n";
    std::fs::write(safe_dir.join("main.tex"), safe_tex).unwrap();
    std::fs::write(oracle_dir.join("main.tex"), safe_tex).unwrap();

    // Clean full compile oracle
    let ora_out = Command::new(pdflatex_rs_bin())
        .current_dir(&oracle_dir)
        .args(["-no-shell-escape", &format!("-fmt={}", fmt.display()), "-interaction=nonstopmode", "main.tex"])
        .env("SOURCE_DATE_EPOCH", "946684800")
        .env("FORCE_SOURCE_DATE", "1")
        .env("TZ", "UTC")
        .output()
        .expect("oracle compile");
    assert!(ora_out.status.success(), "oracle compile failed");
    let ora_pdf = oracle_dir.join("main.pdf");
    let ora_pdf_bytes = std::fs::read(&ora_pdf).unwrap();
    let ora_log_bytes = std::fs::read(oracle_dir.join("main.log")).unwrap();
    let ora_aux_bytes = std::fs::read(oracle_dir.join("main.aux")).unwrap();

    // 1. Single-shot CLI (pdftoppm) mode
    let cli_png = root.join("safe-cli.png");
    let cli_out = Command::new(pdflatex_rs_bin())
        .current_dir(&safe_dir)
        .args([
            "preview",
            "--fmt",
            fmt.to_str().unwrap(),
            "--page",
            "2",
            "--dpi",
            "150",
            "--no-shell-escape",
            "--output",
            cli_png.to_str().unwrap(),
            "main.tex",
        ])
        .env("SOURCE_DATE_EPOCH", "946684800")
        .env("FORCE_SOURCE_DATE", "1")
        .env("TZ", "UTC")
        .output()
        .expect("safe cli preview");
    assert!(
        cli_out.status.success(),
        "safe cli preview failed: {}",
        String::from_utf8_lossy(&cli_out.stderr)
    );
    assert_png_matches_pdf_page(&cli_png, &ora_pdf, 2, 150, false, "safe-catalog-cli");
    assert_eq!(std::fs::read(safe_dir.join("main.pdf")).unwrap(), ora_pdf_bytes);
    assert_eq!(std::fs::read(safe_dir.join("main.log")).unwrap(), ora_log_bytes);
    assert_eq!(std::fs::read(safe_dir.join("main.aux")).unwrap(), ora_aux_bytes);

    // 2. Warm Poppler worker mode (when worker binary is present)
    if let Some(worker) = resolve_worker() {
        let wrk_dir = root.join("safe-worker");
        std::fs::create_dir_all(&wrk_dir).unwrap();
        std::fs::write(wrk_dir.join("main.tex"), safe_tex).unwrap();
        let wrk_png = root.join("safe-worker.png");
        let wrk_out = Command::new(pdflatex_rs_bin())
            .current_dir(&wrk_dir)
            .args([
                "preview",
                "--fmt",
                fmt.to_str().unwrap(),
                "--worker",
                worker.to_str().unwrap(),
                "--page",
                "2",
                "--dpi",
                "150",
                "--no-shell-escape",
                "--output",
                wrk_png.to_str().unwrap(),
                "main.tex",
            ])
            .env("SOURCE_DATE_EPOCH", "946684800")
            .env("FORCE_SOURCE_DATE", "1")
            .env("TZ", "UTC")
            .output()
            .expect("safe worker preview");
        assert!(
            wrk_out.status.success(),
            "safe worker preview failed: {}",
            String::from_utf8_lossy(&wrk_out.stderr)
        );
        assert_png_matches_pdf_page(&wrk_png, &ora_pdf, 2, 150, true, "safe-catalog-worker");
        assert_eq!(std::fs::read(wrk_dir.join("main.pdf")).unwrap(), ora_pdf_bytes);
        assert_eq!(std::fs::read(wrk_dir.join("main.log")).unwrap(), ora_log_bytes);
        assert_eq!(std::fs::read(wrk_dir.join("main.aux")).unwrap(), ora_aux_bytes);
    }

    // 3. Unsafe catalog (/OCProperties) must fail closed in CLI mode without writing PNG
    let unsafe_tex = "\\documentclass{article}\n\
         \\pdfcatalog{/PageMode/UseOutlines /OCProperties << /OCGs [] >>}\n\
         \\begin{document}\n\
         Page one.\n\\clearpage\n\
         Page two.\n\
         \\end{document}\n";
    std::fs::write(unsafe_dir.join("main.tex"), unsafe_tex).unwrap();
    let unsafe_png = root.join("unsafe.png");
    let unsafe_out = Command::new(pdflatex_rs_bin())
        .current_dir(&unsafe_dir)
        .args([
            "preview",
            "--fmt",
            fmt.to_str().unwrap(),
            "--page",
            "2",
            "--dpi",
            "150",
            "--no-shell-escape",
            "--output",
            unsafe_png.to_str().unwrap(),
            "main.tex",
        ])
        .output()
        .expect("unsafe cli preview");
    assert!(!unsafe_out.status.success(), "unsafe catalog must be refused");
    assert!(!unsafe_png.exists(), "refused preview must not create PNG");
    let stderr = String::from_utf8_lossy(&unsafe_out.stderr);
    assert!(
        stderr.contains("\\pdfcatalog"),
        "expected \\pdfcatalog refusal message, got: {stderr}"
    );
    if let Some(worker) = resolve_worker() {
        let unsafe_wrk_png = root.join("unsafe-worker.png");
        let unsafe_wrk_out = Command::new(pdflatex_rs_bin())
            .current_dir(&unsafe_dir)
            .args([
                "preview",
                "--fmt",
                fmt.to_str().unwrap(),
                "--worker",
                worker.to_str().unwrap(),
                "--page",
                "2",
                "--dpi",
                "150",
                "--no-shell-escape",
                "--output",
                unsafe_wrk_png.to_str().unwrap(),
                "main.tex",
            ])
            .output()
            .expect("unsafe worker preview");
        assert!(
            !unsafe_wrk_out.status.success(),
            "unsafe catalog must be refused in worker mode"
        );
        assert!(
            !unsafe_wrk_png.exists(),
            "refused worker preview must not create PNG"
        );
        let wstderr = String::from_utf8_lossy(&unsafe_wrk_out.stderr);
        assert!(
            wstderr.contains("\\pdfcatalog"),
            "expected \\pdfcatalog refusal message in worker mode, got: {wstderr}"
        );
    }

    // 4. Late OCG (page 1 /Properties + /OC BDC hidden by page 2 /OCProperties) must fail closed
    // in single-shot CLI and worker modes without creating PNG.
    let late_ocg_dir = root.join("late-ocg");
    std::fs::create_dir_all(&late_ocg_dir).unwrap();
    let late_ocg_tex = "\\documentclass{article}\n\
        \\pdfcompresslevel=0\n\
        \\pdfobjcompresslevel=0\n\
        \\immediate\\pdfobj{<< /Type /OCG /Name (Hidden layer) >>}\n\
        \\edef\\layerobj{\\the\\pdflastobj}\n\
        \\edef\\layerprops{/Properties << /Hidden \\layerobj\\space 0 R >>}\n\
        \\pdfpageresources=\\expandafter{\\layerprops}\n\
        \\pdfcatalog{/PageMode /UseNone}\n\
        \\begin{document}\n\
        Visible before.\n\
        \\pdfliteral direct{/OC /Hidden BDC}\n\
        THIS LINE IS INSIDE A HIDDEN LAYER.\n\
        \\pdfliteral direct{EMC}\n\
        Visible after.\n\
        \\newpage\n\
        \\pdfcatalog{/OCProperties << /OCGs [\\layerobj\\space 0 R] /D << /BaseState /OFF /OFF [\\layerobj\\space 0 R] >> >>}\n\
        Second page.\n\
        \\end{document}\n";
    std::fs::write(late_ocg_dir.join("main.tex"), late_ocg_tex).unwrap();
    let late_ocg_png = root.join("late-ocg.png");
    let late_ocg_out = Command::new(pdflatex_rs_bin())
        .current_dir(&late_ocg_dir)
        .args([
            "preview",
            "--fmt",
            fmt.to_str().unwrap(),
            "--page",
            "1",
            "--dpi",
            "150",
            "--no-shell-escape",
            "--output",
            late_ocg_png.to_str().unwrap(),
            "main.tex",
        ])
        .output()
        .expect("late-ocg cli preview");
    assert!(
        !late_ocg_out.status.success(),
        "late-ocg must fail closed instead of publishing wrong pixels"
    );
    assert!(
        !late_ocg_png.exists(),
        "late-ocg refusal must not create PNG"
    );

    // 5. Unsafe openaction user (/JavaScript) must fail closed.
    let oa_dir = root.join("unsafe-oa");
    std::fs::create_dir_all(&oa_dir).unwrap();
    std::fs::write(
        oa_dir.join("main.tex"),
        "\\documentclass{article}\n\
         \\pdfcatalog{/PageMode /UseNone} openaction user{<< /S /JavaScript /JS (1) >>}\n\
         \\begin{document}\nPage one.\\newpage\nPage two.\\end{document}\n",
    )
    .unwrap();
    let oa_png = root.join("unsafe-oa.png");
    let oa_out = Command::new(pdflatex_rs_bin())
        .current_dir(&oa_dir)
        .args([
            "preview",
            "--fmt",
            fmt.to_str().unwrap(),
            "--page",
            "1",
            "--dpi",
            "150",
            "--no-shell-escape",
            "--output",
            oa_png.to_str().unwrap(),
            "main.tex",
        ])
        .output()
        .expect("unsafe openaction cli preview");
    assert!(!oa_out.status.success(), "unsafe openaction must fail closed");
    assert!(!oa_png.exists(), "refused openaction must not create PNG");

    // 6. Warm suffix edit in complete --watch that introduces late unsafe \pdfcatalog{/OCProperties}
    // or \pdfpagesattr on page 2 MUST NOT publish stale rev=1 PNG or commit mismatched PDF;
    // it must fail closed, preserve prior PNG, drop warm pool, and recover cleanly when fixed.
    let watch_dir = root.join("watch-late-tail");
    std::fs::create_dir_all(&watch_dir).unwrap();
    let main_tex = watch_dir.join("main.tex");
    let watch_png = root.join("watch-late-tail.png");
    let clean_v0 = "\\documentclass{article}\n\
         \\pdfcatalog{/PageMode /UseNone}\n\
         \\begin{document}\n\
         Page one CLEANV0.\n\\clearpage\n\
         Page two tail.\n\
         \\end{document}\n";
    std::fs::write(&main_tex, clean_v0).unwrap();

    let mut cmd = Command::new(pdflatex_rs_bin());
    cmd.current_dir(&watch_dir)
        .args([
            "preview",
            "--watch",
            "--fmt",
            fmt.to_str().unwrap(),
            "--page",
            "1",
            "--dpi",
            "150",
            "--no-shell-escape",
            "--output",
            watch_png.to_str().unwrap(),
            "main.tex",
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    if let Some(worker) = resolve_worker() {
        cmd.args(["--worker", worker.to_str().unwrap()]);
    }
    let mut child = cmd.spawn().expect("spawn watch late-tail");
    let stdout = child.stdout.take().expect("piped stdout");
    let mut guard = ChildGuard::new(child);
    let (tx, rx) = mpsc::channel::<String>();
    let reader = std::thread::spawn(move || {
        let reader = BufReader::new(stdout);
        for line in reader.lines().map_while(Result::ok) {
            if tx.send(line).is_err() {
                break;
            }
        }
    });
    let recv = |label: &str| -> String {
        rx.recv_timeout(Duration::from_secs(30))
            .unwrap_or_else(|e| panic!("timed out waiting for {label}: {e}"))
    };

    let l1 = recv("watch late-tail rev1");
    assert!(l1.starts_with("ok rev=1 mode=fresh page=1 "), "{l1}");
    let png_v0 = std::fs::read(&watch_png).unwrap();
    let pdf_v0 = std::fs::read(watch_dir.join("main.pdf")).unwrap();

    // Suffix edit adding late /OCProperties on page 2 (hits exact-target p1 checkpoint!)
    let unsafe_v1 = clean_v0.replace(
        "Page two tail.",
        "\\pdfcatalog{/OCProperties << /OCGs [] >>}\nPage two tail.",
    );
    std::fs::write(&main_tex, &unsafe_v1).unwrap();
    let l2 = recv("watch late-tail rev2 unsafe suffix");
    assert!(
        l2.starts_with("error rev=2 reason=preview-export preserved=true"),
        "late unsafe catalog suffix edit must fail closed, got: {l2}"
    );
    assert_eq!(
        std::fs::read(&watch_png).unwrap(),
        png_v0,
        "prior PNG must be preserved on late tail semantics refusal"
    );
    assert_eq!(
        std::fs::read(watch_dir.join("main.pdf")).unwrap(),
        pdf_v0,
        "durable PDF must not be committed out of sync with refused preview"
    );

    // Fix document (remove late /OCProperties and edit page 1): warm pool was dropped so
    // it rebuilds fresh and publishes updated pixels.
    let fixed_v2 = clean_v0.replace("CLEANV0", "FIXEDV2");
    std::fs::write(&main_tex, &fixed_v2).unwrap();
    let l3 = recv("watch late-tail rev3 fixed");
    assert!(
        l3.starts_with("ok rev=3 ") && l3.contains("page=1 "),
        "recovery after late tail refusal must succeed, got: {l3}"
    );
    assert_ne!(
        std::fs::read(&watch_png).unwrap(),
        png_v0,
        "recovered preview must publish updated PNG"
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
fn preview_cli_page_only_verifies_catalog_tail_and_preserves_catalog_free_properties_colorspace() {
    let Some(fmt) = resolve_format() else {
        return;
    };
    if !Path::new(PDFTOPPM).is_file() {
        eprintln!("skipping preview_cli page-only tail verification test: pdftoppm missing");
        return;
    }

    let root = scratch_dir("page-only-catalog-r2");
    let worker = resolve_worker();
    let using_worker = worker.is_some();

    let spawn_watch = |doc_dir: &Path, out_png: &Path, page_only: bool| {
        let mut cmd = Command::new(pdflatex_rs_bin());
        cmd.current_dir(doc_dir).args(["preview", "--watch"]);
        if page_only {
            cmd.arg("--page-only");
        }
        cmd.args([
            "--fmt",
            fmt.to_str().unwrap(),
            "--page",
            "1",
            "--dpi",
            "150",
            "--no-shell-escape",
            "--output",
            out_png.to_str().unwrap(),
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
        if let Some(ref w) = worker {
            cmd.args(["--worker", w.to_str().unwrap()]);
        }
        cmd.arg("main.tex");
        let mut child = cmd.spawn().expect("spawn preview --watch");
        let stdout = child.stdout.take().expect("piped stdout");
        let guard = ChildGuard::new(child);
        let (tx, rx) = mpsc::channel::<String>();
        let reader = std::thread::spawn(move || {
            let reader = BufReader::new(stdout);
            for line in reader.lines().map_while(Result::ok) {
                if tx.send(line).is_err() {
                    break;
                }
            }
        });
        (guard, rx, reader)
    };
    let recv = |rx: &mpsc::Receiver<String>, label: &str| -> String {
        rx.recv_timeout(Duration::from_secs(30))
            .unwrap_or_else(|e| panic!("timed out waiting for {label}: {e}"))
    };
    let stop_watch = |mut guard: ChildGuard, reader: std::thread::JoinHandle<()>| {
        let pid = guard.id() as libc::pid_t;
        let rc = unsafe { libc::kill(pid, libc::SIGTERM) };
        assert_eq!(rc, 0, "SIGTERM failed");
        let status = guard.wait_timeout(Duration::from_secs(5));
        assert!(status.success(), "expected clean SIGTERM exit, got: {status:?}");
        let _ = reader.join();
    };

    // 1. Catalog-free baseline document using /Properties as a valid ColorSpace
    // resource name must stay supported (CLI, worker, and fast --page-only).
    {
        let dir = root.join("colorspace-properties");
        std::fs::create_dir_all(&dir).unwrap();
        let cs_v0 = "\\documentclass{article}\n\
            \\pdfpageresources={/ColorSpace << /Properties /DeviceRGB >>}\n\
            \\begin{document}\n\
            Before.\n\
            \\pdfliteral direct{q /Properties cs 1 0 0 sc 300 400 120 20 re f Q}\n\
            After V0.\n\
            \\newpage\n\
            Second page.\n\
            \\end{document}\n";
        std::fs::write(dir.join("main.tex"), cs_v0).unwrap();
        let cli_png = root.join("cs-props-cli.png");
        let out = Command::new(pdflatex_rs_bin())
            .current_dir(&dir)
            .args([
                "preview",
                "--fmt",
                fmt.to_str().unwrap(),
                "--page",
                "1",
                "--dpi",
                "150",
                "--no-shell-escape",
                "--output",
                cli_png.to_str().unwrap(),
                "main.tex",
            ])
            .output()
            .expect("cs-props cli preview");
        assert!(
            out.status.success(),
            "catalog-free /Properties ColorSpace must succeed in CLI preview: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        assert_png_matches_pdf_page(
            &cli_png,
            &dir.join("main.pdf"),
            1,
            150,
            false,
            "cs-props cli",
        );

        let po_png = root.join("cs-props-po.png");
        let (guard, rx, reader) = spawn_watch(&dir, &po_png, true);
        let l1 = recv(&rx, "cs-props rev1");
        assert!(l1.starts_with("ok rev=1 mode=fresh page=1 "), "{l1}");
        let pdf_v0 = std::fs::read(dir.join("main.pdf")).unwrap();

        // Suffix edit on page 2 first: hits exact-target p1 cache on fast catalog-free path.
        let cs_v1 = cs_v0.replace("Second page.", "Second page edited.");
        std::fs::write(dir.join("main.tex"), &cs_v1).unwrap();
        let l2 = recv(&rx, "cs-props rev2 page-only-exact");
        assert!(
            l2.starts_with("ok rev=2 mode=page-only-exact page=1 ") && l2.contains("commit=skipped"),
            "catalog-free /Properties ColorSpace suffix edit must stay on page-only-exact, got: {l2}"
        );
        assert_eq!(
            std::fs::read(dir.join("main.pdf")).unwrap(),
            pdf_v0,
            "page-only-exact warm save must not write durable PDF"
        );
        // Warm edit on page 1: must stay on fast catalog-free mode=page-only (not verified).
        let cs_v2 = cs_v1.replace("After V0.", "After V2.");
        std::fs::write(dir.join("main.tex"), &cs_v2).unwrap();
        let l3 = recv(&rx, "cs-props rev3 page-only");
        assert!(
            l3.starts_with("ok rev=3 mode=page-only page=1 ") && l3.contains("commit=skipped"),
            "catalog-free /Properties ColorSpace must stay on fast page-only path, got: {l3}"
        );
        assert_eq!(
            std::fs::read(dir.join("main.pdf")).unwrap(),
            pdf_v0,
            "page-only warm save must not write durable PDF"
        );
        stop_watch(guard, reader);
    }

    // 2. Clean viewer-catalog document in --watch --page-only: warm edit verifies
    // the full tail in memory with zero durable writes and reports mode=page-only-verified.
    {
        let dir = root.join("viewer-catalog-page-only");
        std::fs::create_dir_all(&dir).unwrap();
        let clean_v0 = "\\documentclass{article}\n\
            \\pdfcatalog{/PageMode /UseNone}\n\
            \\begin{document}\n\
            Header line.\n\
            Page one V0.\n\
            \\newpage\n\
            Page two tail V0.\n\
            \\end{document}\n";
        std::fs::write(dir.join("main.tex"), clean_v0).unwrap();
        let seed_run = Command::new(pdflatex_rs_bin())
            .current_dir(&dir)
            .args([
                &format!("-fmt={}", fmt.display()),
                "-progname=pdflatex",
                "-interaction=nonstopmode",
                "main.tex",
            ])
            .output()
            .expect("seed viewer-cat aux");
        assert!(seed_run.status.success(), "seed viewer-cat aux failed");
        let po_png = root.join("viewer-cat-po.png");
        let (guard, rx, reader) = spawn_watch(&dir, &po_png, true);
        let l1 = recv(&rx, "viewer-cat rev1");
        assert!(l1.starts_with("ok rev=1 mode=fresh page=1 "), "{l1}");
        let pdf_v0 = std::fs::read(dir.join("main.pdf")).unwrap();
        let png_v0 = std::fs::read(&po_png).unwrap();

        let clean_v1 = clean_v0.replace("Page one V0.", "Page one V1.");
        std::fs::write(dir.join("main.tex"), &clean_v1).unwrap();
        let l2 = recv(&rx, "viewer-cat rev2");
        assert!(
            l2.starts_with("ok rev=2 mode=page-only-verified page=1 ")
                && l2.contains("commit=skipped"),
            "viewer-catalog page-only edit must report mode=page-only-verified commit=skipped, got: {l2}"
        );
        assert_eq!(
            std::fs::read(dir.join("main.pdf")).unwrap(),
            pdf_v0,
            "page-only-verified must perform zero durable PDF writes"
        );
        assert_ne!(
            std::fs::read(&po_png).unwrap(),
            png_v0,
            "page-only-verified must publish updated PNG pixels"
        );
        stop_watch(guard, reader);
    }

    // 3. All 5 late-tail bypasses (encoded /Properti#65s, stamp annotation /OC,
    // indirect /XObject dict, nested raw Form XObject /OC, and plain-page late
    // \pdfpagesattr={/Rotate 90}) must fail closed in --watch --page-only
    // (including exact-target p1 cache), preserving rev=1 PNG and durable PDF,
    // and recover cleanly when fixed.
    let bypass_cases: [(&str, &str, &str); 5] = [
        (
            "encoded_properties",
            "\\documentclass{article}\n\
             \\pdfcompresslevel=0\n\\pdfobjcompresslevel=0\n\
             \\immediate\\pdfobj{<< /Type /OCG /Name (Layer) >>}\n\
             \\edef\\layerobj{\\the\\pdflastobj}\n\
             \\pdfcatalog{/PageMode /UseNone}\n\
             \\begin{document}\n\
             \\edef\\layerprops{/Properti\\string#65s << /Hidden \\layerobj\\space 0 R >>}\n\
             \\pdfpageresources=\\expandafter{\\layerprops}\n\
             Before CLEAN.\n\\pdfliteral direct{/OC /Hidden BDC}\nHIDDEN.\n\\pdfliteral direct{EMC}\nAfter.\n\
             \\newpage\nSecond page.\n\\end{document}\n",
            "\\pdfcatalog{/OCProperties << /OCGs [\\layerobj\\space 0 R] /D << /BaseState /OFF /OFF [\\layerobj\\space 0 R] >> >>}\nSecond page.",
        ),
        (
            "annotation",
            "\\documentclass{article}\n\
             \\pdfcompresslevel=0\n\\pdfobjcompresslevel=0\n\
             \\immediate\\pdfobj{<< /Type /OCG /Name (Layer) >>}\n\
             \\edef\\layerobj{\\the\\pdflastobj}\n\
             \\pdfcatalog{/PageMode /UseNone}\n\
             \\begin{document}\n\
             \\immediate\\pdfobj stream attr {/Type /XObject /Subtype /Form /BBox [0 0 120 20]} {q 1 0 0 rg 0 0 120 20 re f Q}\n\
             \\edef\\appobj{\\the\\pdflastobj}\n\
             Before CLEAN.\\par\\vspace{30pt}\n\
             \\pdfannot width 120bp height 20bp depth 0pt {/Subtype /Stamp /F 4 /OC \\layerobj\\space 0 R /AP << /N \\appobj\\space 0 R >>}\\hskip120bp .\\par\n\
             \\newpage\nSecond page.\n\\end{document}\n",
            "\\pdfcatalog{/OCProperties << /OCGs [\\layerobj\\space 0 R] /D << /BaseState /OFF /OFF [\\layerobj\\space 0 R] >> >>}\nSecond page.",
        ),
        (
            "indirect_xobjects",
            "\\documentclass{article}\n\
             \\pdfcompresslevel=0\n\\pdfobjcompresslevel=0\n\
             \\immediate\\pdfobj{<< /Type /OCG /Name (Layer) >>}\n\
             \\edef\\layerobj{\\the\\pdflastobj}\n\
             \\pdfcatalog{/PageMode /UseNone}\n\
             \\begin{document}\n\
             \\immediate\\pdfobj stream attr {/Type /XObject /Subtype /Form /BBox [0 0 120 20] /OC \\layerobj\\space 0 R} {q 1 0 0 rg 0 0 120 20 re f Q}\n\
             \\edef\\formobj{\\the\\pdflastobj}\n\
             \\immediate\\pdfobj{<< /Off \\formobj\\space 0 R >>}\n\
             \\edef\\xobjres{\\the\\pdflastobj}\n\
             \\edef\\layerprops{/XObject \\xobjres\\space 0 R}\n\
             \\pdfpageresources=\\expandafter{\\layerprops}\n\
             Before CLEAN.\n\\pdfliteral direct{q 1 0 0 1 300 400 cm /Off Do Q}\nAfter.\n\
             \\newpage\nSecond page.\n\\end{document}\n",
            "\\pdfcatalog{/OCProperties << /OCGs [\\layerobj\\space 0 R] /D << /BaseState /OFF /OFF [\\layerobj\\space 0 R] >> >>}\nSecond page.",
        ),
        (
            "nested_raw",
            "\\documentclass{article}\n\
             \\pdfcompresslevel=0\n\\pdfobjcompresslevel=0\n\
             \\immediate\\pdfobj{<< /Type /OCG /Name (Layer) >>}\n\
             \\edef\\layerobj{\\the\\pdflastobj}\n\
             \\pdfcatalog{/PageMode /UseNone}\n\
             \\begin{document}\n\
             \\immediate\\pdfobj stream attr {/Type /XObject /Subtype /Form /BBox [0 0 120 20] /OC \\layerobj\\space 0 R} {q 1 0 0 rg 0 0 120 20 re f Q}\n\
             \\edef\\formobj{\\the\\pdflastobj}\n\
             \\immediate\\pdfobj stream attr {/Type /XObject /Subtype /Form /BBox [0 0 120 20] /Resources << /XObject << /Inner \\formobj\\space 0 R >> >>} {q /Inner Do Q}\n\
             \\edef\\outerobj{\\the\\pdflastobj}\n\
             \\edef\\layerprops{/XObject << /Off \\outerobj\\space 0 R >>}\n\
             \\pdfpageresources=\\expandafter{\\layerprops}\n\
             Before CLEAN.\n\\pdfliteral direct{q 1 0 0 1 300 400 cm /Off Do Q}\nAfter.\n\
             \\newpage\nSecond page.\n\\end{document}\n",
            "\\pdfcatalog{/OCProperties << /OCGs [\\layerobj\\space 0 R] /D << /BaseState /OFF /OFF [\\layerobj\\space 0 R] >> >>}\nSecond page.",
        ),
        (
            "late_rotation",
            "\\documentclass{article}\n\
             \\pdfcatalog{/PageMode /UseNone}\n\
             \\begin{document}\n\
             Before CLEAN.\n\
             \\newpage\nSecond page.\n\\end{document}\n",
            "\\pdfpagesattr={/Rotate 90}\nSecond page.",
        ),
    ];

    for (name, clean_tex, late_page2) in bypass_cases {
        let dir = root.join(format!("bypass-{name}"));
        std::fs::create_dir_all(&dir).unwrap();
        let main_tex = dir.join("main.tex");
        std::fs::write(&main_tex, clean_tex).unwrap();
        let out_png = root.join(format!("bypass-{name}.png"));

        let (guard, rx, reader) = spawn_watch(&dir, &out_png, true);
        let l1 = recv(&rx, &format!("{name} rev1"));
        assert!(l1.starts_with("ok rev=1 mode=fresh page=1 "), "{name}: {l1}");
        let png_v0 = std::fs::read(&out_png).unwrap();
        let pdf_v0 = std::fs::read(dir.join("main.pdf")).unwrap();

        let late_tex = clean_tex.replace("Second page.", late_page2);
        std::fs::write(&main_tex, &late_tex).unwrap();
        let l2 = recv(&rx, &format!("{name} rev2"));
        assert!(
            l2.starts_with("error rev=2 reason=preview-export preserved=true"),
            "{name}: page-only must refuse late tail bypass instead of publishing stale PNG, got: {l2}"
        );
        assert_eq!(
            std::fs::read(&out_png).unwrap(),
            png_v0,
            "{name}: rev1 PNG must stay preserved on refusal"
        );
        assert_eq!(
            std::fs::read(dir.join("main.pdf")).unwrap(),
            pdf_v0,
            "{name}: durable PDF must stay untouched on page-only refusal"
        );

        let fixed_tex = clean_tex.replace("Before CLEAN.", "Before FIXED.");
        std::fs::write(&main_tex, &fixed_tex).unwrap();
        let l3 = recv(&rx, &format!("{name} rev3"));
        assert!(
            l3.starts_with("ok rev=3 mode=fresh page=1 "),
            "{name}: recovery after dropped warm pool must rebuild fresh cleanly, got: {l3}"
        );
        assert_ne!(
            std::fs::read(&out_png).unwrap(),
            png_v0,
            "{name}: recovered preview must update PNG"
        );
        assert_png_matches_pdf_page(
            &out_png,
            &dir.join("main.pdf"),
            1,
            150,
            using_worker,
            &format!("{name} rev3 recovery"),
        );

        stop_watch(guard, reader);
    }

    let _ = std::fs::remove_dir_all(&root);
}

#[cfg(target_os = "linux")]
#[test]
fn preview_cli_watch_microtype_cfg_warm_reuse_shadow_override_and_unreceipted_rebuild() {
    let Some(fmt) = resolve_format() else {
        return;
    };
    if !Path::new(PDFTOPPM).is_file() {
        eprintln!("skipping preview_cli microtype cfg watch test: pdftoppm missing");
        return;
    }

    let root = scratch_dir("watch-microtype-cfg");
    let worker = resolve_worker();

    let spawn_watch = |doc_dir: &Path,
                       out_png: &Path,
                       page_only: bool,
                       use_worker: bool,
                       extra_env: Option<(&str, String)>| {
        let mut cmd = Command::new(pdflatex_rs_bin());
        cmd.current_dir(doc_dir).args(["preview", "--watch"]);
        if page_only {
            cmd.arg("--page-only");
        }
        cmd.args([
            "--fmt",
            fmt.to_str().unwrap(),
            "--page",
            "2",
            "--dpi",
            "120",
            "--no-shell-escape",
            "--output",
            out_png.to_str().unwrap(),
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
        if use_worker {
            if let Some(ref w) = worker {
                cmd.args(["--worker", w.to_str().unwrap()]);
            }
        }
        if let Some((k, v)) = extra_env {
            cmd.env(k, v);
        }
        cmd.arg("main.tex");
        let mut child = cmd.spawn().expect("spawn preview --watch");
        let stdout = child.stdout.take().expect("piped stdout");
        let guard = ChildGuard::new(child);
        let (tx, rx) = mpsc::channel::<String>();
        let reader = std::thread::spawn(move || {
            let reader = BufReader::new(stdout);
            for line in reader.lines().map_while(Result::ok) {
                if tx.send(line).is_err() {
                    break;
                }
            }
        });
        (guard, rx, reader)
    };
    let recv = |rx: &mpsc::Receiver<String>, label: &str| -> String {
        rx.recv_timeout(Duration::from_secs(30))
            .unwrap_or_else(|e| panic!("timed out waiting for {label}: {e}"))
    };
    let stop_watch = |mut guard: ChildGuard, reader: std::thread::JoinHandle<()>| {
        let pid = guard.id() as libc::pid_t;
        let rc = unsafe { libc::kill(pid, libc::SIGTERM) };
        assert_eq!(rc, 0, "SIGTERM failed");
        let status = guard.wait_timeout(Duration::from_secs(5));
        assert!(status.success(), "expected clean SIGTERM exit, got: {status:?}");
        let _ = reader.join();
    };

    // Build a minimal document with `\usepackage{times}` + `\usepackage{microtype}`
    // where `mt-cmr.cfg` loads lazily on page 1 (after EndPreamble) via math mode,
    // and page 1 ships out inside `\input{body}` so main-file edits resume from EndPreamble
    // (mirroring `attention` and `2502.00641v1`).
    let main_v0 = "\
\\documentclass{article}
\\usepackage{times}
\\usepackage{microtype}
\\begin{document}
Intro line.

Lead marker V0.
\\input{body}
Tail marker V0.
\\end{document}
";
    let body_tex = "Body with math $x^2 + y^2 = z^2$ to load mt-cmr.cfg lazily.\n\\clearpage\nPage two.\n";

    // 1. Test warm reuse in complete + page-only modes (with worker when available,
    //    and without worker) AND local shadow create / edit / delete recovery!
    let mut configs: Vec<(&str, bool, bool)> = vec![
        ("complete-noworker", false, false),
        ("pageonly-noworker", true, false),
    ];
    if worker.is_some() {
        configs.push(("complete-worker", false, true));
        configs.push(("pageonly-worker", true, true));
    }

    // A directory with the same name cannot override the installed file.
    for page_only in [false, true] {
        let dir = root.join(format!("cfg-directory-{page_only}"));
        std::fs::create_dir_all(dir.join("mt-cmr.cfg")).unwrap();
        std::fs::write(dir.join("main.tex"), main_v0).unwrap();
        std::fs::write(dir.join("body.tex"), body_tex).unwrap();
        let out = root.join(format!("cfg-directory-{page_only}.png"));
        let (guard, rx, reader) = spawn_watch(&dir, &out, page_only, false, None);
        let first = recv(&rx, "cfg directory");
        assert!(first.starts_with("ok rev=1 "), "{first}");
        assert!(matches!(
            rx.recv_timeout(Duration::from_millis(500)),
            Err(mpsc::RecvTimeoutError::Timeout)
        ));
        std::fs::write(dir.join("main.tex"), main_v0.replace("V0", "V1")).unwrap();
        let second = recv(&rx, "cfg directory after edit");
        assert!(second.starts_with("ok rev=2 "), "{second}");
        std::fs::write(dir.join("mt-cmr.cfg/ignored"), "ignored").unwrap();
        assert!(matches!(
            rx.recv_timeout(Duration::from_millis(500)),
            Err(mpsc::RecvTimeoutError::Timeout)
        ));
        stop_watch(guard, reader);
    }

    for (tag, page_only, use_worker) in configs {
        let dir = root.join(tag);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("main.tex"), main_v0).unwrap();
        std::fs::write(dir.join("body.tex"), body_tex).unwrap();
        // Converge aux once so EndPreamble is captured on rev=1.
        let seed = Command::new(pdflatex_rs_bin())
            .current_dir(&dir)
            .args([
                &format!("-fmt={}", fmt.display()),
                "-progname=pdflatex",
                "-interaction=nonstopmode",
                "main.tex",
            ])
            .output()
            .expect("seed microtype doc");
        assert!(
            seed.status.success(),
            "seed failed for {tag}: {}",
            String::from_utf8_lossy(&seed.stderr)
        );

        let out_png = root.join(format!("{tag}.png"));
        let (guard, rx, reader) = spawn_watch(&dir, &out_png, page_only, use_worker, None);
        let l1 = recv(&rx, &format!("{tag} rev1"));
        assert!(l1.starts_with("ok rev=1 mode=fresh page=2 "), "{tag}: {l1}");
        let pdf_v0 = std::fs::read(dir.join("main.pdf")).unwrap();

        // Rev 2: warm edit on main.tex before `\input{body}` -> resumes from EndPreamble
        // and loads mt-cmr.cfg via bounded late receipt without UnreceiptedExternalLookup failure!
        let main_v1 = main_v0
            .replace("Lead marker V0.", "Lead marker V1.")
            .replace("Tail marker V0.", "Tail marker V1.");
        std::fs::write(dir.join("main.tex"), &main_v1).unwrap();
        let l2 = recv(&rx, &format!("{tag} rev2 warm edit"));
        if page_only {
            assert!(
                l2.starts_with("ok rev=2 mode=page-only page=2 checkpoint=preamble ")
                    && l2.contains("commit=skipped"),
                "{tag}: expected warm page-only reuse from EndPreamble, got: {l2}"
            );
            assert_eq!(
                std::fs::read(dir.join("main.pdf")).unwrap(),
                pdf_v0,
                "{tag}: page-only warm edit must perform zero durable PDF writes"
            );
        } else {
            assert!(
                l2.starts_with("ok rev=2 mode=fast-refresh page=2 checkpoint=preamble ")
                    || l2.starts_with("ok rev=2 mode=fast page=2 checkpoint=preamble "),
                "{tag}: expected warm fast reuse from EndPreamble, got: {l2}"
            );
        }

        // Verify rev 2 PNG (and durable PDF in complete mode) against a clean one-shot oracle.
        let ora_dir = root.join(format!("{tag}-ora-v1"));
        std::fs::create_dir_all(&ora_dir).unwrap();
        std::fs::write(ora_dir.join("main.tex"), &main_v1).unwrap();
        std::fs::write(ora_dir.join("body.tex"), body_tex).unwrap();
        std::fs::copy(dir.join("main.aux"), ora_dir.join("main.aux")).unwrap();
        let ora = Command::new(pdflatex_rs_bin())
            .current_dir(&ora_dir)
            .args([
                &format!("-fmt={}", fmt.display()),
                "-progname=pdflatex",
                "-interaction=nonstopmode",
                "main.tex",
            ])
            .output()
            .expect("oracle v1");
        assert!(ora.status.success(), "{tag} oracle v1 failed");
        assert_png_matches_pdf_page(
            &out_png,
            &ora_dir.join("main.pdf"),
            2,
            120,
            use_worker,
            &format!("{tag} rev2"),
        );

        // Rev 3: create local `mt-cmr.cfg` shadow right in cwd (without touching main.tex!) ->
        // watch wakes up and rebuilds fresh using the local shadow.
        std::fs::write(
            dir.join("mt-cmr.cfg"),
            "\\ProvidesFile{mt-cmr.cfg}[2026/01/01 local shadow v1]\n\\typeout{LOCAL_MT_CMR_V1}\n",
        )
        .unwrap();
        let l3 = recv(&rx, &format!("{tag} rev3 local shadow create"));
        assert!(
            l3.starts_with("ok rev=3 mode=rebuild page=2 reason=dependency-changed "),
            "{tag}: local mt-cmr.cfg shadow must trigger dependency-changed rebuild, got: {l3}"
        );
        assert!(
            std::fs::read_to_string(dir.join("main.log"))
                .unwrap()
                .contains("LOCAL_MT_CMR_V1"),
            "{tag}: rebuild must load local mt-cmr.cfg v1"
        );

        // Rev 4: edit local `mt-cmr.cfg` -> rebuilds fresh with v2.
        std::fs::write(
            dir.join("mt-cmr.cfg"),
            "\\ProvidesFile{mt-cmr.cfg}[2026/01/01 local shadow v2]\n\\typeout{LOCAL_MT_CMR_V2}\n",
        )
        .unwrap();
        let l4 = recv(&rx, &format!("{tag} rev4 local shadow edit"));
        assert!(
            l4.starts_with("ok rev=4 mode=rebuild page=2 reason=dependency-changed "),
            "{tag}: edited local mt-cmr.cfg must trigger rebuild, got: {l4}"
        );
        assert!(
            std::fs::read_to_string(dir.join("main.log"))
                .unwrap()
                .contains("LOCAL_MT_CMR_V2"),
            "{tag}: rebuild must load local mt-cmr.cfg v2"
        );

        // Rev 5: delete local `mt-cmr.cfg` -> rebuilds fresh falling back to TEXMF mt-cmr.cfg.
        std::fs::remove_file(dir.join("mt-cmr.cfg")).unwrap();
        let l5 = recv(&rx, &format!("{tag} rev5 local shadow delete"));
        assert!(
            l5.starts_with("ok rev=5 mode=rebuild page=2 reason=dependency-changed "),
            "{tag}: deleted local mt-cmr.cfg must trigger rebuild, got: {l5}"
        );
        let log5 = std::fs::read_to_string(dir.join("main.log")).unwrap();
        assert!(
            !log5.contains("LOCAL_MT_CMR_"),
            "{tag}: deleting local mt-cmr.cfg must fall back to TEXMF"
        );
        assert_png_matches_pdf_page(
            &out_png,
            &ora_dir.join("main.pdf"),
            2,
            120,
            use_worker,
            &format!("{tag} rev5 fallback"),
        );

        // Rev 6: genuine unsupported late external `\input{../ext/extra.tex}` ->
        // must NOT get stuck on tail-commit error; triggers bounded fresh rebuild (`reason=nonadmissible`).
        let ext_dir = root.join(format!("{tag}-ext"));
        std::fs::create_dir_all(&ext_dir).unwrap();
        std::fs::write(ext_dir.join("extra.tex"), "External late text.\n").unwrap();
        let main_ext = main_v1.replace(
            "Tail marker V1.",
            &format!("\\input{{../{tag}-ext/extra.tex}}\nTail marker V1."),
        );
        std::fs::write(dir.join("main.tex"), &main_ext).unwrap();
        let l6 = recv(&rx, &format!("{tag} rev6 genuine unreceipted external input"));
        assert!(
            l6.starts_with("ok rev=6 mode=rebuild page=2 reason=nonadmissible "),
            "{tag}: genuine unreceipted external \\input must fall back to bounded nonadmissible rebuild, got: {l6}"
        );
        assert!(
            std::fs::read_to_string(dir.join("main.log"))
                .unwrap()
                .contains("extra.tex"),
            "{tag}: bounded fresh rebuild must load the newly added external input"
        );

        stop_watch(guard, reader);
    }

    // 2. External TEXMFHOME mt-cmr.cfg changed / replaced / removed between warm saves.
    {
        let dir = root.join("ext-texmf-doc");
        let texmf = root.join("ext-texmf-home");
        let mt_dir = texmf.join("tex/latex/microtype");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::create_dir_all(&mt_dir).unwrap();
        std::fs::write(dir.join("main.tex"), main_v0).unwrap();
        std::fs::write(dir.join("body.tex"), body_tex).unwrap();
        let ext_mt = mt_dir.join("mt-cmr.cfg");
        std::fs::write(
            &ext_mt,
            "\\ProvidesFile{mt-cmr.cfg}[2026/01/01 ext v1]\n\\typeout{EXT_MT_CMR_V1}\n",
        )
        .unwrap();
        let seed = Command::new(pdflatex_rs_bin())
            .current_dir(&dir)
            .env("TEXMFHOME", &texmf)
            .args([
                &format!("-fmt={}", fmt.display()),
                "-progname=pdflatex",
                "-interaction=nonstopmode",
                "main.tex",
            ])
            .output()
            .expect("seed ext-texmf");
        assert!(seed.status.success());

        let out_png = root.join("ext-texmf.png");
        let (guard, rx, reader) = spawn_watch(
            &dir,
            &out_png,
            false,
            worker.is_some(),
            Some(("TEXMFHOME", texmf.display().to_string())),
        );
        let l1 = recv(&rx, "ext-texmf rev1");
        assert!(l1.starts_with("ok rev=1 mode=fresh page=2 "), "{l1}");
        assert!(std::fs::read_to_string(dir.join("main.log"))
            .unwrap()
            .contains("EXT_MT_CMR_V1"));

        // Modify external TEXMFHOME mt-cmr.cfg in place, then edit main.tex -> picks up V2!
        std::fs::write(
            &ext_mt,
            "\\ProvidesFile{mt-cmr.cfg}[2026/01/01 ext v2]\n\\typeout{EXT_MT_CMR_V2}\n",
        )
        .unwrap();
        let main_v1 = main_v0.replace("Tail marker V0.", "Tail marker V1.");
        std::fs::write(dir.join("main.tex"), &main_v1).unwrap();
        let l2 = recv(&rx, "ext-texmf rev2 modified");
        assert!(l2.starts_with("ok rev=2 "), "{l2}");
        assert!(
            std::fs::read_to_string(dir.join("main.log"))
                .unwrap()
                .contains("EXT_MT_CMR_V2"),
            "warm edit must read updated external TEXMFHOME mt-cmr.cfg V2"
        );

        // Replace external TEXMFHOME mt-cmr.cfg atomically with V3, then edit main.tex -> picks up V3!
        let tmp_mt = mt_dir.join(".mt-cmr.tmp");
        std::fs::write(
            &tmp_mt,
            "\\ProvidesFile{mt-cmr.cfg}[2026/01/01 ext v3]\n\\typeout{EXT_MT_CMR_V3}\n",
        )
        .unwrap();
        std::fs::rename(&tmp_mt, &ext_mt).unwrap();
        let main_v2 = main_v0.replace("Tail marker V0.", "Tail marker V2.");
        std::fs::write(dir.join("main.tex"), &main_v2).unwrap();
        let l3 = recv(&rx, "ext-texmf rev3 replaced");
        assert!(l3.starts_with("ok rev=3 "), "{l3}");
        assert!(
            std::fs::read_to_string(dir.join("main.log"))
                .unwrap()
                .contains("EXT_MT_CMR_V3"),
            "warm edit must read atomically replaced external TEXMFHOME mt-cmr.cfg V3"
        );

        // Delete external TEXMFHOME mt-cmr.cfg, then edit main.tex -> falls back to TEXMFDIST!
        std::fs::remove_file(&ext_mt).unwrap();
        let main_v3 = main_v0.replace("Tail marker V0.", "Tail marker V3.");
        std::fs::write(dir.join("main.tex"), &main_v3).unwrap();
        let l4 = recv(&rx, "ext-texmf rev4 deleted");
        assert!(l4.starts_with("ok rev=4 "), "{l4}");
        let log4 = std::fs::read_to_string(dir.join("main.log")).unwrap();
        assert!(
            !log4.contains("EXT_MT_CMR_"),
            "deleting external TEXMFHOME mt-cmr.cfg must fall back to TEXMFDIST"
        );

        stop_watch(guard, reader);
    }

    let _ = std::fs::remove_dir_all(&root);
}
