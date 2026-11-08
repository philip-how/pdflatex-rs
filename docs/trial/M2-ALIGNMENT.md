# M2d alignment slice: `\halign`, `\valign` and unset boxes

Status: the first coherent alignment slice is implemented on
`t3/m2d-alignment-primitives`, based on the reviewed schema-8
paragraph/math integration tree (`8bd2bd0`).  The three existing ungated
`14-*` corpus traces and nine new focused oracle traces match pdfTeX
3.141592653-2.6-1.40.29 live (`scripts/vm-diff.sh`); `cargo test -p lrs-vm
-p lrs-kpse` is green and `tests/trace/PASSING` is **233** (221 baseline
traces plus the 12 alignment traces).  This is **not** a claim that M2d or
M2 are complete; the outstanding areas are listed below.

## API

New module `crates/lrs-vm/src/align.rs`:

- `Vm::init_align()` — `tex.web` §768 `init_align`: push the alignment
  stack, scan the box specification and preamble, enter the alignment
  group, insert `\everycr`, then call `align_peek`.
- `Vm::align_peek()` — choose `\noalign`, the final right brace, or the
  next row (`init_row`/`init_col`).
- `Vm::insert_v_template()` — the §340/§768 scanner hook.  When a tab,
  `\span` or `\cr` arrives at `align_state=0`, it saves that command in
  `extra_info`, inserts the current row's \<v_j> template (or the
  `\omit` template) and resets `align_state`.
- `Vm::do_endv()` — the `\endtemplate` action: `end_graf` and
  `fin_col`/`fin_row`.
- `Vm::align_error()`, `no_align_error()`, `omit_error()` — TeX's
  misplaced-delimiter recovery, including the inserted `{`/`}` path.
- `pub struct AlignStackLevel` — the saved `cur_align`, `preamble`,
  `cur_span`, `cur_loop`, `align_state`, `cur_head` and `cur_tail` of a
  nested alignment.

`tex.web` reuses a null box for each preamble alignrecord.  The typed
representation keeps that shape on `nodes::UnsetNode`:

- `align_extra` — `extra_info`, the command that ended the current cell.
- `u_part` / `v_part` — the \<u_j>/\<v_j> `TokenList`s.  They are shared
  `Rc` handles and are interned by the format snapshot.
- `span_head` — the span-node list for a starting column (`None` is TeX's
  `end_span`).
- `width/height/depth/list/glue_*`/`span_count` retain TeX's unset-box
  meanings (`glue_order` is the total stretch order, `glue_sign` the
  total shrink order while the node is unset).

Span entries are `Node::Span { width, span }`; `link` is TeX's `info`
chain and `span` is the decremented column count.  They live only in the
preamble and are flushed with it.

`State` carries the live alignment globals:

```text
align_stack: Vec<AlignStackLevel>
preamble, cur_align, cur_span, cur_loop, cur_head, cur_tail
```

## Implemented semantics

- `\halign`/`\valign` primitives in the modes where TeX allows them:
  vertical/horizontal alignment entry, `hmode+halign` through
  `head_for_vmode`, horizontal `\valign` through a new paragraph, and
  math-mode rejection.  Displayed-math alignment is explicitly reported
  as unimplemented (see gaps), not silently faked.
- Preamble scanning through `get_preamble_token`: `#` recognition,
  spaces removed from the beginning of the \<u_j> template, `\span`
  tokens skipped/expanded once, `\tabskip` assignment recognised and
  executed (including `\global` state), the single-`#` diagnostics, and
  `\endtemplate` terminated \<v_j> templates.
- Finite and periodic preambles: `cur_loop` records the repeat point and
  `lengthen_preamble` copies the templates and following tabskip glue.
- Rows and columns: `init_row`, `init_span`, `init_col`, `fin_col`,
  `fin_row`, including `\omit`, `\span`, `\cr`, ignored `\crcr`,
  `\everycr`, and `\noalign` with its own save level.
- Cell packaging at natural size through the reviewed `hpack`/`vpack`
  APIs, adjustment/mark/insert transfer through `adjust_tail`, total
  stretch/shrink order initialization, and TeX's row/column `unset_node`
  conversion.
- `fin_align`: span-width resolution (`update_span_width` and the
  `info`-chain merge), column-width computation, preamble packaging with
  the temporary suppression of `\overfullrule`, running rule dimensions,
  unset-to-hbox/​vlist conversion with the exact glue-ratio arithmetic,
  blank tabskip/empty-box padding for spanned columns, and insertion into
  the enclosing list.  `pack_begin_line` is negative during alignment
  packing, so over/underfull diagnostics say “in alignment at lines”.

## Source sections

- `tex.web` §141 (`unset_node`), §768-812 (`push_alignment`,
  `pop_alignment`, `init_align`, `align_peek`, `init_row`, `init_span`,
  `init_col`, `fin_col`, `fin_row`, `fin_align`, span lists), §340/§341
  (`get_next` alignment hook), §324 (`end_token_list` and
  `u_template`), §311 (`aligning` runaway recovery), §1029-1058
  (`main_control`, `handle_right_brace`), §217/§218 (`push_nest`,
  `tail_append`), §649/§668 (`hpack`, `vpackage`), §1074/§1075
  (`append_to_vlist`, boxes), §314 (`\showlists` `prevdepth`).
