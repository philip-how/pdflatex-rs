# Backed-up tokens without per-token heap lists

Bounded implementation report for the second 2026-11-14 speed action: the
macro/token allocation path selected after the reviewed font-resolution hot
path.  One narrow source change, counters on the pre-change binary, one new
current-baseline paired measurement plus a replicated key-row run, no second
optimisation, no merge, no full-108 rerun, no format/schema/gate/fixture change.

## Result

`back_input` (`tex.web` §325) pushed a one-token `TokenList` for every token it
put back, which cost two heap allocations (the `Vec` and the `Rc` slice) per
call.  Non-timed counters on the pre-change release binary show that this is
the dominant allocation site in the two macro controls and a material site in
the 10-page real case:

| Pre-change workload | total alloc calls | `back_input` calls | `back_input` alloc calls | share of all allocs |
|---|---:|---:|---:|---:|
| `\csname` ×10⁶ | 10,429,968 | 3,000,154 | 6,000,308 | **57.5 %** |
| `\ifx` ×10⁶ | 5,429,984 | 2,000,154 | 4,000,308 | **73.7 %** |
| arXiv:2611.14493, warm aux | 11,959,431 | 1,191,628 | 2,383,256 | **19.9 %** |

The change stores the backed-up token inline on the input level
(`Option<Token>`) instead of materialising TeX's temporary one-token list.
The input-level stack, locations, `BACKED_UP`/`<to be read again>` printing,
`end_token_list` and parser semantics are unchanged.  TeX itself keeps a
one-token list in its word memory; this is a representation change of the same
runtime state, not an expansion or scanner shortcut.

Measured on one pinned CPU, paired fresh processes, the current release
baseline (`7f6cae…`) and the candidate (`6381f0…`), same format/flags/
environment, warm cache, discarded warmups, zero discarded samples:

| Workload | n | baseline median ± MAD ms | candidate median ± MAD ms | ratio of medians | paired ratio |
|---|---:|---:|---:|---:|---:|
| startup + format load | 9 | 48.283 ± 0.279 | 48.380 ± 0.149 | 1.002 | 1.003 |
| macro `\csname` ×10⁶ | 9 | 563.770 ± 7.923 | 507.617 ± 2.830 | **0.900** | **0.897** |
| macro `\ifx` ×10⁶ | 9 | 514.583 ± 3.286 | 447.011 ± 0.921 | **0.869** | **0.872** |
| hello, 1 page | 9 | 70.873 ± 0.451 | 70.221 ± 0.773 | 0.991 | 0.984 |
| long, 55 pages | 9 | 180.826 ± 0.570 | 179.298 ± 0.311 | 0.992 | 0.994 |
| xcolor+graphicx+hyperref, 1 page | 9 | 227.856 ± 3.634 | 222.032 ± 2.200 | 0.974 | 0.972 |
| arXiv:2611.14493, 10 pages, warm aux | 7 | 1074.755 ± 2.344 | 1033.867 ± 2.806 | **0.962** | **0.963** |
| arXiv:2401.02010, 27 pages, warm aux | 7 | 407.689 ± 4.056 | 394.631 ± 1.680 | 0.968 | 0.973 |

The controls improve 10.0 % and 13.1 % of wall time; the 10-page real case
improves 3.8 %; the 27-page math case and the image package article improve
about 3 %.  Startup is neutral within noise (+0.2 % ratio, +0.1 ms) and the
55-page case moves only 0.6–0.8 %, consistent with its shipout-dominated
profile.  No universal no-regression claim is made.

Replication (two independent runs before the final binary rebuild, plus the
same key rows in the final primary run):

| Workload | first run paired | tagged replication paired | final primary paired |
|---|---:|---:|---:|
| `\csname` ×10⁶ | 0.897 | 0.902 | 0.897 |
| `\ifx` ×10⁶ | 0.875 | 0.878 | 0.872 |
| xcolor+graphicx+hyperref | 0.963 | 0.965 | 0.972 |
| arXiv:2611.14493 | 0.964 | 0.961 | 0.963 |

The first timed binary (`1b84cf…`) was built from the same functional source
before the two new `#[cfg(test)]` tests and rustfmt line wrapping were added;
its paired run and tagged replication are retained as independent runs.  The
final binary (`6381f0…`) was rebuilt from the exact tested head and the full
eight-workload primary was rerun; key ratios agree.

## Counter evidence (non-timed, instrumented binary)

A separate release binary (`bin/lrs-vm-counters-8e65d3b3f385`, SHA-256
`8e65d3b3f385dcbeb9096ea9d0ef3941c5de6048788fbfdd0714073584b84ce5`) carried a
counting global allocator and site counters, was run once per workload, and
was never used for a timed number.  Instrumentation was removed before the
candidate commit; the raw counter output and the instrumentation diff are
retained in the evidence cache.

