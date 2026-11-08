# M2c math API (first reviewable slice)

Status: first coherent slice implemented and green after the seven Grok
review blockers and two high-effort Sol blockers were fixed.  It is now
merged with the reviewed M2b paragraph track in the integration candidate
branch `t3/integrate-math-paragraph-tracks`.  The combined tree passes
`cargo test -p lrs-vm -p lrs-kpse`; `tests/trace/PASSING` is **221** and
the format-reload harness replays every gated trace through the combined
schema-8 snapshot; the independent M2d alignment branch takes the next
free layout, schema 9.  Each math trace was also checked live with
`scripts/vm-diff.sh`.  The real format build (`scripts/vm-latex-fmt.sh
none`, release binary, no tracing) still executes `fontmath.ltx` past
line 189 and stops at line 410 `\mathaccent` undefined — the next
documented gap — so the math-class prerequisite is met by real semantics,
not placeholders.  Do not describe M2c as complete until every gap below
is closed and the full `13-*` math corpus is gated.  No format acceptance
is claimed.

This document is the hand-off contract for the math module
(`crates/lrs-vm/src/mathmode.rs`) and the math node variants in
`crates/lrs-vm/src/nodes.rs`.

## Review blocker fixes

The first candidate's seven verified edge bugs are fixed against
`tex.web` §680-767, §1120-1150 and §571, not against oracle output:

1. `make_ord` kern steps index `kern[256*(op_byte-128)+remainder]`
   (`LigKern::kern_index`), including the `op_byte=128/255` edges; the
   initial `skip_byte>128` program relocation is
   `256*op_byte+remainder` in `lig_kern` (`LigKern::restart_index`).
   cmr10 family 0 `$\fam0 VA$` now kerns -1.11113 (width 13.8889) and
   `$\fam0 f!$` kerns 0.77779 (width 6.61115).
2. `make_ord` marks the first noad `math_text_char` as soon as the
   adjacent same-family unscripted pair exists, before checking
   `char_tag=lig_tag`.  A font with `space<>0` (cmti10 family 4) thus
   suppresses the middle italic correction even without a lig/kern
   program: `$\fam4 BB$` is `B B kern1.0257` (width 15.1034), while a
   lone `B` keeps its kern.
3. The active-character escape sets `cur_cs:=active_base+cur_chr`
   before `x_token`/`back_input`, so `macro_call` expands the current
   active control sequence instead of an `IMPOSSIBLE` stale `cur_cs`.
   `{\catcode`\Q=13 \gdef Q{xy}}` plus `\mathcode`\Q="8000` and `$Q$`
   now expands to `x y` through both main dispatch and `scan_math`.
4. `math_char_num` sets `cur_chr:=cur_val` before `set_math_char`, so
   `\char` on an active math code expands that character:
   `$\char`\Q$`, `$\mathord{\char`\Q}$` and `$x^{\char`\Q}$` match.
5. `scan_math` implements the `char_num -> char_given -> reswitch` path
   without fetching a new token and then applies the same active-code
   check.  `$x^\char`\Q$` therefore puts only `x` in the superscript
   and leaves `y` in the surrounding mlist, as TeX does.
6. `main_control` dispatches `char_given` like `letter`/`other_char` in
   math and horizontal mode.  `\chardef\xx=65` then `$\xx$` gives
   `\teni A`; `\mathord\xx` and text `A\xx B` also match.  In the
   combined tree vertical-mode `char_given` starts a paragraph through
   M2b's `new_graf` and then runs the same character path.
7. `scan_dimen` applies `attach_sign` (and the optional space) after both
   `mu` and infinite (`fil`/`fill`) units, without double-negating the
   glue width that `scan_glue` handles itself.  Negative and positive
   `\mkern`/`\mskip` widths, `plus`/`minus`, and infinite orders match;
   `\mskip`/`\mkern` outside math now take the explicit
   missing-`$`/`insert_dollar_sign` path (offending token backed up,
   inserted `$` marked as inserted) instead of silently appending glue.
   In the combined tree the inserted shift starts a real paragraph in
   vertical mode and the rescan reaches the requested mu glue, so recovery
   continues instead of stopping at the old unsupported vertical path.

