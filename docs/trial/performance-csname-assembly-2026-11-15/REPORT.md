# Direct byte assembly in `do_cs_name`: measurement and verification

Narrow implementation and matched measurement on the reviewed ordinary engine
(base `444fe5d3`, merged scanner-buffer `7f71450f` / source `72b3d12b`).
One production change in `crates/lrs-vm/src/expand.rs::do_cs_name` (§368), one
new differential trace fixture, one full native suite, fresh strict-oracle
verification.  No representation/schema/format/checkpoint-wire, `TokenList`,
input/IO, registry, global-cache, unsafe, dependency or other optimisation
change; no merge, PR, corpus campaign or format rebuild.

## Result

`do_cs_name` used to collect the name as `Vec<Token>` and then, for a
multiletter name, allocate a second `Vec<u8>` and copy every token's
`byte().unwrap_or(0)` into it.  The candidate collects those same bytes
directly into one local `Vec<u8>`; empty and single-byte names still use the
direct `NULL_CS`/`SINGLE_BASE` paths and `id_lookup` receives the same byte
slice.

On the targeted `\csname`×10⁶ workload the paired wall-time ratio is
**0.882 primary / 0.883 replication** (about 12 % faster).  The two real
documents are 1.0–2.3 % faster in point estimates, and the other controls are
neutral to slightly faster.  No row's paired median degrades; individual
single-engine outliers are retained and shown below.
The allocation counter shows exactly why the target moves: for a 7-byte name
the old code performs three local allocator events (two `Token`-vector
growths plus the second name allocation, ~55 requested bytes), the candidate
one (`u8` vector growth to its 8-byte minimum, 8 requested bytes).  This is
site evidence, not a wall-time percentage claim.

## Revision and pinned artifacts

| Item | Value |
|---|---|
| Experiment base | `444fe5d3` |
| Source/test commit | `c25ecb10` (`perf: assemble csname bytes directly in do_cs_name`) |
| Frozen baseline release | `~/.cache/latex-rs-perf-scanner-buffer-2026-11-15/bin/lrs-vm-candidate`, 4,161,536 B, SHA-256 `52ba33e17f8c927c82cdb42622799feb1faf01d423ce914f8dc350376a415dcf` |
| Candidate release | `~/.cache/latex-rs-perf-csname-assembly-2026-11-15/bin/lrs-vm-candidate`, 4,161,040 B, SHA-256 `31ba09034fc852847f71e9425ecc8d005cb6f926c3d7609771cbf773605f3c96` |
| Counter binary (base, not timed) | `…/bin/lrs-vm-counter-base`, SHA-256 `a8c6678c79a869bfe7ddfbee953b70afed420f01e8befec32b6e8ce267770573` |
| Counter binary (candidate, not timed) | `…/bin/lrs-vm-counter-candidate`, SHA-256 `c16c30220711cc0c811292973c1ba3d378c4f2772ce8958f4cc60a0f5a93013f` |
| Format (unchanged, no rebuild) | `…/etex-middle-delimiters-2026-11-13/pdflatex.lfmt`, 11,326,570 B, SHA-256 `a527f09a4bfdee2c0bcd1457912932d1ccbda9d9ec64d3481dd37c91fa78eaea`, schema 33 |
| pdfTeX oracle | `~/.TinyTeX/bin/x86_64-linux/pdftex`, 2,405,736 B, SHA-256 `1c5ff71156ee990c3a18402cf06d3671ecf748bd84fb3983dbd5d62b600bc40b`, 3.141592653-2.6-1.40.29 |
| pdfTeX format | `~/.TinyTeX/texmf-var/web2c/pdftex/pdflatex.fmt`, SHA-256 `4fb197f633d4b0924776913d11f87e29db1713d37e97b28e764d1e7c01260946` |
| Toolchain | rustc 1.99.1 (`58cf8f9c3` 2026-10-13), cargo 1.99.1 (`5f94df478` 2026-08-27) |
| Build | `CARGO_INCREMENTAL=0`, jobs 1, `TMPDIR=/var/tmp`, `SOURCE_DATE_EPOCH=946684800`; release opt-level 3/thin LTO/CGU 1/panic abort/strip; reused target `/var/tmp/hyperref-canonical-role-2026-11-15/target` |
| Machine | i5-1135G7, 4 cores/8 threads, 6.6 GiB RAM, Ubuntu 25.10, kernel 6.17.0-41-generic; `powersave`, CPU 3 |

