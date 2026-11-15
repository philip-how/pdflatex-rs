# Reviewed current vs pinned pdfTeX — matched measurement and remaining-cost attribution

Read-only research.  No engine/test/script/bench/Cargo/vendor change, no
optimisation, no format build, no checkpoint widening, no corpus/reference
campaign, no PR, no source gate.  One matched fresh-process campaign plus
separate diagnostic profiles and temporary counter/phase instrumentation on
the current reviewed engine at
`55508c3721a03b61897aa26978fa94e77207d60e`.  This is **not** a
benchmark-exit, universal-speed, compatibility, checkpoint-latency or V11
speed claim.

## Result in one paragraph

On one pinned CPU, warm page cache, fresh process per sample, the current
ordinary release is still slower than pinned pdfTeX on every measured
workload.  Median lrs/pdfTeX ratios are **1.168** startup+format load,
**1.371** `\csname`×10⁶, **1.445** `\ifx`×10⁶, **1.154** hello,
**1.350** long 55-page, **1.279** package/image article, **1.094**
warm-aux 10-page 2611.14493, and **1.301** warm-aux 27-page 02010.  The
csname, macro-argument and scanner wins are visible directionally: against
the earlier 2026-11-15 warm session, `\csname` moved from 1.539 to 1.371,
the 10-page real paper from 1.197 to 1.094 and 02010 from 1.406 to 1.301,
while `\ifx` was slightly worse (1.411→1.445) and startup/hello were flat
or mildly better.  No old median was spliced and no per-change ratio was
multiplied.  The next coherent experiment should target the **token-list
`get_next` fast path**: it is the top physical leaf on every macro-heavy row
(17.0–29.2 %), counters show 93.5–99.998 % of input iterations are token-list
entries and 88–95 % are plain Char/Cs tokens, and the same function also
serves the real papers.  Token-list construction and long-layout node access
are credible runner-ups; startup is now fully explained and is not a cheap
next win.

## Launch, base and scope

* First shell `date -u` was `2026-11-15T07:21:30Z` Sunday; the predeclaration
  and timed setup were written at 07:24Z, before any sample.  Both are outside
  the paid Mon–Fri `[01:00,04:00)` and `[06:00,10:00)` UTC guards.  Hard stop
  `2026-11-16T00:55Z` from manager-bound pause
  `75b3d8e5-e3ff-45ee-bf56-ee5278c612be` (manager
  `c5ec5f34-3310-45d2-a5f1-ab3c9e8e6a47`), supplied as verified
  enabled/bound/future immediately before the task.
* Base `55508c3721a03b61897aa26978fa94e77207d60e`, the merge of the
  independently reviewed direct-csname byte assembly `343260f4`
  (approved source/tests `c25ecb10`; GO report
  `/var/tmp/review-csname-343260f4/REVIEW.md`).  `git diff 343260f4 55508c37
  -- crates scripts bench Cargo.toml Cargo.lock vendor .cargo` is empty; the
  merge changes documentation only.  `HEAD` stayed exactly at the base and
  the source tree digest was stable during timing and verification.
* No new ordinary build: the frozen release already built from this source
  was used.  No full suite (root actual 581/0/66 is supplied history and was
  not rerun), no 108-case campaign, no format build, no V11/editor/checkpoint
  latency claim.
* Corpus status remains 106 verified passes plus accepted 14505 FAIL and
  08149 NO VERDICT, font-six-only deferral unchanged; nothing here widens or
  revalidates that checkpoint.  The failed Fable attempt produced no finished
  report and no claim here uses it.
* Work budget 45–70 min, cap 95; the primary campaign and verification
  completed well inside it.  Storage maintenance by the manager (2.32 GiB of
  rebuildable `.rlib`/`.rmeta` reclaimed from six inactive old targets,
  record `/var/tmp/latex-rs-cache-maintenance-2026-11-15.json`) is accepted;
  no remaining artifact was removed by this task.

