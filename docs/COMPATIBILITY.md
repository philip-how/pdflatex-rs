# LaTeX compatibility

This is a living document.  The goal is correctness-first compatibility with
the document-level LaTeX that authors actually write, not byte-for-byte
emulation of TeX's error recovery.

## Supported

- `article`, `report`, `book` document classes (10/11/12pt options)
- `\title`, `\author`, `\date`, `\maketitle`, `abstract`
- `\part`, `\chapter`, `\section`, `\subsection`, `\subsubsection`,
  `\paragraph`, starred variants, `\appendix`
- paragraphs, indentation, justification, `\noindent`, `\centering`,
  `raggedright`, `raggedleft`, `\\`, `\newline`, page breaks
- font families/weights/shapes, `\emph`, sizes, underline, small caps,
  colors, hyperlinks, `\url`
- `itemize`, `enumerate`, `description`, nested lists
- `equation`, `align`, `gather`, `multline`, `eqnarray`; matrices, cases,
  fractions, radicals, scripts, big operators, delimiters, accents, AMS
  symbols, operator names, `\text`
- `tabular` with `l/c/r/p{...}` columns, rules, `\multicolumn`
- `figure`/`table` environments, captions, `tabular`, `\includegraphics`
  placeholder frames
- `theorem`/`lemma`/... via `\newtheorem`, `proof`
- `\label`, `\ref`, `\eqref`, `\pageref`, `\cite` and `thebibliography`
- footnotes (page-bottom areas with rule and numbering)
- `\tableofcontents` with dot leaders and page numbers
- `verbatim`/`lstlisting` blocks and inline `\verb`
- hyperlinks (`\href`, `\url`) and PDF bookmarks
- `\newcommand`, `\renewcommand`, `\providecommand`, `\def`, `\let`,
  user environments, `\newif` conditionals, counters, `\setlength`

## Not yet implemented

- Full TeX macro semantics: delimited parameters, `\catcode`, expansion
  side-effect corner cases, arbitrary `\output` routines
- BibTeX/Biber execution (bibliographies must be authored inline)
- included image decoding (a labelled frame is emitted for
  `\includegraphics`)
- page-migrating floats and two-column layout
- arbitrary paper geometry (`geometry` is parsed as a no-op)
- multi-column layout, floats that migrate across pages
- PostScript/Type1 fonts, OpenType CFF embedding
- advanced packages (TikZ, hyperref options, microtype, biblatex)

Unsupported commands produce a diagnostic and degrade gracefully; they do not
abort the compile.
