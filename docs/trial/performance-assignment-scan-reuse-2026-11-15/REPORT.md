# Assignment `scan_toks` working-buffer reuse: measurement and verification

Narrow implementation and matched measurement on the reviewed ordinary engine.
Production/test commit `7ecb5bf6` (`perf: reuse assignment scan working buffer`)
on `t3/scanner-buffer-reuse`, based on reviewed `84dd3a7f`
(production source unchanged from engine/tests `343260f4`, source `c25ecb10`).
One private scan body, one runtime spare field, two owning assignment call
sites, one new differential trace fixture and four focused unit tests.  No
`TokenList` representation/API/schema/format/checkpoint-wire, unsafe,
dependency or unrelated-site change; no format rebuild, full-corpus campaign
or checkpoint benchmark.

## Verdict

**KEEP.**  The untimed counter gate passed on both real papers with exact
emitted-token identity.  The matched primary and the one independent
target-family replication both met every predeclared strict threshold.  All
correctness gates passed, and the final native suite is
**585 passed / 0 failed / 66 ignored** (581 previous + four new focused unit
tests; the new trace fixture is inside the existing single `trace_logs` test).

| Gate | Requirement | Measured | Result |
|---|---|---|---|
| 2611.14493 growth events saved | >= 600,000 | **642,041** (747,065 -> 105,024) | pass |
| 02010 growth events saved | >= 125,000 | **134,452** (163,870 -> 29,418) | pass |
| emitted token digest/counts | identical | digest `5e9214dae3461b9b` / `dbb495965684f303`; 9,367,125 / 1,953,061 tokens; every scan/path count identical | pass |
| primary 14493 paired median | <= 0.985 | **0.9711** | pass |
| primary 02010 paired median | <= 0.995 | **0.9837** | pass |
| replica 14493 paired median | <= 0.985 | **0.9647** | pass |
| replica 02010 paired median | <= 0.995 | **0.9871** | pass |
| control row medians | <= 1.015 | primary <= 0.9989, replica <= 1.0001 | pass |
| peak RSS | <= 1.10 x baseline | 0.9981-1.0017 primary; 0.9984-1.0006 replica | pass |
| correctness / PDF bytes / strict gates | exact | all pass (below) | pass |

Ratios are candidate / frozen baseline; below 1 is faster.  They are wall
measurements, not allocation percentages.  The growth-event counter is a
capacity-change count, not an allocator-call count; capacity-added bytes are
not allocator-copy bytes.

## Pins and build

| Item | Value |
|---|---|
| Experiment base | `84dd3a7f`; reviewed production `343260f4`, source `c25ecb10` |
| Source/test commit | `7ecb5bf6` |
| Frozen baseline | `~/.cache/latex-rs-perf-csname-assembly-2026-11-15/bin/lrs-vm-candidate`, 4,163,608 B, SHA-256 `31ba09034fc852847f71e9425ecc8d005cb6f926c3d7609771cbf773605f3c96` |
| Candidate release | `~/.cache/latex-rs-perf-assignment-scan-2026-11-15/bin/lrs-vm-candidate`, 4,163,608 B, SHA-256 `013df976913737fd3a722fd2d20b27e151d59e8ce1b3d367f5be7ae7c1525d9a` |
| Counter binary (base) | `…/bin/lrs-vm-counter-base`, SHA-256 `fdc0c4a4219dfccebf31dacf33d4f4c5821d1a77d3022df003b586b18360342c` |
| Counter binary (candidate) | `…/bin/lrs-vm-counter-candidate`, SHA-256 `b58b152fca608a13607955b1bb76f448e4b837161f731846076272638f58487c` |
| Debug test helper | `…/helpers/lrs-vm-debug-helper`, SHA-256 `0d2cfa10c9227364ded544d0293290f64ebc490c9a763855e72bdd248130beb4` |
| Historical zero-test helper (not a unit-test executable) | `…/helpers/lrs_vm-libtest-helper`, SHA-256 `6e46e49a0604a5bd47fe8d9a4010eb4e141ff10cb126d66bf14c08a7ab74e376` |
| Format (unchanged, no rebuild) | `…/etex-middle-delimiters-2026-11-13/pdflatex.lfmt`, 11,326,570 B, SHA-256 `a527f09a4bfdee2c0bcd1457912932d1ccbda9d9ec64d3481dd37c91fa78eaea`, schema 33 |
| pdfTeX oracle | `~/.TinyTeX/bin/x86_64-linux/pdftex`, SHA-256 `1c5ff71156ee990c3a18402cf06d3671ecf748bd84fb3983dbd5d62b600bc40b`, 3.141592653-2.6-1.40.29 |
| pdfTeX format | `~/.TinyTeX/texmf-var/web2c/pdftex/pdflatex.fmt`, SHA-256 `4fb197f633d4b0924776913d11f87e29db1713d37e97b28e764d1e7c01260946` |
| Toolchain | rustc 1.99.1 (`58cf8f9c3` 2026-10-13), cargo 1.99.1 (`5f94df478` 2026-08-27) |
| Build | `CARGO_INCREMENTAL=0`, jobs 1, `TMPDIR=/var/tmp`, `SOURCE_DATE_EPOCH=946684800`, reused `/var/tmp/hyperref-canonical-role-2026-11-15/target` release; CPU 3 |