## Frozen artifacts

| Item | Path | Pin |
|---|---|---|
| Current ordinary release (frozen, timed) | `~/.cache/latex-rs-perf-csname-assembly-2026-11-15/bin/lrs-vm-candidate`; preserved as `…/latex-rs-perf-reviewed-current-2026-11-15/bin/lrs-vm-reviewed-current` | 4,161,040 B, SHA-256 `31ba09034fc852847f71e9425ecc8d005cb6f926c3d7609771cbf773605f3c96` |
| Format (unchanged, no rebuild) | `~/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt` | 11,326,570 B, SHA-256 `a527f09a4bfdee2c0bcd1457912932d1ccbda9d9ec64d3481dd37c91fa78eaea`, schema 33 |
| pdfTeX oracle | `~/.TinyTeX/bin/x86_64-linux/pdftex` | 2,405,736 B, SHA-256 `1c5ff71156ee990c3a18402cf06d3671ecf748bd84fb3983dbd5d62b600bc40b`, 3.141592653-2.6-1.40.29 |
| pdfTeX format | `~/.TinyTeX/texmf-var/web2c/pdftex/pdflatex.fmt` | 2,314,253 B, SHA-256 `4fb197f633d4b0924776913d11f87e29db1713d37e97b28e764d1e7c01260946` |
| Original retained baseline (illustration only) | `~/.cache/latex-rs-build-tmp/perf-baseline-2026-11-14-target/release/lrs-vm` | 4,107,784 B, SHA-256 `8a47496b5b0885914018938ebdfba87caa69e505e5157e49318a1074401dff0c` (hash matched before use) |
| Toolchain | rustc 1.99.1 (`58cf8f9c3` 2026-10-13), cargo 1.99.1 (`5f94df478` 2026-08-27) | |
| Machine | i5-1135G7, 4 cores/8 threads, 6.6 GiB RAM, Ubuntu 25.10, kernel 6.17.0-41-generic, `powersave`, CPU 3 | |
| Build target | `/var/tmp/hyperref-canonical-role-2026-11-15/target`, `CARGO_INCREMENTAL=0`, jobs 1, `TMPDIR=/var/tmp`; serial reuse for profile/counter variants | |

The profile and counter binaries are separate byte artifacts, never used for
a timed number.  The ordinary binary was copied out before any profile or
counter rebuild and rehashed after verification.  The inactive canonical
target's last `release/lrs-vm` is the token-list counter diagnostic; the
frozen ordinary binary is `…/bin/lrs-vm-reviewed-current` and is the only
binary used for timed numbers.  The target is not a timed or production
artifact.

## Predeclared matrix, guards and method

The matrix, sample counts, environment, invalid-sample guard, statistics and
profiling plan were written in [PREDECLARATION.md](PREDECLARATION.md) before
the first warmup.  Helper sources were frozen by
`helpers/helper-lock.sha256`.  One pre-sample path correction and its
traceback are retained in `raw/pre-sample-helper-path-error.txt`; no sample
existed when it was made.

* Eight rows: startup + format load; `\csname` 1M; `\ifx` 1M; hello 1 page;
  long 55 pages; gx package/image 1 page; pinned warm-aux one-pass
  2611.14493 (10 pages); 2401.02010 (27 pages).
* Two warmups per engine/case, then **n=7** timed samples per engine.  All
  **32 warmup and 112 timed records** are retained individually in
  `raw/raw.json` and `raw/samples.csv`; engine order alternates by timed
  repetition (`lrs` first on even reps).
* Every sample is a new process in a fresh directory with identical
  source/assets/aux, explicit cache pre-read, no cache drop, no external
  tools, `-no-shell-escape` on both engines, frozen
  `SOURCE_DATE_EPOCH=946684800`, `FORCE_SOURCE_DATE=1`, `TZ=UTC`,
  `LC_ALL=C`, `LANG=C`, `TMPDIR=/var/tmp`.
