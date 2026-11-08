# M2c math API (accents, fractions, delimiters, display)

Status: the accent/fraction/delimiter/display slice is implemented on
`t3/math-accent-noads`, merged with the reviewed alignment schema-9 base
(`origin/tex-engine-trial` at `6fefdf2`).  The follow-up
`t3/text-accent-language-math-indent` slice adds text `\accent`,
`\setlanguage` and the math `\indent` noad on top of the reviewed math
merge `a5b8fb0`.  The combined tree passes `cargo test -p lrs-vm -p
lrs-kpse`; `tests/trace/PASSING` has **264** entries (the 258 reviewed
baseline plus six text/setlanguage/math-indent traces).  Every
`13-math-*` trace is now gated and was checked live with
`scripts/vm-diff.sh` against pdfTeX 3.141592653-2.6-1.40.29.

The M1 format build no longer stops at `fontmath.ltx:410`: the real
`scripts/vm-latex-fmt.sh none` run (release, 8-10 s) executes
`\mathaccent` definitions and proceeds to `\newmarks`/`\marks` in
`latex.ltx` (`\NewMarkClass`, first normalized difference at line 934,
engine exit status 1).  Marks are the next M1 blocker, not math.  No
format acceptance, dump/reload acceptance, or article parity is claimed.

This document is the hand-off contract for the math module
(`crates/lrs-vm/src/mathmode.rs`), the math node fields in
`crates/lrs-vm/src/nodes.rs`, and the display/paragraph hooks.

## Scope of this slice

Oracle-backed, end-to-end semantics for:

- **Math accents** (`tex.web` §1120 `math_ac`, §680 `make_math_accent`):
  `\mathaccent` scanning (15-bit math code, `\fam` var-code rule), the
  accent noad, `fetch` of the accent and nucleus, the `skew_char` kern
  lookup in the nucleus font's lig/kern program (including program
  relocation), the `list_tag` chain to a larger accent that fits the
  accentee width, cramped `clean_box` of the nucleus, `x_height`/`delta`,
  moving sub/superscripts into the accentee box, `char_box`, zero accent
  width, negative kern overlap, final vpack, and the height repair.
  `\mathaccent` outside math takes the missing-`$` recovery; the primitive
  is defined with its real meaning.  `\accent` in horizontal mode is now
  the M2b text construction; in math mode it routes here and takes the
  `\mathaccent` complaint.
- **Fractions** (`tex.web` §1155, §1173 `math_fraction`/`fin_mlist`,
  §680 `make_fraction`): `\over`, `\atop`, `\above`, and
  `\overwithdelims`/`\atopwithdelims`/`\abovewithdelims`; numerator capture,
  incompleat-noad denominator completion, the ambiguity diagnostic,
  delimiters scanned before the thickness, `default_code` thickness,
  equal-width numerator/denominator boxes and `rebox`, `num_style` /
  `denom_style`, display/non-display shift parameters, no-line and
  rule-line clearance adjustment, the fraction vlist and rule, and TFM
  delimiters sized from `mathsy` delimiters (`delim1`/`delim2`, font
  parameters 20/21).
- **Radicals** (`\radical`, §680 `make_radical`): explicit 27-bit delimiter
  code, cramped nucleus, display/other clearance, `var_delimiter`, shift,
  `overbar`, and the final hpack.
- **Delimiters and `\left`/`\right`** (§1173 `math_left_right`,
  §680 `make_left_right`, `var_delimiter`): `\delimiter` as a delimiter
  field, character delimiters through `\delcode`, the `left_noad` /
  `right_noad` group via `math_left_group`, missing/extra `\right`
  recovery (including the two-token `\right.` insertion and frozen
  `\right` meaning), first-pass max-height/depth sizing, TFM small/large
  family fallback, `list_tag` chains, and extensible-character assembly
  from `exten` recipes (top/middle/bottom/repeat, repeat count, width and
  depth).
- **Over/under lines and `\vcenter`** (§680 `make_over`, `make_under`,
  `make_vcenter`): `\overline`, `\underline`, the `overbar`/`fraction_rule`
  construction, and the `vcenter_group` scanner/packaging path with
  `\everyvbox`, `\boxmaxdepth`/spec handling and axis centering.
- **Display math** (§1137 `init_math`, §1173 `after_math`): `$$...$$`
  from external horizontal mode; the interrupted paragraph's `line_break`;
  `predisplaysize` from the final line's natural visible width (including
  glue stretch/shrink and leaders); `\displaywidth`/`\displayindent` from
  `\parshape`, `\hangindent`/`\hangafter`, and `\hsize`; `\everydisplay`;
  display-width squeezing, equation-number boxing with `dlist` subtype,
  `\eqno`/`\leqno` (including the second formula completion), short/long
  display skips, displacement/reboxing of a combined equation number,
  separate-line equation numbers, `\predisplaypenalty`/`\postdisplaypenalty`,
  and `resume_after_display` (paragraph language/hyphen-min state, optional
  space).
