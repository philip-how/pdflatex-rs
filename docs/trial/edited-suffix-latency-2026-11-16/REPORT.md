# Reviewed private edited-suffix latency measurement

Actual UTC 2026-11-16. Docs/evidence only. Base `22425c626824b1ee516eb14b2f5d4868e081c009`
(crates tree `bd63056cc2dc0829352682e3c4704ca39bcae5ae`), reviewed source
`cf3a3f7220e1be47e7f366e1c921f4e714d978a0`, retained format
`a527f09a4bfdee2c0bcd1457912932d1ccbda9d9ec64d3481dd37c91fa78eaea`.
No production API, guard, policy, format or ordinary CLI change. The temporary
test-only measurement patch was reverted; the protected crates/scripts/bench/
Cargo/vendor/.cargo diff is **empty**. No PR, main/trial push, new worktree, or
agent was used.

## Scope

Six existing exactness fixtures, one persistent tracked Session and one immutable
snapshot per row:

| row | document | pages | images/imports | baseline |
|---|---|---:|---|---|
| plain EndPreamble / AfterFirstShipout | two-page article | 2 | none | pass-1 aux/out |
| hyperref pass 2 EndPreamble / AfterFirstShipout | genuine hyperref + PNG/JPEG/imported PDF | 2 | 2 image objects, 1 import, links | pass-1 aux/out then pass 2 |
| 02010 warm aux EndPreamble / AfterFirstShipout | retained arXiv 02010 warm-aux fixture | 27 | none | retained warm main.aux |

Edits are the existing fixture-derived edits: plain `Second page text.` →
`Second page edited text.`; case A stable-paragraph edit; case B paragraph
insertion before `\end{document}`. One additional distinct second edit was run
from the same immutable snapshot for every row. The harness reuses the existing
`snapshot_tests` template/copy/artifact helpers and the `edit_admission_tests`
fixture derivations; it adds no public API. No refusal occurred; every case
met the current private profile, so no guard was widened or bypassed. A bounded
benign local-root fanout control is reported separately.

## Method and baseline fairness

- **One persistent Session + one snapshot per measured sequence.** Session,
  attempt, boundary run and capture are one-time; nine per-row iterations reuse
  the same Session/cwd/snapshot (two warmups + seven measured). The paused owner
  stays alive; no snapshot is moved to another Session or root.
- **Immutable inputs.** Each row starts from one pass-1/warmaux template.
  Every branch/clean sample starts from the same template aux/out/image/import
  bytes, lengths and mtimes. Branch resets copy template bytes back in place, so
  inodes and mtimes are restored; an automated check compares every non-main
  entry to the captured run baseline before each admission, and main.tex is
  checked for the exact edit bytes and inode. Clean samples use a fresh
  metadata-preserving copy. There was no pass-2→pass-3 drift.
- **Same edit and clock.** Branch and clean use the same edit bytes and a fixed
  main.tex mtime. Fixed clock `946684800.0`, captured terminal, closed stdin,
  `SOURCE_DATE_EPOCH=946684800 FORCE_SOURCE_DATE=1 TZ=UTC LC_ALL=C`, TinyTeX on
  PATH, release build, canonical target only, `CARGO_INCREMENTAL=0 -j1
  TMPDIR=/var/tmp`.
- **Paired order.** For each sample the order alternates branch-first /
  clean-first; tracked and untracked clean runs are both interleaved. Process
  pinned to CPU 3; two warmups warm code and cache. Seven measured samples were
  retained, plus warmups and every guard row.
- **Expected map.** The clean edited expected map is the attempt's **in-memory**
  `artifact_bytes()` captured before commit. The oracle directory's durable
  files are not used as the expectation; after commit the durable inventory is
  verified against that in-memory map.
- **Publication.** Before commit, the finished uncommitted branch is checked
  against the exact durable baseline (all 60 branch/second-edit rows unchanged;
  `uncommitted.tsv`). After commit every expected path/size/SHA-256 is read from
  actual bytes and compared; no unexpected durable output was published.
- **End-to-end definition.** `branch e2e = admit + instantiate + continuation +
  commit/publication`. Test-only artifact capture, the immutable-baseline reset,
  and the pre-commit inventory check are reported separately and are not
  silently subtracted. One-time session/setup/run-to-boundary/capture is
  reported both alone and as a derived `/7` amortization.
- **Host interference.** run1 (13:38Z), run2 (13:44Z) and run5 (primary, 14:03Z)
  are outside root diagnostics. run3 (~13:50Z) overlapped the read-only `du`
  scan 13:48:07–13:51:23Z and is labelled; run4 (13:52Z) is after it. Repeat
  medians and branch/clean ratios are retained in `evidence/repeatability.tsv`.
  Absolute times moved with host load; within-run branch/clean ratios were
  stable (small rows 0.153–0.227, 02010 rows 0.658–0.701).

