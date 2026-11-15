# Macro-argument ownership: one shareable list per argument

Narrow implementation and matched measurement on the reviewed ordinary engine.
One source change in `macro_call` (§390–399), one private `TokenList`
constructor, one focused differential trace fixture, verification and one full
suite.  No dependency, unsafe code, public API, format/schema/checkpoint-wire,
golden, prelude or other optimisation change; no merge, PR or corpus campaign.

## Result

The argument path cloned the reusable `temp_head` scratch `Vec` for every
argument, sometimes allocated a second `Vec` for the single-brace strip, kept
`Vec<Token>` entries in `pstack`, and then allocated a fresh `TokenList` per
argument.  The candidate keeps the reusable scratch buffer, builds **one**
shareable `TokenList` directly from the selected slice, and moves those
handles into `param_stack`.  On the pinned warm-cache fresh-process pairs the
two real documents are **3.1–4.0 % faster** in wall time, the image/package
article **3.8–4.6 %**, hello **1.7 %**, and long **1.1–4.0 %** depending on the
run; startup and the synthetic macro controls are neutral to about 1 % slower
in point estimates.  No sample was discarded.  The allocation counts confirm
the narrow site: exactly one argument handle allocation per argument remains.

| Workload | Primary paired ratio | Replication paired ratio | Wall change |
|---|---:|---:|---:|
| startup | 1.002 | — | neutral |
| `\csname` ×10⁶ | 1.006 | 1.010 | +0.6–1.0 % (control) |
| `\ifx` ×10⁶ | 1.008 (primary clock step) | 1.006 (clean ifx run) | +0.6–0.8 % (control) |
| hello | 0.983 | — | −1.7 % |
| long, 55 p | 0.960 | 0.989 | −1.1 to −4.0 % |
| gx, 1 p | 0.954 | 0.962 | −3.8 to −4.6 % |
| arXiv:2611.14493, 10 p | **0.960** | **0.966** | **−3.4 to −4.0 %** |
| arXiv:2401.02010, 27 p | **0.966** | **0.970** | **−3.0 to −3.4 %** |

Ratios are candidate / frozen baseline; below 1 is faster.  These are wall
measurements, not a claim derived from allocation percentages.

## Revision and pinned artifacts

| Item | Value |
|---|---|
| Feature base | `37e6e42b` (docs head); ordinary engine `7517ed63`, reviewed source `0e4502b4` |
| Source/test commit | `2a9aa33ecdf1e3ccde1f7a035128ba8ff45be623` |
| Frozen baseline release | `…/latex-rs-perf-current-warm-2026-11-15/bin/lrs-vm-release-7517ed63`, 4,163,120 B, SHA-256 `59453d72c6fb47088108c08d6cd2f632f2881e6b06a2146eb73737fc1d1ae8eb` |
| Candidate release | `…/latex-rs-perf-macro-argument-2026-11-15/bin/lrs-vm-candidate-361ce818`, 4,162,416 B, SHA-256 `361ce818ee5ed85a0e49405ce912946ecc46ce5b11fc30d52cf07d0c2b45f0a2` |
| Counter release (not timed) | `…/bin/lrs-vm-counter-9255e7be`, 4,271,032 B, SHA-256 `9255e7be94a68dbc895e7b949b33e01bdf753e3c99988930d5923a4fce244505` |
| Format (unchanged, no rebuild) | `…/etex-middle-delimiters-2026-11-13/pdflatex.lfmt`, 11,326,570 B, SHA-256 `a527f09a4bfdee2c0bcd1457912932d1ccbda9d9ec64d3481dd37c91fa78eaea`, schema 33 |
| pdfTeX oracle | `…/.TinyTeX/bin/x86_64-linux/pdftex`, SHA-256 `1c5ff71156ee990c3a18402cf06d3671ecf748bd84fb3983dbd5d62b600bc40b`, 3.141592653-2.6-1.40.29 |
| pdfTeX format | `…/.TinyTeX/texmf-var/web2c/pdftex/pdflatex.fmt`, SHA-256 `4fb197f633d4b0924776913d11f87e29db1713d37e97b28e764d1e7c01260946` |
| Toolchain | rustc 1.99.1 (`58cf8f9c3` 2026-10-13), cargo 1.99.1 (`5f94df478` 2026-08-27) |
| Build | `CARGO_INCREMENTAL=0`, jobs 1, `TMPDIR=/var/tmp`, `SOURCE_DATE_EPOCH=946684800`; release opt-level 3/thin LTO/CGU 1/panic abort/strip |

