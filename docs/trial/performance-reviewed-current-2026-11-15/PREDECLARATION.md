# Predeclared measurement matrix — reviewed current vs pinned pdfTeX, 2026-11-15

Written before the first timed campaign sample.  It fixes the matrix, guards,
environment, statistics and diagnostic plan.  It is not edited after timing
begins.  Helper sources are frozen by `helpers/helper-lock.sha256`; any change
after that invalidates this predeclaration.

## Scope and timing window

* Actual launch: **2026-11-15T07:24Z Sunday** (`date -u`), outside the paid
  Mon–Fri `[01:00,04:00)` and `[06:00,10:00)` UTC guards.
* Hard stop: **2026-11-16T00:55Z**, from manager-bound pause
  `75b3d8e5-e3ff-45ee-bf56-ee5278c612be` (manager
  `c5ec5f34-3310-45d2-a5f1-ab3c9e8e6a47`), supplied as verified
  enabled/bound/future immediately before this task and re-stated in the
  manager notes.  No machine/governor/cache policy change.
* Work budget 45–70 min, cap 95 min.  No children, reviews, Fable calls, PR,
  new worktree, main/trial/sibling push, polling, format build, source fix,
  extra optimisation or self-GO.
* Base: **`55508c3721a03b61897aa26978fa94e77207d60e`**, merge of the reviewed
  direct-csname byte assembly `343260f4` (approved source/tests `c25ecb10`,
  independent GO `/var/tmp/review-csname-343260f4/REVIEW.md`).  `git diff
  343260f4 55508c37 -- crates scripts bench Cargo.toml Cargo.lock vendor
  .cargo` is empty; the merge changes documentation only.
* Evidence-only feature branch `t3/reviewed-current-performance-2026-11-15`;
  no engine/test/script/bench/Cargo/vendor change.  Root actual 581/0/66 is
  supplied history and is not rerun.

## Pre-sample correction (no timing sample existed)

The first helper launch stopped before any sample with a repository-root path
bug (`HERE.parents[2]` pointed at `docs/` because the helper lives one
directory deeper than the earlier report helpers).  The failing traceback is
retained at `raw/pre-sample-helper-path-error.txt`; no run directory contains
a sample.  The single-line root fix was made before the first warmup, the
helper lock was recomputed, and the campaign then used a new run id.  No
matrix, guard, statistic or input changed.

## Frozen inputs (verified before timing, rechecked after)

| Item | Path | Pin |
|---|---|---|
| Current ordinary release (frozen, no new ordinary build) | `/home/philip/.cache/latex-rs-perf-csname-assembly-2026-11-15/bin/lrs-vm-candidate` | 4,161,040 B, SHA-256 `31ba09034fc852847f71e9425ecc8d005cb6f926c3d7609771cbf773605f3c96` |
| Format (unchanged, no rebuild) | `/home/philip/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt` | 11,326,570 B, SHA-256 `a527f09a4bfdee2c0bcd1457912932d1ccbda9d9ec64d3481dd37c91fa78eaea`, schema 33 |
| pdfTeX oracle | `/home/philip/.TinyTeX/bin/x86_64-linux/pdftex` | 2,405,736 B, SHA-256 `1c5ff71156ee990c3a18402cf06d3671ecf748bd84fb3983dbd5d62b600bc40b`, 3.141592653-2.6-1.40.29 |
| pdfTeX format | `/home/philip/.TinyTeX/texmf-var/web2c/pdftex/pdflatex.fmt` | 2,314,253 B, SHA-256 `4fb197f633d4b0924776913d11f87e29db1713d37e97b28e764d1e7c01260946` |
| Corpus seed | `/home/philip/.cache/latex-rs-build-tmp/corpus-current-108-readiness-2026-11-13` | `inventory_sha256 f59ee22b…d40fc`; immutable read-only input |

