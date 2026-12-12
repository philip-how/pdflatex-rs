//! Red oracle for the 14043 bibliography line break.
//!
//! The pinned minimal reproduction needs the upstream `spconf.sty`.  It is
//! ignored in normal runs; invoke explicitly against a real format:
//!
//! ```text
//! LRS_REAL_FORMAT=/path/pdflatex.lfmt \
//! LRS_LINEBREAK_14043_SPCONF=/path/spconf.sty \
//! cargo test -p pdflatex-rs --test linebreak_14043 -- --ignored --nocapture
//! ```
//!
//! This is deliberately red on the retained baseline: pdfTeX accepts the
//! first-pass break after `for` with badness 88, while the candidate rejects
//! it and falls through to the hyphenating pass.  It is a diagnostic oracle,
//! not a claimed fix or a calibration of the expected badness.

#[path = "support/real_format.rs"]
mod real_format;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const SOURCE: &str = r#"\documentclass{article}
\usepackage{spconf}
\usepackage[T1]{fontenc}
\usepackage[utf8]{inputenc}
\usepackage{microtype}
\ninept
\begin{document}
\sloppy
\tracingparagraphs=1 \tracingonline=1
\begin{thebibliography}{99}
\bibitem{rix2001perceptual}
Antony~W Rix, John~G Beerends, Michael~P Hollier, et~al.,
\newblock ``Perceptual evaluation of speech quality (pesq)-a new method for speech quality assessment of telephone networks and codecs,''
\newblock in {\em IEEE International Conference on Acoustics, Speech, and Signal Processing (ICASSP)}, 2001, pp. 749--752.
\end{thebibliography}
\end{document}
"#;

#[test]
#[ignore = "requires LRS_REAL_FORMAT and LRS_LINEBREAK_14043_SPCONF"]
fn first_pass_keeps_et_al_before_the_quotation() {
    let format = real_format::path();
    let spconf = std::env::var("LRS_LINEBREAK_14043_SPCONF")
        .expect("set LRS_LINEBREAK_14043_SPCONF");
    let dir = std::env::temp_dir().join(format!(
        "lrs-linebreak-14043-{}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.tex"), SOURCE).unwrap();
    fs::copy(Path::new(&spconf), dir.join("spconf.sty")).unwrap();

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
        !out.status.code().is_some_and(|code| code != 0),
        "engine failed:\n{transcript}"
    );

    // The reference first pass records `for @ via @@1 b=88` and never reaches
    // the second pass for this paragraph.  A line break before `for` would
    // also change the first line's text, so assert the paragraph marker.
    assert!(
        transcript.contains("@firstpass"),
        "no paragraph trace was emitted:\n{transcript}"
    );
    assert!(
        transcript.contains("for \n@ via @@1 b=88")
            || transcript.contains("for\n@ via @@1 b=88"),
        "reference-feasible break after `for` (b=88) is missing:\n{transcript}"
    );
    assert!(
        !transcript.contains(
            "@secondpass\n[]\\T1/ptm/m/n/9 Antony W Rix, John G Beerends, Michael P Hol-"
        ),
        "the candidate fell through to the hyphenating pass:\n{transcript}"
    );

    let _ = fs::remove_dir_all(&dir);
}