The candidate release was rebuilt after the counter runs and after the source
commit; the rebuild is byte-identical to the first candidate build (same
SHA-256 above).  Instrumentation was removed and `crates/lrs-vm/src` matched
the source commit before every ordinary build.  No pre-existing target,
helper, format or evidence was deleted; only this experiment's timed run
directories were compacted after their raw arrays/hashes were saved.

## Source change and contract

See [SOURCE-CONTRACT.md](SOURCE-CONTRACT.md).  In short: `Token::byte` is a
pure function of the token bits, `get_x_token` has already fixed `cur_tok`
when the loop body stores it, and no consumer observes the local vector
except through `len()` and the converted bytes.  `is_in_csname`,
missing-`\endcsname` diagnostics and `back_error`, empty/single paths,
`id_lookup`, undefined→relax definition and the final
`cur_cs`/`cur_tok`/`back_input` sequence keep their order and arguments.
The production diff is one 21-line hunk in `expand.rs`.

## Counter ceiling (untimed, separate counter binaries)

Temporary module `evidence/instrumentation/csnamecount.rs` (whole-run
`GlobalAlloc` counters, whole-routine allocation deltas, and exact site
counters derived from observed vector-capacity changes) plus
`base.patch`/`candidate.patch` were applied to clean checkouts of
`444fe5d3`; both sources and the module are retained.  Counter binaries were
never timed and are not the ordinary release.  One run per input, same
prepared real inputs and retained format.

**Capacity-added** bytes are `(new_capacity - old_capacity) * element_size`;
**allocator-request** bytes are `new_capacity * element_size` for every
growth event (and the exact `len` for the old `with_capacity(len)` name
vector).  They are different measures and are not interchangeable.

| Workload | variant | csname calls | site allocator events | capacity-added B | allocator-request B | name allocs / request B | growth events |
|---|---|---:|---:|---:|---:|---:|---:|
| `\csname`×10⁶ | base | 1,000,013 | 3,000,059 | 32,001,312 | 55,002,691 | 1,000,013 / 7,000,275 | 2,000,046 |
| `\csname`×10⁶ | candidate | 1,000,013 | 1,000,033 | 8,000,328 | 8,000,552 | 0 / 0 | 1,000,033 |
| arXiv:2611.14493 | base | 97,514 | 410,677 | 8,720,320 | 17,461,691 | 96,718 / 1,568,555 | 313,959 |
| arXiv:2611.14493 | candidate | 97,514 | 218,884 | 2,186,656 | 3,599,560 | 0 / 0 | 218,884 |
| arXiv:2401.02010 | base | 35,452 | 155,790 | 3,797,696 | 7,686,128 | 35,139 / 652,976 | 120,651 |
| arXiv:2401.02010 | candidate | 35,452 | 85,859 | 950,816 | 1,620,512 | 0 / 0 | 85,859 |

Site allocator events = growth events + name allocations.  The candidate
removes 2,000,026 / 191,793 / 69,931 local allocator events and 47,002,139 /
13,862,131 / 6,065,616 requested bytes respectively.  All semantic counters
are identical between the variants on every input: scan iterations
8,000,288 / 1,666,070 / 688,429; collected tokens 7,000,275 / 1,568,556 /
652,977; length buckets (0/1/multi) 0/0/1,000,013, 795/1/96,718,
312/1/35,139; `byte_none=0`; `lookup_existing/new` 1,000,003/10,
87,184/9,534, 32,909/2,230; defined/undefined 1,000,000/13,
84,012/13,502, 32,124/3,328; missing-`\endcsname` 0 on all three;
macro calls while a csname scan was active 0 / 129,687 / 62,288.  These are
the same semantic work; only the local representation changed.

