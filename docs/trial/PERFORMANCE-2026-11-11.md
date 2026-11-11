# Performance benchmark, 2026-11-11: lrs-vm vs pdfTeX 1.40.29

Read-only benchmark of the current merged trial engine.  No engine/source
changes, no optimisation, no PR.  All measurements are warm-filesystem-cache
fresh-process samples on one machine.

## Benchmarked revision and tools

| Item | Value |
|---|---|
| Feature ref | `t3/benchmark-latex-rs-pdftex` |
| Benchmarked source | `6b8a1c3297b1984f66d676e9c5e908e6873f311b` |
| Engine source | identical to reviewed `fe45ab10fb4062babb5ee5aa20a553b6f644455b` (`git diff fe45ab1 HEAD -- crates scripts` empty); HEAD adds docs only |
| Format schema | 26 (`lrs-vm` `dump.rs` `VERSION = 26`) |
| lrs binary | `target/release/lrs-vm`, 3,047,840 B, sha256 `5c2ec5c62235ca39832d4349ece815bb3c70ee75f18f7c181add7dad3c19ecef` |
| lrs format | retained `/tmp/lrs-vm-latex-fmt.8znikW/ours/pdflatex.lfmt`, 11,325,003 B, schema26, sha256 `d50eb157b371b872805efac6e65e3b6f417dc1a21dd96837ba469ef96866de98` |
| pdfTeX | TinyTeX `pdfTeX 3.141592653-2.6-1.40.29 (TeX Live 2026)`, 2,405,736 B, sha256 `1c5ff71156ee990c3a18402cf06d3671ecf748bd84fb3983dbd5d62b600bc40b` |
| pdfTeX format | installed `texmf-var/web2c/pdftex/pdflatex.fmt`, 2,314,253 B, sha256 `4fb197f633d4b0924776913d11f87e29db1713d37e97b28e764d1e7c01260946` |
| Toolchain/build | cargo/rustc 1.99.1; `cargo build --release -p lrs-vm -j 1`; opt-level 3, thin LTO, codegen-units 1, panic abort, strip; build 42.05 s (excluded from timings) |
| Machine | Intel i5-1135G7 (4 cores/8 threads), 6.6 GiB RAM, Ubuntu 25.10, kernel 6.17.0-41-generic, 8 logical CPUs |
| Affinity / governor | both engines pinned to CPU 3; `powersave` governor (observed idle/ramp 0.39–3.8 GHz) |
| Environmental state | load1 0.24–0.64 during samples; no competing `cargo`/`rustc`/`cc1`/`lrs-vm`/`pdftex` process in per-sample snapshots; `/tmp` tmpfs was 74 % used and swap 3.4/4.0 GiB used |

The retained schema26 format was built from the same installed TeX Live 2026
kernel and the reviewed engine source.  A meaning probe (`\meaning\@@end`,
`\pdfoutput`, `\escapechar`, `\fontname\font`, `\mag`) produced byte-identical
lines under both engines (`verification/format-probe-lines.txt`).  The unmerged
schema27 PDF-import/font-lifecycle work was **not** used or benchmarked.

## Method

* One release build; each sample is a **new process** in a fresh directory with
  identical source/assets, `-interaction=batchmode`, same `-jobname` and
  `-progname=pdflatex`, output to the sample directory.  No shell escape.
* One or two discarded warmups per engine/case, then paired samples.  Engine
  order alternates (`lrs` first on even repetitions, `pdfTeX` first on odd);
  CPU affinity is the same for both.
* Wall time from spawn to `wait4`; CPU time and peak RSS from child `rusage`.
  Report is median and MAD (median absolute deviation), which is robust to the
  occasional single-run frequency-ramp outlier.  Ratio is lrs median / pdfTeX
  median; the paired-ratio median is also in the raw JSON and agrees.
* The `startup+format loading` case is a process start plus full format load,
  ending through `\csname @@end\endcsname` with no page.  It is not pure
  deserialization.
* No caches were dropped.  `/tmp` (where inputs/outputs and the lrs format
  live) is tmpfs; the pdfTeX format is on ext4 but page-cached.  This is a
  warm-cache comparison, not a cold-hardware test.

## Results (run 1, primary)

| Workload | Work / pages | n | lrs median ms (MAD) | pdfTeX median ms (MAD) | lrs/pdfTeX | CPU ms lrs / pdfTeX | Peak RSS kB lrs / pdfTeX | PDF bytes lrs / pdfTeX | Parity |
|---|---|---:|---:|---:|---:|---:|---:|---:|---|
| startup+format loading | no page | 15 | 45.41 (0.25) | 40.76 (0.12) | **1.11** | 44.9 / 40.3 | 46,616 / 25,284 | — | both exit 0; meaning probe equal |
| macro `\csname` | 1,000,000 lookups | 9 | 536.56 (2.38) | 325.25 (1.86) | **1.65** | 535.7 / 324.8 | 46,568 / 25,288 | — | both final count 1,000,000; 0 errors |
| macro `\ifx` | 1,000,000 comparisons | 9 | 481.28 (2.16) | 326.30 (4.61) | **1.48** | 480.7 / 325.7 | 46,584 / 25,288 | — | both final count 1,000,000; 0 errors |
| hello article | 1 page | 10 | 67.54 (0.24) | 59.02 (0.34) | **1.14** | 67.0 / 58.5 | 46,646 / 27,112 | 35,963 / 12,876 | text, MediaBox, fonts, CMap, streams, raster exact |
| long article | 55 pages, 23,033 source words | 7 | 853.73 (3.34) | 127.76 (0.38) | **6.68** | 853.1 / 127.3 | 46,584 / 27,372 | 204,613 / 154,372 | exact text/streams/fonts; 5/5 sampled rasters exact |
| xcolor+graphicx+hyperref | 1 page, 7 raster/JPEG images, links | 9 | 210.72 (1.06) | 150.32 (0.15) | **1.40** | 210.1 / 149.8 | 46,608 / 28,432 | 71,990 / 29,778 | one-pass gates exact; two-pass aux/out/PDF equal |

