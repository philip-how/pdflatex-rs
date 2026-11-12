# M3.1 rules-only PDF shipout (first slice)

Status: implemented on `t3/rules-only-pdf-shipout` from reviewed main
`45ecc9e` (merged with docs `ddc4c99`), serialized schema **16** standalone;
the combined leaders + glyph-map + shipout tree uses fresh schema **17**
(`M3-INTEGRATION.md`). This is the
narrow approved M3.1 slice: genuine PDF pages/objects/media/content/xref/
trailer for rules, h/vboxes, kerns, glue, shifts and depth. It is **not** an
M3 claim, not M1 acceptance, and not font/text parity. Glyph mapping (M3.0),
reviewed leaders (M3.3b) and real fonts/ToUnicode (M3.2) are separate.

## API and ownership

New module `crates/lrs-vm/src/pdf/`:

- `pdf/mod.rs` — `PdfConfig`, `PdfDocument`, per-page commit/finalization.
  Runtime only; no `PdfDocument`, object bytes, face cache or emitted page is
  part of `State` or a `.lfmt`.
- `pdf/object.rs` — typed `PdfObjId`/`PdfRef`, `ObjectStore::{reserve, put,
  add, finish}`. `finish` refuses an unfilled reserved slot and emits a
  conventional xref/trailer. Objects are allocated only for accepted pages;
  a fatal traversal never leaves an in-use empty object.
- `pdf/content.rs` — integer-sp coordinates, `divide_scaled`,
  `round_xn_over_d`, `zround`, `vet_glue`, and `ContentBuilder` (`pdf_set_rule`
  shape, thin-rule strokes, origin-temp `cm`, `\mag` page matrix).
- `pdf/shipout.rs` — the one consuming hook (`Vm::ship_out_box`), huge-page
  recovery, traversal, and the public result/error enums.

Ownership seam:

- `BoxContext::ShipOut` is produced by the explicit `\shipout` scanner and
  transferred into the hook. `tex.web`'s `box_end` calls the hook only for a
  non-void box; `\shipout\box0` on a void register is a complete no-op (no
  completed-box header, page, count change or `dead_cycles` reset).
- `\shipout` remains `leader_ship` with `SHIP_OUT_CODE = 99`
  (`tex.web:20827`). Codes 100..102 are left for the reviewed
  `\leaders`/`\cleaders`/`\xleaders` slice; this branch does not import the
  unreviewed leaders representation.
- Default output (`page.rs::default_output`) now transfers box 255 to the same
  hook. It does not run `\output`, `build_page`, `fire_up`, counts or page
  lists itself.
- The root is taken once and flushed exactly once after the common postlude
  (or after a fatal hook error). There is no atomic-I/O rollback promise:
  deferred writes that actually executed stay executed.
- `PdfConfig` freezes document-wide decimal digits (clamped 0..4),
  compression level (0..9), PDF major/minor version and `\mag` at the first
  PDF output. Page dimensions/origins/offsets are read per accepted shipout.

## Source-exact hook order

1. `\tracingoutput > 0`: newline + `Completed box being shipped out`.
2. First PDF output: fixed decimal digits, min output unit, version/draft/
   compression policy, `prepare_mag`.
3. Page label `[count0.count1...]` through the last nonzero count; counts are
   never modified and the backend invents no label.
4. `\tracingoutput > 0`: closing `]` and `show_box(root)` diagnostics, before
   any traversal or deferred write.
5. Huge-page check on height/depth/width with `\voffset`/`\hoffset`, before
   per-shipout object initialization or traversal. The **same** predicate and
   diagnostic routine run at the equivalent form-output point, before form
   resource allocation. Rejection reports `Huge page cannot be shipped out`;
   when `\tracingoutput <= 0` it also reports the deleted-box diagnostic. No
   whatsit in the rejected box runs. A rejected form is recoverable: its owned
   box is flushed once, its definition is retired, but its slot/counter and the
   free xref entry survive and a later page still ships.
6. Accepted pages only: initialize the page, traverse in list order, increment
   physical `total_pages`, then commit the page. Rejected pages commit no page.
7. Common postlude: close `]` when tracing is off, set `dead_cycles=0`, flush
   the terminal; the root is flushed once by the caller.

## Traversal and arithmetic

- Integer `i64` intermediates with final i32-sp output-coordinate checks;
  conversion to bp is `divide_scaled(s, 6_578_176, digits+2)` and
  `pdf_print_real(..., digits)`, never float positioning.
- HList: child boxes, rules, kerns, cumulative glue, shifts, depth; running
  rule height/depth from the enclosing box; advance past unpainted rules.
- VList: child boxes/rules/kerns/glue, running rule width, thickness advance
  before paint, baseline/depth restore.
- Glue uses per-enclosing-list `cur_glue`/`cur_g`, `vet_glue` ±1e9 clamping and
  `zround` halves away from zero; the position delta is the difference of
  rounded cumulative totals. Recursive h/vlists start fresh pairs.
