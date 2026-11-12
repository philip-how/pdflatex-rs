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

/// The committed real `cmr10+20.tfm` used by the manual-expansion PDF gate.
/// It is a genuine TFM (not synthesized by pdfTeX), so a declaration of
/// `cmr10+20` must keep an independent `param_base`.
fn real_expanded_tfm() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("pdf")
        .join("m314-expand-manual.d")
        .join("cmr10+20.tfm")
}

fn run(dir: &Path, args: &[&str]) -> std::process::Output {
    Command::new(bin())
        .current_dir(dir)
        .args(args)
        .output()
        .expect("run lrs-vm")
}

fn run_env(dir: &Path, args: &[&str], envs: &[(&str, &str)]) -> std::process::Output {
    let mut command = Command::new(bin());
    command.current_dir(dir).args(args);
    for (key, value) in envs {
        command.env(key, value);
    }
    command.output().expect("run lrs-vm")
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
    assert_eq!(u32::from_le_bytes(bytes[8..12].try_into().unwrap()), 32);
    assert!(bytes.len() > 1000);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn font_code_assignments_ignore_groups_but_a_format_load_starts_unbound() {
    // Pinned pdfTeX oracle: assignments survive `{...}`/`\begingroup`, but a
    // format load does not restore the per-font base bindings, so the public
    // getters read 0/0/1000 even though pdf_mem contents are dumped.
    let dir = temp_dir("font-codes-reset");
    fs::copy(prelude(), dir.join("prelude.tex")).expect("prelude");
    fs::write(
        dir.join("fmtbuild.tex"),
        "\\input prelude\n\
         \\font\\probe=cmr10\n\
         \\lpcode\\probe65=321 \\rpcode\\probe65=654 \\efcode\\probe65=567\n\
         {\\lpcode\\probe66=11}\\begingroup\\rpcode\\probe66=12\\endgroup\n\
         \\message{BEFORE=\\the\\lpcode\\probe65/\\the\\rpcode\\probe65/\\the\\efcode\\probe65}\n\
         \\message{GROUP=\\the\\lpcode\\probe66/\\the\\rpcode\\probe66}\n\
         \\dump\n",
    )
    .expect("format source");
    let out = run(
        &dir,
        &["-ini", "-etex", "-interaction=nonstopmode", "fmtbuild.tex"],
    );
    assert!(out.status.success(), "format build failed");
    let log = fs::read_to_string(dir.join("fmtbuild.log")).expect("build log");
    assert!(log.contains("BEFORE=321/654/567"), "{log}");
    assert!(log.contains("GROUP=11/12"), "{log}");

    fs::write(
        dir.join("use.tex"),
        "\\message{AFTER=\\the\\lpcode\\probe65/\\the\\rpcode\\probe65/\\the\\efcode\\probe65}\n\
         \\lpcode\\probe65=9\\message{SET=\\the\\lpcode\\probe65}\n\
         \\end\n",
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
    assert!(out.status.success(), "format load failed");
    let log = fs::read_to_string(dir.join("use.log")).expect("use log");
    assert!(log.contains("AFTER=0/0/1000"), "{log}");
    assert!(log.contains("SET=9"), "{log}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn font_expansion_state_is_runtime_only_and_redeclare_works_after_load() {
    let dir = temp_dir("font-expand-reset");
    fs::copy(prelude(), dir.join("prelude.tex")).expect("prelude");
    fs::write(
        dir.join("fmtbuild.tex"),
        "\\input prelude\n\
         \\font\\probe=cmr10 at 10pt\n\
         \\pdffontexpand\\probe 23 17 5 autoexpand\n\
         \\efcode\\probe65=500\n\
         \\message{BEFORE=\\the\\efcode\\probe65}\n\
         \\dump\n",
    )
    .expect("format source");
    let out = run(
        &dir,
        &["-ini", "-etex", "-interaction=nonstopmode", "fmtbuild.tex"],
    );
    assert!(out.status.success(), "format build failed");
    let log = fs::read_to_string(dir.join("fmtbuild.log")).expect("build log");
    assert!(log.contains("BEFORE=500"), "{log}");

    fs::write(
        dir.join("use.tex"),
        "\\pdfoutput=1 \\pdfcompresslevel=0 \\pdfobjcompresslevel=0\n\
         \\message{AFTER=\\the\\efcode\\probe65}\n\
         \\pdfadjustspacing=1 \\hsize=20pt \\parindent=0pt\n\
         \\setbox0=\\vbox{\\probe ABCDEF\\par}\\shipout\\box0\n\
         \\pdffontexpand\\probe 20 20 5 autoexpand\n\
         \\setbox0=\\vbox{\\probe ABCDEF\\par}\\shipout\\box0\n\
         \\end\n",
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
    assert!(out.status.success(), "format load failed");
    let log = fs::read_to_string(dir.join("use.log")).expect("use log");
    assert!(log.contains("AFTER=1000"), "{log}");
    let out = Command::new("python3")
        .args([
            "-c",
            "import fitz,sys; d=fitz.open(sys.argv[1]); print(len(d)); print(' '.join('Tm' if ' Tm' in p.read_contents().decode('latin1') else '-' for p in d))",
        ])
        .arg(dir.join("use.pdf"))
        .output()
        .expect("read PDF streams");
    assert!(out.status.success());
    let pages = String::from_utf8_lossy(&out.stdout);
    let mut lines = pages.lines();
    assert_eq!(lines.next(), Some("2"), "{pages}");
    // The loaded base font has no runtime expansion parameters, so page 1
    // is unexpanded.  Redeclaring it after load creates fresh expanded fonts.
    assert_eq!(lines.next(), Some("- Tm"), "{pages}");
    let _ = fs::remove_dir_all(&dir);
}

/// Retained ordinary repro `preloaded-real`: a real `cmr10+20.tfm`
/// preloaded before the base is declared auto-expandable keeps its own
/// parameter table.  pdfTeX output is reproduced exactly, including both
/// write directions and non-quad spacing parameters.
#[test]
fn preloaded_real_expanded_tfm_keeps_independent_parameters() {
    let dir = temp_dir("preloaded-real-params");
    fs::copy(prelude(), dir.join("prelude.tex")).expect("prelude");
    fs::copy(real_expanded_tfm(), dir.join("cmr10+20.tfm")).expect("real expanded TFM");
    fs::write(
        dir.join("probe.tex"),
        "\\input prelude\n\
         \\font\\a=cmr10\n\
         \\font\\ex=cmr10+20\n\
         \\fontdimen6\\ex=17pt\n\
         \\pdffontexpand\\a 20 0 5 autoexpand\n\
         \\message{QUAD-BEFORE: a=\\the\\fontdimen6\\a, ex=\\the\\fontdimen6\\ex}\n\
         \\fontdimen6\\a=13pt\n\
         \\message{QUAD-BASE: a=\\the\\fontdimen6\\a, ex=\\the\\fontdimen6\\ex}\n\
         \\fontdimen2\\a=20pt\n\
         \\message{SPACE-BASE: a=\\the\\fontdimen2\\a, ex=\\the\\fontdimen2\\ex}\n\
         \\fontdimen3\\ex=5pt\n\
         \\message{STRETCH-EX: a=\\the\\fontdimen3\\a, ex=\\the\\fontdimen3\\ex}\n\
         \\fontdimen6\\ex=9pt\n\
         \\message{QUAD-EX: a=\\the\\fontdimen6\\a, ex=\\the\\fontdimen6\\ex}\n\
         \\fontdimen4\\a=1pt\n\
         \\message{SHRINK-BASE: a=\\the\\fontdimen4\\a, ex=\\the\\fontdimen4\\ex}\n\
         \\end\n",
    )
    .expect("probe source");
    let out = run(
        &dir,
        &["-ini", "-etex", "-interaction=nonstopmode", "probe.tex"],
    );
    assert!(out.status.success(), "probe failed:\n{}", String::from_utf8_lossy(&out.stderr));
    let log = fs::read_to_string(dir.join("probe.log")).expect("probe log");
    for expected in [
        "QUAD-BEFORE: a=10.00002pt, ex=17.0pt",
        "QUAD-BASE: a=13.0pt, ex=17.0pt",
        "SPACE-BASE: a=20.0pt, ex=3.33333pt",
        "STRETCH-EX: a=1.66666pt, ex=5.0pt",
        "QUAD-EX: a=13.0pt, ex=9.0pt",
        "SHRINK-BASE: a=1.0pt, ex=1.11111pt",
    ] {
        assert!(log.contains(expected), "missing {expected:?}:\n{log}");
    }
    assert!(
        !log.lines().any(|line| line.starts_with('!')),
        "unexpected TeX error:\n{log}"
    );
    let _ = fs::remove_dir_all(&dir);
}

/// Retained ordinary repro `dump-alias`: the source dumps `param_base` per
/// font, so a synthesized expanded font sharing its base's parameter table
/// still propagates a later `\fontdimen` write after format load.  The
/// spacing width checks a real layout consumer, not only a printed value.
#[test]
fn dumped_auto_expansion_parameter_alias_survives_load() {
    let dir = temp_dir("dump-param-alias");
    fs::copy(prelude(), dir.join("prelude.tex")).expect("prelude");
    fs::write(
        dir.join("build.tex"),
        "\\input prelude\n\
         \\font\\a=cmr10\n\
         \\pdffontexpand\\a 20 20 5 autoexpand\n\
         \\message{BUILD: a=\\the\\fontdimen6\\a}\n\
         \\fontdimen6\\a=12pt\n\
         \\message{BUILD-AFTER: a=\\the\\fontdimen6\\a}\n\
         \\dump\n",
    )
    .expect("build source");
    let out = run(
        &dir,
        &["-ini", "-etex", "-interaction=nonstopmode", "build.tex"],
    );
    assert!(out.status.success(), "format build failed");
    let build_log = fs::read_to_string(dir.join("build.log")).expect("build log");
    assert!(build_log.contains("BUILD: a=10.00002pt"), "{build_log}");
    assert!(build_log.contains("BUILD-AFTER: a=12.0pt"), "{build_log}");

    fs::write(
        dir.join("load.tex"),
        "\\font\\ex=cmr10+20\n\
         \\message{START: a=\\the\\fontdimen6\\a, ex=\\the\\fontdimen6\\ex}\n\
         \\setbox0=\\hbox{\\ex x x}\\message{W0=\\the\\wd0}\n\
         \\fontdimen6\\a=13pt\n\
         \\message{END: a=\\the\\fontdimen6\\a, ex=\\the\\fontdimen6\\ex}\n\
         \\fontdimen2\\ex=7pt\n\
         \\message{SPACE-ALIAS: a=\\the\\fontdimen2\\a, ex=\\the\\fontdimen2\\ex}\n\
         \\setbox0=\\hbox{\\ex x x}\\message{SPACEW=\\the\\wd0}\n\
         \\fontdimen3\\a=5pt\n\
         \\setbox0=\\hbox to 40pt{\\ex x x}\\message{STRETCHW=\\the\\wd0}\n\
         \\end\n",
    )
    .expect("load source");
    let out = run(
        &dir,
        &[
            "-etex",
            "-interaction=nonstopmode",
            "-fmt=build",
            "load.tex",
        ],
    );
    assert!(out.status.success(), "format load failed");
    let log = fs::read_to_string(dir.join("load.log")).expect("load log");
    for expected in [
        "START: a=12.0pt, ex=12.0pt",
        "W0=14.10005pt",
        "END: a=13.0pt, ex=13.0pt",
        "SPACE-ALIAS: a=7.0pt, ex=7.0pt",
        "SPACEW=17.76672pt",
        "STRETCHW=40.0pt",
    ] {
        assert!(log.contains(expected), "missing {expected:?}:\n{log}");
    }
    assert!(
        !log.lines().any(|line| line.starts_with('!')),
        "unexpected TeX error:\n{log}"
    );
    let _ = fs::remove_dir_all(&dir);
}

/// Retained ordinary repro `rebind`: reusing a dumped auto-expanded font
/// after a fresh base has rebound the runtime blink must keep the original
/// persistent parameter owner rather than the new base's table.
#[test]
fn reused_dumped_auto_expansion_keeps_original_parameter_owner() {
    let dir = temp_dir("rebind-param-owner");
    fs::copy(prelude(), dir.join("prelude.tex")).expect("prelude");
    fs::write(
        dir.join("build.tex"),
        "\\input prelude\n\
         \\font\\a=cmr10\n\
         \\pdffontexpand\\a 20 20 5 autoexpand\n\
         \\fontdimen6\\a=11pt\n\
         \\font\\b=cmr10\n\
         \\pdffontexpand\\b 20 20 5 autoexpand\n\
         \\message{BUILD: a=\\the\\fontdimen6\\a, b=\\the\\fontdimen6\\b}\n\
         \\dump\n",
    )
    .expect("build source");
    let out = run(
        &dir,
        &["-ini", "-etex", "-interaction=nonstopmode", "build.tex"],
    );
    assert!(out.status.success(), "format build failed");
    let build_log = fs::read_to_string(dir.join("build.log")).expect("build log");
    assert!(
        build_log.contains("BUILD: a=11.0pt, b=10.00002pt"),
        "{build_log}"
    );

    fs::write(
        dir.join("load.tex"),
        "\\font\\ex=cmr10+20\n\
         \\message{START: a=\\the\\fontdimen6\\a, b=\\the\\fontdimen6\\b, ex=\\the\\fontdimen6\\ex}\n\
         \\fontdimen6\\a=13pt\n\
         \\message{AFTER-A: a=\\the\\fontdimen6\\a, b=\\the\\fontdimen6\\b, ex=\\the\\fontdimen6\\ex}\n\
         \\fontdimen6\\b=15pt\n\
         \\message{AFTER-B: a=\\the\\fontdimen6\\a, b=\\the\\fontdimen6\\b, ex=\\the\\fontdimen6\\ex}\n\
         \\end\n",
    )
    .expect("load source");
    let out = run(
        &dir,
        &[
            "-etex",
            "-interaction=nonstopmode",
            "-fmt=build",
            "load.tex",
        ],
    );
    assert!(out.status.success(), "format load failed");
    let log = fs::read_to_string(dir.join("load.log")).expect("load log");
    for expected in [
        "START: a=11.0pt, b=10.00002pt, ex=11.0pt",
        "AFTER-A: a=13.0pt, b=10.00002pt, ex=13.0pt",
        "AFTER-B: a=13.0pt, b=15.0pt, ex=13.0pt",
    ] {
        assert!(log.contains(expected), "missing {expected:?}:\n{log}");
    }
    assert!(
        !log.lines().any(|line| line.starts_with('!')),
        "unexpected TeX error:\n{log}"
    );
    let _ = fs::remove_dir_all(&dir);
}

/// Ordinary `\fontdimen` bounds, grouping and last-font extension semantics
/// stay source-exact after the persistent-table change.
#[test]
fn fontdimen_extension_bounds_and_grouping_match_source() {
    let dir = temp_dir("fontdimen-bounds");
    fs::copy(prelude(), dir.join("prelude.tex")).expect("prelude");
    fs::write(
        dir.join("probe.tex"),
        "\\input prelude\n\
         \\font\\a=cmr10\n\
         \\fontdimen8\\a=3pt\n\
         \\message{EXT-A: \\the\\fontdimen8\\a}\n\
         \\begingroup\\fontdimen6\\a=21pt\\endgroup\n\
         \\message{GROUP-A: \\the\\fontdimen6\\a}\n\
         \\font\\b=cmr10 at 12pt\n\
         \\fontdimen8\\b=5pt\n\
         \\message{EXT-B: \\the\\fontdimen8\\a/\\the\\fontdimen8\\b}\n\
         \\fontdimen9\\a=6pt\n\
         \\message{EXT-A2: \\the\\fontdimen9\\a}\n\
         \\end\n",
    )
    .expect("probe source");
    let out = run(
        &dir,
        &["-ini", "-etex", "-interaction=nonstopmode", "probe.tex"],
    );
    assert_eq!(
        out.status.code(),
        Some(1),
        "recovered extension error must exit 1"
    );
    let log = fs::read_to_string(dir.join("probe.log")).expect("probe log");
    for expected in [
        "EXT-A: 3.0pt",
        "GROUP-A: 21.0pt",
        "EXT-B: 3.0pt/5.0pt",
        "! Font \\a has only 8 fontdimen parameters.",
        "EXT-A2: 0.0pt",
    ] {
        assert!(log.contains(expected), "missing {expected:?}:\n{log}");
    }
    let _ = fs::remove_dir_all(&dir);
}

/// Permanent repro from `/tmp/param-review-crosscase/REVIEW.md`: the
/// interword glue cache belongs to each font, so writing the shared
/// `\fontdimen2` through the base font changes the alias's parameter read
/// but not its already cached spacing.  A same-value write through the
/// alias itself is still a write and invalidates only that font's cache.
#[test]
fn base_font_parameter_write_keeps_expanded_alias_cached_spacing() {
    let dir = temp_dir("font-glue-alias");
    fs::copy(prelude(), dir.join("prelude.tex")).expect("prelude");
    fs::write(
        dir.join("build.tex"),
        "\\input prelude\n\
         \\font\\a=cmr10\n\
         \\pdffontexpand\\a 20 20 5 autoexpand\n\
         \\dump\n",
    )
    .expect("build source");
    let out = run(
        &dir,
        &["-ini", "-etex", "-interaction=nonstopmode", "build.tex"],
    );
    assert!(
        out.status.success(),
        "format build failed:\n{}",
        String::from_utf8_lossy(&out.stderr)
    );

    fs::write(
        dir.join("load.tex"),
        "\\font\\ex=cmr10+20\n\
         \\setbox0=\\hbox{\\ex x x}\\message{CACHED=\\the\\wd0}\n\
         \\fontdimen2\\a=7pt\n\
         \\message{PARAM=\\the\\fontdimen2\\ex}\n\
         \\setbox0=\\hbox{\\ex x x}\\message{OTHER-WRITE=\\the\\wd0}\n\
         \\fontdimen2\\ex=\\fontdimen2\\ex\n\
         \\setbox0=\\hbox{\\ex x x}\\message{OWN-WRITE=\\the\\wd0}\n\
         \\end\n",
    )
    .expect("load source");
    let out = run(
        &dir,
        &[
            "-etex",
            "-interaction=nonstopmode",
            "-fmt=build",
            "load.tex",
        ],
    );
    assert!(
        out.status.success(),
        "format load failed:\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let log = fs::read_to_string(dir.join("load.log")).expect("load log");
    for expected in [
        "CACHED=14.10005pt",
        "PARAM=7.0pt",
        "OTHER-WRITE=14.10005pt",
        "OWN-WRITE=17.76672pt",
    ] {
        assert!(log.contains(expected), "missing {expected:?}:\n{log}");
    }
    assert!(
        !log.lines().any(|line| line.starts_with('!')),
        "unexpected TeX error:\n{log}"
    );
    let _ = fs::remove_dir_all(&dir);
}

/// pdfTeX dumps `font_glue[k]` (`pdftex.web:33128`), so a cache populated
/// before `\dump` must still decide the base font's spacing after load even
/// though a later alias write changed the shared parameter words.  The
/// expanded variant created after load starts from that dumped cache but a
/// write through it invalidates only its own entry.
#[test]
fn font_glue_cache_populated_before_dump_survives_load() {
    let dir = temp_dir("font-glue-dump");
    fs::copy(prelude(), dir.join("prelude.tex")).expect("prelude");
    fs::write(
        dir.join("build.tex"),
        "\\input prelude\n\
         \\font\\a=cmr10\n\
         \\pdffontexpand\\a 20 20 5 autoexpand\n\
         \\setbox0=\\hbox{\\a x x}\\message{BUILD-CACHE=\\the\\wd0}\n\
         \\dump\n",
    )
    .expect("build source");
    let out = run(
        &dir,
        &["-ini", "-etex", "-interaction=nonstopmode", "build.tex"],
    );
    assert!(
        out.status.success(),
        "format build failed:\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let build_log = fs::read_to_string(dir.join("build.log")).expect("build log");
    assert!(
        build_log.contains("BUILD-CACHE=13.88893pt"),
        "cache was not populated before the dump:\n{build_log}"
    );

    fs::write(
        dir.join("load.tex"),
        "\\font\\ex=cmr10+20\n\
         \\fontdimen2\\ex=7pt\n\
         \\setbox0=\\hbox{\\a x x}\\message{PERSIST-A=\\the\\wd0}\n\
         \\setbox0=\\hbox{\\ex x x}\\message{EX-NEW=\\the\\wd0}\n\
         \\end\n",
    )
    .expect("load source");
    let out = run(
        &dir,
        &[
            "-etex",
            "-interaction=nonstopmode",
            "-fmt=build",
            "load.tex",
        ],
    );
    assert!(
        out.status.success(),
        "format load failed:\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let log = fs::read_to_string(dir.join("load.log")).expect("load log");
    for expected in ["PERSIST-A=13.88893pt", "EX-NEW=17.76672pt"] {
        assert!(log.contains(expected), "missing {expected:?}:\n{log}");
    }
    assert!(
        !log.lines().any(|line| line.starts_with('!')),
        "unexpected TeX error:\n{log}"
    );
    let _ = fs::remove_dir_all(&dir);
}

/// The cached specification carries width, stretch and shrink from the
/// values at first use.  Parameter 7 (`\fontdimen7`, the extra sentence
/// space) is deliberately not cached and is read from `param_base` at each
/// use.  A nonzero `\spaceskip`/`\xspaceskip` bypasses the cache without
/// overwriting it.
#[test]
fn font_glue_cache_tracks_stretch_shrink_extra_space_and_skip_overrides() {
    let dir = temp_dir("font-glue-profile");
    fs::copy(prelude(), dir.join("prelude.tex")).expect("prelude");
    fs::write(
        dir.join("build.tex"),
        "\\input prelude\n\
         \\font\\a=cmr10\n\
         \\pdffontexpand\\a 20 20 5 autoexpand\n\
         \\dump\n",
    )
    .expect("build source");
    let out = run(
        &dir,
        &["-ini", "-etex", "-interaction=nonstopmode", "build.tex"],
    );
    assert!(
        out.status.success(),
        "format build failed:\n{}",
        String::from_utf8_lossy(&out.stderr)
    );

    fs::write(
        dir.join("load.tex"),
        "\\font\\ex=cmr10+20\n\
         \\setbox0=\\hbox{\\ex x x}\\message{CACHED=\\the\\wd0}\n\
         \\message{READ=\\the\\fontdimen2\\ex/\\the\\fontdimen3\\ex/\\the\\fontdimen4\\ex}\n\
         \\fontdimen6\\a=20pt\n\
         \\setbox0=\\hbox{\\ex x x}\\message{QUAD-WRITE=\\the\\wd0}\n\
         \\fontdimen2\\a=7pt \\fontdimen3\\a=100pt \\fontdimen4\\a=50pt\n\
         \\setbox0=\\hbox{\\ex x x}\\message{OTHER=\\the\\wd0}\n\
         \\setbox0=\\hbox to 20pt{\\ex x x}\\message{SPREAD=\\the\\wd0}\n\
         \\setbox0=\\hbox to 10pt{\\ex x x}\\message{SHRUNK=\\the\\wd0}\n\
         \\fontdimen7\\a=11pt\n\
         \\sfcode`\\.=3000\n\
         \\setbox0=\\hbox{\\ex x. x}\\message{SENT11=\\the\\wd0}\n\
         \\fontdimen7\\a=0pt\n\
         \\setbox0=\\hbox{\\ex x. x}\\message{SENT0=\\the\\wd0}\n\
         \\spaceskip=5pt plus 2pt minus 1pt\n\
         \\setbox0=\\hbox{\\ex x x}\\message{SPACESKIP=\\the\\wd0}\n\
         \\spaceskip=0pt\n\
         \\setbox0=\\hbox{\\ex x x}\\message{AFTER-SPACESKIP=\\the\\wd0}\n\
         \\xspaceskip=6pt plus 1pt\n\
         \\setbox0=\\hbox{\\ex x. x}\\message{XSKIP=\\the\\wd0}\n\
         \\setbox0=\\hbox{\\ex x x}\\message{AFTER-XSKIP=\\the\\wd0}\n\
         \\xspaceskip=0pt\n\
         \\fontdimen2\\ex=\\fontdimen2\\ex \\fontdimen3\\ex=\\fontdimen3\\ex \\fontdimen4\\ex=\\fontdimen4\\ex\n\
         \\setbox0=\\hbox to 20pt{\\ex x x}\\message{SPREAD2=\\the\\wd0}\n\
         \\setbox0=\\hbox to 10pt{\\ex x x}\\message{SHRUNK2=\\the\\wd0}\n\
         \\setbox0=\\hbox{\\ex x x}\\message{OWN=\\the\\wd0}\n\
         \\setbox0=\\hbox{\\ex x. x}\\message{SENT-OWN=\\the\\wd0}\n\
         \\end\n",
    )
    .expect("load source");
    let out = run(
        &dir,
        &[
            "-etex",
            "-interaction=nonstopmode",
            "-fmt=build",
            "load.tex",
        ],
    );
    assert!(
        out.status.success(),
        "format load failed:\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let log = fs::read_to_string(dir.join("load.log")).expect("load log");
    for expected in [
        "CACHED=14.10005pt",
        "READ=3.33333pt/1.66666pt/1.11111pt",
        "QUAD-WRITE=14.10005pt",
        "OTHER=14.10005pt",
        "SPREAD=20.0pt",
        "SHRUNK=10.0pt",
        "SENT11=27.9334pt",
        "SENT0=16.9334pt",
        "SPACESKIP=15.76672pt",
        "AFTER-SPACESKIP=14.10005pt",
        "XSKIP=19.60007pt",
        "AFTER-XSKIP=14.10005pt",
        "SPREAD2=20.0pt",
        "SHRUNK2=10.0pt",
        "OWN=17.76672pt",
        "SENT-OWN=20.60007pt",
    ] {
        assert!(log.contains(expected), "missing {expected:?}:\n{log}");
    }
    // Before the self-writes the cached stretch/shrink are still the small
    // original values, so both fixed-width boxes are underfull/overfull.
    // After the self-write invalidates the cache the widened values cover
    // both targets silently.
    assert!(
        log.contains("Underfull \\hbox (badness 4429)"),
        "cached stretch was not used:\n{log}"
    );
    assert!(
        log.contains("Overfull \\hbox (2.98894pt too wide)"),
        "cached shrink was not used:\n{log}"
    );
    assert_eq!(
        log.matches("Underfull \\hbox").count(),
        1,
        "unexpected underfull diagnostics:\n{log}"
    );
    assert_eq!(
        log.matches("Overfull \\hbox").count(),
        1,
        "unexpected overfull diagnostics:\n{log}"
    );
    assert!(
        !log.lines().any(|line| line.starts_with('!')),
        "unexpected TeX error:\n{log}"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn reload_restores_state_and_prints_preloaded_banner() {
    let dir = temp_dir("reload");
    build_small_format(&dir);
    fs::write(
        dir.join("use.tex"),
        "\\message{\\hello}\\message{COUNT=\\the\\count5}\\message{\\fontname\\f}\\end\n",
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
    assert!(log.contains("COUNT=42"), "restored count differs:\n{log}");
    assert!(log.contains("cmr10"));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn loaded_format_runs_everyjob_before_main_input() {
    // tex.web §1029: main_control starts with the format's \everyjob token
    // list.  LaTeX relies on that one-shot hook to restore the UTF-8 active
    // character macros that latex.ltx deliberately leaves as \string while
    // the format is dumped.
    let dir = temp_dir("everyjob");
    fs::copy(prelude(), dir.join("prelude.tex")).expect("prelude");
    fs::write(
        dir.join("fmtbuild.tex"),
        "\\input prelude\n\
         \\pdfoutput=1\n\
         \\def\\jobmacro{SAVED}\n\
         \\let\\jobrestore\\jobmacro\n\
         \\def\\jobmacro{CLOBBERED}\n\
         \\everyjob{\\let\\jobmacro\\jobrestore}\n\
         \\message{BUILD=\\jobmacro}\n\
         \\dump\n",
    )
    .expect("build source");
    let out = run(
        &dir,
        &["-ini", "-etex", "-interaction=nonstopmode", "fmtbuild.tex"],
    );
    assert!(out.status.success(), "format build failed");
    let build_log = fs::read_to_string(dir.join("fmtbuild.log")).expect("build log");
    assert!(
        build_log.contains("BUILD=CLOBBERED"),
        "the dump state was not clobbered:\n{build_log}"
    );

    fs::write(
        dir.join("use.tex"),
        "\\message{JOB=\\jobmacro}\\message{MEANING=\\meaning\\jobmacro}\\end\n",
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
        log.contains("JOB=SAVED"),
        "\\everyjob did not run before the main input:\n{log}"
    );
    assert!(
        log.contains("MEANING=macro:->SAVED"),
        "the everyjob restoration did not persist:\n{log}"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn format_load_keeps_pdfmatch_alias_and_resets_capture_state() {
    let dir = temp_dir("pdfmatch-reload");
    fs::copy(prelude(), dir.join("prelude.tex")).expect("prelude");
    fs::write(
        dir.join("fmtbuild.tex"),
        "\\input prelude\n\\let\\mymatch\\pdfmatch\n\\let\\mylast\\pdflastmatch\n\\dump\n",
    )
    .expect("format source");
    let out = run(
        &dir,
        &["-ini", "-etex", "-interaction=nonstopmode", "fmtbuild.tex"],
    );
    assert!(out.status.success(), "format build failed");

    fs::write(
        dir.join("use.tex"),
        "\\message{MEANING=\\meaning\\mymatch}\n\
         \\message{FRESH=\\mylast0}\n\
         \\message{MATCH=\\mymatch{(a)(b)}{xaby}}\n\
         \\message{ONE=\\mylast1}\n\
         \\message{TWO=\\mylast2}\n\
         \\end\n",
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
        log.contains("MEANING=\\pdfmatch"),
        "aliased primitive meaning was not restored:\n{log}"
    );
    assert!(
        log.contains("FRESH=-1->"),
        "capture statics must be fresh after format load:\n{log}"
    );
    assert!(log.contains("MATCH=1"), "aliased \\pdfmatch failed:\n{log}");
    assert!(log.contains("ONE=1->a"), "group 1 capture differs:\n{log}");
    assert!(log.contains("TWO=2->b"), "group 2 capture differs:\n{log}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn format_load_reinitializes_metadata_start_epoch_from_current_environment() {
    let dir = temp_dir("epoch-reload");
    fs::copy(prelude(), dir.join("prelude.tex")).expect("prelude");
    fs::write(
        dir.join("fmtbuild.tex"),
        "\\input prelude\n\\pdfoutput=1\n\\year=1901\\month=2\\day=3\\time=4\n\\dump\n",
    )
    .expect("format source");
    let out = run_env(
        &dir,
        &["-ini", "-etex", "-interaction=nonstopmode", "fmtbuild.tex"],
        &[
            ("SOURCE_DATE_EPOCH", "0"),
            ("FORCE_SOURCE_DATE", "1"),
            ("TZ", "UTC"),
        ],
    );
    assert!(out.status.success(), "format build failed");

    fs::write(
        dir.join("use.tex"),
        "\\message{CD=\\pdfcreationdate}\n\
         \\message{DATE=\\the\\year/\\the\\month/\\the\\day/\\the\\time}\n\
         \\shipout\\hbox{\\vrule width10pt height10pt}\\end\n",
    )
    .expect("use source");
    let out = run_env(
        &dir,
        &[
            "-etex",
            "-interaction=nonstopmode",
            "-fmt=fmtbuild",
            "use.tex",
        ],
        &[
            ("SOURCE_DATE_EPOCH", "86400"),
            ("FORCE_SOURCE_DATE", "1"),
            ("TZ", "UTC"),
        ],
    );
    assert!(
        out.status.success(),
        "format load with a new epoch failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let log = fs::read_to_string(dir.join("use.log")).expect("use log");
    assert!(
        log.contains("CD=D:19700102000000Z"),
        "loaded state kept the dump-time start epoch:\n{log}"
    );
    assert!(
        log.contains("DATE=1970/1/2/0"),
        "loaded date parameters kept dump-time values:\n{log}"
    );
    let pdf = fs::read(dir.join("use.pdf")).expect("use PDF");
    assert!(
        pdf.windows(b"/CreationDate (D:19700102000000Z)".len())
            .any(|window| window == b"/CreationDate (D:19700102000000Z)"),
        "loaded Info did not use the load-time epoch"
    );
    let expected_id = lrs_vm::pdfutil::md5_hex(b"D:19700102000000Zuse.pdf");
    let id_hex = String::from_utf8_lossy(&expected_id).into_owned();
    let marker = format!("/ID [<{}> <{}>]", id_hex, id_hex);
    assert!(
        pdf.windows(marker.len())
            .any(|window| window == marker.as_bytes()),
        "loaded default /ID did not hash the load-time start-time string and output name"
    );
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
    assert!(
        log.lines()
            .next()
            .unwrap_or("")
            .contains("preloaded format=fmtbuild")
    );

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
    assert_eq!(
        out.status.code(),
        Some(1),
        "recovered \\patterns error must exit 1"
    );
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
    assert_eq!(
        out.status.code(),
        Some(1),
        "recovered late-\\patterns error must exit 1"
    );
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
        stderr.contains("has format version 2, expected 31 or 32"),
        "unexpected version diagnostic: {stderr}"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn previous_combined_format_versions_are_rejected() {
    // Schema 31 adds the dumped per-font interword glue cache; schema 30
    // added the persistent font-parameter table pool, schema 29 the
    // serialized MarginKern node and schema 28 the special-whatsit late flag.
    // Every earlier header must be rejected rather than misread under the
    // new field layout.
    let dir = temp_dir("combined-versions");
    for version in 0u32..=30 {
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
            stderr.contains(&format!("has format version {version}, expected 31 or 32")),
            "unexpected version {version} diagnostic: {stderr}"
        );
    }
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn corrupt_saved_refxform_id_is_a_typed_load_failure_not_a_panic() {
    // Build two otherwise identical genuine formats whose only early
    // difference is one persisted \pdfrefxform object id (1 vs 2), exactly as
    // the scoped review located byte 84627 in its retained repro.  Patching
    // that id to zero must be rejected during load validation, before any
    // shipout can index the slot.
    let dir = temp_dir("corrupt-form-ref");
    fs::copy(prelude(), dir.join("prelude.tex")).expect("prelude");
    let build = |reference: i32, saved: &str| {
        fs::write(
            dir.join("build.tex"),
            format!(
                "\\input prelude\n\
                 \\pdfoutput=1 \\pdfobjcompresslevel=0 \\pdfcompresslevel=0\n\
                 \\pdfpagewidth=200pt \\pdfpageheight=120pt\n\
                 \\pdfhorigin=10pt \\pdfvorigin=10pt\n\
                 \\setbox0=\\hbox{{\\vrule width3pt height4pt}}\\pdfxform0\n\
                 \\setbox0=\\hbox{{\\vrule width3pt height4pt}}\\pdfxform0\n\
                 \\setbox0=\\hbox{{\\pdfrefxform{reference}}}\\pdfxform0\n\
                 \\dump\n"
            ),
        )
        .expect("build source");
        let out = run(
            &dir,
            &["-ini", "-etex", "-interaction=nonstopmode", "build.tex"],
        );
        assert!(
            out.status.success(),
            "form format build failed:\n{}\n{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        let bytes = fs::read(dir.join("build.lfmt")).expect("format file");
        fs::write(dir.join(saved), &bytes).expect("saved format");
        bytes
    };
    let first = build(1, "first.lfmt");
    let second = build(2, "second.lfmt");
    let differing: Vec<usize> = first
        .iter()
        .zip(second.iter())
        .enumerate()
        .filter_map(|(index, (a, b))| (a != b).then_some(index))
        .collect();
    let offset = *differing.first().expect("the reference id must differ");
    assert_eq!(&first[offset..offset + 4], &1u32.to_le_bytes());
    assert_eq!(&second[offset..offset + 4], &2u32.to_le_bytes());
    let mut bad = first;
    bad[offset..offset + 4].copy_from_slice(&0u32.to_le_bytes());
    fs::write(dir.join("bad.lfmt"), bad).expect("corrupt format");
    fs::write(
        dir.join("load.tex"),
        "\\shipout\\hbox{\\pdfrefxform3}\\end\n",
    )
    .expect("load source");

    let out = run(
        &dir,
        &["-etex", "-interaction=nonstopmode", "-fmt=bad", "load.tex"],
    );
    assert!(!out.status.success(), "corrupt form reference was accepted");
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.contains("bad format data")
            && stderr.contains("form reference")
            && stderr.contains("null object"),
        "unexpected corrupt-reference diagnostic: {stderr}"
    );
    assert!(
        !stderr.contains("panicked") && !stderr.contains("RUST_BACKTRACE"),
        "corrupt reference panicked the host: {stderr}"
    );
    assert!(
        !dir.join("load.pdf").exists(),
        "corrupt saved form graph wrote a PDF"
    );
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

/// Diagnostic gate for a genuine pdfLaTeX format built by `lrs-vm`.
/// Run explicitly:
/// `LRS_REAL_FORMAT=/path/pdflatex.lfmt cargo test -p lrs-vm --test format
///  actual_real_format_map_and_primitives -- --ignored --nocapture`
#[test]
#[ignore = "requires LRS_REAL_FORMAT pointing at a genuine .lfmt"]
fn actual_real_format_map_and_primitives() {
    use lrs_vm::tounicode::GlyphUnicodeValue;

    let path = std::env::var("LRS_REAL_FORMAT").expect("set LRS_REAL_FORMAT");
    let mut vm =
        lrs_vm::Vm::new(lrs_vm::cmd::NONSTOP_MODE, true).expect("test startup environment");
    vm.load_format(&path).expect("load real format");

    let mut numeric = 0usize;
    let mut raw = 0usize;
    let mut undefined = 0usize;
    let mut tfm_keys = 0usize;
    for (key, value) in vm.pdf.glyph_to_unicode.entries() {
        if key.starts_with(b"tfm:") {
            tfm_keys += 1;
        }
        match value {
            GlyphUnicodeValue::Numeric(_) => numeric += 1,
            GlyphUnicodeValue::RawHex(_) => raw += 1,
            GlyphUnicodeValue::Undefined => undefined += 1,
        }
    }
    let total = vm.pdf.glyph_to_unicode.len();
    eprintln!(
        "real-format glyph map: {total} unique entries ({numeric} numeric, {raw} raw, \
         {undefined} undefined; {tfm_keys} tfm keys)"
    );
    assert_eq!(total, numeric + raw + undefined);
    assert_eq!(
        (total, numeric, raw, undefined, tfm_keys),
        (5617, 5404, 213, 0, 953),
        "pinned pdflatex glyph table changed"
    );

    for name in [
        b"leaders".as_slice(),
        b"cleaders",
        b"xleaders",
        b"shipout",
        b"unskip",
        b"unkern",
        b"unpenalty",
        b"tex_unskip:D",
        b"pdfmapfile",
        b"pdfmapline",
    ] {
        let cs = vm.eqtb.id_lookup(name);
        eprintln!(
            "primitive {}: {:?}",
            String::from_utf8_lossy(name),
            vm.eqtb.meaning(cs)
        );
    }
    let shipout = vm.eqtb.id_lookup(b"shipout");
    let leaders = vm.eqtb.id_lookup(b"leaders");
    assert!(!vm.eqtb.meaning(shipout).is_undefined());
    assert!(!vm.eqtb.meaning(leaders).is_undefined());
    for name in [
        b"unskip".as_slice(),
        b"unkern",
        b"unpenalty",
        b"tex_unskip:D",
        b"pdfmapfile",
        b"pdfmapline",
    ] {
        let cs = vm.eqtb.id_lookup(name);
        assert!(
            !vm.eqtb.meaning(cs).is_undefined(),
            "{} is undefined in the genuine pdflatex format",
            String::from_utf8_lossy(name)
        );
    }
}

/// End-to-end byte identity for a genuine pdflatex format: the loaded
/// format's `\everyjob` restores the UTF-8 active-character macros, and a
/// protected active character written to a file keeps its source byte.
/// Run explicitly with `--ignored` and `LRS_REAL_FORMAT`.  A schema-31
/// format lacks the printable footer, so its `\write` still uses ASCII
/// `^^xx` spellings for high bytes; use a fresh schema-32 format here.
#[test]
#[ignore = "requires LRS_REAL_FORMAT pointing at a genuine schema-32 .lfmt"]
fn real_format_writes_raw_utf8_bytes() {
    let path = std::env::var("LRS_REAL_FORMAT").expect("set LRS_REAL_FORMAT");
    let dir = temp_dir("real-format-utf8");
    fs::write(
        dir.join("raw.tex"),
        "\\documentclass{article}\n\
         \\usepackage[utf8]{inputenc}\n\
         \\usepackage[T1]{fontenc}\n\
         \\newwrite\\byteout\n\
         \\begin{document}\n\
         \\immediate\\openout\\byteout=bytes.txt\n\
         \\immediate\\write\\byteout{Oscar Täckström}\n\
         \\immediate\\closeout\\byteout\n\
         Oscar Täckström and Oscar T\\\"ackstr\\\"om.\n\
         \\end{document}\n",
    )
    .expect("raw UTF-8 source");
    let out = run(
        &dir,
        &[
            "-etex",
            "-interaction=nonstopmode",
            &format!("-fmt={path}"),
            "raw.tex",
        ],
    );
    assert!(
        out.status.success(),
        "real-format UTF-8 run failed:\n{}\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(
        fs::read(dir.join("bytes.txt")).expect("written bytes"),
        b"Oscar T\xc3\xa4ckstr\xc3\xb6m\n",
        "active UTF-8 bytes were recoded before the write"
    );
    let _ = fs::remove_dir_all(&dir);
}

fn copy_vf_fixture(dir: &Path) {
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("pdf")
        .join("m315-virtual-fonts.d");
    for entry in fs::read_dir(source).expect("VF fixture directory") {
        let entry = entry.expect("VF fixture entry");
        if entry.file_type().expect("VF fixture type").is_file() {
            fs::copy(entry.path(), dir.join(entry.file_name())).expect("copy VF fixture");
        }
    }
}

fn vf_pages() -> &'static str {
    "\\setbox0=\\hbox{\\outer ABZ}\\shipout\\box0\n\
     \\setbox0=\\hbox{\\nest ABZ}\\shipout\\box0\n"
}

#[test]
fn virtual_font_declarations_and_used_local_fonts_survive_dump_load() {
    let dir = temp_dir("vf-dump");
    fs::copy(prelude(), dir.join("prelude.tex")).expect("prelude");
    copy_vf_fixture(&dir);
    let oracle = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("pdf")
        .join("oracle")
        .join("m315-virtual-fonts.pdf");
    let setup = "\\input prelude\n\
                 \\pdfoutput=1 \\pdfcompresslevel=0 \\pdfobjcompresslevel=0\n\
                 \\font\\outer=m315outer\n\
                 \\font\\nest=m315nest\n";

    // Dump before either virtual font has been used.  The VF mapping is
    // runtime-only; the loaded run parses both VFs on first use and installs
    // their local cmr10 record.
    fs::write(dir.join("before.tex"), format!("{setup}\\dump\n")).expect("before source");
    let out = run(
        &dir,
        &["-ini", "-etex", "-interaction=nonstopmode", "before.tex"],
    );
    assert!(out.status.success(), "before-use format build failed");
    fs::write(dir.join("before-use.tex"), format!("{}\\end\n", vf_pages())).expect("before-use source");
    let out = run(
        &dir,
        &[
            "-etex",
            "-interaction=nonstopmode",
            "-fmt=before",
            "before-use.tex",
        ],
    );
    assert!(
        out.status.success(),
        "before-use format load failed:\n{}\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    let verify = Command::new("python3")
        .arg(
            PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../..")
                .join("scripts")
                .join("pdf-verify.py"),
        )
        .arg(dir.join("before-use.pdf"))
        .arg(&oracle)
        .output()
        .expect("verify before-use PDF");
    assert!(
        verify.status.success(),
        "before-use loaded PDF differs:\n{}\n{}",
        String::from_utf8_lossy(&verify.stdout),
        String::from_utf8_lossy(&verify.stderr)
    );

    // Dump after the first shipout created local physical font records.  The
    // source dumps font_info but not the vf_* C arrays: the loaded run starts
    // with an empty VF cache, reparses the packets, and `tfm_lookup` reuses
    // the restored local font record rather than creating a second one.
    fs::write(
        dir.join("after.tex"),
        format!("{setup}{}\\dump\n", vf_pages()),
    )
    .expect("after-use source");
    let out = run(
        &dir,
        &["-ini", "-etex", "-interaction=nonstopmode", "after.tex"],
    );
    assert!(out.status.success(), "after-use format build failed");
    let bytes = fs::read(dir.join("after.lfmt")).expect("after-use format");
    assert_eq!(
        u32::from_le_bytes(bytes[8..12].try_into().unwrap()),
        32,
        "VF execution is runtime-only; schema must remain 32"
    );
    fs::write(dir.join("after-use.tex"), format!("{}\\end\n", vf_pages())).expect("after-use source");
    let out = run(
        &dir,
        &[
            "-etex",
            "-interaction=nonstopmode",
            "-fmt=after",
            "after-use.tex",
        ],
    );
    assert!(
        out.status.success(),
        "after-use format load failed:\n{}\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    let log = fs::read_to_string(dir.join("after-use.log")).expect("after-use log");
    assert!(
        !log.lines().any(|line| line.starts_with('!')),
        "after-use loaded run reported an error:\n{log}"
    );
    let verify = Command::new("python3")
        .arg(
            PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../..")
                .join("scripts")
                .join("pdf-verify.py"),
        )
        .arg(dir.join("after-use.pdf"))
        .arg(&oracle)
        .output()
        .expect("verify after-use PDF");
    assert!(
        verify.status.success(),
        "after-use loaded PDF differs:\n{}\n{}",
        String::from_utf8_lossy(&verify.stdout),
        String::from_utf8_lossy(&verify.stderr)
    );
    let _ = fs::remove_dir_all(&dir);
}
