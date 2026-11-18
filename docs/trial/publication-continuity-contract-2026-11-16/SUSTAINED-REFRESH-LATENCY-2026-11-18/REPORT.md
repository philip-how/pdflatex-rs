# Sustained repeated-generation refresh: exactness and continuous cost

Actual UTC start 2026-11-18T04:04Z; build 04:18–04:21Z; retained run
04:21:25–04:21:51Z; packet 04:30Z. Freeze/cap 05:45Z. Status: **COMPLETE,
descriptive measurement only**. No production source, API, policy, guard,
cadence or selector change was retained. Protected source was restored to
exact accepted `41cc4554d22dbd793dc1fecab4f939ceb37da9df` / crates
`475c6a7c95fa465717e14f961f71ddf933defe3e` before the docs commit.

Governing document read in full: `../ROOT-SUSTAINED-REFRESH-LATENCY-PLAN.md`.
Accepted suite facts supplied, not rerun: 834 passed / 0 failed / 66 ignored /
25 sections / schema 33.

## Question

Does sustained repeated-generation early/late editing retain exactness and a
useful continuous publication wall, or do copy, validation, ledger and budget
costs grow from generation to generation? One retained real 2401.02010 paper,
warm aux, fixed clock, CPU 3, warm cache, serial.

## Method (frozen in `PRE-DECLARED.md` / `edits.tsv`)

Two independently initialized persistent contexts A and B, each copied once
from the pinned baseline under the same fixed-clock FieldSensitive +
continuity profile, format and resolver. Each starts one original owner and a
capacity-4 retention pool, captures EndPreamble/10/20/25 and publishes P0
(head 1). Nine cycles; cycles 1–2 warmups, cycles 3–9 measured. Every cycle
writes early line 178 (`classical→classic01`, then `classic01→classic02` …
`classic08→classic09`) then late line 1520 (`variety→varie01`, then
`varie01→varie02` … `varie08→varie09`), same declared bytes in both contexts,
counterbalanced A/B by cycle. No retry, rescue, reset, deletion, mtime repair,
reseed, aux settling or threshold change; every row/pair/outlier is retained.

Both contexts performed the first early refresh and promoted g1. From cycle 2,
A deliberately never refreshed again (control policy only; the API permits it),
while B refreshed at every early pass and promoted g2…g9. Every B staged set
captured the derived preamble immediately while the branch was still paused,
then actual page 10/20/25 (cap 4 total). A's changed line-178 prefix invalidates
its g1 page captures from cycle 2, so A falls back to its g1 preamble for both
the early and late passes. Actual selection was recorded, not assumed.

Continuous wall: source write → explicit request → select including every
admission attempt → instantiate → continue/stage → artifact getter + terminal
snapshot → scalar diagnostics → commit including VM drop → promotion including
old-pool drop. The oracle was copied before each wall and compiled only after
it, with only the actual admitted current `main.tex` copied into the saved
prepass inputs. No inventory, hash dump, evidence write, oracle compile or wait
was inside a wall. Phase sums are not wall latency; residual is reported.
Capture timings are the actual production `capture_staged` (late
closure/source proof/full line bank/hash/deep clone), not a copy-only measure.

All times in this report are milliseconds; raw TSV/JSONL retain nanoseconds.
**Cycles are sequential different generations, not independent repeats.**

## Exactness and controls (actual)

- Independent checker: **1832 checks / 0 failures** on the raw run, and the
  same 1832/0 on the external archive copy.
- Every pass matched its own PREPASS ordinary oracle on full artifacts,
  terminal, status/pages, complete published union/bytes, source hash and
  committed bytes. A/B produced identical artifacts/terminal/PDF for the same
  source in all 18 corresponding pass pairs.
- Warm aux before and after every pass: exactly 9160 B / SHA256
  `d34aa778f18810919300ab5116623fa07f2dd6d4a297e942b045b99c69cffaca`; no reset
  or settling.
- 19 distinct PDFs per context (P0 + 18 edits), final head 19, generation A=1
  and B=9, pool length 4 after every promotion, staged set consumed.
- Write-through output inodes, run-directory identity and `main.tex` inode were
  retained across all passes; every result row was `Current`.
- Selected-capture matrix matched the declaration exactly: c1 early g0
  preamble (4462/130, head 0, epoch 1); c1 late g1 page25 (92553/1510, head 1,
  epoch 2); B early i>1 g(i−1) preamble (head 2i−3, epoch 2i−2); B late i gi
  page25 (head 2i−1, epoch 2i); A c2+ g1 preamble for both passes (head 1,
  epoch 2). Throttled admission is included in the wall.
- External same-canonical symlink alias mutation: refused
  `ReadsetChanged(... LookupPathChanged ... repeat-seed)`, head 1→1, outputs
  unchanged, owner `Current`.