The optional original retained baseline `8a47496b` release at
`~/.cache/latex-rs-build-tmp/perf-baseline-2026-11-14-target/release/lrs-vm`
is **not** part of the matrix.  It may be used only if its hash matches the
retained record and only for one cheap matched `long` + one real-case pair to
illustrate cumulative gain; it will never replace the primary current-vs-oracle
numbers, and its historical path will not be changed.

## Predeclared matrix

Identical fixtures, flags and warm-aux policy as the prior matched campaign.
Every row uses `-interaction=batchmode`, `-no-shell-escape`,
`-progname=pdflatex`, `-jobname` as listed, and absolute `-fmt=` per engine.

| Row | Work | Pages | n timed/engine | Warmups/engine | Timeout |
|---|---|---:|---:|---:|---:|
| `startup` | process start + full format load through `\csname @@end\endcsname` | none | 7 | 2 | 60 s |
| `macro-csname` | 1,000,000 source-level `\csname` lookups | none | 7 | 2 | 180 s |
| `macro-ifx` | 1,000,000 source-level `\ifx` comparisons | none | 7 | 2 | 180 s |
| `hello` | one-page article | 1 | 7 | 2 | 60 s |
| `long` | 55-page generated article | 55 | 7 | 2 | 180 s |
| `gx` | xcolor+graphicx+hyperref, 7 images/links | 1 | 7 | 2 | 120 s |
| `arxiv-2611.14493` | pinned warm-aux one-pass, custom font/CMap | 10 | 7 | 2 | 180 s |
| `arxiv-2401.02010` | pinned warm-aux one-pass, `\middle`/math | 27 | 7 | 2 | 180 s |

The two real rows receive the **same converged pass-3 auxiliary files** from
the immutable corpus snapshot in fresh copies.  This is warm-aux one-pass
compilation, not a clean-source full build, not a multi-pass total and not a
same-process/editor/checkpoint measurement.  No corpus rerun, reference
campaign or format build.

## Sample procedure

* One pinned CPU: CPU 3 when available.  Alternating engine order by repetition
  (`lrs` first on even reps), including all timed samples.
* Every sample is a fresh process in a fresh directory containing identical
  source/assets/aux; inputs are explicitly pre-read to warm the page cache.
  No cache drop, no machine-policy change, no external programs.
* Two warmups per engine/case, then timed `n=7`.  **Every warmup and every
  timed sample is retained individually** in the raw JSON and CSV, with
  command, cwd, wall/CPU/RSS, status, page count, output hashes, input hashes
  and before/after interference snapshots.
* Frozen env: `SOURCE_DATE_EPOCH=946684800`, `FORCE_SOURCE_DATE=1`, `TZ=UTC`,
  `LC_ALL=C`, `LANG=C`, `TMPDIR=/var/tmp`.
* Wall time is spawn→`wait4`; CPU/user/sys and peak RSS come from child
  `rusage`.  Before/after snapshots record load1, running count, per-CPU
  frequency/governor and any `cargo`/`rustc`/`cc1`/`cc1plus`/`ld`/`lrs-vm`/
  `pdftex`/`perf`/`lrsprof` process.

## Invalid-sample guard (fixed in advance, fail closed)

A sample is **invalid** if any of these is true:

1. the timeout fires;
2. exit status is nonzero;
3. any log line starts with `!`;
4. the PDF is missing or page count differs from the expected value;
5. another `cargo`/`rustc`/`cc1`/`cc1plus`/`ld`/`lrs-vm`/`pdftex`/`perf`/
   `lrsprof` process is visible before or after the sample;
6. load1 before or after exceeds **2.0**.

The same guard applies to warmups and timed samples, including warmup exit and
warmup TeX errors.  There is **no retry** and no discard-and-continue: the
first invalid sample stops the campaign, writes a failure JSON containing
every completed record and the failing record, and exits nonzero so that the
failure remains visible.  No bin is deleted for being inconvenient.  A run
that cannot obtain seven accepted pairs reports the partial scope and failure;
it does not substitute an older median.

## Statistics

