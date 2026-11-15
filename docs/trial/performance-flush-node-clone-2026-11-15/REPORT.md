# `flush_node_list` whole-slot clone removal — bounded experiment

**Verdict: KEEP.**  The primary matched campaign and the single independent
replica both met the predeclared LONG gate and every control/real-paper/RSS
gate; correctness and the final native suite are exact.  This is a bounded
long/page-heavy result, not a universal speed claim.

* First actual UTC `2026-11-15T10:15Z`, Sunday; hard stop
  `2026-11-16T00:55Z` (guard `75b3d8e5-e3ff-45ee-bf56-ee5278c612be` verified
  enabled/bound to manager `c5ec5f34-3310-45d2-a5f1-ab3c9e8e6a47` at
  `10:11Z`).  No pricing bypass.
* Worktree `/home/philip/.t3/worktrees/latex-rs/t3-aff00d06-094733092068f8d4`,
  branch `t3/optimize-flush-node-list`, base `1e3827f5`.
* Source/test commit `8efa96c0fa20cfaeec1bfe6fadb53c1b41ad13a3`, tree
  `44484195981fd8519904019f5d0587db15a914b2`; only `crates/lrs-vm/src/nodes.rs`
  changed.  This document and the rest of the bundle are a separate docs
  commit.
* Engine tree before the change equals reviewed `6c293add`; production source
  equals `7ecb5bf6`; schema 33.  Current native suite before this experiment
  `585/0/66`; after `587/0/66` (two focused unit tests added).

## Change

Only `NodeArena::flush_node_list` (`crates/lrs-vm/src/nodes.rs:1692-1777`).
The old code did

```rust
let Some(slot) = self.slots.get(cur.0 as usize)
    .and_then(|s| s.as_ref()).cloned() else { break; };
```

cloning the whole 112-byte `NodeSlot` on every visited node.  The candidate
keeps a shared borrow, snapshots `next = slot.link` and a fixed child-id array
(max five: `Noad` four math fields + `new_hlist`; four `Choice`; one for the
single-child variants), ends the borrow, recurses in the exact old order,
flushes the `Unset` child list and then the separate span chain with
`flush_span_list`, and finally `p = next; free_node(cur)`.  No payload is
moved or dropped early; the original slot drops once in `free_node` at the
same point as before.  `copy_node_list`'s `.cloned()` is the required §204
deep copy and is untouched.  `flush_span_list` is untouched.

Source-order proof: [SOURCE-ORDER-PROOF.md](SOURCE-ORDER-PROOF.md).  Gate
predeclaration: [PREDECLARATION.md](PREDECLARATION.md).

## Gate 1 — untimed counter parity (passed, before any timing)

Two complete temporary instrumented builds, one from the frozen baseline
source and one from the candidate source, both with the same diagnostic
module and a manual `NodeSlot`/`Node` clone counter armed only while
`flush_node_list` is on the stack.  Never timed.  Patches and module are in
[completeinstrumentation/](completeinstrumentation/); records in
[evidence/counter-records.json](evidence/counter-records.json) and
[evidence/counter-lines.txt](evidence/counter-lines.txt).

| Case | expected visits | base visits | cand visits | base slot/node clones | cand slot/node clones | child digest | free digest |
|---|---:|---:|---:|---:|---:|---|---|
| long 55p | 691,300 | 691,300 | 691,300 | 691,300 / 691,300 | **0 / 0** | `6b9d57bb5a2cbb5c` | `5559820317bf9d3f` |
| 2611.14493 | 539,619 | 539,619 | 539,619 | 539,619 / 539,619 | **0 / 0** | `f382cd00a791e19a` | `fbc142b5d6a7b264` |
| 2401.02010 | 588,099 | 588,099 | 588,099 | 588,099 / 588,099 | **0 / 0** | `dc2a1959d0b5ed42` | `2afbf5e8fbea4667` |

Flush call counts, per-variant visit/child-slot/heap records, child-walk
digest/count (186,206 / 177,192 / 177,694 child slots), span-head counts,
span-free counts and free-order digest/count (691,300 / 539,619 / 588,099)
were identical.  Both runs exited 0, had no `!` log line, produced the
expected 55/10/27 pages, and their produced PDF/log/aux file hashes were
identical.  Logical visits are not clones: the candidate still visits every
node while making zero actual slot/node clones from flush.

## Gate 2 — focused correctness (passed, before timing)

Two new unit tests in `nodes.rs`:

* `flush_visits_every_owned_child_in_source_order_and_reuses_slots` — one
  fixture with `HList`, `VList`, `Unset` (child then two-node span chain),
  `Ins`, `Adjust`, `Ligature`, `Disc` (pre/post), `Glue` leader, `Noad`
  (nucleus/supscr/subscr/accent + `new_hlist`, including an empty
  `SubMlist`), `Choice` four fields; asserts the exact free-list push order,
  all ids invalid, zero leaks, and the exact last-pushed `NodeId` reuse.
