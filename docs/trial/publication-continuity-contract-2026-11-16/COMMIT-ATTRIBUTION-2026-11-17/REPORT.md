# Commit subphase attribution for repeated edited publication

Actual UTC 2026-11-17 11:51Z start; retained execution 12:27Z; packet 12:35Z.
Tuesday paid window allowed. 90-minute budget / 120-minute cap; absolute
stop 13:50Z. Status: COMPLETE. Research measurement only; no optimization or
production source change was retained.

## Baseline and correction

Base commit 64fcad55 (root-corrected records on the same branch). Accepted
source unchanged: c8a03d16 + comment-only 381fbb53, merged f1c288ff, crates
tree 4dd5a417528d96c410dfa7ac3f30318686feaace, suite 770/0/66/schema33. This
run did not repeat the suite, corpus, reference or format work.

The previous report's `internal_publication` timer starts after
`CompileAttempt::continuity_guard_for_commit`, but it covers **all** of
`FileLayer::commit`, including `EditGuard::revalidate` before any write. It was
not an own-write/receipt timer. This measurement separates that path.

## Method

Rows: (a) `real02010-page25` (the attribution target), (b) `normal-firstpage`
control. One persistent opt-in FieldSensitive + continuity Session and one
immutable `C` per row; one P0 original publication, then nine successive
same-directory edits (2 warmups + 7 measured), with no production reset,
deletion or output-mtime rewrite. Every edit has a fresh explicit request,
current-head admission, real commit and a separate ordinary clean oracle made
from the actual prepass bytes+mtimes; exactness covers in-memory PDF/log/all
artifacts, terminal, status/pages, published bytes, C fingerprint/id/head/epoch/
world and write-through inodes. The ordinary oracle runs outside the measured
interval and never touches production. Real aux bytes are stable and every
edit has a distinct PDF.

Temporary test-only taps: `Instant` around true production seams, enabled only
immediately before a commit. The same final binary ran taps-on and taps-off in
lockstep on two fresh copies of the page25 fixture for five paired edits; full
outputs were identical and taps-on matched matrix E1..E5 hashes. The full
test-only patch (driver + taps) is retained; source was restored before the
docs commit. `RUST_MIN_STACK=16777216` is an explicit research-harness setting,
not a product stack requirement.

## Timer hierarchy (inclusive scopes labelled)

```
driver outer commit
├─ commit.guard.total              continuity_guard_for_commit
│  ├─ commit.guard.owner_world     check_publication + current world clone
│  ├─ commit.guard.main            bound main / source baseline preparation
│  └─ commit.guard.bind            source digest + ticket bind/counter checks
├─ commit.layer_extract            take layer + bind guard
├─ filelayer.commit.total          FileLayer::commit before its own drop
│  ├─ filelayer.flush.outputs
│  ├─ filelayer.flush.log
│  ├─ filelayer.editguard_revalidate          (inclusive; edit-only)
│  │  ├─ editguard.main_source
│  │  ├─ editguard.late_lookups
│  │  ├─ editguard.late_resources
│  │  ├─ editguard.late_scalars
│  │  └─ editguard.readset                    (inclusive)
│  │     ├─ readset.policy_resolver
│  │     ├─ readset.observation_replay        (inclusive; obs.* per event)
│  │     └─ readset.local_world
│  ├─ filelayer.role_collection
│  ├─ filelayer.preflight
│  ├─ filelayer.beforewrite                   (inclusive)
│  │  ├─ filelayer.beforewrite.guard
│  │  ├─ filelayer.beforewrite.world
│  │  └─ filelayer.beforewrite.main
│  ├─ filelayer.own_plan
│  ├─ actual writes [log, output(s), pdf]
│  ├─ post-write capture/read-back/hash [log, output(s), pdf]
│  ├─ filelayer.directory_delta
│  ├─ filelayer.receipt_build
│  ├─ filelayer.receipt_apply
│  └─ filelayer.finalize
├─ filelayer.commit.self_drop
├─ commit.vm_drop
└─ outer residual
```

Disjoint reconciliation is exact within the verifier tolerance: per pass the
outer residual and layer/revalidate/readset/beforewrite residuals are below
50 us; the observation-event residual (loop and per-event tap overhead for
8,693 observations) is below 1 ms. `internal_publication` is
`filelayer.commit.total + filelayer.commit.self_drop` within 50 us per pass.
The prior "commit guard remainder" was not guard time: the guard wrapper is
~0.005 ms; the outer-minus-inner remainder is mostly `commit.vm_drop`.

## Measured medians, n=7 measured edits per row

`real02010-page25` (outer commit 16.861 ms):