Whole-run `GlobalAlloc` calls (for context, not site attribution):
4,429,087→2,429,061 on the synthetic, 6,453,294→6,261,709 on 14493 and
2,872,121→2,802,241 on 02010.  Whole-routine allocation deltas are also
retained in the raw stderr; nested csname scans make those deltas overlap and
they are **not** added up as site shares.  The exact site counters above are
the evidence.

## Timed method and results

* One pinned CPU (CPU 3), `powersave`, warm page cache, fresh process and
  directory per sample, explicit cache pre-read, no cache drop.  Two warmups
  per engine/case discarded; **n=7** accepted pairs; engine order alternates
  by repetition.  Every attempt is retained, including equal samples and
  single-engine outliers; paired ratios are not deduplicated.
* Frozen environment: `SOURCE_DATE_EPOCH=946684800`,
  `FORCE_SOURCE_DATE=1`, `TZ=UTC`, `LC_ALL=C`, `LANG=C`, `TMPDIR=/var/tmp`;
  both engines use `-interaction=batchmode -no-shell-escape
  -fmt=<absolute> -jobname=<fixed> -progname=pdflatex` on the same source.
  Real cases receive the identical converged pass-3 auxiliaries.
* Wall is spawn→wait4; CPU/user/sys and peak RSS come from child `rusage`.
  Interference rule: discard only for a visible competing engine/build,
  load1 > 2, timeout, nonzero exit, a `!` log line, or missing/wrong-page
  PDF.  Both runs had **0 discarded samples**; `load1` stayed below 0.9.

### Primary (2026-11-15T06:51:00–06:51:53Z)

| Workload | baseline median ± MAD ms | candidate median ± MAD ms | ratio of medians | paired median | paired min–max | CPU ms base / cand |
|---|---:|---:|---:|---:|---:|---:|
| startup | 49.671 ± 1.602 | 48.314 ± 0.169 | 0.973 | 0.982 | 0.854–1.026 | 49.0 / 47.7 |
| `\csname` | 512.191 ± 4.801 | 449.726 ± 0.904 | **0.878** | **0.882** | 0.751–0.901 | 511.5 / 449.1 |
| `\ifx` | 467.961 ± 3.051 | 465.411 ± 3.621 | 0.995 | 0.993 | 0.976–1.019 | 467.2 / 464.7 |
| hello | 69.459 ± 0.378 | 69.389 ± 0.517 | 0.999 | 0.988 | 0.944–1.057 | 68.5 / 68.2 |
| long | 179.474 ± 0.255 | 176.430 ± 2.173 | 0.983 | 0.982 | 0.965–1.010 | 178.3 / 175.2 |
| gx | 200.362 ± 1.306 | 196.696 ± 1.691 | 0.982 | 0.982 | 0.963–1.009 | 199.1 / 195.6 |
| arXiv:2611.14493 | 951.739 ± 3.528 | 940.344 ± 2.977 | 0.988 | 0.989 | 0.985–0.996 | 950.4 / 937.9 |
| arXiv:2401.02010 | 367.353 ± 2.395 | 359.439 ± 2.684 | 0.978 | 0.977 | 0.971–0.992 | 366.4 / 358.4 |

Primary paired ratios in repetition order:

* startup: `1.0030, 0.8904, 1.0018, 0.8541, 1.0255, 0.9817, 0.9822`
* `\csname`: `0.8870, 0.8824, 0.8693, 0.9007, 0.8684, 0.7505, 0.8921`
* `\ifx`: `0.9925, 0.9953, 0.9892, 0.9934, 1.0193, 0.9886, 0.9759`
* hello: `0.9882, 0.9444, 0.9969, 0.9651, 0.9688, 1.0568, 1.0237`
* long: `0.9795, 0.9676, 0.9652, 0.9819, 1.0042, 1.0098, 0.9947`
* gx: `0.9836, 0.9936, 1.0089, 0.9627, 0.9818, 0.9766, 0.9673`
* 14493: `0.9958, 0.9891, 0.9849, 0.9892, 0.9903, 0.9923, 0.9860`
* 02010: `0.9751, 0.9709, 0.9922, 0.9767, 0.9770, 0.9878, 0.9810`

