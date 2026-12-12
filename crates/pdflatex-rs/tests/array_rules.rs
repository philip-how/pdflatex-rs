//! Real-format ordinary math/array rule probes.
//!
//! These tests need a genuine `.lfmt` built by this engine and pinned
//! pdfLaTeX PDF oracles made from the same sources.  They are ignored in
//! normal runs; invoke explicitly:
//!
//! ```text
//! LRS_REAL_FORMAT=/path/pdflatex.lfmt \
//! LRS_SHOR_ARRAY_ORACLE=/path/shor-array-oracle.pdf \
//! LRS_ARRAY_RULES_ORACLE=/path/array-rules-oracle.pdf \
//! cargo test -p pdflatex-rs --test array_rules -- --ignored --nocapture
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

/// Exact `shor` (quant-ph/9508027v2, main.tex:471-480) array passage.  The
/// empty `\multicolumn{1}{c}{}` first cell and each `\\*[.5ex]` row ending
/// make array.sty execute its `\do@row@strut` `\vrule` in math mode.
const SHOR_ARRAY: &str = "\\documentclass{article}\n\
\\usepackage{amsmath}\n\
\\begin{document}\n\
\\begin{equation}\n\
\\begin{array}{c|cccc|l}\n\
\\multicolumn{1}{c}{} & \\|00\\> & \\|01\\> & \\|10\\>\n\
& \\multicolumn{1}{c}{\\|11\\>} & \\\\*[.5ex]\n\
\\|00\\> \\ \\  & 1 & 0 & 0 & 0 & \\\\*[.5ex]\n\
\\|01\\> \\ \\  & 0 & 1 & 0 & 0 & \\\\*[.5ex]\n\
\\|10\\> \\ \\  & 0 & 0 & \\frac{1}{\\sqrt{2}}  & \\frac{1}{\\sqrt{2}} & \\\\*[.5ex]\n\
\\|11\\> \\ \\  & 0 & 0 & \\frac{1}{\\sqrt{2}} & -\\frac{1}{\\sqrt{2}}\\phantom{-} &.\n\
\\end{array}\n\
\\end{equation}\n\
\\end{document}\n";

/// Inline, display, restricted-array and tabular rule/row-spacing neighbours
/// of the same array.sty path.
const ARRAY_RULES: &str = "\\documentclass{article}\n\
\\usepackage{amsmath}\n\
\\begin{document}\n\
\\noindent Inline $a\\vrule width 3pt height 2pt depth 1pt b$, default\n\
$\\vrule$ and width-only $\\vrule width 2pt$ rules.\n\
\\[x\\vrule width 4pt height 5pt depth 2pt y\\]\n\
\\noindent Restricted array:\n\
\\[\\begin{array}{c|cc}\n\
\\multicolumn{1}{c}{} & a & b \\\\*[.5ex]\n\
x & 1 & 0 \\\\*[.5ex]\n\
y & 0 & 1 \\\\[2pt]\n\
\\end{array}\\]\n\
\\noindent Tabular:\n\
\\begin{tabular}{c|cc}\n\
\\multicolumn{1}{c}{} & a & b \\\\*[.5ex]\n\
x & 1 & 0 \\\\*[.5ex]\n\
y & 0 & 1 \\\\[2pt]\n\
\\end{tabular}\n\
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
    let dir = std::env::temp_dir().join(format!("lrs-array-rules-{tag}-{}", std::process::id()));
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
        "{tag}: array rule test reported a TeX error:\n{log}"
    );
    let pdf = dir.join("article.pdf");
    assert!(pdf.is_file(), "{tag}: no PDF written");
    run_checker("pdf-verify.py", &pdf, Path::new(oracle_pdf));
    run_checker("pdf-fonts.py", &pdf, Path::new(oracle_pdf));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
#[ignore = "requires LRS_REAL_FORMAT and LRS_SHOR_ARRAY_ORACLE"]
fn real_pdflatex_shor_array_starred_rows_and_rules_match_gates() {
    let oracle = std::env::var("LRS_SHOR_ARRAY_ORACLE").expect("set LRS_SHOR_ARRAY_ORACLE");
    probe("shor", SHOR_ARRAY, &oracle);
}

#[test]
#[ignore = "requires LRS_REAL_FORMAT and LRS_ARRAY_RULES_ORACLE"]
fn real_pdflatex_inline_display_array_tabular_rules_match_gates() {
    let oracle = std::env::var("LRS_ARRAY_RULES_ORACLE").expect("set LRS_ARRAY_RULES_ORACLE");
    probe("rules", ARRAY_RULES, &oracle);
}
