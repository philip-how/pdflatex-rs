# One owning buffer for `scan_toks`: measurement and verification

Narrow implementation and matched measurement on the reviewed ordinary engine.
One source change in `crates/lrs-vm/src/scan.rs::scan_toks` (§473), one new
differential trace fixture, one full native suite, fresh strict-oracle
verification.  No representation/schema/format/checkpoint-wire, `TokenList`,
input/IO, global-cache, unsafe, dependency or other optimisation change; no
merge, PR, corpus campaign or format rebuild.

## Result

`scan_toks` accumulated every token twice: a local `Vec<Token>` returned to the
caller and a second `scan_toks_head` Vec read by `runaway` diagnostics.  The
candidate uses `scan_toks_head` as the **single** working buffer, moves the
finished buffer out at exit and restores the saved outer buffer for nested
scans.  On the pinned warm-cache fresh-process pairs the two real documents are
**2.7–4.0 % faster** in wall time and the package/image article **2.7–2.9 %**;
hello is **0.5 %** faster and long is neutral.  Startup and the two synthetic
macro controls are **0.3–1.1 % slower** in point estimates and are reported,
not hidden.  No sample was discarded.  The measured allocation site is the
duplicated `scan_toks_head` growth, but its allocation share is **not** used as
the wall-time explanation.

| Workload | Primary paired ratio | Replication paired ratio | Wall change |
|---|---:|---:|---|
| startup | 1.003 | — | +0.3 % (control) |
| `\csname` ×10⁶ | 1.007 | 1.004 | +0.4–0.7 % (control) |
| `\ifx` ×10⁶ | 1.010 | 1.010 | +1.0 % (control) |
| hello, 1 p | 0.995 | — | −0.5 % |
| long, 55 p | 1.000 | 1.000 | neutral |
| gx package/images, 1 p | 0.970 | 0.971 | **−2.9 to −3.0 %** |
| arXiv:2611.14493, 10 p | **0.960** | **0.964** | **−3.6 to −4.0 %** |
| arXiv:2401.02010, 27 p | **0.973** | **0.971** | **−2.7 to −2.9 %** |

Ratios are candidate / frozen baseline; below 1 is faster.  They are wall
measurements, not allocation percentages.

## Revision and pinned artifacts

| Item | Value |
|---|---|
| Experiment base | `749e8c5d` (reviewed macro-argument change `2a9aa33e` included) |
| Source/test commit | `72b3d12b` (`perf: use one owning buffer in scan_toks`) |
| Frozen baseline release | `…/latex-rs-perf-macro-argument-2026-11-15/bin/lrs-vm-candidate-361ce818`, 4,162,416 B, SHA-256 `361ce818ee5ed85a0e49405ce912946ecc46ce5b11fc30d52cf07d0c2b45f0a2` |
| Candidate release | `…/latex-rs-perf-scanner-buffer-2026-11-15/bin/lrs-vm-candidate`, 4,161,536 B, SHA-256 `52ba33e17f8c927c82cdb42622799feb1faf01d423ce914f8dc350376a415dcf` |
| Counter binary (baseline, not timed) | `…/bin/lrs-vm-counter-base-749e8c5d`, 4,165,784 B, SHA-256 `9f32d30bb05415df2b6131a96d8e7fe457e097b20cf49da63345ffab60675d89` |
| Counter binary (candidate, not timed) | `…/bin/lrs-vm-counter-candidate`, 4,165,432 B, SHA-256 `75ebcbcda4c0fb27891a9aa8bd83ac8a59fcf2d649a49f44f7cfed96a733beea` |
| Format (unchanged, no rebuild) | `…/etex-middle-delimiters-2026-11-13/pdflatex.lfmt`, 11,326,570 B, SHA-256 `a527f09a4bfdee2c0bcd1457912932d1ccbda9d9ec64d3481dd37c91fa78eaea`, schema 33 |
| pdfTeX oracle | `…/.TinyTeX/bin/x86_64-linux/pdftex`, 2,405,736 B, SHA-256 `1c5ff71156ee990c3a18402cf06d3671ecf748bd84fb3983dbd5d62b600bc40b`, 3.141592653-2.6-1.40.29 |
| pdfTeX format | `…/.TinyTeX/texmf-var/web2c/pdftex/pdflatex.fmt`, SHA-256 `4fb197f633d4b0924776913d11f87e29db1713d37e97b28e764d1e7c01260946` |
| Toolchain | rustc 1.99.1 (`58cf8f9c3` 2026-10-13), cargo 1.99.1 (`5f94df478` 2026-08-27) |
| Build | `CARGO_INCREMENTAL=0`, jobs 1, `TMPDIR=/var/tmp`, `SOURCE_DATE_EPOCH=946684800`; release opt-level 3/thin LTO/CGU 1/panic abort/strip; reused target `/var/tmp/hyperref-canonical-role-2026-11-15/target` |
| Machine | i5-1135G7, 4 cores/8 threads, 6.6 GiB RAM, Ubuntu 25.10, kernel 6.17.0-41-generic; `powersave`, CPU 3 |

