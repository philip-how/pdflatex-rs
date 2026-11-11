# Long-document performance profile, 2026-11-11

Read-only profiling first, then one isolated source correction.  This report
starts from the benchmark in `docs/trial/PERFORMANCE-2026-11-11.md`; that
report and its raw data are unchanged.

## Revision and artifacts

| Item | Value |
|---|---|
| Base | `origin/tex-engine-trial` = `0e3faf3b3a2000431a4d68bbdc372aafe564c5ce` |
| Engine source | identical to reviewed `fe45ab10fb4062babb5ee5aa20a553b6f644455b`; `0e3faf3` adds docs only |
| Fix commit | `c00c99b4f0f0d3c78d216f010158fa0e9427a9fa` (`perf(vm): track clang instead of rescanning the paragraph`) |
| Format | retained schema 26 `/tmp/lrs-vm-latex-fmt.8znikW/ours/pdflatex.lfmt`, 11,325,003 B, sha256 `d50eb157b371b872805efac6e65e3b6f417dc1a21dd96837ba469ef96866de98` |
| Baseline binary | 3,047,840 B, sha256 `5c2ec5c62235ca39832d4349ece815bb3c70ee75f18f7c181add7dad3c19ecef` (rebuilt from `0e3faf3`; matches the retained benchmark binary exactly) |
| Candidate binary | 3,045,400 B, sha256 `cafe212405bfbee2e3b3eecaeac4caddba75fb0e23331e8474ad76d1a0578863` |
| Source delta | `git diff --stat 0e3faf3 c00c99b -- crates scripts`: 3 files, +17/−11; diff sha256 `75cdc6b51201019bb985f7160df1f2e69622d0e6fd81aa71abb591e2d9d3596f` |
| Toolchain | cargo/rustc 1.99.1; `cargo build --release -p lrs-vm -j 1`; opt-level 3, thin LTO, codegen-units 1, panic abort, strip |
| Machine | i5-1135G7, 6.6 GiB RAM, Ubuntu 25.10, kernel 6.17.0-41-generic; CPU 3 pinned; `powersave` governor; warm page cache; load1 0.24–0.65 |

The baseline binary reproduced the benchmark binary byte for byte
(`5c2ec5…`).  A separate profile-only build used the same release profile
plus `CARGO_PROFILE_RELEASE_DEBUG=1`, `CARGO_PROFILE_RELEASE_STRIP=false` and
`RUSTFLAGS=-C force-frame-pointers=yes`, in a different target directory.
The benchmark used only the uninstrumented release binary.

## Baseline reproduction and before/after

The benchmark harness (`bench.py`) on the exact committed 55-page fixture and
retained schema-26 format:

| Run | lrs median (MAD) | pdfTeX median (MAD) | ratio lrs/pdfTeX | lrs CPU | peak RSS lrs/pdfTeX | PDF bytes lrs/pdfTeX |
|---|---:|---:|---:|---:|---:|---:|
| baseline, n=7 | 860.198 (19.105) ms | 127.467 (0.562) ms | **6.748** (paired 6.693) | 859.6 ms | 46,592 / 27,492 kB | 204,613 / 154,372 |
| candidate run 1, n=7 | 204.616 (1.584) ms | 127.541 (0.146) ms | **1.604** (paired 1.598) | 204.0 ms | 46,700 / 27,448 kB | 204,613 / 154,372 |
| candidate run 2, n=7 | 203.721 (0.515) ms | 127.793 (0.450) ms | **1.594** (paired 1.587) | 203.2 ms | 46,616 / 27,492 kB | 204,613 / 154,372 |
| candidate rerun of `repro.sh`, n=7 | 203.840 (0.412) ms | 127.671 (0.267) ms | **1.597** (paired 1.597) | — | 46,580 / 27,496 kB | 204,613 / 154,372 |

The fix removes **655.6 ms of 860.2 ms (76.2 %)** from the long-document
wall time: **4.20× faster than the same-source baseline**, and the gap to
pdfTeX falls from 6.75× to 1.60×.  PDF size, RSS and output content are
unchanged.  Raw data: `raw/baseline-long.json`,
`raw/candidate-all.json`, `raw/candidate-long-run2.json`,
`raw/candidate-long-repro.json` and the matching `*-samples.csv` files.  The
last row is a clean `repro.sh` run: it rebuilt the candidate binary with the
same engine source as `c00c99b` (then-current HEAD was the docs-only
`1d81b47`) to the same sha256 (`cafe…`) and reproduced the ratio
independently.

Controls from the same candidate release (the original report measured the
same baseline binary hash) show no broad regression:

