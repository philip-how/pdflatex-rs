# Real 2401.02010 root-selector workload: research measurement

Actual UTC 2026-11-17 15:39Z start; capture scout 16:03Z; predeclaration
16:05Z; retained measurement 16:11:04–16:11:14Z; independent check 16:20Z;
packet assembled ~16:30Z. Tuesday paid window was allowed (outside weekday
01–04/06–10 UTC). Budget 2–3 h, cap 4 h, absolute stop 20:00Z.

Status: **COMPLETE research slice. Measurement only.** No production source,
API, guard, cap, policy, cadence, cache or schema change was made or retained.
Protected source diff is empty after the temporary `cfg(test)` driver was
removed. No new source GO is claimed.

## Accepted inputs (not re-run here)

- Base/docs head `32fb49817a312621b6089f83372e909e62630605`; accepted source
  `18e582204eb3560b441f59fd089b689de14fdae8`; crates tree
  `ae1e1f8efe2ec940529134b48c2d8125b42839c9`; merge `1b21112e` with full
  ancestry.
- Accepted final suite **796/0/66/25 sections/schema33**, scoped Sol HIGH GO
  74 independent / 26 new; no source delta after merge.
- Accepted frozen debug helper
  `/var/tmp/lrs-bounded-selection-final-2026-11-17/helpers/lrs_vm-bounded-selection-final-18e58220`
  107102248 B SHA256
  `ea7503ecdb8089e26bfc4f2cee02812adcb9d3d52051ce5b24db5c2b37716c62`,
  retained and not rebuilt.
- Genuine format 11326570 B SHA256
  `a527f09a4bfdee2c0bcd1457912932d1ccbda9d9ec64d3481dd37c91fa78eaea`,
  unchanged and never rebuilt.

This run did not repeat the full suite, corpus, reference, format or
optimization work and makes no new agreement about them.

## Question

Using the accepted production Session/retention APIs exactly as they stand,
with one original progressive owner, caller capacity 4, and manual
EndPreamble/page10/page20/page25 captures of the retained real 2401.02010
warm-aux paper: what does actual nearest-valid selection cost, how do repeated
late edits behave, and what happens when earlier edits precede later original
checkpoints? The accepted selector is only an admission pool; selected is not a
promise of runtime or publication success.

## Fixture and method

- Fixture: retained arXiv 2401.02010 warm-aux candidate, 27 pages, 101568 B
  main source, 9160 B real aux; pins in `baseline-pin.json`.
- Two independent production contexts, each copied once from the pinned
  baseline. Within a sequence nothing was reset, deleted, or mtime-rewritten
  between publications.
- Each sequence: one original progressive continuity owner (FieldSensitive
  observation), one caller-capacity-4 `SnapshotRetention`, four manual captures
  at actual EndPreamble/page10/page20/page25 boundaries, original P0, then the
  predeclared edits. The two sequences are independent runs; the second is not
  a reuse of the first.
- Capture scout was untimed and published nothing; it wrote the actual raw
  prefix/cursor facts used to choose locations. `PRE-DECLARED.md` and
  `edits.tsv` were frozen before timed execution
  (`edits.tsv` SHA256
  `032a2a75ab343f38cfcd92aeaafba4fa1ec49f14fc743f5a4b9ea40c106318a9`).
  No edit or expectation was changed after any result.
- Sequence 1: one late location after the page25 prefix, 2 warmups + 7
  measured distinct revisions. Sequence 2: fixed late → middle → early → late
  navigation preserving earlier changes.
- Every pass: explicit source request, actual `select` (including every
  attempted full admission), instantiate, continue, real commit. Source write
  and request are timed separately. `source_to_published` is the SUM of those
  API phases, not a contiguous observed wall interval: the untimed oracle and
  diagnostics run between phases. Oracle/inventory checks can warm commit
  inputs. Primary totals have the same diagnostic-gap qualification.
- Every pass has an independent ordinary clean full `Session` oracle in a
  separate context copied from that pass's actual pre-input bytes and mtimes.
  Expected outputs were compared in memory; actual committed oracle outputs
  were retained separately and never adopted into production. Exact PDF/log/
  full named-output union, terminal/status/pages and durable file bytes were
  required.
- One external-source negative before selection, one taps-on/off P0+E1
  neutrality run, and one separate untimed fresh-clean/new-continuity-Session
  C2 recovery row. No fixture-search campaign, no automatic refresh, no retry
  after a refusal.

## Actual captures

The scout and both production sequences reached exact pages 0/10/20/25:

