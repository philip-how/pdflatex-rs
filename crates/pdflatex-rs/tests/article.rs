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
//! LRS_ZREF_ARTICLE_ORACLE=/path/zref-oracle.pdf \
//! LRS_ZREF_ARTICLE_AUX=/path/zref-oracle.aux \
//! cargo test -p pdflatex-rs --test article -- --ignored --nocapture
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

/// Genuine zref-savepos document: labels around text, a rule, raised and
/// lowered boxes on page 1, and a second page.  `\zsavepos` records a
/// deferred `\pdflastxpos`/`\pdflastypos` write, so pass 2 is real
/// cross-run aux feedback.
const ARTICLE_ZREF_SAVEPOS: &str = r#"\documentclass{article}
\usepackage{zref-savepos}
\setlength{\parindent}{0pt}
\pagestyle{empty}
\begin{document}
\zsavepos{before}%
First line text \zsavepos{after-text}.
\par
\zsavepos{before-rule}\rule{40pt}{10pt}\zsavepos{after-rule}
\par
\raisebox{12pt}{Raised \zsavepos{raised}}\zsavepos{after-raised}
\par
\raisebox{-8pt}{Lowered \zsavepos{lowered}}\zsavepos{after-lowered}
\par
\typeout{ZPOS-P1:before=\zposx{before},\zposy{before}}
\typeout{ZPOS-P1:after-text=\zposx{after-text},\zposy{after-text}}
\typeout{ZPOS-P1:before-rule=\zposx{before-rule},\zposy{before-rule}}
\typeout{ZPOS-P1:after-rule=\zposx{after-rule},\zposy{after-rule}}
\typeout{ZPOS-P1:raised=\zposx{raised},\zposy{raised}}
\typeout{ZPOS-P1:after-raised=\zposx{after-raised},\zposy{after-raised}}
\typeout{ZPOS-P1:lowered=\zposx{lowered},\zposy{lowered}}
\typeout{ZPOS-P1:after-lowered=\zposx{after-lowered},\zposy{after-lowered}}
\newpage
\zsavepos{page2-before}%
Second page text \zsavepos{page2-text}.
\par
\zsavepos{page2-before-rule}\rule{\textwidth}{0.4pt}\zsavepos{page2-after-rule}
\par
\raisebox{20pt}{\zsavepos{page2-raised}}\zsavepos{page2-after-raised}
\par
\typeout{ZPOS-P2:page2-before=\zposx{page2-before},\zposy{page2-before}}
\typeout{ZPOS-P2:page2-text=\zposx{page2-text},\zposy{page2-text}}
\typeout{ZPOS-P2:page2-before-rule=\zposx{page2-before-rule},\zposy{page2-before-rule}}
\typeout{ZPOS-P2:page2-after-rule=\zposx{page2-after-rule},\zposy{page2-after-rule}}
\typeout{ZPOS-P2:page2-raised=\zposx{page2-raised},\zposy{page2-raised}}
\typeout{ZPOS-P2:page2-after-raised=\zposx{page2-after-raised},\zposy{page2-after-raised}}
\end{document}
"#;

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