## Results — complete edited-suffix phases

Median ms, n=7 after 2 warmups, primary run5. `branch e2e` excludes reset and
test-only capture.

| row | admit | instantiate | continuation | commit | branch e2e |
|---|---:|---:|---:|---:|---:|
| plain EndPreamble | 1.025 | 2.381 | 7.601 | 3.662 | **14.604** |
| plain AfterFirstShipout | 1.625 | 2.910 | 2.285 | 3.793 | **10.597** |
| hyperref EndPreamble | 8.042 | 3.690 | 12.478 | 11.967 | **36.226** |
| hyperref AfterFirstShipout | 8.851 | 4.260 | 5.929 | 12.022 | **31.078** |
| 02010 EndPreamble | 9.775 | 3.662 | 235.656 | 16.247 | **265.522** |
| 02010 AfterFirstShipout | 12.091 | 4.477 | 214.906 | 16.765 | **248.457** |

Clean edited baselines, fresh Session per sample (median):

| row | clean Session | setup | full run | commit | untracked total | tracked total |
|---|---:|---:|---:|---:|---:|---:|
| plain EndPreamble | 23.633 | 16.943 | 21.175 | 3.448 | 66.623 | 65.287 |
| plain AfterFirstShipout | 27.392 | 16.908 | 21.096 | 3.341 | 69.154 | 70.944 |
| hyperref EndPreamble | 27.762 | 16.892 | 139.590 | 4.986 | 189.420 | 192.492 |
| hyperref AfterFirstShipout | 23.090 | 17.037 | 139.485 | 5.003 | 184.920 | 187.663 |
| 02010 EndPreamble | 24.161 | 16.973 | 330.404 | 5.273 | 378.736 | 385.453 |
| 02010 AfterFirstShipout | 23.162 | 17.024 | 329.488 | 5.226 | 375.353 | 382.716 |

Tracked vs ordinary untracked clean totals differ by −2.0% to +2.6%, with
mixed sign; this campaign does **not** establish a tracked-clean tax. The
tracked branch pays admission/commit readset validation that the ordinary
untracked clean full run does not.

Derived comparison (never subtract setup silently):

| row | branch e2e | one-time setup/capture | + one-time/7 | amortized/clean |
|---|---:|---:|---:|---:|
| plain EndPreamble | 14.604 | 58.292 | 22.932 | 0.344 |
| plain AfterFirstShipout | 10.597 | 65.241 | 19.917 | 0.288 |
| hyperref EndPreamble | 36.226 | 230.764 | 69.192 | 0.365 |
| hyperref AfterFirstShipout | 31.078 | 176.863 | 56.344 | 0.305 |
| 02010 EndPreamble | 265.522 | 200.380 | 294.148 | 0.777 |
| 02010 AfterFirstShipout | 248.457 | 170.791 | 272.856 | 0.727 |

One-time components (median ms): session 23.2–28.0, setup 16.8–17.5,
run-to-boundary 15.1–183.8, capture 2.9–7.5. The 02010 AfterFirstShipout capture
had a 7.5 ms median in the primary run; earlier scan-free runs saw 7.6–10.9 ms.
This is a one-time capture, not per-edit cost. Output reset median was
0.22–0.51 ms for plain/hyperref and 0.63/2.83 ms for the two 02010 rows (means
2.4–2.7 ms from occasional FS outliers); edit-write mean 0.03–0.23 ms. Reset is
a measurement method cost, not production work.

Same-snapshot second distinct edit (ms, one untimed row each; all exact):

| row | admit | instantiate | continuation | commit |
|---|---:|---:|---:|---:|
| plain EndPreamble | 1.071 | 2.372 | 7.861 | 3.694 |
| plain AfterFirstShipout | 1.705 | 3.296 | 2.510 | 3.839 |
| hyperref EndPreamble | 8.123 | 3.677 | 12.365 | 12.070 |
| hyperref AfterFirstShipout | 8.961 | 4.363 | 6.001 | 12.103 |
| 02010 EndPreamble | 9.946 | 3.662 | 237.529 | 16.576 |
| 02010 AfterFirstShipout | 12.255 | 4.405 | 219.846 | 16.921 |

## Attribution inside admission, branch and commit

Median ms. `obs replay = validate - resolver - local`; `guard readset` includes
its own resolver/local/observation work. `late` is late lookups + late
resources. `publish residual` is commit minus guard/preflight/flush.