The final release was rebuilt after restoring the instrumented tree and is
byte-identical (same SHA-256) to the earlier uninstrumented candidate build.

## Change and invariants

* `crates/lrs-vm/src/expand.rs`: `macro_call` keeps `temp_head` as reusable
  scratch and calls a private `macro_argument(tokens, m)` helper.  That helper
  copies the exact selected slice once:
  - `m == 1` and the last token is a brace: strip the first and last tokens;
  - `m == 1`, last token is a brace, length 1: empty list;
  - everything else: the whole scratch slice.
  `pstack` now owns `TokenList` handles and those handles are moved into
  `param_stack`; `\tracingmacros` reads the same handle slice instead of
  cloning a `Vec`.
* `crates/lrs-vm/src/ids.rs`: private `TokenList::from_slice(&[Token])` is
  `Rc::from(slice)`; `TokenList::new(Vec<Token>)` is unchanged for all other
  call sites.  No public constructor was added.
* Preserved: stripping predicate (including its “last token only” check),
  empty and unbraced arguments, delimiter/nested/group scanning, `m == 1`
  behaviour, parameter order and identity, `align_state`, `long_state`,
  `\outer`/runaway/error/recovery paths, diagnostic `temp_head` lifetime,
  token order, `param_stack` semantics, `TokenCapture` interning and the
  serialized token-list wire.  The scratch `temp_head` capacity is retained;
  no `mem::take` growth pattern was introduced.
* No `unsafe`, dependency, format/schema, checkpoint profile or public API
  change.

## Allocation counters (separate, untimed)

A counting global allocator and a bracket around argument-handle construction
were built into the separate counter release, run once per workload, never
timed, and the source was restored and rebuilt.  “Before” is the retained
`lrs-vm-counter2-7517ed63` output; “after” is the new counter.  Counter
percentages are not wall-time shares.

### Removed ownership site

Before, the site's allocation cost is `temp_head.clone()` (including the
optional brace-strip `to_vec()`) plus the one `TokenList::new` allocation per
argument pushed to `pstack`.  The retained counters show exactly one
allocation per `TokenList::new` call, and the candidate preserves the same
logical token counts, so the argument-list `Rc` payload bytes are identical.

| Workload | arguments | before clone/trim allocs; bytes | before arg assembly allocs; bytes | after arg assembly allocs; bytes | removed allocs; bytes |
|---|---:|---:|---:|---:|---:|
| arXiv:2611.14493 | 1,660,689 | 2,375,582; 117,263,132 | 4,036,271; 210,769,276 | 1,660,689; 93,506,144 | **2,375,582; 117,263,132** |
| arXiv:2401.02010 | 578,811 | 853,342; 42,240,288 | 1,432,153; 75,113,528 | 578,811; 32,873,240 | **853,342; 42,240,288** |
| long 55 p | 97,956 | 140,926; 8,966,232 | 238,882; 15,304,288 | 97,956; 6,338,056 | **140,926; 8,966,232** |
| `\csname` | 378 | 529; 24,316 | 907; 43,532 | 378; 19,216 | **529; 24,316** |
| startup | 378 | 529; 24,316 | 907; 43,532 | 378; 19,216 | **529; 24,316** |

Validation: `TokenList::new` calls fall by exactly the argument count
(14493: 2,348,625 → 687,936; 02010: 828,634 → 249,823; long: 143,131 →
45,175; csname: 19,834 → 19,456; startup: 19,832 → 19,454), while the new
argument site performs exactly one allocation per argument.

### Whole-run totals

