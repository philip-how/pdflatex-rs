# PDF font-resolution hot path: avoid redundant `FontInfo` clones

Bounded implementation report for the 2026-11-14 baseline's first ranked
action.  One narrow source change, one current-engine measurement, no second
optimisation, no merge, no full-108 rerun, no format/schema/gate/fixture
change.

## Result

The hypothesis was confirmed by non-timed counters, then fixed.  The repeated
physical-glyph path called `pdf_font_for` once per glyph; **99.998 %** (55-page
fixture) and **99.94 %** (2611.14493) of those calls found an already-registered
resource, but every call still deep-cloned the complete `FontInfo` twice (once
for the map/face call, once for the discarded `use_font` argument).  The
candidate looks up the existing `(canonical, object)` resource first and builds
the owned snapshot only when the call actually creates the resource.

Measured on one pinned CPU, paired fresh processes, baseline and candidate
release binaries, same format/flags/environment, warm cache, discarded warmups:

| Workload | n | baseline median ± MAD ms | candidate median ± MAD ms | ratio of medians | paired ratio |
|---|---:|---:|---:|---:|---:|
| startup + format load | 9 | 48.143 ± 0.346 | 47.924 ± 0.214 | 0.996 | 0.999 |
| macro `\csname` ×10⁶ | 9 | 541.635 ± 1.768 | 544.499 ± 1.778 | 1.005 | 1.004 |
| macro `\ifx` ×10⁶ | 9 | 483.523 ± 2.791 | 504.005 ± 12.698 | **1.042** | **1.025** |
| hello, 1 page | 9 | 70.835 ± 0.329 | 70.550 ± 0.337 | 0.996 | 0.995 |
| **long, 55 pages** | 9 | 215.175 ± 0.429 | **178.301 ± 0.360** | **0.829** | **0.829** |
| xcolor+graphicx+hyperref, 1 page | 9 | 215.533 ± 0.293 | 215.378 ± 0.958 | 0.999 | 1.002 |
| arXiv:2611.14493, 10 pages, warm aux | 7 | 1042.670 ± 2.851 | 1029.323 ± 3.439 | 0.987 | 0.989 |
| arXiv:2401.02010, 27 pages, warm aux | 7 | 410.885 ± 1.233 | 389.280 ± 1.382 | 0.947 | 0.947 |

The long case is **36.9 ms / 17.1 % faster**, confirming the clone traffic is
materially on the end-to-end path.  The two real cases improve 1.3 % and 5.3 %.
Startup, hello and the image package case are neutral.  The `\ifx` control is
2.5–4.2 % *slower* in both the primary and replication runs even though that
path emits no PDF and never calls `pdf_font_for`; this is reported as measured
code-layout/frequency drift, not attributed to the change, and no
no-regression claim is made for it.  A replication of the key rows (load1
0.85–1.40, one long outlier) kept long at 0.827 paired and 2611.14493 at 0.976
paired; all raw samples are retained.

## Root and counter evidence (non-timed, instrumented binary)

Counters were compiled into a separate release target with a counting global
allocator, run once each on the fixed long fixture and on the converged-aux
2611.14493 input, and removed before the candidate source commit.  This binary
was never used for a timed number.  `FontInfo` logical size is the struct plus
its three strings, four metric vectors, 256 `CharInfo` words, lig/kern and
exten vectors; clone allocs/bytes are the allocator calls made inside the two
clone expressions in `pdf_font_for`.

| Case | `pdf_font_for` calls | resource hits / misses | face hits / misses | `FontInfo` clone calls | clone logical bytes | clone allocs | clone alloc bytes |
|---|---:|---:|---:|---:|---:|---:|---:|
| long (55 p) | 135,498 | 135,496 / 2 | 135,496 / 2 | 270,996 | 689,964,980 | 2,709,960 | 614,086,100 |
| arXiv:2611.14493 | 37,158 | 37,136 / 22 | 37,135 / 23 | 74,316 | 186,723,894 | 738,776 | 165,915,414 |

Allocator totals in the same runs: long 4,257,759 allocations / 825,095,584 B
(so the clones were **63.6 % of allocation calls and 74.4 % of allocated
bytes**); 2611.14493 12,698,615 allocations / 1,054,478,006 B (5.8 % of calls,
15.7 % of bytes).  Cold path = the 2 and 22 resource creations; hot path =
every other call.  The allocation counts, not the profile leaf, are the
attribution evidence: `FontInfo::clone` leaf time alone understates the
allocator/free/memcpy traffic.

