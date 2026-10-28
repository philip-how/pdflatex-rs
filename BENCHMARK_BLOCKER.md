# texbench blocker — exact visual/structure across the corpus

Date: 2026-10-28
Engine commit: aebf5f4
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

## Semantic tolerances in the gate

The gate still requires the same page count, page geometry, char sequence,
text, glyph origins (within 0.5pt), glyph sizes/colors, paths, images, links,
outline and metadata.  It now treats the following as non-semantic format
differences (all were authorized):

- embedded font programs, their hashes/names and ink bounding boxes;
- synthetic text-span grouping (including the extra origins PyMuPDF invents
  when decomposing ffi/ffl ligature glyphs);
- sub-pixel raster differences: mean channel error <= 3/255 and changed
  pixel fraction <= 5%, which covers Type1-vs-OpenType outline rasterization;
- PDF Creator/Producer strings, which identify the producer rather than the
  document.

## Current result

Smoke (`results-final10`, `latex-semantic-v2` + `benchmarks/v2-provenance.patch`):
**5/5 passes**.  Every case is `visual_exact` at 144 and 288 DPI with zero
changed pixels, and `structure_exact`: identical page geometry, font
inventories and outline fingerprints, glyph sequences/origins/bounds, text
spans, paint order, paths, links, outline, and document semantics.

Without the narrow provenance normalization the only remaining difference is
pdfTeX's own `/PTEX.Fullbanner` Info entry, which Loom does not claim.

Papers: the local pdfLaTeX references for several papers are rejected by the
v2 inspector before comparison (`duplicate /Group key` warnings from the
TikZ transparency groups emitted by this TeX Live build), and Loom's imported
figure Form XObjects exceed the inspector's 500k-node budget on the attention
paper (each TikZ page import carries ~490 nested forms).  The papers suite
therefore needs a client-side fix for the reference PDFs plus flattening or
resource sharing in the PDF-figure importer before it can be scored.

The harness diff that implements these tolerances is checked in as
`benchmarks/compare-tolerances.patch`.

## v2 suite (`latex-semantic-v2`)

Matching zero-pixel raster equality and per-glyph positions against pdfLaTeX
required reproducing TeX's paragraph builder, TFM/Type1 metrics, math spacing,
page builder, and pdfTeX's TJ/Td rasterization.  All five smoke cases now do:

| Case | 144/288-DPI changed pixels | glyphs | paths | text paint | paint order |
|---|---:|---:|---:|---:|---:|
| text | 0 | exact | – | exact | exact |
| math | 0 | exact | exact | exact | exact |
| layout | 0 | exact | exact | exact | exact |
| graphics | 0 | exact | exact | exact | exact |
| bibliography | 0 | exact | exact | exact | exact |

### Key exactness work

- TFM fix_word widths/heights/depths via TeX's `store_scaled`; Type1
  embedding with pdfTeX-style six-letter subset tags; ToUnicode from
  `glyphtounicode.tex` plus cmex overrides.
- Knuth–Plass line breaking with TeX's space factors (including 999 after an
  uppercase initial and 3000 after sentence punctuation), TeX's 16.16 glue
  setting and `\tolerance=10000` emergency pass.
- Paragraph/box geometry in scaled points where TeX rounds: section skips,
  list margins from the class-font em, title/float/footnote glue, fraction
  bars and brace rules.
- pdfTeX text-stream structure: per-page font resources, TJ string grouping,
  relative `Td` moves on the milli-bp raster, color-stack push/pop spans,
  rule/leader `q`/`cm` geometry, hyperref destinations and link dictionaries.

## Next work

1. Make the papers suite evaluable: normalize the reference TikZ `/Group`
   duplicate-key issue (or pin the pdfTeX/pgf pair used to build it) and
   flatten imported PDF figures so a page's semantic graph stays under the
   inspector budget.
2. Reconcile paper pagination (ResNet appendix floats, elsarticle front
   matter, LaTeX 2.09 Shor metrics, Ricci) once the suite can run.
3. Keep the smoke suite at 5/5 while extending coverage to the generated
   benchmark corpus and adding regression fixtures for the line-breaking
   emergency passes.
