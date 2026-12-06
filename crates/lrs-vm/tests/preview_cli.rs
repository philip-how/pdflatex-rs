//! Focused subprocess CLI tests for `lrs-vm preview` and unchanged one-shot `lrs-vm`.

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
const DEFAULT_FORMAT: &str =
    "/home/philip/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt";
#[cfg(target_os = "linux")]
const PROTOTYPE_WORKER: &str =
    "/var/tmp/lrs-warm-poppler-worker-2026-12-05/lrs-poppler-worker";
#[cfg(target_os = "linux")]
const PDFTOPPM: &str = "/usr/bin/pdftoppm";

static SCRATCH_SEQ: AtomicU64 = AtomicU64::new(0);

fn lrs_vm_bin() -> &'static str {
    env!("CARGO_BIN_EXE_lrs-vm")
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
    if lrs_kpse::default_selfdir().is_none() {
        eprintln!("skipping preview_cli test: TeX selfdir missing");
        return None;
    }
    if let Some(path) = std::env::var_os("LRS_SESSION_FORMAT") {
        let p = PathBuf::from(path);
        return p.is_file().then_some(p);
    }
    let p = PathBuf::from(DEFAULT_FORMAT);
    if !p.is_file() {
        eprintln!("skipping preview_cli test: genuine format missing");
        return None;
    }
    Some(p)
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
    let stride = 1 + (width as usize) * 3;
    assert_eq!(raw.len(), stride * (height as usize));
    let mut rgb = Vec::with_capacity((width as usize) * (height as usize) * 3);
    for row in raw.chunks_exact(stride) {
        assert_eq!(row[0], 0);
        rgb.extend_from_slice(&row[1..]);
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
    let help = Command::new(lrs_vm_bin())
        .args(["preview", "--help"])
        .output()
        .expect("run help");
    assert!(help.status.success());
    let stdout = String::from_utf8_lossy(&help.stdout);
    assert!(stdout.contains("--watch"));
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

    let shell_err = Command::new(lrs_vm_bin())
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
    let inside_err = Command::new(lrs_vm_bin())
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

    // Invalid jobnames (traversal, separators, backslash, dot/parent) must be
    // rejected before constructing any paths or creating any files.
    for bad_job in ["../escape", "sub/job", "sub\\job", "..", "."] {
        let bad = Command::new(lrs_vm_bin())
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
        let oneshot = Command::new(lrs_vm_bin())
            .current_dir(&doc_dir)
            .args([
                &format!("-fmt={}", format.display()),
                "-progname=pdflatex",
                "-interaction=nonstopmode",
                "main.tex",
            ])
            .output()
            .expect("run one-shot lrs-vm");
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

    // 2. Launch `lrs-vm preview --watch` in one persistent process.
    let output_png = out_dir.join("page2.png");
    let worker = resolve_worker();
    let using_worker = worker.is_some();

    let mut cmd = Command::new(lrs_vm_bin());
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

    let mut child = cmd.spawn().expect("spawn lrs-vm preview --watch");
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
    let oracle_run = Command::new(lrs_vm_bin())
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
