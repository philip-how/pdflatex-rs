//! Real-format display-alignment probes: plain `eqnarray` and unmodified
//! amsmath `align`/`gather`/`cases`/`matrix`.
//!
//! These tests need a genuine `.lfmt` built by this engine and pinned
//! pdfLaTeX PDF oracles made from the same sources.  They are ignored in
//! normal runs; invoke explicitly:
//!
//! ```text
//! LRS_REAL_FORMAT=/path/pdflatex.lfmt \
//! LRS_EQNARRAY_ORACLE=/path/eqnarray-oracle.pdf \
//! LRS_AMSALIGN_ORACLE=/path/amsalign-oracle.pdf \
//! cargo test -p pdflatex-rs --test display_align -- --ignored --nocapture
//! ```
//!
//! The tests never run pdfTeX.  `scripts/pdf-verify.py` checks page count,
//! MediaBox, decompressed content streams and the 144 dpi raster;
//! `scripts/pdf-fonts.py` checks font identity, Widths, Differences,
//! ToUnicode and the embedded programs' observable facts.

#[path = "support/real_format.rs"]
mod real_format;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const EQNARRAY: &str = "\\documentclass{article}\n\
\\begin{document}\n\
\\begin{eqnarray}\n\
a &=& b+c\\\\\n\
d &=& e-f\n\
\\end{eqnarray}\n\
\\end{document}\n";

const AMSALIGN: &str = "\\documentclass{article}\n\
\\usepackage{amsmath}\n\
\\begin{document}\n\
\\begin{align}\n\
a &= b+c,\\\\\n\
d &= e-f.\n\
\\end{align}\n\
\\begin{gather}\n\
x+y=z\\\\\n\
u+v=w\n\
\\end{gather}\n\
\\begin{equation*}\n\
\\begin{cases}\n\
1 & x>0,\\\\\n\
0 & x\\le 0,\n\
\\end{cases}\n\
\\quad\n\
\\begin{matrix}\n\
a & b\\\\\n\
c & d\n\
\\end{matrix}\n\
\\end{equation*}\n\
\\end{document}\n";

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

fn probe(tag: &str, source: &str, oracle_pdf: &str) {
    let format = real_format::path();
    let dir = std::env::temp_dir().join(format!("lrs-display-align-{tag}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("article.tex"), source).unwrap();

    let out = Command::new(env!("CARGO_BIN_EXE_pdflatex-rs"))
        .current_dir(&dir)
        .args([
            &format!("-fmt={format}"),
            "-interaction=nonstopmode",
            "article.tex",
        ])
        .output()
        .expect("run pdflatex-rs");
    let log = fs::read_to_string(dir.join("article.log")).unwrap();
    assert!(
        out.status.success(),
        "{tag}: engine exited non-zero:\n{}\n{log}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(
        !log.lines().any(|line| line.starts_with("! ")),
        "{tag}: display alignment reported a TeX error:\n{log}"
    );
    let pdf = dir.join("article.pdf");
    assert!(pdf.is_file(), "{tag}: no PDF written");
    run_checker("pdf-verify.py", &pdf, Path::new(oracle_pdf));
    run_checker("pdf-fonts.py", &pdf, Path::new(oracle_pdf));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
#[ignore = "requires LRS_REAL_FORMAT and LRS_EQNARRAY_ORACLE"]
fn real_pdflatex_eqnarray_display_alignment_matches_gates() {
    let oracle = std::env::var("LRS_EQNARRAY_ORACLE").expect("set LRS_EQNARRAY_ORACLE");
    probe("eqnarray", EQNARRAY, &oracle);
}

#[test]
#[ignore = "requires LRS_REAL_FORMAT and LRS_AMSALIGN_ORACLE"]
fn real_pdflatex_amsmath_display_alignment_matches_gates() {
    let oracle = std::env::var("LRS_AMSALIGN_ORACLE").expect("set LRS_AMSALIGN_ORACLE");
    probe("amsalign", AMSALIGN, &oracle);
}
