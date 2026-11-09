# M3.3: line-broken text and list removal

Status: **candidate implementation** on `t3/fix-fonts-list-removal` (parent
font/PDF candidate `4f39fd9` plus the four focused corrections).  Schema
stays **17**: the new primitives only add eqtb meanings, not serialized
layout, and a freshly built genuine `pdflatex.lfmt` loads with that header.
This is not M3 acceptance and does not change `PLAN.md`.

## API

- `nodes::delete_last` ports `tex.web` §1257 `remove_item`/`delete_last`:
  - `\unskip`, `\unkern`, `\unpenalty` are registered with tex.web's node
    type (`glue_node` 10, `kern_node` 11, `penalty_node` 12);
  - only the current list tail is inspected; a char node, a different tail
    type, or a shorter/empty list is a silent no-op;
  - the predecessor scan skips a discretionary's `replace_count` nodes and
    refuses to remove a tail that is itself inside the replacement list;
  - detaching sets the predecessor's link to null, then `flush_node_list`
    frees the removed node and every subtree it owns exactly once.  Glue
    leaders, discretionary pre/post lists and math sublists therefore cannot
    leak or be double-freed.
- Top-level vertical mode (`mode = vmode`, empty current list) reports the
  source apology exactly when the requested item is not `\unskip`-after-
  non-glue: `last_glue` is the `max_halfword` analogue (`None`).  Internal
  vertical mode operates on its own list normally.
- Aliases (e.g. `\let\removeglue=\unskip`, and the real LaTeX
  `\tex_unskip:D` binding) preserve `cmd=REMOVE_ITEM` plus the payload
  through format dump/load.  The loaded genuine format shows
  `tex_unskip:D = cmd 25, Int(10)`; the non-ignored schema-17 format test
  also dumps `\removeglue`, loads it in a fresh process, removes a real
  `\hskip`, and compares the resulting page with the direct run.

## Live oracle evidence

- `tests/trace/28-remove-item` (PASSING, initex `pdftex -ini -etex`):
  matching tails removed, mismatched tails preserved, char tail untouched,
  discretionary tail protected, leader glue freed, alias works, internal
  vertical removal works, top-level non-glue `\unskip` is silent and
  top-level `\vskip1pt\unskip` emits the source error/help.
- `tests/pdf/s3-lines.tex`: real cmr10 paragraph, `\hsize=150pt`,
  `\baselineskip=12pt`; three lines with interline glue, first baseline and
  `0 -11.955 Td` steps match the pinned pdfTeX PDF, including fonts and the
  144 dpi raster.
- `tests/pdf/s3-math-pages.tex`: two pages of line-broken text with genuinely
  typeset inline math (cmr10/cmmi10/cmsy10/cmex10 families; no deleted
  formula), kerns and `fi/ffi/ffl` ligatures; page count, media,
  decompressed streams, all three fonts and rasters match.
- `tests/pdf/s3-vtop-glue.tex`: a `\vbox to 150pt` with a fractional
  `\baselineskip` (11.3pt plus 1.7pt minus 0.9pt), interline glue, a vtop,
  raise/lower shifts, `\hfil` glue and ligature glyphs; stream and raster
  match, including the painted `\014`/`\016`/`\017` ligature codes.
- `tests/pdf/s3-output-pages.tex`: a custom `\output` routine ships two
  line-broken text pages; both page streams/fonts/rasters match and the
  routine runs exactly twice.
- Existing S4 fixtures still gate horizontal glue setting, cumulative
  fractional-sp rounding, shifts/depth and negative tie rounding; the unit
  suite covers `zround` ties and cumulative deterministic glue.
- Removal unit tests additionally cover a math-mode mu glue, copied leader
  glue (copy removal leaves the original live), discretionary replacement
  protection and exactly-once leader-subtree frees.

## Genuine pdflatex article smoke

A fresh format was built from the pinned `pdflatex.ini` with the release
binary (exit 0, 8.2 s, `pdflatex.lfmt` 11,318,462 bytes, schema 17).  The
retained older schema-17 format is not reused because it predates these
primitive definitions.

`\documentclass{article}` + `Hello world.` + a short paragraph with inline
math and ligatures, run with `-fmt=<fresh>/pdflatex.lfmt`, exits **0** with
no errors/undefined control sequences and writes one page.  The pinned
pdfLaTeX oracle exits 0.  Both have MediaBox `595.276 x 841.89`, one page,
the same normalized decompressed stream, the same 144 dpi raster, and the
font gate matches cmr10 identity/Widths/CMap.  The fresh map still has
**5,617** unique entries: 5,404 Numeric, 213 RawHex, 0 Undefined, 953
`tfm:` keys.

Normalized logs are 53 (ours) vs 56 (oracle) lines.  The remaining known
boundary is diagnostic-only: pdfLaTeX replays the format's
`LaTeX2e`/`L3 programming layer` banner and logs the `{pdftex.map}` file
open; this engine does not.  There are no errors, warnings about missing
characters, overfull/underfull boxes or undefined control sequences in the
article run.

Reproduce the PDF comparison with:

```sh
KEEP=1 scripts/vm-latex-fmt.sh none          # copy ours/pdflatex.lfmt
LRS_REAL_FORMAT=/path/pdflatex.lfmt \
LRS_ARTICLE_ORACLE=/path/article.pdf \
LRS_ARTICLE_LONG_ORACLE=/path/article-long.pdf \
cargo test -p lrs-vm --test article -- --ignored --nocapture
```

The ignored `tests/article.rs` runs each source with `-fmt`, requires a
clean exit and the expected page summary, then applies `pdf-verify.py` and
`pdf-fonts.py` to the pinned pdfLaTeX PDF.

A longer real-article check (three multi-line paragraphs, natural page
breaking) also exits 0 and produces **2 pages**; both the PDF gate (media,
decompressed streams, 144 dpi rasters) and the font/CMap gate match the
pinned pdfLaTeX output on both pages.

## Limits / next blocker

- Leaders are still constructed/persisted but painting them remains the
  explicit `unsupported shipout node leaders` boundary (M3.3b).
- This layer does not add resources/links/images/specials/VF/TTF/PK,
  subsetting or runtime font maps, and claims no full M3 or article parity.
- The article smoke found no further missing primitive.  The next feature
  boundary is leader reproduction (M3.3b), not list removal.