The candidate release was frozen before the instrumented builds overwrote the
reused target, and two helpers were frozen separately after the final test build.
The file named `lrs_vm-libtest-helper` contains zero tests; its hash is
accurate, but it cannot reproduce the supplied unit-test execution.  Restoring the ordinary source and rebuilding the release
reproduced SHA-256 `013df9…` byte-identically.

The benchmark raw records name source SHA `2b644087`, the commit at which the
campaign ran.  The later source/test amend `7ecb5bf6` changed only
`crates/lrs-vm/tests/trace/PASSING` (adding the new trace name); production
source is byte-identical and the ordinary release rebuilt byte-identically.

## Source change

`scan_toks` keeps its existing single working buffer in `scan_toks_head` and
its complete save/restore/nested/error contract (see
[SOURCE-CONTRACT.md](SOURCE-CONTRACT.md)).  The public wrapper now calls a
private body with `Vec::new()`, exactly the old fresh allocation.  The two
owning sites switch to a private `scan_toks_owned`:

* take `scan_toks_spare` (runtime-only `Vm` field, `mem::take`);
* clear it and install it as the working buffer;
* on the success/missing-brace return, build `TokenList::from_slice(&list)`;
* clear the source vector and return it to the spare only when
  `capacity <= 32,768` tokens (131,072 B); larger buffers are dropped.

`assign_def` uses the owned entry directly.  In `assign_toks`, the
`\output` target keeps the exact old `scan_toks` + brace-wrap +
`TokenList::new` path, including the empty-output case; only the non-output
branch uses `scan_toks_owned`.  The spare is never in `State`/`FormatState`,
never read as tokens, never checkpointed and never serialized.  Nested scans
cannot access a live outer buffer; a returned nested buffer may serve a
later sibling scan; a nested owned scan may deposit its buffer into the spare, and the
outer caller's later recycle replaces it.  No unsafe, public API, dependency,
schema or format change.

## Untimed counter measurement

Two separate diagnostic binaries from the same counter module, one on the
frozen baseline source and one on the candidate source; never timed.  The
counters observe every push/extend of the scan working vector, count each
capacity change once, sum `(new_capacity - old_capacity) * 4`, and accumulate
an FNV-1a digest and token count of every list actually returned.  Instrumented
sources and patches are under `evidence/instrumentation/`; inputs are the
prepared real sources with the supplied converged pass-3 auxiliaries.  Both
runs exited 0 with no `!` line and the expected 10/27 pages.

| Case | Scans | Baseline growths / capacity bytes | Candidate growths / capacity bytes | Growths saved | Bytes saved |
|---|---:|---:|---:|---:|---:|
| arXiv:2611.14493 | 329,551 | 747,065 / 54,381,512 | 105,024 / 4,275,704 | **642,041** | 50,105,808 |
| arXiv:2401.02010 | 81,736 | 163,870 / 11,162,216 | 29,418 / 1,330,616 | **134,452** | 9,831,600 |