| Workload | original benchmark lrs | candidate lrs | pdfTeX (candidate run) | candidate ratio |
|---|---:|---:|---:|---:|
| startup + format load | 45.41 ms | 44.90 ms | 40.51 ms | 1.108 |
| macro `\csname` (1M) | 536.56 ms | 526.06 ms | 325.22 ms | 1.618 |
| macro `\ifx` (1M) | 481.28 ms | 478.01 ms | 320.07 ms | 1.493 |
| hello article (1 page) | 67.54 ms | 67.53 ms | 58.82 ms | 1.148 |
| long article (55 pages) | 853.73 ms (run 1) | 203.72–204.62 ms | 127.54–127.79 ms | 1.594–1.604 |
| xcolor+graphicx+hyperref | 210.72 ms | 209.93 ms | 150.28 ms | 1.397 |

Short controls are medians of 9–15 paired fresh processes (hello 10,
macros 9 each, startup 15, package case 9); the long case is 7 alternating
pairs per run, replicated twice.  No cache was dropped; this remains a
warm-cache comparison.

## Profiling method

`perf record` is not permitted on this host: `kernel.perf_event_paranoid=4`
and the user has no `CAP_PERFMON`/`CAP_SYS_PTRACE`; valgrind/callgrind is not
installed.  No kernel or security setting was changed.  Instead:

1. `tools/lrsprof.c` is an `LD_PRELOAD` SIGPROF sampler (500 µs
   `ITIMER_PROF`) that records the interrupted RIP and walks the forced
   frame-pointer chain.  Executable frames are recorded as PIE offsets;
   shared-library frames as `lib:SYMBOL+OFFSET`.
2. `tools/symbolize.py` resolves the offsets with `addr2line -f -C` and
   aggregates leaf and inclusive functions.
3. Exact scan call/visit counts came from temporary counters in
   `fix_language_if_needed`, enabled only by `LRS_LANG_STATS=1`; they were
   removed before the code commit (`raw/langstats.txt`).

The sampler's overhead and extra debuginfo are why profile percentages are
used only for ranking, never as benchmark numbers.
`docs/trial/profiling-2026-11-11/repro.sh` documents the full
build/run/symbolize sequence.

## Profile result: baseline

Long document, 2,680 samples (three runs; `profile-leaves.txt`):

| Frame / phase | Share | Meaning |
|---|---:|---|
| `Vm::fix_language_if_needed` inclusive | 74.4% | called from `Vm::main_loop` |
| `Option<NodeSlot>::as_ref` leaf (+ `NodeArena::get`/`link` leaf 7.6%) | 54.4% | the list scan inside `fix_language_if_needed` |
| `Vm::main_loop` inclusive | 75.9% | character-run loop |
| `Vm::vlist_out` inclusive | 6.8% | page/list output |
| `Vm::leader_ship` / `ship_out_box` / `ship_out_inner` | 8.3 / 7.8 / 7.5% | shipout and PDF emission |
| `Vm::hlist_out` inclusive | 6.6% | box traversal |
| `Vm::pdf_font_for` inclusive | 5.5% | PDF font resources |
| `miniz_oxide` compression leaf | ~0.4–0.6% | page-stream Flate |

Exact counter run (`raw/langstats.txt`):

```
LANGSTATS calls=23030 visits=128860307
```

`fix_language_if_needed` is called 23,030 times (once per source word/run).
The generated long article has no blank lines between its 380 paragraphs, so
its 25 `\section` commands create only 25 large paragraphs (~1,500 words
each).  Each call rescanned the current horizontal list from
`cur_list.head` to the tail looking for the last language whatsit.  The 23,030
calls performed **128.9 million node visits**; the average list length at a
call was ~5,586 nodes, so total work grew quadratically with paragraph
length.  Sampling put 54.4% of all leaf samples in `Option<NodeSlot>::as_ref`
alone (about 0.47 s) and 74.4% inclusively in the scan function, consistent
with the exact visit count.

Source: `crates/lrs-vm/src/paragraph.rs::fix_language_if_needed`.  The
reference algorithm (`pdftex.web` §1054 and the `\setlanguage`
implementation) keeps `clang` as the `aux.hh.rh` field of the current
semantic-nest level and compares the requested language with it; it never
rescans the list.  The port had reconstructed `clang` by scanning because
`SemanticNest` had no `clang` field.

## Correction

`c00c99b` adds `SemanticNest::clang` and keeps it exactly where pdfTeX keeps
`aux.hh.rh`:

* `new_graf` and `resume_after_display` initialize it from the normalized
  `\language` value, alongside `prev_graf`'s low language bits;