* Wall is spawn→`wait4`; CPU/user/sys/peak RSS are child `rusage`; before/
  after snapshots record load1, running count, frequency/governor and any
  `cargo`/`rustc`/`cc1`/`cc1plus`/`ld`/`lrs-vm`/`pdftex`/`perf`/`lrsprof`
  process.
* **Fail-closed guard:** timeout, nonzero exit, any log line starting `!`,
  missing or wrong-page PDF, visible competing build/engine, or load1 > 2.0
  invalidates the sample.  The same guard applies to warmups, including
  warmup exit/TeX errors.  There is **no retry and no discard-and-continue**:
  the first invalid record would stop the campaign, retain every record and
  the failure JSON, and exit nonzero.  The campaign observed **zero invalid
  samples**, so no discard or retry occurred.  A synthetic guard test covers
  timeout, exit, TeX error, missing/wrong PDF, competing process, load and
  summary rejection (`helpers/test_guard.py`, run before timing:
  `SELFTEST PASS`).
* Statistics: raw arrays, medians/MAD, per-index paired ratios and their full
  list; ratio of medians is reported separately.  Equal samples are retained;
  no old median is spliced.

**Helper audit.**  The manager-fixed csname helper
(`docs/trial/performance-csname-assembly-2026-11-15/bench_csname_assembly.py`)
was read before reuse.  It already aborts on invalid warmups/timed records,
but it does not retain individual warmup records and its timed summary
defensively filters invalid samples rather than preserving them in the
campaign JSON.  The earlier warm-report helper likewise omitted warmup
records.  This task's helper reuses the fixture/copy/`rusage`/statistics
patterns only after that audit, and adds retained warmups, attempt-unique
run directories and a fail-closed timed path.  `symbolize_batch.py` and the
unchanged `lrsprof.c` sampler were likewise audited before reuse.

## Matched results

Ratios are lrs/pdfTeX; paired ratio is the median of same-repetition pairs.
Values are this session only.  Full arrays are in `raw/raw.json`.

| Workload | n | lrs median ± MAD ms | pdfTeX median ± MAD ms | Ratio of medians | Paired ratio | CPU ms lrs / pdfTeX | Peak RSS kB lrs / pdfTeX |
|---|---:|---:|---:|---:|---:|---:|---:|
| startup + format load | 7 | 48.849 ± 0.209 | 41.821 ± 0.184 | **1.168** | 1.171 | 48.0 / 41.0 | 47,152 / 37,012 |
| macro `\csname` ×10⁶ | 7 | 447.500 ± 1.387 | 326.416 ± 1.067 | **1.371** | 1.368 | 445.5 / 325.4 | 47,160 / 37,172 |
| macro `\ifx` ×10⁶ | 7 | 463.373 ± 3.482 | 320.735 ± 2.298 | **1.445** | 1.441 | 462.4 / 319.9 | 47,184 / 37,316 |
| hello, 1 page | 7 | 68.996 ± 0.359 | 59.790 ± 0.076 | **1.154** | 1.147 | 68.0 / 58.9 | 47,156 / 39,308 |
| long, 55 pages | 7 | 173.279 ± 0.452 | 128.320 ± 0.142 | **1.350** | 1.351 | 172.4 / 127.5 | 47,176 / 39,464 |
| gx package/images, 1 page | 7 | 194.263 ± 0.439 | 151.852 ± 0.247 | **1.279** | 1.279 | 193.3 / 150.9 | 47,180 / 39,676 |
| 2611.14493, 10 p, warm aux | 7 | 929.447 ± 2.170 | 849.359 ± 1.033 | **1.094** | 1.096 | 928.3 / 848.3 | 64,476 / 41,844 |
| 2401.02010, 27 p, warm aux | 7 | 356.141 ± 0.653 | 273.708 ± 0.682 | **1.301** | 1.301 | 355.0 / 272.5 | 47,148 / 42,000 |

