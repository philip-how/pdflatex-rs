//! Genuine e-TeX `\middle` delimiter gate on a real paper expression.
//!
//! The committed `tests/fixtures/etex-middle-delimiters/main.tex` is the
//! minimal extraction of arXiv:2401.01700 source line 772 (the `physics`
//! package's `\bra{...}\ket{...}`, which expands to
//! `\left\langle ... \middle\vert ... \right\rangle`) plus ordinary
//! `\left`/`\right` controls, multiple/nested middles, invisible `.`, styles,
//! scripts, operator limits and generalized fractions.  `oracle.pdf` is the
//! pinned pdfLaTeX 3.141592653-2.6-1.40.29 (TeX Live 2026) output for that
//! byte-identical source.
//!
//! This test needs a genuine `.lfmt` built by this engine (a format without
//! `\middle` must stay without it), so it is ignored in normal runs:
//!
//! ```text
//! LRS_REAL_FORMAT=/path/pdflatex.lfmt \
//! cargo test -p pdflatex-rs --test etex_middle -- --ignored --nocapture
//! ```
//!
//! The engine never runs pdfTeX.  `scripts/pdf-verify.py` checks page count,
//! MediaBox, decompressed content streams and the 144 dpi raster;
//! `scripts/pdf-fonts.py` checks font identity, Widths, Differences,
//! ToUnicode and embedded-program facts.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const SOURCE: &str = include_str!("fixtures/etex-middle-delimiters/main.tex");
const BRAKET_SOURCE: &str = include_str!("fixtures/etex-middle-delimiters/braket.tex");
const ORACLE: &str = "tests/fixtures/etex-middle-delimiters/oracle.pdf";
const BRAKET_ORACLE: &str = "tests/fixtures/etex-middle-delimiters/braket-oracle.pdf";

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("repository root")
}

fn run_checker(script: &str, ours: &Path, oracle: &Path) {
    let out = Command::new("python3")
        .arg(repo_root().join("scripts").join(script))
        .arg(ours)
        .arg(oracle)
        .output()
        .expect("run checker");
    assert!(
        out.status.success(),
        "{script} failed:\n{}\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
#[ignore = "requires a genuine schema-33 pdflatex.lfmt with \\middle"]
fn real_pdflatex_middle_delimiters_match_gates() {
    probe(
        "middle",
        SOURCE,
        &PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(ORACLE),
    );
}

#[test]
#[ignore = "requires a genuine schema-33 pdflatex.lfmt with \\middle"]
fn real_pdflatex_braket_set_middle_matches_gates() {
    probe(
        "braket",
        BRAKET_SOURCE,
        &PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(BRAKET_ORACLE),
    );
}

fn probe(tag: &str, source: &str, oracle: &Path) {
    let format = std::env::var("LRS_REAL_FORMAT").expect("set LRS_REAL_FORMAT");
    let dir = std::env::temp_dir().join(format!("lrs-etex-middle-{tag}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.tex"), source).unwrap();

    let out = Command::new(env!("CARGO_BIN_EXE_pdflatex-rs"))
        .current_dir(&dir)
        .args([
            &format!("-fmt={format}"),
            "-interaction=nonstopmode",
            "main.tex",
        ])
        .output()
        .expect("run pdflatex-rs");
    let log = fs::read_to_string(dir.join("main.log")).unwrap();
    assert!(
        out.status.success(),
        "{tag}: engine exited non-zero:\n{}\n{log}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(
        !log.lines().any(|line| line.starts_with("! ")),
        "{tag}: middle-delimiter source reported a TeX error:\n{log}"
    );
    assert!(
        log.contains("ETEX-MIDDLE-DEFINED=YES"),
        "{tag}: the loaded format does not define \\middle:\n{log}"
    );
    let pdf = dir.join("main.pdf");
    assert!(pdf.is_file(), "{tag}: no PDF written");
    run_checker("pdf-verify.py", &pdf, oracle);
    run_checker("pdf-fonts.py", &pdf, oracle);
    let _ = fs::remove_dir_all(&dir);
}
