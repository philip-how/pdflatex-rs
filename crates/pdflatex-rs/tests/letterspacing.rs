//! Genuine pdfTeX `\letterspacefont` / `\tagcode` acceptance.
//!
//! The expected scalar values and the single-face PDF shape are pinned from
//! the official pdfTeX 1.40.29 / TeX Live 2026 oracle (probe sources and raw
//! output in `docs/trial/letterspacing-source-contract-2026-11-13/` and the
//! follow-up probe transcript in
//! `docs/trial/letterspacing-2026-11-13/`).  These tests never invoke pdfTeX;
//! the live differential was run once and its exact numbers are asserted
//! here.  A separate ignored oracle test compares against `LRS_PDFTEX`.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn prelude() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/trace/prelude.tex")
}

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("lrs-letter-spacing-{tag}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("temp dir");
    dir
}

fn run(dir: &Path, name: &str, args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_pdflatex-rs"))
        .current_dir(dir)
        .args(args)
        .arg(format!("{name}.tex"))
        .output()
        .expect("run pdflatex-rs")
}

fn log(dir: &Path, name: &str) -> String {
    fs::read_to_string(dir.join(format!("{name}.log"))).unwrap_or_default()
}

/// Exact oracle values from p8.tex run with pinned pdfTeX 1.40.29:
/// - zero tracking names the font `cmr100ls` (no '+'),
/// - e=1/-1 move every width by round(10pt/1000),
/// - counts clamp to +/-1000,
/// - the fresh TFM keeps fontdimen2/6, and a prior base `\fontdimen6` change
///   does not leak into the new font, while its own changes stay private.
#[test]
fn letterspacefont_construction_matches_pdftex_scalars() {
    let dir = temp_dir("scalars");
    fs::copy(prelude(), dir.join("prelude.tex")).expect("prelude");
    fs::write(
        dir.join("probe.tex"),
        "\\input prelude\n\
         \\font\\base=cmr10\n\
         \\letterspacefont\\z\\base 0\n\
         \\letterspacefont\\one\\base 1\n\
         \\letterspacefont\\neg\\base -1\n\
         \\letterspacefont\\hi\\base 1001\n\
         \\letterspacefont\\lo\\base -1001\n\
         \\setbox0=\\hbox{\\base A}\\setbox1=\\hbox{\\z A}\\setbox2=\\hbox{\\one A}\n\
         \\setbox3=\\hbox{\\neg A}\\setbox4=\\hbox{\\hi A}\\setbox5=\\hbox{\\lo A}\n\
         \\message{LSNAMES=[\\fontname\\z][\\fontname\\one][\\fontname\\neg][\\fontname\\hi][\\fontname\\lo]}\n\
         \\message{LSWIDTHS=[\\the\\wd0][\\the\\wd1][\\the\\wd2][\\the\\wd3][\\the\\wd4][\\the\\wd5]}\n\
         \\message{LSFDS=[\\the\\fontdimen2\\one][\\the\\fontdimen6\\one]}\n\
         \\fontdimen6\\base=20pt\n\
         \\letterspacefont\\mut\\base 100\n\
         \\setbox6=\\hbox{\\mut A}\n\
         \\message{LSMUT=[\\fontname\\mut][\\the\\wd6][\\the\\fontdimen2\\mut][\\the\\fontdimen6\\mut][\\the\\fontdimen6\\base]}\n\
         \\fontdimen2\\mut=7pt\n\
         \\message{LSMUT2=[\\the\\fontdimen2\\mut][\\the\\fontdimen2\\base]}\n\
         \\end\n",
    )
    .expect("probe source");
    let out = run(
        &dir,
        "probe",
        &["-ini", "-etex", "-interaction=nonstopmode"],
    );
    let probe_log = log(&dir, "probe");
    assert!(
        out.status.success(),
        "probe failed:\n{}\n{}",
        String::from_utf8_lossy(&out.stderr),
        probe_log
    );
    assert!(
        probe_log.contains("LSNAMES=[cmr100ls][cmr10+1ls][cmr10-1ls][cmr10+1000ls][cmr10-1000ls]"),
        "{probe_log}"
    );
    assert!(
        probe_log
            .contains("LSWIDTHS=[7.50002pt][7.50002pt][7.51001pt][7.49002pt][17.50003pt][-2.5pt]"),
        "{probe_log}"
    );
    assert!(
        probe_log.contains("LSFDS=[3.33333pt][10.00002pt]"),
        "{probe_log}"
    );
    assert!(
        probe_log.contains("LSMUT=[cmr10+100ls][8.50002pt][3.33333pt][10.00002pt][20.0pt]"),
        "{probe_log}"
    );
    assert!(
        probe_log.contains("LSMUT2=[7.0pt][3.33333pt]"),
        "{probe_log}"
    );
    let _ = fs::remove_dir_all(&dir);
}

