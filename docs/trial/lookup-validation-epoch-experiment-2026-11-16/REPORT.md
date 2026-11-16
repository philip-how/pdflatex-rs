# Duplicate-lookup validation attribution — test-only experiment

Actual UTC 2026-11-16. Docs/evidence only. Base
`deed58be695c31365e98f378e5cfd48b50bf975a`, reviewed source
`35b1c2c02cf8bfa34f0382f867d8f12e5fda29ff`, crates tree
`1d04032fdb2a093a0d6be03b6ad27a04de30d49e`, retained format
`a527f09a4bfdee2c0bcd1457912932d1ccbda9d9ec64d3481dd37c91fa78eaea`.
No production API, guard, policy, format or ordinary CLI change. The temporary
taps and harness were reverted; the protected crates/scripts/bench/Cargo/vendor/
.cargo diff is **empty**. No PR, main/trial/sibling push, manager/PLAN edit, new
worktree, Arena or model review was used.

## Decision

**STOP at attribution.** No epoch-local lookup prototype, no optimization and no
paired timing campaign were built. Exact duplicate external lookup requests are
real (`54.8%` of hyperref page-1 lookups, `41.2%` of 02010 page-25 lookups), but
the complete gross removable lookup cost is only `0.674 ms` per hyperref
validation and `1.291 ms` per 02010 page-25 validation. Even a check-free,
zero-cost reuse at admission **and** commit reaches only `1.348 ms = 4.34%` of
the reviewed `31.078 ms` hyperref branch e2e, below the predeclared `>= 5%` leg.
Keeping the mandated per-event canonical/identity/compare checks lowers the
ceiling to `0.562 ms`/`0.908 ms` per validation (`3.61%`/`2.58%`, page-25
`1.815 ms < 2 ms`). There is no credible useful ceiling, so no threshold rescue
or replica was attempted.

The measured next seam is **replaying external source-file content and line
translation**, not duplicate lookup resolution: `split_lines` alone is
`3.193 ms` page-25 and `3.434 ms` hyperref per validation, plus `0.839`/`0.945 ms`
for the translated-lines hash, paid at admission and again at commit.

## Scope and method

- Two actual reviewed rows: hyperref AfterFirstShipout (page 1, pass-1 aux/out,
  PNG/JPEG/imported PDF) and 02010 AfterShippedPages(25) (27-page warm-aux
  fixture). The page-25 row uses the compiled progressive boundary already in
  the reviewed source; no test-only page enum patch was used. The same compiled
  path would serve both baseline and candidate, so no test-only boundary
  difference is introduced.
- One persistent tracked `Session` and one immutable snapshot per row. The
  actual fixture edit was written after capture; admission ran the real
  `admit_main_suffix_edit` with all existing guards.
- Attribution build: separate release libtest with `--cfg lrs_measure_taps`.
  Every site is counted and timed with a scoped `Instant` tap; the plain build
  compiles the same wrappers to no-ops. Three tap runs and three plain runs,
  CPU 3, serial release, fixed clock `946684800`, captured terminal, closed
  stdin, `SOURCE_DATE_EPOCH=946684800 FORCE_SOURCE_DATE=1 TZ=UTC LC_ALL=C`,
  TinyTeX on PATH, canonical target only, `CARGO_INCREMENTAL=0 -j1
  TMPDIR=/var/tmp`.
- Admission is measured once per run; `validate_readset` is then replayed five
  times read-only on the same admission. Medians are over the 15 validation
  passes or over 3 run medians as labelled. This slice does **not** run
  instantiate, continuation, commit, artifacts or terminal comparison; it makes
  no output-exactness or end-to-end timing claim.

### Ledger shape (one capture; deterministic)

| row | entries | lookups | unique exact | duplicate | source opens / external | reads | stats | openin | output writes | hashed bytes |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| hyperref page 1 | 654 | 124 | 56 | 68 | 41 / 40 | 10 | 60 | 0 | 416 | 1,488,794 |
| 02010 page 25 | 8,693 | 294 | 173 | 121 | 63 / 62 | 139 | 56 | 12 | 8,127 | 3,145,031 |

