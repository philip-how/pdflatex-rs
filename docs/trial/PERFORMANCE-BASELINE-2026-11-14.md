# Performance baseline, 2026-11-14: current trial engine vs pinned pdfTeX

Read-only measurement and ranking.  No engine/source/format/gate change, no
optimisation, no PR, no full test-suite rerun, no corpus rerun.  This is a
single bounded baseline of the **current reviewed engine**, not a speedup or
compatibility claim.

## Result in one paragraph

On one i5-1135G7 CPU (pinned CPU 3), warm page cache, fresh process per
sample, the current release engine was slower than pinned pdfTeX on every
measured workload.  Median lrs/pdfTeX wall ratios were **1.17** startup and
format load, **1.66** `\csname`, **1.50** `\ifx`, **1.18** one-page article,
**1.68** 55-page article, and **1.43** package/image article.  Two locked real
cases measured as **warm-aux one-pass** (not clean-source builds) gave
**1.23** (10-page custom-font/CMap paper) and **1.52** (27-page `\middle`/math
paper).  All timed outputs and gates passed; the lrs real-case PDFs are
byte-identical to the retained current-candidate PDFs, and the pdfTeX real-case
PDFs are byte-identical to the locked reference PDFs.  Startup is now a
material share of the fast long case (~22 % of lrs time), so the remaining
end-to-end gap is mostly outside process start/format load.  The optional
profile points first at shipout/PDF font emission and allocator/node-copy
traffic, but it is coarse and is used only to rank the next measurement, not to
justify an optimisation.

## Revision, toolchain and artifacts

| Item | Value |
|---|---|
| Branch / HEAD | `t3/381111f5` / `431f45892ea313add2ccf9a5697c12c82c932654` |
| Engine source | `git diff --stat f1bad16 HEAD -- crates scripts` and `git diff --stat 40c362d HEAD -- crates scripts` are both empty; byte-identical to reviewed `f1bad16` / tested `40c362d`; HEAD adds docs only |
| Accepted checkpoint | Rust 554 passed / 0 failed / 25 ignored and Python 71 passed / 1 skipped are the manager-accepted counts, **not re-run here**; core-108 checkpoint accepted with its two documented limitations (106 full passes + 14505 RED / 08149 NO VERDICT); this baseline does not waive either |
| Release binary | `/home/philip/.cache/latex-rs-build-tmp/perf-baseline-2026-11-14-target/release/lrs-vm`, 4,107,784 B, sha256 `8a47496b5b0885914018938ebdfba87caa69e505e5157e49318a1074401dff0c` |
| Format | retained `/home/philip/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt`, schema 33, 11,326,570 B, sha256 `a527f09a4bfdee2c0bcd1457912932d1ccbda9d9ec64d3481dd37c91fa78eaea` |
| Retained debug binary | `/home/philip/.cache/latex-rs-build-tmp/middle-type1-union-target/debug/lrs-vm`, 64,312,352 B, sha256 `fbd86fda58bc5482a105cd8375dd6dc26a0926a5ca2a54fa46e5237620ca762c` (matches expected, unchanged) |
| pdfTeX oracle | `/home/philip/.TinyTeX/bin/x86_64-linux/pdftex`, pdfTeX 3.141592653-2.6-1.40.29 (TeX Live 2026), 2,405,736 B, sha256 `1c5ff71156ee990c3a18402cf06d3671ecf748bd84fb3983dbd5d62b600bc40b` |
| pdfTeX format | `/home/philip/.TinyTeX/texmf-var/web2c/pdftex/pdflatex.fmt`, 2,314,253 B, sha256 `4fb197f633d4b0924776913d11f87e29db1713d37e97b28e764d1e7c01260946` |
| Toolchain | rustc 1.99.1 (`58cf8f9c3` 2026-10-13), cargo 1.99.1 (`5f94df478` 2026-08-27) |
| Build | `CARGO_TARGET_DIR=…/perf-baseline-2026-11-14-target TMPDIR=/var/tmp SOURCE_DATE_EPOCH=946684800 cargo build --release -p lrs-vm -j 1`; opt-level 3, thin LTO, codegen-units 1, panic abort, strip; 1 m 15 s, log `logs/build.log` |
| Profile binary | separate target `…/perf-baseline-2026-11-14-profile-target`, 22,967,512 B, sha256 `1ccaac12d3b7c03bd3db19c58d48ab2cbfb937df0f8237657a47d3357d1518a2`; release optimizer plus `debug=1`, `strip=false`, `-C force-frame-pointers=yes`; **never used for timed numbers** |
| Machine | Intel i5-1135G7 (4 cores/8 threads), 6.6 GiB RAM, Ubuntu 25.10, kernel 6.17.0-41-generic, 8 logical CPUs |
| Affinity / governor | both engines pinned to CPU 3; `powersave`; CPU-3 observed 392–4200 MHz across snapshots |
| Environment | `SOURCE_DATE_EPOCH=946684800`, `FORCE_SOURCE_DATE=1`, `TZ=UTC`, `LC_ALL=C`, `LANG=C`, `TMPDIR=/var/tmp`; no shell escape; no package download; no cache drop; no machine-policy change |
| Load / interference | load1 0.71–0.82 during the six workloads and 0.92–0.94 during real cases; no competing `cargo`/`rustc`/`cc1`/`lrs-vm`/`pdftex` in any per-sample snapshot; **0 discarded samples/retries**; disk free 11.4 GB before the build |