- Ordinary math nodes advance by their width; direction-changing subtypes
  fail visibly. Chars/ligatures fail visibly until M3.2. Known non-visual
  `Ins`/`Mark`/`Adjust`/`Disc`/`Penalty` are ignored but remain owned;
  disconnected `pre_break`/`post_break`/ligature diagnostics are never painted.
- Leaders are painted by the reviewed M3.3b branches (`M3-LEADERS.md`) rather
  than rejected; deferred writes inside replicas are suppressed exactly as
  `pdftex.web:36179-36198`, while ordinary deferred
  `\openout`/`\write`/`\closeout` execute in list position through `out_what`.
  Unknown specials and all PDF whatsits still fail visibly. `\language` is
  consumed silently.

## Page termination (§1039 `its_all_over`)

`\end`/`\dump` end only when the current page and contribution list are both
empty and `\deadcycles=0`.  Otherwise TeX re-inputs the deferred `\end`,
appends `\hbox to\hsize{}`, `\vfill` and `\penalty-'10000000000`, and calls
`build_page`.  Leading glue/kern/penalty on the empty new page is deleted by
the page builder, not by `its_all_over`; a trailing `\vskip3pt` or `\kern3pt`
therefore ends with one genuine blank page, and trailing glue after an
explicit `\shipout` page adds a second blank page.  An explicit `\output`
routine receives box 255 in that case.  After the default output routine ships
inline, `build_page` keeps draining the contribution list (the forced break
node is still at its front); only a fired user output routine returns to the
main loop.  A genuinely empty `\end` writes no PDF.  Fixtures `end-glue`,
`end-kern`, `end-after-page`, `end-custom-output` and an inline empty-end
control pin the pinned pdfTeX behaviour (page count/media, normalized streams,
144 dpi raster).

## Page/media/PDF objects

- Zero `\pdfpagewidth`/`\pdfpageheight` use the source fallback
  `box width + 2*(pdfhorigin+hoffset)` and
  `height+depth + 2*(pdfvorigin+voffset)`; media conversion applies `\mag`.
- Conventional objects: catalog, pages tree, page(s), content stream(s) and a
  `/ProcSet [ /PDF ]` resource dictionary. Page content may be Flate or
  uncompressed per the frozen `\pdfcompresslevel`.  Object streams and xref
  streams are implemented separately in `M3-PDF-OBJECT-STREAMS.md`; level 0
  retains this conventional path.  No `/ID`, metadata/outlines/images/links/
  fonts/CMaps in this slice.
- `Output written on NAME.pdf (N pages, B bytes).` uses physical
  `total_pages`, not a page label. With no accepted page, `No pages of output.`
  is printed and no PDF file is written. The writer never calls
  `SystemTime::now`; it also emits no Info dictionary.

## Explicit first-slice boundaries (visible errors)

- `\pdfoutput <= 0` (no DVI backend).
- Characters/ligatures until M3.2 fonts; unknown specials and PDF whatsits
  other than `\pdfliteral`/`\pdfcolorstack`; unsupported structural nodes.
  Leaders are implemented per M3.3b; literals and color stacks per
  `M3-COLOUR.md`.
- `\pdfdraftmode > 0`, non-empty `\pdfpageattr`/`\pdfpageresources`/
  `\pdfpagesattr`, and `\pdfcompresslevel` outside 0..9.
- `\pdfobjcompresslevel > 0` is accepted but this slice always emits a
  conventional xref table (object streams are a later layer; documented
  deviation, no object-stream parity claim).
- Non-1 major versions are emitted as configured; minor versions are checked
  against 0..9. No full PRIMITIVES/font/PDF parity claim.

`\mag` and decimal precision 0..4 are implemented, not ignored. Fixed fields
are locked once per document.

## Automated gates (`cargo test -p lrs-vm --test pdf_shipout`)

The standalone rules-only slice had 14 live oracle fixtures (19 tests); the
combined leaders + glyph-map + M3.2/T1 + M3.4 candidate now has 47 live
fixtures and 62 `pdf_shipout` tests (font oracles in `M3-FONTS.md`;
literal/color-stack oracles in `M3-COLOUR.md`).  Fixtures compare `lrs-vm` PDFs with committed pinned
pdfTeX 1.40.29 PDFs (`tests/pdf/oracle/`); tests never run pdfTeX. The independent
`scripts/pdf-verify.py` checks, separately: page count, every MediaBox, the
decompressed content stream after whitespace-only normalization, and a 144 dpi
RGB raster from the same PyMuPDF renderer (whitespace normalization does not
drop or rewrite operators/numbers).

- `s1-rules` — 1 page, 199.253 x 99.626bp, exact normal/raised/rule stream,
  144 dpi raster, default Flate compression.
- `s1b-running` — running-rule axes, negative parent widths, marker advance,
  uncompressed stream (`\pdfcompresslevel=0`).
