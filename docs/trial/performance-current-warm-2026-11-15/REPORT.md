# Current warm-compile measurement and profile bundle — 2026-11-15

Read-only research.  No engine/test/script/bench/Cargo/vendor change, no
optimisation, no checkpoint widening, no format rebuild, no corpus/reference
rerun, no PR.  This is one bounded matched measurement plus separate diagnostic
profiles on the current reviewed engine at
`7517ed63859e9cd1526ae6af9767ef31b6c05fac`.  It is **not** a benchmark-exit,
speedup, compatibility or V11 speed claim.

## Result in one paragraph

On one pinned CPU, warm page cache, fresh process per sample, the current
ordinary release engine is still slower than pinned pdfTeX on every measured
workload, but the matched ratios are lower than the 2026-11-14 baseline on
every page-producing case and both macro controls.  Median lrs/pdfTeX ratios
are **1.167** startup+format load, **1.539** `\csname`×10⁶, **1.411**
`\ifx`×10⁶, **1.187** hello, **1.391** long 55-page, **1.397** package/image
article, **1.197** warm-aux 10-page 2611.14493, and **1.406** warm-aux
27-page 02010.  Two late 2611.14493 primary samples ran 25–30 % slower in CPU
time without any detected competing engine/build; they are retained and
reported, not discarded, and a same-session n=7 replica did not reproduce the
tail.  The clearest current allocation block is no longer `FontInfo` cloning
(now 2/22 cold misses and 23/225 allocations on long/14493): it is macro
argument/token-list construction — `temp_head.clone()` plus
`TokenList::new` account for **49.3 % of allocation calls / 32.1 % of allocated
bytes** on 2611.14493 and **43.3 % / 27.4 %** on 2401.02010, while `\csname`
remains interpreter-bound and unexplained.  Startup is now 27.7 % of the
55-page lrs wall time, and its profile points at format deserialization plus a
scratch `Vm::new`/kpse initialization inside `load_format`.

## First-read and scope

* Actual launch `2026-11-15T04:10:02Z` (Sunday).  `docs/trial/MANAGER-NOTES.md`
  and `docs/trial/PLAN.md` were read first.  Pause
  `75b3d8e5-e3ff-45ee-bf56-ee5278c612be` was verified enabled/bound to manager
  `c5ec5f34-3310-45d2-a5f1-ab3c9e8e6a47`, next `2026-11-16T00:55Z`, before
  launch.  Hard stop is that time.
* Base `7517ed63859e9cd1526ae6af9767ef31b6c05fac` (merged reviewed V11 graph
  repair `0e4502b4`, verified `4795a809`).  `git diff 7517ed63 -- crates
  scripts bench Cargo.toml Cargo.lock vendor` is empty before and after; the
  evidence branch adds docs only.
* No repeated V11/full native suite/108-case/reference campaign and no format
  build.  Prior full `579/0/66` and repair library `247/0/41` are supplied
  history, not re-run here; **no new full-count claim**.
* Corpus status remains 106 verified full passes plus accepted 14505 FAIL and
  08149 NOVERDICT; font-six-only deferral unchanged.  Nothing here widens or
  revalidates that checkpoint.
* V11 is a correctness feature.  No checkpoint latency benchmark or V11 speed
  claim is made.  Mid-document/same-process resumability is still not a public
  facility; this bundle measures **fresh-process warm-cache + warm-aux one-pass**
  compilation only.

## Revision, toolchain and artifacts