The old 2026-11-11 report used schema 26 and older source/tool artifacts.  Its
timings are **not reused** as current numbers.  The pinned pdfTeX oracle was
stable against that report (same-day medians within roughly 0.3–1.1 %), but
this baseline makes no cross-report regression/speedup claim.

## Method

* Six fixed workloads are the committed 2026-11-11 fixtures, reused
  byte-for-byte (`fixtures.sha256`); the old `bench.py`, raw data and report
  were not modified.
* New helper `docs/trial/performance-baseline-2026-11-14/bench_baseline.py`
  writes to a new HOME cache.  Each sample is a new process in a fresh
  directory with identical source/assets, `-interaction=batchmode`,
  `-no-shell-escape`, the same `-jobname`, `-progname=pdflatex`, and absolute
  `-fmt=` for each engine.  Inputs, binaries and formats are explicitly
  pre-read to warm the page cache; no cache is dropped.
* Two to three warmups per engine/case are discarded.  Timed repetitions
  alternate engine order (lrs first on even reps).  Wall time is spawn to
  `wait4`; CPU time and peak RSS come from child `rusage`.  Reported values are
  medians and MAD; paired ratios use the same repetition.
* `startup+format loading` is process start plus full format load ending
  through `\csname @@end\endcsname` with no page.  It is **not pure
  deserialization** and not incremental editing.
* Real cases are explicitly **warm-aux one-pass**, not clean-source full
  builds: both engines receive the same converged pass-3 auxiliary files from
  the immutable 108-case readiness snapshot, in fresh copies.  The locked
  three-pass schedule and gate evidence are unchanged in
  `docs/trial/CORPUS-CURRENT-108-READINESS-2026-11-13.md`.
* The six-workload measurements ran 2026-11-14T02:02:15–02:02:45Z and the
  real-case measurements 02:09:56–02:10:20Z, inside the manager-verified
  Saturday window; no paid child process was launched.

## Six fixed workloads

Ratios are lrs median / pdfTeX median; paired ratio is the median of
same-repetition pairs.  Lower ratio is better for lrs.  Raw values include
every wall/CPU/RSS/exit/load record.