Per-index paired ratios, in repetition order:

* startup `1.1542, 1.1719, 1.1618, 1.1762, 1.1709, 1.1744, 1.1671`
* `\csname` `1.3683, 1.3489, 1.3622, 1.3536, 1.3739, 1.3860, 1.3907`
* `\ifx` `1.3899, 1.4411, 1.4334, 1.5030, 1.4362, 1.4584, 1.4447`
* hello `1.1580, 1.1200, 1.1451, 1.1540, 1.1285, 1.1619, 1.1468`
* long `1.3516, 1.3480, 1.2641, 1.3469, 1.3507, 1.3563, 1.3570`
* gx `1.2733, 1.2786, 1.2812, 1.2730, 1.2722, 1.2813, 1.2831`
* 2611.14493 `1.0937, 1.0935, 1.1052, 1.1029, 1.0948, 1.0961, 1.1051`
* 02010 `1.3022, 1.2994, 1.3004, 1.3164, 1.3059, 1.2604, 1.3011`

The `\ifx` row has visible single-sample spread on both engines (lrs
458.9–489.4 ms, pdfTeX 318.4–330.7 ms) but the median and paired median are
consistent; nothing was removed.  No row has an unexplained tail comparable
to the previous session's 2611.14493 bin.

### Direction versus the earlier warm session

This is a **directional** comparison of ratios from the 2026-11-15 warm
report (same machine/CPU class, different session), not a time series,
attribution or permission to multiply old ratios.  The source between
sessions includes the reviewed font-cache, backed-up-token, opt-in tracking,
macro-argument, scanner-buffer and direct-csname changes.

| Workload | Earlier ratio | Current ratio | Change |
|---|---:|---:|---:|
| startup | 1.167 | 1.168 | +0.001 |
| `\csname` | 1.539 | 1.371 | **−0.168** |
| `\ifx` | 1.411 | 1.445 | +0.034 |
| hello | 1.187 | 1.154 | −0.033 |
| long | 1.391 | 1.350 | **−0.041** |
| gx | 1.397 | 1.279 | **−0.118** |
| 2611.14493 | 1.197 | 1.094 | **−0.103** |
| 02010 | 1.406 | 1.301 | **−0.105** |

The csname win is the clearest targeted movement; the real papers and
package/long rows also moved in the right direction.  `\ifx` is slightly
worse than the earlier session and is not claimed as an improvement.  The gx
movement is larger than any single reviewed change can be assigned to; do not
read it as causal to one commit.

### Cumulative illustration against the original retained baseline

Only after the primary campaign, a cheap n=3 matched check (not a third
campaign, no old median substituted) compared the hash-verified original
baseline `8a47496b` with the current binary on `long` and 2611.14493:

| Case | original baseline median ms | current median ms | current / original | pairs |
|---|---:|---:|---:|---|
| long 55 pages | 216.177 | 173.275 | **0.801** | 0.7944, 0.8009, 0.8072 |
| 2611.14493 10 pages | 1054.472 | 931.078 | **0.881** | 0.8413, 0.8814, 0.9031 |

This illustrates roughly 20 % / 12 % cumulative gain on these two runs.  The
14493 baseline spread (1038.9–1106.7 ms) and n=3 make it illustrative only;
it is not a causal decomposition and does not replace current-vs-oracle
numbers.  Raw records: `raw/baseline-illustration.json`.

## Untimed correctness evidence

`helpers/verify_reviewed_current.py` ran after timing and returned
`ALL_PASS`; `representativeverification/verification.json` has an empty
`failures` list.

* All 32 warmups and 112 timed records: exit 0, zero `!` log lines, expected
  pages where applicable, identical input tree digest per case, four warmup
  records per case retained, seven timed records per engine.  Macro
  `COUNT=` markers equal between engines.