### Replication (2026-11-15T06:52:20–06:53:09Z)

| Workload | baseline median ± MAD ms | candidate median ± MAD ms | ratio of medians | paired median | paired min–max |
|---|---:|---:|---:|---:|---:|
| `\csname` | 508.390 ± 1.881 | 448.301 ± 0.536 | **0.882** | **0.883** | 0.876–0.890 |
| `\ifx` | 462.764 ± 0.416 | 461.271 ± 2.838 | 0.997 | 0.997 | 0.984–1.018 |
| long | 175.524 ± 0.737 | 174.908 ± 0.977 | 0.996 | 0.994 | 0.972–1.013 |
| gx | 199.134 ± 0.519 | 194.580 ± 0.904 | 0.977 | 0.985 | 0.962–0.993 |
| 14493 | 947.898 ± 1.447 | 936.181 ± 5.092 | 0.988 | 0.989 | 0.982–1.028 |
| 02010 | 363.084 ± 1.762 | 359.407 ± 0.721 | 0.990 | 0.990 | 0.957–0.995 |

The predeclared keep rule is met: `\csname` primary paired median 0.882
(≤0.995) and ratio-of-medians 0.878 (≤0.998), replication 0.883 (≤0.998);
both real rows are ≤1.010 in both runs; other controls are not consistently
degraded (paired medians 0.982–0.997).  One `\csname` primary pair is a low
0.7505 outlier and startup has a 1.0255 pair; both are retained and the
medians are reported.  No sample was discarded.

## Correctness evidence (outside timed samples)

* **New differential trace** `crates/lrs-vm/tests/trace/03-expansion-csname-bytes.tex`
  with fresh pinned-pdfTeX oracle log, gated in `PASSING`.  It covers empty,
  single-byte, spaces, a high byte with letter catcode, long new/again names,
  unprotected macro expansion, nested `\csname` in `\edef` with
  missing-`\endcsname` recovery, protected macro inside an `\edef` csname,
  `\noexpand` operand bytes, active-character expansion, undefined active
  character, and a `\relax`-terminated malformed scan.
  `scripts/vm-diff.sh` is byte-identical to pdfTeX.
* Focused `vm-diff` re-runs: `03-expansion-csname`, `02-macros-byte-names`,
  `04-conditionals-ifincsname`, `08-etex-ifcsname`, `07-edef-protected`,
  `07-edef-expand`, `03-expansion-case-active` all pass.
* **Full suite**, once at the stable final source:
  `cargo test -j1 -p lrs-vm -p lrs-kpse` → **581 passed / 0 failed / 66
  ignored** across 24 test binaries; `trace_logs` (including the new fixture)
  and the 81.12 s `format_reload_equivalence` both pass.
* **Fresh verification** `verify_csname_assembly.py` → `PASS`:
  candidate PDFs byte-equal the retained baseline for hello, long, gx,
  14493 and 02010; real candidate PDFs also byte-equal their retained corpus
  candidates.  Strict public gate against fresh pinned pdfTeX / locked
  references: hello 1/1, long **55/55**, gx 1/1, 14493 **10/10**, 02010
  **27/27**; text, font inventory and decoded `ToUnicode`/CMaps equal.  The
  11-suffix auxiliary set `.aux .bbl .bcf .idx .ind .lof .lot .nav .out .snm
  .toc` is compared as a union of present/absent names and hashes: fixed
  cases equal pdfTeX and baseline (`.aux`, `.out` present where produced);
  real cases equal the supplied converged aux (`.aux .bbl .out` for 14493,
  `.aux` for 02010).  Status probe is byte-identical to pdfTeX with all 11
  `STATUS-` markers.