| Workload | before alloc calls; requested bytes | after alloc calls; requested bytes | call change | byte change |
|---|---:|---:|---:|---:|
| arXiv:2611.14493 | 9,576,201; 855,268,591 | 7,200,205; 708,495,928 | −2,375,996 (−24.8 %) | −146,772,663 (−17.2 %) |
| arXiv:2401.02010 | 3,889,033; 339,354,971 | 3,035,590; 286,201,438 | −853,443 (−21.9 %) | −53,153,533 (−15.7 %) |
| long 55 p | 1,416,749; 209,199,968 | 1,275,807; 198,445,491 | −140,942 (−9.95 %) | −10,754,477 (−5.14 %) |
| `\csname` | 4,429,679; 124,801,514 | 4,429,152; 124,770,017 | −527 (−0.01 %) | −31,497 (−0.03 %) |
| startup | 429,605; 53,798,483 | 429,078; 53,767,009 | −527 (−0.12 %) | −31,474 (−0.06 %) |

After-only totals for the remaining rows: hello 680,877 calls / 70,803,705 B
(45,746 arguments; 2,705,440 argument bytes) and gx 2,081,335 / 153,512,894 B
(402,798 arguments; 21,944,584 argument bytes).  The whole-run totals also
include the smaller `pstack` element (16-byte handle vs 24-byte `Vec`, saving 8 bytes per element) and a
few counter-harness allocations; only the bracketed site and the exact
`TokenList::new` call drop are attributed to this change.  The 5-byte
difference between the current-warm summary table and the retained raw
counter file on the two real totals is not used in this accounting.

## Timed method

* One pinned CPU (CPU 3), `powersave`, warm page cache, fresh process in a
  fresh directory per sample, explicit cache pre-read, no cache drop.
  Two warmups per engine/case discarded; **n=7** accepted pairs; engine order
  alternates by repetition.  Every attempt is retained, including equal
  samples; paired ratios are not deduplicated.
* Frozen environment: `SOURCE_DATE_EPOCH=946684800`, `FORCE_SOURCE_DATE=1`,
  `TZ=UTC`, `LC_ALL=C`, `LANG=C`, `TMPDIR=/var/tmp`; both engines use
  `-interaction=batchmode -no-shell-escape -fmt=<absolute> -jobname=<fixed>
  -progname=pdflatex` on the same source; real cases receive the identical
  converged pass-3 auxiliaries (one warm pass, not a clean multi-pass build).
* Wall is spawn→`wait4`; CPU/user/sys and peak RSS come from child `rusage`.
  Interference rule: discard only for a visible competing engine/build,
  load1 > 2.0, timeout, nonzero exit, a `!` log line, or missing/wrong-page
  PDF.  Primary, replication and ifx replication had **0 discarded samples**.
* No competing build ran during timing; one full suite ran afterwards.

### Primary (2026-11-15T05:20:00–05:20:56Z)

| Workload | baseline median ± MAD ms | candidate median ± MAD ms | ratio of medians | paired median | paired min–max | CPU ms base / cand | peak RSS kB base / cand |
|---|---:|---:|---:|---:|---:|---:|---:|
| startup | 48.393 ± 0.248 | 48.480 ± 0.200 | 1.002 | 1.002 | 0.993–1.010 | 47.8 / 47.8 | 47,176 / 47,192 |
| `\csname` | 501.316 ± 4.350 | 503.876 ± 0.390 | 1.005 | 1.006 | 0.915–1.015 | 500.6 / 503.2 | 47,180 / 47,104 |
| `\ifx` | 497.669 ± 7.642 | 458.555 ± 1.858 | 0.921 | 1.008 | 0.921–1.107 | 497.0 / 457.8 | 47,152 / 47,192 |
| hello | 79.516 ± 0.581 | 78.294 ± 0.384 | 0.985 | 0.983 | 0.967–0.995 | 78.3 / 77.2 | 47,180 / 47,188 |
| long | 211.924 ± 5.059 | 208.356 ± 1.214 | 0.983 | 0.960 | 0.869–1.017 | 210.8 / 207.3 | 47,152 / 47,152 |
| gx | 238.177 ± 1.062 | 228.084 ± 0.778 | 0.958 | 0.954 | 0.870–0.962 | 236.7 / 227.0 | 47,184 / 47,184 |
| arXiv:2611.14493 | 1024.658 ± 12.338 | 980.653 ± 4.797 | 0.957 | 0.960 | 0.884–0.975 | 1014.0 / 979.5 | 64,520 / 64,516 |
| arXiv:2401.02010 | 383.784 ± 0.544 | 370.920 ± 0.673 | 0.966 | 0.966 | 0.948–0.970 | 382.5 / 369.7 | 47,096 / 47,200 |

