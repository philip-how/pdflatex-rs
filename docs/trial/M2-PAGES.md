# M2e page builder and output routines (first slice)

Status: the first reviewable page-builder/output-routine slice is implemented
on `t3/dbbf88eb`, based on the reviewed schema-9 tree at `f196519` (alignment
aux-state merge `90fdc43`), merged with the reviewed math constructions
(`a5b8fb0`/`main 1b4d304`) and the reviewed text/accent/language slice
(`47f80eb`/`main dd6597e`).  Twenty-one live pdfTeX 3.141592653-2.6-1.40.29
traces (`scripts/vm-diff.sh`, exact normalizer) cover pages, contributions,
inserts, TeX82 marks, e-TeX mark classes, `\vadjust`, output reentrancy and
error cleanup.  This is **not** a claim that M2e or M2 is complete; the gaps
are listed below.

## API

New module `crates/lrs-vm/src/page.rs`:

- `Vm::build_page()` — `tex.web` §980: moves contribution nodes onto the
  current page, tracks `page_so_far`, `\lastskip`/`\lastpenalty`/`\lastkern`,
  insertion-class scaling, legal breakpoints and page badness.  A break calls
  `fire_up`; a user `\output` routine suspends `build_page` until its closing
  brace.
- `Vm::fire_up(c)` (private) — §1028: sets `\outputpenalty`, updates
  `\topmark`/`\firstmark`/`\botmark`, packs the page into box 255 at
  `best_size` with `\boxmaxdepth`/page max depth, appends insertion material
  to the relevant box registers, carries split/held-over insertions, and
  either starts the user's output routine or the default output routine.
- `Vm::resume_after_output()` — §1028: the `output_group` close.  Detects an
  unbalanced output routine, ends the output list, unsaves the group, clears
  `output_active`/`\insertpenalties`, checks that box 255 was emptied, folds
  the output vlist and held-over insertions back before the contribution
  list, pops the output nest and resumes `build_page()`.
- `Vm::make_mark()`, `Vm::begin_insert_or_adjust()`,
  `Vm::finish_insert_or_adjust()` — §1057.  `\vadjust` is the insertion
  number-255 case.  `\marks<n>` scans an e-TeX mark class 0..=32767 and
  stores it on the `Node::Mark`; `\marks0` is `\mark`.
- `Vm::expand_top_bot_mark()` — §366 `\topmark`, `\firstmark`, `\botmark`,
  `\splitfirstmark`, `\splitbotmark` (token type `mark_text`) and their
  e-TeX plural forms `\topmarks<n>`...`\splitbotmarks<n>`.  Class zero
  uses the five original fields; other classes live in `mark_classes`.
- `Vm::page_dimension()` / `Vm::assign_set_page_dimen()` — §1208/§980 for
  `\pagegoal`, `\pagetotal`, `\pagestretch`, `\pagefilstretch`,
  `\pagefillstretch`, `\pagefilllstretch`, `\pageshrink`, `\pagedepth`.
  Reads follow TeX: an empty page outside an output routine reports
  `max_dimen` for `\pagegoal` and zero otherwise.
- `Vm::show_page_status()` — §314 `\showlists` current page, totals, goal
  and insertion classes.  It is called at semantic level 0, before
  `### recent contributions:`, exactly as `show_activities` does.
- `Vm::its_all_over()` — §1039.  `\end`/`\dump` only finish when the page
  and contribution list are empty and the last output was not a dead cycle;
  otherwise TeX's empty box + `\vfill` + forced penalty is contributed.

`PageInsClass` is the typed replacement for TeX's four-word page-insertion
nodes: `subtype`, `split_up`, `height`, `last_ins_ptr`, `best_ins_ptr`,
`broken_ptr`, `broken_ins`.  The vector is kept sorted by `subtype`; there is
no sentinel node.