| Item | Value |
|---|---|
| Branch / base | `t3/warm-compile-research-bundle` / `7517ed63` |
| Engine source | byte-identical to `7517ed63` over `crates`, `scripts`, `bench`, `Cargo.toml`, `Cargo.lock`, `vendor`; source-tree digest `f0091674…890d3533` before and after |
| Current release | `…/perf-current-warm-2026-11-15-target/release/lrs-vm`, 4,163,120 B, SHA-256 `59453d72c6fb47088108c08d6cd2f632f2881e6b06a2146eb73737fc1d1ae8eb`; preserved as `bin/lrs-vm-release-7517ed63` |
| Format | retained `…/etex-middle-delimiters-2026-11-13/pdflatex.lfmt`, 11,326,570 B, SHA-256 `a527f09a4bfdee2c0bcd1457912932d1ccbda9d9ec64d3481dd37c91fa78eaea`, schema 33 |
| pdfTeX oracle | `…/.TinyTeX/bin/x86_64-linux/pdftex`, 2,405,736 B, SHA-256 `1c5ff71156ee990c3a18402cf06d3671ecf748bd84fb3983dbd5d62b600bc40b`, 3.141592653-2.6-1.40.29 |
| pdfTeX format | `…/.TinyTeX/texmf-var/web2c/pdftex/pdflatex.fmt`, 2,314,253 B, SHA-256 `4fb197f633d4b0924776913d11f87e29db1713d37e97b28e764d1e7c01260946` |
| Profile binary (not timed) | `bin/lrs-vm-profile-7517ed63`, 23,370,832 B, SHA-256 `d898ecb5a5f70567bfc27a216184ead316f3490c27bd39ba31715448d58029dc`; `debug=1`, `strip=false`, frame pointers |
| Counter binary 1 (not timed) | `bin/lrs-vm-counter-7517ed63`, 4,283,328 B, SHA-256 `574c152706dae2a684309384d343d33b11fddbd1053e17222e2bf1d4eeec47be` |
| Counter binary 2 (not timed) | `bin/lrs-vm-counter2-7517ed63`, 4,273,512 B, SHA-256 `c438a67b7825ee44f618d235afc2b7d8646c4a9098ee481d5362a9f2626ea09d` |
| Diagnostic patch | `evidence/diagnostic.patch`, 20,356 B, SHA-256 `81708ff1ed9704dd70d607b5a2c58816d7f58635d5acc64a1781dd8abf4b7065`; source restored, no net change |
| Toolchain | rustc 1.99.1 (`58cf8f9c3` 2026-10-13), cargo 1.99.1 (`5f94df478` 2026-08-27) |
| Machine | i5-1135G7, 4 cores/8 threads, 6.6 GiB RAM, Ubuntu 25.10, kernel 6.17.0-41-generic; `powersave`, CPU 3, observed 391–4200 MHz snapshots |
| Build | `CARGO_INCREMENTAL=0`, jobs 1, `TMPDIR=/var/tmp`, `SOURCE_DATE_EPOCH=946684800`; release opt-level 3/thin LTO/CGU 1/panic abort/strip; own target, serial reuse |
| Storage | root free 2.7 GiB at launch, 2.1 GiB after evidence; no pre-existing target/evidence removed; build+evidence well under the 1 GiB new budget |

The release binary was copied out before any profile/counter rebuild.  Profile
and counter binaries are separate byte artifacts and were never used for a
timed number.

## Predeclared matrix and method

The matrix, sample counts, environment, interference rule and statistics were
written in `PREDECLARATION.md` before the timed campaign; helper sources were
frozen by `helper-lock.sha256`.  Files: `bench_current.py`,
`verify_current.py`, `status-probe.tex`.

* Eight rows: startup + format load; `\csname` 1M; `\ifx` 1M; hello 1 page;
  long 55 pages; `xcolor+graphicx+hyperref` 1 page; pinned warm-aux one-pass
  2611.14493 (10 pages) and 2401.02010 (27 pages).
* Two warmups per engine/case discarded, then **n=7** accepted samples per
  engine (real rows also n=7).  Alternating engine order by repetition.
* Every sample is a new process in a fresh directory with identical
  source/assets/aux; explicit cache pre-read; no cache drop.
* CPU 3; wall spawn→`wait4`; CPU/user/sys and peak RSS from child `rusage`;
  before/after load, frequency, governor and competing-process snapshots.
* Flags on both engines: `-interaction=batchmode -no-shell-escape
  -fmt=<absolute> -jobname=<fixed> -progname=pdflatex <same source>`.
  Frozen environment: `SOURCE_DATE_EPOCH=946684800`, `FORCE_SOURCE_DATE=1`,
  `TZ=UTC`, `LC_ALL=C`, `LANG=C`, `TMPDIR=/var/tmp`.
