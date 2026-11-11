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