| Workload | Work / pages | n | lrs median ms (MAD) | pdfTeX median ms (MAD) | Ratio | Paired ratio | CPU ms lrs / pdfTeX | Peak RSS kB lrs / pdfTeX | PDF bytes lrs / pdfTeX |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| startup + format load | no page | 15 | 47.977 (0.128) | 40.949 (0.203) | **1.172** | 1.170 | 47.4 / 40.4 | 47,072 / 25,376 | — |
| macro `\csname` | 1,000,000 lookups | 9 | 540.539 (1.057) | 325.305 (1.145) | **1.662** | 1.661 | 539.9 / 324.5 | 47,076 / 25,396 | — |
| macro `\ifx` | 1,000,000 comparisons | 9 | 481.922 (2.108) | 321.798 (1.351) | **1.498** | 1.498 | 481.2 / 320.3 | 47,216 / 25,396 | — |
| hello article | 1 page | 10 | 70.089 (0.179) | 59.199 (0.301) | **1.184** | 1.182 | 69.5 / 58.6 | 47,194 / 26,992 | 12,834 / 12,864 |
| long article | 55 pages, 23,033 source words | 7 | 215.089 (0.929) | 127.746 (0.396) | **1.684** | 1.678 | 214.3 / 127.0 | 47,220 / 27,372 | 154,022 / 154,359 |
| xcolor+graphicx+hyperref | 1 page, 7 images, links | 9 | 215.360 (0.214) | 150.943 (0.526) | **1.427** | 1.428 | 214.7 / 150.2 | 47,108 / 28,400 | 29,680 / 29,766 |

PDF sizes are now close to pdfTeX because Type 1 subsetting has landed since
the 2026-11-11 report (long 154,022 B here vs 204,613 B then; hello 12,834 vs
35,963; gx 29,680 vs 71,990).  This is an output-size change, not a speed
claim.

## Two real workloads (warm-aux one-pass)

Source and converged aux come from the locked 108-case snapshot.  Each sample
is a fresh copy of the same prepared source plus the same pass-3 aux; one
final pass is timed.  This is **not** a clean-source full build and says
nothing about total multi-pass cost by itself.

| Case | Pages | n | lrs median ms (MAD) | pdfTeX median ms (MAD) | Ratio | Paired ratio | CPU ms lrs / pdfTeX | Peak RSS kB lrs / pdfTeX | PDF bytes lrs / pdfTeX |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| arXiv:2611.14493 (custom font/CMap, `main.bbl`) | 10 | 7 | 1040.390 (3.019) | 848.684 (0.730) | **1.226** | 1.227 | 1038.7 / 847.5 | 64,400 / 34,552 | 585,407 / 577,493 |
| arXiv:2401.02010 (`\middle`/math, no external tools) | 27 | 7 | 417.405 (8.474) | 274.222 (2.969) | **1.522** | 1.478 | 407.9 / 273.2 | 47,104 / 34,540 | 389,815 / 389,941 |

The lrs one-pass PDFs are **byte-identical** to the retained current-candidate
PDFs (`8efeabda…` for 2611.14493, `f929b9a3…` for 2401.02010), and the pdfTeX
one-pass PDFs are byte-identical to the locked reference PDFs (`8990b425…`
and `7d66687a…`).  Post-pass aux remained byte-identical to the input aux for
both engines.

## Phase inference (cautious)

Subtracting the no-page startup median is only an indicative phase split; it
is not a cycle attribution and the startup case still includes process setup,
format I/O and interpreter startup.

| Workload | lrs startup share | pdfTeX startup share | lrs work beyond startup ms | pdfTeX beyond startup ms | Indicative ratio beyond startup |
|---|---:|---:|---:|---:|---:|
| macro `\csname` | 8.9 % | 12.6 % | 492.6 | 284.4 | 1.73 |
| macro `\ifx` | 10.0 % | 12.7 % | 433.9 | 280.8 | 1.55 |
| hello | 68.5 % | 69.2 % | 22.1 | 18.3 | 1.21 |
| long 55 pages | 22.3 % | 32.1 % | 167.1 | 86.8 | 1.93 |
| gx package/images | 22.3 % | 27.1 % | 167.4 | 110.0 | 1.52 |
| 2611.14493 warm-aux | 4.6 % | 4.8 % | 992.4 | 807.7 | 1.23 |
| 2401.02010 warm-aux | 11.5 % | 14.9 % | 369.4 | 233.3 | 1.58 |