* `\setlanguage` updates it with its normalized argument (the same value it
  writes into the appended whatsit, including `<=0`/`>255` → 0);
* `fix_language` compares against it and updates it only when it actually
  appends a language whatsit;
* `push_nest` inherits the enclosing value because `pdftex.web` §217 changes
  `head`/`tail` but not `aux`; `pop_nest` restores the saved level's value.

The removed work is the full-list scan and its `NodeArena::get`/`link` calls
on every character run.  The same language whatsits are appended in the same
order with the same hyphen minima, so diagnostics, line breaking, node
ownership and PDF output are unchanged.

The field is `#[serde(skip)]`.  Format loading already discards
`cur_list`/`nest` in `scrub_loaded_state`, so runtime `clang` is not format
state; the serialized `SemanticNest` layout and schema-26 bytes are
unchanged, and the retained 11.3 MB format still loads.  No format rebuild,
new schema or source-ownership change was needed.

## Correctness and output parity

* The retained schema-26 format loads; all positive runs exit 0 with zero
  `!` log lines.
* Full test suite: `cargo -j1 test -p lrs-vm -p lrs-kpse` green —
  **179/179 PDF tests**, 139 snapshot tests, and **308 gated trace tests**
  pass (the runner prints 308/309 because it also counts the non-gated
  `12-paragraphs-latex-format.tex`; there is no gated failure).
  `format_reload_equivalence` passes.  Log: `raw/test-full-summary.txt`.
* `verify.py` on the candidate: hello/long/gx page count, MediaBox, extracted
  text, fonts, ToUnicode CMaps, normalized decompressed streams and 144 dpi
  rasters all pass; the gx two-pass `.aux`/`.out` and final PDF are equal.
  `raw/verification-candidate.json`.
* `scripts/pdf-verify.py` independently checks **all 55 long-document
  pages** (MediaBox, normalized streams, 144 dpi rasters): candidate vs
  pdfTeX passes, and candidate vs the baseline lrs PDF also passes.
  `raw/pdf-verify-long-candidate-vs-pdftex.txt`,
  `raw/pdf-verify-long-candidate-vs-baseline.txt`.
* The 55-page PDF remains 204,613 B, exactly the baseline size; full Type 1
  embedding/subsetting policy was not touched.  `long.aux` is byte-identical
  to both pdfTeX and the baseline lrs run (`raw/long-aux-compare.txt`).
  Whole-file PDF bytes legitimately differ (object order/IDs/dates), as in
  the original benchmark policy.

## Remaining profile after the fix

A repeat profile of the candidate long run (615 samples,
`profile-leaves-after.txt`) has no comparable hotspot: leaf time is spread
across allocator work (external/libc frames, `malloc` 5.7%, `__libc_free`
3.7%), `NodeArena` access 3.7%, `get_next` 3.3%, node cloning 2.8%,
line-break inner loop 1.6%, PDF content number formatting 1.8%, and
miniz deflate ~1.6%.  The remaining 1.6× gap is distributed over macro
expansion, line breaking, box/page traversal and PDF emission; there is no
single demonstrated small correction to claim here.  No further optimisation
was attempted.

Open questions for later work (not claimed as fixes): allocation/free
traffic in scanner/expand and node list copying, `pdf_font_for`/shipout font
resource lookup (22% inclusive in this short profile, but sampling there is
too short and stack-unwinding-biased to rank confidently), and box/page
traversal.  The size-scaling hypothesis from the baseline is resolved: the
long-document gap was dominated by the quadratic language scan, not by
hyphenation, font work or PDF emission.

## Reproduction

From the repository root, with the pinned TinyTeX and the retained format:

```
docs/trial/profiling-2026-11-11/repro.sh
```

The script builds an isolated uninstrumented release binary and a profile
binary, runs the committed `bench.py long` harness, samples three fresh
processes and symbolizes the stacks.  Override `LRS_FMT` or
`LRS_PROFILE_SCRATCH` to use another format or scratch directory.

# Current-main integration, 2026-11-11

This section is additive.  The baseline and profile sections above are
preserved as measured on the schema-26 candidate; this integration was
measured on the current schema-27 main with the retained format.

## Revision and binaries