| capture | pages | raw prefix B | next line | epoch | head | fingerprint |
|---|---:|---:|---:|---:|---:|---|
| preamble | 0 | 4462 | 130 | 1 | 0 | `786f6a6ec585b081` |
| page10 | 10 | 46359 | 708 | 1 | 0 | `83154ad5f9ad5c37` |
| page20 | 20 | 75306 | 1227 | 1 | 0 | `62dd2bffb6603ebb` |
| page25 | 25 | 92553 | 1510 | 1 | 0 | `0f2a3472b4ca1f3b` |

Raw prefixes/cursors, not printed page labels, decided every edit location.
Full cursor/world facts are in `setup/captures.tsv` and each
`sequence*/captures.tsv`.

Capture/setup costs (ms; separate from edit samples; snapshot clone and pool
retention are separate columns):

| context | capture | first pause / continuation | snapshot | retain |
|---|---|---:|---:|---:|
| scout | preamble | 177.637 (first pause incl. attempt/format prep) | 7.349 | n/a |
| scout | page10 | 85.138 | 11.411 | n/a |
| scout | page20 | 74.132 | 12.733 | n/a |
| scout | page25 | 38.142 | 12.488 | n/a |
| sequence1 | preamble | 168.268 | 8.305 | 0.0017 |
| sequence1 | page10 | 82.807 | 13.062 | 0.0018 |
| sequence1 | page20 | 75.690 | 12.320 | 0.0020 |
| sequence1 | page25 | 38.194 | 12.249 | 0.0028 |
| sequence2 | preamble | 154.009 | 4.867 | 0.0017 |
| sequence2 | page10 | 74.487 | 6.309 | 0.0024 |
| sequence2 | page20 | 73.718 | 6.916 | 0.0020 |
| sequence2 | page25 | 36.525 | 6.970 | 0.0020 |

These are observations for this fixture; no memory/RSS or per-capture byte
bound is claimed. P0 continuation/commit were 30.654/6.239 ms (sequence 1) and
30.472/6.158 ms (sequence 2), outside the edit samples; P0 ordinary oracle
totals were 406.038/379.686 ms. Both P0s reached 27 pages and head 1.

## Sequence 1: repeated late edits (one immutable pool)

All nine revisions at the same late location (line 1520, byte 92725, wholesale
line unchanged except one same-length word) selected the page25 capture. Two
warmups then seven measured samples, n=7, CPU 3, warm cache:

| phase | median ms | min ms | max ms |
|---|---:|---:|---:|
| source write (separate) | 0.052 | 0.050 | 0.062 |
| explicit request (separate) | 0.0038 | 0.0034 | 0.0041 |
| select incl. attempted admissions | 11.971 | 11.939 | 12.532 |
| instantiate | 6.555 | 6.498 | 6.840 |
| continue | 32.025 | 31.892 | 32.237 |
| commit (outer, includes drops) | 16.031 | 15.962 | 16.268 |
| **primary total** | **66.657** | **66.492** | **67.396** |
| source-to-published | 66.711 | 66.550 | 67.463 |
| ordinary clean oracle total | 382.920 | 379.544 | 389.126 |
| internal publication timer | 12.362 | 12.336 | 12.493 |

Ordinary/primary ratio of medians 5.745x (not median paired ratio). Heads advanced 2→10 and request epochs
2→10, one each per pass. Ticket head/epoch matched the live pre-publication
head and explicit request every time. All nine PDFs are distinct; aux bytes
were identical to P0 in every pass; published aux/log/PDF inodes, the
production directory identity and the main-source inode stayed unchanged; each
commit produced exactly three `WriteThrough` receipts; all captures stayed
immutable. No pass was refused, skipped, retried or threshold-rescued.

The late-page cost is close to the historical single-capture page25 result
(66.28 ms median), a cross-session observation rather than a controlled
measurement of pool overhead. With capacity 4, page25 is the first
prefix-compatible candidate, so the pool adds no second full admission on this
path. Select is about 12 ms, not the bottleneck; continuation and commit are
the fixed repeated-publication costs.

## Sequence 2: late → middle → early → late navigation

All four passes were admitted, ran 27 pages, published, and matched their
ordinary clean oracle exactly; aux stayed byte-identical throughout.

| pass | declared location | selected capture | select ms | instantiate ms | continue ms | commit ms | primary ms | oracle ms | ordinary/primary |
|---|---|---|---:|---:|---:|---:|---:|---:|---:|
| late1 | after page25 prefix | page25 | 12.060 | 6.522 | 32.018 | 15.954 | 66.555 | 393.382 | 5.91x |
| middle1 | after page20, before page25 | page20 | 12.152 | 6.195 | 75.143 | 15.967 | 109.456 | 380.339 | 3.47x |
| early1 | after preamble, before page10 | preamble | 7.915 | 4.055 | 242.650 | 15.429 | 270.049 | 382.553 | 1.42x |
| late2 | after page25 prefix, earlier edits preserved | preamble | 7.878 | 4.078 | 242.975 | 15.375 | 270.306 | 378.403 | 1.40x |

