//! Process-level shell-escape policy probes.
//!
//! These invoke the built `pdflatex-rs` binary: web2c establishes
//! `shellenabledp`/`restrictedshell` from the command line
//! (`lib/texmfmp.c:init_shell_escape`), and `\pdfshellescape` reports the
//! resulting status (`pdftex.web` `pdf_shell_escape_code`).  The policy is
//! runtime-only, so loading a format must not replace it with a dumped value.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_pdflatex-rs")
}

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "pdflatex-rs-shell-escape-{tag}-{}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("temp dir");
    dir
}

fn run(dir: &Path, args: &[&str]) -> Output {
    Command::new(bin())
        .current_dir(dir)
        .args(args)
        .output()
        .expect("run pdflatex-rs")
}

fn probe_source() -> &'static str {
    "\\catcode`\\{=1 \\catcode`\\}=2\n\
     \\message{STATUS=\\the\\pdfshellescape}\n\
     \\message{MEANING=\\meaning\\pdfshellescape}\n\
     \\ifnum\\pdfshellescape=0 \\message{POLICY=disabled}\\else \\message{POLICY=restricted}\\fi\n\
     \\end\n"
}

fn assert_probe(out: &Output, status: &str, policy: &str) {
    let text = String::from_utf8_lossy(&out.stdout);
    let log = String::from_utf8_lossy(&out.stderr);
    assert!(
        out.status.success(),
        "probe failed: {status}\nstdout:\n{text}\nstderr:\n{log}"
    );
    assert!(
        text.contains(&format!("STATUS={status}")),
        "missing STATUS={status}:\n{text}"
    );
    assert!(
        text.contains("MEANING=\\pdfshellescape"),
        "missing \\meaning result:\n{text}"
    );
    assert!(
        text.contains(&format!("POLICY={policy}")),
        "missing POLICY={policy}:\n{text}"
    );
}

fn build_format(dir: &Path, name: &str, args: &[&str]) -> PathBuf {
    fs::write(
        dir.join(format!("{name}.tex")),
        "\\catcode`\\{=1 \\catcode`\\}=2 \\catcode`\\#=6\n\
         \\count5=42\n\
         \\dump\n",
    )
    .expect("format source");
    let mut argv = vec!["-ini", "-etex"];
    argv.extend_from_slice(args);
    let main = format!("{name}.tex");
    argv.push("-interaction=nonstopmode");
    argv.push(&main);
    let out = run(dir, &argv);
    assert!(
        out.status.success(),
        "format build failed:\n{}",
        String::from_utf8_lossy(&out.stdout)
    );
    let path = dir.join(format!("{name}.lfmt"));
    assert!(path.is_file(), "format file not written");
    path
}