| Workload | alloc calls / bytes | `get_next` calls | token-list steps | macro calls | macro args | 1-arg `temp_head` clones (allocs) |
|---|---:|---:|---:|---:|---:|---:|
| `\csname` | 10,429,968 / 208,777,950 B | 36,005,239 | 38,006,214 | 1,000,298 | 378 | 378 (376) |
| `\ifx` | 5,429,984 / 125,778,620 B | 46,005,256 | 47,006,214 | 1,000,298 | 378 | 378 (376) |
| arXiv:2611.14493 | 11,959,431 / 888,603,757 B | 43,899,558 | 48,954,601 | 1,390,840 | 1,660,689 | 1,660,689 (1,601,003) |

`\csname` and `\ifx` produce no page, so their totals are interpreter-only.
The 14493 total includes file I/O, node/layout and PDF work; its `back_input`
and `temp_head` counters are bracketed to those expressions, so their shares
are a lower bound on macro/scanner traffic rather than a claim about shipout
allocations.  The same run measured `temp_head.clone()` at 13.4 % of all
allocations (1.60 M calls), which is left untouched because it is a separate
ownership decision for a later bounded change.

## Change

Source head `85b210d` (base `7901fa7`):

* `crates/lrs-vm/src/lib.rs`: `InputState` gains the runtime-only
  `backed_up_token: Option<Token>` plus `token_list_len`/`token_list_get`
  accessors.  `token_list_len` is 1 for a backed-up level, otherwise the
  handle's length.
* `crates/lrs-vm/src/input.rs` §325: `back_input` sets the inline token and
  stops allocating the temporary list.  The initial drain loop, `get_next`
  token-list reads (including the `\noexpand` lookahead), and
  `begin_token_list` use the accessors/clear the inline field.
* `crates/lrs-vm/src/expand.rs`: `macro_call`'s drain loop and
  `\noexpand`'s marker-list replacement use/clear the same field.
* `crates/lrs-vm/src/{align,page,error}.rs`: token-list length decisions and
  `<to be read again>` / `<recently read>` pseudoprinting treat the inline
  token exactly like the previous one-token list.
* `crates/lrs-vm/src/snapshot.rs`: format capture materialises the equivalent
  one-token `TokenList`; restore clears the runtime field.  The serialized
  `FormatInputState` layout, schema 33, token-table sharing and load scrub are
  unchanged.  `dump.rs` sets the field empty in the scrubbed document state.

No new cache, no changed token/`Rc` identity for macro bodies or format
tokens, no expansion-order/grouping/`align_state`/error/trace change, no
package/font/name special case, no unsafe code.

## Correctness evidence (outside timed samples)

* Full suite once at exact head `85b210d`:
  `cargo test -j1 -p lrs-vm -p lrs-kpse`, **556 passed / 0 failed / 25
  ignored** across 24 test binaries (554 previous + the two new focused
  tests), log SHA-256
  `d071f274072cf7a279e8ed944f86aadf0d4b4ec5f65ff8240a057cb9d0e273a5`.
  The focused `--test trace` run also passed both `trace_logs` and the
  80.4 s `format_reload_equivalence`.  A preceding full suite on the same
  tests before rustfmt line wrapping is retained as
  `logs/full-suite.log`; the count above is the exact-head run.
* Two new regression tests cover only the new runtime state:
  nested backed-up levels keep stack order and pop correctly without a list;
  a structural format capture/restore of a backed-up level restores an
  equivalent one-token list with `BACKED_UP` index and `loc = 0`.
* Untimed live verification, script `verify_candidate.py`, **PASS**:
  - hello/long/gx: candidate PDFs byte-identical to the current baseline and
    to the retained fixed hashes; fresh pinned-pdfTeX strict gate passes
    (long **55/55 pages**), text/font inventory/ToUnicode equal,
    aux/out/toc union equal.
  - 2611.14493 and 2401.02010: candidate PDFs byte-identical to the baseline
    run and to the retained candidates (`8efeabda…`, `f929b9a3…`); strict
    gate against the locked pdfTeX references passes on 10/10 and 27/27
    pages; text/fonts/CMaps equal; converged pass-3 aux remains unchanged.
  - Genuine-format status probe: all 11 `STATUS-` fields equal pinned pdfTeX.
* Fixed output hashes: hello `cd288fdefde5…` (12,834 B), long
  `108994398ceca2…` (154,022 B), gx `a8e6df63264f…` (29,680 B),
  2611.14493 `8efeabda046c…` (585,407 B), 2401.02010 `f929b9a3f7d1…`
  (389,815 B) — unchanged in every sample.
* Canonical source check: `InputState` only gains a runtime field; all
  list-length/pseudoprint sites were audited (`align`, `page`, `error`,
  `input`, `expand`), and the full trace suite, including error-recovery and
  tracing fixtures, stays green.

## Artifacts, build and method