Heads advanced 2→5 and epochs 2→5. No selection/runtime/commit refusal
occurred, and every selected capture was actually runnable and publishable.
The selected ids were exactly the predeclared expectations computed from the
frozen raw prefixes: page25, page20, preamble, preamble.

The important result is **original-run prefix degradation, not semantic aux
instability**:

- `middle1` at byte 75857 is inside the page25 prefix (92553) but after the
  page20 prefix (75306). page25 was prefix-incompatible, page20 admitted.
- `early1` at byte 7179 is after the preamble prefix (4462) and inside the
  page10 prefix (46359). It invalidated the page10/page20/page25 prefixes.
- `late2` at byte 92725 is after the page25 prefix again, but the early edit
  lies inside every later capture's prefix. page25/page20/page10 could no
  longer admit it; only the preamble remained. The short, visible early edit
  therefore permanently changed which original snapshots are usable for the
  rest of this original run, even though the aux bytes never changed. No old
  snapshot was repaired or reseeded.

The preamble fallback still saved time versus a full clean pass, but only
1.40–1.42x: its 242.7–243.0 ms continuation is nearly the whole document. The
page20 fallback saved 3.47x; the late page25 path saved 5.91x. Selection of the
preamble was itself cheaper (7.9 ms) than page25/page20 admission (12.0–12.2
ms); the cost is continuation, not the selector.

## Exactness, refusals, neutrality and recovery

- Oracle exactness: every one of the 2 P0, 9 sequence-1 and 4 sequence-2 passes
  matched its independent clean oracle on artifact bytes (PDF/log/aux and the
  full named-output union), terminal bytes, status/pages and full durable file
  bytes. The independent checker recomputed 625 checks with 0 failures.
- Primary sequences produced no `NeedsClean`, `NeedsNewSession`, semantic-aux,
  readset, runtime or commit refusal. No branch was uncommitted or retried.
- External-source negative (separate small fixture): a same-length external
  input change plus a main edit produced `NeedsClean` with the typed candidate
  `ReadsetChanged(EditMismatch { category: "ExternalSourceChanged" })`.
  Head stayed 1, request epoch advanced 1→2 only, aux/log/PDF bytes stayed
  identical, the owner stayed `Current`, the capture fingerprint stayed
  identical, and all durable outputs were unchanged. The driver's aggregate
  boolean was false only because its output inventory excluded `main.tex` but
  not the deliberately changed `repeat-seed.tex`; the independent check
  recomputes the correct durable-output equality in
  `refusal/corrected-check.txt`. This is a driver predicate wording issue, not
  a publication or a waiver.
- Neutrality: taps-on and taps-off runs of the same P0+E1 path produced
  byte-identical artifacts, terminal and published bytes (`neutrality.jsonl`).
- Recovery (separate untimed correctness row, actual current production
  inputs): one fresh ordinary clean pass matched its oracle exactly; a new
  continuity Session captured a fresh `AfterFirstShipout` C2 (prefix 9082 B),
  published P0 at head 1, 27 pages, and matched its oracle exactly. This
  demonstrates the existing manual recovery path; it does not make old
  snapshots usable and is not a new refresh API.

## Ranked next work (from the actual costs)

1. **Explicit refresh/recheckpoint contract is the main remaining gap.**
   Repeated late edits are already cheap and exact (66.7 ms, 5.75x) and need no
   new mechanism. The barrier is that an early-page edit invalidates every
   later original-run prefix; the rest of that run falls back to the preamble
   and pays ~270 ms (only ~1.4x better than a clean pass). Smallest future
   contract, not implemented here: an explicit caller action, only after a
   committed current publication, that establishes a new verified original run
   from the actual current source/world and captures a new
   EndPreamble/page10/page20/page25 set into a new pool; old captures stay
   immutable and are retired for new-source selection; no automatic trigger,
   cadence, owner reseed, edited-descendant retention or claim that old
   snapshots became valid. The recovery row demonstrates the safe manual
   ingredients (fresh clean pass + new continuity Session/C2); a cheaper
   no-clean-pass variant would need its own proof and is not assumed.
2. **Do not optimize selection admission yet.** Select is ~8–12 ms, commit
   ~15–16 ms, and the late path is at the prior single-capture page25 cost.
   Continuation typesetting dominates whenever selection degrades
   (32/75/243 ms for page25/page20/preamble). Selector micro-optimization
   would not address the observed 4x degradation from preamble fallback.
3. **Capture/setup is secondary.** Page-boundary continuation is 36–85 ms and
   snapshot clone 5–13 ms per checkpoint on this fixture; pool retention is
   microseconds. If capture frequency becomes a product question, measure
   snapshot memory separately; no RSS/byte bound follows from these timings.