/// Oracle p2/p6: tagcode `f=-1` turns the ligature tag into 0, a second
/// read stays 0, the base font stays 1, an invalid character yields -1,
/// `nolig` clears the base ligature tag of a fresh font, and the mutation
/// ignores grouping.  Before/after widths are the pinned CMR10 values.
#[test]
fn tagcode_and_nolig_follow_source_meaning() {
    let dir = temp_dir("tagcode");
    fs::copy(prelude(), dir.join("prelude.tex")).expect("prelude");
    fs::write(
        dir.join("probe.tex"),
        "\\input prelude\n\
         \\font\\base=cmr10\n\
         \\letterspacefont\\ls\\base 100\n\
         \\setbox0=\\hbox{\\base ffi}\\setbox1=\\hbox{\\ls ffi}\n\
         \\message{LSTAG0=[\\the\\tagcode\\base `f][\\the\\tagcode\\ls `f][\\the\\wd0][\\the\\wd1]}\n\
         \\tagcode\\ls`f=-1\n\
         \\setbox2=\\hbox{\\base ffi}\\setbox3=\\hbox{\\ls ffi}\n\
         \\message{LSTAG1=[\\the\\tagcode\\ls `f][\\the\\tagcode\\ls `A][\\the\\tagcode\\ls 200][\\the\\wd2][\\the\\wd3]}\n\
         \\letterspacefont\\nol\\base 100 nolig\n\
         \\message{LSNOLIG=[\\the\\tagcode\\nol `f][\\the\\tagcode\\base `f]}\n\
         {\\tagcode\\base`f=-1}\\message{LSTAGGROUP=[\\the\\tagcode\\base `f]}\n\
         \\end\n",
    )
    .expect("probe source");
    let out = run(
        &dir,
        "probe",
        &["-ini", "-etex", "-interaction=nonstopmode"],
    );
    let probe_log = log(&dir, "probe");
    assert!(
        out.status.success(),
        "probe failed:\n{}\n{}",
        String::from_utf8_lossy(&out.stderr),
        probe_log
    );
    assert!(
        probe_log.contains("LSTAG0=[1][1][8.33336pt][9.33336pt]"),
        "{probe_log}"
    );
    assert!(
        probe_log.contains("LSTAG1=[0][1][-1][8.33336pt][11.88893pt]"),
        "{probe_log}"
    );
    assert!(probe_log.contains("LSNOLIG=[0][1]"), "{probe_log}");
    assert!(probe_log.contains("LSTAGGROUP=[0]"), "{probe_log}");
    let _ = fs::remove_dir_all(&dir);
}

