# M2b paragraph and line-breaking slice

Status: first reviewable slice implemented on `t3/paragraph-linebreaking`.
Paragraph start/end, horizontal-mode character runs, ligatures/kerns,
discretionaries, the three-pass Knuth-Plass line breaker, parshape/hanging
indentation, hyphenation/reconstitution and line boxes through the reviewed
M2a `hpack` API are live and match pdfTeX 3.141592653-2.6-1.40.29 for the
oracle traces listed below.  This is **not** a claim that M2b is complete:
the remaining gaps are listed at the end.

## API

New module `crates/lrs-vm/src/paragraph.rs`:

- `new_graf(indented)`, `end_graf()`, `normal_paragraph()`,
  `indent_in_hmode()` — §1084/§1092-1095.
- `main_loop()`, `main_loop_char_num()`, `handle_spacer()`,
  `append_normal_space()`, `app_space()`, `append_italic_correction()`,
  `append_discretionary()`, `build_discretionary()` — §1029-1046,
  §1096-1109.  `main_loop` owns the ligature/kern cursor, `\char`, the
  space factor and `\noboundary`; it leaves the first non-character token
  for `main_control`'s `reswitch` label.
- `line_break(final_widow_penalty)` — §813-890, §891-916.  Internally
  `LineBreaker` owns TeX's active/passive/delta nodes and the
  active-width/break-width arrays; it calls `hpack` for each justified
  line.  Active/passive nodes are temporary Rust data, not arena nodes.
- `head_for_vmode()`, `start_paragraph_from_token()`,
  `partoken_box_close()` — §1078 and partoken.ch.  Vertical-mode
  `\unhbox`/`\vrule`/`\hskip`/text start a paragraph by reinserting the
  current token; horizontal-mode `\vskip`/`\hrule`/`\unvbox`/`\end`
  finish it before the vertical command.
- `char_warning(font, character)` — §1121, gated by
  `\tracinglostchars` as in tex.web.

`begin_box` now executes `\everyhbox`/`\everyvbox` in the new semantic
level, and the vbox/vtop closing brace calls the real paragraph finish.
With `\partokencontext>0` and horizontal mode still current, the closing
brace reinserts the configured paragraph token and leaves the box open;
packaging happens only after that token has ended the paragraph.  When the
box is already vertical, no token is inserted.

`Whatsit::Language` now carries `left_hyphen_min`/`right_hyphen_min`
(pdftex.web §17), and `\language` changes inside a live paragraph emit a
language whatsit via `fix_language`.  This changes the serialized format
layout, so the paragraph slice used schema **7**; the independent M2c math
candidate used schema 6.  The combined integration candidate takes the
next free version, **8**; the independent M2d alignment branch takes
**9** on top of it.  Each header assertion requires its own version and
rejects every older layout (5-7 for the schema-8 tree, 5-8 for schema 9).

## Source sections

- `tex.web` §1029-1046 (`main_control` inner loop, ligatures/kerns,
  spaces), §1054-1058 (mode dispatch and box close), §1074/§1078
  (`append_to_vlist`, vertical-mode paragraph entry), §1084/§1092-1095
  (`normal_paragraph`, `new_graf`, `end_graf`), §1096/§1109
  (`\indent`, discretionary construction), §813-890 (line breaking),
  §891-916 (pre/post hyphenation and `reconstitute`).
- `partoken.ch`: `\partokenname`/`\partokencontext` horizontal-finish
  rule at vbox/vtop close (M1 provides the primitives; this slice provides
  the actual box/paragraph integration).
- `pdftex.web`: language whatsits (§17); font expansion/protrusion is
  deliberately not called yet.

## Oracle coverage

New or newly gated traces (`pdftex -ini -etex`, normalized with
`scripts/vm-normalize.py`):

- `12-paragraphs-basic` — indentation, interword glue, line diagnostics,
  kern and line boxes.
- `12-paragraphs-tracing` — `\tracingparagraphs` first/second pass,
  active/passive/delta decisions, fitness classes, demerits, ligature `fi`.
- `12-paragraphs-hyphenation` — `\patterns`, prefixed hyphenation,
  discretionary reconstitution, `replacing` counts (INITEX-only).
