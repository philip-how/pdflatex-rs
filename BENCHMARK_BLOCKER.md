# texbench blocker — exact visual/structure across the corpus

Date: 2026-10-30
Engine commit: 2b36d3b (plus the current layout/math work)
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

Papers: all eight corpus PDFs now build, and seven of the eight match
pdfLaTeX's page count exactly:

| Paper | pdfLaTeX pages | Loom pages |
|---|---:|---:|
| attention | 16 | 16 |
| bert | 18 | 18 |
| higgs | 45 | 45 |
| shor | 28 | 28 |
| resnet | 15 | 15 |
| adam | 15 | 15 |
| gan | 9 | 9 |
| ricci | 39 | 40 |

Structural fixes in this round: the elsarticle preprint cover, title and
author sizes; per-column top-float lists for two-column papers; LaTeX 2.09
margins/text height/running heads; `\bibitem[author(year)]` labels and
author-year/compressed numeric citations; bibliography `\itemsep`; float
captions taking the class size and separator; `\flushleft` ragged-right
paragraphs without needless hyphenation; shared `\thanks` marks and
`\footnotemark[n]`; CVPR's italic full-width abstract.

Text now uses pdfTeX's OT1 accent constructions (separate accent glyph plus
base, LaTeX's cedilla overlay and the `\r{A}` composite), `\left`/`\right`
delimiter targets are computed in scaled points (so cmex extension recipes
are chosen like TeX), `\mid`/`\not`/`\setminus`/`\cdot` use the cmsy
glyphs, text `\ldots` is three periods separated by fontdimen3, the
`\LaTeX` logo uses the script-size raised A and lowered E, and displayed
equation labels on `\nonumber` rows resolve to the next numbered row.

Paragraph breaking now charges `\hyphenpenalty` and merges active nodes
per fitness class with TeX's later-candidate tie-break, which removed most
spurious hyphenation.  A blank line after comment-only lines again ends a
paragraph, table cells are shifted from the table's first-row baseline,
bibliography labels stay with their first line, and theorem headings join
the first paragraph even when a leading `\label` creates an anchor block.

The same round added real here-floats: `[h]`/`[ht]` floats are placed in
the column when they fit, otherwise queued behind earlier floats of the same
kind while the following text fills the page.  Fixed-width table cells are
measured at their column width, rows use the real cell depth, and tabulars
inside figures are laid out as static tables.  GAN's figures now render
their embedded vector PDFs and labels, and every float lands on the
reference page:

| GAN page | reference | Loom |
|---|---|---|
| 3 | Figure 1 | Figure 1 |
| 6 | Table 1 | Table 1 |
| 7 | Figures 2, 3 | Figures 2, 3 |
| 8 | Table 2 | Table 2 |

GAN word-sequence parity by page is now 0.987, 0.998, 0.996, 0.976, 0.982,
0.996, 0.985, 1.000, 0.997.  The v2 comparator reports 96 text
differences, 842 glyph-style differences and no structural issues; the
remaining differences are a handful of hyphenation/line-break choices,
display-math spacing, and figure-image scaling/position.

Ricci is math-heavy: the remaining page comes from display-math spacing and
paragraph line breaks (candidate body starts two pages later, bibliography
two pages earlier), not from missing content.

Additional parity work since the first 45-page result:

- MathParser's nested-group reader dropped the first character after every
  inner `{`; accent bases inside `\mbox` were lost (`K\"{a}hler` became
  `Khler`).  Fixed; accented names now type correctly.
- Single-column margins truncate `\oddsidemargin` like `\@settopoint`, and
  paragraph indents use the TFM quad (12pt article: 17.625pt), matching
  pdfLaTeX's text origin and indent exactly.
- `\url`/`\nolinkurl` emit zero-width breakpoints between characters, so
  long URLs in BERT's Table 1 caption wrap like url.sty instead of stretching
  a short first line and making the table taller.
- NIPS camera-ready `\@noticestring` is emitted at the reference baseline
  on page 1; the attention title page now matches the conference footer.
- Metadata: Info keys are populated only from `\hypersetup{pdf...}`, and
  `bookmarks=false` suppresses the outline.  ResNet's metadata and outline
  checks now pass; only document_semantics remains on that paper.

The local pdfLaTeX references for attention and BERT are still rejected by
the v2 inspector before comparison (`duplicate /Group key` warnings from the
TikZ transparency groups emitted by this TeX Live build).  The attention
candidate's inspector-budget problem is gone: per-page resource dictionaries
now list only painted images, so its semantic graph is 82,861 nodes (the
Higgs graph is 96,696).  Those two references need a client-side inspector
fix before they can be scored.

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