/// A letterspaced font must ship through the base font's one physical PDF
/// face: no `cmr10+100ls` resource/face, one Type 1 subtype/BaseFont, and
/// the expected glyphs in the content stream.
#[test]
fn letterspaced_pdf_reuses_the_base_face() {
    let dir = temp_dir("pdf");
    fs::copy(prelude(), dir.join("prelude.tex")).expect("prelude");
    fs::write(
        dir.join("probe.tex"),
        "\\input prelude\n\
         \\pdfoutput=1 \\pdfcompresslevel=0\n\
         \\font\\base=cmr10\n\
         \\letterspacefont\\ls\\base 100\n\
         \\tagcode\\ls`f=-1\n\
         \\shipout\\vbox{\\hbox{\\ls ff fi A B}}\n\
         \\end\n",
    )
    .expect("probe source");
    let out = run(
        &dir,
        "probe",
        &["-ini", "-etex", "-interaction=nonstopmode"],
    );
    let probe_log = log(&dir, "probe");
    assert!(
        out.status.success(),
        "probe failed:\n{}\n{}",
        String::from_utf8_lossy(&out.stderr),
        probe_log
    );
    let pdf = fs::read(dir.join("probe.pdf")).expect("PDF");
    let count = |needle: &[u8]| pdf.windows(needle.len()).filter(|w| *w == needle).count();
    assert_eq!(count(b"/Subtype /Type1"), 1, "one physical Type 1 face");
    assert_eq!(count(b"/BaseFont"), 1, "one base font resource");
    assert_eq!(
        count(b"/BaseFont /RGRBLM+CMR10"),
        1,
        "the base CMR10 subset, not a synthetic letterspaced face"
    );
    assert_eq!(count(b"cmr10+100ls") + count(b"CMR10+100LS"), 0);
    for glyph in [b"(f)", b"(i)", b"(A)", b"(B)"] {
        assert!(
            pdf.windows(glyph.len()).any(|w| w == glyph),
            "missing glyph {} in content stream",
            String::from_utf8_lossy(glyph)
        );
    }
    let _ = fs::remove_dir_all(&dir);
}

/// Repro from the focused review: `auto_expand_font` shares the base's
/// `char_base`, and `store_fmt_file` dumps the raw offsets.  A `\tagcode`
/// write after loading the small format must therefore be visible through
/// the preloaded `cmr10+20` record in both directions.
#[test]
fn automatic_expansion_tag_alias_survives_dump_and_load_both_ways() {
    let dir = temp_dir("tag-alias-format");
    fs::copy(prelude(), dir.join("prelude.tex")).expect("prelude");
    fs::write(
        dir.join("build.tex"),
        "\\input prelude\n\
         \\font\\base=cmr10\n\
         \\pdffontexpand\\base 20 20 5 autoexpand\n\
         \\dump\n",
    )
    .expect("build source");
    let out = run(
        &dir,
        "build",
        &["-ini", "-etex", "-interaction=nonstopmode"],
    );
    assert!(
        out.status.success(),
        "format build failed:\n{}",
        String::from_utf8_lossy(&out.stderr)
    );

    fs::write(
        dir.join("use.tex"),
        "\\font\\ex=cmr10+20\n\
         \\message{BEFORE=[\\the\\tagcode\\base`f][\\the\\tagcode\\ex`f]}\n\
         \\setbox0=\\hbox{\\ex ffi}\\message{WIDTH0=[\\the\\wd0]}\n\
         {\\tagcode\\base`f=-1}\n\
         \\message{AFTER=[\\the\\tagcode\\base`f][\\the\\tagcode\\ex`f]}\n\
         \\setbox0=\\hbox{\\ex ffi}\\message{WIDTH1=[\\the\\wd0]}\n\
         \\end\n",
    )
    .expect("use source");
    let out = run(
        &dir,
        "use",
        &["-etex", "-interaction=nonstopmode", "-fmt=build"],
    );
    let use_log = log(&dir, "use");
    assert!(
        out.status.success(),
        "use failed:\n{}\n{}",
        String::from_utf8_lossy(&out.stderr),
        use_log
    );
    assert!(
        use_log.contains("BEFORE=[1][1] WIDTH0=[8.50003pt]"),
        "{use_log}"
    );
    assert!(
        use_log.contains("AFTER=[0][0] WIDTH1=[9.06671pt]"),
        "{use_log}"
    );

    fs::write(
        dir.join("reverse.tex"),
        "\\font\\ex=cmr10+20\n\
         \\tagcode\\ex`f=-1\n\
         \\message{REVERSE=[\\the\\tagcode\\base`f][\\the\\tagcode\\ex`f]}\n\
         \\setbox0=\\hbox{\\base ffi}\\message{WIDTH=[\\the\\wd0]}\n\
         \\end\n",
    )
    .expect("reverse source");
    let out = run(
        &dir,
        "reverse",
        &["-etex", "-interaction=nonstopmode", "-fmt=build"],
    );
    let reverse_log = log(&dir, "reverse");
    assert!(
        out.status.success(),
        "reverse failed:\n{}\n{}",
        String::from_utf8_lossy(&out.stderr),
        reverse_log
    );
    assert!(
        reverse_log.contains("REVERSE=[0][0] WIDTH=[8.88893pt]"),
        "{reverse_log}"
    );
    let _ = fs::remove_dir_all(&dir);
}