* Public strict `scripts/pdf-verify.py` passed every page: hello 1/1, long
  **55/55**, gx 1/1, 2611.14493 **10/10**, 02010 **27/27**; text, font
  inventory after subset-prefix stripping and decoded `ToUnicode`/CMaps
  equal.
* Full auxiliary-suffix key union `.aux .bbl .bcf .idx .ind .lof .lot .nav
  .out .snm .toc`; fixed cases lrs vs pdfTeX equal; real post-pass aux equal
  to the supplied converged pass-3 aux for both engines.
* Real PDFs: lrs equals retained current candidate
  `8efeabda…` / 585,407 B and `f929b9a3…` / 389,815 B; pdfTeX equals locked
  reference `8990b425…` / 577,493 B and `7d66687a…` / 389,941 B.  Current
  PDFs are byte-equal to the prior retained current outputs.
* Fixed output continuity: hello `cd288fde…` 12,834 B, long `10899439…`
  154,022 B, gx `a8e6df63…` 29,680 B, all unchanged from the retained hashes.
* Two-pass gx aux/out/toc and strict PDF gate pass; genuine-format status
  probe is byte-identical between engines, one log line with 11 `STATUS-`
  markers.  Ordinary tracing/tracking is disabled; no tracing flags were
  passed.
* Pins rechecked after: ordinary binary, format, oracle and oracle format
  unchanged; source tree digest stable; no engine/test/script/bench/Cargo/
  vendor change.  Representative PDFs/logs/aux and the status/two-pass logs
  are retained under `representativeverification/`.

## Startup phase reconciliation (critical check)

A temporary phase patch (`diagnosticpatch/phase-timing.patch`, 30 fresh
startup processes, medians in `raw/phase-summary.json`) split the ordinary
path.  It was built only into a separate diagnostic binary
(`…/bin/lrs-vm-phase-diagnostic`, 23,374,592 B, SHA-256 `7377002a…`), never
timed, and the source was fully restored (`git apply --check` passes against
the clean base).

| Phase | Median ms | Notes |
|---|---:|---|
| first `Host::new` | **17.352** | of which `kpse()` **17.308** (99.7 %); pre/post 0.029/0.002 |
| first `Vm::new` total | **17.744** | host 17.379; `State`/PDF 0.143; primitives 0.229 |
| `load_format` total | **24.818** | see below |
| — path find | 0.013 | |
| — format read | **3.490** | 11.33 MB from cache |
| — bincode decode | **15.755** | largest single format phase |
| — `FormatState::restore` | **3.703** | |
| — validation | 0.001 | font parameter tables |
| — scrub loaded state | **1.501** | |
| — **second scratch `Vm::new`** | **0.278** | host 0.051, kpse 0.004 (cached), primitives 0.191 |
| — remaining tail | 0.071 | |
| observed startup wall | 48.849 | phase sum + process/runtime ≈ 6.3 ms |

This **reconciles** the prior V7 figures: first host 18.568 ms and scratch
`Vm::new` 0.253 ms are consistent with 17.35/0.278 ms here.  The earlier
warm-brief estimate of a 10–20 ms scratch `Vm::new` was wrong; it came from
overlapping inclusive profile shares.  Scratch `Vm::new` is 0.6 % of startup,
and the startup profile's 38.5 % `Vm::new` inclusive share is dominated by
the first call.  The same ordinary `load_format` path runs for every case;
the phase split itself was measured on startup processes.  The remaining
startup gap to pdfTeX is 7.03 ms; the lrs path spends
17.3 ms in kpse initialization and 21.0 ms in decode/restore/scrub, which are
real work, not a hidden duplicate host.  Lazy kpse would move cost to the
first file lookup, not remove it for real documents; a format-decode change
would require a representation/serialization experiment.  Startup is
therefore explained and not ranked as the next cheap win.

## Current profile and remaining-cost attribution