* Real cases receive the identical converged pass-3 aux from the immutable
  corpus snapshot; no external tool is run.  This is one final pass, not a
  clean-source full build and not a multi-pass total.
* Interference rule: discard/retry only for a visible competing engine/build,
  load1 > 2.0, timeout, nonzero exit, any `!` log line, missing PDF or wrong
  page count.  A correctness failure aborts instead of being hidden.  All
  attempts are retained.  Primary and replica had **0 discarded samples**.

## Matched results

Ratios are lrs/pdfTeX; paired ratio is the median of same-repetition pairs,
paired by repetition index with equal samples retained.  Values are current
session only; no old median is spliced in.

| Workload | n | lrs median ± MAD ms | pdfTeX median ± MAD ms | Ratio of medians | Paired ratio | CPU ms lrs / pdfTeX | Peak RSS kB lrs / pdfTeX | PDF bytes lrs / pdfTeX |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| startup + format load | 7 | 49.410 ± 0.265 | 42.355 ± 0.537 | **1.167** | 1.158 | 48.3 / 41.4 | 47,104 / 36,656 | — |
| macro `\csname` ×10⁶ | 7 | 500.207 ± 2.008 | 325.088 ± 1.570 | **1.539** | 1.541 | 497.4 / 324.0 | 47,180 / 36,812 | — |
| macro `\ifx` ×10⁶ | 7 | 454.480 ± 0.314 | 322.150 ± 1.832 | **1.411** | 1.410 | 453.5 / 321.1 | 47,108 / 36,976 | — |
| hello, 1 page | 7 | 70.941 ± 0.319 | 59.771 ± 0.299 | **1.187** | 1.183 | 69.8 / 58.7 | 47,152 / 38,968 | 12,834 / 12,864 |
| long, 55 pages | 7 | 178.317 ± 0.247 | 128.231 ± 0.625 | **1.391** | 1.391 | 177.1 / 127.0 | 47,152 / 39,124 | 154,022 / 154,359 |
| gx package/images, 1 page | 7 | 212.112 ± 0.380 | 151.843 ± 0.687 | **1.397** | 1.397 | 211.0 / 150.8 | 47,104 / 39,348 | 29,680 / 29,766 |
| 2611.14493, 10 p, warm aux | 7 | 1019.912 ± 5.869 | 852.298 ± 4.534 | **1.197** | 1.197 | 1013.4 / 849.6 | 64,516 / 39,592 | 585,407 / 577,493 |
| 2401.02010, 27 p, warm aux | 7 | 382.773 ± 1.421 | 272.213 ± 0.865 | **1.406** | 1.405 | 381.6 / 271.2 | 47,176 / 41,652 | 389,815 / 389,941 |

The 2611.14493 paired ratios are, in repetition order:
`1.1968, 1.2047, 1.1873, 1.1881, 1.1835, 1.4975, 1.5420`.  Repetitions 5–6
are the retained tail described under “Unexplained bins”; the median (1.197)
is the primary summary, the full list is the honest distribution.  The other
rows have no comparable tail.  Raw arrays are in
`evidence/raw/raw-current.json` and `samples-current.csv`.

### Is warm compilation improving?

Against the 2026-11-14 baseline’s **ratios** (not old absolute medians), the
current matched ratios moved as follows.  The source between sessions includes
the reviewed font-resolution, backed-up-token and opt-in tracking wins, plus
V11 correctness work; this is a direction, not a controlled attribution.

| Workload | 2026-11-14 ratio | Current ratio | Ratio change |
|---|---:|---:|---:|
| startup | 1.172 | 1.167 | −0.005 |
| `\csname` | 1.662 | 1.539 | **−0.123** |
| `\ifx` | 1.498 | 1.411 | **−0.087** |
| hello | 1.184 | 1.187 | +0.003 |
| long | 1.684 | 1.391 | **−0.293** |
| gx | 1.427 | 1.397 | −0.030 |
| 2611.14493 | 1.226 | 1.197 | −0.029 |
| 2401.02010 | 1.522 | 1.406 | **−0.116** |