The candidate release was rebuilt after the counter run and after the source
commit; the rebuild is byte-identical (SHA-256 above).  The released
`perf-current-warm-2026-11-15-target` (485 MiB) was deleted only after checking
that no cargo/rustc writer existed.  Frozen binaries, formats, evidence and
retained targets were preserved.

## Source change and all-exit contract

`scan_toks` now:

* takes the outer buffer with `mem::take(&mut self.scan_toks_head)` at entry
  (nested-scan ownership, exactly the old save point);
* pushes the **same** tokens, in the same order, into that one buffer:
  macro-definition tokens, `#` brace plus `END_MATCH` (`hash_brace`), body
  tokens, one `\the` extension, and the final trailing hash token;
* exits:

| Exit | Before | Candidate |
|---|---|---|
| `done` in macro-definition parameter scan | restore saved head, return empty | restore saved head, return empty |
| missing right brace in macro definition | push `END_MATCH`, error, return list, restore head | push `END_MATCH`, error, move working buffer out, restore head |
| `done` after `get_next` while `xpand` | restore head, return empty | same |
| `done` after `expand` while `xpand` | restore head, return empty | same |
| `done` outside `xpand` | restore head, return empty | same |
| normal end | set `scanner_status = NORMAL`, optional hash token, restore head, return local list | set `scanner_status = NORMAL`, optional hash token, move working buffer out, restore head |

`runaway` still clones `scan_toks_head` when printing, so its text is the
innermost active scan exactly as before: the outer buffer is not visible while
a nested scan owns the field.  `scan_toks_head` remains a `Vec<Token>` with the
same “non-empty means scanning” checkpoint meaning; both before and after, a
nested scan empties the field at its start and fills it with the inner list, so
the checkpoint refusal window is unchanged.  No other code writes the field
(grep of `crates/`: only `scan.rs`, `error.rs` read, and the checkpoint
non-empty tests).  `scanner_status` is still set only at entry and reset only
on the normal exit; error exits behave as before.  Brace stripping stays in
`macro_call`; `scan_toks` token order, `END_MATCH` positions, `hash_brace`,
parameter markers, protected/expanded/no-expand, `\the` and e-TeX paths are
untouched.  The returned `Vec` is the working buffer itself: no copy is shifted
to callers, `TokenList`, or the diagnostic path.

## Counter ceiling (untimed, separate binaries)

A counting `ScanGuard` (atomically accumulated) bracketed every `scan_toks`
entry/exit and observed each Vec push/extension and capacity growth.  Both
instrumented sources and modules are in `evidence/instrumentation/`; the
source was restored before every ordinary build.  The counter binaries were
never timed.  One run per real document, same prepared inputs and retained
format.

| Workload | scans; nested; max depth | baseline tokens (list + head + `\the`) | shadow pushes / growth events / added capacity bytes | candidate tokens (one buffer + `\the`) | candidate growth events / added capacity bytes |
|---|---:|---:|---:|---:|---:|
| arXiv:2611.14493 | 329,551; 16,098; 5 | 17,065,541 (7,698,416 + 7,698,416 + 1,668,709) | **7,698,416 / 747,065 / 54,381,512** | 9,367,125 | 747,065 / 54,381,512 |
| arXiv:2401.02010 | 81,736; 8,586; 6 | 3,513,567 (1,560,506 + 1,560,506 + 392,555) | **1,560,506 / 163,870 / 11,162,216** | 1,953,061 | 163,870 / 11,162,216 |