Replication run 2 (same fixtures, four minutes later in the same UTC window)
gave ratios 1.108, 1.628, 1.475, 1.112, 6.685, 1.404 in the same order.  The
long-document result is stable to <0.01 in ratio; micro workloads to about
±0.02.

## Correctness evidence (both runs)

* All positive cases exit 0 and contain **no** `!`/TeX error lines.  Macro
  cases end with the same `CSNAME-COUNT=1000000` / `IFX-COUNT=1000000`.
* `hello`, `long`, `gx`: equal page counts (1 / 55 / 1), equal MediaBoxes,
  equal extracted text on every page, equal font inventories after stripping
  subset prefixes, and byte-identical decoded `ToUnicode` CMaps.
* Normalised decompressed page content streams are **identical** on every page
  of all three PDF cases.  This is the plan's target-level stream comparison.
  The repository's existing `scripts/pdf-verify.py` independently passes all
  three pairs (`ALL_PASS`): page count, MediaBox, normalised streams and 144 dpi
  rasters over **all 55** long-document pages, not only samples.
* 144 dpi RGB rasters from the same PyMuPDF renderer are byte-identical (0
  changed samples) for `hello`, `gx`, and long-document pages 1, 14, 28, 41,
  55 (the existing verifier covers every page).  The long document produced 454
  hyphenated line ends (e.g. `interna-`, `uncharacter-`,
  `counterrevolution-`) in both engines; text and layout match.
* Auxiliary files match byte-for-byte.  The `gx` two-pass build (run separately,
  not part of the timings above) produced equal `.aux`/`.out` and an equal final
  PDF; both pass-2 logs are clean.  The one-pass timed build carries the same
  expected "Rerun to get outlines right" warning under both engines.
* Whole-file PDF bytes are intentionally not a gate: object numbers, subset
  tags, dates/IDs and Producer differ.  lrs currently embeds the full Type1
  program (e.g. CMR10 35,187 B vs pdfTeX's 17,492 B subset; CMBX12 31,515 B vs
  10,088 B), which explains the larger PDF sizes.  This is less output
  optimisation, not a functionality advantage for lrs; the raster/stream/font
  gates still pass.

## Conclusion

lrs-vm was slower in every measured end-to-end workload, so no speedup is
claimed.  The fixed process-start + format-load cost is modest: **1.11x**
(+4.7 ms) despite an 11.3 MB format versus pdfTeX's 2.31 MB.  Tiny documents are
**1.14x** slower and package/image work **1.40x**.  Macro expansion is
**1.48–1.65x** slower.  The gap grows sharply with real page production: the
55-page article is **6.68x** slower end-to-end (853.7 ms vs 127.8 ms); startup is
only ~5 % of lrs's time there (about 32 % of pdfTeX's 127.8 ms), so the dominant
cost is in the per-page typesetting/PDF path, not in starting the engine or
loading the format.  These
numbers do not promise future gains; the known hot-path/format work remains
milestone 5.

Limits: one machine/CPU, `powersave` frequency scaling, warm page cache only
(no hardware-cold claims), and n=7 for the expensive 55-page case (MAD 3.3 ms,
0.4 % of median; replication reproduced 6.685x).  No pre-existing correctness
blocker appeared in these six workloads; this is not a broad corpus parity
claim.  The unmerged schema27 PDF-import issue was deliberately out of scope.

## Reproduction / raw data

Committed alongside this report in `docs/trial/benchmark-2026-11-11/`:

* `bench.py` – paired fresh-process harness (run1 writes `raw/raw.json`; set
  `BENCH_TAG=run2` for the replication paths).
* `verify.py` – PDF/text/font/CMap/stream/raster and two-pass aux checks.
* `gen_long.py` – deterministic 380-paragraph long article generator.
* `fixtures/` – exact `.tex` inputs and the seven image assets.
* `raw/raw.json`, `raw/raw-run2.json`, `raw/samples*.csv` – every per-run wall,
  CPU, RSS, size, exit, load and frequency sample plus configuration metadata.
* `verification/verification-run1.json`, `verification-run2.json`,
  `verification/pdf-verify-existing.txt`, `verification/format-probe-lines.txt`.

Run from the repository root after building `lrs-vm --release`:

```
python3 docs/trial/benchmark-2026-11-11/bench.py
python3 docs/trial/benchmark-2026-11-11/verify.py
BENCH_TAG=run2 python3 docs/trial/benchmark-2026-11-11/bench.py
BENCH_TAG=run2 python3 docs/trial/benchmark-2026-11-11/verify.py
```

Override `LRS_WORKTREE`, `LRS_VM`, `LRS_FMT`, `PDFTEX` or `PDFTEX_FMT` to point
at another checkout or format.  Raw scratch outputs used for the report remain
under `/tmp/latex-rs-benchmark-20261111/` (21 MB `runs/` plus logs).