Primary arrays and raw medians/MAD per engine; per-index paired ratios
(`lrs_wall / pdftex_wall` on the same repetition), their median, min, max and
full list.  Equal samples are retained; pairing is by `rep` index, not by
collapsing equal values.  Ratio of medians is reported separately.  No old
oracle median is spliced in and no earlier per-change ratio is multiplied; the
current numbers are measured in this session only.

## Untimed correctness plan

* All warmups and accepted samples: exit 0, zero `!` lines, expected pages,
  identical input tree/seed hashes; macro `COUNT=` markers equal.
* Representative complete PDFs: public strict `scripts/pdf-verify.py` on every
  page (long 55/55), text/font inventory after subset-prefix stripping, and
  decoded `ToUnicode`/CMaps.
* Full auxiliary-suffix key union `.aux .bbl .bcf .idx .ind .lof .lot .nav
  .out .snm .toc`; fixed cases lrs vs pdfTeX; real cases post-pass hashes equal
  the supplied converged aux.
* Real PDFs: lrs equals retained current candidate `8efeabda…` (10 p) /
  `f929b9a3…` (27 p); pdfTeX equals locked reference `8990b425…` /
  `7d66687a…`; strict gate against both.  Any change is reported, not swapped.
* Fixed output continuity: retained hashes hello `cd288fde…`, long
  `10899439…`, gx `a8e6df63…`; a change is reported as a finding.
* Genuine-format status probe (11 `STATUS-` lines), two-pass gx aux/PDF,
  ordinary tracing/tracking disabled (no tracing flags, ordinary `Vm::new`).
* Pins rehashed after; source tree digest before/after; no engine/test/script/
  bench/Cargo/vendor diff versus `55508c37`.

## Profiling / phase attribution plan (after all timing; separate binaries)

* Use the retained `lrsprof.c` SIGPROF frame-pointer sampler on a **separate**
  profile build (`debug=1`, `strip=false`, `-C force-frame-pointers=yes`) in
  the inactive canonical target `/var/tmp/hyperref-canonical-role-2026-11-15/
  target`, never the timed binary.  Serial, `CARGO_INCREMENTAL=0`, jobs 1,
  `TMPDIR=/var/tmp`; preserve the frozen ordinary binary and restore source
  before final evidence.
* Sample startup (multiple fresh runs), long, macro-`\csname`, macro-`\ifx`
  and both real papers as time permits.  Report sample counts, unresolved
  shared-library frames, inlining limits and source-owner correlation.
  Physical function and inline-frame-inclusive shares are kept distinct;
  inclusive shares overlap and are not summed into wall savings.
* Startup critical check: a tiny uniform temporary diagnostic patch (or
  test-only seam) will phase-time the **ordinary first `Vm::new`/`Host::new`**,
  format read, bincode/deserialize, restore, validation/scrub, and the
  **second scratch `Vm::new`** used only to rebuild handlers.  This must
  reconcile the prior V7 first-host 18.568 ms, V7 scratch 0.253 ms and the
  earlier warm-brief 10–20 ms estimate (which came from overlapping inclusive
  profile shares).  Cached kpse/source cost is separated from decode/restore.
  The patch is evidence-only, fully reversed, and never used for timed samples.
* Allocation counts only where useful and exact-site; reuse of the retained
  diagnostic module is allowed after audit, without duplicating huge
  instrumentation.  Counter binaries are never timed.
* Review current profiles for remaining macro `\ifx`/`get_next`/input token
  list/conditional/`scan_keyword`/string/eqtb-name and long layout/shipout/
  compression blocks to justify **one** next coherent experiment, not a
  laundry list and no implementation in this slice.

## Storage

* Own evidence cache `/home/philip/.cache/latex-rs-perf-reviewed-current-2026-11-15`
  and own task docs.  New footprint ≤500 MiB; stop before free space <1.5 GiB
  (3.1 GiB free at launch).  Diagnostic/profile builds reuse the inactive
  canonical target serially; no deletion outside own transient files.
* Raw timed directories are compacted after all hashes/records and
  representative PDFs/logs are retained.  Full raw JSON/CSV, hashes, profile
  stacks, patches and representative bytes remain.