| row | admit | validate | resolver | local | obs replay | clone | derive | continue | commit | guard | guard readset | late | publish residual |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| plain EndPreamble | 1.025 | 0.988 | 0.855 | 0.092 | 0.041 | 2.365 | 0.009 | 7.601 | 3.662 | 1.372 | 0.961 | 0.406 | 2.262 |
| plain AfterFirstShipout | 1.625 | 1.582 | 0.838 | 0.070 | 0.673 | 2.888 | 0.014 | 2.285 | 3.793 | 1.581 | 1.576 | 0.000 | 2.185 |
| hyperref EndPreamble | 8.042 | 7.951 | 0.871 | 0.184 | 6.896 | 3.623 | 0.043 | 12.478 | 11.967 | 8.294 | 7.726 | 0.566 | 3.637 |
| hyperref AfterFirstShipout | 8.851 | 8.728 | 0.852 | 0.186 | 7.690 | 4.157 | 0.068 | 5.929 | 12.022 | 8.587 | 8.457 | 0.124 | 3.398 |
| 02010 EndPreamble | 9.775 | 8.990 | 0.851 | 0.184 | 7.955 | 3.405 | 0.202 | 235.656 | 16.247 | 11.701 | 8.873 | 2.795 | 4.515 |
| 02010 AfterFirstShipout | 12.091 | 11.285 | 0.872 | 0.184 | 10.228 | 4.194 | 0.216 | 214.906 | 16.765 | 12.454 | 11.152 | 1.231 | 4.282 |

Observed ledger shape (one capture; deterministic):

| row | entries | lookups | unique | duplicate | source opens | reads | stats | owned-output events |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| plain EndPreamble | 32 | 11 | 5 | 6 | 5 | 0 | 6 | 8 |
| plain AfterFirstShipout | 73 | 14 | 8 | 6 | 5 | 2 | 6 | 44 |
| hyperref EndPreamble | 364 | 117 | 51 | 66 | 41 | 6 | 59 | 138 |
| hyperref AfterFirstShipout | 654 | 124 | 56 | 68 | 41 | 10 | 60 | 416 |
| 02010 EndPreamble | 406 | 195 | 112 | 83 | 62 | 73 | 54 | 20 |
| 02010 AfterFirstShipout | 738 | 258 | 150 | 108 | 62 | 119 | 54 | 243 |

Duplicate lookup requests are 41.9–56.4% of lookup observations. The observation
replay is the dominant admission/guard cost for hyperref and 02010, not the
local walk. Resolver config/DB rehash is a stable ≈0.85 ms per validation; the
local baseline walk is 0.07–0.18 ms at these 4–9-entry roots.

## Local-root fanout and memory

Benign regular files added before capture, plain EndPreamble, 1 warmup + 3
measured admissions/commits:

| extra files | local entries | hashed B | capture ms | admit ms | commit ms |
|---:|---:|---:|---:|---:|---:|
| 0 | 4 | 18,477 | 2.948 | 1.006 | 3.548 |
| 100 | 104 | 24,057 | 3.400 | 1.360 | 4.116 |
| 1000 | 1004 | 76,257 | 7.064 | 4.556 | 8.968 |

At 1000 files the incremental cost is ≈3.6 ms admission, ≈5.4 ms commit and
≈4.1 ms one-time capture; roughly 4–5 µs per local entry per validation. This
is a bounded control only: no distribution fingerprint, no limit change, and
the current fixtures are four-to-nine entries. The private caps remain
10,000 entries / 256 MiB; no case overflowed.

RSS (`/proc/self/status VmRSS`, KiB), after-first-shipout rows:

| case | paused attempt, no snapshot | 1 snapshot | 2 snapshots | branch live |
|---|---:|---:|---:|---:|
| hyperref | 61,112 | 68,932 | 85,264 | 103,756 |
| 02010 | 103,888 | 103,892 | 103,896 | 116,216 |

RSS is allocator- and reuse-sensitive: the hyperref second snapshot shows
+16.3 MiB while 02010 shows no measurable RSS growth across two retained
snapshots. Do not read a per-snapshot byte size from this table; a sharing
decision needs allocator attribution.

## Exactness and guards

- **162/162** sample rows (54 branch + 54 ordinary untracked clean + 54 tracked
  clean, including the two warmups per variant) have complete artifact name/size/
  SHA-256 equality against the clean edited **in-memory** map, exact terminal
  equality, and (branch rows) prefix, marker, durable and uncommitted checks.
  Zero artifact DIFFER, zero terminal DIFFER, zero guard FAIL, zero publication
  mismatch/unexpected/missing, zero false prefix proof.
- **6/6** second distinct edits from the same immutable snapshot match their own
  clean in-memory oracle, with full terminal equality, prefix proof and
  uncommitted/durable checks.
- **60/60** finished uncommitted branch/second-edit samples left every durable
  baseline path byte/mtime/inode unchanged (`uncommitted.tsv`).
- **54/54** pre-admission immutable-baseline guard rows are `ok`; all clean
  template copies were also checked before running.