- **Math groups and recovery**: a bare `{` in math now builds TeX's Ord
  wrapper and subformula (formerly a simple group); the single-Ord
  simplification and the "single accent noad replaces the wrapper" rule
  are ported; missing `\right` at a group close inserts `\right.`.

## Follow-up text slice

This was formerly the two text/indent gaps of the math slice:

- Text accents are implemented in the M2b module: `\accent` in horizontal
  mode builds TeX's two `acc_kern` kerns, height repair and grouped-font
  semantics (`make_accent`).  In math mode `\accent` is live and takes the
  same `\mathaccent` complaint path as before.  The text-accent oracle
  coverage lives in `M2B-PARAGRAPHS.md`.
- `\indent` inside math now appends the exact `ord_noad` with a `sub_box`
  nucleus (see `indent_in_hmode`); inline, script, subformula, fraction
  and display forms are oracle-gated in `13-math-indent`.

## Deliberately not in this slice

- Page building for a top-level display (`if nest_ptr=1 then build_page`,
  page/contribution split) is M2e.  The gated display traces use an
  enclosing `\vbox`, which exercises the same `line_break`,
  `predisplaysize`, display packaging and `resume_after_display` code.
- General wrong-mode group recovery, `\vadjust`, marks, inserts,
  alignments inside displays, and `\end` inside math remain outside this
  slice.  `\eqno` in non-math modes takes the forbidden-case diagnostic,
  not missing-`$` insertion. The vcenter closing path now uses the same
  paragraph-token hook as vbox/vtop, including context 0 and explicit par.
- pdfTeX font expansion/protrusion in `hpack`/`line_break` belongs to
  M2b.
- `\eqno`/`\leqno` directions use a nested transient `Vm` stack, like
  `disc_stack`; it is not serialized.  A format/checkpoint taken in the
  middle of an equation number would lose it; snapshots are still
  structural, not mid-formula execution continuation.  No serialized
  layout changed in the math slice. The later text slice requires format
  version 10 to reject obsolete saved extension meanings; M2e reserves 11.
- Diagnostic approximation: `GlueSpec` is held by value, so
  `short_display` approximates TeX's `zero_glue` pointer identity (a
  parameter glue with all-zero values prints no space; math-spacing glue
  always prints a space).  An explicitly assigned all-zero parameter is
  not distinguished from the untouched default.  Every gated diagnostic
  trace matches, including INITEX nullfont paragraphs.

## Math construction procedures

- `make_math_accent` — accent fetch, skew kern, larger accent, cramped
  nucleus, script transfer, vpack with `-delta` overlap and height fix.
- `make_fraction` — numerator/denominator styles, rebox, shifts/clearance,
  rule vlist, delimiter boxes from `mathsy(20/21)`.
- `make_radical` — clearance, `var_delimiter`, shift, `overbar`.
- `make_over`/`make_under` — `overbar` and the rule-under construction.
- `make_vcenter` — axis-centering of the packed vlist in place.
- `make_left_right` — first-pass max height/depth, delimiter factor and
  shortfall, `var_delimiter`, returns `open_noad`/`close_noad`.
- `var_delimiter` — small/large family variants, list chains, `exten`
  recipes; returns a zero-width-rooted, axis-shifted box.
- Display helpers — `begin_display_math`, `pre_display_size`,
  `display_line_shape`, `check_another_dollar`,
  `finish_displayed_math`, `resume_after_display`.

The first pass now treats fraction/op-limits construction as
`check_dimensions` cases and radical/over/under/accent/vcenter as
fall-through conversion cases, matching §680's control flow (scripts on
those noads are retained).

## Node representation and ownership

The noad already carried `accent`, `thickness`, `left_delimiter` and
`right_delimiter`; this slice fills them.  No serialized field or enum
variant was added.  `BoxNode::subtype` uses pdfTeX's `dlist` (2) to mark
display/formula boxes for `\showbox`'s `, display`; the serialized layout
is unchanged.  All fields remain typed `NodeId` owners;
`copy_node_list`/`flush_node_list` already descend into noad fields,
choice lists and translated hlists.  The accent wrapper replacement frees
the discarded Ord wrapper, and failed accent fetches clear the accent
field without leaking the nucleus.

`fin_mlist` now completes an incompleat fraction with the denominator
list; when a `right_noad` is supplied it performs §1173's left-noad splice
(`left -> fraction -> right`) and returns the left noad.  Delimiter
scanners put all four family/char fields into `Delimiter`.

## API

- `Vm::mlist_to_hlist(mlist, style, penalties)` — §680 first/second pass,
  now including accents, fractions, radicals, over/under, vcenter,
  left/right and TFM delimiters.  `max_h`/`max_d` are passed to the second
  pass for `make_left_right`.
