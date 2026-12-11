//! `\lastnodetype` page-builder fallback (tex.web §980, etex.ch §413).
//!
//! When the current (contribution) list is empty in vertical mode, TeX
//! reports the type of the last node processed by `build_page`, not -1.
//! The reference transcript values below were produced by the pinned
//! pdfTeX 1.40.29 for the same input.  This matters beyond the primitive:
//! hyperref's `\Hy@SaveLastskip` compares `\lastnodetype` with `1` (hlist)
//! and otherwise inserts `\nobreak` before an anchor, which changes when a
//! full page is fired and therefore the page recorded by `\label`.
//!
//! A non-empty current list still wins (horizontal/internal-vertical mode),
//! and expansion inside a `\write` (`mode=0`) still reports -1.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_pdflatex-rs")
}

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "pdflatex-rs-lastnodetype-{tag}-{}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("temp dir");
    dir
}

fn run(dir: &Path) -> Output {
    Command::new(bin())
        .current_dir(dir)
        .args(["-ini", "-etex", "-interaction=nonstopmode", "probe.tex"])
        .output()
        .expect("run pdflatex-rs")
}

fn probe_source() -> &'static str {
    "\\catcode`\\{=1 \\catcode`\\}=2 \\pdfoutput=1\n\
     \\message{A=\\the\\lastnodetype}\n\
     \\hbox{x}\\par\n\
     \\message{B=\\the\\lastnodetype}\n\
     \\penalty 50\\par\n\
     \\message{C=\\the\\lastnodetype:\\the\\lastpenalty}\n\
     \\kern 2pt\\par\n\
     \\message{D=\\the\\lastnodetype:\\the\\lastkern}\n\
     \\vskip 3pt\\par\n\
     \\message{E=\\the\\lastnodetype:\\the\\lastskip}\n\
     a\\kern 2pt\\message{H=\\the\\lastnodetype}\n\
     \\setbox0=\\vbox{\\hbox{x}\\message{V=\\the\\lastnodetype}}\n\
     \\immediate\\write16{W=\\the\\lastnodetype}\n\
     \\end\n"
}

#[test]
fn vertical_mode_empty_list_reports_page_builder_node() {
    let dir = temp_dir("fallback");
    fs::write(dir.join("probe.tex"), probe_source()).expect("write probe");
    let out = run(&dir);
    let text = String::from_utf8_lossy(&out.stdout);
    let log = String::from_utf8_lossy(&out.stderr);
    assert!(
        out.status.success(),
        "probe failed\nstdout:\n{text}\nstderr:\n{log}"
    );
    for expected in [
        "A=-1",
        "B=1",
        "C=13:50",
        "D=12:2.0pt",
        "E=11:3.0pt",
        "H=12", // current horizontal list (kern) still wins over the page
        "V=1",  // internal vertical list (box) still wins over the page
        "W=-1", // \write expansion has mode=0
    ] {
        assert!(
            text.contains(expected),
            "missing {expected:?}:\n{text}"
        );
    }
    let _ = fs::remove_dir_all(&dir);
}