* `flush_preserves_none_invalid_alias_and_already_freed_behaviour` — `None`,
  `NodeId(0)`, out-of-range id, two children aliasing one node, an
  already-freed child, and a plain next chain; asserts the old break/no-op
  semantics and free order.

`cargo test --release -p lrs-vm --lib flush_` passed 5/5 (the two new tests
plus three existing copy/flush tests).  Fourteen focused `scripts/vm-diff.sh`
traces passed with the candidate binary: grouping, showbox, showlists,
copy-box, leaders, leaders-copy-unbox, leaders-nested, leaders-adjust,
leaders-math, margin-kern-unbox, margin-kern-level2, vsplit, math-accent and
math-box.  Evidence: [evidence/trace-summary.txt](evidence/trace-summary.txt).

Untimed PDF/aux/status verification ([evidence/verification-flush-node-clone.json](evidence/verification-flush-node-clone.json)):

| Case | candidate bytes = baseline | retained bytes | pages | fresh pdfTeX strict gate | text/fonts/CMap |
|---|---|---|---|---|---|
| hello | yes (`cd288fde…`) | — | 1 | pass | equal |
| long | yes (`10899439…`) | — | 55 | pass | equal |
| gx | yes (`a8e6df63…`) | — | 1 | pass | equal |
| 2611.14493 | yes (`8efeabda…`) | yes | 10 | pass (fresh and retained reference) | equal |
| 2401.02010 | yes (`f929b9a3…`) | yes | 27 | pass (fresh and retained reference) | equal |
| gx two-pass | pass-2 bytes = baseline | — | 1 | pass | equal |

Both real papers' post-pass aux files were unchanged against the pass-3
inputs; all 11 auxiliary suffixes were compared by key union against the
fresh pinned-pdfTeX runs.  The feature-status probe matched pinned pdfTeX.
Pinned pdfTeX binary `1c5ff711…`, format `4fb197f6…`; retained lrs format
`a527f09a…` (not rebuilt).

## Gate 3 — primary matched campaign (passed)

Frozen baseline ordinary release `013df976913737fd3a722fd2d20b27e151d59e8ce1b3d367f5be7ae7c1525d9a`
versus candidate `04fa128243ebb060f78aa195b4249bcfada310bba3763da682ebd88fdb73671a`.
Existing reviewed fail-closed runner, fresh process/directory, CPU 3, warm
cache, converged pass-3 auxiliaries, two warmups per engine per case, n=7
alternating order, all eight rows.  32 warmups + 112 timed records retained;
zero failures, no retries/discards.  Source-tree digest stable across the run.

| Row | base median ms | cand median ms | paired median | ratio of medians | RSS ratio |
|---|---:|---:|---:|---:|---:|
| startup | 49.402 | 49.196 | 1.0013 | 0.9958 | 1.0001 |
| macro-csname | 447.588 | 444.258 | 0.9914 | 0.9926 | 0.9981 |
| macro-ifx | 454.331 | 450.843 | 0.9920 | 0.9923 | 1.0025 |
| hello | 68.767 | 68.446 | 0.9933 | 0.9953 | 1.0001 |
| **long** | **173.529** | **170.534** | **0.9820** | **0.9827** | **0.9995** |
| gx | 192.000 | 191.334 | 0.9952 | 0.9965 | 0.9992 |
| arxiv-2611.14493 | 902.211 | 900.966 | 1.0000 | 0.9986 | 1.0013 |
| arxiv-2401.02010 | 398.761 | 396.715 | 0.9937 | 0.9949 | 1.0002 |

LONG paired median 0.9820 <= 0.990; no real-paper or control row above
1.015; maximum RSS ratio 1.0025 <= 1.10; all sample PDFs/pages/logs valid.
Raw samples: [evidence/bench-primary-raw.json](evidence/bench-primary-raw.json),
[evidence/bench-primary-samples.csv](evidence/bench-primary-samples.csv).

## Gate 4 — one independent replica (passed)

Same frozen binaries, runner and thresholds; rows long plus the two target
real-paper controls.  12 warmups + 42 timed records retained, zero failures.

| Row | base median ms | cand median ms | paired median | ratio of medians | RSS ratio |
|---|---:|---:|---:|---:|---:|
| **long** | **204.794** | **202.373** | **0.9879** | **0.9882** | **1.0007** |
| arxiv-2611.14493 | 902.598 | 908.033 | 0.9991 | 1.0060 | 1.0006 |
| arxiv-2401.02010 | 351.262 | 347.515 | 0.9893 | 0.9893 | 0.9995 |

LONG <= 0.990 again (0.9879) and the 2611 ratio of medians 1.0060 is below
1.015, so the replica qualifies.  Raw samples:
[evidence/bench-replica-raw.json](evidence/bench-replica-raw.json),
[evidence/bench-replica-samples.csv](evidence/bench-replica-samples.csv).
No third campaign and no threshold changes.

## Final native suite (kept-only work)