The useful conclusions are limited: startup is a modest fixed cost
(48.0 ms, 1.17×) and is now ~22 % of the fast 55-page case, so most of that
gap is in macro execution / layout / shipout rather than start/load.  The
1.66× macro controls and the 1.43× image article show that the cost is not
confined to page count.  The real 10-page custom-font case at 1.23× is the
mildest multi-page result measured here; the 27-page math case at 1.52× is not
explained by startup.

## Correctness evidence (outside timed samples)

* All timed samples and warmups exited 0 with **zero** log lines starting
  `!`.  Macro cases ended with identical
  `CSNAME-COUNT=1000000` / `IFX-COUNT=1000000` in both engines.
* Public strict gate `scripts/pdf-verify.py` passed on **all pages** of all
  three fixed PDF outputs: hello 1 page, long **55/55 pages**, gx 1 page
  (page count, MediaBox, whitespace-normalized decompressed content streams,
  144 dpi RGB rasters).
* Text extraction, font inventories (after subset-prefix stripping) and
  decoded `ToUnicode`/CMaps are equal for hello/long/gx.
* `.aux` is byte-equal for hello/long/gx.  The separate two-pass gx build has
  byte-equal `.aux`, `.out` and `.toc`; its final PDF passes the same strict
  gate, font and CMap checks.
* Feature-status probe with the genuine format (11 `STATUS-` fields, one log
  line, equal under both engines): `\meaning\@@end`, `\middle`,
  `\pdffontattr`, `\pdfnobuiltintounicode`, `\letterspacefont`, `\tagcode`;
  actual `\letterspacefont` name `cmr10+73ls`, tagcode base/ls values 1/1,
  `\pdffontattr` and `\pdfnobuiltintounicode` execution, and box construction.
  This is a status check, not a new PDF-parity claim.
* Real cases: both engines exit 0, zero TeX errors; pages 10/10 and 27/27;
  strict gate passes against the retained candidate PDF, the locked pdfTeX
  reference PDF and each other; text/fonts/CMaps equal; post-pass aux
  unchanged (`.aux`, `.bbl`, `.out` for 2611.14493; `.aux` for 2401.02010).
* Source/reference hashes stable: `crates/`+`scripts/`+fixtures+format+
  binaries tree digest `26d3a67481caf698294d761e809245fdccb7cf54b06e4c55986fb1408fa33e0e`
  before and after; release binary, format, oracle, pdfTeX format and retained
  debug binary hashes unchanged.  The old benchmark fixtures/raw/helper were
  not modified (`git status` shows only the new report directory).

## Optional short profile (ranking only, not timings)

`docs/trial/profiling-2026-11-11/tools/lrsprof.c` was reused unchanged: a
500 µs `ITIMER_PROF` `LD_PRELOAD` sampler on the separate frame-pointer
profile build.  Three fresh 55-page processes produced 657 stacks (220/218/219);
each exited 0 with zero errors and a 154,022 B PDF.  The absolute top timed
case is the synthetic `macro-csname` control (540.5 ms); the single-profile
budget was spent on the 55-page page-producing workload because it exercises
the layout/PDF path this baseline is meant to rank.  This is one profile, not
two.  Percentages are sample shares, not benchmark times; 15.2 % of leaves are
unresolved `external` shared-library frames and the stack walk is biased on
inlining.

Inclusive shares in the long case:

| Frame / phase | Inclusive share |
|---|---:|
| `Vm::main_control` | 76.3 % |
| `Vm::dispatch` | 62.4 % |
| `Vm::leader_ship` / `ship_out_box` / `ship_out_inner` | 34.1 / 31.7 / 30.4 % |
| `Vm::vlist_out` / `hlist_out` | 26.5 / 26.2 % |
| `Vm::vf_output_char` / `pdf_emit_char` | 25.3 / 25.1 % |
| `Vm::pdf_font_for` | 21.2 % |
| `Vm::line_break` / `LineBreaker::run` | 14.2 / 13.7 % |