Exactly one external source path repeats in each row (`main.out` twice;
`umsa.fd` twice); source replay is almost entirely per-file work, not duplicate
work. Page-25 reads have 43 duplicate-target events out of 139 (20 groups; e.g.
`8r.enc` eight times, `ptmr7t.tfm`/`ptmr8r.tfm`/`utmr8a.pfb` five times), but
file-content hash memoization is outside this brief and was not implemented.

## Measured site attribution

Median ms per validation over three tap runs (five validation passes each).
Child rows are nested inside their total; small unlisted residuals are loop,
dispatch and allocation work.

| site | hyperref ms | 02010 p25 ms |
|---|---:|---:|
| **validate_readset total** | **8.284** | **11.978** |
| resolver config/DB revalidate | 0.386 | 0.405 |
| local baseline revalidate | 0.087 | 0.086 |
| **observation replay (derived)** | **7.811** | **11.487** |
| └ Lookup total (124 / 294 calls) | 1.445 | 3.293 |
| &nbsp;&nbsp; local readable check | 0.140 | 0.339 |
| &nbsp;&nbsp; byte-name variants | 0.000 | 0.000 |
| &nbsp;&nbsp; Kpse find (101 / 290 calls) | 0.751 | 1.445 |
| &nbsp;&nbsp; found readable check | 0.138 | 0.401 |
| &nbsp;&nbsp; canonicalize (110 / 258 calls) | 0.383 | 1.032 |
| &nbsp;&nbsp; target/origin compare | 0.004 | 0.010 |
| └ SourceOpen total (41 / 63 calls) | 5.671 | 5.227 |
| &nbsp;&nbsp; identity stat | 0.030 | 0.046 |
| &nbsp;&nbsp; file read | 0.297 | 0.278 |
| &nbsp;&nbsp; raw SHA-256 | 0.537 | 0.508 |
| &nbsp;&nbsp; **split_lines** | **3.434** | **3.193** |
| &nbsp;&nbsp; translated-lines SHA-256 | 0.945 | 0.839 |
| └ Read total (10 / 139 calls) | 0.646 | 2.702 |
| &nbsp;&nbsp; identity stat | 0.007 | 0.107 |
| &nbsp;&nbsp; bytes | 0.067 | 0.480 |
| &nbsp;&nbsp; whole SHA-256 | 0.286 | 1.052 |
| &nbsp;&nbsp; result SHA-256 | 0.284 | 1.044 |
| └ Stat total (60 / 56 calls) | 0.047 | 0.044 |
| └ OpenInput total (0 / 12 calls) | 0.000 | 0.173 |

Observation replay shares: for hyperref, source-open `72.6%`, lookup `18.5%`,
read `8.3%`, stat `0.6%`; for page 25, source-open `45.5%`, lookup `28.7%`,
read `23.5%`, openin `1.5%`, stat `0.4%`. Lookup resolution is not the dominant
replay cost in either row, and the largest single child is `split_lines`.

## Exact duplicate lookup keys

The exact key is `(request bytes, format, expected origin, canonical target,
absence)`. In both rows this key is byte-identical to grouping by
`(request, format)` alone: no request/format pair was observed with a different
origin, target or absence. All duplicate events are therefore exact duplicates,
not merely spelling aliases.

| row | lookups | unique exact | duplicate events | gross duplicate ms/pass | strict removable ms/pass | retained duplicate canonicalize ms/pass |
|---|---:|---:|---:|---:|---:|---:|
| hyperref page 1 | 124 | 56 | 68 (54.8%) | 0.674 | 0.562 | 0.216 |
| 02010 page 25 | 294 | 173 | 121 (41.2%) | 1.291 | 0.908 | 0.444 |

"Gross" removes the entire measured duration of every duplicate lookup event.
"Strict" removes only the duplicate local readable check, Kpse find and found
readable check; it retains one canonicalize, target/origin compare and identity
fact per event, as required. Duplicate composition: hyperref `46` database,
`16` local, `6` true absence; page 25 `109` database, `2` local, `10` true
absence. There are `87` database/`23` local/`14` absence lookups in hyperref and
`254` database/`4` local/`36` absence in page 25; the byte-name variant path was
never entered (no non-UTF-8 request in these rows).