| Item | Value |
|---|---|
| Main base | `origin/tex-engine-trial` = `1cf2921752638bf1b5a4d911fa5b7beca0798f3e` (docs-only advance after `efc7b33`) |
| Profile source | `7b445e85a153a4d3f2fe2d84e8d200e96a201931` |
| Merge | `5f75ccd9f00a1ea76a14104ce9f637e66f384bff` (main + profile branch, no conflicts) |
| Code/tests | `8c0843afe1a5cc2c09b187996868feb00e1f371b` |
| Format-comment follow-up | `b2d479c24cfc53d554c7c6eaa5dfedfa8b5f0486` (code identical to `8c0843a`) |
| Source delta vs main | 4 files, +121/−12; `crates/lrs-vm/src/{mathmode,nodes,paragraph,snapshot}.rs`; diff sha256 `016fbb17207e164ece2621a2741475b3f909fdab3cff8410ad9b66587c226b08` |
| Baseline binary | 3,819,224 B, sha256 `f931433ead6c6dc300f1582cf934be112c10b3bccd95f0e18e3278d78b9578ac` (built from `1cf2921`) |
| Candidate binary | 3,817,360 B, sha256 `52d2d4dedbfbd7b08494435a60a001d8194df63ff75acf5812c7c9b75019d3c4` (built from `b2d479c`) |
| Retained format | schema 27 `/tmp/lrs-vm-latex-fmt.9BYfst/ours/pdflatex.lfmt`, 11,325,003 B, sha256 `0ed47e3515ce53ae777051a7ae01743cbf3f2465d586921ff0efc99804a56d4f` |
| Toolchain | cargo/rustc 1.99.1; `cargo build --release -p lrs-vm -j 1`; opt-level 3, thin LTO, codegen-units 1, panic abort, strip |
| Machine | i5-1135G7, 6.6 GiB RAM, Ubuntu 25.10, kernel 6.17.0-41-generic; CPU 3 pinned, `powersave`, warm page cache; no competing builds; load1 0.5–1.3 |

The candidate is an explicit feature branch.  Nothing here was merged into
`tex-engine-trial` or any other branch.

## Benchmark

Harness unchanged (`docs/trial/benchmark-2026-11-11/bench.py`): alternating
paired fresh processes on CPU 3, warm cache, n=7 for the 55-page case,
n=9–15 for controls.  Candidate was replicated twice after the final binary
was built.  Timings are medians (MAD).

| Case | current-main baseline | candidate run 1 | candidate run 2 | pdfTeX (candidate runs) | candidate ratio |
|---|---:|---:|---:|---:|---:|
| startup + format load | 45.329 (0.192) | 45.507 (0.249) | 45.731 (0.298) | 40.638 / 40.847 | 1.12 |
| macro `\csname` (1M) | 525.331 (6.800) | 531.896 (6.115) | 525.738 (2.298) | 324.477 / 325.381 | 1.62–1.64 |
| macro `\ifx` (1M) | 488.316 (14.811) | 469.861 (2.618) | 469.185 (1.320) | 319.137 / 320.512 | 1.46–1.47 |
| hello article (1 page) | 68.685 (0.429) | 68.683 (0.386) | 68.497 (0.274) | 58.863 / 58.893 | 1.16–1.17 |
| long article (55 pages) | **859.105** (7.373) | **205.454** (1.045) | **205.840** (0.352) | 127.292 / 127.917 | **1.614 / 1.609** |
| xcolor+graphicx+hyperref | 210.605 (1.252) | 214.286 (0.807) | 212.944 (0.459) | 150.961 / 151.012 | 1.410–1.419 |

Long case against the same-run pdfTeX: paired ratios 1.615 and 1.611.
A matched baseline long rerun (`852.723 (4.070)` ms, n=7, same session)
gives 852.723 → 205.454/205.840, a **4.15×/4.14×** speedup.  Against the
original baseline run the speedup is **4.18×**; the removed time is
653.7 ms of 859.1 ms (**76.1 %**).  Candidate RSS remains 46,924–46,968 kB
vs 27,492–27,516 kB for pdfTeX; the 55-page PDF is exactly 204,613 B,
unchanged from the current-main baseline.

Controls show no systematic regression.  `gx` is the only case with visible
movement: the two candidate runs are 1.7 %/1.1 % above the first baseline
run, but a matched baseline rerun measured 212.536 ms, so the candidate
delta is 0.2–0.8 %, inside the same binary's run spread.  No control
changed output, log errors or page count.  Raw data:
`current-integration/raw-{baseline,final3,final4}*.json`,
`samples-*.csv`, and the matched `raw-baseline4-long-1cf2921.json`.

## Source-lifecycle verification

The cache was checked against the canonical source
`/home/philip/.t3/worktrees/latex-rs/t3-43e156a8/.spec/pdftex.web` rather
than accepted from the profile commit:

| Source point | `pdftex.web` | This branch |
|---|---|---|
| `clang` is `aux.hh.rh` in hmode | 4932–4934, 4983 | `SemanticNest::clang` |
| `new_graf` initializes `clang:=cur_lang` | 29930–29938 | `paragraph.rs::new_graf` (normalized `\language`, same `prev_graf` low bits) |
| `resume_after_display` initializes `clang:=cur_lang` | 31412–31420 | `mathmode.rs::resume_after_display` |
| `fix_language` compares/appends then updates `clang` | 36240–36252 | `paragraph.rs::fix_language_if_needed` |
| `\setlanguage` appends a whatsit and updates `clang` | 36255–36263 | `paragraph.rs::set_language` (same `<=0`/`>255` → 0) |
| `push_nest` saves the record and leaves `aux` alone | 5027–5038 (§217) | `nodes.rs::push_nest` copies `clang` into the new level |
| `pop_nest` restores the whole record | 5043–5045 | `nodes.rs::pop_nest` restores the saved level |

This covers unrestricted paragraphs, restricted `\hbox`/`\vbox` levels
(`fix_language` is skipped when `mode <= 0`, matching the source's
`mode>0`; `\setlanguage` still updates that level and `pop_nest` restores
the enclosing one), math/display (`fix_language` is not entered; display
resume reinitializes), and paragraph end/line break (`pop_nest` restores
the enclosing level).  Copying/unboxing in `nodes.rs::unpackage` splices
nodes without touching `clang`, as in the source; a focused regression test
now records that a copied language whatsit is not `clang` and does not
suppress the next `fix_language` append.  Tracing and hyphenation see the
same language whatsits in the same order; the language trace gates and the
full 55-page output are unchanged.

## Snapshot and format boundary

`SemanticNest::clang` is `#[serde(skip)]`.  Normal schema-27 format loading
goes through `dump.rs::load_format` → `FormatState::restore` →
`scrub_loaded_state`, which discards `nest` and resets `cur_list`; the
retained 11.3 MB schema-27 format loads unchanged (the startup control ran
15 times, exit 0, zero `!` lines; baseline and candidate use the same
format).  No schema bump was needed and the format bytes are unchanged.

Structural snapshots (`FormatState::capture`/`restore`, used by the format
tests) keep `cur_list`/`nest`, so `restore` now reconstructs `clang` from
`prev_graf`'s low language bits and the last language whatsit in each
level's list, exactly the inference the pre-cache implementation made.
A unit test round-trips a current and a saved level.  Explicit boundary:
if a structural snapshot is taken *after* a box copy/unbox has introduced
a language whatsit, reconstruction uses the last whatsit (pre-cache
inference) rather than the live source-exact cached value; that path is
only the in-process snapshot representation, never the ordinary format
load path.  This is documented on the field and in `recover_clang`.

## Correctness and test results

Code head `b2d479c`; the later report/evidence commit `d156331` is docs-only
and was also rerun green (387 passed, 0 failed).

* `cargo test -j1 -p lrs-vm -p lrs-kpse`: **387 passed, 0 failed, 10
  ignored** — including **206/206 PDF tests**, 145 unit tests, and both
  trace tests.  The trace runner reports **308/309 passing**; 308 are the
  committed gated tests and all 308 pass.  `format_reload_equivalence`
  (every gated trace under INITEX vs loaded format) passes.  Log:
  `current-integration/full-tests-b2d479c.log`.
* New focused unit tests: copied/unboxed language whatsits do not mutate
  cached `clang`; `clang` is recovered across a structural snapshot.
* Retained-format gates run explicitly and pass: glyph map 5617 entries
  (5404 numeric, 213 raw, 0 undefined; 953 tfm keys), real graphicx
  article, and real graphicx PDF-page import article.
  `current-integration/real-*.log`.
* PDF parity at the final candidate binary: all 55 pages match pinned
  pdfTeX on page count, MediaBox, decompressed streams, 144 dpi rasters,
  text, fonts and ToUnicode/CMaps; the same PDF matches the current-main
  baseline.  `hello` and `gx` pass the same gates, and the gx two-pass
  `.aux`/`.out`/PDF comparison is equal.  `long.aux` is byte-identical to
  both pdfTeX and the baseline.  Logs:
  `current-integration/verification-final3.json`,
  `pdf-verify-long-vs-{pdftex,baseline}.txt`.
* All benchmark runs: exit 0, zero `!` lines; macro controls report
  1,000,000 iterations in both engines.

## Residual notes

* The only source-level cost introduced is the four-byte nest-record
  growth (`SemanticNest` 52 → 56 B) from `clang`; no unrelated
  optimisation was added.
* The remaining gap is still 1.61× pdfTeX.  No further profiling campaign
  or optimisation is claimed here; the original distributed profile
  remains the relevant follow-up.
* Raw files and the reproduction script are under
  `docs/trial/profiling-2026-11-11/current-integration/`.