## Scope of this slice

Oracle-backed, end-to-end semantics for:

- `\mathord`, `\mathop`, `\mathbin`, `\mathrel`, `\mathopen`,
  `\mathclose`, `\mathpunct`, `\mathinner` (`tex.web` §1120-1130
  `math_comp`; §1150-1155 `set_math_char`).
- Math characters from `\mathcode` (`letter`, `other_char`, `char_given`,
  `\char`, `\mathchar`, `\mathchardef`, `\delimiter`'s math-code half),
  including TeX's class (0-7) and current-family (`\fam`) rules and the
  active-character escape.
- Explicit style nodes from `\displaystyle`, `\textstyle`, `\scriptstyle`,
  `\scriptscriptstyle`, and `\mathchoice`.
- Subscripts and superscripts (`sub_sup`, `make_scripts`), including the
  dummy-noad recovery and double-script diagnostics.
- Box atoms: a box completed in math mode becomes an `ord_noad` with a
  `sub_box` nucleus (§1120 `append_box` math branch).
- `\nonscript`, `\mskip`, `\mkern` mlist items.
- `mlist_to_hlist` §680-767: first and second passes for the noads above,
  `clean_box`, `make_ord` (math ligature/kern program), `make_op` and
  displayed limits, style/choice selection, math glue conversion, the
  `math_spacing` table, `bin_noad` context repair, and `rel`/`bin`
  penalties.
- Inline `$...$` finishing (`after_math`, `fin_mlist`, “finish math in
  text”), including `\mathsurround` and `mlist_penalties`.

## Deliberately not in this slice

These are undefined (not fake primitives) until implemented against the
oracle, and are the next concrete failures:

- Display math (`$$...$$`) scanning/finishing.  M2b now supplies
  `\noindent`/`new_graf` and `line_break`, but the display builder
  (`init_math`/`after_math` display branches, `eqno`, display skips and
  the page/output side) is not ported; `13-math-display` stays ungated.
- Fractions (`\over`, `\atop`, `\above`, `...withdelims`), radicals
  (`\radical`, `\sqrt`), delimiters (`\left`, `\right`, `\delimiter` as a
  delimiter field), accents (`\mathaccent`, `\accent` in math), over/under
  lines and `\vcenter`.  `mlist_to_hlist` raises an explicit “not
  implemented” error if such a noad is ever present; scanning primitives
  are simply not registered.
- `\eqno`/`\leqno` (display only).
- Exact `Missing $ inserted` recovery for math-only commands used outside
  math: the first observable steps are implemented (back up the offending
  token, insert a marked `$`), the combined paragraph builder handles the
  vertical-mode shift, and mu-command recovery continues through the
  requested glue.  The general wrong-mode group recovery (for example
  `$`/`}` nesting errors) is still simplified, so it is not claimed.
- External vertical-mode math paragraphs cannot be log-compared end to
  end yet because the page builder is M2e; the gated regressions use
  internal `\vbox` vertical mode, which exercises the same
  `start_paragraph_from_token`/`new_graf` dispatch.

## Verified next failures

- `scripts/vm-latex-fmt.sh none` (release, 8.1 s): first difference is
  `\set@mathaccent ... \mathaccent` at `fontmath.ltx:410`; `\mathaccent`
  is intentionally undefined until the accent noad and `make_math_accent`
  are ported.
- `13-math-fraction` first difference: `\over` is undefined (fractions are
  out of this slice; registration would be a fake until `math_fraction` and
  `make_fraction` exist).
- `13-math-display` first difference: the display builder branch reports
  `lrs-vm: unimplemented in this milestone: display math ($$...$$)
  builder`; the trace then shows an empty vbox instead of pdfTeX's
  `\abovedisplayshortskip`/shifted display line.

## Node representation

`Node::Noad(NoadNode)` mirrors TeX's noad (`noad_size=4`, plus the wider
fields for radicals/fractions/accents).  A field is `MathField`:

