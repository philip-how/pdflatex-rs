# Predeclaration: `flush_node_list` whole-slot clone removal (2026-11-15)

Written before the production source change and before any diagnostic or
timed run.  First actual UTC `2026-11-15T10:16Z`, Sunday.  Paid OpenCode Go /
DeepSeek guard `75b3d8e5-e3ff-45ee-bf56-ee5278c612be` verified
enabled/bound to manager `c5ec5f34-3310-45d2-a5f1-ab3c9e8e6a47` at
`2026-11-15T10:11Z`, next pause `2026-11-16T00:55:00Z`; that is the hard
stop.  Budget 65–95 min, hard cap 110 min.  No pricing bypass.

## Question

`NodeArena::flush_node_list` (`crates/lrs-vm/src/nodes.rs`) currently clones
the whole 112-byte `NodeSlot` on every visited node only to read `slot.link`
and the child `NodeId` fields before recursing, then drops the clone.  Can the
function snapshot `link` plus the child ids, end the arena borrow, recurse in
the exact existing order, flush the `Unset` span chain separately, and then
`free_node(cur)`, with no change to node identity, list/free order,
invalid/`None`/already-freed behaviour, payload ownership, diagnostics,
format/schema or public API?

This is a borrow-scope/ownership change.  It is not an arena, layout,
representation, schema, unsafe, dependency, public API, `get`/`link`,
`copy_node_list`, checkpoint, shipout or `.lfmt` change.

## Base and candidate

* Feature worktree `/home/philip/.t3/worktrees/latex-rs/t3-aff00d06-094733092068f8d4`,
  branch `t3/optimize-flush-node-list`, base `1e3827f5`; engine tree equals
  reviewed `6c293add`, production source equals `7ecb5bf6`, current native
  suite `585/0/66`, schema 33.
* Only `NodeArena::flush_node_list` changes.  Replace `.cloned()` with:
  `next = slot.link`; a fixed child-id array (maximum five: `Noad`
  nucleus/supscr/subscr/accent + `new_hlist`, four for `Choice`); end the
  borrow; recurse through exactly the old variant order; for `Unset` flush
  the child list then `flush_span_list(span_head)`; finally
  `p = next; free_node(cur)`.
* The existing `copy_node_list` `.cloned()` is the required §204 deep copy
  and is untouched.  `flush_span_list` is untouched.
* No original payload is moved, dropped or cloned early.  The original slot
  stays live until `free_node(cur)`, exactly as before.
* Source-order proof: [SOURCE-ORDER-PROOF.md](SOURCE-ORDER-PROOF.md), written
  before the edit.

## Gate 1 — untimed counter parity (first, before any timing)

Build two entirely temporary instrumented binaries from complete patches: one
on the frozen baseline source and one on the candidate source.  Both add the
same diagnostic module and the same hooks but keep their respective
`flush_node_list` body:

* flush call count, flush visits, per-variant visit counts, heap-payload
  visits, child-sequence digest/count, span-free count, free-order
  digest/count, and exact free-list push order digest;
* an actual `NodeSlot`/`Node` clone counter that is armed only while
  `flush_node_list` is on the stack (manual `Clone` for the temporary build,
  never production).  Logical visits are not clones: the candidate must still
  visit every node while making **zero** actual slot/node clones from flush.
* actual NodeSlot clone count expected to equal visits in the baseline
  (691,300 / 539,619 / 588,099 for long 55p / 2611.14493 / 2401.02010) and
  exactly 0 in the candidate.
* visits expected to stay 691,300 / 539,619 / 588,099; per-variant counts,
  child-walk digest/count, span-free count, free-order digest/count and
  call count must be identical between baseline and candidate.
* both instrumented runs must exit 0, have no `!` log line, produce the
  expected 55/10/27 pages, and have identical input/output file hashes
  (PDF/aux/log) for the same case.

If any counter gate misses, stop before focused tests/timing, revert any
production change, and report the negative evidence.  Instrumentation is
never timed.  The patches and module are saved; the source is restored and
the ordinary release rebuilt/verified before any timed campaign.

## Gate 2 — focused correctness (before timing)