Primary paired ratios, in repetition order:

* `\csname`: `1.0114, 0.9146, 0.9703, 1.0148, 1.0059, 1.0055, 0.9937`
* `\ifx`: `1.0089, 1.0045, 0.9977, 0.9214, 1.0082, 1.1072, 1.0161`
* hello: `0.9898, 0.9875, 0.9830, 0.9763, 0.9767, 0.9670, 0.9953`
* long: `1.0174, 0.9459, 0.9797, 0.9471, 0.8694, 0.9889, 0.9602`
* gx: `0.9600, 0.9478, 0.9134, 0.9603, 0.9619, 0.9544, 0.8700`
* 14493: `0.9748, 0.9308, 0.8836, 0.9553, 0.9640, 0.9660, 0.9603`
* 02010: `0.9672, 0.9655, 0.9476, 0.9665, 0.9696, 0.9681, 0.9663`

### Replication (2026-11-15T05:21:22–05:22:05Z, key rows)

| Workload | baseline median ± MAD ms | candidate median ± MAD ms | ratio of medians | paired median | paired min–max |
|---|---:|---:|---:|---:|---:|
| `\csname` | 498.045 ± 0.392 | 503.291 ± 1.224 | 1.011 | 1.010 | 1.004–1.102 |
| long | 178.088 ± 0.245 | 176.301 ± 1.075 | 0.990 | 0.989 | 0.972–1.101 |
| gx | 212.011 ± 0.474 | 203.957 ± 0.678 | 0.962 | 0.962 | 0.951–0.978 |
| 14493 | 1016.941 ± 2.246 | 980.830 ± 1.538 | 0.964 | 0.966 | 0.960–0.988 |
| 02010 | 382.772 ± 0.644 | 371.972 ± 0.766 | 0.972 | 0.970 | 0.878–0.988 |

The primary `\ifx` row encountered a clock/state step after repetition 2
(baseline and candidate both moved to a slower band; ratio of medians 0.921
is an artifact, paired median 1.008).  A separate clean ifx-only replication
gave baseline 455.275 ± 0.881 ms, candidate 458.669 ± 0.734 ms, ratio 1.007,
paired 1.006, min–max 0.974–1.010.  Both runs are retained.

## Unexplained bins and limits

* **14493 primary drift.**  Baseline samples fell from 1133.6 to ~1015 ms and
  candidate from 1105.1 to ~980 ms over the seven repetitions, without a
  visible competing engine/build (the helper's per-sample snapshots and load1
  are retained; zero discards).  The paired ratios stayed below 0.975 in
  every pair and the replication reproduced the candidate level (980.8 ms)
  with a 0.966 paired ratio.  The drift is reported, not removed or called
  noise.
* **Control tail.**  One `\csname` pair and one long/gx pair each show a
  ≥10 % outlier in a single engine sample; equal samples are retained and the
  medians are reported.  In particular the macro controls are neutral to
  about +1 % slower in point estimates (startup +0.2 %, csname +0.6–1.0 %,
  ifx +0.6–0.8 %); no universal no-regression claim is made.
* Single machine, one pinned CPU, `powersave`, warm cache, one session,
  n=7 primary plus key-row/ifx replications.  No cold-cache, thermal,
  absolute-performance, same-process/editor, checkpoint-latency or
  incremental-edit claim.  Allocation counts are requested bytes from a
  diagnostic allocator, not wall-time attribution; their shares overlap and
  are not additive.
* The real cases are warm-aux one-pass runs with supplied converged pass-3
  auxiliaries, not clean-source multi-pass builds.  No corpus/reference
  campaign, format build, checkpoint benchmark or full-108 rerun was made.
  Corpus status remains 106 verified passes plus accepted 14505 FAIL and 08149
  NOVERDICT; font-six-only deferral unchanged.