`State` gains `page_ins`, `hold_head`/`hold_tail`, `top_mark`/`first_mark`/
`bot_mark`, `mark_classes` (a `BTreeMap<u16, MarkClass>` for non-zero e-TeX
classes) and `insert_stack`.  The old unused `contrib_head`/`contrib_tail`
skeleton fields are gone: at `nest[0]` (or `cur_list` when no level is saved)
the vertical list *is* TeX's contribution list, which keeps `\lastbox` and
`\showlists` page/contribution semantics honest.

`MarkClass` holds the five current token lists of one class.  `Node::Mark`
carries `class` and `tokens`; all mark-class actions mirror eTeX's
`do_marks`: `fire_up_init` promotes a non-empty `bot` to `top` and drops
empty lists, `fire_up_done` fills `first` from `top`, `vsplit_init` discards
per-class split marks, and mark nodes update the matching class.  Classes
whose `bot` and `split_bot` are both null are dropped, as eTeX frees empty
mark-class nodes.

## Ownership and lifetime

- Page and contribution nodes are ordinary `NodeId`s reachable from
  `page_head`/`page_tail`, the outermost `SemanticNest`, held-over insertion
  nodes, `page_ins.*_ptr`, `best_page_break`, `hold_head`/`hold_tail`, or the
  output routine's temporary `cur_list`.  Moving a node between those roots
  is a link operation, never a copy.
- `hpack`/`vpack` consume their input.  `fire_up` moves insert-node content
  into box register `n` by linking; the insertion node itself is then either
  freed or held over.  `page_ins` never owns lists.
- Split insertions keep the pruned remainder in the `Ins` node's `list`; the
  part actually inserted is appended to the box register.  `prune_page_top`
  now takes the insertion's saved `\splittopskip` (`split_top`) so `fire_up`,
  `\vsplit` and `\insert` use the right glue.
- `Mark` nodes and the five mark arrays are `TokenList` `Rc` handles.  The
  snapshot interns by `Rc` address, so `\topmark`/`\firstmark`/`\botmark`
  aliases remain aliases after dump/load; no address is serialized.
- `\output` token lists are stored enclosed in braces (`tex.web` §1221), so
  `fire_up` can start the routine with `scan_left_brace`.  The live output
  list lives on the input stack and is covered by the normal snapshot.

## Implemented semantics

- Current page vs. contribution list, `page_contents` empty/inserts-only/
  box-there, frozen `\vsize`/`\maxdepth`, `\topskip` adjustment (reduced by
  the first box/rule height), depth clamping, discardable leading glue/kern/
  penalties, legal breakpoints (`precedes_break`, glue after kern), forced
  penalties, infinite-glue-shrink repair on the page, page badness/cost,
  `\tracingpages` goal and break lines (`#` champion marker).
- `\output`, `\outputpenalty`, box 255 emptiness checks before and after
  output, default-output detection, output-vlist/held-over-insertion
  folding, dead-cycle accounting (`\deadcycles`) and output error cleanup.
- Insertion classes: `\count`/`\dimen`/`\skip` accounting, scaling by
  `count/1000`, class height accumulation, overflow splitting through
  `vert_break`, `\floatingpenalty`, held-over remainder nodes,
  `\insertpenalties`, `\holdinginserts` (leave insertion nodes in box 255).
- Marks: `\mark` in all modes, transfer out of hboxes/paragraph lines via
  the existing adjustment list, mark ordering at a page break, and all five
  mark token lists; `\vsplit` split marks were already present.  e-TeX
  `\marks<n>` and the plural query primitives maintain independent state
  for every 0..=32767 class, including empty-mark release, chardef class
  operands and split marks.  This makes the LaTeX `\ifx\marks\@undefined`
  guard take its real e-TeX branch; `\newmarks` is then the kernel's own
  allocation macro, not an engine stub.
- `\vadjust`: real insertion group with vertical packaging, adjustment-list
  transfer from line boxes and `fire_up`-independent vertical append.
- `\showlists` current page, totals/goal and insertion classes, including
  the `(\output routine)` semantic-level suffix.

## Default shipout / PDF boundary

