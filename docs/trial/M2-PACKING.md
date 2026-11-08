# M2a box packing API (first reviewable slice)

Status: the first box/vertical-list packing slice passed Sol API/ownership
review after fixing breakpoint repair ordering and diagnostic line endpoints.
Manager VM/kpse checks and the new live-pdfTeX split regression pass;
PASSING=164. The remaining gaps below are still outstanding.  This document is
the hand-off contract for `crates/lrs-vm/src/nodes.rs`.

## API

`PackMode` selects TeX's `exactly`/`additional` (`to`/`spread`):

- `hpack(&mut self, list: Option<NodeId>, w: i32, m: PackMode) -> NodeId`
  — `tex.web` §649.  Consumes `list`; returns a new `HList` node.  Sets
  dimensions, `glue_sign`/`glue_order`/`glue_set` and `last_badness`, and
  emits TeX's overfull/underfull/tight plus `\overfullrule` diagnostics.
- `vpack(&mut self, list: Option<NodeId>, h: i32, m: PackMode, max_depth: i32) -> NodeId`
  — `tex.web` §668 (`vpackage`).  Consumes `list`; `max_depth` is
  `\boxmaxdepth` for `\vbox`/`\vtop` and `\splitmaxdepth` for `\vsplit`.
- `scan_spec(group, three_codes)`, `scan_box(context)`, `package(vtop)`,
  `box_end`, `begin_box(context)` — §645, §644, §1056-1058.
- `append_to_vlist(b)` — §1074: `\baselineskip`/`\lineskip` glue before a
  box appended to a vertical list, then depth tracking.
- `append_box(b)` — §1075: vertical append (with adjustments), hbox
  append, and TeX's current math placeholder (see gaps).
- `last_box()` — §1075 `\lastbox`, including discretionary
  `replace_count` protection and shift reset.
- `move_box(vertical)` — §1075 `\raise`/`\lower`/`\moveleft`/`\moveright`.
- `unpackage()` — §1076 `\unhbox`/`\unhcopy`/`\unvbox`/`\unvcopy`.
- `append_glue()` / `append_rule()` — §1049/§1074 h/v skips, `fil`
  variants and rules, including `prev_depth`/`space_factor` updates.
- `leader_ship()` — §1054 `\leaders`/`\cleaders`/`\xleaders`;
  `BoxContext::Leader { kind }` carries the typed leader context through
  the box group.  See `M2-LEADERS.md` for the complete construction,
  packing, display and M3 shipout contract.
- `vsplit(n, h)` — §976; `vert_break` §975 and `prune_page_top` §974 are
  private.  Marks in the split-off part become `split_first_mark` /
  `split_bot_mark`.
- `arith::badness(t, s)` and `arith::INF_BAD` — §108 exact integer form
  (including the two overflow-avoiding branches).

`BoxNode` carries `width/height/depth/shift/list/glue_set/glue_sign/
glue_order/subtype`; `UnsetNode` now also carries `shift`, matching
`shift_amount` use in §649/§668.

## Ownership and arena lifetime

- All lists use typed `NodeId` handles into `NodeArena`; there are no raw
  pointers.  A `NodeId` is valid only while reachable from state or a
  root (`cur_list`, registers, page/contrib lists, adjustment lists,
  split marks).
- `hpack`/`vpack` consume the passed list.  On success every node is
  either reachable through the returned box or (for an active
  adjustment list) transferred to `adjust_head`/`adjust_tail`; the
  temporary `adjust` node itself is freed after its inner list moves.
- `append_to_vlist`/`append_box` link the box (and collected adjustments)
  into `cur_list`; ownership moves to that list.  Box registers release a
  discarded box with `flush_node_list`; `\box n`/`\unvbox n` void the
  register without an extra save-stack entry (eq_level unchanged).
- `vsplit` consumes the register's `VList` node, replaces the register
  with a fresh `vpack` remainder (or void), and returns a fresh split
  `VList`; its eq_level is preserved (`replace_box_reg`).
- Token lists (`Mark`, split marks) are `Rc` handles.  Snapshot capture
  interns by `Rc` address into `TokenRef`s, so aliases stay aliases after
  dump/load; no addresses are serialized.  State is exhausted by the
  snapshot: new fields (`pack_begin_line`, `adjust_active`,
  `adjust_head/tail`, page builder skeleton, `split_first/bot_mark`) are
  in `FormatState`.  Combined with the M1 integer-parameter additions on
  `t3/5327de79`, the M2a format schema was **version 5**; the M2b
  paragraph slice added hyphen-minimum fields to language whatsits and
  used **version 7** (see `M2B-PARAGRAPHS.md`); the M2c math candidate
  independently used version 6.  The combined integration candidate is
  **version 8**; the M2d alignment slice on top of it takes the next free
  layout, **version 9**.  Main's text slice takes **version 10** for the
  corrected immediate-extension meanings, and the combined M2e page-builder
  tree takes **version 12** (the standalone page layout 11 is rejected
  because it predates that semantic change); the leaders slice adds the
  transient `BoxContext::Leader` variant and the `GlueSpec.shared_zero`
  pointer-identity marker and takes **version 13** (see `M2-LEADERS.md`; a
  future combined glyph-mapping change must take a fresh version).  Each
  header assertion requires its own version and rejects every older layout
  (5-7 for schema 8, 5-8 for schema 9, 5-11 for schema 12, 5-12 for
  schema 13).