So: page-producing warm compiles are improving, most clearly the long and math
cases; startup and hello are flat; `\csname` remains the worst control and is
not fixed.  The 2611.14493 gain is small and its primary distribution has a
tail.  Do not read this table as a time series or as attribution to any one
commit.

## Phase inference (cautious)

Subtracting the no-page startup median is indicative only; startup contains
process setup, format I/O, bincode/restore, a scratch `Vm::new`/kpse init and
interpreter setup, not just a shared fixed cost.

| Workload | lrs startup share | pdfTeX startup share | lrs work beyond startup ms | pdfTeX beyond startup ms | Indicative ratio beyond startup |
|---|---:|---:|---:|---:|---:|
| `\csname` | 9.9 % | 13.0 % | 450.8 | 282.7 | 1.59 |
| `\ifx` | 10.9 % | 13.1 % | 405.1 | 279.8 | 1.45 |
| hello | 69.6 % | 70.9 % | 21.5 | 17.4 | 1.24 |
| long | 27.7 % | 33.0 % | 128.9 | 85.9 | 1.50 |
| gx | 23.3 % | 27.9 % | 162.7 | 109.5 | 1.49 |
| 2611.14493 | 4.8 % | 5.0 % | 970.5 | 809.9 | 1.20 |
| 2401.02010 | 12.9 % | 15.6 % | 333.4 | 229.9 | 1.45 |

Startup is now a **larger share of long** than in the prior report because the
long case itself got faster.  A startup/format-load win therefore has broad
fresh-process leverage, while the real macro-heavy cases need work inside
expansion/scanning.

## Profile evidence

`perf_event_open` is unavailable (`kernel.perf_event_paranoid=4`); no policy
change, package install or valgrind.  The retained `lrsprof.c` SIGPROF
frame-pointer sampler was rebuilt unchanged and preloaded into the separate
profile binary.  Three fresh runs per case (ten for startup), 500 µs sampling.
Percentages below are sample shares, not benchmark times.  Inclusive shares
overlap and are not additive; leaf shares are biased by inlining and 10.8–33.7 %
unresolved `external` frames across cases.

| Case | samples | Main source-correlated inclusive owners | Useful leaf shares |
|---|---:|---|---|
| startup | 460 | `load_format` 52.8 %, `Vm::new` 38.9 %, kpse init 37.6 %, `run` 53.7 % | `read_exact` 5.0 %, SipHash write 4.4 %, `copy_nonoverlapping` 3.7 %, `set_position` 2.8 %, `external` 33.7 % |
| long 55 p | 539 | `main_control_loop` 72.2 %, `dispatch` 52.9 %, `leader_ship` 20.6 %, `ship_out_box` 18.2 %, `line_break` 17.4 %, `load_format` 12.8 %, `vlist_out` 11.9 %, `hlist_out` 11.5 % | `get_next` 6.3 %, `Option<NodeSlot>::as_ref` 5.0 %, `Node::clone` 4.3 %, `divide_scaled` 3.3 %, `try_break_inner` 3.0 %, malloc+free 5.4 %, `external` 13.4 % |
| macro `\csname` | 1532 | `get_x_token` 80.6 %, `expand` 56.3 %, `drop_glue<ScannedValue>` 55.0 %, `get_next` 40.0 %, `do_cs_name` 23.6 %, `conditional` 21.3 % | `get_next` 24.4 %, `Token::kind` 5.6 %, `Payload::as_value` 4.8 %, `get_x_token` 4.4 %, malloc+free 3.8 %, `external` 8.6 % |
| 2611.14493 | 3111 | `get_x_token` 50.4 %, `dispatch` 46.5 %, `get_next` 34.3 %, `expand` 31.4 %, `scan_toks` 28.5 %, `TokenList::new` 27.5 %, `macro_call` 22.6 %, `assign_def` 19.1 %, `leader_ship` 16.3 %, `ship_out_box` 16.1 % | `get_next` 17.9 %, `external` 10.8 %, miniz `find_match` 6.7 %, `Token::kind` 4.2 %, malloc 4.1 %, `Payload::as_value` 3.0 %, `macro_call` 2.1 % |
| 2401.02010 | 1166 | `get_x_token` 49.6 %, `dispatch` 39.2 %, `expand` 38.1 %, `drop_glue<ScannedValue>` 37.7 %, `TokenList::new` 33.3 %, `scan_toks` 32.3 %, `get_next` 30.9 %, `conv_toks` 23.2 %, `macro_call` 20.9 %, `back_list` 18.7 % | `get_next` 16.9 %, `external` 13.6 %, malloc 4.2 %, `Token::kind` 3.7 %, `Payload::as_value` 2.7 %, miniz 2.6 % |