- Taps-on/off lockstep produced identical artifact/terminal/published digests.
- Wall residual ranged ~7.8–10.2 µs for non-refresh passes and ~0.38–0.40 ms
  for B refresh passes (largest in the first early refresh); no phase sum is
  presented as wall.

## Sustained early and late walls

Measured n=7 per context (cycles 3–9), median with min–max. The all-nine
warmup-inclusive scope is shown separately and is not substituted for n=7.

| wall (ms) | A control | B refresh |
|---|---:|---:|
| **early, measured 7** | **262.803** (261.764–273.053) | **288.455** (287.596–299.530) |
| early, all 9 incl. warmups | 262.803 (261.764–303.658), sum 2415.876 | 288.455 (286.355–299.530), sum 2620.210 |
| **late, measured 7** | **264.601** (263.965–279.242) | **74.538** (73.995–74.668) |
| late, all 9 incl. warmups | 264.601 (73.331–279.242), sum 2214.107 | 74.538 (73.995–74.668), sum 669.823 |

- Late A cycle 1 is the 73.331 ms outlier in the all-nine set: A had just
  promoted g1 and selected its page25 once. From cycle 2 every A late pass
  selects the g1 preamble and runs ~264 ms. That one fast control sample is
  retained but not used as a control median.
- Measured paired medians (per-cycle A/B differences): early **+26.169 ms**
  (B costs more), late **−190.367 ms**, total per cycle **−164.951 ms**. The
  marginal median differences are +25.652, −190.063 and −164.951 ms; the pair
  and marginal statistics are reported separately and are not interchangeable.
- B's measured late wall is **74.538 / 264.601 = 28.2%** of A's. The extra
  early cost is recovered by the first late edit in the same cycle
  (26.169 / 190.367 ≈ 0.14 late edits descriptively; no general break-even
  claim).

### Actual per-cycle walls (ms; cycles 1–2 warmups)

| cycle | class | early A | early B | late A | late B | A total | B total | B−A total |
|---:|---|---:|---:|---:|---:|---:|---:|---:|
| 1 | warmup | 303.658 | 291.123 | 73.331 | 74.405 | 376.989 | 365.528 | −11.461 |
| 2 | warmup | 262.611 | 286.355 | 265.309 | 74.615 | 527.920 | 360.970 | −166.951 |
| 3 | measured | 261.980 | 297.927 | 264.601 | 74.234 | 526.581 | 372.161 | −154.420 |
| 4 | measured | 261.764 | 287.933 | 274.259 | 74.134 | 536.023 | 362.067 | −173.956 |
| 5 | measured | 273.054 | 287.596 | 264.163 | 73.995 | 537.216 | 361.591 | −175.625 |
| 6 | measured | 262.597 | 292.948 | 263.965 | 74.668 | 526.562 | 367.616 | −158.946 |
| 7 | measured | 263.672 | 299.530 | 279.242 | 74.538 | 542.915 | 374.068 | −168.847 |
| 8 | measured | 263.736 | 288.343 | 264.012 | 74.612 | 527.748 | 362.955 | −164.793 |
| 9 | measured | 262.803 | 288.455 | 265.226 | 74.623 | 528.029 | 363.078 | −164.951 |

Cumulative measured 7 cycles: A **3725.073 ms**, B **2563.535 ms**, B lower by
**1161.538 ms (31.2%)**. All nine actual cycles: A 4629.983 ms, B 3290.033 ms,
B lower by 1339.949 ms. The cycle-1 A late advantage is included in the
all-nine cumulative figure and clearly labeled; the measured-seven figure
starts after both warmups.

## Growth across generations

B early fixed/staged phases, cycle 1 → cycle 9 and measured median (n=7):

| phase (ms) | c1 | c9 | measured median |
|---|---:|---:|---:|
| select / admissions | 7.838 | 7.898 | 7.861 |
| instantiate | 4.790 | 5.067 | 5.042 |
| continue (to page 25) | 220.656 | 217.142 | 216.890 |
| capture derived preamble | 4.980 | 4.988 | 5.076 |
| capture page10 | 7.196 | 7.546 | 7.245 |
| capture page20 | 7.724 | 7.532 | 7.716 |
| capture page25 | 7.950 | 7.806 | 7.905 |
| commit (incl. VM drop) | 15.842 | 15.976 | 16.034 |
| promote (incl. old pool drop) | 13.673 | 14.025 | 14.071 |

B late: select 14.119→14.138 (median 13.735), instantiate 7.503→7.503 (7.573),
continue 32.333→32.235 (32.259), commit 20.344→20.626 (20.660). A late: select
13.432 at cycle 1 (page25) then 7.809 at cycle 9 (preamble fallback); continue
32.025 at cycle 1 then 235.684 at cycle 9. That step change is the control
policy's fallback, not generation growth.

Capture, promotion, admission and commit costs are flat across g1–g9 within
these runs. The dominant sustained B cost is the early full-document
continuation (~217 ms of ~288 ms); the late pass is mostly typesetting from
page 25 (~32 ms) plus ~42 ms fixed admission/instantiate/commit.