## Source sections

- `tex.web` §108 (badness), §133-141/§173-198 (nodes, display),
  §211-219 (semantic nest), §645-679 (`scan_spec`, `hpack`, `vpackage`,
  `append_to_vlist`), §974-976 (`prune_page_top`, `vert_break`, `vsplit`),
  §1049/§1054/§1074-1076 (`append_glue`, leaders, box appending, unbox,
  lastbox).
- `pdftex.web` §hpack (`pre_adjust`, font-expansion hooks): only the
  adjustment-list portion is relevant here; pre-adjust and expansion are
  deferred (M2b).  e-TeX extended box register numbers are used.
- `etex.ch` §47.1079: 15-bit box register numbers.

## Test coverage

`cargo test -p lrs-vm`: 43 unit tests + 10 format tests + trace suite.
`PASSING` has 163 traces (155 before this slice, all still passing).
New oracle traces (pdfTeX 3.141592653-2.6-1.40.29, `pdftex -ini -etex`):

- `11-boxes-boxmaxdepth` — local `\boxmaxdepth` is read before `unsave`.
- `11-boxes-hrule-prevdepth` — `\hrule` resets `prev_depth`, so no
  spurious `\baselineskip`.
- `11-boxes-pack-glue` — `fil`/`fill` order, `glue_set` display,
  `to`/`spread`, `\vtop` adjustment.
- `11-boxes-pack-overfull` — overfull/underfull hbox/vbox diagnostics,
  `\overfullrule`, short display, vbox diagnostic has no short display.
- `11-boxes-raise-rule` — raise/lower shifts and rules in a vbox.
- `11-boxes-unbox-lastbox` — unbox/uncopy ownership and `\lastbox`.
- `11-boxes-vsplit` — split/remainder, void split, empty split.
- `11-boxes-vsplit-kern-glue` — a glue after a kern is not a legal
  `vert_break` breakpoint (tex.web `precedes_break`), so the chosen split
  differs from a naive implementation.

Unit tests cover adjustment transfer on/off, arena reuse, box-register
and group-restore flushing, `\lastbox` discretionary protection, and
split-mark `Rc` alias identity across a serialized snapshot.

## Remaining M2a gaps (not claimed complete)

- `\everyhbox`/`\everyvbox` are now executed by `begin_box` and the
  `\partokencontext` box-close rule is implemented (see
  `M2B-PARAGRAPHS.md`).  Remaining non-box `\partokencontext>1` sites are
  tracked in `M2B-PARAGRAPHS.md`/`M2-PAGES.md`.

- `pack_begin_line` is plumbed but set by the paragraph/alignment builders
  (M2b/M2d); until then pack diagnostics say "detected at line".
- `\vadjust`, `\mark`/`\marks<n>` and `\insert` now have primitives and
  page/vsplit integration (see `M2-PAGES.md`); hpack's adjustment transfer
  is exercised by real paragraph traces.  pdfTeX `pre_adjust` is deferred.
- `\leaders`/`\cleaders`/`\xleaders` construction, box/rule scanning,
  required-glue validation, packing measurement, copying and display are
  implemented; see `M2-LEADERS.md`.  Replication/drawing of leaders and
  rule running-dimension resolution remain the M3 shipout backend.
- A box in math mode is appended directly instead of becoming a
  `sub_box` noad (M2c).
- `\vrule` in vertical mode starts a paragraph in TeX (M2b); it is
  reported instead of silently appended.  `\hrule` in math mode is
  likewise reported (M2c).  Other wrong-mode recovery differences in
  `main_control` remain.
- `\unhbox` in vertical mode starts a paragraph in TeX rather than
  reaching `unpackage`; the invalid-mode recovery difference is M2b.
- The first M2e page-builder/output slice now exists (see
  `M2-PAGES.md`): page/contribution lists, `\output`, insertion classes,
  marks and `\vadjust` are implemented.  Its remaining gaps are the M3
  shipout/PDF dependency, full malformed-output recovery, and untested
  real-LaTeX column/float mark interactions.  `\lastbox` on the main
  vertical list now follows TeX's contribution/page split.
- pdfTeX font expansion/protrusion and `margin_kern`/`disc` handling in
  hpack belong to M2b.  `short_display` covers the node kinds that exist
  today.
