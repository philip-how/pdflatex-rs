# M3 integration: leaders + glyph map + rules-only shipout

Status: **integration candidate** extended with the approved M3.2 Type 1
font/glyph/ToUnicode slice (see `M3-FONTS.md`); not main acceptance and not an
M3 or M1 claim.  Branch `t3/integrate-leader-glyph-pdf`, based on reviewed main
`807a88e` (leaders merge `456a24f`, identity fix `151c530`, PASSING 302,
schema 13), merging the corrected glyph candidate
`origin/t3/pdfglyphtounicode-persistence` (`0c221c5`) and the corrected
rules-only PDF candidate `origin/t3/rules-only-pdf-shipout` (`f08c414`).
The combined serialized layout is **schema 17** (the later M3.4
literal/color-stack slice moves the combined layout to schema **18**; see
`M3-COLOUR.md`).

## Conflict choices (no source-side win)

- **Format layout:** fresh `dump::VERSION = 17`, not 14 or 16.  The layout
  contains the leaders `BoxContext::Leader` variant and
  `GlueSpec.shared_zero`, the persistent `PdfState::glyph_to_unicode` table
  with all three tagged value forms, and `BoxContext::ShipOut`.  Every header
  0..=16 is rejected.  Older layouts are never reinterpreted under the new
  field order.  The DTO remains exhaustive: both new box contexts, canonical
  zero identity, and Numeric/RawHex/Undefined map entries survive
  capture/restore.  Runtime `PdfDocument`, object bytes, committed pages and
  emitted state stay outside `State`/`FormatState`.
- **Shipout seam:** `LEADER_SHIP` keeps one dispatch path.  Chr 99 forwards to
  `scan_box(BoxContext::ShipOut)` through the same `leader_ship` entry that
  owns `\shipout`; both `BoxContext::Leader` and `BoxContext::ShipOut` are
  handled in `box_end`, DTO, copy and print paths.  Chr 100/101/102 still
  construct `BoxContext::Leader { kind }` and attach the box/rule to the
  following glue.  The PDF branch's temporary "99 unimplemented / all
  leaders unimplemented" arm was not taken.  `\shipout` remains the ordinary
  `LEADER_SHIP` primitive meaning, so `\let` aliases, primitive payloads and
  after-assignment behaviour are unchanged.
- **Output ownership:** accepted explicit and default box-255 shipouts use
  the single consuming hook and root flush.  The combined candidate's earlier
  `its_all_over` shortcut (discard a wholly glue/kern/penalty contribution
  list and stop) was **wrong** and was removed in the termination correction:
  `tex.web` §1039 only ends on `(page_head=page_tail) and (head=tail) and
  dead_cycles=0`; otherwise it re-inputs `\end`, appends a null box, fill glue
  and a forced penalty, and `build_page` deletes leading discardables on the
  new page itself.  `\vskip3pt\end` and `\kern3pt\end` therefore ship one
  genuine blank page, and trailing glue after an explicit page ships a second
  one (pinned pdfTeX oracle).  After a default-output break `build_page`
  continues draining the contribution list; only an active user `\output`
  returns early.  The explicit `\output` routine still receives box 255, and a
  truly empty `\end` writes no PDF.  Regression fixtures `end-glue`,
  `end-kern`, `end-after-page`, `end-custom-output`, plus an inline empty-end
  control, compare against fresh pinned pdfTeX oracles.
- **Format load:** `load_format` restores persistent glyph entries and font
  IDs, then drops runtime `PdfDocument` state and resets physical page
  counters (already scrubbed like TeX's non-dumped state).  A loaded format
  cannot inherit object numbers, committed pages or emitted bytes.
- **Gates:** the additive trace union is 306 = 290 reviewed gates + 12
  leaders + 4 glyph guards, and PASSING has exactly 306 entries.  All 24
  PDF gates from `f08c414` are retained; two cross-slice tests were added
  (format+alias rules shipout; explicit leaders-unsupported-at-shipout).
  `PRIMITIVES.md` was regenerated from `lrs-vm --list-primitives`.

## Verified on this candidate

- `cargo test -p lrs-vm -p lrs-kpse`: all test binaries green, including
  306/306 gated traces, 94 VM unit tests, 11 format tests, 4 glyph tests and
  43 PDF tests.  The trace suite also runs every gated trace from a reloaded
  synthetic format.  M3.2 adds live S2/font/CMap oracles described in
  `M3-FONTS.md`; the font gate compares identity (subset tag ignored),
  FirstChar/LastChar, TFM widths, Differences and CMap bytes.
- Live trace guards: leader identity/negation/expression/alignment cases and
  glyph warning/EOF/raw-value cases remain in PASSING.
- Live PDF fixtures: all committed pinned pdfTeX oracles still match page
  media, decompressed content streams and 144 dpi rasters; fatal state
  changes, I/O failure, actual MediaBox coordinates and late `\mag`
  recovery remain covered.
- New cross oracles: a schema-17 format built by this engine carries an
  aliased `\shipout`, fixed PDF settings and a glyph entry; running it after
  `-fmt` produces two rules pages identical to the direct run, the second
  through `\pdfprimitive\shipout`, so primitive payloads survive reload.  Leaders still
  fail visibly at shipout (`unsupported shipout node leaders`) and write no
  PDF.

## Real format result (measured)

`KEEP=1 scripts/vm-latex-fmt.sh none` with the release binary and the pinned
pdfLaTeX format source:

- pdfTeX 4.71 s, `lrs-vm` 8.42 s; both exit 0.  Engine `.lfmt` size
  **11,318,330 bytes** (oracle `pdflatex.fmt` 2,314,281 bytes).
- Normalized logs: ours 1439 lines, oracle 1457; first difference at line
  1399, the known pdfTeX dump memory-statistics block.  The comparison exits
  1 on that known tail and the `.lfmt`/`.fmt` filename, not on glyph-map
  parsing.  No M1/article acceptance is claimed.
- Loading the actual file through the public `load_format` API and walking
  the persistent map gave **5,617 unique entries: 5,404 Numeric, 213
  RawHex, 0 Undefined, 953 `tfm:` keys**.
- Saved meanings in that format: `\leaders`, `\cleaders`, `\xleaders` are
  the primitive `LEADER_SHIP` (`cmd 31`) with Int payloads 100/101/102;
  `\shipout` is LaTeX's protected long macro (the LaTeX kernel ships through
  its box hook), not undefined, and the primitive aliases remain reachable
  through `\pdfprimitive`.  A loaded document using `\show\leaders` shows
  the primitive; `\show\shipout` shows the kernel macro.

## Remaining gaps

- M3.2 Type 1 fonts/glyph painting/ToUnicode are implemented for the default
  `pdftex.map` (full embedding, no subsetting; VF/TTF/PK, runtime map
  additions and transformed/non-embedded entries remain visible errors).
  Leaders are constructed, packed, persisted and traversed but explicitly
  unsupported at painting until M3.3b replication.  No article/PDF parity is
  claimed.
- Runtime PDF object streams, metadata, links, images, specials and full PDF
  primitives remain later layers.  `\pdfobjcompresslevel` still takes the
  documented conventional-xref deviation.
- The real format still differs from pdfTeX at the known dump-statistics
  block; M1 acceptance remains pending article PDF support.