Leaf shares: unresolved `external` 15.2 %, `malloc` 4.7 %, `__libc_free`
4.7 %, `Option<NodeSlot>::as_ref` 4.1 %, `Vm::get_next` 3.7 %, `Node::clone`
2.7 %, `pdf::content::divide_scaled` 2.3 %, `LineBreaker::try_break_inner`
1.8 %, miniz deflate 1.7 %, SipHash write 1.5 %, `NodeSlot::clone` 1.5 %,
`NodeArena::alloc` 1.2 %, `FontInfo::clone` 1.2 %.  Recurrence edges include
`vlist_out` 53.0 %, `flush_node_list` 8.8 %, `copy_node_list` 8.4 %, and
`FontInfo::clone` under `pdf_font_for` 5.6 %.

Cautious reading: shipout/PDF emission is the largest coherent block in this
long case, with font lookup/clone visible inside it; allocator and node
copy/flush traffic is the next distributed block; line breaking is ~14 %.
There is no single credible small fix from these shares.  The exact next step
is a **counter-instrumented, non-timed** run of long + 2611.14493 recording:
`pdf_font_for` calls/cache hits/misses and `FontInfo` bytes cloned per page;
`pdf_emit_char`/`vf_output_char` counts; malloc/free bytes and counts; and
`copy_node_list`/`flush_node_list` node counts.  Only after those counts
should an optimisation be proposed.

## Snapshot / checkpoint API inventory (read-only)

| Surface | Location | Current behaviour |
|---|---|---|
| `FormatState::capture` / `restore` | `crates/lrs-vm/src/snapshot.rs:235`, `:540` | `pub(crate)` structural snapshot of the interpreter state, used by `dump.rs` and format/snapshot tests.  No public CLI or SDK checkpoint API. |
| `Vm::load_format` | `crates/lrs-vm/src/dump.rs:223` | Checks magic/version 33, bincode-deserializes `FormatState`, restores tables, validates fonts/PDF graphs. |
| `scrub_loaded_state` | `crates/lrs-vm/src/dump.rs:405` | After restore, resets `input_stack`, `buffer`, `files`, `param_stack`, `pstack`, `nest`, `cur_list`, box stacks, condition stack, job/log state, etc.  The loaded format starts a fresh document. |
| `SemanticNest::clang` | `crates/lrs-vm/src/nodes.rs:1765` | `#[serde(skip)]`; recovered for structural snapshots from `prev_graf`/last whatsit, not format state. |
| `SemanticNest::delim_ptr` | `crates/lrs-vm/src/nodes.rs:1779` | `#[serde(skip)]`; the most recent `\left`/`\middle` noad for `fin_mlist`.  The comment states a math group cannot span a format boundary and the loader discards the semantic nest. |
| Runtime PDF state | `crates/lrs-vm/src/dump.rs` after restore | `pdf_doc`, font cache, `pdf_font_attr` state and PDF/VF runtime maps are reset or not format state. |

Conclusion: **mid-document resumability is not supported.**  The `.lfmt`
format is a startup snapshot that is explicitly scrubbed of the semantic nest,
input stack and page/list continuation; normal loading is not incremental
editing and format-load time must not be reported as editing latency.  A
serialized unfinished `\left…\middle…` continuation is not supported because
`delim_ptr` is serde-skipped; the internal structural snapshot path is also not
a public checkpoint facility.

## Limits

* One machine, one pinned CPU, `powersave`, warm page cache, one session; no
  hardware-cold, thermal, or interactive-edit-speed claim.  n=7 for the
  55-page and real cases, 9–15 for controls; no replication run, so small
  differences from 2026-11-11 are not attributed to source changes.
* The six fixed workloads are not a corpus; the two real cases are explicit
  warm-aux one-pass measurements, not clean-source full builds and not broad
  coverage.  Full 108-case status remains 106 passes plus the two accepted
  limitations; nothing here revalidates or widens that checkpoint.
* PDF byte identity is not a goal; whole-file bytes differ for fixed outputs
  (object order/IDs/dates/Producer).  The real-case ties to retained
  candidate/reference happened to be byte-identical.
