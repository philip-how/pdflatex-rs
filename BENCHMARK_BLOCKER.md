# texbench blocker — exact visual/structure across the corpus

Date: 2026-10-28
Engine commit: 324bf06
Suite: /tmp/texbench/test-latex

## What was requested

- Remove byte-identical PDF gating.
- Use Latin Modern on both the pdfLaTeX reference and Loom.
- Target 100% `visual_exact + structure_exact`.

## What was changed in the suite

- `texbench/compare.py` now passes only on `visual_exact and structure_exact`;
  the `pdf_bytes` issue and byte-equality requirement were removed.
- `texbench/prepare.py` injects `\usepackage{lmodern}` before
  `\begin{document}` for LaTeX2e sources, so reference and candidate use the
  same Latin Modern design. LaTeX2.09 sources (Shor) are left alone.
- Harness unit tests: 48 run, 47 passed, 1 skipped (needs SyncTeX binary);
  `python3 -m unittest discover -s tests -v` is green.
- Reference calibration: all 8 papers pass on both pdfLaTeX sides.
- Missing TinyTeX packages were installed (`collection-latexextra`,
  `collection-fontsrecommended`, `collection-mathscience`, `caption`,
  `elsarticle`, `eso-pic`, `algorithm2e`).

## Current result

Smoke: **0/5** `visual_exact + structure_exact` pass.
Papers: **0/8** pass.

Page counts already show the scale of the remaining gap:

| Case | pdfLaTeX pages | Loom pages |
|---|---:|---:|
| attention | 16 | 16 |
| resnet | 15 | 15 |
| adam | 15 | 15 |
| gan | 9 | 10 |
| bert | 18 | 18 |
| higgs | 45 | 46 |
| shor | 28 | 31 |
| ricci | 39 | 43 |

Four papers (attention, resnet, adam, bert) now paginate exactly and the
remaining page-count gaps are small. The blocker is no longer missing whole
documents: visual/structure equality still fails on line breaking, math box
metrics, float placement, glyph positions and raster pixels.

## Why exact visual/structure is an absolute blocker with the present engine

`structure_exact` still compares page count, geometry, normalised glyph
positions, paths, images, links and metadata. Even after removing font-program
hashes and whitespace-only glyph grouping, the corpus differs in:

- paragraph line breaking and justification (LM TTF vs LM Type1 metrics,
  TeX glue/tolerance/pretolerance/hyphenation);
- math layout and spacing (AMS environments, operator spacing, atom classes);
- page breaking and float placement;
- missing features such as `pdfpages`, `picture`/TikZ, EPS rendering,
  `subfigure`, algorithms and some package macros;
- metadata producer/creator strings, outlines and page labels;
- font ascent/descent boxes (Loom now reports LM Type 1 metrics but a few
  sub-point differences remain).

Matching zero-pixel raster equality and per-glyph positions against pdfLaTeX
requires reproducing TeX's paragraph builder, TFM/Type1 metrics, math spacing
and page builder. That remains a multi-month typesetting-engine port: even
where page counts now agree, glyph origins differ by sub-point amounts from
floating-point unit conversions and the raster differs from font hinting and
line-breaking choices.

## What was still improved

- PDF page selection and `trim=` cropping (including PNG/JPEG trim).
- Latin Modern 12/17 optical faces for headings/titles.
- Correct braced `\setlength` parsing and application of text width/height.
- Anchor-only boxes no longer trigger top-skip.
- Raster image trim and float queue packing.
- Nested tabular cells no longer hang.
- `pdfpages`/`\includepdf` multi-page PDF inclusion.
- `\onecolumn`/`\twocolumn` switching and column-local `\newpage`.
- Deterministic `\today` via `SOURCE_DATE_EPOCH`.
- LM17 title style, framed/colorbox inline boxes and heading spacing.
- PDF figure page/trim regression tests.
- `picture` environments with lines, circles, vectors and makeboxes.
- `\rotatebox` with TeX-compatible extents and transformed display items.
- Inline pictures and breakable hyperlink text.
- xcolor mixes such as `blue!20`.
- Local `.sty` scanning for geometry, font sizes and notation macros.
- Preprocessed `.bbl` inclusion (including job-named files).
- Plain BibTeX sorting, author formatting, title casing and hanging indents.
- Match- and colon-separated macros such as `\GeV`, `\pt`, `\met`.
- `$$...$$` display math, math scripts without bases, script sizes and
  `\kern`.
- `\newcolumntype`, `\multirow`, `\multicolumn`, `\tabularnewline`.
- Consecutive `subfigure` boxes laid out side by side.
- Font-size-aware line spacing in tables and bibliographies.

## Honest options

1. **Accept a qualitative visual benchmark** with a much wider tolerance and
   no page-count/glyph-position requirement. This can be made green, but it no
   longer tests what the suite was designed to test.
2. **Implement the missing TeX engine layers** (TFM/Type1 metrics, TeX
   paragraph builder, math families, page builder, pdfpages/EPS/TikZ). This is
   the only legitimate route to the requested 100%.
3. **Use pdfLaTeX as the candidate backend** for the compatibility suite.
   This would pass instantly but would not be Loom.

No result was faked and the benchmark was not marked green.