## Change

Source head `52144a2` (base `c673362`; engine bytes otherwise equal to reviewed
`f1bad16` / tested `40c362d`):

* `crates/lrs-vm/src/pdf/mod.rs`: `PdfDocument::font_resource(tfm_name)` returns
  the existing `(canonical, object)` pair; `canonical_font` delegates to it.
* `crates/lrs-vm/src/pdf/shipout.rs`: `pdf_font_for` resolves the existing
  resource before cloning.  The per-call `pdf_font_cache.face` map lookup and
  `flush_pdf_font_warnings` still run in the same order, so a sharing size's
  first use still performs its own `fmlookup` and any warning/failure still
  appears at the same glyph.  On a miss the code builds one owned snapshot and
  calls `use_font` exactly as before (resource object allocation order, face
  sharing, canonical number and font-index insertion unchanged).  On a hit only
  `mark_char`, the used/base flags, the expanded-font ratio and the returned
  size/object/Tm-a remain.

No new cache was added: the lookup walks the same `PdfDocument::fonts` table the
previous `canonical_font` walk used, and persistent resource creation still
stores the owned snapshot.  `CharInfoStore::clone` and all font/model/layout/
schema/expansion/protrusion/TFM/writer behaviour are untouched.

## Correctness evidence (outside timed samples)

* Full suite once at source head `52144a2`:
  `cargo test -j1 -p lrs-vm -p lrs-kpse`, **554 passed / 0 failed / 25 ignored**
  (24 suites), log SHA-256 `e0138e35e986373569d01dd7e4cc496073442a1290ac807eb9d62299ac7ef0cb`.
* Focused owning gates, all green: expanded-only base + late/conflict
  attributes and package CMaps, shared encoding object, object-stream font
  numbers, multisize/shared canonical resource, runtime map block/delete/pin
  and missing-entry failure timing; all VF packet/nested/local-font tests;
  letterspacing suite (7/7); the genuine-format primitive/map test with
  `LRS_REAL_FORMAT` (ignored by default) passed.
* Untimed live verification, script `verify_candidate.py`, **PASS**:
  - hello/long/gx: candidate PDFs are byte-identical to the baseline-candidate
    PDFs; fresh pinned-pdfTeX runs pass `scripts/pdf-verify.py` (long **55/55
    pages**), text/font inventory/ToUnicode equal, aux/out/toc byte-equal.
  - 2611.14493 and 2401.02010: candidate PDFs byte-identical to the untimed
    baseline run **and** to the retained candidate (`8efeabda…`, `f929b9a3…`);
    strict gate against the locked pdfTeX reference passes on 10/10 and 27/27
    pages; text/fonts/CMaps equal; post-pass aux unchanged.
  - Genuine-format status probe: the 11 `STATUS-` fields match pinned pdfTeX.
* Fixed timed-output hashes: long `108994398ceca2…` (154,022 B), hello
  `cd288fdefde5…`, gx `a8e6df63264f…`, 2611.14493 `8efeabda046c…`,
  2401.02010 `f929b9a3f7d1…` — identical in every baseline/candidate sample.
* No new regression test was added: the change is a semantic no-op refactor of
  when the owned snapshot is built, and each owning behaviour already has a
  gate.  No fixture/gate/normalizer/format/package source was changed.

## Artifacts, build and method

