# M2a leaders (`\leaders`, `\cleaders`, `\xleaders`)

Status: the leaders construction/packing slice is implemented on
`t3/bounded-leader-semantics` (schema **13**).  It registers the three
primitives, scans a box or rule, attaches it to the required glue command,
measures it in `hpack`/`vpack`, preserves it through copy/unbox/flush and
prints it with TeX's `\leaders`/`\cleaders`/`\xleaders` node forms.  This is
**not** a shipout implementation: on this slice `\shipout` was still
undefined; the combined M3 integration branch registers chr 99 as the
consuming shipout seam (`M3-INTEGRATION.md`) and leader replication remains
future M3.3b work.

## API

- `Vm::leader_ship()` — `tex.web` §1054.  `cur_chr` is `a_leaders` (100),
  `c_leaders` (101) or `x_leaders` (102); the handler calls
  `scan_box(BoxContext::Leader { kind })`.
- `LeaderKind::{Aligned, Centered, Expanded}` — typed replacement for the
  three chr codes; `subtype()` returns the exact TeX glue subtype
  (`A_LEADERS`/`C_LEADERS`/`X_LEADERS` = 100/101/102).
- `BoxContext::Leader { kind }` — a box context above `box_flag` (§640).
  It is pushed while the leader box is being constructed and consumed by
  `box_end` when the closing brace packages the box.
- `Vm::finish_leader(leader_box, kind)` (private) — TeX's `<Append a new
  leader node that uses |cur_box|>`:
  1. `get_x_token` until the token is neither a space nor `\relax`;
  2. accept `\hskip`/`\hfil`/`\hfill`/`\hss`/`\hfilneg` when
     `abs(mode)<>vmode`, and `\vskip`/`\vfil`/`\vfill`/`\vss`/
     `\vfilneg` when `abs(mode)=vmode` (the glue command is decided by the
     *outer* mode after `package` popped the box nest);
  3. run `append_glue`, then set exactly that glue node's `subtype` to the
     leader kind and store the box/rule in its `leader` field.
  Otherwise print `Leaders not followed by proper glue`, run `back_error`
  (the offending token is reinserted for normal recovery), and flush the
  leader box.
- `Vm::append_glue()` now returns the created `NodeId`; ordinary callers
  ignore it and `finish_leader` attaches the leader to exactly this node.
- `scan_box`: when the context is a leader context, direct `\hrule` and
  `\vrule` are accepted in addition to `make_box` commands.  Other
  contexts still accept only `make_box`.
- `begin_box`: a leader context is **not** an `adjusted_hbox_group`
  (`box_context >= box_flag` in §1057).  Only `Append`/`Shifted` contexts
  below `box_flag` become adjusted hboxes in vertical mode.
- `BoxContext::appends_to_list()` expresses that `< box_flag` test.

`register()` defines `leaders`, `cleaders` and `xleaders` with
`LEADER_SHIP` command 31.  `\shipout` remains unregistered; an M3 backend
registers `LEADER_SHIP` with `SHIP_OUT_CHR` (= 99) and takes that branch
without touching leader construction or packing.

## Node representation and ownership

A leader is exactly a `Node::Glue { spec, subtype, leader: Some(box) }`
where `subtype >= A_LEADERS` and `box` is a `HList`, `VList` or `Rule`.
Ordinary glue keeps `leader: None`.  There is no separate leader node type.

- The box group owns the list until `hpack`/`vpack` finishes the box; the
  glue then owns the box through the `leader` field.  `copy_node_list`
  deep-copies the leader (`tex.web` §204) and `flush_node_list` recursively
  frees it (§202), so `\copy`, `\unhbox`/`\unhcopy`,
  `\unvbox`/`\unvcopy`, group restore, box-register replacement and
  `\leaders\copy`/`\leaders\box`/`\leaders\lastbox` preserve ownership.
- The adjustment transfer in `hpack` does not touch leader glue; a box
  built for a leader in vertical mode uses a plain `hbox_group`, so
  `\vadjust` material stays inside the leader box exactly as in TeX.
- `hpack`/`vpack` consume the list as before.  No leader box is dropped:
  an invalid trailing glue command flushes the box only after TeX's
  `back_error` recovery, and `scan_box`'s wrong-token path reinserts the
  token before complaining.

## Packing and measurement (audited against `tex.web` §649/§668)

`hpack`, `<Incorporate glue into the horizontal totals>`:

```
x += width(spec)
total_stretch[order] += stretch(spec)
total_shrink[order]  += shrink(spec)
if subtype >= a_leaders:
    height(leader) > h -> h = height(leader)
    depth(leader)  > d -> d = depth(leader)
```

The leader box contributes **height/depth only**, never width.  `width` is
the glue width; `hpack` does not replicate the leader.

`vpack`, `<Incorporate glue into the vertical totals>`:

```
x += d; d = 0; x += width(spec)
total_stretch[order] += stretch(spec)
total_shrink[order]  += shrink(spec)
if subtype >= a_leaders:
    width(leader) > w -> w = width(leader)