The fresh `Kpse` memo view shares the immutable config/database baseline and
starts with empty `elements_cache`, `disk_scan_cache` and `listings`. Within one
validation it caches search-path expansion, recursive directory scans and
directory listings, but there is no per-`(request, format)` result cache:
a repeated database lookup still repeats the element loop, database search and
candidate `access`/stat. This is visible in the event data: first-of-group
lookups average `14.71 µs` (hyperref) / `12.60 µs` (page 25), duplicates
`9.91 µs` / `10.67 µs`. The memo already makes duplicates `32.6%` cheaper for
hyperref and `15.3%` cheaper for page 25; a result cache would remove only the
remaining `~10–11 µs` per duplicate, before key construction and retained
checks.

## Ceiling versus the predeclared keep bar

The admission readset and the commit guard replay the same captured
observations; the factor of two below projects the same replay to commit. Commit
was not independently measured in this slice, and its late lookups/resources
are additional, so this is a generous projection of the removable readset work.
Percentages use the prior reviewed branch-e2e references (`31.078 ms` hyperref
AfterFirstShipout; `70.459 ms` 02010 page 25), not a new timing campaign.

| row | gross x2 ms | gross x2 % e2e | strict x2 ms | strict x2 % e2e | predeclared leg | result |
|---|---:|---:|---:|---:|---|---|
| hyperref page 1 | 1.348 | 4.34% | 1.123 | 3.61% | >= 5% e2e | **miss before checks** |
| 02010 page 25 | 2.581 | 3.66% | 1.815 | 2.58% | >= 2 ms absolute | **miss after checks** |

No control-regression leg was run because the primary bar already failed; no
replica, no threshold rescue and no prototype were attempted. The gross
page-25 figure would only clear its leg in a model where resolution itself is
free and every duplicate canonical/identity check is discarded, which the brief
forbids.

## Actual next seam

Measured retained replay, per validation:

| component | hyperref ms | share of validate | 02010 p25 ms | share of validate |
|---|---:|---:|---:|---:|
| source read + raw hash + line split + line hash | 5.213 | 62.9% | 4.818 | 40.2% |
| Read content + two content hashes | 0.637 | 7.7% | 2.576 | 21.5% |
| lookup resolution + canonical/compare | 1.445 | 17.4% | 3.293 | 27.5% |
| resolver + local baseline | 0.473 | 5.7% | 0.491 | 4.1% |

- **Primary seam: external source translation replay.** `split_lines` is
  `3.193–3.434 ms` and its translated-lines hash `0.839–0.945 ms` per
  validation, for about `0.91–0.97 MB` of external source across `40–62` opens.
  This is retained per-file work, not duplicate work, and it is paid at
  admission and commit: `8.758 ms` per hyperref edit (28.2% of its
  `31.078 ms` e2e) and `8.064 ms` per page-25 edit (11.4% of its
  `70.459 ms` e2e). A
  future experiment could test either a faster identical-output line
  derivation/hash implementation, or a reviewed derivability argument that
  skips re-splitting only when the actual raw SHA-256 and captured translation
  inputs match. The latter changes validation logic and needs its own design,
  exactness gates and review; this task did not design or test it.
- **Secondary hypothesis: duplicate content hashing on non-Range reads.** For
  whole-file reads the `whole_sha256` and `result_sha256` are hashes of the same
  bytes; page-25 pays `2.096 ms` per validation across both, hyperref `0.570 ms`.
  A single digest compared against both expected fields would preserve both
  facts, but the retained inventory did not record `ReadMode`, so this remains a
  hypothesis, not a measured safe win.
- **Not the next seam: duplicate lookup resolution.** Even the gross ceiling is
  below the hyperref bar and the strict ceiling is below the page-25 bar.
- The page-25 fixed admit + instantiate + commit block (`~37.8 ms` in the prior
  reviewed measurement) is now larger than continuation (`32.3 ms`), so
  reducing retained replay is directly relevant to the absolute page-25 path;
  that is a separate hypothesis, not a claim of this experiment.