| Item | Value |
|---|---|
| Base / branch | `c673362` / `t3/perf-font-for-hotpath-2026-11-14` |
| Source head (code + suite) | `52144a2` |
| Baseline release | `…/perf-baseline-2026-11-14-target/release/lrs-vm`, 4,107,784 B, `8a47496b5b0885914018938ebdfba87caa69e505e5157e49318a1074401dff0c` |
| Candidate release | `…/perf-fontfor-candidate-2026-11-14-target/release/lrs-vm`, 4,108,376 B, `7f6cae264539df31bd216caf5f1e1e7605267baf71866805fd44595a8792aad8` |
| Instrumented counter release (not timed) | `…/perf-fontfor-counters-2026-11-14-target/release/lrs-vm` |
| Format | `…/etex-middle-delimiters-2026-11-13/pdflatex.lfmt`, 11,326,570 B, `a527f09a4bfdee2c0bcd1457912932d1ccbda9d9ec64d3481dd37c91fa78eaea` |
| Build | `CARGO_TARGET_DIR=<own new target> TMPDIR=/var/tmp SOURCE_DATE_EPOCH=946684800 cargo build --release -p lrs-vm -j 1`; build time excluded from samples |
| Method | every sample a fresh process in a fresh directory, both engines pinned to CPU 3, warm page cache, identical flags/format/inputs and same converged pass-3 aux for both real engines; 2 warmups discarded; order alternates each repetition; wall from spawn to `wait4`, CPU/RSS from child `rusage`; 0 discarded samples in either run |
| Environment | `SOURCE_DATE_EPOCH=946684800`, `FORCE_SOURCE_DATE=1`, `TZ=UTC`, `LC_ALL=C`, `LANG=C`, `TMPDIR=/var/tmp`; no shell escape, no cache drop, no machine tuning |
| Machine | i5-1135G7, 8 logical CPUs, 6.6 GiB RAM, Ubuntu 25.10; `powersave`; load1 0.47–0.83 primary and 0.74–1.40 replication; no competing engine/build in any snapshot |
| Storage | `/tmp` tmpfs was 100 % full during the session, so every build/test/subprocess used `TMPDIR=/var/tmp`; root free 8.4–11.4 GB; manager disk maintenance started 02:37Z after all timed samples (last timed sample 02:34:47Z). The untimed full suite finished during that maintenance (02:39Z) with exit 0 and no ENOSPC. No retained evidence/target was removed by this task. |

## Reproduction

`commands.sh` in this directory rebuilds the candidate into its own isolated
target and reruns the paired benchmark, counters were produced by the temporary
instrumentation described above (removed), and the correctness script is
`verify_candidate.py`.  Raw data is outside git under
`/home/philip/.cache/latex-rs-perf-fontfor-2026-11-14/`:

* `bench/raw/raw-paired.json`, `samples-paired.csv` – primary every-sample
  wall/CPU/RSS/pages/PDF/aux/exit/load records and metadata;
  `raw-paired-repl.json`, `samples-paired-repl.csv` – the key-row replication;
* `verification/verification-candidate.json` – byte/gate/font/CMap/aux/status
  results for all five PDF cases;
* `runs/*-instrumented/stderr2.txt` – raw `PERFCOUNTER` and per-first-use-font
  lines for the non-timed counter runs;
* `logs/` – build, benchmark, replication, verification and full-suite logs;
* `raw-sha256.txt` – self-excluding manifest over 1,905 files, SHA-256
  `f40633d2d59cb6525a087ff8d688fc05e11042b121e012ece0ce2f91b270f5fe`
  (verify with `cd <cache> && sha256sum -c raw-sha256.txt`).

## Limits

* One machine, one pinned CPU, `powersave`, one session, warm cache; n=9 for
  the fixed workloads and n=7 for the real cases.  No thermal/interactive/
  absolute-performance claim.
* The paired table is baseline-vs-candidate only.  The pinned-pdfTeX numbers
  remain those of `PERFORMANCE-BASELINE-2026-11-14.md`; this report does not
  re-derive the pdfTeX ratio, and it does not rerun the 108-case corpus.
* 2611.14493's gain is small (13.3 ms, 1.3 %) and its replication occurred
  during elevated external load, so its paired 0.976 is retained but the
  cleaner primary 0.989 is the reported value with the noise disclosed.
* The `\ifx` control's 2.5–4.2 % slowdown is unexplained; the fixture produces
  no PDF and cannot execute the changed function.  It is not claimed as a
  regression or as noise without qualification; it bounds any general
  "everything got faster" statement.
* No merge, no PR, no main/sibling push, no format rebuild, no new waiver, no
  second optimisation.

## Independent review and manager integration

Focused HIGH review GO at exact `34e450f`; report
`/var/tmp/review-fontfor-34e450f/REVIEW.md`. Thirty focused tests and nine
fresh controls passed. Supplied hashes/statistics were verified; independent
retained auxiliary union checks closed the evidence gap for these actual runs.
The unexplained ifx-control slowdown remains disclosed; no universal speedup
or no-regression claim is made.

The manager merged the exact reviewed engine tree and hardened the report-local
verifier's expected/observed auxiliary key-set checks, candidate/oracle equality,
and eleven-suffix collection. This fixes a possible false pass for missing
expected output files in future runs. Existing raw artifacts were preserved;
no engine/gate change or repeated full suite accompanied helper hardening.