- Case A `LRS-PREFIX-ONCE` and `LRS-FIRST-PAGE-ONCE` occur exactly once in every
  branch and clean terminal; artifact prefixes are byte prefixes of the final
  outputs. The fixtures contain no `\everyjob` marker, so replay is guarded by
  full terminal equality and the prefix/one-count evidence, not by a direct
  `\everyjob` counter. That gap is stated rather than hidden.
- Instrumentation neutrality: plain EndPreamble and hyperref AfterFirstShipout
  produce identical artifact union/terminal hashes with taps on/off in the
  instrumented build and in a separately built uninstrumented 403-test helper
  (`neutrality*.tsv`). Neutrality was checked on two cases only, not all six.
- No refusal row exists because all six cases met profile. The ordinary
  untracked path was not modified. The temporary taps are no-op without
  `--cfg lrs_measure_taps`; the complete patch and both helper hashes are
  retained.

## Cost ranking and one next experiment

Ranked from the measured ceilings and safety ownership:

1. **Continuation/page work is the absolute ceiling for the 27-page case**
   (214.9–235.7 ms, 86.9–88.8% of branch e2e). No admission/clone/validation
   change can bring this below ≈215 ms. This is ordinary engine/page work, the
   user's second priority, and a checkpoint/multipage policy change is not
   authorized by this measurement.
2. **Captured-readset observation replay is the largest removable
   edited-suffix overhead for small/medium documents.** For hyperref it is
   6.9–7.7 ms in admission and 7.7–8.5 ms again at commit (20.0–20.7 ms of a
   31.1–36.2 ms branch e2e). Resolver config/DB (~0.85 ms) and local-root walk
   (~0.18 ms) are small; duplicate lookup requests are 41.9–56.4% of lookups. It is
   paid once at admission and again at commit, and commit must keep its own
   epoch revalidation.
3. **Branch owner copying** is 2.4–4.2 ms (up to 27% of the small
   AfterFirstShipout row). COW/fork is not authorized and would need a separate
   safety design.
4. **Publication residual** (actual output writes/journal) is 2.2–4.5 ms and is
   required work, not validation.
5. **Local-root traversal/hash** is currently negligible, but scales at
   ~4–5 µs/entry; 1000 extra files already add ≈3.6/5.4 ms to admission/commit.
   It is not the current bottleneck and the limits were not tuned.

**Smallest next experiment:** a test-only prototype that, within one validation
epoch, groups captured lookup observations by the identical
`(request, format, expected origin/target/absence)` and resolves each group
once through the existing fresh resolver view, while still comparing every
group member's actual path/origin/absence and re-reading/hashing the actual
bytes. The prototype must keep the fresh config/DB rehash at admission and at
commit, keep a complete commit-epoch revalidation, and never reuse admission
results at commit. Run the same six fixtures, baseline reset, alternating pairs
and exactness gates. The measured ceiling to test is the hyperref observation
replay (up to about 6–8 ms per edit if duplicate lookup search is the dominant
part); if grouping does not remove most of that cost, stop and report no win.
Do not remove validation, weaken absence/path checks, or change the limits. The
larger 02010 ceiling remains continuation/page work, but that is a separate
ordinary-speed experiment, not this incremental-safety slice.

## Limitations

- Six fixed documents on one machine, one CPU pin, n=7; no corpus, reference,
  format build, full-suite rerun or editor/daemon. The existing seven full
  proofs already passed and were not repeated.
- Final-PDF/artifact latency is not visible-page or editor latency. No preview,
  daemon, COW, multipage or automatic fallback was implemented or claimed.
- Absolute times drift with host load; ratios were stable across five runs, but
  this is not a statistical confidence claim. run3 overlapped the root `du`
  scan and is retained only as a labelled repeat; the primary run5 is after it.
- The reset and pre-commit inventory check are measurement-method work; the
  pre-commit check warms input pages before commit, so commit timings are
  slightly conservative/favorable and are not a production service-level
  measurement.
- RSS is not allocator attribution; one/two retained snapshots only.
- No crash-atomic multi-file publication, race-free filesystem observation or
  whole-distribution fingerprint claim. New outside-root packages and the
  existing refusal limits are unchanged.

## Storage, provenance and disposition

Free space was 2,053,222,400 B before the build. Root's bounded maintenance
(13:47:14–13:47:18Z) reclaimed 897,377,831 B of inactive compiler rlib/rmeta in
three old targets, with 112 executable/format hashes unchanged; record
`/var/tmp/latex-rs-cache-maintenance-2026-11-16-tenth.json`. Free space after
builds/helpers was ≈2.71 GB, above the 1.5 GiB stop line. Canonical target only;
no proof/helper/format/source/history deletion. The measurement scratch and
helpers are retained under `/var/tmp/lrs-edit-measure-2026-11-16/`; this bundle
is ≈3.6 MB. `MANIFEST.sha256` excludes itself and is verified from the actual
retained bytes by `scripts/verify_evidence.py`.