- `Vm::scan_math` / `math_comp` / `sub_sup` / `set_math_char` —
  unchanged scanner contract plus active-character handling.
- `Vm::math_ac`, `math_fraction`, `math_radical`, `math_left_right`,
  `math_left_brace`, `scan_delimiter`, `eq_no`, `vcenter`,
  `finish_vcenter`, `finish_math_group`, `fin_mlist` — scanner/group API.
- `Vm::line_break` now returns the final line box (`just_box`) so the
  display builder can compute `predisplaysize`; normal paragraph callers
  ignore the returned handle.
- `mathmode::register` registers `\mathaccent`, `\overline`,
  `\underline`, `\over`, `\atop`, `\above`, the three `withdelims`
  variants, `\radical`, `\left`, `\right`, `\vcenter`, `\eqno` and
  `\leqno`, and freezes `\right`'s recovery meaning.

## Oracle tests (all live-checked with `scripts/vm-diff.sh`)

- `13-math-accent` — basic accents, scripts, braced nucleus, accent
  replacement.
- `13-math-accent-edge` — larger-accent/width cases, skewchar kern with
  cmmi10, nested accents, missing accent glyph, box nucleus.
- `13-math-accent-larger` — cmex `list_tag` chains, `\fam` rules, missing
  character in an existing family, `\mathchoice`/scripted nuclei.
- `13-math-braces` — bare braces in math at top level and in scripts,
  single-Ord simplification, box nucleus.
- `13-math-fraction`, `13-math-fraction-delims`,
  `13-math-fraction-nested` — plain/atop/above, all `withdelims` forms,
  display/script styles, nested fractions, `\left` around fractions,
  real `\delcode` delimiter sizing.
- `13-math-fraction-errors` — ambiguous `\over`, invalid/missing
  delimiters, missing `\right`, math-only primitives outside math.
- `13-math-radical-lines` — radicals (small/large/extensible), clearance,
  `\overline`/`\underline` with scripts, `\vcenter` with spec and scripts.
- `13-math-delimiters` — `\left`/`\right`, `\delimiter`, TFM extensible
  recipes up to 100 pt, script-style sizing.
- `13-math-display` — the original block display trace.
- `13-math-display-blocks` — text + display, eqno/leqno widths, squeeze,
  parshape display width/indent.
- `13-math-display-details` — `predisplaysize`/display width/indent values,
  `\everydisplay`, empty displays, fraction displays, `\hbox{$$...$$}`.
- `13-math-display-edge` — separate-line equation numbers, glue-start
  displays, `\left` around a fraction with `\eqno`, empty numerator/
  denominator errors.
- `13-math-display-vertical-entry` — `$$` starting from internal vertical
  mode with/without `\parindent`, text after the display.
- `13-math-display-danger` — insufficient math symbol fonts in inline and
  display formulas, including `\eqno`.
- `13-math-display-dollar-errors` — missing second `$`, trailing text
  after `$$`, and `\eqno` without its closing `$$`.
- `13-math-eqno-errors` — `\eqno` in horizontal and nested internal math
  modes.
- `13-math-eqno-fraction` — unbraced fractions and radicals with
  `\eqno`/`\leqno`, including an equation number that is itself a formula.
- `13-math-showlists-constructs` — live `\showlists` of accent, radical,
  vcenter, overline, an incompleat fraction numerator and a
  `\left...\right` fraction.

`scripts/vm-diff.sh` passes for every one.  The format-reload harness runs
every gated trace through the current combined format snapshot; the new math
traces preserve it because no serialized layout changed.

## Verified next failures

- `scripts/vm-latex-fmt.sh none` (release): first normalized difference at
  line 934, `\newmarks` undefined at `latex.ltx:22349`
  (`\NewMarkClass {2e-right}`); pdfTeX logs `\marks1`/`\marks2`/`\marks3`
  in the oracle from line 935.  Engine exit status 1.  This is the e-TeX
  mark-class primitive group (M2e owns marks/inserts), not a math failure.
- A top-level display outside any box would additionally need M2e's page
  builder (`build_page` at `nest_ptr=1`); gated display traces stay inside
  `\vbox` for that reason.
- Text `\accent` is now defined; the format build's next blocker remains
  the M2e mark-class primitive group, not math.

## Sol-high review corrections

Sol completed the bounded construction/display review and found two
blockers. Equation-number directions are now stacked, preserving the outer
leqno/eqno choice across nested displays. Vcenter closure now defers through
the paragraph-token hook instead of bypassing a redefined par. New oracle
traces cover both nested direction combinations, vcenter contexts 1 and 0,
and explicit paragraph completion. The regressions match live pdfTeX;
PASSING=258. The stack remains transient: ordinary dump rejects the open
math groups, and structural snapshots do not promise mid-formula execution
continuation. No serialized layout change was introduced.