- `etex.ch` node numbering for `lastnodetype` is untouched; `Node::Span`
  is internal and never appears as a list tail.

## Snapshot and schema

The alignment slice adds serialized node variants/fields and live state,
so it uses **schema 9**.  `dump::VERSION` is 9 and the format header
assertion/rejection test require 9; versions 5/6/7/8 (and all other
layouts) are rejected.  `FormatState::capture`/`restore` cover the
alignment stack, all six live pointers, the alignrecord `u_part`/`v_part`
token lists and the span-node chain.  The format test
`previous_combined_format_versions_are_rejected` checks that versions
5/6/7/8 all fail with `expected 9`.
`snapshot::tests::live_alignment_state_and_alignrecord_templates_survive_a_snapshot`
round-trips a live preamble, alignrecord, shared u/v handle and span node.

Actual restriction: normal `\dump` is rejected whenever a group is open
(`dump.rs` checks `eqtb.save_stack`/`cur_level`), and an alignment always
holds an open `align_group`; an ordinary format dump therefore cannot
occur in the middle of an alignment.  The snapshot representation still
encodes every live alignment field, so the structural guarantee does not
depend on that dump-time restriction.  Like the earlier tracks, this
test establishes structural restoration, not mid-alignment execution
continuation.

## Oracle coverage

All logs are generated live with `pdftex -ini -etex` and normalized by
`scripts/vm-normalize.py`:

- `14-align-halign-basic` — two rows, tabskip, cell dimensions and
  `\showbox` structure.
- `14-align-omit-noalign` — `\omit`, `\noalign{\hrule}`, running rule
  width and a stretched cell.
- `14-align-to-width` — `\halign to 60pt`, underfull alignment
  diagnostic, column glue setting.
- `14-align-span` — one and two-column spans, the span-width merge
  (`w_12 - t_1 - w_1`), empty-box padding and subsequent rows.
- `14-align-crcr-everycr` — `\everycr` noalign kerns and ignored
  trailing `\crcr`.
- `14-align-tabskip-periodic` — periodic preamble extension with
  different tabskip values before/inside the repeating unit.
- `14-align-valign` — vertical alignment in an hbox, vertical unset
  boxes and column height resolution.
- `14-align-nested` — a halign inside a vbox inside a halign cell.
- `14-align-templates` — expanded \<u_j>/\<v_j> macros, `\kern` in a
  template and a global count read after the alignment.
- `14-align-grouping` — per-cell local assignments are discarded by
  `unsave`/`new_save_level`, while the printed template values are the
  per-cell ones.
- `14-align-showlists` — live unset rows and `prevdepth` inside
  `\noalign` (also fixes the missing-unit `prevdepth` display bug).
- `14-align-errors` — extra alignment tab, missing `#` in a preamble,
  missing `\cr` at the closing brace, misplaced `\noalign`/`\omit`/`\cr`.

`scripts/vm-diff.sh` passes for every trace above.  The trace suite runs
each gated trace twice (INITEX and reloaded format) in
`format_reload_equivalence`.

## Remaining gaps (not claimed)

- Alignment in displayed math (`$$...\halign...$$`, `\eqalign`): the
  display-math builder is the documented M2c gap, so `init_align`
  reports “alignment inside display math (display math builder)” and
  leaves the input untouched.  Inline math `\halign` takes TeX's illegal
  case, and math `\valign` takes the missing-`$` path.
- Page building: `fin_align` does not call `build_page` (M2e); the
  completed alignment stays on the current vertical list.  Consequently
  `\output`, insertions, marks and page breaking around alignments are
  not exercised.
- `\vadjust`/`\mark`/`\insert` nodes are still absent (M2e); the
  adjustment transfer path is exercised only by hpack's existing unit
  tests, not by an alignment oracle case.
- `\leaders`/`\cleaders`/`\xleaders` in cells are M2a/M2e; hpack accounts
  for their dimensions only.
- pdfTeX `\pdfadjustspacing`/`\pdfprotrudechars` expansion/protrusion is
  M2b and is not applied inside alignment cells.
- Deep error recovery after interwoven alignments: the fatal
  `(interwoven alignment preambles are not allowed)` guards and the
  basic misplaced-delimiter paths are ported, but exact recovery for
  arbitrary unbalanced-brace nests is not claimed.  Empty preambles and
  malformed combinations of `\span`, extra tabs and the last column hit
  explicit internal guards instead of TeX's undefined/impossible paths;
  those recoveries are not oracle-gated.
- The `\span`-in-preamble expansion path is ported from
  `get_preamble_token`, but no separate oracle trace exercises it yet.
- The full format build still stops at `fontmath.ltx:410 \mathaccent`
  (M2c accent gap); alignment does not change the M1 acceptance status.

## Sol-high review corrections

Sol completed the bounded review and verified two auxiliary-state defects.
Entry now preserves the inherited horizontal space factor; exit transfers
the finished alignment's vertical prev_depth or horizontal space_factor
across pop_nest, matching tex.web's aux_save/aux restoration. Three live
oracle regressions cover post-halign interline glue, post-valign space
factor, and inherited space factor inside noalign. PASSING=236 after these
corrections. Other ownership, preamble/span and snapshot checks found no
additional consequential defect; this is not full M2d acceptance.
