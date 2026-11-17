# Refresh overhead during a required early edit and next-edit recovery

Actual UTC 2026-11-17 20:07Z start; retained execution 20:34:54Z–20:35:10Z;
packet 20:39Z. Tuesday paid window (outside weekday 01–04/06–10 UTC). Budget
90–120 min, cap 150, absolute stop 22:45Z. Status: **COMPLETE, descriptive
measurement only**. No production source, API, policy, guard or schema change
was made or retained. Protected source was restored to accepted
`fc4cfa5730a540d51a5e044aef74f7b57255d323` before the docs commit.

Governing document read in full:
`../ROOT-REFRESH-LATENCY-PLAN.md`. Accepted inputs (not rerun here): base
`68f853c14af1651d9c2d177084ce83ed2267d883`, crates tree
`34e9563d1e1cfae064061d9ffe2638d34ce18989`, 823/0/66/25 sections/schema 33.

## Question

On the retained real 2401.02010 warm-aux paper, what does an explicit staged
refresh during a mandatory early edit cost, and what is the measured benefit
for the subsequent late edits? Also: how long until requested page 1 is
shipped in the VM (explicitly **not** rendered preview/affected-page/editor
latency).

## Method (frozen before execution, see `PRE-DECLARED.md`)

Two independently initialized persistent contexts copied once from the pinned
baseline, same fixed-clock FieldSensitive + continuity profile, same format:

1. One original owner, one capacity-4 pool, manual EndPreamble/10/20/25
   captures, P0 publication (head 1). Both contexts produced byte-identical P0
   artifacts, PDF and warm aux (`d34aa778...`).
2. Early line-178 `classical → classic01` (same length, exact declared bytes).
   A (control): select old preamble, page-1 pause, finish, commit. B (refresh):
   select old preamble, stage derived EndPreamble while the initial branch is
   still paused there, common page-1 pause, continue 10/20/25 staging each
   (4 staged, cap 4), finish, commit, promote the seal.
3. Nine successive late line-1520 `variety → varie01…09` revisions per context
   (2 warmups + 7 measured), same indices, order A→B on odd edits and B→A on
   even edits. No reset, deletion, mtime repair, reseed, aux settling, retry or
   threshold rescue.
4. Optional descriptive second early edit in B only: `classic01 → classic02`;
   the derived preamble must remain a valid fallback and a second staged
   generation must refuse; then normal exact completion without promotion.

The retained execution is `final1` of the frozen helper, one run, no dropped
sample. Development executions `dev2`–`dev6` and their partial failures are
retained under `/var/tmp` and are not used for reported numbers.

### Continuous wall boundary

Before each pass, the actual PREPASS bytes + metadata were copied to a separate
oracle staging directory and the oracle was **not** compiled. One wall timer
then covered only: source write → explicit request → `select` (including every
attempted admission) → instantiate → continue/capture → artifact getter +
terminal snapshot → commit → promotion. No inventory, hash dump, evidence
write, oracle compile or diagnostic pause was inside the wall. After the timer,
only the actual admitted current `main.tex` bytes + metadata were copied into
the saved prepass oracle inputs; every other oracle file remained at its
PREpublication bytes and metadata. The ordinary clean oracle was compiled after
the wall, in a separate directory, and compared on the complete in-memory
artifact set, terminal, status/pages, the full actual published union/bytes and
the oracle's committed bytes.

Reconciliation: every timed row's accounted segments are ≤ wall total, with
residual 1.5–389 µs (largest in the one B early row, which includes staged
deep-clone work); the tables report wall total and phases separately. **Phase
sums are not wall latency.**

## Early edit: actual refresh cost

All values ms, one descriptive sample per context. Wall boundaries exclude the
ordinary oracle (381 ms class) which ran after each wall.

| phase | A no refresh | B refresh |
|---|---:|---:|
| source write | 0.064 | 0.069 |
| explicit request | 0.003 | 0.004 |
| select / all admissions | 7.656 | 7.678 |
| instantiate | 4.630 | 4.579 |
| continue (pre→page1→10→20→25→finish) | 232.542 | 219.823 |
| staged capture: preamble | — | 4.705 |
| staged capture: page10 | — | 7.001 |
| staged capture: page20 | — | 12.794 |
| staged capture: page25 | — | 13.712 |
| begin staged | — | 0.002 |
| artifact getter + terminal | 0.028 | 0.021 |
| commit (incl. VM drop) | 15.699 | 15.241 |
| promote (incl. old-pool VM drop) | — | 13.264 |
| **continuous wall** | **260.631** | **299.261** |
| **requested page1 shipped in VM offset** | **32.275** | **37.283** |

