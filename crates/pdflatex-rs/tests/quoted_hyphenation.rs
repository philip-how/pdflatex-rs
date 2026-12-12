//! Real-format quoted-word paragraph hyphenation probes.
//!
//! These tests need a genuine `.lfmt` built by this engine and pinned
//! pdfLaTeX PDF oracles made from the same sources.  They are ignored in
//! normal runs; invoke explicitly:
//!
//! ```text
//! LRS_REAL_FORMAT=/path/pdflatex.lfmt \
//! LRS_SHOR_QUOTED_PARAGRAPH_ORACLE=/path/para.pdf \
//! LRS_SHOR_QUOTED_PARAGRAPH_AUX=/path/para.aux \
//! LRS_SHOR_PLAIN_PARAGRAPH_ORACLE=/path/para2.pdf \
//! LRS_SHOR_PLAIN_PARAGRAPH_AUX=/path/para2.aux \
//! cargo test -p pdflatex-rs --test quoted_hyphenation -- --ignored --nocapture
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

/// Exact ordinary-prose passage from `shor` (quant-ph/9508027v2,
/// `main.tex:174-176`), with no math or alignment.
const SHOR_QUOTED_PARAGRAPH: &str = r#"\documentclass[twoside]{article}
\addtolength{\evensidemargin}{-.5in}
\addtolength{\topmargin}{-.25in}
\addtolength{\textheight}{.5in}
\addtolength{\textwidth}{.5in}
\begin{document}
There are two escape clauses in the above thesis.  One of these is
the word ``physical.''  Researchers
have produced machine models that violate the 
above quantitative Church's thesis, 
but most of these have been ruled out by some reason for why they are
not ``physical,'' that is, why they could not be built and made
to work.  The other escape clause in the above thesis
is the word ``resources,'' the meaning of which is not completely specified 
above.  There are generally two resources which limit the ability of digital
computers to solve large problems: time (computation steps)
and space (memory).  There are more resources pertinent to analog 
computation; some proposed analog machines that seem able
to solve NP-complete problems in polynomial time have required the 
machining of exponentially precise parts, or an exponential amount of energy.
(See Vergis et al.\ [1986] and Steiglitz [1988]; this issue is also
implicit in the papers of Canny and Reif [1987] and Choi et al.\ [1995]
on three-dimensional shortest paths.)
\end{document}
"#;

/// The same passage with both occurrences of `physical` unquoted, the
/// control from `/tmp/opencode/shor-linebreak/para2.tex`.
const SHOR_PLAIN_PARAGRAPH: &str = r#"\documentclass[twoside]{article}
\addtolength{\evensidemargin}{-.5in}
\addtolength{\topmargin}{-.25in}
\addtolength{\textheight}{.5in}
\addtolength{\textwidth}{.5in}
\begin{document}
There are two escape clauses in the above thesis.  One of these is
the word physical.  Researchers
have produced machine models that violate the 
above quantitative Church's thesis, 
but most of these have been ruled out by some reason for why they are
not physical, that is, why they could not be built and made
to work.  The other escape clause in the above thesis
is the word ``resources,'' the meaning of which is not completely specified 
above.  There are generally two resources which limit the ability of digital
computers to solve large problems: time (computation steps)
and space (memory).  There are more resources pertinent to analog 
computation; some proposed analog machines that seem able
to solve NP-complete problems in polynomial time have required the 
machining of exponentially precise parts, or an exponential amount of energy.
(See Vergis et al.\ [1986] and Steiglitz [1988]; this issue is also
implicit in the papers of Canny and Reif [1987] and Choi et al.\ [1995]
on three-dimensional shortest paths.)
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

fn probe(tag: &str, source: &str, oracle_pdf: &str, oracle_aux: Option<&str>) {
    let format = real_format::path();
    let dir = std::env::temp_dir().join(format!("lrs-quoted-hyph-{tag}-{}", std::process::id()));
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
        "{tag}: quoted-word test reported a TeX error:\n{log}"
    );
    let pdf = dir.join("article.pdf");
    assert!(pdf.is_file(), "{tag}: no PDF written");
    run_checker("pdf-verify.py", &pdf, Path::new(oracle_pdf));
    run_checker("pdf-fonts.py", &pdf, Path::new(oracle_pdf));
    if let Some(aux) = oracle_aux {
        let candidate = fs::read(dir.join("article.aux")).expect("candidate aux");
        let reference = fs::read(aux).expect("oracle aux");
        assert_eq!(candidate, reference, "{tag}: aux differs from pdfLaTeX");
    }
    let _ = fs::remove_dir_all(&dir);
}

#[test]
#[ignore = "requires LRS_REAL_FORMAT and LRS_SHOR_QUOTED_PARAGRAPH_ORACLE"]
fn real_pdflatex_quoted_physical_paragraph_matches_gates() {
    let oracle = std::env::var("LRS_SHOR_QUOTED_PARAGRAPH_ORACLE")
        .expect("set LRS_SHOR_QUOTED_PARAGRAPH_ORACLE");
    let aux = std::env::var("LRS_SHOR_QUOTED_PARAGRAPH_AUX").ok();
    probe("quoted", SHOR_QUOTED_PARAGRAPH, &oracle, aux.as_deref());
}

#[test]
#[ignore = "requires LRS_REAL_FORMAT and LRS_SHOR_PLAIN_PARAGRAPH_ORACLE"]
fn real_pdflatex_unquoted_control_paragraph_matches_gates() {
    let oracle = std::env::var("LRS_SHOR_PLAIN_PARAGRAPH_ORACLE")
        .expect("set LRS_SHOR_PLAIN_PARAGRAPH_ORACLE");
    let aux = std::env::var("LRS_SHOR_PLAIN_PARAGRAPH_AUX").ok();
    probe("plain", SHOR_PLAIN_PARAGRAPH, &oracle, aux.as_deref());
}