- `12-paragraphs-parshape` — `\parshape` and hanging indentation.
- `12-paragraphs-discretionary` — explicit `\discretionary` with
  pre/post/replacement lists.
- `12-paragraphs-showlists` — `\showlists` in horizontal mode including
  language/hyphenmin metadata.
- `12-paragraphs-language` — mid-paragraph `\language` whatsit.
- `12-paragraphs-every-hooks` — `\everypar`, `\everyhbox`, `\everyvbox`
  execution order.
- `12-paragraphs-partokencontext` — `\partokenname` token at vbox close
  only in horizontal mode; no insertion for already-vertical/explicit
  `\par` close, and context 0 keeps direct `end_graf`.
- `12-paragraphs-vmode-transitions` — vertical-mode `\unhbox` and
  `\vrule` starting a paragraph.
- `12-paragraphs-tail-glue` — a final interword space becomes the
  `\parfillskip` infinite penalty in place, and an explicit trailing
  hyphen does not gain a spurious discretionary.
- `10-fonts-char`/`10-fonts-nullfont` — `\char` in the character run and
  the `\tracinglostchars` gate for missing characters.
- `12-paragraphs-skips-penalties` — non-zero `\leftskip`/`\rightskip`,
  club/widow/interline penalties and mixed line widths.
- `12-paragraphs-emergency` — the third pass with `\emergencystretch`.
- Seven previously ungated traces now pass and are gated because this slice
  supplies their missing builder: `01-lexer-blank-line-par`, five 11-box
  packing cases with vertical kerns/`\copy`, and `17-hyph-too-late`.

`scripts/vm-diff.sh` passes for every one of these traces.  In the combined
math integration candidate the whole suite is green on
`cargo test -p lrs-vm -p lrs-kpse`; `tests/trace/PASSING` has 221 entries
(201 paragraph/packing plus 20 gated math traces).  The format-reload test
runs every gated trace twice (INITEX and reloaded format); the
pattern-loading hyphenation trace and the `\patterns`-after-typesetting
trace are marked `%!initex-only` explicitly.

## Remaining work (not claimed)

- pdfTeX `\pdfadjustspacing`/`\pdfprotrudechars` font expansion and
  character protrusion are not applied.  `hpack` still computes glyph
  widths in one place so the pdfTeX pre-adjustment/expansion pass can be
  added without changing this API; until then microtype output will differ.
- `\accent`/`\mathaccent` and the accent ligature/kern rules are missing.
- `\setlanguage` is not registered; language changes are only picked up
  from `\language` at character-append time.
- `\partokencontext>1` sites (`\insert`, `\vadjust`, `\output`, `\noalign`,
  `\valign`, `vcenter`) are not wired because those primitives/builders
  are M2d/M2e/M2c work.  The vbox/vtop rule required for M1 is exact.
- Display math (`$$...$$`) and the `prev_graf+3` continuation are M2c;
  math nodes are handled structurally in the break loop but not produced.
- `\vadjust`, `\mark`, `\insert` are absent (M2e), so line penalties around
  them cannot be exercised.  `\lastlinefit` (e-TeX) is not implemented and
  its default 0 is assumed.
- `\indent` inside math still appends a box node rather than a `sub_box`
  noad; the math node types now exist, so this is a small remaining
  integration gap rather than an M2c prerequisite.
- Page building (`build_page`), `\output` and the page/contribution split
  are M2e; line boxes are appended to the current vertical list only.

Next concrete blocker for full M2b/document parity: M2c math/display
completion plus the pdfTeX expansion/protrusion pass in `hpack`.

## Review corrections

Terra verified two blockers; both are corrected before merge. The capped
adjacent-fitness demerit sum now uses wide intermediate arithmetic, avoiding
a debug overflow for `\adjdemerits=-2147483647`. Paragraph-start and live
language changes map out-of-range values to language 0, matching TeX rather
than clamping to 255. New live-pdfTeX regressions cover both (including
paragraph tracing, initial language 256, transitions from 255, and -1).
Their showlists repro also exposed stale diagnostic depth/breadth limits;
show_activities now initializes those limits as TeX's show_box does.
Full VM/kpse checks gate 201 traces after these corrections.