| scope | median ms | share of outer |
|---|---:|---:|
| outer commit | 16.861 | 100% |
| guard wrapper | 0.005 | 0.03% |
| layer extract | 0.001 | 0.005% |
| FileLayer::commit | 12.214 | 72.4% |
| — EditGuard::revalidate | 10.865 | 64.4% |
| —— main source | 0.087 | 0.5% |
| —— late lookups | 0.441 | 2.6% |
| —— late resources | 0.077 | 0.5% |
| —— late scalars | 0.011 | 0.07% |
| —— readset total | 10.239 | 60.7% |
| ——— policy/resolver | 0.422 | 2.5% |
| ——— observation replay | 9.413 | 55.8% |
| ———— lookup | 3.339 | 19.8% |
| ———— read external | 2.791 | 16.6% |
| ———— sourceopen disk | 2.335 | 13.9% |
| ———— metaprobe external | 0.279 | 1.7% |
| ———— openinput external | 0.174 | 1.0% |
| ———— output write (no-op checks) | 0.121 | 0.7% |
| ——— local world | 0.385 | 2.3% |
| — preflight | 0.031 | 0.2% |
| — continuity beforewrite | 0.418 | 2.5% |
| —— beforewrite.guard | 0.001 | 0.006% |
| —— beforewrite.world | 0.350 | 2.1% |
| —— beforewrite.main | 0.067 | 0.4% |
| — own plan | 0.281 | 1.7% |
| — actual writes | 0.246 | 1.5% |
| — post-write capture/hash | 0.319 | 1.9% |
| — directory delta | 0.014 | 0.08% |
| — receipt build | 0.001 | 0.006% |
| — receipt apply | 0.013 | 0.08% |
| — flush outputs+log, roles, finalize | <0.001 each | <0.01% |
| FileLayer self drop | 0.997 | 5.9% |
| VM drop | 3.679 | 21.8% |
| own publish+verify (plan+writes+post+delta+receipt) | 0.882 | 5.2% |
| check/replay (revalidate+beforewrite+preflight) | 11.315 | 67.1% |
| drops (self+VM) | 4.649 | 27.6% |

`normal-firstpage` (outer commit 3.976 ms):

| scope | median ms | share of outer |
|---|---:|---:|
| outer commit | 3.976 | 100% |
| FileLayer::commit | 1.724 | 43.4% |
| — EditGuard::revalidate | 1.440 | 36.2% |
| —— observation replay | 0.959 | 24.1% |
| ——— lookup | 0.221 | 5.6% |
| ——— read external | 0.545 | 13.7% |
| ——— sourceopen disk | 0.163 | 4.1% |
| ——— metaprobe external | 0.029 | 0.7% |
| — beforewrite | 0.040 | 1.0% |
| —— beforewrite.guard | 0.001 | 0.01% |
| —— beforewrite.world | 0.032 | 0.8% |
| —— beforewrite.main | 0.007 | 0.2% |
| — actual writes | 0.108 | 2.7% |
| — post-write capture/hash | 0.038 | 1.0% |
| — own plan | 0.037 | 0.9% |
| — receipt apply | 0.013 | 0.3% |
| — flush outputs+log, roles, finalize | <0.001 each | <0.01% |
| FileLayer self drop | 0.008 | 0.2% |
| VM drop | 2.233 | 56.2% |
| own publish+verify | 0.209 | 5.3% |
| check/replay | 1.509 | 38.0% |
| drops | 2.241 | 56.4% |

Raw per-edit values and min/max are in `attribution.tsv`,
`attribution-summary.csv` and `raw.jsonl`; every edit is retained.
Individual scope medians are not additive: the aggregate `own publish+verify`,
`check/replay` and `drops` rows are medians of the per-pass sums, while the
scope rows are medians of each scope.

## What the numbers say

**Own-write publication and receipt verification are not dominant.** On the
page25 row the complete own-write path (plan + actual writes + post-write
read-back/hash + directory delta + receipt build + receipt apply) is 0.882 ms
of a 16.861 ms commit (5.2%); actual writes alone are 0.246 ms (1.5%) and
post-write capture/hash 0.319 ms (1.9%). Receipt application is 0.013 ms.
The normal row is similar: 0.209 ms of 3.976 ms (5.3%).

**Fresh readset replay is dominant.** EditGuard::revalidate is 10.865 ms
(64.4%) on page25 and 1.440 ms (36.2%) on normal. The observation replay is
9.413 ms (55.8%) and 0.959 ms (24.1%). Its top components are resolver
lookups, external reads and source opens; the 8,127 `output_write` events are
already no-op checks and cost only 0.121 ms.

**The remaining outer cost is destruction, not publication policy.** VM drop
is 3.679 ms (21.8%) page25 and 2.233 ms (56.2%) normal; FileLayer self drop is
0.997 ms (5.9%) page25. That is not removable publication work in the current
fresh-branch design without retention/pooling, which is out of scope.

## Ledger duplication relevant to a future experiment

Captured C ledgers are read-only dumps (`ledger.tsv` retained under the
evidence root; counts in `ledger-summary.tsv`):

| row | events | unique targets | lookup events / unique requests | read events / unique targets | sourceopen events / unique targets |
|---|---:|---:|---:|---:|---:|
| normal | 37 | 8 | 14 / 8 | 2 / 2 | 5 / 5 |
| page25 | 8,693 | 148 | 294 / 173 (121 duplicate) | 139 / 96 (43 duplicate) | 63 / 62 (1 duplicate) |

