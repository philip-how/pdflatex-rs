//! Diagnostic real-pdflatex article smoke.
//!
//! This test needs a genuine format built by this engine and a pinned
//! pdfLaTeX article PDF made from the same source.  It is ignored in normal
//! runs; invoke explicitly:
//!
//! ```text
//! LRS_REAL_FORMAT=/path/pdflatex.lfmt \
//! LRS_ARTICLE_ORACLE=/path/article-oracle.pdf \
//! cargo test -p lrs-vm --test article -- --ignored --nocapture
//! ```
//!
//! The test never runs pdfTeX.  `scripts/pdf-verify.py` checks page count,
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
#[ignore = "requires LRS_REAL_FORMAT and LRS_ARTICLE_ORACLE"]
fn real_pdflatex_article_matches_gates() {
    let format = std::env::var("LRS_REAL_FORMAT").expect("set LRS_REAL_FORMAT");
    let oracle =
        std::env::var("LRS_ARTICLE_ORACLE").expect("set LRS_ARTICLE_ORACLE to a pdflatex PDF");
    let dir = std::env::temp_dir().join(format!("lrs-article-smoke-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("article.tex"), ARTICLE).unwrap();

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
    assert!(
        log.contains("Output written on article.pdf (1 page,"),
        "article did not produce one page:\n{log}"
    );
    let pdf = dir.join("article.pdf");
    assert!(pdf.is_file(), "article wrote no PDF");
    run_checker("pdf-verify.py", &pdf, Path::new(&oracle));
    run_checker("pdf-fonts.py", &pdf, Path::new(&oracle));
    let _ = fs::remove_dir_all(dir);
}