* Representative candidate PDFs (also in `evidence/artifacts/`):

| Case | SHA-256 | bytes | pages gated |
|---|---|---:|---:|
| hello | `cd288fdefde599330001d9030db2e4c2c283d48e8d60a8eff45adb86a362ceea` | 12,834 | 1/1 |
| long | `108994398ceca2ad574db8992b801b6a1daccc22e5eeb2ca0e12307f0f3484e6` | 154,022 | **55/55** |
| gx | `a8e6df63264f070014eb38a13810278f31b98decbef891802cd773f35234ff19` | 29,680 | 1/1 |
| 2611.14493 | `8efeabda046c5789a9939259eab56eb2694acf8e5c86cef379caaaf2c4205d7f` | 585,407 | 10/10 |
| 2401.02010 | `f929b9a3f7d1a75a9ad36977a8d9bcb733802f012825cc66fa5d2ce0a1113139` | 389,815 | 27/27 |

* Format/snapshot: the retained schema-33 format was never rebuilt; ordinary
  load-format timing rows are unchanged and `format_reload_equivalence`
  passes.  Checkpoint serialization was not benchmarked; the unchanged
  `is_in_csname` window and the absence of any new VM field are the relevant
  boundary facts, and the checkpoint unit tests are inside the 581.
* No engine/test/script/Cargo/vendor change beyond the source commit;
  `MANAGER-NOTES.md` and `PLAN.md` were not edited.  Corpus 106 + accepted
  14505 bug / 08149 NO VERDICT / font-6-only state is unchanged.

## Unexplained bins and limits

* **Real-document movement is small and not over-claimed.**  The measured
  csname site is 410,677 / 155,790 allocator events on 14493 / 02010, against
  6.45 M / 2.87 M whole-run allocation calls; the 0.98–0.99 wall ratios are
  consistent but their mechanism is not proven by allocation counts.  Code
  layout and general allocator pressure are plausible, not demonstrated.
* **Control direction.**  Startup, hello, `\ifx`, long and gx are neutral to
  slightly faster in point estimates.  Startup has one 1.0255 pair and hello
  one 1.0568 pair; their paired medians are 0.982 and 0.988.  There is no
  universal no-regression claim.
* **Capacity bytes are not wall share.**  The removed 47.0 MB of requested
  bytes on the synthetic is not divided by whole-run bytes to predict the
  ~12 % wall change; the paired measurement is the result.  Whole-routine
  deltas overlap for nested scans and are retained only as raw context.
* **Scope.**  Single machine, one pinned CPU, `powersave`, warm cache, one
  session, n=7 primary plus one n=7 key-row replication.  No cold-cache,
  thermal, absolute-performance, same-process/editor, checkpoint-latency or
  corpus-wide claim.  No full 108/reference campaign, no format rebuild.

## Independent review and evidence corrections

Sol HIGH GO for exact 343260f4; report
`/var/tmp/review-csname-343260f4/REVIEW.md`. Eight exact fixtures, seventeen
fresh oracle probes and six snapshot/checkpoint controls passed. No independent
compile, performance campaign or broad test rerun. Production is unchanged.

The headline now labels the actual paired medians (0.882426/0.882791), not
ratios of medians (0.878044/0.881805). All raw measurements remain unchanged.
Only BASELINE instrumentation observes byte_none; candidate push_byte receives
an already-unwrapped byte, so its zero is forced and is not a measurement.
Candidate byte equivalence rests on the pure-value source proof. Retained
instrumentation is historical evidence; future use must count the original
Option before unwrapping if this metric is needed.

Before reuse, the benchmark helper now aborts on nonzero exit, timeout or TeX
log errors for both warmups and timed samples, and summarize rejects invalid
samples defensively. A failed timed sample is retained in failure JSON. Unused
MAX_RETRIES was removed: no retry campaign is implemented. Synthetic guard
checks cover all three failures. Warmups were executed but their individual
records were not retained. All supplied retained samples were independently
confirmed valid, so no rerun or change to published timing arithmetic is needed.
