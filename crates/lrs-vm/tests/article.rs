//! Diagnostic real-pdflatex article smoke.
//!
//! These tests need a genuine format built by this engine and pinned
//! pdfLaTeX PDFs made from the same sources.  They are ignored in normal
//! runs; invoke explicitly:
//!
//! ```text
//! LRS_REAL_FORMAT=/path/pdflatex.lfmt \
//! LRS_ARTICLE_ORACLE=/path/article-oracle.pdf \
//! LRS_ARTICLE_LONG_ORACLE=/path/article-long-oracle.pdf \
//! cargo test -p lrs-vm --test article -- --ignored --nocapture
//! ```
//!
//! The tests never run pdfTeX.  `scripts/pdf-verify.py` checks page count,
//! MediaBox independently of CropBox, the decompressed streams and the
//! 144 dpi raster; `scripts/pdf-fonts.py` checks font identity, Widths,
//! Differences and ToUnicode.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const ARTICLE: &str = "\\documentclass{article}\n\
\\begin{document}\n\
Hello world.\n\
\n\
The quick brown fox jumps over the lazy dog. A short paragraph with $x+y$ and ligatures.\n\
\\end{document}\n";

const ARTICLE_LONG: &str = "\\documentclass{article}\n\
\\begin{document}\n\
Hello world.\n\
\n\
\\def\\p{The quick brown fox jumps over the lazy dog while the efficient office examines fifty-five affine ligatures. }\n\
\\p\\p\\p\\p\\p\\p\\p\\p\\p\\p\\p\\p\\p\\p\\p\\p\\p\\p\\par\n\
\\p\\p\\p\\p\\p\\p\\p\\p\\p\\p\\p\\p\\p\\p\\p\\p\\p\\p\\par\n\
\\p\\p\\p\\p\\p\\p\\p\\p\\p\\p\\p\\p\\p\\p\\p\\p\\p\\p\\par\n\
\\end{document}\n";

const ARTICLE_COLOR: &str = "\\documentclass{article}\n\
\\usepackage{xcolor}\n\
\\definecolor{mycmyk}{cmyk}{0.2,0.3,0.0,0.1}\n\
\\definecolor{mygray}{gray}{0.4}\n\
\\begin{document}\n\
Hello \\textcolor{red}{Red} and \\textcolor{blue}{Blue}.\n\
\n\
{\\color{green}Green text} with $x+y$ math, \\textcolor{mycmyk}{CMYK} and \\textcolor{mygray}{Gray}.\n\
\n\
\\colorbox{yellow}{Boxed} \\fcolorbox{red}{blue}{Framed}\n\
\\end{document}\n";

const ARTICLE_GRAPHICS: &str = "\\documentclass{article}\n\
\\usepackage{graphicx}\n\
\\begin{document}\n\
Hello \\rotatebox{30}{Rotated} world.\n\
\n\
\\scalebox{1.5}[0.75]{Scaled text}\n\
\n\
\\reflectbox{Reflected text}\n\
\n\
\\rotatebox[origin=c]{-25}{\\textbf{Bold} rotated} and \\scalebox{-0.8}{negative}.\n\
\n\
\\begin{center}\\rotatebox{90}{sideways}\\end{center}\n\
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

fn smoke(tag: &str, source: &str, pages: usize, oracle: &str) {
    let format = std::env::var("LRS_REAL_FORMAT").expect("set LRS_REAL_FORMAT");
    let dir = std::env::temp_dir().join(format!("lrs-article-{tag}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("article.tex"), source).unwrap();

    let out = Command::new(env!("CARGO_BIN_EXE_lrs-vm"))
        .current_dir(&dir)
        .args([
            &format!("-fmt={format}"),
            "-interaction=nonstopmode",
            "article.tex",
        ])
        .output()
        .expect("run lrs-vm");
    let log = fs::read_to_string(dir.join("article.log")).unwrap();
    assert!(
        out.status.success(),
        "article run failed:\n{}\n{log}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(
        !log.lines().any(|line| line.starts_with("! ")),
        "article log has errors:\n{log}"
    );
    let expected = if pages == 1 { "1 page," } else { "2 pages," };
    assert!(
        log.contains(&format!("Output written on article.pdf ({expected}")),
        "article did not produce {pages} page(s):\n{log}"
    );
    let pdf = dir.join("article.pdf");
    assert!(pdf.is_file(), "article wrote no PDF");
    run_checker("pdf-verify.py", &pdf, Path::new(oracle));
    run_checker("pdf-fonts.py", &pdf, Path::new(oracle));
    let _ = fs::remove_dir_all(dir);
}

#[test]
#[ignore = "requires LRS_REAL_FORMAT and LRS_ARTICLE_ORACLE"]
fn real_pdflatex_article_matches_gates() {
    let oracle = std::env::var("LRS_ARTICLE_ORACLE").expect("set LRS_ARTICLE_ORACLE");
    smoke("short", ARTICLE, 1, &oracle);
}

#[test]
#[ignore = "requires LRS_REAL_FORMAT and LRS_ARTICLE_LONG_ORACLE"]
fn real_pdflatex_multipage_article_matches_gates() {
    let oracle =
        std::env::var("LRS_ARTICLE_LONG_ORACLE").expect("set LRS_ARTICLE_LONG_ORACLE");
    smoke("long", ARTICLE_LONG, 2, &oracle);
}

#[test]
#[ignore = "requires LRS_REAL_FORMAT and LRS_COLOR_ARTICLE_ORACLE"]
fn real_pdflatex_xcolor_article_matches_gates() {
    let oracle = std::env::var("LRS_COLOR_ARTICLE_ORACLE").expect("set LRS_COLOR_ARTICLE_ORACLE");
    smoke("xcolor", ARTICLE_COLOR, 1, &oracle);
}

#[test]
#[ignore = "requires LRS_REAL_FORMAT and LRS_GRAPHICS_ARTICLE_ORACLE"]
fn real_pdflatex_graphicx_article_matches_gates() {
    let oracle =
        std::env::var("LRS_GRAPHICS_ARTICLE_ORACLE").expect("set LRS_GRAPHICS_ARTICLE_ORACLE");
    smoke("graphicx", ARTICLE_GRAPHICS, 1, &oracle);
}