The PDF/DVI writer is the separate M3 backend.  This slice does **not**
implement a fake empty `\shipout`: the `\shipout` primitive is still
undefined and `default_output` reports "the default output routine needs the
PDF backend" and flushes box 255 rather than pretending.  Every gated page
trace defines a genuine `\output` routine that inspects `\showbox255` and
clears box 255 with `\setbox n=\box255`.  Because a real `\shipout` would
also reset `\deadcycles`, those test routines assign `\global\deadcycles=0`
explicitly; that is documented in each trace and does not hide page-builder
behavior.

`15-page-tracingoutput` remains ungated: `\tracingoutput`'s "Completed box
being shipped out" diagnostic belongs to `ship_out` and therefore to M3.
The page box itself is now covered by `\showbox255` in the other traces.

## Snapshot and schema

The page slice serializes page/contribution state, page insertion classes,
held-over insertions, the class-zero and e-TeX class mark token lists and
the insert stack.  It used **schema 12**: main schema 10 carries the
corrected immediate-extension meanings (old schema-9 alias entries would
misdispatch) and this branch adds the page/mark state.  Schema 11 was the
standalone page layout written before that semantic change, so it is
rejected too.  The later leaders slice adds the transient
`BoxContext::Leader` variant and the `GlueSpec.shared_zero` marker and
takes **schema 13** (`M2-LEADERS.md`); `schema 12` remains the page layout
and `dump::VERSION` is 13 on the combined tree.  As in tex.web `final_cleanup`,
`store_fmt_file` discards the current marks and e-TeX class tree before
the snapshot.
`snapshot::tests::live_page_state_and_mark_aliases_survive_a_snapshot`
round-trips a live page, insertion class, held insertion, insert stack and
aliased marks.  As with earlier tracks, this establishes structural
restoration, not mid-output-execution continuation.  TeX itself cannot dump
inside the open output group; `store_fmt_file` keeps its group restriction
and `\dump` reaches `final_cleanup` only after `its_all_over`.

## Oracle coverage

All expected logs are generated live with `pdftex -ini -etex` and normalized
by `scripts/vm-normalize.py`:

- `15-page-output-box` — two forced pages, marks, topskip, filler glue.
- `15-page-marks` — adapted from the existing ungated trace: per-page
  `\botmark` messages plus box dumps, no fake shipout.
- `15-page-tracingpages` — adapted existing trace: `\tracingpages`, page
  dimensions, `[OUTPUT]` box dump, no fake shipout.
- `15-page-contrib-split` — a later forced penalty breaks at an earlier
  champion (glue before the overfull box), remainder stays on the
  contribution list; marks across three pages.
- `15-page-topskip-depth` — leading glue/kern/penalty discarded, `\topskip`
  reduction, `\maxdepth`, rule, and `\vss` infinite-shrink repair.
- `15-page-inserts` — insertion class box assembly, count/skip/dimen
  accounting, `\insertpenalties`, insertion box shown in output.
- `15-page-inserts-split` — insertion overflow split through `vert_break`,
  remainder carried to the next page, `\tracingpages` `% split` line.
- `15-page-inserts-scale` — `\count<n>` scaling (500), `\dimen<n>` limit
  and `\skip<n>` correction plus stretch/shrink in the page goal.
- `15-page-holdinginserts` — `\holdinginserts>0` leaves insertion nodes in
  box 255 and skips box assembly.
- `15-page-vsplit-marks` — `\splitfirstmark`/`\splitbotmark` and the
  remainder of `\vsplit`.
- `15-page-output-reentrant` — output routine builds a vlist, `\deadcycles`
  reset, the vlist re-enters the page builder on resume.
- `15-page-output-cleanup` — stale box 255 before output and an output
  routine that fails to clear box 255; both TeX diagnostics and box dumps.
- `15-page-output-toks` — `\output=\toks0` with the mandatory enclosing
  braces, exercising token-list sharing and output execution.
- `15-page-showlists` — `\showlists` current page/recent contributions.
- `15-page-showlists-output` — `\showlists` inside an output routine.
- `15-page-vadjust` — `\vadjust` plus class-0 and class-1 marks transferred
  out of paragraph lines, inside a vbox.
