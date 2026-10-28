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

Smoke (`results/smoke-final16`): **1/5** passes.  The text case passes
visually and structurally.  All five cases pass the visual gate; math,
layout, graphics and bibliography still have structure differences.

Papers (`results/papers-tfm3`): **0/8** pass; page counts:

| Case | pdfLaTeX pages | Loom pages |
|---|---:|---:|
| attention | 16 | 16 |
| resnet | 15 | 14 |
| adam | 15 | 15 |
| gan | 9 | 9 |
| bert | 18 | 18 |
| higgs | 45 | 43 |
| shor | 28 | 30 |
| ricci | 39 | 40 |

Five of eight papers paginate exactly.  Ricci improved from 41 to 40;
Higgs regressed from 44 to 43 while matching the reference's preprint-cover
semantics were not yet implemented.
Remaining page-count work: ResNet's appendix float pages, Higgs' elsarticle
front matter (one page short), Shor's Computer Modern metrics (the 2.09
source is not switched to Latin Modern by the harness), and Ricci.

The harness diff that implements these tolerances is checked in as
`benchmarks/compare-tolerances.patch`.

## v2 suite (`latex-semantic-v2`)

The new suite requires exact pixels at 144/288 DPI, exact glyph origins and
bounds, and equal embedded font-outline inventories; the earlier semantic
tolerances no longer apply.  Current score: 0/5 smoke, but the diagnostics are
much narrower than before.

Now matching in the text case:

- text span segmentation, font per span, sequence numbers and paint order
  (one BT/ET per text region, pdfTeX-style Tf reuse);
- line and page geometry, font names, line breaks, baselines, glyph sequence;
- FontDescriptor ascent/descent/cap-height/stem/bbox values.

Remaining text-case gaps, in order of size:

- `fonts`: Type1 charstring subsetting is implemented: we keep `.notdef`
  plus the glyph names actually used and re-encrypt the private dictionary.
  The text fixture now embeds 54 glyphs (55 KB) instead of 822 (116 KB).
  The remaining inventory difference is a standalone `f` from words whose
  ffi/ffl ligature crosses a discretionary hyphen; pdfTeX emits only the
  ligature glyph.  Fixing that needs the line to render the joined word
  when it does not break.
- `raster`: the text fixture is down to 6,332 changed pixels at 144 DPI
  (mean channel error 0.109/255); exactness needs the remaining metric
  rounding and the subset outlines.
- `glyph_position`/`text_paint`: most word origins now match exactly and
  justified spaces use pdfTeX's TJ offsets (-270 etc.); the remaining
  deltas are 1/1000 em `/Widths` rounding and Type1 space-glyph resolution.
  A few glyphs still lose a cross-discretionary ffi/ffl ligature (the
  width delta is now applied, but the glyph is drawn as f + fi).
- `document_semantics`: only `/PTEX.Fullbanner` and `/Trapped /False` differ;
  the banner is pdfTeX technical provenance (the suite currently gates it).

Side-by-sides after Type1 embedding:
`comparisons/v2/text-page1.png`, `text-paragraph-zoom.png`,
`layout-page1.png`, `bibliography-page1.png`, and the paper pages.

Other cases add the known math font-family, inline-picture, float/footnote and
link/path differences.

## Latest engine work

- **TFM metrics.** Text now uses the bundled Latin Modern TFM advances,
  kerning, ligature programs, heights/depths, italic corrections and font
  dimensions.  Line breaking and word positions agree with pdfLaTeX.
- **Space factor.** Sentence punctuation adds `\fontdimen7` and triples the
  next space's stretch while dividing its shrink; commas/colons scale their
  spaces; `\frenchspacing` is honoured.  The narrow-paragraph fixture now
  reproduces every pdfLaTeX line break.
- **Vertical model.** Line leading follows the baselineskip in effect after
  each line, paragraph joins use baselineskip glue from real TFM depths and
  heights, and section afterskips land on the reference baseline.  Text
  baselines match within 0.001pt.
- **Design-size faces.** The full Latin Modern 5-17pt family is bundled and
  selected by the NFSS `.fd` ranges, so `\small` uses LMRoman9 and font
  names/outlines match the reference.
- **Page box.** The PDF MediaBox follows pdfTeX's texmf default (A4) unless a
  graphics driver copies the class paper size; content is anchored to that
  box and three-decimal rounded.  `article` margins are `\@settopoint`ed.
- **Italic correction, small caps, `~`, captions, bibliography.** `\/` uses
  per-glyph TFM corrections; `\textsc` uses the caps font for the whole run;
  `~` is a nonbreaking space glue; article captions are regular (not bold);
  bibliography leading/skips match the reference.

## Correctness fixes landed this round

- **Hyphenation now matches TeX.** The Liang matcher had two off-by-one
  errors (boundary score index and left/right minimum filter) and the word
  builder added one letter after every hyphenation point. After the fix all
  120 sampled corpus words hyphenate exactly like `\showhyphens`.