`pdf_font_for` is no longer a top source owner; this is consistent with the
counter evidence below, not proof that all shipout/font work is cheap.  Long
still spends a coherent block in shipout (`leader_ship` 20.6 %, `ship_out_box`
18.2 %, `vlist_out`/`hlist_out` 11.9/11.5 %).  Both real cases are dominated by
expansion/scanning/token-list construction, not by page count alone.

Raw symbolized profiles are in `evidence/profile/*-symbolized.txt`; raw stacks
are under `evidence/profile/raw/`.

## Allocation counters

A temporary local patch added a counting global allocator plus exact
allocator-snapshot brackets around selected expressions.  Counter binary 1
(`574c1527…`) and counter binary 2 (`c438a67b…`, adding `TokenList::new` and
`back_list`) were built separately, run once per input, never timed, and the
source was fully restored (`diagnostic.patch` is evidence).  Bracketed counts
include nested work between snapshots; global totals include file I/O,
layout and PDF work.  “Node allocs” are logical `NodeArena::alloc` calls, not
heap allocations.  Percentages are of the run’s global allocator totals.

| Case | total alloc calls / bytes | `temp_head.clone` calls; allocs / bytes | `TokenList::new` calls; allocs / bytes | `back_input` calls; allocs / bytes | `pdf_font_for` calls; resource hits/misses; clone allocs / bytes |
|---|---:|---:|---:|---:|---:|
| long 55 p | 1,416,749 / 209,199,963 | 97,956; 140,926 / 8,966,232 (9.95 % calls, 4.29 % bytes) | 143,131; 143,131 / 9,565,608 (10.10 %, 4.57 %) | 65,458; 2 / 7,680 | 135,498; 135,496 / 2; 23 / 7,877 |
| macro `\csname` | 4,429,679 / 124,801,509 | 378; 529 / 24,316 (0.01 %, 0.02 %) | 19,832; 19,832 / 1,872,632 (0.45 %, 1.50 %) | 3,000,154; 0 / 0 | 0; 0 / 0; 0 / 0 |
| 2611.14493 | 9,576,201 / 855,268,586 | 1,660,689; 2,375,582 / 117,263,132 (24.81 %, 13.71 %) | 2,348,625; 2,348,625 / 157,164,240 (24.53 %, 18.38 %) | 1,191,628; 3 / 17,920 | 37,158; 37,136 / 22; 225 / 72,123 |
| 2401.02010 | 3,889,033 / 339,354,966 | 578,811; 853,342 / 42,240,288 (21.94 %, 12.45 %) | 828,634; 828,634 / 50,655,432 (21.31 %, 14.93 %) | 414,244; 3 / 17,920 | 53,300; 53,275 / 25; 249 / 91,148 |
| startup | 429,605 / 53,798,483 | 378; 529 / 24,316 | 19,832; 19,832 / 1,872,432 | 153; 0 / 0 | 0 |

Key readings:

* **Font clone is fixed.**  Long: 135,496/135,498 resource hits and only 2
  misses; 23 clone allocations / 7,877 B, versus the prior reported
  270,996 clone calls / 614,086,100 clone-alloc bytes.  14493: 22 misses;
  225 allocations / 72,123 B, versus 74,316 calls / 165,915,414 B.  The hot
  path no longer deep-clones `FontInfo`.