`hash_brace` was entered 2,915 / 693 times; all scans took the normal path in
these two documents (`path_done = path_missing_rbrace = 0`), and the
`\the` extension events (84,974 / 27,984) were unchanged.  Candidate token
count is exactly baseline minus the shadow pushes; the remaining growth is the
same single buffer that is returned. The 747,065 / 163,870 growth events
include initial allocations and reallocations. The byte counter sums
`(new_capacity - old_capacity) * size_of::<Token>()`, measuring capacity
added, not the sum of allocator requests. These capacity bytes cannot be
divided by whole-run requested allocator bytes to establish byte shares.
`total_tokens` counts `\the` extensions once in baseline despite two buffer
extensions; its explicit formula is a diagnostic definition, not all writes.
No counter percentage is used as wall-time attribution.

## Timed method and results

* One pinned CPU (CPU 3), `powersave`, warm page cache, fresh process in a
  fresh directory per sample, explicit cache pre-read, no cache drop.  Two
  warmups per engine/case discarded; **n=7** accepted pairs; engine order
  alternates by repetition.  Every attempt is retained, including equal
  samples; paired ratios are not deduplicated.
* Frozen environment: `SOURCE_DATE_EPOCH=946684800`, `FORCE_SOURCE_DATE=1`,
  `TZ=UTC`, `LC_ALL=C`, `LANG=C`, `TMPDIR=/var/tmp`; both engines use
  `-interaction=batchmode -no-shell-escape -fmt=<absolute> -jobname=<fixed>
  -progname=pdflatex` on the same source.  Real cases receive the identical
  converged pass-3 auxiliaries (one warm pass, not a clean multi-pass build).
* Wall is spawn→wait4; CPU/user/sys and peak RSS come from child `rusage`.
  Interference rule: discard only for a visible competing engine/build,
  load1 > 2, timeout, nonzero exit, a `!` log line, or missing/wrong-page PDF.
  Primary and replication had **0 discarded samples**.

### Primary (2026-11-15T06:02:51–06:03:44Z)

| Workload | baseline median ± MAD ms | candidate median ± MAD ms | ratio of medians | paired median | paired min–max | CPU ms base / cand | peak RSS kB base / cand |
|---|---:|---:|---:|---:|---:|---:|---:|
| startup | 47.893 ± 0.169 | 48.019 ± 0.240 | 1.003 | 1.003 | 0.991–1.019 | 47.3 / 47.5 | 47,096 / 47,176 |
| `\csname` | 502.997 ± 0.841 | 506.227 ± 1.820 | 1.006 | 1.007 | 1.002–1.015 | 502.4 / 505.5 | 47,188 / 47,104 |
| `\ifx` | 457.462 ± 0.470 | 461.667 ± 1.072 | 1.009 | 1.010 | 1.002–1.021 | 456.8 / 460.9 | 47,148 / 47,196 |
| hello | 69.477 ± 0.193 | 69.120 ± 0.122 | 0.995 | 0.995 | 0.988–1.009 | 68.5 / 68.0 | 47,180 / 47,096 |
| long | 176.053 ± 0.463 | 175.917 ± 0.323 | 0.999 | 1.000 | 0.992–1.013 | 175.0 / 174.8 | 47,168 / 47,104 |
| gx | 202.922 ± 0.449 | 197.468 ± 0.540 | 0.973 | 0.970 | 0.962–0.985 | 201.9 / 196.3 | 47,156 / 47,136 |
| arXiv:2611.14493 | 981.918 ± 4.856 | 941.734 ± 2.609 | **0.959** | **0.960** | 0.951–0.968 | 979.9 / 938.0 | 64,536 / 64,536 |
| arXiv:2401.02010 | 371.051 ± 1.059 | 360.970 ± 0.460 | **0.973** | **0.973** | 0.963–0.976 | 369.6 / 359.9 | 47,204 / 47,152 |

Primary paired ratios in repetition order:

* startup: `1.0093, 1.0048, 1.0189, 1.0020, 0.9912, 1.0030, 1.0002`
* `\csname`: `1.0022, 1.0065, 1.0102, 1.0097, 1.0044, 1.0154, 1.0037`
* `\ifx`: `1.0118, 1.0021, 1.0129, 1.0096, 1.0211, 1.0075, 1.0068`
* hello: `0.9982, 0.9884, 0.9902, 0.9943, 1.0044, 1.0087, 0.9949`
* long: `0.9923, 0.9996, 1.0086, 1.0004, 0.9937, 1.0130, 0.9997`
* gx: `0.9620, 0.9813, 0.9737, 0.9622, 0.9850, 0.9683, 0.9700`
* 14493: `0.9597, 0.9559, 0.9607, 0.9677, 0.9506, 0.9514, 0.9657`
* 02010: `0.9746, 0.9727, 0.9759, 0.9679, 0.9667, 0.9626, 0.9748`

### Replication (2026-11-15T06:03:58–06:04:48Z)

| Workload | baseline median ± MAD ms | candidate median ± MAD ms | ratio of medians | paired median | paired min–max |
|---|---:|---:|---:|---:|---:|
| `\csname` | 503.114 ± 0.252 | 506.756 ± 1.664 | 1.007 | 1.004 | 0.905–1.012 |
| `\ifx` | 456.712 ± 0.830 | 461.911 ± 1.165 | 1.011 | 1.010 | 1.006–1.017 |
| long | 176.211 ± 0.564 | 176.134 ± 0.427 | 1.000 | 1.000 | 0.956–1.006 |
| gx | 202.863 ± 0.272 | 197.785 ± 1.010 | 0.975 | 0.971 | 0.960–1.019 |
| 14493 | 976.908 ± 3.805 | 940.947 ± 0.730 | **0.963** | **0.964** | 0.926–0.996 |
| 02010 | 370.723 ± 0.353 | 361.124 ± 1.158 | **0.974** | **0.971** | 0.959–1.001 |

One `\csname` replication pair and one gx replication pair contain a ≥4.5 %
single-engine outlier; both are retained and the medians are reported.  The
real-document improvement reproduced in every replication pair except two
02010 pairs at 1.001.

## Correctness evidence (outside timed samples)

* **New differential trace fixture**
  `crates/lrs-vm/tests/trace/07-edef-nested-scan-runaway.tex` with committed
  pdfTeX log.  It covers nested `scan_toks` while an `\edef` is already
  scanning (`\pdfescapestring`, `\pdfstrcmp`, nested `\pdfescapename`), the
  `\the` extension branch, hash-brace definitions, missing-left-brace
  recovery, delimited-argument `\par` runaway, and EOF while scanning a
  definition (innermost `DEFINING` runaway).  `scripts/vm-diff.sh` is
  byte-identical to pdfTeX; the fixture is in `PASSING`.
* Focused direct `vm-diff` checks: `02-macros-runaway`,
  `02-macros-runaway-align`, `02-macros-outer`, `02-macros-parameters`,
  `02-macros-hash-bodies`, `07-edef-basic`, `07-edef-expand`,
  `07-edef-protected`, `07-edef-detokenize`, `07-edef-showtokens` all pass.
* **Full suite**, once at the stable final source:
  `cargo test -j1 -p lrs-vm -p lrs-kpse` → **581 passed / 0 failed / 66
  ignored** across 24 test binaries; `trace_logs` and the 84.36 s
  `format_reload_equivalence` both pass.  This is an actual count.
* **Fresh verification** `verify_scanner_buffer.py` → `PASS`:
  candidate PDFs byte-equal the retained baseline and retained real-document
  candidates; strict public gate pages hello 1/1, long **55/55**, gx 1/1,
  14493 **10/10**, 02010 **27/27**; text, font inventory and decoded
  `ToUnicode`/CMaps equal; full auxiliary suffix union
  `.aux .bbl .bcf .idx .ind .lof .lot .nav .out .snm .toc` equal to baseline
  and fresh pdfTeX (fixed cases) or unchanged from the supplied converged aux
  (real cases); status probe byte-identical to pdfTeX with all 11 `STATUS-`
  markers.
* Representative candidate PDFs (also in `evidence/artifacts/`):

