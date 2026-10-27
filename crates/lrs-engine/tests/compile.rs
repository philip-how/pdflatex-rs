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

fn minimal_pdf() -> Vec<u8> {
    let content = b"1 0 0 rg 10 10 80 80 re f\n";
    let objects = [
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 4 0 R >>".to_vec(),
        format!(
            "<< /Length {} >>\nstream\n{}\nendstream",
            content.len(),
            String::from_utf8_lossy(content)
        )
        .into_bytes(),
    ];
    let mut out = b"%PDF-1.4\n".to_vec();
    let mut offsets = Vec::new();
    for (i, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n", i + 1).as_bytes());
        out.extend_from_slice(body);
        out.extend_from_slice(b"\nendobj\n");
    }
    let xref = out.len();
    out.extend_from_slice(format!("xref\n0 {}\n", objects.len() + 1).as_bytes());
    out.extend_from_slice(b"0000000000 65535 f \n");
    for offset in &offsets {
        out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{}\n%%EOF\n",
            objects.len() + 1,
            xref
        )
        .as_bytes(),
    );
    out
}

#[test]
fn embeds_a_vector_pdf_figure() {
    let base = std::env::temp_dir().join(format!("loom-pdffig-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(&base).unwrap();
    std::fs::write(base.join("figure.pdf"), minimal_pdf()).unwrap();
    let src = r#"\documentclass{article}
\begin{document}
Before.
\includegraphics[width=200pt]{figure.pdf}
After.
\end{document}"#;
    let path = base.join("doc.tex");
    std::fs::write(&path, src).unwrap();
    let mut engine = Engine::new();
    let result = engine.compile_file(&path).expect("pdf figure");
    assert!(!result.diagnostics.has_errors(), "{}", result.diagnostics);
    assert!(result.pdf.windows(12).any(|w| w == b"/Subtype /Fo"));
    assert!(result.stats.pages >= 1);
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn keeps_tall_blocks_and_never_drops_content() {
    let mut engine = Engine::new();
    let src = r#"\documentclass{article}
\begin{document}
\noindent\rule{300pt}{500pt}

\noindent\rule{300pt}{500pt}
\end{document}"#;
    let result = engine.compile_source("tall.tex", src);
    assert!(!result.diagnostics.has_errors(), "{}", result.diagnostics);
    assert!(result.stats.pages >= 2, "tall blocks should use two pages");
}

#[test]
fn resolves_a_bib_file_without_bbl() {
    let base = std::env::temp_dir().join(format!("loom-bib-engine-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(&base).unwrap();
    std::fs::write(
        base.join("refs.bib"),
        "@article{k, author={A. Author}, title={A Paper}, journal={J}, year={2024}}",
    )
    .unwrap();
    let src = r#"\documentclass{article}
\begin{document}
See \cite{k}.
\bibliographystyle{plain}
\bibliography{refs}
\end{document}"#;
    let path = base.join("paper.tex");
    std::fs::write(&path, src).unwrap();
    let mut engine = Engine::new();
    let result = engine.compile_file(&path).expect("bib document");
    assert!(!result.diagnostics.has_errors(), "{}", result.diagnostics);
    assert!(result.diagnostics.is_empty(), "{}", result.diagnostics);
    assert_eq!(result.stats.pages, 1);
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn compiles_a_two_column_document() {
    let mut engine = Engine::new();
    let src = r#"\documentclass[10pt,twocolumn]{article}
\title{A Two-column Test}
\author{Someone}
\begin{document}
\maketitle
\begin{abstract}
An abstract that spans the full text block above the columns.
\end{abstract}
\section{First}
This paragraph is long enough to wrap in a narrow column. This paragraph is
long enough to wrap in a narrow column. This paragraph is long enough to wrap
in a narrow column.
\section{Second}
More text with a footnote.\footnote{A column footnote.}
\end{document}"#;
    let result = engine.compile_source("twocolumn.tex", src);
    assert!(!result.diagnostics.has_errors(), "{}", result.diagnostics);
    assert_eq!(result.stats.pages, 1);
    assert!(result.pdf.starts_with(b"%PDF-1.7"));
}

#[test]
fn compiles_a_page_width_table_in_two_columns() {
    let mut engine = Engine::new();
    let src = r#"\documentclass[10pt,twocolumn]{article}
\begin{document}
Text before the wide float. Text before the wide float. Text before the wide
float. Text before the wide float.
\begin{table*}[t]
\centering
\begin{tabular}{lcc}
\hline
A & B & C \\
\hline
1 & 2 & 3 \\
\hline
\end{tabular}
\caption{A wide table.}
\end{table*}
Text after the wide float.
\end{document}"#;
    let result = engine.compile_source("wide.tex", src);
    assert!(!result.diagnostics.has_errors(), "{}", result.diagnostics);
    assert!(result.stats.pages >= 1);
    assert!(result.pdf.starts_with(b"%PDF-1.7"));
}

#[test]
fn queues_many_floats_across_pages() {
    let mut engine = Engine::new();
    let mut src = String::from("\\documentclass{article}\n\\begin{document}\n");
    for _ in 0..8 {
        src.push_str(
            "\\begin{figure}[t]\n\\centering\n\\rule{100pt}{80pt}\n\\caption{A figure.}\n\\end{figure}\n",
        );
    }
    src.push_str("Body text after the float block.\n\\end{document}\n");
    let result = engine.compile_source("floats.tex", &src);
    assert!(!result.diagnostics.has_errors(), "{}", result.diagnostics);
    assert!(
        result.stats.pages >= 3,
        "many floats should be queued over several pages"
    );
}

#[test]
fn compiles_a_trimmed_pdf_figure() {
    let base = std::env::temp_dir().join(format!("loom-pdftrim-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(&base).unwrap();
    std::fs::write(base.join("figure.pdf"), minimal_pdf()).unwrap();
    let src = r#"\documentclass{article}
\begin{document}
\includegraphics[page=1,trim=10 10 10 10,clip,width=80pt]{figure.pdf}
\end{document}"#;
    let path = base.join("doc.tex");
    std::fs::write(&path, src).unwrap();
    let mut engine = Engine::new();
    engine.set_compress(false);
    let result = engine.compile_file(&path).expect("trimmed pdf figure");
    assert!(!result.diagnostics.has_errors(), "{}", result.diagnostics);
    assert!(result.pdf.windows(3).any(|w| w == b"W n"));
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn includes_all_pages_of_an_external_pdf() {
    let base = std::env::temp_dir().join(format!("loom-includepdf-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(&base).unwrap();
    let mut engine = Engine::new();
    let inner = engine.compile_source(
        "inner.tex",
        "\\documentclass{article}\\begin{document}one\\newpage two\\end{document}",
    );
    std::fs::write(base.join("inner.pdf"), &inner.pdf).unwrap();
    let src = r#"\documentclass{article}
\usepackage{pdfpages}
\begin{document}
\includepdf[pages=1-last]{inner.pdf}
\end{document}"#;
    let path = base.join("outer.tex");
    std::fs::write(&path, src).unwrap();
    let result = engine.compile_file(&path).expect("included pdf");
    assert!(!result.diagnostics.has_errors(), "{}", result.diagnostics);
    assert_eq!(result.stats.pages, 2);
    let _ = std::fs::remove_dir_all(&base);
}