* **Backed-up token is fixed for controls.**  `\csname`/`\ifx` `back_input`
  now perform **zero** allocations across 3.0 M/2.0 M calls; long/real have
  only 2–3 allocations (input-stack growth).  The prior macro report measured
  6,000,308 / 4,000,308 allocation calls there.
* **The remaining real-case allocation block is macro arguments and token
  lists.**  `temp_head.clone` + `TokenList::new` = 49.33 % of calls / 32.09 %
  of bytes on 2611.14493, 43.25 % / 27.37 % on 2401.02010, 20.05 % / 8.86 %
  on long, but only 0.46 % / 1.52 % on `\csname`.  This is the opposite of the
  `\csname` control and explains why a page/macro-heavy real document and a
  synthetic control need different next steps.
* **Long is not only token work.**  Logical `NodeArena` allocations 710,993;
  `copy_node_list` 123,773 calls / 419,760 visits; `flush_node_list` 196,922
  calls / 691,300 visits; 55 `ship_out_box` calls.  The profile’s long
  node-copy/free leaves and shipout block are consistent with this.
* **Startup is not format hashing.**  Ordinary `Vm::new`/`load_format` leaves
  the tracking identity `None`; the profile shows bincode/deserialize,
  `read_exact`, SipHash, `Vm::new` and kpse initialization, not an 11 MB
  SHA-256 pass.  The opt-in tracking design is doing what it claims.

## Untimed correctness evidence

`verify_current.py` ran after timing and returned `ALL_PASS`; `failures` is
empty.

* All warmups and accepted samples: exit 0, zero `!` log lines, expected page
  counts, identical input tree/seed hashes; macro `COUNT=` markers equal.
* Public strict `scripts/pdf-verify.py` passed every page of hello, long
  **55/55**, gx, 2611.14493 **10/10**, 2401.02010 **27/27**; text, font
  inventory after subset-prefix stripping and decoded `ToUnicode`/CMaps equal.
* Full auxiliary-suffix key union checked (`.aux .bbl .bcf .idx .ind .lof .lot
  .nav .out .snm .toc`); fixed cases lrs vs pdfTeX equal; real post-pass aux
  equal to the supplied converged pass-3 aux for both engines.
* Real PDFs: lrs equals retained current candidate
  `8efeabda…` / 585,407 B and `f929b9a3…` / 389,815 B; pdfTeX equals locked
  reference `8990b425…` / 577,493 B and `7d66687a…` / 389,941 B.  No reference
  was silently swapped.
* Fixed output continuity: hello `cd288fde…` 12,834 B, long `10899439…`
  154,022 B, gx `a8e6df63…` 29,680 B, all unchanged from the retained
  baseline hashes.
* Two-pass gx aux/out/toc and strict PDF gate pass; genuine-format status
  probe is byte-identical between engines: one log line with 11 `STATUS-`
  markers (`END`, `MIDDLE`, `FONTATTR`, `NOBUILTIN`, `LSFONT`, `TAGCODE`,
  `LS-NAME`, `LS-TAG-BASE`, `LS-TAG-LS`, `ATTR-DONE`, `BOX-DONE`).
* Pins rechecked after: format, oracle, oracle format and current binary
  unchanged; source-tree digest stable.  Ordinary tracing/tracking is disabled
  (no tracing flags, ordinary `Vm::new`).  No engine/test/script/bench/Cargo/
  vendor change.

## Unexplained bins (not discarded, not calibrated)

1. **`\csname` remains the worst ratio** at 1.539 (1.541 paired), versus 1.662
   in the prior baseline.  The replica was stable at 1.528 paired, with one
   low ratio caused by a slower pdfTeX sample.  The old within-run bimodality
   was not reproduced here; it is still not explained.  The profile is
   interpreter-heavy (`get_x_token` 80.6 %, `expand` 56.3 %, `get_next`
   40.0 % inclusive), not allocation-heavy.  No claim that anything “fixed”
   it.