#[test]
fn cli_aliases_default_and_sticky_restriction_match_source() {
    let dir = temp_dir("cli");
    fs::write(dir.join("probe.tex"), probe_source()).expect("probe");
    let base = ["-ini", "-etex", "-interaction=nonstopmode", "probe.tex"];

    assert_probe(&run(&dir, &base), "2", "restricted");
    for args in [
        ["-no-shell-escape"],
        ["--no-shell-escape"],
        ["-disable-write18"],
        ["--disable-write18"],
    ] {
        let mut argv: Vec<&str> = args.to_vec();
        argv.extend_from_slice(&base);
        assert_probe(&run(&dir, &argv), "0", "disabled");
    }
    for args in [["-shell-restricted"], ["--shell-restricted"]] {
        let mut argv: Vec<&str> = args.to_vec();
        argv.extend_from_slice(&base);
        assert_probe(&run(&dir, &argv), "2", "restricted");
    }
    // Enable/disable follows option order; explicit restriction is sticky.
    let mut argv = vec!["-no-shell-escape", "-shell-restricted"];
    argv.extend_from_slice(&base);
    assert_probe(&run(&dir, &argv), "2", "restricted");
    let mut argv = vec!["-shell-restricted", "-no-shell-escape"];
    argv.extend_from_slice(&base);
    assert_probe(&run(&dir, &argv), "0", "disabled");

    // shell-restricted sets a second flag that later enable/disable
    // options do not clear (texmfmp.c's shellenabledp/restrictedshell).
    for options in [
        vec!["-shell-restricted", "-shell-escape"],
        vec!["-no-shell-escape", "-shell-restricted", "-enable-write18"],
        vec!["-shell-restricted", "-no-shell-escape", "--enable-write18"],
        vec!["-shell-escape", "-shell-restricted"],
    ] {
        let mut argv = options;
        argv.extend_from_slice(&base);
        assert_probe(&run(&dir, &argv), "2", "restricted");
    }
    let mut argv = vec!["-shell-restricted", "-shell-escape", "-no-shell-escape"];
    argv.extend_from_slice(&base);
    assert_probe(&run(&dir, &argv), "0", "disabled");

    // The default banner is the reference's restricted line; the explicit
    // disabled profile omits it, as pdfTeX does.
    let default = run(&dir, &base);
    assert_probe(&default, "2", "restricted");
    let default_text = String::from_utf8_lossy(&default.stdout);
    assert!(default_text.contains(" restricted \\write18 enabled."));
    let disabled = run(
        &dir,
        &[
            "-no-shell-escape",
            "-ini",
            "-etex",
            "-interaction=nonstopmode",
            "probe.tex",
        ],
    );
    assert!(disabled.status.success());
    let disabled_text = String::from_utf8_lossy(&disabled.stdout);
    assert!(
        !disabled_text.contains("restricted \\write18 enabled."),
        "disabled run advertised an execution policy:\n{disabled_text}"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn format_load_keeps_the_launch_policy_not_the_dump_value() {
    let dir = temp_dir("format");
    let default_format = build_format(&dir, "fmtdefault", &[]);
    let disabled_format = build_format(&dir, "fmtoff", &["-no-shell-escape"]);
    fs::write(dir.join("probe.tex"), probe_source()).expect("probe");

    let loaded = |format: &Path, args: &[&str]| {
        let format_arg = format!("-fmt={}", format.display());
        let mut argv = vec![format_arg.as_str()];
        argv.extend_from_slice(args);
        argv.extend_from_slice(&["-interaction=nonstopmode", "probe.tex"]);
        run(&dir, &argv)
    };

    // The default-built format was dumped while \pdfshellescape reported 2,
    // but the launch policy decides both loaded runs.
    assert_probe(&loaded(&default_format, &[]), "2", "restricted");
    assert_probe(&loaded(&default_format, &["-no-shell-escape"]), "0", "disabled");
    // A format built while disabled must not bake status 0 into later loads.
    assert_probe(&loaded(&disabled_format, &[]), "2", "restricted");
    assert_probe(&loaded(&disabled_format, &["-no-shell-escape"]), "0", "disabled");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn unsupported_unrestricted_request_fails_explicitly() {
    let dir = temp_dir("unsupported");
    fs::write(dir.join("probe.tex"), probe_source()).expect("probe");
    let base = ["-ini", "-etex", "-interaction=nonstopmode", "probe.tex"];

    for flag in ["-shell-escape", "--shell-escape", "-enable-write18", "--enable-write18"] {
        let mut argv = vec![flag];
        argv.extend_from_slice(&base);
        let out = run(&dir, &argv);
        assert!(!out.status.success(), "{flag} unexpectedly succeeded");
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(
            stderr.contains("unrestricted shell escape is not supported"),
            "{flag} did not explain the unsupported mode:\n{stderr}"
        );
        assert!(
            stderr.contains("-no-shell-escape"),
            "{flag} did not name the supported profile:\n{stderr}"
        );
    }

    // A later supported request still wins, exactly like pdfTeX's ordered
    // option parsing; the reverse order is rejected.
    let mut argv = vec!["-shell-escape", "-no-shell-escape"];
    argv.extend_from_slice(&base);
    assert_probe(&run(&dir, &argv), "0", "disabled");
    let mut argv = vec!["-no-shell-escape", "-shell-escape"];
    argv.extend_from_slice(&base);
    assert!(!run(&dir, &argv).status.success());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn write18_is_disabled_silently_but_restricted_execution_is_explicit() {
    let dir = temp_dir("write18");
    fs::write(
        dir.join("write18.tex"),
        "\\catcode`\\{=1 \\catcode`\\}=2\n\
         \\immediate\\write18{touch shell-escape-marker}\n\
         \\message{AFTER}\n\
         \\end\n",
    )
    .expect("write18 source");
    let marker = dir.join("shell-escape-marker");

    let disabled = run(
        &dir,
        &[
            "-ini",
            "-etex",
            "-no-shell-escape",
            "-interaction=nonstopmode",
            "write18.tex",
        ],
    );
    assert!(disabled.status.success(), "disabled \\write18 must not error");
    assert!(!marker.exists(), "disabled \\write18 executed a command");
    let log = fs::read_to_string(dir.join("write18.log")).expect("disabled log");
    assert!(
        log.contains("runsystem(touch shell-escape-marker)...disabled."),
        "disabled \\write18 did not report the reference status:\n{log}"
    );

    let restricted = run(
        &dir,
        &["-ini", "-etex", "-interaction=nonstopmode", "write18.tex"],
    );
    assert!(
        !restricted.status.success(),
        "restricted \\write18 must not silently succeed"
    );
    assert!(!marker.exists(), "restricted \\write18 executed a command");
    let log = fs::read_to_string(dir.join("write18.log")).expect("restricted log");
    assert!(
        log.contains("restricted shell-escape execution is not implemented"),
        "restricted \\write18 did not explain the unsupported execution:\n{log}"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn minimal_hardwrap_pipe_naturally_takes_the_disabled_path() {
    let dir = temp_dir("hardwrap");
    fs::write(
        dir.join("hardwrap.tex"),
        "\\catcode`\\{=1 \\catcode`\\}=2\n\
         \\ifnum\\pdfshellescape>0\n\
           \\input\"|kpsewhich -var-value=max_print_line\"\\relax\n\
         \\else\n\
           \\message{HARDWRAP=PIPE-SKIPPED}\n\
         \\fi\n\
         \\end\n",
    )
    .expect("hardwrap source");
    let disabled = run(
        &dir,
        &[
            "-ini",
            "-etex",
            "-no-shell-escape",
            "-interaction=nonstopmode",
            "hardwrap.tex",
        ],
    );
    assert!(
        disabled.status.success(),
        "hardwrap probe failed:\n{}",
        String::from_utf8_lossy(&disabled.stdout)
    );
    let text = String::from_utf8_lossy(&disabled.stdout);
    assert!(
        text.contains("HARDWRAP=PIPE-SKIPPED"),
        "disabled hardwrap probe did not skip the pipe:\n{text}"
    );

    // The source-compatible default reports restricted status.  A real pipe
    // request then gets an explicit unsupported error, never a silent
    // missing-file fallback.
    let restricted = run(
        &dir,
        &["-ini", "-etex", "-interaction=nonstopmode", "hardwrap.tex"],
    );
    assert!(!restricted.status.success());
    let log = fs::read_to_string(dir.join("hardwrap.log")).expect("restricted log");
    assert!(
        log.contains("pipe input is not supported under restricted shell escape"),
        "restricted pipe did not fail explicitly:\n{log}"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn disabled_write18_uses_tex_printing_for_control_bytes() {
    let dir = temp_dir("write18-controls");
    fs::write(
        dir.join("controls.tex"),
        b"\\catcode`\\{=1 \\catcode`\\}=2 \\catcode9=12 \\catcode1=12 \\catcode127=12\n\\immediate\\write18{echo\thello\x01world\x7f}\n\\end\n",
    ).expect("control-byte source");
    let out = run(&dir, &["-ini", "-no-shell-escape", "-interaction=nonstopmode", "controls.tex"]);
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stdout));
    let log = fs::read(dir.join("controls.log")).expect("disabled log");
    let expected = b"runsystem(echo^^Ihello^^Aworld^^?)...disabled.";
    assert!(log.windows(expected.len()).any(|part| part == expected), "{}", String::from_utf8_lossy(&log));
    assert!(!log.contains(&9) && !log.contains(&1) && !log.contains(&127));
    let _ = fs::remove_dir_all(&dir);
}