- `15-page-mark-classes` — e-TeX `\marks<n>` across page breaks, empty mark
  release, plural class-zero synonyms and all five per-class queries.
- `15-page-vsplit-mark-classes` — per-class `\splitfirstmarks`/
  `\splitbotmarks`, chardef class operands and the split remainder.
- `15-page-mark-scanning` — `\marks` display with class numbers and
  out-of-range class scanning errors (0..32767), no page involved.
- `15-page-display` — paragraphs interrupted by display math, with the
  `init_math`/`resume_after_display` page-builder hooks.
- `15-page-alignment` — a top-level `\halign` followed by a page break,
  exercising the `fin_align` page-builder hook.

`cargo test -p lrs-vm -p lrs-kpse` is green and
`crates/lrs-vm/tests/trace/PASSING` has **286** entries (265 baseline after
the reviewed math and text merges plus 21 page/mark traces).  The format-reload test
runs each gated trace twice.

### Real-format probe (non-gating)

With temporary no-op `glyphtounicode.tex`/`glyphtounicode-cmex.tex` inputs
(the `\pdfglyphtounicode` primitive is the separate M3 PDF font-mapping
gap), `scripts/vm-latex-fmt.sh none` builds the real `pdflatex.ini` format
on this branch: it reaches `Beginning to dump`, writes a 10.9 MB `.lfmt`,
and the normalized log matches pdfTeX through `latex.ltx` 22348-22350,
including `\c__mark_class_2e-left_mark=\marks1`,
`\c__mark_class_2e-right_mark=\marks2` and
`\c__mark_class_2e-right-nonempty_mark=\marks3`.  The first difference is
the known missing dump memory-statistics block.  This proves the LaTeX
`\ifx\marks\@undefined` guard takes the e-TeX branch and `\NewMarkClass`
allocates real mark classes through our primitives rather than a workaround.
It is not M1 acceptance: the glyph stubs, dump statistics, everyjob/banner
output and the PDF back end remain outside this slice.  The current
unstubbed probe stops earlier at the unrelated missing `\pdfglyphtounicode`
primitive.

## Remaining gaps (not claimed)

- M3 PDF/DVI shipout, `\shipout`/`\tracingoutput`, page counters `[n]` and
  `Output written on ...`; the default output routine is an honest error
  until then.
- Leading insertions, `\insert` in display-math/`\vadjust` in the remaining
  `\partokencontext` sites, `\vadjust` pre/post adjustment lists, and exact
  recovery for arbitrary malformed output routines are not claimed.
- `\output` in a group, `\output` assigned inside an output routine
  (reentrancy semantics beyond the tested vlist case), and `\holdinginserts`
  restoration inside user output are not oracle-gated.  An output token
  register assigned **without** the braces TeX requires reaches the
  missing-brace path; pdfTeX's exact unbalanced-output recovery there is not
  matched (the braced form is gated).
- Insertion split display counts and mark-class interactions with real
  LaTeX columns/floats need more coverage. Insertion numbers use the pinned
  engine's eight-bit scanner, so numbers beyond 255 are not a missing feature.
  The real kernel allocates its mark classes before the format run stops
  at the unrelated missing pdfglyphtounicode primitive (M3).
- `\leaders`/`\cleaders`/`\xleaders` node construction, packing and display
  are implemented in the leaders slice (schema 13, see `M2-LEADERS.md`);
  their replication and the `\shipout` leaders share the same M3 gap.
- Display math/alignment page breaking around `\output` is only exercised
  for ordinary boxes, not display math.

## Sol-high review corrections

Sol completed the scoped page/output/marks review. Two verified defects
are corrected: insertion/adjustment and output closure now defer through
the paragraph-token hook at context >=2; scaled insertion split tracing
prints the unscaled vert_break height while page accounting still uses the
scaled contribution. Three exact live-oracle repros and a context-threshold
regression pass. PASSING=290 after these additions. The review also verified
grouped/reassigned output, aftergroup, nested/interleaved insertions,
holding-inserts restoration and cross-page/vsplit marks; no additional
ownership or snapshot blocker was found. This is not M3 or M1 acceptance.
