# M3.5 native PDF graphics state: `\pdfsave`, `\pdfrestore`, `\pdfsetmatrix`

Status: implemented on `t3/pdf-graphics-state` from reviewed
`origin/tex-engine-trial` `fd09bfe` (reviewed source `1d358e4`).  Serialized
schema **19**.  This is the genuine graphics-state slice for the page
backend; it is not an annotations/forms/specials claim.

## Primitives and scanning

- `pdfsetmatrix`, `pdfsave`, `pdfrestore` are pdfTeX `extension`
  primitives (`pdftex.web:33833-33838`) with the source extension codes
  41/42/43; the color-stack node now uses pdfTeX's code 40 and the
  non-pdfTeX e-TeX `\partokenname` takes the next free modifier.
- `\pdfsetmatrix <general text>` uses `scan_pdf_ext_toks`
  (`scan_toks(false, true)`, `pdftex.web:34159`): macros expand at
  box-construction time and the rendered token list is stored in a typed
  `PdfWhatsit::SetMatrix`.  `\pdfsave`/`\pdfrestore` append data-less
  what sits.  All three check `\pdfoutput > 0` first.
- At shipout the rendered token list is parsed exactly like
  `sscanf(" %lf %lf %lf %lf %c", ...) == 4` (`utils.c:1414`): four C
  doubles, leading whitespace between fields, no trailing non-whitespace.
  Decimal/exponent, hexadecimal (`0x1.8p3`), infinity and NaN forms are
  accepted; three/five values, commas or junk are rejected.  This is four
  matrix coefficients, not six affine values.

## Emission and source state

- `\pdfsetmatrix` appends exactly ` 0 0 cm` to the rendered token bytes and
  emits them through `literal(..., set_origin)`.  Raw source spelling and
  spacing are preserved, not reformatted.
- `\pdfsave` emits `q`, `\pdfrestore` emits `Q`, both through
  `set_origin`, so text is ended and the CTM origin is advanced to the
  current cursor first.  This matches pinned streams byte-for-byte after
  whitespace normalization.
- `pdf::graphics::GraphicsState` ports `pos_stack`/`matrix_stack`
  (`utils.c:1276-1450`): save records the downward cursor and matrix-stack
  depth; restore warns on a nonzero position difference, on underflow
  (`\pdfrestore: missing \pdfsave`) still emits `Q`, and rewinds the matrix
  stack to the saved depth.  The effective matrix uses the source
  row-vector composition and page-coordinate origin
  (`cur_page_height - cur_v`).
- At page end an unmatched save is fatal: `N unmatched \pdfsave after page
  shipout`; no page is committed and the PDF is removed.  The position
  stack resets at every page start (`pdfshipoutbegin`); the matrix stack is
  not page-reset in the C source and is only rewound by restore.  Both
  stacks reset on format load.
- Wrong-format `\pdfsetmatrix` is pdfTeX's fatal `pdf_error`:
  `pdfTeX error (\pdfsetmatrix): Unrecognized format.` with no output PDF.
  Recovery, warnings and fatal paths all terminate with no loop.

## Format/schema

Schema **19** adds `SetMatrix { tokens }`, `Save` and `Restore` to the
serialized `PdfWhatsit`, with `TokenRef` interning and plain
capture/restore for the data-less variants.  Every 0..=18 header is
rejected.  The runtime graphics stacks, PDF objects/pages/bytes and the
font cache remain outside `FormatState`; a fresh genuine schema-19
`pdflatex.lfmt` (11,318,780 bytes, no stubs) was built and loaded.

## Oracles and tests

Committed fixtures and pinned pdfTeX 1.40.29 oracles under
`crates/lrs-vm/tests/pdf/oracle/`:

- `m35-transform` — two pages: glyph text before/after save/matrix,
  identity scale, rotation, shear, negative x scale, nested save/restore,
  non-round coefficients, colour literal before a transformed run, and a
  zero-width transformed box.  Checks actual MediaBox, normalized streams,
  144 dpi raster and font/CMap.
- `m35-transform-leaders` — 30 leader replicas with per-replica
  save/matrix/restore, plus outer save/matrix around a zero-width box and a
  scaled rule; only the genuinely misplaced final restore warns.
- `m35-transform-restore` — restore underflow and positive/negative
  misplaced-restore diagnostics (including `%u` wraparound) continue and
  still emit the source `Q` bytes.
- `m35-transform-syntax` — expanded macro token lists, source spelling and
  spacing preservation, hexadecimal float, `1e0`, `+.5`, `-0`, `5.` and
  trailing-space forms.
- Negative inline tests: `\pdfsetmatrix{1 2 3}` is a fatal no-PDF
  `Unrecognized format.`; an unmatched `\pdfsave` is a fatal no-PDF
  `1 unmatched \pdfsave after page shipout`.

Unit tests cover the four-double parser (hex/inf/NaN/junk), source matrix
composition about the current point, save-depth rewind/underflow/unmatched
counting, page-start position reset with matrix retention, format
round-trip of all three whatsits, and runtime-stack reset on format load.
`cargo test -p lrs-vm --test pdf_shipout` runs **69** tests (6 new) and the
library suite **110** tests.  The 307 trace gates and the 63 pre-existing
PDF tests are unchanged.

## Real package evidence

With the fresh schema-19 `pdflatex.lfmt` (11,318,780 bytes; 5,617
glyph-map entries preserved), a genuine `article` using `graphicx` (no
image files) runs `\rotatebox{30}`, `\rotatebox[origin=c]{-25}`,
`\rotatebox{90}`, `\scalebox{1.5}[0.75]`, `\reflectbox` and
`\scalebox{-0.8}`: both lrs-vm and pinned pdfLaTeX exit 0, and MediaBox,
normalized streams, 144 dpi raster and font/CMap gates match.  The same
fresh format preserves the canonical `/F32`/`/F35` resources for the
xcolor article gate.  The ignored `real_pdflatex_graphicx_article_matches_gates`
test keeps the gate (`LRS_REAL_FORMAT`, `LRS_GRAPHICS_ARTICLE_ORACLE`).
Final `cargo test -p lrs-vm -p lrs-kpse` is GREEN: 212 passed, 0 failed
(6 ignored environment gates), including both trace-suite tests.

## Gaps / boundaries

- No annotations/links/destinations yet, so the matrix stack is bookkeeping
  for future annotation coordinates; page paint inherits the emitted `cm`.
- Form XObjects (`page_mode=false`) are later; raw `\pdfliteral` `q`/`Q`
  bytes are not interpreted, as pdfTeX does not track them either.
- `\pdfsavepos`, images, forms, metadata and the remaining backend
  primitives remain unimplemented.  VF/TTF/PK and subsetting are unchanged
  boundaries.

## Focused review corrections

The completed Sol-high review found two matrix-parser edge cases. Parsing
now stops at the first NUL, matching sscanf, while emission keeps the original
payload. NaN payloads accept only ASCII letters, digits and underscores;
punctuation or embedded whitespace is rejected. The live pinned
`m35-transform-nul` oracle covers C termination, and negative integration
cases cover malformed NaN payloads in the first and last positions.