/// Two genuine passes.  Pass 1 writes the zref labels; pass 2 reads them
/// through `\zposx`/`\zposy`.  The final aux must equal pinned pdfLaTeX's,
/// and the labels must resolve to integer source coordinates in pass 2.
fn smoke_zref_savepos(tag: &str, source: &str, pages: usize, oracle_pdf: &str, oracle_aux: &str) {
    let format = std::env::var("LRS_REAL_FORMAT").expect("set LRS_REAL_FORMAT");
    let dir = std::env::temp_dir().join(format!("lrs-article-{tag}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("article.tex"), source).unwrap();

    let mut logs = Vec::new();
    for pass in 1..=2 {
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
            "article pass {pass} failed:\n{}\n{log}",
            String::from_utf8_lossy(&out.stderr)
        );
        assert!(
            !log.lines().any(|line| line.starts_with("! ")),
            "article pass {pass} log has errors:\n{log}"
        );
        logs.push(log);
    }

    assert!(
        logs[0].contains("Rerun to get cross-references right"),
        "pass 1 did not report the expected aux feedback:\n{}",
        logs[0]
    );
    assert!(
        !logs[1].contains("Rerun to get cross-references right"),
        "pass 2 still needs a rerun:\n{}",
        logs[1]
    );
    let expected = if pages == 1 { "1 page," } else { "2 pages," };
    assert!(
        logs[1].contains(&format!("Output written on article.pdf ({expected}")),
        "article did not produce {pages} page(s):\n{}",
        logs[1]
    );

    let mut labels = 0usize;
    for line in logs[1].lines().filter(|line| line.starts_with("ZPOS-")) {
        let (_, value) = line.split_once('=').expect("ZPOS line has no value");
        let (x, y) = value.split_once(',').expect("ZPOS value has no comma");
        x.parse::<i64>().expect("ZPOS x is not an integer");
        y.parse::<i64>().expect("ZPOS y is not an integer");
        labels += 1;
    }
    assert_eq!(labels, 14, "missing resolved zref labels:\n{}", logs[1]);

    let ours_aux = fs::read(dir.join("article.aux")).expect("article wrote no aux");
    let oracle_aux = fs::read(oracle_aux).expect("read oracle aux");
    assert_eq!(
        ours_aux, oracle_aux,
        "article.aux differs from pinned pdfLaTeX"
    );

    let pdf = dir.join("article.pdf");
    assert!(pdf.is_file(), "article wrote no PDF");
    run_checker("pdf-verify.py", &pdf, Path::new(oracle_pdf));
    run_checker("pdf-fonts.py", &pdf, Path::new(oracle_pdf));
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
    let oracle = std::env::var("LRS_ARTICLE_LONG_ORACLE").expect("set LRS_ARTICLE_LONG_ORACLE");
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

#[test]
#[ignore = "requires LRS_REAL_FORMAT, LRS_ZREF_ARTICLE_ORACLE and LRS_ZREF_ARTICLE_AUX"]
fn real_pdflatex_zref_savepos_article_matches_gates() {
    let oracle = std::env::var("LRS_ZREF_ARTICLE_ORACLE").expect("set LRS_ZREF_ARTICLE_ORACLE");
    let aux = std::env::var("LRS_ZREF_ARTICLE_AUX").expect("set LRS_ZREF_ARTICLE_AUX");
    smoke_zref_savepos("zref-savepos", ARTICLE_ZREF_SAVEPOS, 2, &oracle, &aux);
}

const ARTICLE_IMAGES: &str = r#"\documentclass{article}
\usepackage{xcolor}
\usepackage{graphicx}
\usepackage{hyperref}
\begin{document}
\section{Images}
PNG: \includegraphics[width=3cm,height=2cm]{gray8.png}

Rotate: \includegraphics[width=2cm,height=2cm,angle=30]{rgb8.png}

Trim+clip: \includegraphics[trim=0 0 0 0,clip,width=2cm]{rgba8.png}

Palette: \includegraphics[width=1cm]{palette2.png}

JPEG: \includegraphics[width=2cm]{gray.jpg} \includegraphics[width=2cm]{rgb.jpg}

CMYK: \includegraphics[width=2cm]{cmyk.jpg}

\href{https://example.com}{link} \textcolor{red}{color}
\end{document}
"#;

const ARTICLE_PDF_PAGES: &str = r#"\documentclass{article}
\usepackage{graphicx,xcolor,hyperref}
\begin{document}
Native text before: \textcolor{red}{red}. \href{https://example.com}{link}.
\par
\includegraphics[page=2,width=5cm]{pdf-text.pdf}
\par
\includegraphics[page=1,trim=5 5 10 10,clip,angle=90,width=4cm]{pdf-inherited.pdf}
\par
\includegraphics[page=1,width=3cm,height=2cm]{pdf-inherited.pdf}
\par
\includegraphics[width=1cm]{rgb8.png}\includegraphics[width=1cm]{gray.jpg}
\par
\colorbox{yellow}{Boxed} after.
\end{document}
"#;

/// Genuine graphicx PDF-page article through the real pdflatex format.
/// Run explicitly with `LRS_REAL_FORMAT` and `LRS_PDF_PAGES_ARTICLE_ORACLE`.
#[test]
#[ignore = "requires a genuine schema-33 pdflatex.lfmt and a pinned PDF-page article oracle"]
fn real_pdflatex_graphicx_pdf_pages_article_matches_gates() {
    let format = std::env::var("LRS_REAL_FORMAT").expect("set LRS_REAL_FORMAT");
    let oracle =
        std::env::var("LRS_PDF_PAGES_ARTICLE_ORACLE").expect("set LRS_PDF_PAGES_ARTICLE_ORACLE");
    let dir = std::env::temp_dir().join(format!("lrs-article-pdf-pages-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("article.tex"), ARTICLE_PDF_PAGES).unwrap();
    for asset in [
        "pdf-text.pdf",
        "pdf-inherited.pdf",
        "rgb8.png",
        "gray.jpg",
        "rgba8.png",
    ] {
        let from = repo_root()
            .join("crates/pdflatex-rs/tests/pdf/assets")
            .join(asset);
        fs::copy(from, dir.join(asset)).expect("copy PDF/image asset");
    }
    for pass in 1..=2 {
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
            "PDF-page article pass {pass} failed:\n{}\n{log}",
            String::from_utf8_lossy(&out.stderr)
        );
        assert!(
            !log.lines().any(|line| line.starts_with('!')),
            "PDF-page article pass {pass} has TeX errors:\n{log}"
        );
        assert!(
            log.contains("Output written on article.pdf (1 page,"),
            "PDF-page article pass {pass} did not write one page:\n{log}"
        );
    }
    let pdf = dir.join("article.pdf");
    run_checker("pdf-verify.py", &pdf, Path::new(&oracle));
    run_checker("pdf-fonts.py", &pdf, Path::new(&oracle));
    assert!(dir.join("article.aux").is_file(), "article wrote no aux");
    let _ = fs::remove_dir_all(&dir);
}

/// Genuine graphicx PNG+JPEG article through the real pdflatex format.
/// Run explicitly with `LRS_REAL_FORMAT` and `LRS_IMAGE_ARTICLE_ORACLE`.
#[test]
#[ignore = "requires a genuine schema-33 pdflatex.lfmt and a pinned image-article oracle"]
fn real_pdflatex_graphicx_images_article_matches_gates() {
    let format = std::env::var("LRS_REAL_FORMAT").expect("set LRS_REAL_FORMAT");
    let oracle = std::env::var("LRS_IMAGE_ARTICLE_ORACLE").expect("set LRS_IMAGE_ARTICLE_ORACLE");
    let dir = std::env::temp_dir().join(format!("lrs-article-images-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("article.tex"), ARTICLE_IMAGES).unwrap();
    for asset in [
        "gray8.png",
        "rgb8.png",
        "rgba8.png",
        "palette2.png",
        "gray.jpg",
        "rgb.jpg",
        "cmyk.jpg",
    ] {
        let from = repo_root()
            .join("crates/pdflatex-rs/tests/pdf/assets")
            .join(asset);
        fs::copy(from, dir.join(asset)).expect("copy image asset");
    }
    for pass in 1..=2 {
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
            "image article pass {pass} failed:\n{}\n{log}",
            String::from_utf8_lossy(&out.stderr)
        );
        assert!(
            !log.lines().any(|line| line.starts_with('!')),
            "image article pass {pass} has TeX errors:\n{log}"
        );
        assert!(
            log.contains("Output written on article.pdf (1 page,"),
            "image article pass {pass} did not write one page:\n{log}"
        );
    }
    let pdf = dir.join("article.pdf");
    run_checker("pdf-verify.py", &pdf, Path::new(&oracle));
    run_checker("pdf-fonts.py", &pdf, Path::new(&oracle));
    assert!(dir.join("article.aux").is_file(), "article wrote no aux");
    let _ = fs::remove_dir_all(&dir);
}