The page25 ledger's 8,127 output-write events are internal no-op checks. The
duplicate lookup/read events are the interesting removable ceiling.

## Observer overhead bound

Lockstep taps-on vs taps-off, five paired page25 edits on two fresh copies:
all pair outputs (PDF/log/all artifacts, terminal, published bytes) were
byte-identical, and taps-on matched matrix E1..E5 hashes. Paired commit times:
on median 17.391 ms, off median 17.082 ms; median absolute difference
0.290 ms, range 0.018–0.964 ms. All five pairs are retained in
`overhead.tsv`; this includes per-event tap overhead for 8,693 observations.
It is an observer bound, not a product cost. Earlier development runs showed
larger drift and are retained but not used.

## Refusal

Separate normal fixture with external `\input{repeat-seed}`: P0 head 1, then
same-length external source bytes changed and a distinct main edit prepared.
Fresh request advanced epoch 1→2; admission refused with
`ExternalSourceChanged`. Aux/log/PDF bytes and metadata unchanged, head stayed
1, C fingerprint unchanged, owner stayed `Current`. No input reset, no guard
waiver.

## Ranked next experiment (one)

**Within-commit duplicate-event batching for fresh readset replay** is the
smallest worthwhile follow-up with a measured ceiling. Under the page25
capture, 121 of 294 lookup events repeat an identical request and 43 of 139
read events repeat an already-seen target. A test-only prototype may resolve
each identical lookup request once and read/hash each repeated read target
once *within the same fresh commit*, then replay every recorded event, phase,
negative, target, inode/fullStat/scalar/root, request, head and receipt
against those fresh results. It must not reuse anything across admission→commit
or across commits, and must not skip a check. Proportional estimate from average per-event cost and duplicate counts
(not independently timed duplicate removal or a strict upper bound):
~1.37 ms lookup + ~0.87 ms read ≈ 2.2 ms on the 16.9 ms page25
commit (about 13%); normal is ~0.1 ms. Source opens are essentially unique
(62/63), and the remaining unique-target replay is the independent check
itself, not removable without a policy change.

If that ~2.2 ms ceiling or the added complexity is not acceptable, **stop**:
the data does not support an own-write/receipt optimization, and a broad
speed claim would be wrong. No selector/pool/COW/fork/daemon/editor/retention
implementation is authorized or attempted here.

## Run history and limits

The retained execution is final3 of the frozen helper. Prior dev1–dev6 and
final1–final2 executions were instrumentation-development iterations; they
are retained under `/var/tmp` and are not used for the reported medians. No
sample from final3 was dropped, retried or threshold-rescued.

Three fixed fixtures / one host / n=7 measured per row, warm cache, fixed
clock, serial one-job. No pdfTeX comparison, no full suite/corpus/reference/
format rerun, no general performance, editor, public-API or schema claim.
Prior 546 checks are the earlier measurement's verifier count, not this
packet's check count and not a full-suite claim; this packet's independent
verifier reports its own count in `verification.txt`. Corpus 106 + accepted
14505 bug / 08149 NO VERDICT / font-six-only deferral and schema33 unchanged.
Root owns final interpretation.

## Evidence map

- `REPORT.md`, `attribution-summary.csv`, `attribution.tsv`, `raw.jsonl`.
- `overhead.tsv`, `overhead-summary.json`, `ledger-summary.tsv`.
- `refusal/`, `setup/`, `timings/`, `passes.tsv`.
- `driver-and-taps.patch` (all temporary instrumentation and driver).
- `run.log`, `checks/`, `helper-pin.json`, `provenance.txt`, `COMMANDS.sh`.
- Full per-pass artifacts, prepass/durable facts, receipts, taps and ledgers
  remain at `/var/tmp/lrs-repeat-attribution-final3-2026-11-17/`; hashes in
  `EVIDENCE-MANIFEST.sha256`.

## Root assessment / storage correction

Root independently reran attribution-check.py on final3:413 checks,0 failures.
Per-family aggregate times and duplicate counts were measured; the proposed
2.2ms saving is inferred by cost apportionment, not an observed optimization
or a strict ceiling (duplicate events need not cost the average). Root defers
that speculative optimization while updating bounded checkpoint selection:
the complete measured edit is substantially larger than commit alone. No
permission to cache results or omit fresh validation follows from this packet.

The source was restored and files verify, but storage policy was breached:
final handoff/root check found about1.47GB free, below the1.5GiB floor. The
provenance's original never-below-floor sentence was incorrect and is repaired.
Root stopped builds, then reclaimed2051065097 bytes of inactive compiler
rlib/rmeta with no writers and311 executable/format pins unchanged; record
/var/tmp/latex-rs-cache-maintenance-2026-11-17-fifteenth.json. No old proof,
run, helper, source or format was removed. Future builds need explicit peak
allowance and per-stage headroom checks, not merely a pre-build spot check.
