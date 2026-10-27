use lrs_tex::{parse, Block, ParseOptions};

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
    assert!(doc.blocks.iter().any(|b| matches!(b, Block::Heading(h) if h.number == "1")));
    assert!(doc.blocks.iter().any(|b| matches!(b, Block::List(_))));
    assert!(doc.blocks.iter().any(|b| matches!(b, Block::DisplayMath(_))));
    assert_eq!(doc.labels.get("eq:e").and_then(|l| l.number.clone()).as_deref(), Some("1"));
    assert_eq!(doc.footnotes.len(), 0);
}
