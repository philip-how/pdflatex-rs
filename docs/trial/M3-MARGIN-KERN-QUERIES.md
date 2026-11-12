# M3 left/right margin-kern queries

Status: implemented on `t3/margin-kern-queries` from parent `738ce55`.  This
adds pdfTeX's `\leftmarginkern` and `\rightmarginkern` `convert` primitives;
it does not change protrusion, margin-kern ownership, line breaking, font
expansion or the serialized layout.

Canonical source: `.spec/pdftex.web` SHA
`a40dcca596559e0fe72b9b0468c14a2b5265f5acc8109958784db94b006529e6`
(matching `/tmp/opencode/m3src`), oracle pdfTeX
3.141592653-2.6-1.40.29.

## Source contract

- Codes are `left_margin_kern_code = pdftex_first_expand_code + 9` and
  `right_margin_kern_code = ... + 10` (`pdftex.web:10822-10823`), registered
  under `convert` (`10869-10872`) and printed as their escaped names
  (`10928-10929`).
- The scanner path (`11026-11030`) is `scan_register_num`,
  then `fetch_box(p)`.  A void register or any node whose type is not
  `hlist_node` calls
  `pdf_error("marginkern", "a non-empty hbox expected")`.  An empty
  `\hbox{}` is still an hlist and is accepted.
- The printed result (`11371-11400`) only reads the box list:
  - left: start at `list_ptr(p)`; advance while `cp_skipable(p)` or the
    node is glue with subtype `left_skip_code + 1`; accept only a
    `margin_kern_node` with subtype `left_side`;
  - right: start from `prev_rightmost(q, null)`, then walk left with
    `prev_rightmost(q, p)` while `cp_skipable(p)` or glue subtype
    `right_skip_code + 1`; accept only `right_side`;
  - anything else prints the literal `0pt`; a selected width is printed
    with `print_scaled(width)` followed by `pt` (so it is signed, and a
    selected zero is `0.0pt`).
- `cp_skipable` (`24548-24563`) skips inserts, marks, adjusts, penalties,
  non-image/non-form whatsits, empty discretionaries, zero-width math,
  zero/normal/auto kerns, `zero_glue` identity, and empty zero boxes.
  `prev_rightmost` (`34368-34384`) returns the predecessor and handles a
  null tail before the head.
- The query never takes a box, changes a link, frees a node or changes a
  register.  Nested boxes are not searched: only the selected hlist's
  top level is inspected, exactly as in the source print branch.

## Implementation

- `crates/lrs-vm/src/pdfext.rs`: `LEFT_MARGIN_KERN_CODE = 16`,
  `RIGHT_MARGIN_KERN_CODE = 17`; registration in `register`; the
  converter branch in `pdf_convert_bytes` performs the box scan and fatal
  diagnostic; `margin_kern_query` implements the two source walks.
- `crates/lrs-vm/src/nodes.rs`: `NodeArena::cp_skipable` and
  `NodeArena::prev_rightmost` are now the single implementations.
  `LineBreaker` delegates to them, so paragraph word scanning, language
  caching and level-2 protrusion are unchanged.
- `crates/lrs-vm/src/print.rs`: `\meaning`/`\show` print the two new
  convert names.
- Normal `convert` semantics give aliasing, `\global\let`, grouping,
  `\edef` expansion and scanner errors without a stub, assignment or
  constant: these are ordinary primitives.

## Format compatibility

Schema remains **31**: no serialized struct/layout changed.  Primitive
meanings are persisted in the format's primitive map, so an old schema-31
format still loads but intentionally does not acquire the new names by
magic.  `\ifdefined` evidence (`backcompat/primitive-check.tex`):
retained format SHA `5e75f05c...f769` printed `LEFT/RIGHT-UNDEFINED`;
fresh format printed `LEFT/RIGHT-DEFINED`.

Fresh genuine schema-31 format, built once from real `pdflatex.ini` with
`KEEP=1 scripts/vm-latex-fmt.sh none`:
`/home/philip/.cache/latex-rs-build-tmp/lrs-vm-latex-fmt.Ei1oCt/ours/pdflatex.lfmt`,
11,326,088 bytes, SHA256
`5ab957250d8199b9fb55aa614110a432915c941957b52cab80d32543ea3ec058`.
The known dump-statistics normalized tail difference remains (ours 1439 vs
oracle 1457 lines); the engine itself exits normally and the format loads.
The retained format still passes `actual_real_format_map_and_primitives`
with the preserved 5617-entry glyph map (5404 numeric, 213 raw, 0
undefined, 953 TFM keys), pool identities and cache checks.  No alias, stub
or injected primitive was used.