2. **2611.14493 primary tail.**  Repetitions 5–6 were 1269.3/1329.8 ms lrs
   (CPU 1267.9/1328.3 ms) while repetitions 0–4 were 1012.7–1023.4 ms; the
   pdfTeX samples stayed 847.6–862.4 ms.  No competing engine/build was
   visible, load1 stayed 0.60, and page/aux/gate checks passed.  The tail is
   retained; the primary median is 1019.9 ms.  A same-session n=7 replica had
   all lrs samples 1008.3–1018.4 ms and a 1.181 paired ratio, so the tail did
   not reproduce.  It is not called noise or a regression; the cause is
   unresolved and may be transient CPU/SMT/system contention not captured by
   the process-name/load snapshot.
3. **Startup profile attribution.**  `load_format` 52.8 % and `Vm::new`
   38.9 % overlap with a scratch `Vm::new`/kpse initialization; profile
   inclusive shares cannot assign a unique millisecond split.  The exact
   source seam is `dump.rs:229` → scratch `Vm::new` → `self.handlers =
   scratch.handlers`; a phase-timed diagnostic is the next step.
4. **Profile bias.**  `external` leaves are 10.8–33.7 %, frame-pointer walks
   are biased on inlining, and `drop_glue<ScannedValue>` inclusive shares are
   too high to treat as self time.  Counters and source ownership are the
   stronger attribution evidence.

## Limits

* One machine, one pinned CPU, `powersave`, warm page cache, one session.
  No cold-cache, thermal, interactive-editor, same-process restart,
  incremental-edit, checkpoint-latency or absolute-performance claim.
* The six fixed fixtures are not a corpus.  The two real cases are explicit
  **warm-aux one-pass** measurements with supplied pass-3 aux, not
  clean-source full builds and not total multi-pass cost.
* Cross-session ratio comparison is directional only; source and session
  differ, and no single commit is isolated.  Old absolute medians are not
  used as current numbers.
* Profile and counter binaries are diagnostic, not timing builds.  Counter
  totals include non-macro I/O/layout/PDF allocations; only bracketed site
  counts are attributed.
* No production optimisation, schema/format/gate/fixture change, full-suite
  rerun, corpus/reference campaign, V11 speed claim or checkpoint latency
  benchmark was made.  No new waiver or full-count claim.

## Reproduction / evidence

Committed here:

* `PREDECLARATION.md`, `bench_current.py`, `verify_current.py`,
  `symbolize_batch.py`, `status-probe.tex`, `helper-lock.sha256`.
* `evidence/raw/raw-current.json`, `samples-current.csv`;
  `evidence/raw/raw-replica-anomaly.json`, `samples-replica-anomaly.csv`.
* `evidence/verification/verification-current.json` (`ALL_PASS`).
* `evidence/profile/*-symbolized.txt` and `evidence/profile/raw/` stacks.
* `evidence/counters/` and `evidence/counters2/` counter outputs.
* `evidence/diagnostic.patch` (temporary counters; source restored).
* `evidence/artifacts/` representative PDFs: hello, long, gx, 2611.14493 and
  2401.02010 for both engines (last complete pair).
* `evidence/MANIFEST.sha256`, self-excluding, verified from a fresh
  `git archive` extraction.

Raw cache outside git (binaries, build logs, full transient runs):
`/home/philip/.cache/latex-rs-perf-current-warm-2026-11-15/` with
`bin/lrs-vm-release-7517ed63`, `bin/lrs-vm-profile-7517ed63`,
`bin/lrs-vm-counter-7517ed63`, `bin/lrs-vm-counter2-7517ed63`,
`logs/`, `raw/`, `verification/`, `profile/`, `counters/`, `counters2/`.
Build target: `…/.cache/latex-rs-build-tmp/perf-current-warm-2026-11-15-target`
(own, serial; profile/counter variants reused the same target).  No
pre-existing target/evidence was removed.

See `FABLE-BRIEF.md` for the compact architecture/constraint brief and the
ranked, clearly estimated next experiments.  It is preparation only; the one
authorized Fable5.2 consultation remains unspent.