`CARGO_INCREMENTAL=0 cargo test -j1 -p lrs-vm -p lrs-kpse` passed
**587 passed / 0 failed / 66 ignored**, exactly +2 passed versus the current
`585/0/66`; the two additions are the focused unit tests above (the lib test
binary went from 270 to 272 lib tests).  The full log is
[evidence/full-suite.log](evidence/full-suite.log).  The ACTUAL lib unit test
executable selected from cargo JSON was frozen separately as
`~/.cache/latex-rs-perf-flush-node-clone-2026-11-15/helpers/lrs_vm-libtest-flush`
(91,102,104 B, SHA-256 `cfdb34ad08ae6f49859123769e8c810e56e46b4153803bea0643a37a7b80708e`);
`--list` reports 294 entries and includes both new test names and existing
`nodes::tests::arena_reuses_freed_slots` /
`nodes::tests::copy_node_list_is_deep_and_flush_frees_all` (avoiding the
prior zero-test-helper mistake).  Debug CLI frozen at SHA-256
`26cd677b7f513e68ab9d5c7babe8c52caa57f9d6064f091952b695ce8916bbb7`.
No full 108/reference campaign, format build or checkpoint timing was run.

## Artifact pins

| Item | SHA-256 |
|---|---|
| Frozen baseline ordinary | `013df976913737fd3a722fd2d20b27e151d59e8ce1b3d367f5be7ae7c1525d9a` |
| New candidate ordinary | `04fa128243ebb060f78aa195b4249bcfada310bba3763da682ebd88fdb73671a` |
| Counter base | `f203613ed44f1e8c87d5b195c7774d42279d66590832b5eb3cc5c410ca9b7bef` |
| Counter candidate | `2ed6e10f2726a3c61f1248112aa60a21d621eb02ad246755063dc4fd313afbb8` |
| Debug CLI helper | `26cd677b7f513e68ab9d5c7babe8c52caa57f9d6064f091952b695ce8916bbb7` |
| Actual lib unit test helper | `cfdb34ad08ae6f49859123769e8c810e56e46b4153803bea0643a37a7b80708e` |
| Format (unchanged) | `a527f09a4bfdee2c0bcd1457912932d1ccbda9d9ec64d3481dd37c91fa78eaea` |
| Pinned pdfTeX | `1c5ff71156ee990c3a18402cf06d3671ecf748bd84fb3983dbd5d62b600bc40b` |
| Pinned pdfTeX format | `4fb197f633d4b0924776913d11f87e29db1713d37e97b28e764d1e7c01260946` |

## Storage, limits and non-claims

Free space was 2.51 GB at `10:14Z`, 2.41 GB before the full native suite and
1.353 GB after the kept-only libtest `--no-run` build — the last step went
below the 1.3 GiB stop line (1.26 GiB).  Only this experiment's own new
debug/test executables, debug rlib/rmeta and build-script intermediates were
then removed after all helpers were frozen (703 MB reclaimed); free space is
2.06 GB.  No old artifact, source, history, binary, format or evidence was
deleted, and the canonical target was not duplicated.  Retained cache
evidence is 248 MB (under the 350 MiB budget); the canonical target grew by
about 0.2 GB of reusable build output.

One machine, one pinned CPU, one session; warm cache; the removed work is
scalar copying and refcount traffic, not a 112-byte memcpy total, and 112 B
is the measured stride.  The ~1.8 % long win is bounded by this campaign; the
real-paper point estimates are small and are not promoted into a universal
speed claim.  Corpus status is unchanged: 106 verified full passes plus the
accepted 14505 reference-memory bug and 08149 no-verdict limits and the
font-six deferral; no corpus/reference campaign was rerun.

## Next

Kept work requires **one root Sol HIGH independent review** of exact
source/test commit `8efa96c0fa20cfaeec1bfe6fadb53c1b41ad13a3` plus the docs
bundle.  No self-GO is claimed.  If review rejects, revert production/tests
with this evidence; do not adjust thresholds or rescue with another
optimization.

## Independent-review clarifications

Approved exact `fac9153f`, with no engine findings. Independent execution passed
19 node units, 21 snapshot units, two explicitly enabled checkpoint controls,
eight source-oracle traces, and fresh hello/gx strict comparisons. Full
587/0/66 and the broader paper campaign remain verified supplied evidence.

Control gates use paired row medians; ratios of medians also pass here. Reported
RSS ratios are median RSS comparisons; the independently computed campaign-peak
ratios also stay below 1.10. Individual samples and campaign-level variation
remain retained. Neither finite digests nor endpoint interference guards prove
all possible graph behavior or absence of every transient disturbance.

The test comment describing a freed next link actually exercises a freed HList
child: `parent.link` remains None. Its production equivalence was independently
source-reviewed, but an explicit freed-next edge and an all-five-live Noad
fixture were not independently covered by those two new tests. The reviewed
source/tests remain byte-identical; this is a coverage qualification, not a
claim of additional executed checks. Payload drop timing and historical
pre-commit source identity are clarified in SOURCE-ORDER-PROOF.md and REPRO.md.
The historical 1.26 GiB build trough violated the 1.3 GiB stop line; later
cleanup does not retroactively satisfy it. No new timing or full suite was run
for these documentation/reproduction corrections.