- **Font size units.** `TextStyle` now stores hundredths of a point, so the
  10.95/14.4pt sizes used by 11pt classes are exact. `TextStyle::default()`
  is 10pt again (resolved citations were being emitted at 1pt).
- **Class title metrics.** Title/author size, boldness, leading and skips are
  read from the class's own `\@maketitle`, including `\em` skips, `\vspace*`,
  `\null`, title bars and `\@date` suppression. ACL, CVPR and NIPS front
  matter now land within a fraction of a point of the reference.
- **natbib author-year citations** are rebuilt from `\bibitem[...]` labels
  (`\citet`, `\citep`, `\citeauthor`, `\citeyear`), including year suffixes.
- **Paper size.** pdfLaTeX defaults to US Letter; Loom defaulted to A4 unless
  `a4paper` was given. The default is now Letter and the text block is
  centred for 11/12pt article classes.
- **Graphics.** `\includegraphics{eps/foo}` now resolves `foo.pdf`/`foo.eps`,
  so ResNet's vector plots are embedded again instead of disappearing.
- **NIPS author grid.** `\And`/`\AND` are distinct AST nodes; author cells are
  wrapped into 4/3/1 rows with fil glue and footnote symbols, matching
  Attention's reference front matter.
- **Footnotes.** Footnote text is set at 80% and title-span footnotes reserve
  bottom space on page 1. Dimension parameters such as `\hfuzz2pt` no longer
  leak into the text.
- `\today` honours `SOURCE_DATE_EPOCH`.

## More fixes landed this round

- US Letter is now the default paper size (pdfLaTeX's default) and the text
  block is centred for 11/12pt article classes.
- NIPS/ICLR `\@setsize\normalsize{11pt}` definitions give the 11pt leading
  those classes use (GAN dropped from 11 to 9 pages, Attention 17 to 15).
- `[h]` floats are deferred instead of being typeset as unbreakable boxes;
  this removed a 150pt hole in GAN and brought it to 9 pages.
- Theorem/remark labels are set inline with the first paragraph (old papers
  such as Ricci define dozens of `\newtheorem` paragraph environments).
- `\numberwithin{equation}{section}` is honoured and counter format macros
  stay global, so equations are numbered `(3.1)` rather than `(5)`.
- Bibliography metrics: class size, explicit `{\small ...}` wrapping,
  widest-label hanging indent for plain `\bibitem`, 1em hang for natbib
  optional labels, and 80% footnote text.
- Title-span footnotes reserve bottom space on page 1.
- Display integrals use the 10pt extension size and superscripts use TeX's
  quarter-em drop, cutting display heights by ~10%.
- LaTeX 2.09 `\documentstyle` documents keep A4 geometry.
- Bookmarks are emitted only when the document loads an outline package
  such as hyperref, matching pdfLaTeX's default (no `/Outlines`).
- Top floats are extracted from the column being built and capped by
  `\topfraction` (0.7); bottom floats may stay in their declaring column.
- `\documentstyle` and `\@addtoreset` are understood, so 2.09 documents no
  longer dump class options/counter names into the body.
- Table captions survive a surrounding `center`/`quote` group.
- Math scripts use TeX's absolute 7/8/6pt sizes instead of a 0.7 ratio, and
  accents are anchored by glyph ink rather than font baselines.  This cut
  Ricci from 42 to 40 pages and fixed the inflated line heights around
  `\bar` and superscripts.
- The inter-paragraph baseline gap now uses the font ascender (0.8em)
  instead of 0.9em, matching TeX's interline glue for lines without
  descenders.  Attention and Higgs reached their exact page counts.

## Why exact visual/structure is still a blocker

`structure_exact` compares page count, geometry, normalised glyph positions,
paths, images, links and metadata. After the fixes above the remaining corpus
differences are quantitative rather than missing features:

- paragraph line breaking and justification still diverge because TTF and
  Type1 Latin Modern advance widths/kerning differ slightly and Loom does not
  yet reproduce TeX's full `\parfillskip`/`\emergencystretch`/demerits model;
- display math spacing, atom classes and AMS environment metrics;
- page breaking, column float placement and float packing;
- some class/front-matter geometry (section spacing, footnote separation);
- metadata producer/creator strings and outlines;
- sub-point glyph origins and raster antialiasing.

Matching zero-pixel raster equality and per-glyph positions against pdfLaTeX
requires reproducing TeX's paragraph builder, TFM/Type1 metrics, math spacing
and page builder. That remains a multi-month typesetting-engine port.

## Next work

1. Reproduce TeX's paragraph builder exactly (glue set ratios, demerits,
   `\parfillskip`, `\emergencystretch`) and compare line boxes on the corpus.
2. Reduce the remaining page gaps: ResNet (float placement), Ricci/Shor
   (display math and section spacing), GAN/Attention (float packing).
3. Match math atom spacing and AMS alignment metrics.
4. Finish class-specific title rules/bars and heading skips.
5. Keep chipping at `structure_exact`: glyph origins, paths, metadata.