## Tests and live oracles

- Trace oracles `pdftex -ini -etex`, normalized byte-for-byte:
  `11-boxes-margin-kern-query` (level 1 and 2; left/right; leftskip/
  rightskip; no margin; empty hbox; skip-only box; copied box; signed
  negative code; sparse registers 254/300; bad register 32768; global and
  local aliases; `\edef`; `\meaning`; `\showbox` before/after),
  `11-boxes-margin-kern-query-void` and
  `11-boxes-margin-kern-query-vertical` (PDF-mode fatal diagnostics).
- Typed tests in `pdfext.rs`: source codes, skip/zero/signed selection,
  read-only box/register checks, empty box, void and vertical failures.
- `cargo test -j1 -p lrs-vm --test trace` passes both `trace_logs` and
  `format_reload_equivalence`, including the new traces.
- Real package probe with microtype + varwidth (its patch executes
  `\leftmarginkern`/`\rightmarginkern`; candidate log says
  `Patching varwidth to enable character protrusion`): gate and target
  pass, `.aux` identical across two passes.
  Evidence `/home/philip/Developer/latex-rs-artifacts/margin-kern-2026-11-13/package-probe/`.

## Attention and bounded rechecks

Attention (`1706.03762v7`, source cache unmodified, fresh format, frozen
epoch, two passes) now compiles with **no TeX errors** and **every pass's
aux files match**; pages 1-11 and 13-15 have identical normalized content
streams, and four of the five page-1 embedded fonts are byte-identical.
Before the patch the same source reproduced `Missing number` /
`Illegal unit of measure` at `ms.tex:121/127` and exited 1.  Evidence:
`/home/philip/Developer/latex-rs-artifacts/margin-kern-2026-11-13/fresh/attention/`
(and `.../baseline/attention/`).

Page 12 still differs first at raw UTF-8 `Täckström` in `ms.tex:326`
(reference T1 bytes `T\344ckstr\366m`; candidate
`T\303...\303...um`), which changes the citation-27 line width and
microtype expansion.  Minimal repro
`.../margin-kern-2026-11-13/unicode-repro/u.tex` shows pdflatex prints
`Oscar Täckström and Oscar Täckström.` while the candidate prints the
escaped form correctly and the raw form as mojibake.  The extra raw
glyphs also change the shared T1 `NimbusRomNo9L-Regu` subset, which is the
only page-1 font-program difference.  The earlier VF candidate has the
same page-12 mojibake, so this is pre-existing.  It is an inputenc/T1
mapping blocker outside the margin-kern query root, not a reason to change
the converters.

Bounded reruns on the same source/format, no implementation:
`.../margin-kern-2026-11-13/diagnostic/resnet-bert/`.

- ResNet: reference compiles 12 pages; candidate exits 1 with first
  `Misplaced \cr`/alignment errors at
  `residual_v1_arxiv_release.tex:249`, the close of the `table*` whose
  `\blocka`/`\blockb` cells contain nested `\left[\begin{array}...\right]`
  (`:209-212`).  The isolated table compiles; surrounding float context is
  required, so it is reported rather than fixed here.
- BERT: reference and candidate both complete three passes (16 pages), but
  gate/target fail first on page 6 around `experiment.tex:29`; the
  candidate fits `(SQuAD` onto the first line (width 223.66 vs 218.27)
  and shifts text/spacing, with downstream named-destination positions.
  Final `.aux` agrees; only pass-1 `.aux` differs on one label's page
  (`appendix:sec:different_masks`, 5 vs 4).

## Limits

- No claim of whole-microtype, 100-document or all-13 corpus parity.
- Attention page 12 and the ResNet/BERT blockers above remain genuine.
- The converter reports top-level margin kerns only; it deliberately does
  not search nested boxes or infer visual margins beyond pdfTeX's print
  branch.
- No new format schema was introduced; old schema-31 files remain
  loadable, but new primitive meanings require the fresh format.