/// Ordinary automatic expansion of an already-letterspaced font must
/// propagate through `vf_expand_local_fonts` and use the original physical
/// face.  The review's exact paragraph is pinned: one Type 1 program,
/// descriptor, Widths array and ToUnicode CMap, with the source's non-unit
/// horizontal `Tm` scaling.
#[test]
fn automatic_expansion_of_letterspaced_paragraph_uses_the_base_face() {
    let dir = temp_dir("auto-expand-pdf");
    fs::copy(prelude(), dir.join("prelude.tex")).expect("prelude");
    for (name, enable_base) in [
        ("auto-min", ""),
        ("auto-control", "\\pdffontexpand\\a 20 20 1 autoexpand\n"),
    ] {
        fs::write(
            dir.join(format!("{name}.tex")),
            format!(
                "\\input prelude\n\
                 \\pdfoutput=1 \\pdfcompresslevel=0\n\
                 \\pdfgentounicode=1\n\
                 \\pdfglyphtounicode{{a}}{{0061}}\n\
                 \\pdfglyphtounicode{{b}}{{0062}}\n\
                 \\pdfglyphtounicode{{g}}{{0067}}\n\
                 \\font\\a=cmr10\n\
                 {enable_base}\
                 \\letterspacefont\\b\\a 73\n\
                 \\pdffontexpand\\b 20 20 1 autoexpand\n\
                 \\pdfadjustspacing=2\n\
                 \\setbox0=\\vbox{{\\hsize=52pt \\parindent=0pt \\b alpha beta gamma\\par}}\n\
                 \\shipout\\box0 \\end\n"
            ),
        )
        .expect("probe source");
        let out = run(&dir, name, &["-ini", "-etex", "-interaction=nonstopmode"]);
        let probe_log = log(&dir, name);
        assert!(
            out.status.success(),
            "{name} failed:\n{}\n{}",
            String::from_utf8_lossy(&out.stderr),
            probe_log
        );
        let pdf = fs::read(dir.join(format!("{name}.pdf"))).expect("PDF");
        let count = |needle: &[u8]| pdf.windows(needle.len()).filter(|w| *w == needle).count();
        assert_eq!(count(b"/Subtype /Type1"), 1, "{name}: one Type 1 program");
        assert_eq!(count(b"/Type /FontDescriptor"), 1, "{name}: one descriptor");
        assert_eq!(count(b"/Widths"), 1, "{name}: one BaseWidths array");
        assert_eq!(count(b"/ToUnicode"), 1, "{name}: one CMap");
        assert_eq!(count(b"/BaseFont"), 1, "{name}: one BaseFont");
        assert!(
            pdf.windows(b"+CMR10".len()).any(|w| w == b"+CMR10"),
            "{name}: the physical CMR10 face"
        );
        assert_eq!(
            count(b"CMR10+"),
            0,
            "{name}: no synthetic letterspaced face"
        );
        assert_eq!(count(b"+73ls"), 0, "{name}: no synthetic name in resources");
        assert!(
            pdf.windows(b"0.981 0 0 1".len())
                .any(|w| w == b"0.981 0 0 1"),
            "{name}: automatic expansion must change the horizontal Tm"
        );
        assert!(
            pdf.windows(b"(a)-73(l)".len()).any(|w| w == b"(a)-73(l)"),
            "{name}: letterspacing must remain in the text operator"
        );
    }
    let _ = fs::remove_dir_all(&dir);
}

