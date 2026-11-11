# Architecture (legacy pipeline, historical)

> This document describes the legacy Loom pipeline, not the native `lrs-vm`
> engine.  The primary engine is documented in [`../../README.md`](../../README.md).

```
.tex source
   │
   ▼
lrs-tex ── lexer ── macro expander ── LaTeX parser ── math parser
   │                                                     │
   └────────────────── Document AST ─────────────────────┘
                                   │
                                   ▼
lrs-layout ─ fonts/shaping ─ Knuth–Plass ─ math layout ─ page builder
   │                                                     │
   │                          LayoutCache (paragraphs, math, blocks, pages)
   ▼                                                     │
display lists (glyph runs, rules, anchors, links)
                                   │
                                   ▼
lrs-pdf ─ TrueType subsetter ─ CID fonts ─ ToUnicode ─ PDF 1.7 writer
                                   │
                          PdfCache (pages, fonts)
                                   │
                                   ▼
                              preview.pdf
```

## Front end

`lrs-tex` is intentionally a streaming TeX front end, not a reimplementation of
a full TeX stomach.  The lexer assigns category codes, drops comments, captures
verbatim material and collapses whitespace.  The expander executes definitions,
user environments, conditionals, counters and lengths while the parser consumes
expanded tokens.  The parser builds layout-ready blocks; the math parser works
on collected token slices so a formula can be re-parsed independently.

## Layout

Text is shaped word-by-word with rustybuzz (Latin Modern).  Hyphenation uses the
public-domain Liang patterns, and line breaking is the Knuth–Plass algorithm with
fitness classes, flagged-penalty demerits and a greedy emergency fallback.
Mathematics is laid out with TeX's atom-spacing table, OpenType MATH constants,
vertical delimiter variants and recursive script/fraction/radical rules.

The page builder consumes vertical boxes, glue and penalties, chooses legal
breakpoints, applies top-skip, and writes page numbers, footnotes, TOC entries
and deferred top/bottom floats.  Figures and tables are kept with their
captions; oversized blocks are scaled down to fit the text area.  In
`twocolumn` mode the same vertical material is flowed into two columns per
physical page, with full-width front matter placed above them, deferred
page-width floats and independent per-column footnote areas.  Float queues
are packed to fit and oversized floats are scaled; the final page is
rebalanced across both columns.

## Incrementality

Every cache key is content-addressed:

* `ParagraphLayout` keyed by paragraph id, width, alignment and a document
  context hash (labels, citations, TOC page numbers).
* Display math keyed by equation id, width and context.
* A block's vertical material keyed by block content and layout parameters.
* A page's display list keyed by the hashes of its vertical material.
* A PDF page stream keyed by the display-list hash.
* Parsed font faces, glyph metrics, word-shaping results, TrueType subsets and
  ToUnicode maps.

An editor write that changes one paragraph therefore re-shapes and re-breaks
that paragraph, reuses all other blocks, and replaces one PDF content stream.

## PDF

The writer emits PDF 1.7 directly.  PNG images are decoded to RGB/RGBA and
embedded as Flate-compressed image XObjects (alpha as a separate SMask); JPEG
data is embedded as DCTDecode.  PDF figures are imported as vector Form
XObjects, recursively copying their fonts, images and graphics states.  The
`bib` module provides a small BibTeX database reader that generates a
`thebibliography` environment when a source ships a `.bib` file but no `.bbl`.  Fonts are subsetted without glyph-id
renumbering (simplifying composite handling), embedded as CIDFontType2 with
Identity-H encoding, and accompanied by `W` widths and a `ToUnicode` CMap.
Content streams and font programs use predictable Flate compression.  Bookmarks,
URI link annotations, metadata and a conventional xref table are included.