`perf_event_open` is unavailable (`kernel.perf_event_paranoid=4`); no policy
change or package install.  The retained `lrsprof.c` SIGPROF frame-pointer
sampler was rebuilt unchanged and preloaded into a separate profile binary
(`debug=1`, `strip=false`, frame pointers; `…/bin/lrs-vm-profile`, 23,361,840
B, SHA-256 `d9b146c5…`).  Fresh runs: startup 10, long 6, csname 3, ifx 3,
14493 3, 02010 3; **8,449 samples**.  Raw stacks are in `profile/raw/`;
symbolized summaries are `profile/*-symbolized.txt`.  Percentages are sample
shares, not wall times.

| Case | samples | Main physical leaf owners | Selected inclusive owners (overlap, not additive) |
|---|---:|---|---|
| startup | 431 | `external` 32.0 %, `read_exact` 8.6 %, `free` 4.9 %, `copy_nonoverlapping` 4.6 %, SipHash write 3.0 %, malloc 2.3 % | `run` 55.2 %, `load_format` 53.6 %, `Vm::new` 38.5 %, `Host::new` 36.7 %, kpse init 36.2 % |
| long 55 p | 1,200 | `external` 13.3 %, `Option<NodeSlot>::as_ref` **7.1 %**, `get_next` 6.3 %, `Node::clone` 3.8 %, `try_break_inner` 3.6 %, `divide_scaled` 2.9 %, miniz 2.6 %, `NodeSlot::clone` 1.6 % | `main_control_loop` 73.6 %, `dispatch` 59.0 %, `leader_ship` 21.8 %, `ship_out_box` 18.0 %, `line_break` 17.8 %, `get_x_token` 16.4 %, `ship_out_inner` 16.3 %, `vlist_out`/`hlist_out` 12.1/11.8 % |
| macro `\csname` | 1,474 | `get_next` **26.5 %**, `Token::kind` 6.5 %, `get_x_token` 5.1 %, `external` 5.0 %, `Payload::as_value` 4.7 %, `scan_int` 3.6 %, `Rc<[Token]>::drop` 2.2 %, `InputState::as_slice` 2.0 % | `get_x_token` 78.2 %, `expand` 53.1 %, `get_next` 43.4 %, `conditional` 28.6 %, `test_relation` 27.9 %, `do_cs_name` 15.0 % (was 23.6 % before the csname win), `scan_keyword` 6.4 % |
| macro `\ifx` | 1,391 | `get_next` **29.2 %**, `Token::kind` 8.3 %, `Payload::as_value` 6.5 %, `get_x_token` 4.6 %, `scan_int` 3.2 %, `token_list_len` 3.0 % | `get_x_token` 78.2 %, `get_next` 51.7 %, `expand` 51.0 %, `conditional` 27.5 %, `test_relation` 24.1 %, `do_fi_or_else` 14.6 %, `pass_text` 14.0 % |
| 2611.14493 | 2,873 | `get_next` **19.6 %**, `external` 7.8 %, miniz `find_match` **6.8 %**, `Token::kind` 5.4 %, `Payload::as_value` 3.1 %, malloc 2.5 %, miniz `compress_normal` 2.1 %, `Rc<[Token]>::drop` 1.9 %, `InputState::as_slice` 1.8 % | `get_x_token` 51.8 %, `dispatch` 45.3 %, `get_next` 38.0 %, `expand` 32.7 %, `scan_toks` 25.8 %, `macro_call` 24.7 %, `leader_ship` 17.3 %; `TokenList::new` 25.0 % is an inline-frame attribution, not a wall share |
| 2401.02010 | 1,080 | `get_next` **17.0 %**, `external` 13.4 %, `Token::kind` 3.5 %, malloc 2.7 %, miniz `find_match` 2.2 %, `Payload::as_value` 2.1 %, `Rc<[Token]>::drop` 1.8 %, `CsId::eq` 1.2 % | `get_x_token` 48.2 %, `dispatch` 39.6 %, `expand` 36.5 %, `scan_toks` 31.9 %, `macro_call` 24.3 %, `conv_toks` 21.1 %, `back_list` 18.2 %; `TokenList::new` 31.9 % is likewise inline-frame attribution |