* No Fable/other-model result is used or claimed.  No merge, PR, independent
  review or self-GO; the final Sol HIGH source gate remains the manager's.

## Correctness evidence (outside timed samples)

* **Full suite**, once at the stable final source with the exact final code:
  `cargo test -j1 -p lrs-vm -p lrs-kpse` → **581 passed / 0 failed / 66
  ignored** across 24 test binaries.  This is the actual count, not inferred
  from the earlier 579/0/66 before the two graph units.  `trace_logs` and the
  87.8 s `format_reload_equivalence` both pass.
* **New differential trace fixture**
  `crates/lrs-vm/tests/trace/02-macros-argument-braces.tex` (SHA-256
  `f433b07e…c25e1ab`) covers brace-stripped, empty, nested, unbraced and
  delimited arguments, parameter reuse (`#1#1`, `#3#2#1`), and
  `\tracingmacros` output; its normalized pdfTeX log
  `02-macros-argument-braces.log` (SHA-256 `d173fefd…7aecd0e4`) is committed
  and the fixture is in `PASSING`.  All existing `02-macros-*` fixtures and
  `26-tracingstacklevels-macros` also matched pdfTeX directly before the
  suite.
* **Representative PDFs** are byte-equal to the frozen baseline and retained
  current outputs, and pass the public strict gate against pinned pdfTeX:

| Case | candidate PDF SHA-256 | bytes | baseline/retained equal | strict gate pages | fonts/CMap |
|---|---|---:|---|---:|---|
| hello | `cd288fdefde599330001d9030db2e4c2c283d48e8d60a8eff45adb86a362ceea` | 12,834 | yes | 1/1 | equal |
| long | `108994398ceca2ad574db8992b801b6a1daccc22e5eeb2ca0e12307f0f3484e6` | 154,022 | yes | **55/55** | equal |
| gx | `a8e6df63264f070014eb38a13810278f31b98decbef891802cd773f35234ff19` | 29,680 | yes | 1/1 | equal |
| 2611.14493 | `8efeabda046c5789a9939259eab56eb2694acf8e5c86cef379caaaf2c4205d7f` | 585,407 | yes | 10/10 | equal |
| 2401.02010 | `f929b9a3f7d1a75a9ad36977a8d9bcb733802f012825cc66fa5d2ce0a1113139` | 389,815 | yes | 27/27 | equal |

* Full auxiliary-suffix union `.aux .bbl .bcf .idx .ind .lof .lot .nav .out
  .snm .toc` equals the baseline and fresh pdfTeX for the fixed cases and is
  unchanged from the supplied converged aux for the real cases.
* Genuine-format status probe is byte-identical between candidate and pinned
  pdfTeX: one log line with all 11 `STATUS-` markers.
* Pins rechecked after: baseline, candidate, format, oracle and oracle format
  unchanged; the final release rebuilt byte-identically from the committed
  source.  Ordinary tracing/tracking is disabled; no tracing flags are used
  in the timed samples.  `docs/trial/MANAGER-NOTES.md` and `PLAN.md` were not
  edited.

## Artifacts, storage and reproduction

Helps committed in this directory: `PREDECLARATION.md`,
`bench_macro_argument.py`, `verify_macro_argument.py`, `count_arguments.py`,
`commands.sh`.  Evidence is under `evidence/`: raw primary/replication/ifx
timing arrays, `counters/` before/after outputs, verification JSON,
representative candidate/pdfTeX PDFs, logs, and the temporary
counter-instrumentation diff.  `MANIFEST.sha256` self-excludes and is
verified from a fresh `git archive` extraction.

Build and measurement caches are outside git under
`/home/philip/.cache/latex-rs-perf-macro-argument-2026-11-15/` (binaries,
raw timed directories while in use, logs, counters, verification) and the
reused target `/home/philip/.cache/latex-rs-build-tmp/
perf-current-warm-2026-11-15-target`.  No pre-existing target, evidence or
source was deleted.  Timed run directories were compacted to hashes and
representative outputs; only the evidence above is retained.  Free space
started at 1.82 GiB and stayed above 1.69 GiB; new net footprint stayed under
the ~600 MiB budget.
