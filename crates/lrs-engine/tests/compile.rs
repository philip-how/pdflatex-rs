use lrs_engine::Engine;

#[test]
fn compiles_a_document_to_valid_pdf_header() {
    let mut engine = Engine::new();
    let src = r"\documentclass{article}
\title{Test}
\author{Author}
\begin{document}
\maketitle
\section{One}
Hello, \emph{world}. Inline $x^2+y^2=z^2$ and a list:
\begin{itemize}
\item first
\item second
\end{itemize}
\[
  \int_0^1 x^2\,dx = \frac{1}{3}
\]
\end{document}";
    let result = engine.compile_source("test.tex", src);
    assert!(!result.diagnostics.has_errors(), "{}", result.diagnostics);
    assert!(result.pdf.starts_with(b"%PDF-1.7"));
    assert!(result.pdf.windows(6).any(|w| w == b"/Page "));
    assert_eq!(result.stats.pages, 1);
}

#[test]
fn second_compile_hits_all_layout_caches() {
    let mut engine = Engine::new();
    let src = r"\documentclass{article}
\begin{document}
A paragraph with enough words to require line breaking, hyphenation and a
line width measurement. It also contains some mathematics $a^2+b^2=c^2$.
\end{document}";
    let first = engine.compile_source("test.tex", src);
    let second = engine.compile_source("test.tex", src);
    assert!(!first.diagnostics.has_errors());
    assert!(second.stats.cache_hits > 0, "{:?}", second.stats);
    assert_eq!(second.stats.cache_misses, 0, "{:?}", second.stats);
    assert_eq!(second.stats.pages, first.stats.pages);
}

#[test]
fn page_reference_is_resolved_across_pages() {
    let mut engine = Engine::new();
    let src = r"\documentclass{article}
\begin{document}
\section{First}\label{sec:first}
See page~\pageref{sec:second}.
\newpage
\section{Second}\label{sec:second}
Back to section~\ref{sec:first}.
\end{document}";
    let result = engine.compile_source("refs.tex", src);
    assert!(!result.diagnostics.has_errors(), "{}", result.diagnostics);
    assert_eq!(result.stats.pages, 2);
    assert!(result.stats.layout_passes >= 2);
}

#[test]
fn compiles_inputs_and_images() {
    let mut engine = Engine::new();
    let result = engine.compile_file(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../examples/image.tex")
            .as_path(),
    );
    let result = result.expect("image example");
    assert!(!result.diagnostics.has_errors(), "{}", result.diagnostics);
    assert_eq!(result.stats.pages, 1);
    assert!(result.pdf.windows(13).any(|w| w == b"/Subtype /Ima"));
}

#[test]
fn repeated_image_compile_reuses_layout_and_pdf() {
    let mut engine = Engine::new();
    let first = engine
        .compile_file(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../examples/image.tex")
                .as_path(),
        )
        .expect("image example");
    let second = engine
        .compile_file(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../examples/image.tex")
                .as_path(),
        )
        .expect("image example");
    assert_eq!(second.stats.cache_misses, 0, "{:?}", second.stats);
    assert_eq!(second.stats.pages, first.stats.pages);
}

#[test]
fn compiles_geometry_and_unicode() {
    let mut engine = Engine::new();
    let src = r#"\documentclass{article}
\usepackage[a4paper,margin=1in]{geometry}
\begin{document}
Café, naïve, Ελληνικά. \input{geometry-part}
\end{document}"#;
    let base = std::env::temp_dir().join(format!("loom-geom-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(&base).unwrap();
    std::fs::write(base.join("geometry-part.tex"), "Included.").unwrap();
    let path = base.join("doc.tex");
    std::fs::write(&path, src).unwrap();
    let result = engine.compile_file(&path).expect("geometry doc");
    assert!(!result.diagnostics.has_errors(), "{}", result.diagnostics);
    assert_eq!(result.stats.pages, 1);
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn places_a_top_float_and_keeps_pages_valid() {
    let mut engine = Engine::new();
    let src = r#"\documentclass{article}
\begin{document}
Text before the figure.
\begin{figure}[t]
\centering
\rule{100pt}{30pt}
\caption{A rule.}
\end{figure}
Text after.
\end{document}"#;
    let result = engine.compile_source("float.tex", src);
    assert!(!result.diagnostics.has_errors(), "{}", result.diagnostics);
    assert!(result.stats.pages >= 1);
    assert!(result.pdf.starts_with(b"%PDF-1.7"));
}
