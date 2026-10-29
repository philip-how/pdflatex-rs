use lrs_tex::input::expand_inputs;
use lrs_tex::{ParseOptions, parse};

#[test]
fn expands_nested_inputs() {
    let dir = std::env::temp_dir().join(format!("loom-input-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("a.tex"), "A \\input{b}").unwrap();
    std::fs::write(dir.join("b.tex"), "B").unwrap();
    let (expanded, diags) = expand_inputs("start \\input{a} end", &dir);
    assert!(!diags.has_errors());
    assert_eq!(expanded, "start A B end");
    let (doc, diags) = parse(&expanded, ParseOptions::default());
    assert!(!diags.has_errors());
    assert!(!doc.blocks.is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn includes_a_bbl() {
    let dir = std::env::temp_dir().join(format!("loom-bbl-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("refs.bbl"),
        "\\begin{thebibliography}{1}\\bibitem{x} X.\\end{thebibliography}",
    )
    .unwrap();
    let (expanded, diags) = expand_inputs("\\bibliography{refs}", &dir);
    assert!(!diags.has_errors(), "{diags}");
    assert!(expanded.contains("thebibliography"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn table_with_blank_lines_and_multirow_does_not_loop() {
    let src = r"\documentclass{article}
\begin{document}
\begin{tabular}{lc}
\hline
\multirow{2}{*}{A} & B \\

 & C \\
\hline
\end{tabular}
\end{document}";
    let (doc, diags) = parse(src, ParseOptions::default());
    assert!(!diags.has_errors(), "{diags}");
    assert!(
        doc.blocks
            .iter()
            .any(|b| matches!(b, lrs_tex::Block::Table(_)))
    );
}

#[test]
fn footnotemark_reuses_a_note() {
    let src = r"\documentclass{article}
\begin{document}
A\footnote{One.} B\footnotemark[1]. C\thanks{Two.}
\end{document}";
    let (doc, diags) = parse(src, ParseOptions::default());
    assert!(!diags.has_errors(), "{diags}");
    assert_eq!(doc.footnotes.len(), 2);
    assert_eq!(doc.footnotes[0].number, 1);
    // \thanks uses an unnumbered symbol mark and must not disturb the
    // footnote counter used by the body.
    assert_eq!(doc.footnotes[1].number, 0);
    assert_eq!(doc.footnotes[1].mark.as_deref(), Some("\u{2217}"));
}