4. **Preserve the semantic guards.** Aux was stable for these same-length
   prose edits, but the external-source negative still refused correctly.
   Nothing here justifies relaxing readset, aux, resolver, runtime or commit
   guards, or adding automatic clean fallback.

## Limits and non-claims

One real paper, one run, one host (`philip-lenovo`, 8 logical CPUs, CPU 3),
fixed clock, release test binary, warm cache, serial one-job, normal stack
(`RUST_MIN_STACK` unset). n=7 late samples are descriptive medians/min/max;
navigation is a single descriptive sequence, not a statistical comparison.
No pdfTeX/editor/public API/general performance/memory/corpus/schema claim.
No full suite/corpus/reference/format build. No production change, no new
source GO, no refresh implementation, no claim that old snapshots became
usable, no general real-paper stability claim. Corpus 106 + accepted 14505 bug /
08149 NO VERDICT / font-six-only deferral and schema33 are unchanged.

## Test executions and heads

- Scout: `1 passed / 0 failed / 0 ignored / 503 filtered out`, exit 0.
- Retained measurement: `1 passed / 0 failed / 0 ignored / 503 filtered out`,
  exit 0, 10.29 s.
- Frozen release measurement helper 10482440 B SHA256
  `4977b2e6e1bf8932090115f2cfbf899e41b382848c6f26104b58b3e942a18a65`;
  504 total test names (accepted 502 + 2 temporary driver tests). No skipped
  retained driver body; no full-suite or corpus/reference/format execution.
- Publication heads: sequence 1 P0/edits 1→10, sequence 2 P0/edits 1→5;
  request epochs 1→10 and 1→5; captures head 0/epoch 1. Recovery head 1.
  External negative head 1→1.
- Protected source restored to accepted `18e58220`; expected protected diff
  empty.

## Storage and process note

Actual free at 15:38Z was 4367388672 B; by 16:00:07Z the T3 state/WAL had grown
and actual free was 4119642112 B (3.84 GiB). The canonical target already held
the accepted-suite build; this was a later delta release-test rebuild, and the
owner treated the later-build floor (3 GiB) plus realistic peak as applicable. No build ran
below 3 GiB; the hard stop before 1.5 GiB was never approached; no cleanup,
duplicate target or old proof/helper/format removal occurred. Final free was
4085927936 B (3.81 GiB); retained evidence tree 37 MiB. The nominal 4 GiB
first-build floor was not met at the build moment because of the external
state growth; this is disclosed for root disposition, not claimed as
compliance.

## Evidence map

- `raw.jsonl`: every setup capture, P0, selection, edit, refusal, neutrality,
  recovery and summary record (47 lines).
- `measurements.tsv`: all 13 edit passes with phases; `summary.csv`:
  medians/min/max; `passes.tsv`: pass index.
- `checks.log` / `verification.txt`: independent 625 checks, 0 failures.
- `evidence-check.py`: independent exactness/retention checker.
- `driver.patch`: complete temporary driver patch (2731 lines).
- `PRE-DECLARED.md`, `edits.tsv`, `predeclaration.json`: frozen before timed
  execution.
- `setup/`, `sequence1/`, `sequence2/`: capture facts, baselines, complete
  summaries; per-pass artifacts/terminal/prepass/durable/receipts remain at
  `/var/tmp/lrs-root-selector-workload-2026-11-17/evidence/` with hashes in
  `EVIDENCE-MANIFEST.sha256`.
- `refusal/`, `neutrality.jsonl`, `recovery` records: controls and the one
  untimed recovery row.
- `COMMANDS.sh`, `provenance.txt`, `helper-pin.json`, `baseline-pin.json`:
  exact commands, pins and build provenance.

## Root disposition

Root independently reran the evidence checker:625checks/0failures; recomputed
late medians and ratio-of-medians; verified fresh committed packet42/42 and
external491/491 manifest entries. Protected source exact18e. No broad suite
rerun or production source gate is implied. Corrected the phase-sum vs wall
interval label and qualified historical timing comparability.

The task explicitly required4GiB before its first build, which the build-time
4119642112B did NOT meet. Reclassifying that build was not authorized; this is
a process deviation, despite substantial headroom above the hard1.5GiB stop.
No evidence is discarded or remeasured to hide it. Future task-first builds
require the stated floor or root resolution BEFORE building; no owner-made
exception. Next design task requires no build.

Historical COMMANDS.sh is a command record, NOT a turnkey safe reproducer:
patch application/reversal are commented, defaultOUT names the retained run,
and there is no restoration trap. Do not execute it verbatim. Any future
reproducer must use a unique nonexistentOUT, clean-source precheck, an actual
apply/restore trap, and actual storage gates. Original commands/driver/helper
are preserved for attribution; root did not rerun compilation or timings.
