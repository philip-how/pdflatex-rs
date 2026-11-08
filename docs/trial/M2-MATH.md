# M2c math API (first reviewable slice)

Status: first coherent slice implemented and green.  `cargo test -p lrs-vm
-p lrs-kpse` passes; `tests/trace/PASSING` is **187** (177 merged baseline,
9 gated math traces, and the nullfont box regression fixed here).  The real
format build (`scripts/vm-latex-fmt.sh none`, release binary, no tracing)
now executes `fontmath.ltx` past line 189 and stops at line 410
`\mathaccent` undefined — the next documented gap — so the math-class
prerequisite is met by real semantics, not placeholders.  Do not describe
M2c as complete until every gap below is closed and the full `13-*` math
corpus is gated.

This document is the hand-off contract for the math module
(`crates/lrs-vm/src/mathmode.rs`) and the math node variants in
`crates/lrs-vm/src/nodes.rs`.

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

- Display math (`$$...$$`) finishing.  It needs M2b's paragraph builder
  (`\noindent`/`new_graf`, `line_break`) for the general case; the
  `13-math-display` trace stays ungated until then.
- Fractions (`\over`, `\atop`, `\above`, `...withdelims`), radicals
  (`\radical`, `\sqrt`), delimiters (`\left`, `\right`, `\delimiter` as a
  delimiter field), accents (`\mathaccent`, `\accent` in math), over/under
  lines and `\vcenter`.  `mlist_to_hlist` raises an explicit “not
  implemented” error if such a noad is ever present; scanning primitives
  are simply not registered.
- `\eqno`/`\leqno` (display only).
- Exact `Missing $ inserted` recovery for math-only commands used outside
  math and for `$` in vertical mode: the pre-existing simplified error path
  is still used (the vertical-mode case now reports an explicit unsupported
  error instead of looping).  Proper `insert_dollar_sign`/`off_save`
  recovery is a diagnostics task, not claimed here.

## Verified next failures

- `scripts/vm-latex-fmt.sh none` (release, 8.1 s): first difference is
  `\set@mathaccent ... \mathaccent` at `fontmath.ltx:410`; `\mathaccent`
  is intentionally undefined until the accent noad and `make_math_accent`
  are ported.
- `13-math-fraction` first difference: `\over` is undefined (fractions are
  out of this slice; registration would be a fake until `math_fraction` and
  `make_fraction` exist).
- `13-math-display` first difference: `\noindent` is undefined (M2b's
  `new_graf`); every remaining display-math step is also gated on M2b's
  paragraph/line-breaking interface.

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
layout.  The merged M1/diagnostics tree uses schema **5**; this branch
therefore bumps to **6** and the expected-header test asserts 6.  Any
future independent serialized-layout change must pick a fresh schema
number and update all header assertions; schema-5 `.lfmt` files are not
compatible with this branch.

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
- `13-math-display` and `13-math-fraction` remain ungated and are the
  named next failures: display needs M2b's `\noindent`/`new_graf` (the
  current first difference is `\noindent` undefined, then display
  finishing), and fractions need `\over`/`make_fraction`.