Identity between baseline and candidate: scan count `329,551 / 81,736`,
macro-definition scans `240,255 / 61,796`, expanding scans `150,405 / 40,869`,
nested scans `16,098 / 8,586`, maximum depth `5 / 6`, pushes
`7,698,416 / 1,560,506`, extensions `84,974 / 27,984`, extension tokens
`1,668,709 / 392,555`, returned scans `329,551 / 81,736`, returned tokens
`9,367,125 / 1,953,061`, paths all normal, hash-brace `2,915 / 693`, and
digests `5e9214dae3461b9b / dbb495965684f303`.  Candidate definition growth is
12 / 11 events (essentially the first-scan allocations); the remaining
105,012 / 29,407 absorbing-scan growths are the unchanged non-owning sites
(`\expanded`, `\the`, `\uppercase`, `\lowercase`, macro arguments and command
scans) that still use `Vec::new()`.

The growth reduction is an actual measured capacity-change count, not the
research model estimate (683-690k / 140-141k).  Capacity bytes are capacity
added, not allocator requests or bytes copied inside the allocator; `Vec`
extend may reserve exactly, so these bytes are not converted to allocator-copy
percentages.  The noncryptographic FNV digest/count equality supports unchanged scan
sequences; the source audit and differential oracle checks provide separate
evidence. Digest equality alone is not collision-proof.

## Timed method and results

Existing reviewed fail-closed runner adapted only for the two engine paths:
fresh process and fresh directory per sample, pinned CPU 3, warm page cache,
converged pass-3 aux on both real cases, two discarded warmups per engine/case,
n=7 timed pairs, engine order alternating by repetition.  Any timeout,
nonzero exit, TeX `!` line, missing/wrong-page PDF, competing build/engine or
load1 > 2 fails the campaign; no retry, no discard-and-continue.  All 32
primary warmups, 24 replica warmups, 112 primary timed samples and 84 replica
timed samples are retained in `evidence/bench/*/raw/`; the run directories
remain in the cache.  No sample failed the guards.

### Primary (2026-11-15T09:21:26Z-09:22:17Z)

| Workload | Baseline median ± MAD ms | Candidate median ± MAD ms | Ratio of medians | Paired median | Paired min-max | CPU ms base/cand | Peak RSS kB base/cand |
|---|---:|---:|---:|---:|---:|---:|---:|
| startup | 49.614 ± 0.334 | 49.242 ± 0.160 | 0.9925 | 0.9928 | 0.9846-0.9987 | 48.4 / 48.1 | 47,104 / 47,184 |
| `\csname` | 449.422 ± 1.095 | 447.335 ± 0.588 | 0.9954 | 0.9989 | 0.9178-1.0042 | 448.2 / 446.2 | 47,180 / 47,156 |
| `\ifx` | 459.781 ± 0.360 | 455.234 ± 0.945 | 0.9901 | 0.9897 | 0.9800-1.0040 | 458.5 / 454.0 | 47,104 / 47,108 |
| hello | 69.165 ± 0.417 | 68.767 ± 0.331 | 0.9943 | 0.9929 | 0.9858-1.0051 | 68.1 / 67.7 | 47,192 / 47,104 |
| long | 173.933 ± 0.717 | 172.460 ± 0.324 | 0.9915 | 0.9925 | 0.9874-1.0319 | 172.7 / 171.3 | 47,104 / 47,148 |
| gx | 195.022 ± 0.711 | 191.429 ± 0.379 | 0.9816 | 0.9821 | 0.9711-1.0332 | 193.9 / 190.3 | 47,152 / 47,180 |
| arXiv:2611.14493 | 929.994 ± 1.060 | 901.923 ± 2.179 | 0.9698 | **0.9711** | 0.9597-0.9808 | 928.6 / 900.6 | 64,536 / 64,480 |
| arXiv:2401.02010 | 355.281 ± 0.955 | 350.280 ± 0.902 | 0.9859 | **0.9837** | 0.9640-0.9898 | 354.2 / 349.1 | 47,100 / 47,084 |

### Replication (2026-11-15T09:22:30Z-09:23:18Z, independent target-family run)

