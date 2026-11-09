# M3.4 PDF literals and color stacks (first slice)

Status: implemented on `t3/pdf-literal-colour-stack`, based on reviewed
`origin/tex-engine-trial` `1b8e633`.  Serialized schema **18**.  This slice
adds genuine `\pdfliteral`, `\pdfcolorstackinit` and `\pdfcolorstack` with
source-exact modes, deferred execution, color-stack page state and the
inherited thin-rule half-sp correction.  It is not a general
specials/links/images/forms/hyperref claim.

## Primitives and scanner behaviour

- `\pdfliteral [shipout] [direct|page] <general text>` is an `extension`
  primitive (`pdftex.web:34209`).  `shipout` selects the late subtype;
  `direct` is `direct_always`, `page` is `direct_page`, and the default is
  `set_origin`.  Non-late literals use `scan_toks(false,true)` and expand
  when the box is constructed; late literals store unexpanded tokens and use
  the write-expansion path at shipout (`pdftex.web:18575-18596`, §36125).
  The expanded token list is rendered with `show_token_list`, so bytes,
  control-sequence spellings and braces are preserved exactly as source.
- `\pdfcolorstack <int> set|push|pop|current [<general text>]`
  (`pdftex.web:34226`) validates the stack number at construction.  An
  unknown or negative number reports the source error and uses stack 0; a
  missing action reports `Color stack action is missing` and creates no
  node.  `set`/`push` data expand at construction, like source.
- `\pdfcolorstackinit [page] [direct|page] <general text>`
  (`pdftex.web:10825`, convert code 19) is expandable and returns the new
  integer handle.  The first `page` is the page-start replay flag; the
  second, after `direct`, selects `direct_page`.  Empty initial data is
  stored as NULL, as `utils.c:newcolorstack` does.
- All three check `\pdfoutput > 0` and fail visibly otherwise.
  `\immediate\pdfliteral`/`\immediate\pdfcolorstack` follow TeX's
  non-file-extension backup path and are harmless.

## Runtime state and emission

- `pdf::color::ColorStacks` ports `utils.c:1000-1280`: lazy default stack 0
  (`0 g 0 G`, `direct_always`, page replay), user stacks from 1, independent
  page stacks, NULL versus empty content, and the exact
  `pop empty color page stack N` warning.  Unknown stacks at shipout print
  `Color stack N is not initialized for use!` and continue.
- Page stacks persist across pages.  At every page start
  (`pdftex.web:19242-19249`) each `page`-flagged stack replays its current
  literal after the magnification matrix unless it is NULL, empty or exactly
  `0 g 0 G` (`colorstackskippagestart`).  Form stacks are not reachable
  until form XObjects exist and are deliberately not modelled.
- `pdf::content::ContentBuilder` now ports `pdf_set_origin` (stored
  `scaled_out`, text position reset) and `literal` (`set_origin` ends text
  and moves the CTM, `direct_page` ends text, `direct_always` only ends the
  TJ string).  Raw literal bytes are appended verbatim, one trailing newline,
  with no escaping/normalization.  Text before/after and BT/ET state match
  pinned pdfTeX.

## Thin-rule half-sp correction

`pdftex.web:16386/16392` evaluate `(dimension + 1)/2` as a real before the
implicit conversion to `scaled`; conversion truncates toward zero.  For a
subtraction (`y - (h+1)/2`) this differs from integer division first: an
even positive `h` moves a horizontal stroke one half-sp further.  The port
uses `trunc_half_sub`/`trunc_half_add`, sign-exact for negative coordinates,
in `pdf/content.rs`.  The inherited repro (`pdfpagewidth=300pt`,
`origin 17/19pt`, `pdfdecimaldigits=4`, the recorded `vskip131062sp hrule
height1pt` box) now emits `278.456` instead of `278.4559`; the vertical thin
rule boundary is covered as page 2 of the same fixture.

## Format/schema

