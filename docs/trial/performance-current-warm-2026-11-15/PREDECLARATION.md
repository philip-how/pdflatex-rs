# Predeclared measurement matrix — current warm-compile research, 2026-11-15

Written before any timed campaign sample.  This file fixes the matrix, sample
counts, environment, interference rule, statistics and profiling plan.  It was
not edited after timing began.  Helper sources are frozen by
`helper-lock.sha256`; the benchmark refuses no case and the report contains
every attempt.

## Scope and timing window

* Actual launch: **2026-11-15T04:10Z Sunday** (shell `date -u`; outside the
  paid Mon–Fri `[01:00,04:00)` and `[06:00,10:00)` UTC guards).
* Hard stop: **2026-11-16T00:55Z**, from manager-bound pause
  `75b3d8e5-e3ff-45ee-bf56-ee5278c612be` (manager
  `c5ec5f34-3310-45d2-a5f1-ab3c9e8e6a47`), verified enabled/bound/future
  before launch.
* Work budget 50–80 min, cap 100 min.  No children, reviews, Fable calls, PR,
  new worktree, main/trial/sibling push, polling, or format build.
* Base: `7517ed63859e9cd1526ae6af9767ef31b6c05fac` (merged reviewed V11
  graph repair `0e4502b4`, approved `4795a809`; engine/test tree byte-identical
  to that reviewed source).  Evidence-only branch; no engine/test/script/
  bench/Cargo/vendor change.

## Frozen inputs (verified before timing, rechecked after)

| Item | Path | Pin |
|---|---|---|
| Format (unchanged, no rebuild) | `/home/philip/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt` | 11,326,570 B, SHA-256 `a527f09a…fa78eaea` |
| pdfTeX oracle | `/home/philip/.TinyTeX/bin/x86_64-linux/pdftex` | 2,405,736 B, SHA-256 `1c5ff711…b600bc40b`, version 3.141592653-2.6-1.40.29 |
| pdfTeX format | `/home/philip/.TinyTeX/texmf-var/web2c/pdftex/pdflatex.fmt` | 2,314,253 B, SHA-256 `4fb197f6…01260946` |
| Current release | own target `perf-current-warm-2026-11-15-target/release/lrs-vm` | built once from `7517ed63`, SHA-256 recorded in raw JSON |
| Corpus seed | `/home/philip/.cache/latex-rs-build-tmp/corpus-current-108-readiness-2026-11-13` | `inventory_sha256` and per-file hashes recorded |

The corpus snapshot is read-only input.  Copies for real samples are transient;
only measurements, hashes, logs and representative artifacts are retained.

## Predeclared matrix

All rows use the same frozen environment, `-interaction=batchmode`,
`-no-shell-escape`, `-progname=pdflatex`, `-jobname` as listed, and absolute
`-fmt=` per engine.  Fixed fixtures/assets are reused byte-for-byte from
`docs/trial/benchmark-2026-11-11/fixtures/`.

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
the immutable corpus snapshot (`cases/<id>/aux/candidate/pass-3`) in fresh
copies.  This is warm-aux one-pass compilation, **not** a clean-source full
build, not a multi-pass total, and not same-process/editor/incremental restart.

No third full campaign, no corpus rerun, no reference campaign, no format
build.  An optional retained optimized release baseline is not part of this
matrix; if used later for a bounded anomaly check it will be labelled as such
and will not replace these matched numbers.

## Sample procedure

* One pinned CPU: CPU 3 when available (checked at startup); alternating engine
  order by repetition (`lrs` first on even reps).
* Every sample is a fresh process in a fresh directory containing identical
  source/assets/aux; inputs are explicitly read once to warm the page cache.
  No cache drop, no machine-policy change, no external programs.
* Two warmups per engine/case are discarded.  Timed `n=7` for every row.
* Frozen env: `SOURCE_DATE_EPOCH=946684800`, `FORCE_SOURCE_DATE=1`, `TZ=UTC`,
  `LC_ALL=C`, `LANG=C`, `TMPDIR=/var/tmp`.
* Wall time is spawn→`wait4`; CPU/user/sys and peak RSS come from child
  `rusage`.  Before/after snapshots record load1, running count, per-CPU
  frequency/governor and any `cargo`/`rustc`/`cc1`/`ld`/`lrs-vm`/`pdftex`/
  `perf`/`lrsprof` process.
* Every attempt is retained, including retries and discards.  No sample is
  deleted or replaced by an older median.

