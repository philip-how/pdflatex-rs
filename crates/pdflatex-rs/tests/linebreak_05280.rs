//! Red/green oracle for the 2301.05280 bibliography line break.
//!
//! The pinned minimal reproduction is the exact `thebibliography` entry from
//! the retained stage-6 diagnosis (`docs/trial/stage6-residual-diagnosis-
//! 2026-11-13/minimal/2301.05280-reduced.tex`): article 12pt/A4, T1,
//! geometry 1in, amsmath/amsthm/amsxtra/amstext/amssymb and hyperref, with
//! no microtype, protrusion or expansion package. The T1 closing `''`
//! ligature leaves a normal kern node before the interword glue; pdfTeX
//! treats that glue as a legal breakpoint (`pdftex.web:25606-25607`) and its
//! first pass records `@ via @@0 b=0 p=0 d=100`.
//!
//! The tests need a genuine `.lfmt` built by this engine and are ignored in
//! normal runs:
//!
//! ```text
//! LRS_REAL_FORMAT=/path/pdflatex.lfmt \
//! cargo test -p pdflatex-rs --test linebreak_05280 -- --ignored --nocapture
//! ```
//!
//! On the retained pre-fix baseline the first test is red: the first pass
//! finds no feasible break after the quote and the paragraph falls through
//! to the hyphenating pass (`im-`/`mer-`). The second test is the ordinary
//! neighbour control: plain prose with no kern before the space must keep
//! its existing first-pass break.

#[path = "support/real_format.rs"]
mod real_format;

use std::fs;
use std::process::Command;

const QUOTED: &str = r#"\pdfoutput=1
\documentclass[12pt,a4paper]{article}
\usepackage[T1]{fontenc}
\usepackage[left=1in, right=1in]{geometry}
\usepackage{amsthm}
\usepackage{amsmath}
\usepackage{amsxtra}
\usepackage{amstext}
\usepackage{amssymb}
\usepackage[colorlinks, citecolor=blue, linkcolor=blue]{hyperref}
\pagestyle{empty}
\begin{document}
\begin{thebibliography}{9}
\tracingparagraphs=1
\bibitem{Chen-WarpedProd1}
Chen, Bang-Yen. ``{\em Complex extensors, warped products and Lagrangian immersions}.'' Soochow J. Math. {\bf 26} (2000), no.~1, 1--17. MR1755131
\end{thebibliography}
\end{document}
"#;

/// Same entry with the italic/quoted phrase replaced by ordinary prose: the
/// space after `immersions.` has no kern node before it.
const PLAIN_CONTROL: &str = r#"\pdfoutput=1
\documentclass[12pt,a4paper]{article}
\usepackage[T1]{fontenc}
\usepackage[left=1in, right=1in]{geometry}
\usepackage{amsthm}
\usepackage{amsmath}
\usepackage{amsxtra}
\usepackage{amstext}
\usepackage{amssymb}
\usepackage[colorlinks, citecolor=blue, linkcolor=blue]{hyperref}
\pagestyle{empty}
\begin{document}
\begin{thebibliography}{9}
\tracingparagraphs=1
\bibitem{Chen-WarpedProd1}
Chen, Bang-Yen. Complex extensors, warped products and Lagrangian immersions. Soochow J. Math. {\bf 26} (2000), no.~1, 1--17. MR1755131
\end{thebibliography}
\end{document}
"#;

fn run(tag: &str, source: &str) -> String {
    let format = real_format::path();
    let dir = std::env::temp_dir().join(format!(
        "lrs-linebreak-05280-{tag}-{}",
        std::process::id()
    ));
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
    let mut transcript = String::from_utf8_lossy(&out.stdout).into_owned();
    transcript.push_str(&String::from_utf8_lossy(&out.stderr));
    if let Ok(log) = fs::read_to_string(dir.join("main.log")) {
        transcript.push_str(&log);
    }
    assert!(
        out.status.success(),
        "{tag}: engine exited non-zero:\n{transcript}"
    );
    assert!(
        !transcript.lines().any(|line| line.starts_with("! ")),
        "{tag}: reported a TeX error:\n{transcript}"
    );
    let _ = fs::remove_dir_all(&dir);
    transcript
}

#[test]
#[ignore = "requires LRS_REAL_FORMAT"]
fn first_pass_accepts_glue_break_after_t1_closing_quote() {
    let transcript = run("quoted", QUOTED);

    // pdfTeX first pass: the line keeps `... Lagrangian immersions.''` and
    // the glue after the T1 closing-quote ligature is a feasible b=0 break.
    assert!(
        transcript.contains("Lagrangian immersions\\T1/cmr/m/n/12 .''"),
        "first-pass trace lost the closing-quote line:\n{transcript}"
    );
    assert!(
        transcript.contains("@ via @@0 b=0 p=0 d=100"),
        "reference-feasible glue break after the closing quote (b=0) is missing:\n{transcript}"
    );
    assert!(
        transcript.contains("@@1: line 1.2 t=100 -> @@0"),
        "first-pass break node does not match pdfTeX:\n{transcript}"
    );
    assert!(
        !transcript.contains("@secondpass"),
        "the paragraph fell through to the hyphenating pass:\n{transcript}"
    );
    assert!(
        !transcript.contains("@\\discretionary via @@0 b=638"),
        "the paragraph chose the `mer-` discretionary break:\n{transcript}"
    );
}

#[test]
#[ignore = "requires LRS_REAL_FORMAT"]
fn ordinary_neighbour_paragraph_keeps_its_first_pass_break() {
    let transcript = run("plain", PLAIN_CONTROL);

    // The control has no kern before the space. Its ordinary glue break is
    // b=2/d=144 in the pdfTeX oracle and must not change.
    assert!(
        transcript.contains(
            "Complex extensors, warped products and Lagrangian immersions."
        ),
        "control trace lost the ordinary line:\n{transcript}"
    );
    assert!(
        transcript.contains("@ via @@0 b=2 p=0 d=144"),
        "ordinary neighbour break (b=2) is missing:\n{transcript}"
    );
    assert!(
        transcript.contains("@@1: line 1.2 t=144 -> @@0"),
        "ordinary neighbour break node does not match pdfTeX:\n{transcript}"
    );
    assert!(
        !transcript.contains("@secondpass"),
        "the ordinary neighbour paragraph fell through to the second pass:\n{transcript}"
    );
}