```

The leader box contributes **width only**, never height.  This matches the
pinned source; the old fields were already shaped correctly, and the new
oracles exercise both directions.

### Running, zero and negative rule dimensions

`scan_rule_spec` keeps TeX's defaults and `null_flag` (`NULL_FLAG`,
`-0x40000000`) untouched:

- `\hrule`: `height=0.4pt`, `depth=0`, `width=null_flag`;
- `\vrule`: `width=0.4pt`, `height=depth=null_flag`.

A leader rule stores those dimensions verbatim.  The `max` accounting above
naturally ignores `null_flag` (it is very negative), which is correct:
`is_running(d)` is true only for `null_flag`, and the M3 output pass resolves
running height/depth against the **containing box** (hlist) or running width
against the **containing box** (vlist).  No approximated dimension is
stored in this slice.  Zero and negative rule dimensions are kept verbatim
too; they simply do not grow the packed box (negative/zero fails the `max`),
and the output pass's `(thickness>0) and (width>0)` test suppresses empty
rules.  `\showbox` prints `*` for `null_flag` and the signed scaled value
otherwise; the `11-boxes-leaders-rule-dims` oracle checks all cases.

## Display

`show_node`/`showlists` implement `tex.web` §173/§198 exactly:

- glue with `subtype >= A_LEADERS` prints `\leaders <spec>` (with `c`/`x`
  inserted after the backslash for `\cleaders`/`\xleaders`), then a
  `node_list_display` of the leader box/rule;
- rules print `\rule(height+depth)xwidth`, with `*` for running dimensions;
- `short_display` prints a space exactly when `GlueSpec.shared_zero` is
  false, matching §173's `glue_ptr(p)<>zero_glue`.  `shared_zero` is set on
  the shared zero specification (initial/unassigned glue registers and
  parameters, `\lastskip` with no tail) and cleared for fresh scans and
  `new_spec` arithmetic.  The `11-boxes-leaders-zero-glue` oracle pins the
  distinction between `\hskip\skip0` (zero register) and `\hskip 0pt`.
- `print_cmd_chr(leader_ship, chr)` maps 99..102 to
  `\shipout`/`\leaders`/`\cleaders`/`\xleaders`; `\show\leaders` and error
  recovery print the genuine names.

## M3 shipout consumer contract

This slice owns construction, measurement, display, copying and snapshot
state.  The future M3 backend owns **replication and drawing**; it must
consume the stored nodes exactly as `tex.web` §625-634 (DVI) / pdfTeX's
corresponding output sections do:

- `hlist_out`: first compute the adjusted glue width
  `rule_wd = width(spec) - cur_g` with `cur_g` accumulated from the box's
  `glue_sign`/`glue_order`/`glue_set`, then `rule_wd += cur_g`.
  - rule leader: `rule_ht=height(rule)`, `rule_dp=depth(rule)`; resolve
    running values against the containing hlist's `height`/`depth`;
    thickness = `rule_ht+rule_dp`; draw only when thickness>0 and
    `rule_wd>0`.
  - box leader: `leader_wd=width(leader)`; when `leader_wd>0` and
    `rule_wd>0`, add TeX's 10sp rounding slop to `rule_wd`, set
    `edge=cur_h+rule_wd`, position per subtype (`a_leaders`: round the
    current position up to the next multiple of `leader_wd` from
    `left_edge`; `c_leaders`: add `lr div 2`; `x_leaders`: `lx=lr div
    (lq+1)` and add `(lr-(lq-1)*lx) div 2`), replicate while
    `cur_h+leader_wd<=edge` advancing by `leader_wd+lx`, then set
    `cur_h=edge-10`.
- `vlist_out`: the same with `rule_ht` as the adjusted glue height;
  rule leader sets `rule_wd=width(rule)`, `rule_dp=0`, resolves a running
  width against the containing vlist, and draws with `rule_ht` as
  thickness; box leader uses `leader_ht=height+depth` and the vertical
  analogue of the aligned/centered/expanded placement, then
  `cur_v=edge-10`.
- `shift_amount(leader_box)` is honored when the box is drawn.  This slice
  creates leader boxes only through `scan_box`, which accepts box/rule
  tokens (not `\raise`/`\moveleft`), so a freshly built leader has shift 0;
  a register copied with `\copy` can still carry its shift.
- Renderer must not increment page/output counters or pretend a shipout:
  `\shipout` and the `[n]`/`Output written` lines remain the M3 backend's
  job.  `\leaders` inside pages, outputs or inserts is stored and measured
  now; it is rendered only when M3 walks those lists.

No PDF-specific code or old `lrs-pdf` document model is used here.

## Snapshot and schema

The slice adds `BoxContext::Leader { kind }`, a new variant of the
serialized `BoxContext` enum, and `GlueSpec.shared_zero`, TeX's
`glue_ptr==zero_glue` pointer identity (needed for the exact §173
short-display space and not part of any dimension).  Both change the
serialized layout, so the format takes the next free version, **13**; the
header assertion now requires 13 and the rejection test covers 5-12.  A
real `\dump` is still rejected while any group is open, and
`store_fmt_file` runs with an empty `box_contexts`, so a genuine `.lfmt`
never contains a leader context; the variant exists for structural
snapshots and for the lifetime of an open box construction.  If a future
tree also changes the serialized glyph-mapping state, it must take a fresh
combined version rather than reusing 13; schema 13 is only this leaders
layout on top of schema 12.

`Node::Glue.leader` was already serialized; no node-layout change was
needed for the leader pointer itself.

## Oracle coverage

Eleven live `pdftex -ini -etex` traces (normalized by
`scripts/vm-normalize.py`) were added; all expected logs are generated from
the pinned pdfTeX 3.141592653-2.6-1.40.29:

- `11-boxes-leaders` — all three box leader kinds in hboxes; rule leaders
  in hboxes and vboxes; running-dimension showbox forms.
- `11-boxes-leaders-pack` — `to`/`spread`, stretch/shrink orders
  (`plus`/`minus`/`fil`/`fill`/`1fil`), leader box measurement in both
  directions.
- `11-boxes-leaders-copy-unbox` — `\copy` of a box containing leaders,
  `\unhbox`/`\unvcopy` transfer, `\copy` as the leader box itself and
  `\lastbox` as a leader.
- `11-boxes-leaders-nested` — leader boxes containing further leaders, a
  macro that expands to the leader box, and assignments inside the box.
- `11-boxes-leaders-showlists` — `\showlists` in restricted horizontal and
  internal vertical mode with leaders.
- `11-boxes-leaders-errors` — `\show\leaders`/`\show\cleaders`/
  `\show\xleaders`, missing box, wrong glue command in horizontal and
  vertical mode, and bounded error recovery; uses a genuine `\output`
  routine that shows and clears box 255 instead of a fake shipout.
- `11-boxes-leaders-rule-dims` — zero and negative rule dimensions and
  non-running rule leaders; showbox/measurement forms.
- `11-boxes-leaders-math` — leaders in a math list (`\showlists` in math
  mode, an hbox mlist converted to an hlist, and leaders between math
  atoms), matching pdfTeX's stored leader glue.
- `11-boxes-leaders-adjust` — a `\vadjust` inside a leader hbox stays in
  the leader box (leader context is not an adjusted hbox), while a bare
  hbox in vertical mode transfers its adjustment material to the enclosing
  vlist; this pins the `box_context >= box_flag` rule.
- `11-boxes-leaders-zero-glue` — leader glue taken from an unassigned glue
  register (`zero_glue`) prints no short-display space in an underfull
  diagnostic, while an explicit `\hskip 0pt` leader does; this pins the
  shared-zero pointer identity used by §173.
- `11-boxes-leaders-missing-glue` — a closing brace directly after the
  leader box/rule is reinserted by `back_error`, the leader box is flushed
  and the enclosing hbox/vbox still packages; bounded recovery at the box
  boundary.

Unit tests cover deep copy/flush ownership of the leader box, exact
subtype mapping, and a structural snapshot round-trip of a leader node and
an open leader `BoxContext`.  Full `cargo test -p lrs-vm -p lrs-kpse` is
green and `crates/lrs-vm/tests/trace/PASSING` has **301** entries (290
baseline + 11 leaders), with the format-reload test running every gated
trace twice.

## Remaining gaps

- Actual leader replication/drawing and rule running-dimension resolution
  belong to M3 shipout; `\shipout` remains undefined and no output counter
  is faked.
- `\unskip`/`\unkern`/`\unpenalty` are still unimplemented (separate
  `REMOVE_ITEM` gap), so removing a leader glue with `\unskip` is not
  oracle-gated here.
- Leaders inside output routines/inserts are stored and pack correctly,
  but rendered output cannot be compared until M3 exists.
- Font expansion/protrusion and microtype interaction with leaders remain
  M2b/M3/other-track work and are not touched by this slice.

## Sol-high identity review corrections

The completed review found three local canonical-zero marker defects.
Negating a glue value now clears shared_zero, and expression arithmetic
clears it at the e-TeX new_spec boundary; a bare glue expression still
preserves identity. Alignment nullification now uses canonical shared zero.
The combined live oracle covers negation, addition, multiplication, the bare
expression control and empty spanned alignment. Full VM/kpse/reload checks
pass, PASSING=302. The review found no other verified leaders construction,
packing, ownership or snapshot blocker. Rendering remains M3 work.