Artifact/terminal getter and scalar diagnostics are separate reported phases
but are included in every wall: artifact ≈0.02 ms and diagnostics ≈0.0004 ms,
with source write ≈0.07 ms and request ≈0.003 ms. Residuals were 7.8–10.2 µs
for non-refresh passes and 0.38–0.40 ms for B refresh passes; no phase sum is
substituted for the wall.

## Scalar diagnostics and budgets (actual, not growth claims)

Across all 36 edit passes the recorded values were constant unless noted:

- ledger entries **9768**; ledger hashed bytes 3,739,987–3,739,990 B.
- late resources **44**; late lookups **120**; late lookup bytes **1112**;
  scalar probes **4**; late hashed bytes **1,297,964**.
- resource-hash cap remaining **267,137,492 B** of the 268,435,456 B (256 MiB)
  budget; lookup cap remaining **1,047,464 B** of 1,048,576 B.
- token-list length 0; PDF object slots **218**; TeX fonts **125**; live nodes
  1375–1377.
- Witness fixed shape: `OriginalOpen{6}` on the original preamble selection and
  `DerivedFromEdit{13}` on every derived selection, with parent generation
  advancing 0→8 and admitted raw length 101568 / line count 1737 constant.
  This is a fixed-shape count, not an O(1) VM or global-RSS claim.

No resource/lookup/scalar/ledger budget grew across the nine generations in
this workload. Cumulative caps are reported as results, not limit adjustments.

## What the numbers say

For this paper, host and fixed workload, sustained refresh retained exactness
through nine generations and kept both the late wall (~74.5 ms) and the capture,
promotion, admission and ledger diagnostics flat. The control's one-promotion
advantage lasted exactly one late edit; without refresh, the next early edit
invalidated its page captures and every later edit paid the ~264 ms preamble
fallback. The sustained path costs about +26 ms on each early pass and saves
about 190 ms on each late pass, netting about 165 ms per cycle from warmup 3
onward. The remaining late cost is no longer dominated by refresh bookkeeping:
~42 ms of the ~74.5 ms is fixed select/instantiate/commit.

Coverage limits: one real paper, one host, warm cache, serial one-job, fixed
clock; nine sequential generations; n=7 measured cycles per context. The
ordinary oracle is a same-process fresh ordinary `Session`, never pdfTeX or a
fresh CLI, and its ~380 ms is reported separately, not as latency. No public
speed, editor, pdfTeX, parity, corpus or source-GO claim follows.

## Ranked next work (one, from these measured facts)

1. **Split the fixed refreshed late-edit cost.** In the measured refreshed
   path, select+instantiate+commit is ~42.0 ms of the 74.5 ms late wall (56%),
   while the page25 continuation is ~32.3 ms; capture/promotion growth is flat.
   A test-only sub-phase measurement of the page25 admission/replay, the
   instantiate clone, and commit/write-through could identify whether the fixed
   cost is admission hashing/validation or publication I/O. This is a
   measurement of the existing path, not a proposed optimization; no change is
   authorized.

No automatic next stage.

## Run history, deviations, storage

- One retained run `final1`; no measured sample dropped, retried or
  threshold-rescued. Development did not rerun the workload.
- The driver is one temporary crate-private test module plus a test-only
  `EditGuard` scalar accessor; `driver.patch` is the exact patch. The accessor
  reads existing private counters and changes no production behavior. Protected
  source was restored and `git diff --quiet -- crates` / exact `41cc` verified.
- Storage: before build 4,707,127,296 B free; after build 4,711,997,440 B;
  before run 4,700,606,464 B; after run 4,642,271,232 B. Comparable prior
  build+run delta was ~170 MB net; no cleanup, duplicate target or 1.5 GiB
  approach. Canonical target only, serial `-j1`, `CARGO_INCREMENTAL=0`,
  `TMPDIR=/var/tmp`.
- No full suite, corpus, reference, format rebuild or negative campaign was
  run. Genuine format untouched. Frozen accepted helper untouched.

## Evidence map

- `PRE-DECLARED.md`, `edits.tsv`, `timings.tsv`, `pairs.tsv`, `summary.json`, `setup.tsv`, `captures.tsv`, `STORAGE.txt`,
  `verification.txt`, `verification-archive.txt`, `identity.txt`, `run.log`.
- `driver.patch`, `helper-pin.json`, `test-list.txt`, `provenance.txt`,
  `COMMANDS.sh`, `MANIFEST.sha256`.
- Full actual artifacts, prepass/durable facts, oracles, controls and logs:
  `/var/tmp/lrs-sustained-refresh-2026-11-18/final1/`; external archive
  `/home/philip/.cache/latex-rs-tmp-archive-2026-11-14/opencode/sustained-refresh-latency-2026-11-18/`
  with its `EVIDENCE-MANIFEST.sha256`.
