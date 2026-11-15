# Predeclaration — macro-argument ownership copy, 2026-11-15

Written before any candidate build or timed sample.

## Scope and window

* Actual launch: **2026-11-15T05:05Z Sunday** (shell `date -u`).  Hard stop
  **2026-11-16T00:55Z**, manager-bound pause
  `75b3d8e5-e3ff-45ee-bf56-ee5278c612be` (manager
  `c5ec5f34-3310-45d2-a5f1-ab3c9e8e6a47`), verified enabled/bound/future.
  Budget 55–85 min, cap 110 min including setup, builds and testing.
* Base `37e6e42b` (docs head); ordinary engine source `7517ed63` / reviewed
  source `0e4502b4`.  No Fable/other-model call, child, review, PR,
  main/trial/sibling push, new worktree, format build, corpus/reference
  campaign or checkpoint benchmark.
* One narrow source change: macro-argument list ownership in
  `macro_call` (`crates/lrs-vm/src/expand.rs`) plus a private typed
  constructor in `crates/lrs-vm/src/ids.rs`.  If it does not improve the
  measured real cases or changes any behaviour, production source is
  reverted and the negative measurement retained.

## Candidate

The current `macro_call` (§390–399) clones the reusable scratch
`temp_head: Vec<Token>` for every argument, sometimes materializes a second
`to_vec()` for the single-brace strip, stores `Vec<Token>` in `pstack`, and
then allocates a fresh `TokenList` per argument.  The candidate retains the
reusable `temp_head` capacity, stores shareable `TokenList` handles in
`pstack`, and builds exactly one `TokenList` per argument by copying the
selected slice once (`TokenList::from_slice`, private, `Rc::from(slice)`).
`\tracingmacros` still prints the same stripped argument text; the same
stripping predicate (`m == 1 && last token is a brace`), empty/unbraced
behaviour, parameter order, `align_state`/`long_state` handling, error,
runaway and recovery paths, and final `param_stack` order are preserved.
No dependency, unsafe code, public API, token representation, format
schema, checkpoint profile or wire change.

## Frozen inputs

| Item | Pin |
|---|---|
| Ordinary baseline release | `/home/philip/.cache/latex-rs-perf-current-warm-2026-11-15/bin/lrs-vm-release-7517ed63`, SHA-256 `59453d72c6fb47088108c08d6cd2f632f2881e6b06a2146eb73737fc1d1ae8eb` |
| Format (unchanged, no rebuild) | `/home/philip/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt`, 11,326,570 B, SHA-256 `a527f09a4bfdee2c0bcd1457912932d1ccbda9d9ec64d3481dd37c91fa78eaea`, schema 33 |
| pdfTeX oracle | `/home/philip/.TinyTeX/bin/x86_64-linux/pdftex`, SHA-256 `1c5ff71156ee990c3a18402cf06d3671ecf748bd84fb3983dbd5d62b600bc40b`, 3.141592653-2.6-1.40.29 |
| pdfTeX format | `/home/philip/.TinyTeX/texmf-var/web2c/pdftex/pdflatex.fmt`, SHA-256 `4fb197f633d4b0924776913d11f87e29db1713d37e97b28e764d1e7c01260946` |
| Corpus snapshot | `/home/philip/.cache/latex-rs-build-tmp/corpus-current-108-readiness-2026-11-13` |

The release baseline is the frozen `7517ed63` ordinary build, not a rebuild
of the parent.  Timed candidate output is built once from the exact tested
source; instrumentation builds are separate and never timed.

## Timed matrix (paired, baseline vs candidate)

Two warmups per engine/case discarded.  **n=7** accepted samples per engine,
alternating engine order by repetition.  Every sample is a fresh process in
a fresh directory with identical source/assets/aux; CPU 3; warm page cache;
explicit cache pre-read; no cache drop.

| Row | Work | Pages | Timeout |
|---|---|---:|---:|
| `startup` | process + format load | — | 60 s |
| `macro-csname` | 1 M `\csname` | — | 180 s |
| `macro-ifx` | 1 M `\ifx` | — | 180 s |
| `hello` | one page | 1 | 60 s |
| `long` | generated article | 55 | 180 s |
| `gx` | xcolor+graphicx+hyperref | 1 | 120 s |
| `arxiv-2611.14493` | warm converged pass-3 aux, one pass | 10 | 180 s |
| `arxiv-2401.02010` | warm converged pass-3 aux, one pass | 27 | 180 s |

Frozen environment: `SOURCE_DATE_EPOCH=946684800`, `FORCE_SOURCE_DATE=1`,
`TZ=UTC`, `LC_ALL=C`, `LANG=C`, `TMPDIR=/var/tmp`; batch mode, no shell
escape, absolute `-fmt=`, fixed jobname, `-progname=pdflatex`.

Wall is spawn→`wait4`; CPU/user/sys and peak RSS from child `rusage`.
Interference rule exactly as the retained current-warm predeclaration:
discard only for a visible competing engine/build, load1 > 2.0, timeout,
nonzero exit, a `!` log line, or missing/wrong-page PDF; all attempts are
retained and fatal correctness failures stop the run.  Statistics: per-engine
median ± MAD, per-repetition paired candidate/baseline ratios with equal
samples kept, their median/min/max/full list, and ratio of medians; raw
arrays and every attempt retained.

## Allocation counters (separate, untimed)

A temporary counting global allocator plus a bracket around the
argument-handle construction and the final parameter push is built as a
separate binary from the same source state, run once per workload, and never
used for a timed number.  The instrumentation source/diff is retained and the
tree is restored before the final release build.  Before numbers are the
retained `lrs-vm-counter2-7517ed63` baselines; after numbers use the same
workloads and brackets.  Counter shares are not wall shares.

## Correctness plan (outside timed samples)

* Full trace suite (including `02-macros-*` delimited/empty/brace/parameter,
  runaway, outer, long and `26-tracingstacklevels-macros`) and the format
  reload equivalence test.
* New focused differential trace fixture for brace stripping, empty and
  nested arguments, delimited arguments, parameter reuse and
  `\tracingmacros` output, normalized against pinned pdfTeX.
* Representative complete PDFs: candidate byte-equal to the frozen baseline
  and retained current outputs; public `scripts/pdf-verify.py` strict gate
  against fresh/locked pdfTeX, long **55/55** pages; font inventory after
  subset-prefix stripping, decoded `ToUnicode`/CMaps equal; full auxiliary
  suffix union `.aux .bbl .bcf .idx .ind .lof .lot .nav .out .snm .toc`;
  status probe 11 `STATUS-` lines equal.
* One final `cargo test -j1 -p lrs-vm -p lrs-kpse` at the stable final source;
  the exact passed/failed/ignored count is recorded, never inferred from
  older runs.

## Storage and stop rules

* Reuse the inactive finished target
  `/home/philip/.cache/latex-rs-build-tmp/perf-current-warm-2026-11-15-target`
  serially (no concurrent writer; its release binary is already preserved in
  the frozen bin cache), `CARGO_INCREMENTAL=0`, jobs 1, `TMPDIR=/var/tmp`;
  `/var/tmp/hyperref-canonical-role-2026-11-15/target` stays untouched.
* New net footprint target ≤ ~600 MiB; stop and report before free space
  reaches 1 GiB.  No deletion of pre-existing targets, evidence or source.
* Stop without scope creep if storage, a correctness difference or an
  unexplained required-behaviour change blocks the narrow change.