Schema **18** replaces the unused placeholder literal whatsit with
`Literal { late, mode, tokens }` and adds `ColorStack { stack, command,
tokens }`; both modes/commands and token lists round-trip through
`FormatState`, including shared `TokenRef` identity.  Every header 0..=17 is
rejected.  Color stacks and PDF objects/pages/emitted bytes are runtime C
state in pdfTeX and are reset by format load; they are not format fields.
The existing glyph map (5,617 entries: 5,404 Numeric, 213 RawHex, 953
`tfm:` keys), font IDs and runtime PDF reset contract are unchanged when a
fresh schema-18 format is built.

## Oracles and tests

Committed fixtures under `crates/lrs-vm/tests/pdf/` with pinned pdfTeX
1.40.29 oracles:

- `m34-literal` — set_origin/direct/page modes with text before/after.
- `m34-literal-late` — construction-time versus shipout-time expansion and
  raw `0x80 0x81` literal bytes.
- `m34-colorstack` — default/independently initialized stacks,
  push/pop/current and two-page page replay.
- `m34-color-mixed` — RGB/gray/CMYK stack and literal mixing with
  glyphs, math and leaders.
- `m34-colorstack-negative` — empty-pop warning and unknown-stack recovery,
  exact page media/stream/raster.
- `m34-thin-rounding` — horizontal even-height and vertical thin-rule
  half-sp boundaries at four decimal digits, including negative rule
  coordinates (truncation toward zero).

`cargo test -p lrs-vm --test pdf_shipout` now runs **63** tests (9 new);
all compare actual MediaBox coordinates separately from whitespace-only
decompressed streams and the same-renderer 144 dpi raster.  The 307 trace
gates and the 54 pre-existing PDF tests are unchanged.  Negative fixtures assert
the exact diagnostics rather than being accepted through `run_clean`.

## Real package evidence (fresh schema-18 format)

`KEEP=1 LRS_VM=target/release/lrs-vm scripts/vm-latex-fmt.sh none` builds a
fresh format from pinned `pdflatex.ini` with no stubs: pdfTeX 4.71 s,
`lrs-vm` 8.32 s, both exit 0; `.lfmt` 11,318,632 bytes (oracle
2,314,280).  The same persistent map counts, font IDs and runtime PDF reset
were verified by loading that file: 5,617 glyph entries (5,404 Numeric, 213
RawHex, 953 `tfm:` keys).  Loading it and running small `article` sources
with the real `color` and `xcolor` packages exits 0 with no TeX errors:

- `\usepackage{color}` and `\usepackage{xcolor}`: one page each,
  `\textcolor`, `\color`, `\colorbox`, `\fcolorbox`, RGB/gray/CMYK
  `\definecolor` values and math; actual
  MediaBox, whitespace-only decompressed streams, 144 dpi raster and
  font/encoding/widths/ToUnicode all match the pinned pdfLaTeX oracle.
- Content streams use the same canonical resource names `/F32` and `/F35`
  as the oracle, so the retained format font IDs are unchanged.

The committed `tests/article.rs` keeps this as an explicit ignored
`LRS_REAL_FORMAT`/`LRS_COLOR_ARTICLE_ORACLE` gate (oracle PDFs are generated
by the pinned `pdflatex`; the test never runs pdfTeX).

## Gaps

- No `\special` general handler, links, destinations, annotations, images,
  forms, `\pdfsetmatrix`/`\pdfsave`/`\pdfrestore` or metadata.
- Form-mode color stacks and color-stack output inside Form XObjects are
  unreachable until the forms layer.
- VF/TTF/PK, subsetting, runtime map additions and full hyperref/graphicx
  parity remain out of scope.

## Review correction

The focused Sol-high review verified one saved-state defect. Runtime stack
values now preserve pdfTeX's C-string prefix before the first NUL while
original set/push node payloads still emit in full. NULL and allocated empty
values remain distinct. `m34-colorstack-nul` compares initialization, set,
push, current, pop and cross-page replay against a fresh pinned oracle.
Stack initialization is allowed in DVI mode; literal/action commands retain
their source-required DVI diagnostics.
