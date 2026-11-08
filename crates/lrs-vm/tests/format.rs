//! §1299-1329 dump/load acceptance: log lines, group rule, INITEX rule,
//! the `&name` first-line convention and versioned file handling.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_lrs-vm")
}

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("lrs-vm-format-{tag}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("temp dir");
    dir
}

fn prelude() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("trace")
        .join("prelude.tex")
}

fn run(dir: &Path, args: &[&str]) -> std::process::Output {
    Command::new(bin())
        .current_dir(dir)
        .args(args)
        .output()
        .expect("run lrs-vm")
}

fn build_small_format(dir: &Path) -> String {
    fs::copy(prelude(), dir.join("prelude.tex")).expect("prelude");
    fs::write(
        dir.join("fmtbuild.tex"),
        "\\input prelude\n\
         \\font\\f=cmr10\n\
         \\def\\hello{Hello}\n\
         \\count5=42\n\
         \\dump\n",
    )
    .expect("build source");
    let out = run(
        dir,
        &["-ini", "-etex", "-interaction=nonstopmode", "fmtbuild.tex"],
    );
    assert!(out.status.success(), "format build failed");
    fs::read_to_string(dir.join("fmtbuild.log")).expect("build log")
}

#[test]
fn dump_writes_versioned_format_and_logs_like_pdftex() {
    let dir = temp_dir("build");
    let log = build_small_format(&dir);
    assert!(
        log.contains("Beginning to dump on file fmtbuild.lfmt"),
        "missing dump announcement:\n{log}"
    );
    assert!(
        log.contains(" (preloaded format=fmtbuild "),
        "missing format ident line:\n{log}"
    );
    assert!(
        log.contains("\\font\\nullfont=nullfont") && log.contains("\\font\\f=cmr10"),
        "missing font lines:\n{log}"
    );
    let bytes = fs::read(dir.join("fmtbuild.lfmt")).expect("format file");
    assert_eq!(&bytes[..8], b"LRSFMT01");
    assert_eq!(u32::from_le_bytes(bytes[8..12].try_into().unwrap()), 13);
    assert!(bytes.len() > 1000);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn reload_restores_state_and_prints_preloaded_banner() {
    let dir = temp_dir("reload");
    build_small_format(&dir);
    fs::write(
        dir.join("use.tex"),
        "\\message{\\hello}\\showthe\\count5\\message{\\fontname\\f}\\end\n",
    )
    .expect("use source");
    let out = run(
        &dir,
        &[
            "-etex",
            "-interaction=nonstopmode",
            "-fmt=fmtbuild",
            "use.tex",
        ],
    );
    assert!(out.status.success());
    let log = fs::read_to_string(dir.join("use.log")).expect("use log");
    let first = log.lines().next().unwrap_or("");
    assert!(
        first.contains("(preloaded format=fmtbuild "),
        "banner lacks the preloaded format: {first:?}"
    );
    assert!(log.contains("Hello"));
    assert!(log.contains("> 42."));
    assert!(log.contains("cmr10"));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn ampersand_first_line_selects_the_format() {
    let dir = temp_dir("amp");
    build_small_format(&dir);
    fs::write(dir.join("use.tex"), "\\message{\\hello}\\end\n").expect("use source");
    let out = run(
        &dir,
        &["-etex", "-interaction=nonstopmode", "&fmtbuild", "use.tex"],
    );
    assert!(out.status.success(), "&name run failed");
    let log = fs::read_to_string(dir.join("use.log")).expect("use log");
    assert!(log.contains("Hello"));
    assert!(log
        .lines()
        .next()
        .unwrap_or("")
        .contains("preloaded format=fmtbuild"));

    // The same convention with the whole first line in one argument.
    let _ = fs::remove_file(dir.join("use.log"));
    let out = run(
        &dir,
        &["-etex", "-interaction=nonstopmode", "&fmtbuild use.tex"],
    );
    assert!(out.status.success(), "single-argument &name run failed");
    let log = fs::read_to_string(dir.join("use.log")).expect("use log");
    assert!(log.contains("Hello"));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn dump_inside_a_group_is_fatal() {
    let dir = temp_dir("group");
    fs::copy(prelude(), dir.join("prelude.tex")).expect("prelude");
    fs::write(dir.join("g.tex"), "\\input prelude\n{\\dump}\n\\end\n").expect("source");
    let out = run(
        &dir,
        &["-ini", "-etex", "-interaction=nonstopmode", "g.tex"],
    );
    assert!(!out.status.success(), "group dump must abort");
    let log = fs::read_to_string(dir.join("g.log")).expect("log");
    assert!(log.contains("! You can't dump inside a group."), "{log}");
    assert!(log.contains("`{...\\dump}' is a no-no."), "{log}");
    assert!(!dir.join("g.lfmt").exists(), "no format may be written");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn dump_outside_initex_is_rejected() {
    let dir = temp_dir("nonini");
    fs::copy(prelude(), dir.join("prelude.tex")).expect("prelude");
    fs::write(dir.join("n.tex"), "\\input prelude\n\\dump\n\\end\n").expect("source");
    let out = run(&dir, &["-etex", "-interaction=nonstopmode", "n.tex"]);
    assert!(out.status.success());
    let log = fs::read_to_string(dir.join("n.log")).expect("log");
    assert!(
        log.contains("(\\dump is performed only by INITEX)"),
        "{log}"
    );
    assert!(!dir.join("n.lfmt").exists());
    let _ = fs::remove_dir_all(&dir);
}

fn build_pattern_format(dir: &Path) {
    fs::copy(prelude(), dir.join("prelude.tex")).expect("prelude");
    fs::write(
        dir.join("fmtbuild.tex"),
        "\\input prelude\n\\patterns{qz1x}\n\\dump\n",
    )
    .expect("build source");
    let out = run(
        dir,
        &["-ini", "-etex", "-interaction=nonstopmode", "fmtbuild.tex"],
    );
    assert!(out.status.success(), "format build failed");
}

#[test]
fn dump_preserves_token_list_sharing() {
    let dir = temp_dir("tokens");
    fs::copy(prelude(), dir.join("prelude.tex")).expect("prelude");
    fs::write(
        dir.join("fmtbuild.tex"),
        "\\input prelude\n\\def\\a{x}\n\\let\\b\\a\n\\dump\n",
    )
    .expect("build source");
    let out = run(
        &dir,
        &["-ini", "-etex", "-interaction=nonstopmode", "fmtbuild.tex"],
    );
    assert!(out.status.success(), "format build failed");
    fs::write(
        dir.join("use.tex"),
        "\\tracingassigns=1\n\\let\\a\\b\n\\end\n",
    )
    .expect("use source");
    let out = run(
        &dir,
        &[
            "-etex",
            "-interaction=nonstopmode",
            "-fmt=fmtbuild",
            "use.tex",
        ],
    );
    assert!(out.status.success());
    let log = fs::read_to_string(dir.join("use.log")).expect("use log");
    assert!(
        log.contains("{reassigning \\a=macro:->x}"),
        "macro bodies lost their shared identity across the dump:\n{log}"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn patterns_are_rejected_outside_initex() {
    let dir = temp_dir("patterns-nonini");
    build_pattern_format(&dir);
    fs::write(dir.join("use.tex"), "\\patterns{ab1c}\\end\n").expect("use source");
    let out = run(
        &dir,
        &[
            "-etex",
            "-interaction=nonstopmode",
            "-fmt=fmtbuild",
            "use.tex",
        ],
    );
    assert!(out.status.success());
    let log = fs::read_to_string(dir.join("use.log")).expect("use log");
    assert!(
        log.contains("! Patterns can be loaded only by INITEX."),
        "missing INITEX-only diagnostic:\n{log}"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn dump_finalizes_the_hyphenation_trie() {
    let dir = temp_dir("patterns-dumped");
    build_pattern_format(&dir);
    // With -ini the loaded format still has trie_not_ready=false because
    // \dump ran init_trie; a second \patterns is therefore too late.
    fs::write(dir.join("use.tex"), "\\patterns{ab1c}\\end\n").expect("use source");
    let out = run(
        &dir,
        &[
            "-ini",
            "-etex",
            "-interaction=nonstopmode",
            "-fmt=fmtbuild",
            "use.tex",
        ],
    );
    assert!(out.status.success());
    let log = fs::read_to_string(dir.join("use.log")).expect("use log");
    assert!(
        log.contains("! Too late for \\patterns."),
        "dumped trie was still marked not ready:\n{log}"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn older_format_version_is_rejected_cleanly() {
    let dir = temp_dir("version");
    let mut bytes = b"LRSFMT01".to_vec();
    bytes.extend_from_slice(&2u32.to_le_bytes());
    bytes.extend_from_slice(&[0; 16]);
    fs::write(dir.join("old.lfmt"), bytes).expect("old format");
    fs::write(dir.join("x.tex"), "\\end\n").expect("source");
    let out = run(
        &dir,
        &["-etex", "-interaction=nonstopmode", "-fmt=old", "x.tex"],
    );
    assert!(!out.status.success());
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.contains("has format version 2, expected 13"),
        "unexpected version diagnostic: {stderr}"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn previous_combined_format_versions_are_rejected() {
    // Schema 13 adds the transient `BoxContext::Leader` variant and the
    // `GlueSpec.shared_zero` marker to schema 12.  Schema 12 in turn adds
    // the page/contribution split, page insertion classes, held-over
    // insertions and mark token lists on top of main schema 10.  Schema 11
    // was the standalone page layout written before the immediate-extension
    // meanings changed, so it must be rejected too.  All older layouts must
    // be rejected rather than misread under the new field layout.
    let dir = temp_dir("combined-versions");
    for version in [5u32, 6, 7, 8, 9, 10, 11, 12] {
        let mut bytes = b"LRSFMT01".to_vec();
        bytes.extend_from_slice(&version.to_le_bytes());
        bytes.extend_from_slice(&[0; 16]);
        let name = format!("old{version}");
        fs::write(dir.join(format!("{name}.lfmt")), bytes).expect("old format");
        fs::write(dir.join("x.tex"), "\\end\n").expect("source");
        let out = run(
            &dir,
            &[
                "-etex",
                "-interaction=nonstopmode",
                &format!("-fmt={name}"),
                "x.tex",
            ],
        );
        assert!(!out.status.success(), "version {version} was accepted");
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(
            stderr.contains(&format!("has format version {version}, expected 13")),
            "unexpected version {version} diagnostic: {stderr}"
        );
    }
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn corrupt_format_is_rejected_with_a_clear_error() {
    let dir = temp_dir("corrupt");
    fs::write(dir.join("bad.lfmt"), b"not a format at all").expect("bad format");
    fs::write(dir.join("x.tex"), "\\end\n").expect("source");
    let out = run(
        &dir,
        &["-etex", "-interaction=nonstopmode", "-fmt=bad", "x.tex"],
    );
    assert!(!out.status.success());
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("not an lrs-vm format"), "{stderr}");
    let _ = fs::remove_dir_all(&dir);
}
