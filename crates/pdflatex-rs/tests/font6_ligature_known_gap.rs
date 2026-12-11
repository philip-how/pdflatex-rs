//! Permanent ignored differential oracle for the valid ordinary-font
//! font-ID-6 ligature-interior gap.
//!
//! The source is `tests/fixtures/font6-ligature-gap/main.tex`, byte-identical
//! to the minimized reproduction in the 2026-11-13 focused review
//! (`font6-min/ref/main.tex`, 483 bytes, SHA256
//! `d143ca7ba169eba0ffafbdc91471965048f13d1df7e125d38b43c03829d99cb1`).
//! `reference-trace.txt` is the pinned pdfTeX 3.141592653-2.6-1.40.29
//! (TeX Live 2026) first-pass paragraph trace for that exact source.
//!
//! This test is deliberately RED when invoked. On ordinary valid input,
//! loading six distinct cmr10 sizes makes the last font ID 6, and pdfTeX's
//! `char_pw` reentry on a stored ligature-interior word then reads physical
//! memory adjacent to the logical ligature. The oracle finds a first-line break
//! with badness 3323; pdflatex-rs still reports badness 10000 and selects a
//! different line layout. That is the user-approved deferred P2 documented in
//! `docs/trial/FONT6-MERGE-DECISION.md` and `FONT6-ADJACENCY-BOUNDARY.md`.
//! It is a genuine compatibility failure, not a pass, and no normalizer or
//! gate relaxation is applied here. Do not add a guessed constant, neighbor
//! shortcut, or `should_panic` treatment to make this oracle green.
//!
//! Run explicitly with a pinned pdfTeX on `PATH` (or `LRS_PDFTEX`):
//!
//! ```text
//! LRS_PDFTEX=/home/philip/.local/bin/pdftex \
//! cargo test -p pdflatex-rs --test font6_ligature_known_gap -- --ignored --nocapture
//! ```

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const SOURCE: &str = include_str!("fixtures/font6-ligature-gap/main.tex");
const REFERENCE_TRACE: &str = include_str!("fixtures/font6-ligature-gap/reference-trace.txt");

/// Keep only the paragraph-trace lines; pdfTeX interleaves source text in the
/// transcript, and both engines write the same trace-line grammar.
fn trace_lines(transcript: &str) -> String {
    let mut trace = String::new();
    for line in transcript.lines() {
        if line.starts_with('@') {
            trace.push_str(line);
            trace.push('\n');
        }
    }
    trace
}

fn run_engine(bin: &Path, dir: &Path) -> String {
    fs::create_dir_all(dir).expect("create engine directory");
    fs::write(dir.join("main.tex"), SOURCE).expect("write reproduction source");
    let out = Command::new(bin)
        .current_dir(dir)
        .args([
            "-ini",
            "-etex",
            "-no-shell-escape",
            "-interaction=nonstopmode",
            "main.tex",
        ])
        .output()
        .unwrap_or_else(|err| panic!("run {}: {err}", bin.display()));
    let mut transcript = String::from_utf8_lossy(&out.stdout).into_owned();
    transcript.push_str(&String::from_utf8_lossy(&out.stderr));
    assert!(
        out.status.code() == Some(0),
        "{} failed with {:?}:\n{transcript}",
        bin.display(),
        out.status
    );
    // Both engines echo the trace and also write it to main.log. Use the log
    // alone so the expected transcript is not counted twice.
    fs::read_to_string(dir.join("main.log")).unwrap_or(transcript)
}

#[test]
#[ignore = "known valid font-ID-6 gap (user-deferred P2): deliberately red differential oracle, never a suite pass"]
fn ordinary_font_id_6_ligature_interior_matches_pdftex() {
    let pdftex = std::env::var_os("LRS_PDFTEX")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("pdftex"));
    let root = std::env::temp_dir().join(format!("lrs-font6-gap-{}", std::process::id()));
    let reference_dir = root.join("reference");
    let candidate_dir = root.join("candidate");

    let reference = trace_lines(&run_engine(&pdftex, &reference_dir));
    let candidate = trace_lines(&run_engine(
        Path::new(env!("CARGO_BIN_EXE_pdflatex-rs")),
        &candidate_dir,
    ));

    assert_eq!(
        reference.trim_end_matches('\n'),
        REFERENCE_TRACE.trim_end_matches('\n'),
        "the pinned pdfTeX oracle no longer reproduces the committed expected trace; \
         verify LRS_PDFTEX is pdfTeX 1.40.29 (TeX Live 2026) before reading the candidate result"
    );

    assert_eq!(
        candidate,
        reference,
        "KNOWN GAP NOT FIXED (user-approved deferred P2, not a pass): on this ordinary \
         valid font-ID-6 document pdflatex-rs still selects a different paragraph than the \
         pinned pdfTeX oracle. The oracle's first-line break has b=3323; the current \
         engine reports b=10000. This ignored oracle intentionally stays red until the \
         physical-adjacency behavior is implemented; do not weaken it."
    );

    let _ = fs::remove_dir_all(&root);
}