* Profile shares are coarse (657 samples, unresolved external frames) and come
  from a separate instrumented build; they are not performance results.
* No production optimisation, schema change, format rebuild, guard/normalizer/
  font/source-document change, exception change, PR or push to main/trial/
  sibling branches was made.  No marketed speedup, 100 % compatibility or
  performance-exit claim is made.

## Ranked next action

1. **Measure the shipout/PDF font-emission block before changing it.**  Profile
   inclusive `leader_ship` 34 %, `pdf_font_for` 21 %, `pdf_emit_char`/
   `vf_output_char` 25 %; add temporary counters for font-cache hits/misses,
   `FontInfo` clone bytes, glyph/string emission and page counts on long +
   2611.14493.  Confirm whether lookup/clone or content-number formatting is
   the real cost.
2. **Measure allocation and node-copy traffic.**  `malloc`+`free` ~9.4 % of
   leaf samples; recursive `copy_node_list`/`flush_node_list` and `Node`/
   `NodeSlot` clones are visible.  Count allocations/frees/bytes by call site
   (scanner/expand vs box copy) before selecting one change.
3. **Measure macro expansion.**  `\csname` 1.66× and `\ifx` 1.50× are the
   largest absolute lrs times and remain ~1.7×/1.6× after subtracting startup;
   count token-list allocations and `back_input`/argument clones in the same
   non-timed binary.
4. **Keep startup/format-load work separate.**  At 48.0 ms (1.17×) it is a
   fixed cost and ~22 % of the long case; a controlled breakdown of
   deserialize vs restore vs startup I/O is useful, but it is not the main
   end-to-end gap and is not incremental editing.

## Reproduction / raw data

Helper and fixtures links, all committed:

* `docs/trial/performance-baseline-2026-11-14/bench_baseline.py`
* `docs/trial/performance-baseline-2026-11-14/verify_baseline.py`
* `docs/trial/performance-baseline-2026-11-14/bench_real_cases.py`
* `docs/trial/performance-baseline-2026-11-14/verify_real_cases.py`
* `docs/trial/performance-baseline-2026-11-14/status-probe.tex`
* `docs/trial/performance-baseline-2026-11-14/commands.sh`
* `docs/trial/performance-baseline-2026-11-14/fixtures.sha256` (all 14
  original fixed-workload files, byte-unchanged)
* `docs/trial/performance-baseline-2026-11-14/retained-evidence.sha256`
  (old helper/raw, retained format/debug binary, pinned oracle/format)

Raw evidence is deliberately **outside git** under
`/home/philip/.cache/latex-rs-perf-baseline-2026-11-14/`:

* `raw/raw-baseline.json`, `raw/samples-baseline.csv` – six-workload every-run
  wall/CPU/RSS/PDF/exit/load/frequency records, configuration, commands,
  fixture hashes and before/after tree digest.
* `raw/raw-real-cases.json`, `raw/samples-real-cases.csv` – warm-aux one-pass
  records, exact commands, aux input/output hashes, retained candidate/
  reference paths and hashes.
* `verification/verification-baseline.json`,
  `verification/verification-real-cases.json` – strict-gate results, text/
  fonts/CMap, aux, status probe, two-pass gx, post-run hashes.
* `profile/profile-leaves.txt` and `profile/run{1,2,3}/stacks.txt` – optional
  sampler output (profile-only build).
* `logs/build.log`, `logs/build-profile.log`, `logs/bench.out`,
  `logs/verify.out`, `logs/bench-real.out`, `logs/verify-real.out`.
* `raw-sha256.txt` – self-excluding manifest over all of the above
  (1,333 files, sha256 `a15e1400847b073db37a6a8606f7befa6017b966120f73714a4504c0952d1c0a`;
  verify with `cd <cache> && sha256sum -c raw-sha256.txt`).

Build targets are under `…/.cache/latex-rs-build-tmp/` and were not cleaned:
`perf-baseline-2026-11-14-target` (181 MB) and
`perf-baseline-2026-11-14-profile-target` (288 MB).  No old evidence target or
raw directory was removed or rewritten.