| Workload | Baseline median ± MAD ms | Candidate median ± MAD ms | Ratio of medians | Paired median | Paired min-max |
|---|---:|---:|---:|---:|---:|
| `\csname` | 447.692 ± 0.660 | 447.749 ± 1.517 | 1.0001 | 1.0001 | 0.9934-1.0083 |
| `\ifx` | 459.767 ± 1.274 | 454.240 ± 1.031 | 0.9880 | 0.9882 | 0.9746-1.0152 |
| long | 173.315 ± 0.369 | 172.609 ± 0.507 | 0.9959 | 0.9891 | 0.9833-1.0032 |
| gx | 194.956 ± 0.654 | 191.752 ± 0.610 | 0.9836 | 0.9842 | 0.9557-0.9867 |
| arXiv:2611.14493 | 933.516 ± 5.621 | 901.552 ± 1.041 | 0.9658 | **0.9647** | 0.9472-1.0313 |
| arXiv:2401.02010 | 357.086 ± 1.772 | 352.774 ± 1.639 | 0.9879 | **0.9871** | 0.9666-0.9931 |

Every paired ratio is retained in `evidence/bench/*/raw/raw.json` and
`samples.csv`.  Notable retained outliers (not discarded): primary gx
1.0332 and long 1.0319; primary `\csname` 0.9178; replica 14493 1.0313;
replica `\ifx` 1.0152.  Control *row medians* are all at or below 1.0001, but
the replica `\ifx` single pair and primary gx single pair exceed 1.015; they
are reported, not hidden, and no calibration or retry was applied.  No
universal no-regression or allocation-percentage claim follows.

## Correctness evidence

* New differential trace
  `crates/lrs-vm/tests/trace/07-assignment-scan-buffer.tex` + committed
  pdfTeX log, listed in `PASSING`.  It covers empty/plain/hash-brace/protected
  definitions, `\edef` with `\unexpanded`/`\expanded`, `\the\toks`, nested
  `\pdfescapestring`/`\pdfstrcmp` scanning, non-output `\toks`, the
  `\output` brace-wrapped `\showthe\output`, missing-left-brace recovery,
  delimited-argument `\par` runaway, post-error definition, and
  EOF-while-defining runaway.  `scripts/vm-diff.sh` is byte-identical.
* Focused `vm-diff` PASS (frozen candidate): the new fixture plus
  `07-edef-nested-scan-runaway`, `02-macros-runaway`,
  `02-macros-runaway-align`, `02-macros-outer`, `02-macros-parameters`,
  `02-macros-hash-bodies`, `07-edef-basic`, `07-edef-expand`,
  `07-edef-protected`, `07-edef-detokenize`, `07-edef-showtokens`,
  `07-edef-toks`, `07-edef-unexpanded`, `07-edef-the`,
  `05-grouping-afterassignment`, `03-expansion-the`.
* Four focused unit tests in `scan.rs`: reuse of the same spare allocation;
  nested owned scan isolation; early `done` empty return with restored outer
  field; exact 32,768-slot retention and over-cap drop.
* Checkpoint/format/alias: the only checkpoint/loaded-format scanner read is
  the unchanged `scan_toks_head.is_empty()` predicate; the new field is in
  `Vm` (not `State`/`FormatState`), so capture/format wire cannot see it.
  `format_reload_equivalence` and the existing checkpoint boundary suite pass
  in the 585/0/66 run.  No mid-scan capture was benchmarked.
* Untimed `verify_assignment_scan.py` -> **PASS**:
  - candidate PDFs byte-equal baseline for hello (1/1), long (55/55), gx
    (1/1), 2611.14493 (10/10), 02010 (27/27);
  - candidate PDFs equal the retained reviewed-candidate hashes for both real
    papers; strict fresh pinned-pdfTeX `pdf-verify.py` gates pass for every
    page, with equal text, font inventory and decoded `ToUnicode`/CMaps;
  - the full auxiliary suffix key union
    `.aux .bbl .bcf .idx .ind .lof .lot .nav .out .snm .toc` is equal to
    baseline and fresh oracle where applicable, and real-case supplied aux is
    unchanged;
  - genuine two-pass gx: candidate pass-2 PDF byte-equals baseline pass-2,
    pass-1 differs from pass-2, both engines exit 0, and the fresh pdfTeX gate
    passes;
  - status probe byte-identical to pinned pdfTeX with all 11 `STATUS-`
    markers.