## Interference / discard rule (fixed in advance)

A timed sample is discarded only if one of these is true, with the reason
recorded:

1. another `cargo`/`rustc`/`cc1`/`ld`/`lrs-vm`/`pdftex`/`perf`/`lrsprof`
   process is visible before or after the sample;
2. load1 before or after exceeds **2.0**;
3. the timeout fires;
4. exit status is nonzero;
5. any log line starts with `!`;
6. the PDF is missing or the page count differs from the expected value.

Interference/timeout samples are retried at most twice; every attempt is
retained.  A nonzero exit, TeX error, missing PDF or wrong page count is
**fatal**: the run stops and reports the concrete blocker rather than quietly
dropping a bin.  No frequency/outlier bin is removed for being inconvenient.
If a row cannot obtain seven accepted pairs, the report states the partial
scope.

## Statistics

Primary arrays and raw medians/MAD per engine; per-index paired ratios
(`lrs_wall / pdftex_wall` on the same repetition), their median, min, max and
full list.  Equal samples are retained; pairing is by `rep` index, not by
collapsing equal values.  Ratio of medians is secondary.  No old-session median
is spliced into a current ratio, and no generic benchmark/performance-exit
claim is made.

## Untimed correctness plan

* All warmups and accepted samples: exit 0, no `!` lines, expected pages,
  identical input tree/seed hashes; macro `COUNT=` markers equal.
* Representative complete PDFs: public strict `scripts/pdf-verify.py` on every
  page (long 55/55), text/font inventory after subset-prefix stripping,
  decoded `ToUnicode`/CMaps.
* Full auxiliary-suffix key union `.aux .bbl .bcf .idx .ind .lof .lot .nav
  .out .snm .toc`; fixed cases lrs vs pdfTeX; real cases post-pass hashes equal
  the supplied converged aux.
* Real PDFs: lrs equals retained current candidate `8efeabda…` (10 p) /
  `f929b9a3…` (27 p); pdfTeX equals locked reference `8990b425…` /
  `7d66687a…`; strict gate against both.  Any change is reported, not swapped.
* Fixed output continuity: prior retained hashes hello `cd288fde…`, long
  `10899439…`, gx `a8e6df63…`; a change is reported as a finding.
* Genuine-format status probe (11 `STATUS-` lines), two-pass gx aux/PDF, format
  schema/primitive check, ordinary tracing/tracking disabled (no tracing
  flags, ordinary `Vm::new` path only).
* Pins rehashed after; source tree digest before/after; no engine/test/script/
  bench/Cargo/vendor diff versus `7517ed63`.

## Profiling / allocation plan (after all timing; separate binaries)

* `perf_event_open` is unavailable (`kernel.perf_event_paranoid=4`); no policy
  change or package install.  Use the retained `lrsprof.c` SIGPROF
  frame-pointer sampler on a **separate** profile build
  (`debug=1`, `strip=false`, `-C force-frame-pointers=yes`), not the timed
  binary.
* Obtain sampled stacks for `long`, `arxiv-2611.14493` and `macro-csname`, plus
  `arxiv-2401.02010` if time permits; three fresh runs each where useful.
  Report sample counts, unresolved shared-library frames, inlining limits, and
  source-owner correlation.
* Obtain allocation counts/sites with a temporary local diagnostic source
  patch in this checkout: a counting global allocator plus explicit
  `alloc_snapshot()` brackets around `pdf_font_for` clone/miss work,
  `back_input`, `macro_call` parameter/`temp_head` clone traffic, node
  copy/flush and selected layout/shipout calls.  Build a **separate**
  diagnostic release binary; never use it for timed numbers.  Commit the
  diagnostic patch as evidence, then restore the source exactly and verify the
  tree is unchanged.
* Report instrumentation overhead/limits, ordinary-vs-instrumented hashes, and
  which owners are source-correlated versus only leaf symbols.

## Storage

* Own target: `/home/philip/.cache/latex-rs-build-tmp/perf-current-warm-2026-11-15-target`,
  `CARGO_INCREMENTAL=0`, jobs 1, `TMPDIR=/var/tmp`.  Serial reuse for
  uninstrumented, profile and counter variants.
* New build+evidence budget ~1 GiB; stop and report before risking ENOSPC
  (<1 GiB free).  No deletion of pre-existing evidence or other work.
* Raw timed directories are compact/transient; all measurements, hashes,
  status/interference snapshots, representative PDFs/logs and profiles are
  retained under the task cache.
