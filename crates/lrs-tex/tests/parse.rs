use lrs_tex::{Block, ParseOptions, parse};

#[test]
fn parses_a_small_article() {
    let src = r#"\documentclass[10pt]{article}
\newcommand{\R}{\mathbb{R}}
\title{A Test}
\author{A. Author}
\begin{document}
\maketitle
\section{Introduction}\label{sec:intro}
Hello \textbf{world} and $x^2+y^2=z^2$ in \R.

\begin{itemize}
\item one
\item two with \emph{emphasis}
\end{itemize}

\begin{equation}
E = mc^2 \label{eq:e}
\end{equation}
\end{document}
"#;
    let (doc, diags) = parse(src, ParseOptions::default());
    eprintln!("diags: {diags}");
    eprintln!("blocks: {doc:#?}");
    assert!(!diags.has_errors(), "{diags}");
    assert!(doc.blocks.iter().any(|b| matches!(b, Block::Title { .. })));
    assert!(
        doc.blocks
            .iter()
            .any(|b| matches!(b, Block::Heading(h) if h.number == "1"))
    );
    assert!(doc.blocks.iter().any(|b| matches!(b, Block::List(_))));
    assert!(
        doc.blocks
            .iter()
            .any(|b| matches!(b, Block::DisplayMath(_)))
    );
    assert_eq!(
        doc.labels
            .get("eq:e")
            .and_then(|l| l.number.clone())
            .as_deref(),
        Some("1")
    );
    assert_eq!(doc.footnotes.len(), 0);
}

#[test]
fn display_bracket_math_and_tables() {
    let src = r#"\documentclass{article}
\begin{document}
Before.
\[
  \begin{pmatrix} a & b \\ c & d \end{pmatrix}
\]
\begin{tabular}{lcr}
\hline
A & B & C \\
1 & 2 & 3 \\
\hline
\end{tabular}
After\footnote{A note.}.
\end{document}
"#;
    let (doc, diags) = parse(src, ParseOptions::default());
    assert!(!diags.has_errors(), "{diags}");
    assert!(
        doc.blocks
            .iter()
            .any(|b| matches!(b, Block::DisplayMath(_)))
    );
    assert!(doc.blocks.iter().any(|b| matches!(b, Block::Table(_))));
    assert_eq!(doc.footnotes.len(), 1);
}

#[test]
fn verbatim_is_a_block_and_keeps_lines() {
    let src = r#"\documentclass{article}
\begin{document}
Before.
\begin{verbatim}
line one
  line two
\end{verbatim}
After.
\end{document}
"#;
    let (doc, diags) = parse(src, ParseOptions::default());
    assert!(!diags.has_errors(), "{diags}");
    assert!(doc.blocks.iter().any(
        |b| matches!(b, Block::Verbatim { text, .. } if text.contains("line one\n  line two"))
    ));
}

#[test]
fn common_legacy_macros_and_booktabs_are_quiet() {
    let src = r#"\documentclass{article}
\begin{document}
\begin{center}
{
\begin{tabular}{lc}
\toprule
\cmidrule(r{0.2cm}){1-2}
A & B \\
\bottomrule
\end{tabular}
}
\end{center}
Use \eg, \ie, \vs, \etal, \etc and BERT\xspace is a model.
\end{document}
"#;
    let (doc, diags) = parse(src, ParseOptions::default());
    assert!(!diags.has_errors(), "{diags}");
    assert!(diags.is_empty(), "unexpected diagnostics: {diags}");
    fn has_table(blocks: &[Block]) -> bool {
        blocks.iter().any(|b| match b {
            Block::Table(_) => true,
            Block::Aligned { blocks, .. } => has_table(blocks),
            _ => false,
        })
    }
    assert!(has_table(&doc.blocks));
}

#[test]
fn nested_tabular_in_a_table_cell_terminates() {
    let src = r#"\documentclass{article}
\newcommand{\tabincell}[2]{\begin{tabular}{@{}#1@{}}#2\end{tabular}}
\begin{document}
{\begin{tabular}{cc}
\tabincell{c}{A} & B \\
C & D \\
\end{tabular}}
\end{document}
"#;
    let (doc, diags) = parse(src, ParseOptions::default());
    assert!(!diags.has_errors(), "{diags}");
    assert!(doc.blocks.iter().any(|b| matches!(b, Block::Table(_))));
}