* Final native `cargo test -j1 -p lrs-vm -p lrs-kpse` at the frozen source:
  **585 passed / 0 failed / 66 ignored** across 24 test binaries; trace logs
  and the 83.40 s format-reload test pass.  This is the only full native run
  for this experiment; it was not repeated after the docs-only commit.

Representative candidate PDF hashes (files in
`evidence/verification/artifacts/`):

| Case | SHA-256 | bytes | pages |
|---|---|---:|---:|
| hello | `cd288fdefde599330001d9030db2e4c2c283d48e8d60a8eff45adb86a362ceea` | 12,834 | 1/1 |
| long | `108994398ceca2ad574db8992b801b6a1daccc22e5eeb2ca0e12307f0f3484e6` | 154,022 | 55/55 |
| gx | `a8e6df63264f070014eb38a13810278f31b98decbef891802cd773f35234ff19` | 29,680 | 1/1 |
| 2611.14493 | `8efeabda046c5789a9939259eab56eb2694acf8e5c86cef379caaaf2c4205d7f` | 585,407 | 10/10 |
| 2401.02010 | `f929b9a3f7d1a75a9ad36977a8d9bcb733802f012825cc66fa5d2ce0a1113139` | 389,815 | 27/27 |

## Scope, limits and storage

Single machine, one pinned CPU, `powersave`, warm cache, one session, n=7
primary plus one n=7 target-family replication.  No cold-cache, thermal,
absolute-performance, checkpoint-latency, incremental-editor or full-corpus
claim.  No format rebuild and no 108/reference campaign.  Counter overhead and
capacity bytes are diagnostic, never wall-time attribution.  The retained
spare is capped at 131,072 B per VM; no larger scan buffer is pinned.

Canonical target `/var/tmp/hyperref-canonical-role-2026-11-15/target` was reused
after a no-writer check; no duplicate target was created.  Frozen baseline,
format, prior binaries and evidence were preserved.  Free space was about
1.4 GiB at launch and fell to 883 MiB after the final required debug test
build. This crossed the predeclared 1.1 GiB stop line, an operational
deviation; **no old artifact was removed**.  Only the debug test intermediates
newly created by this task (1.01 GB under `target/debug/deps` plus the new
debug `lrs-vm` binary) were then deleted, after freezing the debug and
lib-test helpers in the cache; free space returned to about 1.8 GiB.  Net new
retained evidence is about 168 MB in
`~/.cache/latex-rs-perf-assignment-scan-2026-11-15/` plus 2.9 MB committed,
far below 350 MiB; no old cache, target, format or binary was cleaned.

## Artifacts

Committed here: this report, [PREDECLARATION.md](PREDECLARATION.md),
[SOURCE-CONTRACT.md](SOURCE-CONTRACT.md), [SELF-REVIEW.md](SELF-REVIEW.md),
[commands.sh](commands.sh), the benchmark/verification/counter scripts,
`evidence/instrumentation/` (both complete instrumented sources, modules and
patches), `evidence/counters/`, full primary/replica raw benchmark records,
verification JSON/log and representative PDFs, and a self-excluding
`MANIFEST.sha256` verified from a fresh `git archive`.

## Independent review and evidence corrections

Sol HIGH approved exact `6c293add` with no material source findings. Fresh
oracle scanner, identity, capacity-boundary and loaded-format controls passed;
raw arithmetic and supplied 585/0/66 accounting were verified. No independent
unit or checkpoint-unit execution is claimed: the retained executable named
`lrs_vm-libtest-helper` lists zero tests. The full-suite log remains supplied
evidence. No rebuild or broad rerun was performed for these documentation fixes.

All output-routine assignments, including empty output, keep the old scan path.
Distinct live allocations are the nesting invariant; a returned nested buffer
can service a sibling scan. The source comment's 83.7 KiB label is a unit typo:
20,915 four-byte tokens occupy 83.7 decimal kB (81.7 KiB). The actual spare cap
is 131,072 bytes (128 KiB), unchanged. Production source is kept byte-identical
to the reviewed candidate; its comment typo does not affect the bound.