## Tap overhead and output neutrality

Admission medians, three tap runs versus three plain runs: hyperref
`8.572` vs `8.572 ms` (0.0%); page 25 `14.965` vs `14.715 ms` (+1.7%, with the
plain page-25 run 3 admission at `16.103 ms`; plain runs 1–2 were `14.715` and
`14.590 ms`). Validation medians: hyperref `8.284` vs `8.308 ms` (−0.3%);
page 25 `11.978` vs `12.047 ms` (−0.6%). The taps do not measurably inflate
these paths, but this is six short runs on one host, not a formal
non-interference proof. Because no commit was run, no artifact/terminal
neutrality claim is made; the tap build is a separate attribution build and its
absolute times are not used as production timings.

## Limitations

- One machine, CPU 3, warm cache, three attribution runs of five validation
  passes each, two fixtures and one edit location. Absolute times drift with
  host load; outliers are retained in the raw TSVs (`plain3` page-25 admission
  `16.103 ms`; two `taps2` hyperref validation passes at `8.95/8.91 ms`).
- Admission readset validation only. Commit, instantiate, continuation and
  publication were not run; the factor-of-two commit projection assumes the same
  readset replay. Late lookups/resources are extra commit work and were not
  included.
- Event-level durations are correlated with allocator and host state; nested
  child totals need not sum exactly to the parent. The per-event gross estimate
  uses the tap build's event durations; the strict estimate multiplies
  per-call site means by duplicate counts.
- Tap overhead is bounded by the six-run comparison above, not proven zero.
  No uninstrumented end-to-end branch sample, exactness campaign, second edit or
  negative matrix was run because the ceiling stopped the experiment.
- No full native suite, corpus, reference or format campaign was rerun. The
  reviewed accounting remains `699 passed / 0 failed / 66 ignored`, schema 33;
  corpus remains `106` full passes plus accepted `14505` reference bug
  (strict FAIL) and `08149` compare-budget NOVERDICT, font-six-only deferral.
  No source GO, editor, speed, corpus, parity or final-Sol claim follows; no
  final Sol review was run for this reverted research.
- No race-free filesystem, crash-atomic publication or whole-distribution
  fingerprint claim. No within-epoch memo was implemented, so no new
  point-in-time/race model is asserted.

## Provenance and storage

- Temporary patch:
  [`instrumentation/instrumentation.patch`](instrumentation/instrumentation.patch)
  SHA-256 `7e3998091ea9c4e38e1e074c8f0c51eb4acdf94f69baabab13b897ffa89a5053`;
  it adds only the tap module and the measurement harness, plus tap call sites.
- Frozen helpers, outside the bundle:
  `/var/tmp/lrs-lookup-validation-2026-11-16/helpers/lrs_vm-libtest-lookup-taps`
  (9,219,408 B, SHA-256 `1f585d42bb5ba0abbd197ab81afee138a8be2772fa1f09c01845ffa513fba0b3`)
  and
  `/var/tmp/lrs-lookup-validation-2026-11-16/helpers/lrs_vm-libtest-lookup-plain`
  (9,195,904 B, SHA-256 `de6f48cd099ac99dd727391b0de4ec215e6cd7020a87c4d0d8842e23942a159b`).
- Raw evidence: three tap runs and three plain runs under `evidence/`, including
  complete observation inventories for the primary taps/plain runs and all
  site/duplicate TSVs. `scripts/analyze.py` regenerates `evidence/analysis.txt`;
  `scripts/run.sh` reproduces the builds and runs. Only the canonical target was
  used; no target, format, helper or source deletion occurred.
- Free space was `3,871,084,544 B` (~3.60 GiB) before the first build and
  `3,829,727,232 B` (~3.57 GiB) after the runs and scratch removal, above the
  1.5 GiB stop line but below the brief's expected ~4.1 GiB headroom. No format
  rebuild or new target was made; the net change was about 41 MB of build
  artifacts.
- The scratch run directories were removed after evidence extraction; the
  source tree was restored, and `MANIFEST.sha256` excludes itself and is checked
  from the actual retained bytes by `scripts/verify_evidence.py`.