| Case | SHA-256 | bytes | pages gated |
|---|---|---:|---:|
| hello | `cd288fdefde599330001d9030db2e4c2c283d48e8d60a8eff45adb86a362ceea` | 12,834 | 1/1 |
| long | `108994398ceca2ad574db8992b801b6a1daccc22e5eeb2ca0e12307f0f3484e6` | 154,022 | **55/55** |
| gx | `a8e6df63264f070014eb38a13810278f31b98decbef891802cd773f35234ff19` | 29,680 | 1/1 |
| 2611.14493 | `8efeabda046c5789a9939259eab56eb2694acf8e5c86cef379caaaf2c4205d7f` | 585,407 | 10/10 |
| 2401.02010 | `f929b9a3f7d1a75a9ad36977a8d9bcb733802f012825cc66fa5d2ce0a1113139` | 389,815 | 27/27 |

* Format/snapshot: the retained schema-33 format was never rebuilt; ordinary
  `load_format` timing rows are unchanged and the format-reload trace gate
  passes.  Checkpoint serialization was not exercised as a benchmark; its
  unit tests are inside the 581 and the non-empty `scan_toks_head` boundary
  meaning is unchanged.
* No engine/test/script/Cargo/vendor change beyond the source commit above;
  `MANAGER-NOTES.md` and `PLAN.md` were not edited.

## Unexplained bins and limits

* **Control direction.**  Startup, `\csname` and `\ifx` are 0.3–1.1 % slower in
  both runs, consistently outside their paired bands, while the real documents
  and gx are 2.7–4.0 % faster.  The absolute control delta is small (0.1–4.1
  ms) and no mechanism is proven; code layout is a candidate explanation, not
  a claim.  There is no universal no-regression result.
* **Long neutral.**  Long is dominated by shipout/node work; its macro-token
  scan traffic is a small share, so a neutral point estimate is expected and
  is not evidence against the real-document result.
* **Allocation share is not wall share.**  The removed site is 747,065 shadow
  allocations and 54.4 MB added capacity on 14493, but per-allocation
  arithmetic differs between the two documents; the measured 4.0 %/2.7 %
  wall gains are the result, not an allocation-percent prediction.
* Single machine, one pinned CPU, `powersave`, warm cache, one session,
  n=7 primary plus one n=7 key-row replication.  No cold-cache, thermal,
  absolute-performance, same-process/editor, checkpoint-latency, incremental
  edit, full-108, reference-campaign or format-build claim.  Corpus status
  remains 106 verified passes plus accepted 14505 FAIL and 08149 NOVERDICT;
  font-six-only deferral unchanged.
* No Fable/other-model result was used or claimed.  No independent review was
  requested in this sub-agent task; the final Sol HIGH gate remains the
  manager's.

## Storage and reproduction

The timed runs were compacted to the retained raw JSON/CSV, counter lines and
representative PDFs.  The reused target grew by about 300 MiB net; `perf-
current-warm-2026-11-15-target` was released serially, no frozen binary,
format, evidence directory or old artifact was deleted, and free space stayed
at or above 1.4 GiB.  Reproduction commands are in `commands.sh`; raw arrays
and exact paired ratios are in `evidence/raw/`; counter outputs are in
`evidence/counters/`; the complete instrumentation diffs and both
`scancount.rs` module copies are in `evidence/instrumentation/`; suite,
benchmark and verification logs are in `evidence/logs/`.

## Independent review and integration qualifications

Sol HIGH GO for exact 7f71450f; report
`/var/tmp/review-scanner-7f71450f/REVIEW.md`. Independent 28 baseline-matching
probes, 21 oracle matches, seven unchanged baseline differences, and ten
selected controls passed. No independent compile or broad campaign rerun.

The predeclared keep condition required controls not degraded beyond noise;
that condition was not met literally. Integration explicitly accepts the
measured approximately 1% macro-control slowdown in exchange for the repeatable
real-document improvement. It is a tradeoff, not fulfillment of that condition
or a universal no-regression claim. All original samples remain unchanged.

The manager corrected capacity-counter terminology and reproduction instructions
only. Both instrumented patches start from 749e8c5d, and the separate matching
scancount.rs must be copied. No production code or measurements changed.