**Attribution caveats.**  Inclusive shares overlap and must not be summed or
turned into wall savings.  Physical leaf shares are biased by inlining and by
3.7–32.0 % unresolved `external` frames; `TokenList::new`,
`drop_glue<ScannedValue>` and similar inclusive entries are inline-frame
artifacts and are not used as wall shares.  The stronger evidence is the
physical `get_next` leaf plus exact counters below.  `scan_keyword` is only
6.4 % inclusive on the csname control and 0.7 % leaf there; string/eqtb-name
lookup is not the leading remaining block.  `Payload::as_value` and
`Token::kind` are small physical costs inside the token path, not separate
headline targets.

## Exact input/configuration counters (untimed, separate binaries)

Two temporary counter patches are retained and fully reversed
(`diagnosticpatch/getnext-counting.patch`,
`diagnosticpatch/token-list-counting.patch`).  They were built separately,
never timed, and each run was checked for exit 0, no `!` line and expected
pages.

### `get_next` branch coverage

| Case | get_next calls | input iterations | token-list | Char | Cs | Param | backed-up | end-list | file path |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| long | 2,479,055 | 2,776,747 | 2,607,520 | 1,785,226 | 524,606 | 105,715 | 109,307 | 191,973 | 169,227 |
| macro-csname | 36,005,239 | 38,006,302 | 38,006,214 | 25,003,445 | 11,001,706 | 445 | 5,000,276 | 2,000,618 | 88 |
| macro-ifx | 46,005,256 | 47,006,319 | 47,006,214 | 32,003,445 | 14,001,706 | 445 | 3,000,276 | 1,000,618 | 105 |
| 2611.14493 | 43,899,558 | 49,864,588 | 48,954,601 | 29,902,300 | 13,088,023 | 2,169,479 | 2,069,670 | 3,794,799 | 909,987 |
| 2401.02010 | 13,838,167 | 15,837,648 | 15,559,761 | 9,531,753 | 4,029,281 | 685,920 | 715,827 | 1,312,807 | 277,887 |

Token-list entries are 93.5 % (long), 99.998 % (csname/ifx), 98.2 %
(14493/02010) of input iterations.  On 14493, 87.8 % of token-list entries
are plain Char or Cs tokens; on 02010, 87.1 %; on csname/ifx, 94.8 %.
Outer-call Cs fallbacks are only 35,960 (14493), 14,575 (02010), 1,072
(long) and 0 on the two macro controls; alignment-template insertions are
607 / 690 / 0 / 0 / 0.  `\noexpand`/DONT_EXPAND fallbacks are 35,353 /
13,494 / 1,072 / 0 / 0.  The backed-up
path is 4.2 % (14493), 4.6 % (02010) and 13.2 % (csname) of token-list
entries, so a fast path must fall back for it.  This is direct support for a
bounded common-token fast path rather than a whole-function rewrite.

### `TokenList` construction

| Case | `new` calls | `new` tokens | `new` bytes | `from_slice` calls | `from_slice` tokens | total lists | total token bytes copied | max length |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| long | 45,175 | 603,112 | 2,412,448 | 97,956 | 1,125,179 | 143,131 | 6,913,164 | 1,784 |
| macro-csname | 19,456 | 375,198 | 1,500,792 | 378 | 3,006 | 19,834 | 1,512,816 | 1,784 |
| macro-ifx | 19,458 | 375,213 | 1,500,852 | 378 | 3,006 | 19,836 | 1,512,876 | 1,784 |
| 2611.14493 | 687,936 | 12,854,811 | 51,419,244 | 1,660,689 | 15,675,050 | 2,348,625 | 114,119,444 | 20,915 |
| 2401.02010 | 249,823 | 3,336,386 | 13,345,544 | 578,811 | 5,521,186 | 828,634 | 35,430,288 | 2,190 |