| Item | Value |
|---|---|
| Baseline / branch | `7901fa7` / `t3/measure-macro-token-allocation` |
| Source head (code + suite) | `85b210d` |
| Baseline release | `…/perf-fontfor-candidate-2026-11-14-target/release/lrs-vm`, 4,108,376 B, `7f6cae264539df31bd216caf5f1e1e7605267baf71866805fd44595a8792aad8` |
| Candidate release | `…/perf-macro-2026-11-14-target/release/lrs-vm`, 4,114,416 B, `6381f0ccf08ae070d9146f3005e737226867278bf334a7a4b4b12e9542ebed95` |
| Counter release (not timed) | `…/perf-macro-2026-11-14-target/release/lrs-vm` before the candidate build; preserved as `…/latex-rs-perf-macro-2026-11-14/bin/lrs-vm-counters-8e65d3b3f385` |
| Format | `…/etex-middle-delimiters-2026-11-13/pdflatex.lfmt`, 11,326,570 B, `a527f09a4bfdee2c0bcd1457912932d1ccbda9d9ec64d3481dd37c91fa78eaea` |
| Build | `CARGO_TARGET_DIR=<own target> TMPDIR=/var/tmp CARGO_INCREMENTAL=0 SOURCE_DATE_EPOCH=946684800 cargo build --release -p lrs-vm -j 1`; one reusable target, build excluded from samples |
| Method | every sample a fresh process in a fresh directory; both engines pinned to CPU 3; warm page cache; identical flags/format/inputs; same converged pass-3 aux for both real engines; 2 warmups discarded; order alternates; wall spawn→`wait4`, CPU/RSS from child `rusage`; zero discarded samples |
| Environment | `SOURCE_DATE_EPOCH=946684800`, `FORCE_SOURCE_DATE=1`, `TZ=UTC`, `LC_ALL=C`, `LANG=C`, `TMPDIR=/var/tmp`; no shell escape, no cache drop, no machine tuning |
| Machine | i5-1135G7, 8 logical CPUs, 6.6 GiB RAM, Ubuntu 25.10; `powersave`; no competing engine/build in any per-sample snapshot |
| Measurements | final primary 2026-11-14T03:34:23–03:35:26Z; first build run 03:24:19–03:25:20Z; tagged replication 03:25:30–03:26:16Z; untimed verification and suite afterward |

## Reproduction

Helpers in this directory: `bench_paired.py` (paired baseline/candidate
fresh-process benchmark), `verify_candidate.py` (byte/aux/strict-gate/font/
CMap/status checks) and `commands.sh` (isolated build, primary, replication,
verification, one full suite, self-excluding manifest).

Raw evidence is outside git under
`/home/philip/.cache/latex-rs-perf-macro-2026-11-14/`:

* `bench/raw/raw-paired.json`, `samples-paired.csv` – final primary;
  `raw-paired-preformat-build.json` / `.csv` – first-build primary;
  `raw-paired-repl.json` / `samples-paired-repl.csv` – key-row replication.
* `runs/*/counters.txt` and `runs/*/stderr.txt` – pre-change counter runs for
  `macro-csname`, `macro-ifx`, `arxiv-2611.14493`; counter instrumentation
  source and diff under `logs/perfcount.rs` and
  `logs/counter-instrumentation.diff`.
* `verification/verification-candidate.json` – byte/gate/font/CMap/aux/status
  results for all five PDF cases.
* `logs/` – builds, benchmark, replication, verification and full-suite logs.
* `raw-sha256.txt` – self-excluding manifest over 2,168 files, SHA-256
  `d9f59ad9def46f6cb4516df89d453a6010dd190737f2493f096801da129c7baf`
  (verify with `cd <cache> && sha256sum -c raw-sha256.txt`).

## Limits

* One machine, one pinned CPU, `powersave`, warm cache; n=9 fixed and n=7 real,
  one primary and one replication.  Baseline and candidate times drift with
  CPU frequency between runs (for example baseline `\csname` 546→564 ms and
  14493 1029→1075 ms), so absolute numbers are not comparable across runs;
  only same-run paired ratios are reported.
* The startup row is 0.2–0.6 % slower in both runs and the 55-page row gains
  only 0.6–0.8 %; this is disclosed rather than generalised into a
  no-regression claim.
* The paired table compares only the current engine baseline and candidate.
  The pinned-pdfTeX ratios remain those of
  `PERFORMANCE-BASELINE-2026-11-14.md`; this report does not re-derive them
  and does not rerun the 108-case corpus.
* Counter totals include allocator activity from file I/O, layout and PDF
  work; only the site-bracketed `back_input`/`temp_head` counts are attributed
  to the macro/scanner path.  The instrumented binary is not a timing build.
* No merge, no PR, no main/trial/sibling push, no format rebuild, no new
  waiver, no second optimisation.  `MANAGER-NOTES.md` and `PLAN.md` are
  untouched.

## Independent review and integration

Focused HIGH review GO for exact7370721; report
`/var/tmp/review-macro-7370721/REVIEW.md`. Independent30focused units,
29tracefixtures,10freshprograms, snapshot controls and genuine33loading
passed; all2168rawhashes/statistics verified. No engine blocker.

The manager merged the exact tested/reviewed source and fixed the nonblocking
report-helper set comprehension that discarded duplicate pair ratios, here
and in the inherited font benchmark helper. A three-pair `[1,1,2]` control
now correctly returns n=3 and median=1 rather than n=2 and median=1.5.
All actual retained ratios are unique; published measurements are unchanged.
Raw data and benchmark outputs were preserved, with no timed rerun, source
change or repeated full suite. Snapshot review limitations remain explicit:
public mid-document continuation is not implemented.
