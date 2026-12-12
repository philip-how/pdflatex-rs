//! Synthetic tests for the M1 format-build driver scripts.
//!
//! These do not run pdfTeX or the real format.  They check the parts that
//! silently hid engine failures in earlier revisions: raw-log comparison
//! from normalized line 1, exit status propagation, and timeout handling.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("canonical repository root")
}

fn temp_dir(name: &str) -> PathBuf {
    let dir =
        std::env::temp_dir().join(format!("pdflatex-rs-driver-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

fn write_executable(path: &Path, body: &str) {
    fs::write(path, body).expect("write fake engine");
    let mut perm = fs::metadata(path)
        .expect("fake engine metadata")
        .permissions();
    perm.set_mode(0o755);
    fs::set_permissions(path, perm).expect("chmod fake engine");
}

#[test]
fn first_diff_never_skips_the_first_real_line() {
    let root = repo_root();
    let script = root.join("scripts/vm-first-diff.py");
    let dir = temp_dir("first-diff");
    let ours = dir.join("ours.log");
    let oracle = dir.join("oracle.log");

    // Only the banner line differs before the first real line.  Treating an
    // already-normalized input as raw would drop the ONLY_* line from each
    // file and fake an `identical` result.
    fs::write(&ours, "BANNER ours\nONLY_IN_OURS\ncommon tail\n").unwrap();
    fs::write(&oracle, "BANNER oracle\nONLY_IN_ORACLE\ncommon tail\n").unwrap();
    let diff = Command::new("python3")
        .arg(&script)
        .args(["-n", "1"])
        .arg(&ours)
        .arg(&oracle)
        .output()
        .expect("run vm-first-diff.py");
    assert_eq!(diff.status.code(), Some(1), "a mismatch must exit 1");
    let stdout = String::from_utf8_lossy(&diff.stdout);
    assert!(
        stdout.contains("first difference at normalized line 1"),
        "first real line was not compared:\n{stdout}"
    );
    assert!(
        stdout.contains("ONLY_IN_OURS"),
        "missing ours line:\n{stdout}"
    );
    assert!(
        stdout.contains("ONLY_IN_ORACLE"),
        "missing oracle line:\n{stdout}"
    );
    assert!(!stdout.contains("identical:"), "false match:\n{stdout}");

    // Different banners alone are not a difference.
    fs::write(&ours, "BANNER ours\nsame first real line\n").unwrap();
    fs::write(&oracle, "BANNER oracle\nsame first real line\n").unwrap();
    let same = Command::new("python3")
        .arg(&script)
        .arg(&ours)
        .arg(&oracle)
        .output()
        .expect("run vm-first-diff.py");
    assert_eq!(same.status.code(), Some(0));
    assert!(String::from_utf8_lossy(&same.stdout).contains("identical:"));

    // A missing log is a status-2 error, not a comparison result.
    let missing = Command::new("python3")
        .arg(&script)
        .arg(&ours)
        .arg(dir.join("does-not-exist.log"))
        .output()
        .expect("run vm-first-diff.py");
    assert_eq!(missing.status.code(), Some(2));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn tex_binary_directory_accepts_both_names_and_prefers_the_current_name() {
    let dir = temp_dir("tex-bin-env");
    let legacy = dir.join("legacy");
    let current = dir.join("current");
    for (bin, marker) in [(&legacy, "legacy tree"), (&current, "current tree")] {
        fs::create_dir(bin).expect("create TeX binary directory");
        fs::write(
            bin.join("env-probe.tex"),
            format!("\\message{{{marker}}}\\end\n"),
        )
        .expect("write resolver probe");
    }
    fs::write(
        dir.join("main.tex"),
        "\\catcode`\\{=1\n\\catcode`\\}=2\n\\input env-probe.tex\n",
    )
    .expect("write source");

    for (current_bin, legacy_bin, expected) in [
        (None, Some(&legacy), "legacy tree"),
        (Some(&current), None, "current tree"),
        (Some(&current), Some(&legacy), "current tree"),
    ] {
        let mut command = Command::new(env!("CARGO_BIN_EXE_pdflatex-rs"));
        command
            .current_dir(&dir)
            .env_clear()
            .env("TEXMFCNF", "$SELFAUTOLOC")
            .env("TEXINPUTS", "$SELFAUTOLOC")
            .args(["-ini", "-etex", "-interaction=nonstopmode", "main.tex"]);
        if let Some(bin) = current_bin {
            command.env("PDFLATEX_RS_TINYTEX_BIN", bin);
        }
        if let Some(bin) = legacy_bin {
            command.env("LRS_TINYTEX_BIN", bin);
        }
        let output = command.output().expect("run resolver probe");
        let terminal = String::from_utf8_lossy(&output.stdout);
        assert!(output.status.success(), "{terminal}");
        assert!(terminal.contains(expected), "{terminal}");
    }
    fs::remove_dir_all(dir).expect("remove resolver probe");
}

#[test]
fn missing_translation_file_warns_and_continues() {
    let dir = temp_dir("tcx-warning");
    fs::write(dir.join("x.tex"), "\\end\n").expect("write source");
    let out = Command::new(env!("CARGO_BIN_EXE_pdflatex-rs"))
        .current_dir(&dir)
        .args([
            "-ini",
            "-etex",
            "-interaction=nonstopmode",
            "-translate-file=definitely_missing_tcx",
            "x.tex",
        ])
        .output()
        .expect("run pdflatex-rs");
    assert!(
        out.status.success(),
        "a missing tcx must not abort the run:\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.contains(
            "warning: Could not open char translation file `definitely_missing_tcx.tcx'."
        ),
        "missing pdfTeX tcx warning:\n{stderr}"
    );
    assert!(dir.join("x.log").is_file(), "log was not written");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn recovered_tex_error_exits_one_but_keeps_the_later_pdf() {
    // Pinned pdfTeX maps `history >= error_message_issued` to a non-zero
    // process status even after recovering from the error.  A later page must
    // still be finalized; the status is not permission to abort the output.
    let dir = temp_dir("exit-recovered");
    fs::copy(
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/trace/prelude.tex"),
        dir.join("prelude.tex"),
    )
    .unwrap();
    fs::write(
        dir.join("recovered.tex"),
        "\\input prelude
\\pdfoutput=1 \\pdfpagewidth=100pt \\pdfpageheight=80pt
\\shipout\\hbox{\\vrule width3pt height2pt}
\\errmessage{recovered-source-error}
\\shipout\\hbox{\\vrule width4pt height2pt}
\\immediate\\openout3=recovered.side
\\immediate\\write3{buffered output}
\\end
",
    )
    .unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_pdflatex-rs"))
        .current_dir(&dir)
        .args(["-ini", "-etex", "-interaction=nonstopmode", "recovered.tex"])
        .output()
        .expect("run pdflatex-rs");
    let log = format!(
        "{}\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(
        out.status.code(),
        Some(1),
        "recovered source error did not propagate status:\n{log}"
    );
    assert!(
        log.contains("! recovered-source-error.") && !log.contains("Emergency stop"),
        "expected a recovered, non-fatal source error:\n{log}"
    );
    assert!(
        log.contains("Output written on recovered.pdf (2 pages,"),
        "recovered error discarded the later page:\n{log}"
    );
    assert!(
        dir.join("recovered.pdf").is_file(),
        "recovered error removed the completed PDF"
    );
    assert_eq!(
        fs::read(dir.join("recovered.side")).unwrap(),
        b"buffered output\n"
    );
    assert!(
        fs::read_to_string(dir.join("recovered.log"))
            .unwrap()
            .contains("Output written on recovered.pdf (2 pages,")
    );

    // Undefined control sequences are ordinary recovered errors too: the
    // later page must still be written and the process must exit 1.
    fs::write(
        dir.join("undefined.tex"),
        "\\input prelude
\\pdfoutput=1 \\pdfpagewidth=100pt \\pdfpageheight=80pt
\\shipout\\hbox{\\vrule width3pt height2pt}
\\undefinedcontrolsequence
\\shipout\\hbox{\\vrule width4pt height2pt}
\\end
",
    )
    .unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_pdflatex-rs"))
        .current_dir(&dir)
        .args([
            "-ini",
            "-etex",
            "-interaction=nonstopmode",
            "undefined.tex",
        ])
        .output()
        .expect("run pdflatex-rs");
    let log = format!(
        "{}\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(
        out.status.code(),
        Some(1),
        "undefined control sequence did not fail the process:\n{log}"
    );
    assert!(
        log.contains("! Undefined control sequence.")
            && !log.contains("Emergency stop")
            && log.contains("Output written on undefined.pdf (2 pages,"),
        "undefined control sequence lost recovery/later page:\n{log}"
    );

    // Warnings alone are still a successful run.
    fs::write(
        dir.join("warning.tex"),
        "\\input prelude
\\pdfoutput=1 \\pdfpagewidth=100pt \\pdfpageheight=80pt
\\shipout\\hbox{\\pdfcolorstack 0 pop\\relax\\vrule width3pt height2pt}
\\end
",
    )
    .unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_pdflatex-rs"))
        .current_dir(&dir)
        .args(["-ini", "-etex", "-interaction=nonstopmode", "warning.tex"])
        .output()
        .expect("run pdflatex-rs");
    let log = format!(
        "{}\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(
        out.status.code(),
        Some(0),
        "warnings must not fail the process:\n{log}"
    );
    assert!(
        log.contains("pdfTeX warning") && log.contains("Output written on warning.pdf (1 page,"),
        "warning-only run lost the warning or page:\n{log}"
    );

    // Fatal PDF errors still discard the file and exit 1.
    fs::write(
        dir.join("fatal.tex"),
        "\\input prelude
\\pdfoutput=1 \\pdfpagewidth=100pt \\pdfpageheight=80pt
\\immediate\\openout3=fatal.side
\\immediate\\write3{before fatal error}
\\shipout\\hbox{\\pdfsetmatrix{1 2 3}\\vrule width3pt height2pt}
\\end
",
    )
    .unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_pdflatex-rs"))
        .current_dir(&dir)
        .args(["-ini", "-etex", "-interaction=nonstopmode", "fatal.tex"])
        .output()
        .expect("run pdflatex-rs");
    let log = format!(
        "{}\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(out.status.code(), Some(1), "fatal error status:\n{log}");
    assert!(
        log.contains("pdfTeX error") && !log.contains("No pages of output."),
        "fatal error did not take the source postlude:\n{log}"
    );
    assert!(
        !dir.join("fatal.pdf").exists(),
        "fatal PDF error left a completed output file"
    );
    assert_eq!(
        fs::read(dir.join("fatal.side")).unwrap(),
        b"before fatal error\n"
    );

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn format_driver_propagates_mismatch_and_engine_failure() {
    let root = repo_root();
    let script = root.join("scripts/vm-latex-fmt.sh");
    let dir = temp_dir("fmt-driver");
    let bin = dir.join("bin");
    fs::create_dir_all(&bin).unwrap();
    let engine = r#"#!/bin/sh
case "$(basename "$0")" in
    pdftex) line="$FAKE_PDF_LINE" ;;
    *)      line="$FAKE_VM_LINE" ;;
esac
printf 'This is a fake engine\n%s\n' "${line:-common line}" > pdflatex.log
case "$(basename "$0")" in
    pdftex) sleep "${FAKE_PDF_SLEEP:-0}" ;;
    *)      sleep "${FAKE_VM_SLEEP:-0}" ;;
esac
exit "${FAKE_EXIT:-0}"
"#;
    write_executable(&bin.join("pdftex"), engine);
    let fake_pdf = bin.join("pdftex");
    let fake_vm = bin.join("fake-vm");
    write_executable(&fake_vm, engine);

    let path = format!(
        "{}:{}",
        bin.display(),
        std::env::var("PATH").unwrap_or_default()
    );
    let run = |extra: &[(&str, &str)], timeout: &str| {
        let mut cmd = Command::new("bash");
        cmd.arg(&script)
            .arg("none")
            .env("PATH", &path)
            .env("PDFTEX", &fake_pdf)
            .env("LRS_VM", &fake_vm)
            .env_remove("PDFLATEX_RS_BIN")
            .env("ENGINE_TIMEOUT", timeout)
            .env("KEEP", "0")
            .env("FAKE_PDF_LINE", "common line")
            .env("FAKE_VM_LINE", "common line");
        for (k, v) in extra {
            cmd.env(k, v);
        }
        cmd.output().expect("run vm-latex-fmt.sh")
    };

    // Equal logs are a success.
    let same = run(&[], "10");
    assert!(
        same.status.success(),
        "equal fake logs failed:\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&same.stdout),
        String::from_utf8_lossy(&same.stderr)
    );
    assert!(String::from_utf8_lossy(&same.stdout).contains("identical:"));

    let preferred = run(&[("PDFLATEX_RS_BIN", "/nonexistent/pdflatex-rs")], "10");
    assert_eq!(preferred.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&preferred.stderr).contains("/nonexistent/pdflatex-rs"));

    // A first-real-line mismatch is reported at line 1 and exits 1.
    let mismatch = run(&[("FAKE_VM_LINE", "only in ours")], "10");
    assert_eq!(mismatch.status.code(), Some(1));
    let stdout = String::from_utf8_lossy(&mismatch.stdout);
    assert!(
        stdout.contains("first difference at normalized line 1"),
        "driver lost the first line:\n{stdout}"
    );
    assert!(
        stdout.contains("only in ours"),
        "missing ours line:\n{stdout}"
    );
    assert!(
        stdout.contains("common line"),
        "missing oracle line:\n{stdout}"
    );

    // A timed-out engine cannot be reported as a pass.
    let timed_out = run(&[("FAKE_VM_SLEEP", "5")], "1");
    assert_eq!(
        timed_out.status.code(),
        Some(3),
        "timeout was not a driver failure:\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&timed_out.stdout),
        String::from_utf8_lossy(&timed_out.stderr)
    );
    let stdout = String::from_utf8_lossy(&timed_out.stdout);
    assert!(
        stdout.contains("ENGINE FAILED") && stdout.contains("NOT a pass"),
        "timeout result was not marked unpublishable:\n{stdout}"
    );

    let _ = fs::remove_dir_all(&dir);
}