- `Empty` — TeX's `empty` math type.
- `MathChar { fam, character }` — `math_char`.
- `MathTextChar { fam, character }` — transient `math_text_char` used by
  `make_ord` to suppress italic correction in text fonts.
- `SubBox(NodeId)` — `sub_box`.
- `SubMlist(Option<NodeId>)` — `sub_mlist`; `None` is TeX's empty mlist,
  distinct from `Empty`.

`Node::Style { subtype }` and `Node::Choice { display, text, script,
script_script }` cover `style_node`/`choice_node`.  Style codes are TeX's
even values 0/2/4/6; cramped styles are +1.

`NoadNode::new_hlist` is `mlist_to_hlist`'s first-pass translation
(§680's `new_hlist`).  The semantic nest carries `math_target` (the field
a nested `{...}` math list must be assigned to, TeX's `saved(0)`) and
`incompleat_noad` (TeX's `aux` in math mode) so nesting and fractions can
be added without raw pointers.

All owners are typed `NodeId`s.  `flush_node_list`/`copy_node_list`
descend into noad fields and choice lists; `free_node` on a noad after
`mlist_to_hlist` has moved its fields does not recurse (TeX's
`free_node(q,noad_size)`).  Unit tests cover copy/flush ownership, the
math-code bit layout (class/family/char and `\fam`), the preloaded
spacing table, and second-pass `\relpenalty` insertion plus a leak check.

## Format schema

Adding serialized node variants and nest fields changes the snapshot
layout.  The math slice independently used schema **6** on top of the
schema-5 M1/packing tree, and the reviewed M2b paragraph slice used schema
**7**.  The combined candidate therefore uses schema **8**: the header
assertions and rejection test require 8, and schemas 5-7 are not
loadable.  `snapshot::tests::live_mathlists_and_paragraph_nests_survive_a_snapshot`
round-trips a live noad mlist, an incompleat fraction, `math_target`, and
an enclosing horizontal paragraph level.  Any future serialized-layout
change must pick a fresh schema number and update every header assertion.

## API

- `Vm::mlist_to_hlist(&mut self, mlist: Option<NodeId>, style: u8,
  penalties: bool) -> Option<NodeId>` — `tex.web` §680-767.  Consumes the
  mlist; returns the translated hlist.  `cur_style`, `cur_size` and
  `cur_mu` are locals of the call (no global mutable math state).
- `Vm::scan_math(&mut self, target: MathTarget)` — §1150
  `scan_math`; either writes a simple field or starts a `math_group` nest
  whose closing brace completes that field.
- `Vm::math_comp(&mut self)` and the other math handlers are registered
  from `mathmode::register`, additive to the central dispatcher.

## Combined dispatch (M2b + M2c)

The merged `main_control` keeps both owners' behaviour instead of letting
either side win a shared arm:

- `letter`/`other_char`/`char_given` run the paragraph ligature/kern
  machine in hmode, `math_character` in mmode, and start a paragraph in
  vmode.  `char_num` uses `main_loop_char_num` in hmode and `math_char_num`
  in mmode, preserving the `cur_chr:=cur_val` active-character rule.
- `hskip` starts a paragraph only in vmode; `vskip` finishes an hmode
  paragraph, appends glue in vmode, and inserts the missing `$` in mmode.
  `unhbox`/`unvbox`, `hrule`/`vrule` and `$` use the same mode split.
- `mkern`/`mskip` are math-only and use `insert_dollar_sign`'s recovery;
  in vmode that inserted shift now enters the M2b paragraph, so the mu
  command is rescanned and completes.
- `par_end` and `stop` in mmode insert the missing `$` before ending the
  formula; the paragraph builder's wrong-mode paths still report explicit
  errors instead of appending silently.
- `print_font_and_char` prints the character byte through
  `print_byte_public`, so ligature math characters show TeX's `^^K` form.

## Oracle tests

- `13-math-inline` — math ord characters, `\mathon`/`\mathoff`,
  `\showthe\textfont0`, `\showthe\mathcode`.
- `13-math-scripts` — sub/superscript boxes, math italic correction,
  `\mathchar` nucleus with scripts.
- `13-math-classes` — all eight class primitives, noad `\showlists`
  output, style nodes and `\mathchoice` selection, primitive meanings.
- `13-math-box` — a box completed in math mode becomes an `ord_noad` with
  a `sub_box` nucleus.
- `13-math-showlists` — `\showlists` of a live mlist with scripts and
  nested `\mathinner{\mathrel{...}}`; also checks the math `aux` display
  path (empty here).
- `13-math-limits` — `\mathop` centering, automatic display limits,
  explicit `\limits`, `\nolimits`, and `big_op_spacing`/`rebox`.
- `13-math-mu` — `\mskip`/`\mkern` conversion from mu to scaled points
  and `\nonscript` conditional glue in text vs script style.
- `13-math-tracingcommands` — `\tracingcommands=3` through math shift,
  math characters, `\mathbin`, scripts and the closing `$`.
- `13-math-ligatures` — `make_ord`'s cmmi ligature/kern program and the
  cmr10 `''` ligature, including the "change math_type only" restart.
- `13-math-kerns` — cmr10 family 0 `VA`/`f!` real kern-table steps,
  including the `256*(op_byte-128)+remainder` indexing that the first
  candidate got wrong.
- `13-math-italic-correction` — cmti10 family 4 lone `B` (normal italic
  kern) versus `BB` (suppressed middle italic correction), plus cmmi
  `AB`; exercises the `math_text_char` timing fix.
- `13-math-active-char` — letters blocked by catcode but active in their
  math code, through main dispatch, `\char`, `\mathord`, braced and
  unbraced superscripts, and the same paths reached through `\def`
  macro expansion.
- `13-math-chardef` — `\chardef\xx=65` in math, `\mathord\xx`, and the
  horizontal-mode text path.
- `13-math-mu-signs` — positive/negative `\mkern` and `\mskip` width,
  `plus`/`minus`, and `fil`/`fill` orders.
- `13-math-mu-outside` — `\mskip`/`\mkern` in horizontal mode take
  `insert_dollar_sign`'s missing-`$` path; the trace then closes the
  inserted math/box groups explicitly so the full log is oracle-checked.
- `13-math-vertical-entry` — `$...$` starts a paragraph in internal
  vertical mode (`\vbox`), both with an explicit `\par` and at a closing
  brace; `\showbox` sees the real math noad in the line box.
- `13-math-vertical-mu-recovery` — vertical `\mkern`/`\mskip` recover via
  one inserted `$`, start the paragraph, reach `REACHED-*` messages, and
  finish with a bounded box instead of retrying to the error cutoff.
- `13-math-partokencontext-vbox` — `\partokencontext` plus inline math in
  hboxes/vboxes (including nested boxes): `\everypar`, `\everyhbox`,
  `\everyvbox` and the configured paragraph token run exactly as pdfTeX;
  context 0 and an explicit `\par` do not insert the token.
- `13-math-display` and `13-math-fraction` remain ungated and are the
  named next failures: display needs the M2e page/output path for external
  vertical math and the display builder, and fractions need
  `\over`/`make_fraction`.

## High-effort re-review corrections

Sol verified the seven original fixes, then found two further blockers.
A failed make_ord font/glyph fetch now clears the actual nucleus, as
tex.web fetch does, so conversion does not diagnose the same missing
character again. The inherited font-character printer now uses TeX
byte-string printing for ligature codes. New missing-family/glyph and
ligature-display traces match live pdfTeX; PASSING=195 after those
corrections on the math-only tree. The interim fatal guard for unsupported
vertical math entry is gone: the combined tree uses M2b's
`start_paragraph_from_token`/`new_graf`, and the new vertical
math/mkern/mskip traces match live pdfTeX with bounded continuation. This
is still not full math acceptance.