The total list counts are **identical** to the earlier warm-session counters
(2,348,625 / 828,634 / 143,131); the macro-argument and scanner changes moved
work between `new` and `from_slice` but did not reduce the number of lists.
These exact counts are the evidence for the runner-up direction; `new_bytes`
is 4 bytes per token (the `Token` size), and bytes are copied into the `Rc`
slice, not allocator-request totals.  They are not wall-time shares.

## Ranked next directions

Full detail, experiment design and stop criteria are in
[NEXT-EXPERIMENT.md](NEXT-EXPERIMENT.md).  Summary:

1. **Chosen — token-list `get_next` common fast path.**  Top physical leaf on
   all macro-heavy rows; exact coverage is high; one function and one
   ownership boundary.  Realistic ceiling 2–4 % real/3–5 % controls, ~0.5–1 %
   long; risks are exact token semantics/fallbacks.
2. **Runner-up — token-list construction copy/allocation.**  2.35 M/828 k
   lists and 114 MB/35 MB copied on the real papers; 1–3 % real ceiling.
   Risks are shared-handle/format-capture identity and RSS.
3. **Narrow — long-layout node access/clone.**  `NodeArena::get`'s
   `Option<NodeSlot>::as_ref` is 7.1 % of long; 1–2 % long ceiling, <0.5 %
   real.  Layout exactness risk.

Startup is explained, not ranked.  Compression is observed (miniz 8.8 % leaf
on 14493, 2.2 % on 02010, 2.6 % long) but not recommended next: changing the
compression level or package behaviour to win a benchmark is explicitly out
of scope, and an exact-output-equivalent faster deflate would be a separate
dependency/byte-output decision, not a token-path experiment.

## Limits

* One machine, one pinned CPU, `powersave`, warm page cache, one session.
  No cold-cache, thermal, editor/same-process restart, checkpoint-latency,
  incremental-edit or absolute-performance claim.
* The six fixed fixtures are not a corpus; the two real cases are explicit
  warm-aux one-pass measurements with supplied pass-3 aux, not clean-source
  full builds or multi-pass totals.
* Cross-session ratio comparison is directional only; source and session
  differ, and no single commit is isolated.
* Profile/counter/phase binaries are diagnostic, never timed.  Profile leaf
  and inclusive shares are biased by inlining and unresolved external frames;
  counts are exact for their branch/site definitions, but are not wall
  percentages.
* The n=3 original-baseline illustration is not a campaign and is not used
  for the primary ratios.
* No production optimisation, schema/format/gate/fixture change, full-suite
  rerun, corpus/reference campaign, format rebuild or new waiver.  No source
  gate is requested for this research-only slice.

## Reproduction and artifacts

Committed in this directory: `PREDECLARATION.md`, `SOURCE-CONTRACT.md`,
`REPORT.md`, `NEXT-EXPERIMENT.md`, `commands.sh`, `helpers/`, `raw/`,
`profile/`, `diagnosticpatch/`, `completeinstrumentation/`,
`representativeverification/` and `MANIFEST.sha256`.  Binary/profile/counter
evidence stays outside Git under
`~/.cache/latex-rs-perf-reviewed-current-2026-11-15/` (158 MB, including
transient run copies) with hashes recorded here and in the manifest;
build logs are retained in `raw/`.  The manifest is self-excluding and was
verified from a fresh `git archive` extraction.

**Manager handoff in one line:** current honest ratios are startup 1.168,
csname 1.371, ifx 1.445, hello 1.154, long 1.350, gx 1.279, 14493 1.094,
02010 1.301; all correctness gates pass; next implement one coherent
token-list `get_next` fast-path experiment, not a laundry list.