- `s4b-cumglue` — fractional-sp cumulative stretch/shrink, exact rule x
  positions.
- `s4-shift` — vertical glue with plus/minus, kerns, raised and lowered child
  boxes/rules with depth.
- `boundary` — huge page rejected before traversal/writes; `dead_cycles`
  resets, box0 is void, counts stay 42, three `[42]` labels, two accepted
  pages, rejected deferred open/write/close never runs, accepted file is
  `OK\n`, completed-box dump precedes `AFTER-DRAWL`, final summary says
  2 pages.
- `huge-untraced` — with `\tracingoutput` off, huge rejection emits both the
  `Huge page` error and `The following box has been deleted:` diagnostic;
  dead cycles reset, box0 is void, one accepted page.
- `counts` — `[1.2.0.4]` prints count0 through the last nonzero count;
  counts are never modified.
- `default-output` — empty `\output` ships box 255 through the shared hook.
- `output-routine` — user `\output={\shipout\box255}` uses the same consuming
  hook; the page is committed and `[5]` is printed.
- `empty-void` — void `\shipout` no-op (dead cycles stays 7), empty hbox is one
  page and resets dead cycles.
- `zero-dims`, `mag`, `precision-zero` — source fallback, magnification matrix/
  media, `\pdfdecimaldigits=0`.
- `objcompress` — `\pdfobjcompresslevel=2` still emits a conventional xref
  (semantic page/media/stream/raster equality; no object-stream parity claim).
- `end-glue`, `end-kern` — a contribution list holding only trailing glue or
  kern still ships one genuine blank page (`\vskip3pt\end`).
- `end-after-page` — trailing glue after an explicit rule page ships a second
  blank page.
- `end-custom-output` — the user `\output` routine receives box 255 after
  trailing glue and ships one page.
- Negative tests — unsupported character, `\pdfoutput=0`, `\pdfdraftmode=1`,
  raw `\pdfpageattr` all fail visibly and leave no PDF.  An inline empty
  `\end` control writes no PDF and reports `No pages of output.`

Unit tests in `pdf/content.rs`/`pdf/shipout.rs` cover `zround` negative ties,
±1e9 clamp, cumulative glue deltas, all decimal-digit settings and rule byte
shapes. `cargo test -p lrs-vm -p lrs-kpse` is green; trace `PASSING` remains
**290**. Schema is **16** (serialized `BoxContext::ShipOut`); 13/14/15 remain
reserved for the manager-owned leaders/glyph-map/combined layouts.

Regenerate oracles only with `bash scripts/pdf-oracle.sh` (pinned TinyTeX
pdfTeX, same `-ini -etex` source); verify with
`python3 scripts/pdf-verify.py ours.pdf oracle.pdf`.

## Next concrete gap

M3.4 literals and color stacks are implemented on the M3.4 candidate
(`M3-COLOUR.md`): `\pdfliteral` with all three text/CTM modes, late
shipout expansion, `\pdfcolorstackinit`/`\pdfcolorstack` with genuine page
stacks and replay, and the thin-rule half-sp correction.  Schema is **18**;
the graphics-state slice supersedes it with schema **19**
(`M3-TRANSFORMS.md`).
the real schema-18 pdflatex format runs `color`/`xcolor` articles with no
stubs and matches the pinned oracle gates.  Remaining layers are resources/
links/destinations/annotations/specials, images/forms/metadata, remaining
pdfTeX primitives and full corpus/M3 acceptance.  M3.2 Type 1 fonts are
implemented on this combined candidate
(`M3-FONTS.md`): `pdftex.map`/`.enc`, PFB embedding, TFM widths,
`/FirstChar`/`/LastChar`/`/Widths`/`/Differences`, glyph/ligature painting and
per-font `/ToUnicode` from the approved M3.0 map.  Remaining layers: line-broken
text/M3.3, reviewed leaders/M3.3b, resources/links/specials/colour, then the
rest of the later layers.  VF/TTF/PK, subsetting and runtime map additions
remain visible boundaries.

## Sol-high review corrections

The completed implementation review found five defects, now corrected.
Every accepted shipout validates frozen output mode, draft mode and PDF
version against the initial configuration; a change reports the setup error,
terminates and discards runtime PDF state. Later unsupported pages attributes
also fail visibly. Magnification preparation runs again to issue TeX's
incompatible-ratio diagnostic and restore the original value. A final PDF
file-write failure now sets fatal state and a failing exit status.

The verifier compares all four actual MediaBox coordinates, separately from
CropBox/rotation-dependent page.rect and the raster. A regression uses blank
PDFs with identical 100x100 crops and different MediaBoxes; it must fail.
New tests also exercise major/minor/output/draft changes, later attributes,
late magnification recovery and an unwritable PDF path. The new mag-late
PDF oracle is generated by pinned pdfTeX. Conventional xref remains the
explicit first-slice deviation; fonts and ToUnicode output remain absent.