All recursively owned variants: `HList`, `VList`, `Unset` child then span,
`Ins`, `Adjust`, `Ligature`, `Disc` pre then post, `Glue` leader, `Noad`
nucleus/supscr/subscr/accent then `new_hlist`, `Choice` display/text/
script/script_script.  `None`, an out-of-range id, an already-freed id, a
plain next-link chain, exact arena free/reuse order, and no leaks.  Tests
observe the source contract (freed ids, order, reuse, live count, output)
rather than mirroring the implementation.  Reuse existing grouping/showbox/
showlists/copy/unbox/leader/math/vsplit/margin-kern traces and fresh oracle
controls.  Affected snapshot/checkpoint state semantics must remain; no new
test overkill for a low-risk copy change.

Representative untimed PDFs must remain byte-identical to baseline, with
fresh pinned-pdfTeX strict gates for hello 1/1, long 55/55, gx 1/1,
2611.14493 10/10, 02010 27/27; text/fonts/CMaps, all 11 auxiliary suffixes by
key union, status probe and genuine two-pass gx exact.

## Gate 3 — primary matched campaign (strict, predeclared)

Frozen baseline ordinary release
`~/.cache/latex-rs-perf-assignment-scan-2026-11-15/bin/lrs-vm-candidate`
SHA-256 `013df976913737fd3a722fd2d20b27e151d59e8ce1b3d367f5be7ae7c1525d9a`
versus the new candidate ordinary release from the exact final source.
Retained format `a527f09a…` (no rebuild).  Existing reviewed fail-closed
runner: fresh process/directory, pinned CPU 3, warm cache, converged pass-3
auxiliaries, two discarded-but-retained warmups, n=7, alternating engine
order, all eight rows (startup, `\csname`, `\ifx`, hello, long, gx,
2611.14493, 02010).  All warmups, raw samples, duplicates and outliers are
retained.  Any timeout, nonzero exit, TeX `!` line, missing/wrong-page PDF,
competing build/engine process or load1>2 fails the campaign; no retry,
discard or threshold adjustment.

STRICT KEEP requires **all** of:

* LONG paired median <= 0.990;
* no real-paper row and no control row median > 1.015;
* peak RSS <= 1.10 x baseline;
* every correctness gate exact.

## Gate 4 — one independent replica

Only if the primary qualifies: one bounded replica on long plus the target
real-paper controls (2611.14493, 02010), same frozen baseline/candidate,
same runner, same thresholds; LONG paired median <= 0.990 again is mandatory,
and no target-control median > 1.015.  No replica if the primary fails.

If any primary or replica gate misses: revert production and test changes,
preserve all negative evidence, and do not change thresholds, try an
alternate optimization, or request Sol review.  A pass is a bounded
long/page-heavy result, not a universal speed claim; tiny real-point
estimates are not promoted.

## Kept-only final work

If kept, one final native `cargo test -j1 -p lrs-vm -p lrs-kpse`; expected
additions exact versus `585/0/66`; trace plus format-reload and affected
alias/checkpoint controls.  Freeze the ACTUAL lib unit test executable from
cargo JSON, run `--list`, and verify the expected new and existing test names
are non-zero before calling it a unit helper (a prior helper listed zero
tests).  No redundant unchanged suite on revert.  No full 108/reference
campaign, format build or checkpoint timing.

## Storage

Reuse the canonical target
`/var/tmp/hyperref-canonical-role-2026-11-15/target` after a no-writer check;
jobs 1, `CARGO_INCREMENTAL=0`, `TMPDIR=/var/tmp`; no duplicate target.
Check free space before the debug/full-suite build; hard stop before free
space < 1.3 GiB.  Net new retained <= 350 MiB.  Freeze the ordinary
candidate, debug CLI and ACTUAL lib test executables separately before any
target overwrite.  Remove only this experiment's own new unused build
intermediates after freezing helpers; no broad old cleanup.  Preserve all
source/history/evidence/frozen binaries/formats.  Corpus
106 full passes + accepted 14505/08149 limitations + font-six deferral
unchanged.

## Scope exclusions

No children/delegated review, no PR, no new worktree or main/sibling push,
no self-GO, no `get`/`link` accessor rewrite, no `copy_node_list` clone
removal, no hpack/hlist_out/vlist_out, no format/schema/checkpoint,
shipout-order, hpack or editor change.  Cycles/aliasing keep whatever the old
behaviour was; they are not silently fixed.  No universal speed claim.

## Post-review metric clarification (historical thresholds unchanged)

The control-row gate is the paired median; all ratio-of-medians readings also
pass in this experiment. Median RSS and campaign-peak RSS ratios both satisfy
the original 1.10 bound. This clarifies accounting without altering samples,
acceptance thresholds or the recorded operational storage deviation.