## Font family support

The latin-modern benchmark profile appends `\usepackage{lmodern}` after a
class's own font choices, so an explicit lmodern request now wins over a
previously loaded `times` package.  Documents outside that profile still get
the class font:

- Times/nips14submit without lmodern -> bundled Nimbus Roman and Nimbus Sans;
- LaTeX without lmodern -> bundled Computer Modern text and CM math;
- Nimbus Sans for elsarticle `times`/`helvet`;
- TS1 section/paragraph signs use bundled cm-super SFRM1000;
- `\mathbb` uses MSBM10 and `\bm` letters use CMMIB10, like pdfLaTeX;
- footnote marks use the math-symbol face at the marker size.

All Type1 programs, AFMs and TFMs are checked in with the URW and CM
license/notice files.  Remaining font-family gaps are small design variants
(CMR9/CMR5 and Nimbus Sans at some sizes) rather than whole-document
selection.

## Recent fixes

- Two-column pages that also carry a `table*`/`figure*` now keep wide
  floats in the full-width top area and pack narrow floats per column;
  previously the single-column packer silently dropped every `WideFloat`,
  so BERT's appendix figures (14- and 24-image Form XObjects) and ResNet's
  wide figures were absent.
- A `\multicolumn` cell no longer determines a single column's natural
  width, so five-column leaderboard tables fit their column.
- `\textsc`/`\textbf`/`\textsf`/`\texttt` inside math emit real text
  runs at script size (caps face for `\textsc`) instead of math italics.
- Top floats fill column 0's `\topfraction` area before column 1, matching
  TeX's output routine.

## Corpus metrics (v2 comparator, 100 DPI compare of the current PDFs)

| Paper | text diffs | glyph-style | glyph-position | main cause |
|---|---:|---:|---:|---|
| gan | 85 | 841 | 26,270 | hyphenation/line breaks, figure images, display spacing |
| attention | 354 | 22,082 | 6,748 | microtype per-line font expansion |
| resnet | 893 | 2,644 | 34,627 | two-column float/table flow, line breaks |
| bert | 1,299 | 10,065 | 33,943 | wide-float page placement, table text order |

The style counts include the reference's per-line microtype expansion on
attention; the position counts are dominated by pages that differ by one
line at a page boundary, not by individual glyph metrics.

## Dimension-parsing fixes

- `\setlength{\tabcolsep}` (absolute or em) is now read and resolved at
  the table's own font size, so BERT's 0.3em tabular padding matches.
- `@{}` column guards suppress the outer tabcolsep.
- `\parindent 1em`, `\topsep 4pt`, `\baselineskip ...em` now resolve
  em/ex against the current font size instead of being treated as
  point values.
- enumitem `\begin{itemize}[leftmargin=1em]` is retained on the list and
  used by the list layout.

These changes made BERT's paragraph indent (82.9pt) and first bullet's
line breaks match the reference, and cut BERT text differences by ~150.

## Next work

1. Microtype: attention's reference PDF uses per-line horizontal font
   expansion (text matrices around 0.98..1.02).  This is the dominant style
   difference on that paper; implement expanded font instances or the
   equivalent horizontal text scaling.
2. Display spacing: amsmath align displays need an extra above-skip and row
   strut compared with plain equations.  A minimal `align` is ~15pt too high
   and its rows ~4pt too tight, which is what still shifts GAN page 5 and
   later pages by one line.
3. Page boundaries: several papers miss or gain exactly one line at a page
   bottom (GAN page 4/5, page 6; BERT/ResNet sections).  Fixing display and
   float separation heights by fractions of a point should recover these.
4. Figure-image geometry: embedded matplotlib/TikZ PDFs are still scaled or
   positioned by a fraction of a point inside tabular cells, and some figure
   labels land one image row too low.
5. Remaining hyphenation: a dozen words still break at different points in
   GAN, mostly near sentence-ending spaces.  Audit space-factor and
   `\emergencystretch` handling against TeX's second/emergency passes.
6. Ricci pagination (40 vs 39): display-math spacing and paragraph line
   breaks still cost one page; the body starts two pages late and the
   bibliography two pages early.
7. ResNet/BERT destination coordinates and outlines: the name trees match but
   headings, floats and citations still land at slightly different positions
   because the underlying line/float layout differs.
8. Keep the smoke suite at 5/5 and extend it with regression fixtures for the
   parser/spacing bugs fixed here.