/// A nested `\letterspacefont` reads the suffixed base name as a fresh TFM,
/// which does not exist.  Both engines fail; do not invent a fallback.
#[test]
fn nested_letterspacefont_remains_a_source_lookup_failure() {
    let dir = temp_dir("nested");
    fs::copy(prelude(), dir.join("prelude.tex")).expect("prelude");
    fs::write(
        dir.join("probe.tex"),
        "\\input prelude\n\
         \\pdfoutput=1\n\
         \\font\\a=cmr10\n\
         \\letterspacefont\\b\\a 73\n\
         \\letterspacefont\\c\\b 73\n\
         \\shipout\\vbox{\\hbox{\\c A}}\n\
         \\end\n",
    )
    .expect("probe source");
    let out = run(
        &dir,
        "probe",
        &["-ini", "-etex", "-interaction=nonstopmode"],
    );
    assert!(
        !out.status.success(),
        "nested letterspacing must not succeed"
    );
    let probe_log = log(&dir, "probe");
    assert!(
        probe_log.contains("cmr10+73ls.tfm") || probe_log.contains("cmr10+73ls"),
        "expected the suffixed TFM lookup failure:\n{probe_log}"
    );
    let _ = fs::remove_dir_all(&dir);
}

/// Format dump/load keeps the font record (name, widths, params, tags) but,
/// exactly like pdfTeX, drops the runtime virtual mapping.  A later shipout
/// therefore cannot find the synthetic face; that typed failure is the
/// expected source lifetime, not a serialization feature to add.
#[test]
fn format_dump_keeps_metrics_and_tags_but_not_the_virtual_mapping() {
    let dir = temp_dir("format");
    fs::copy(prelude(), dir.join("prelude.tex")).expect("prelude");
    fs::write(
        dir.join("build.tex"),
        "\\input prelude\n\
         \\font\\base=cmr10\n\
         \\letterspacefont\\ls\\base 100\n\
         \\tagcode\\ls`f=-1\n\
         \\setbox0=\\hbox{\\ls ffi}\n\
         \\message{BUILD=[\\fontname\\ls][\\the\\wd0][\\the\\fontdimen2\\ls][\\the\\tagcode\\ls `f]}\n\
         \\dump\n",
    )
    .expect("format source");
    let out = run(
        &dir,
        "build",
        &["-ini", "-etex", "-interaction=nonstopmode"],
    );
    assert!(out.status.success(), "format build failed");
    assert!(
        log(&dir, "build").contains("BUILD=[cmr10+100ls][11.88893pt][3.33333pt][0]"),
        "{}",
        log(&dir, "build")
    );

    fs::write(
        dir.join("use.tex"),
        "\\message{LOAD=[\\fontname\\ls][\\the\\fontdimen2\\ls][\\the\\tagcode\\ls `f][\\the\\tagcode\\base `f]}\n\
         \\setbox0=\\hbox{\\ls ffi}\\message{LOADWD=\\the\\wd0}\n\
         \\pdfoutput=1\n\
         \\shipout\\vbox{\\hbox{\\ls ffi}}\n\
         \\end\n",
    )
    .expect("use source");
    let out = run(
        &dir,
        "use",
        &["-etex", "-interaction=nonstopmode", "-fmt=build"],
    );
    let use_log = log(&dir, "use");
    assert!(
        use_log.contains("LOAD=[cmr10+100ls][3.33333pt][0][1]"),
        "{use_log}"
    );
    assert!(use_log.contains("LOADWD=11.88893pt"), "{use_log}");
    assert!(
        !out.status.success(),
        "the runtime VF mapping must not load"
    );
    assert!(
        use_log.contains("missing font face for font 2")
            && use_log.contains("cmr10+100ls is not in pdftex.map"),
        "expected the source's post-load missing synthetic face:\n{use_log}"
    );
    assert!(!dir.join("use.pdf").exists());
    let _ = fs::remove_dir_all(&dir);
}