Measured early refresh overhead: **+38.630 ms** (+14.8% of the A early wall),
while the total staged-capture work was 38.213 ms and promotion 13.264 ms; B's
continuation was 12.719 ms shorter in this single sample, so the net wall
difference is the defensible number. Page-1 shipped-in-VM was 5.008 ms later in
B. No preview image or output bytes exist at that pause.

## Late edits after the early publication

Measured n=7 per context (edits 3–9), medians with min/max in `summary.json`
and raw per-edit phases in `timings.tsv` / `pairs.tsv`.

| wall/phase (median ms) | A no refresh | B refresh |
|---|---:|---:|
| source write | 0.068 | 0.067 |
| explicit request | 0.003 | 0.003 |
| select / all admissions | 7.762 | 13.214 |
| instantiate | 4.697 | 7.109 |
| continue | **235.174** | **31.726** |
| artifact getter + terminal | 0.026 | 0.026 |
| commit (incl. VM drop) | 15.896 | 20.113 |
| **continuous wall total** | **263.859** (262.243–269.633) | **72.318** (71.861–72.697) |
| selected capture | preamble 4462 B / line 130 / gen 0 | promoted page25 92553 B / line 1510 / gen 1 |

Median saving per late edit: **191.137 ms** (B uses 27.4% of A's wall). Every
pair, including the two warmups, has the same direction and a similar gap:
191.14, 189.23, 189.94, 190.55, 191.16, 197.16, 191.42, 191.54, 190.83 ms.
The B fixed costs are higher than A's — select 13.214 vs 7.762, instantiate
7.109 vs 4.697, commit 20.113 vs 15.896 (the promoted page25 admission/replay
and its fixed work) — but continuation falls by 203.448 ms.

Summed over the seven measured pairs the saving is **1342.606 ms**; over all
nine actual edits it is **1722.969 ms**. Early-publication plus all nine late
edits cost **2633.723 ms (A)** versus **949.383 ms (B)**, a net
**−1684.339 ms**. The early refresh overhead is recovered by the **first**
late edit (break-even ≈ 0.20 late edits at the measured median).

These are continuous source-write-to-publication walls. They do not include the
required ordinary oracle, and no phase sum was substituted for a wall.

## Correctness and controls (actual, not supplied)

- Independent checker: **447 checks, 0 failures** (`verification.txt`).
- Every pass matched its own PREPASS ordinary oracle on in-memory artifacts,
  terminal, status/pages, the complete published union/bytes and committed
  oracle bytes; the oracle source hash equals the admitted production source
  hash on every row.
- Warm aux bytes stayed exactly `d34aa778...` across P0, early and all nine
  late passes in both contexts (measured, including each prepass copy). All 11
  PDFs per context are distinct.
- Published write-through inodes, run-directory identity and `main.tex` inode
  were retained across every publication. Head/epoch advanced 1→2 and then one
  per edit; the selected capture's id/pointer/fingerprint/world facts were
  immutable across both late series. A always selected the old preamble;
  B always selected the promoted page25 with prefix 92553/line 1510/gen 1.
- B promotion: generation 0→1, pool len 4, staged consumed, head 2, exact seal.
  No extra strong old lease was retained: selected leases were consumed by
  instantiate, and only scalar metadata was copied out.
- Optional second early edit in B: selected the derived preamble (prefix
  4462 B, generation 1); `begin_staged` refused
  `chained staged promotion is unsupported`; no staged state leaked; the branch
  finished and committed head 12 with an exact oracle (wall 274.809 ms).
- External symlink alias control: same-length external `\input` alias repointed
  from `seed-a.tex` to `seed-b.tex`; admission refused
  `ReadsetChanged(... LookupPathChanged ... repeat-seed)`, head stayed 1,
  owner stayed `Current`, durable outputs unchanged.
- Taps-on/off lockstep on the same fresh P0+early path produced identical
  artifact/terminal/published digests.

## What the numbers say

The early refresh is not free: its staged derived preamble plus 10/20/25
captures are deep clones and cost 38.2 ms, and promotion costs 13.3 ms, against
a 260.6 ms no-refresh early wall (+14.8%). But the same refresh changes every
following late edit from a full preamble restart (~235 ms continuation) to a
27-page remainder from page25 (~31.7 ms continuation), saving ~191 ms per late
edit. For this paper and workload the payback is immediate. The remaining late
edit cost in the refreshed context is mostly fixed admission/instantiate/commit
(~40.4 ms of 72.3 ms) rather than typesetting.

Coverage limits: one real paper, one host, warm cache, serial one-job, fixed
clock; one descriptive early sample per path; n=7 measured late pairs. The
ordinary oracle is a same-process fresh ordinary `Session`, never pdfTeX and
never a fresh CLI; its ~381 ms is reported separately and is not a latency
target. A requested page-1 pause is "shipped in VM", not a rendered preview,
affected page or editor promise. No public editor/API/cadence/daemon/COW/fork/
capsule/schema/settling/race/crash-atomic/speed/corpus/pdfTeX claim follows.

## Ranked next work (from these continuous costs only; no authorization)

1. **Characterize whether the full fallback set is needed.** The refreshed path
   pays 38.2 ms for staging four captures; page20 and page25 captures alone were
   26.5 ms of that. A future test-only experiment could measure early overhead
   and late selection coverage for preamble+page25 only versus the full set,
   but this run does not authorize implementation or claim a saving.
2. **Fixed refreshed-edit overhead.** Select+instantiate+commit (~40.4 ms median)
   is now 56% of the refreshed late wall; a test-only sub-phase split of the
   promoted page25 admission/replay and commit is the next measurement if
   reduced fixed cost is the goal.
3. **Repeated-generation support remains unsupported.** The second early edit
   proved the derived preamble fallback and the typed chained-staging refusal,
   which is the coverage limit this slice can report; any design requires a new
   contract, not an inference from these timings.

No automatic next stage and no production change is proposed.

## Run history, deviations, storage

- Retained: `final1` only. Development `dev2`–`dev6` exposed driver-only issues
  (output-root guard, ticket-head assertion, pre-boundary double-run, diagnostic
  snapshot on an edited branch, early-line matcher for the second edit); each
  partial run is retained, none is used for numbers. No measured sample from
  `final1` was dropped, retried or threshold-rescued.
- Deviation from the optional plan wording: the B early branch was already
  paused at its instantiated EndPreamble boundary, so the derived preamble was
  staged directly (no redundant `try_run_until`, which returned
  `AlreadyFinished` in development). This is the same production
  `begin_staged`/`capture_staged` path, not an API change.
- Storage: before the first build 4,702,707,712 B free; before the retained run
  4,570,161,152 B; after the run 4,533,768,192 B; packet copy left
  4.52 GiB free. No cleanup, duplicate target, old-source/history/proof/helper/
  format deletion, or approach to the 1.5 GiB floor. Canonical target only,
  `CARGO_INCREMENTAL=0`, serial `-j1`, `TMPDIR=/var/tmp`.
- Frozen format unchanged; frozen accepted helper unchanged; no full suite,
  corpus, reference, format build, source gate/GO, PR, main/trial/sibling push
  or manager/PLAN/root-plan edit.

## Evidence map

- `PRE-DECLARED.md`, `edits.tsv`, `summary.json`, `timings.tsv`, `pairs.tsv`,
  `early.tsv`, `setup.tsv`, `captures.tsv`, `verification.txt`.
- `raw.jsonl` (25 rows), `run.log`, `result.txt`, `identity.txt`.
- `timings/` per-pass wall TSVs; `setup/` per-context setup facts;
  `checks/` exact executed test and status.
- `driver.patch` (all temporary instrumentation and the driver),
  `helper-pin.json`, `provenance.txt`, `COMMANDS.sh`, `MANIFEST.sha256`.
- Full per-pass artifacts, prepass/durable facts, receipts, oracle copies and
  controls remain at `/var/tmp/lrs-refresh-latency-2026-11-17/final1/`;
  `EVIDENCE-MANIFEST.sha256` pins them.
