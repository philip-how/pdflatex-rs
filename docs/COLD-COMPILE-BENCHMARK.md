# Cold compile benchmark vs. pdfTeX (`3e1cab74`)

## Summary

On `origin/master` at `3e1cab74`, the published fat-LTO + PGO build of `pdflatex-rs` was **faster than pdfTeX 1.40.29 on all 24 benchmarked documents (379 pages)** and passed all 24 parity gates.

- **Overall median (24 documents):** **0.665×** wall time (**33.5% less time**, **1.50× faster**). Ratios ranged from **0.358× to 0.867×** (1.15×–2.79× faster), with an interquartile range of **0.545×–0.679×**.
- **By suite:**
  - **5 texbench smoke fixtures (6 pages):** median **0.438×** (56.2% less time, **2.28× faster**; range 0.358×–0.615×)
  - **8 texbench papers (175 pages):** median **0.590×** (41.0% less time, **1.70× faster**; range 0.432×–0.692×)
  - **11 arXiv compatibility papers (198 pages):** median **0.673×** (32.7% less time, **1.49× faster**; range 0.550×–0.867×)
  - **All 19 real papers combined (373 pages):** median **0.672×** (32.8% less time, **1.49× faster**)
- **Multi-core PDF compression disclosure:** starting in `f5d1ba72`, `pdflatex-rs` offloads PDF stream deflation to a job-local worker pool of up to `min(cores - 1, 3)` background threads (up to 3 workers alongside the TeX thread on this 4-core / 8-thread CPU; single-core affinity and one-page documents spawn no worker threads). `pdfTeX` is single-threaded. See [Single-core comparison](#single-core-comparison-taskset--c-0) below for `taskset -c 0` timings on four representative long papers.

Compared with the previous corpus sweep on `355c5df4` ([`trial/CORPUS-TIMING-SWEEP.md`](trial/CORPUS-TIMING-SWEEP.md), single-core CPU 3, overall median 0.722×, compatibility median 0.756×, texbench paper median 0.691×), this baseline adds `zlib-rs` stream compression with pdfTeX's deflate settings (`66bd2975`), microtype protrusion/expansion caching (`78738fe2`), packed control-sequence / lazy font-map / node-arena hot-path work (`6c2a0a73`), background PDF stream compression (`f5d1ba72`), and token-fetch, macro-scan, node-arena, and kpse lookup speedups (`3e1cab74`).

## Full 24-document corpus results (unpinned, 4 cores / 8 threads)

Each row reports the median of 5 alternating measured fresh-process pairs after 2 warm-up pairs. Ratio is `pdflatex-rs / pdfTeX` (lower is faster); speedup is `pdfTeX / pdflatex-rs`. Rows are ordered from highest ratio to lowest.

| Document | Suite | Pages | pdflatex-rs median (ms) | pdfTeX median (ms) | Ratio | Speedup | Gate |
| --- | --- | ---: | ---: | ---: | ---: | ---: | --- |
| `2502.02811v1` | compatibility | 22 | 318.328 | 366.951 | 0.867× | 1.15× | Pass |
| `higgs` | texbench paper with compile fix | 41 | 326.418 | 471.864 | 0.692× | 1.45× | Pass |
| `2502.00534v1` | compatibility | 35 | 353.334 | 512.948 | 0.689× | 1.45× | Pass |
| `2502.00758v1` | compatibility | 14 | 350.458 | 510.452 | 0.687× | 1.46× | Pass |
| `2502.02870v1` | compatibility | 24 | 598.196 | 879.713 | 0.680× | 1.47× | Pass |
| `bert` | texbench paper | 16 | 427.651 | 629.828 | 0.679× | 1.47× | Pass |
| `resnet` | texbench paper | 12 | 242.949 | 358.842 | 0.677× | 1.48× | Pass |
| `2502.02600v1` | compatibility | 14 | 252.664 | 373.955 | 0.676× | 1.48× | Pass |
| `2502.01026v1` | compatibility | 7 | 185.388 | 275.646 | 0.673× | 1.49× | Pass |
| `2502.03521v1` | compatibility | 10 | 193.325 | 287.884 | 0.672× | 1.49× | Pass |
| `2502.00641v1` | compatibility | 14 | 295.061 | 441.105 | 0.669× | 1.49× | Pass |
| `2502.00526v1` | compatibility | 19 | 166.973 | 250.962 | 0.665× | 1.50× | Pass |
| `2502.00617v1` | compatibility | 12 | 350.985 | 527.955 | 0.665× | 1.50× | Pass |
| `graphics` | texbench fixture | 1 | 96.140 | 156.366 | 0.615× | 1.63× | Pass |
| `gan` | texbench paper with compile fix | 9 | 111.721 | 182.855 | 0.611× | 1.64× | Pass |
| `ricci` | texbench paper | 39 | 97.948 | 172.173 | 0.569× | 1.76× | Pass |
| `adam` | texbench paper | 15 | 165.158 | 299.809 | 0.551× | 1.82× | Pass |
| `2502.00638v1` | compatibility | 27 | 639.038 | 1162.399 | 0.550× | 1.82× | Pass |
| `shor` | texbench paper | 28 | 78.347 | 144.039 | 0.544× | 1.84× | Pass |
| `math` | texbench fixture | 1 | 37.982 | 82.945 | 0.458× | 2.18× | Pass |
| `layout` | texbench fixture | 2 | 34.577 | 78.889 | 0.438× | 2.28× | Pass |
| `attention` | texbench paper | 15 | 326.644 | 756.713 | 0.432× | 2.32× | Pass |
| `text` | texbench fixture | 1 | 28.817 | 75.059 | 0.384× | 2.60× | Pass |
| `bibliography` | texbench fixture | 1 | 22.234 | 62.060 | 0.358× | 2.79× | Pass |

Raw pair timings and sweep metadata: [`trial/corpus-timing-3e1cab74-2026-12-14/unpinned-pairs.csv`](trial/corpus-timing-3e1cab74-2026-12-14/unpinned-pairs.csv) and [`unpinned-sweep.json`](trial/corpus-timing-3e1cab74-2026-12-14/unpinned-sweep.json).

## Single-core comparison (`taskset -c 0`)

When pinned to one logical CPU with `taskset -c 0`, `std::thread::available_parallelism()` reports 1, so `pdflatex-rs` spawns zero background worker threads and compresses every PDF stream inline on the TeX thread. Four representative long papers were timed with the same PGO binary and schedule (5 measured alternating pairs after 2 warm-up pairs):

| Document | Pages | Unpinned `pdflatex-rs` / `pdfTeX` (ms) | Unpinned ratio (speedup) | Single-core `pdflatex-rs` / `pdfTeX` (ms) | Single-core ratio (speedup) | Worker-pool wall reduction |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| `attention` | 15 | 326.644 / 756.713 | 0.432× (2.32×) | 547.657 / 758.732 | 0.722× (1.39×) | −40.4% |
| `2502.00638v1` | 27 | 639.038 / 1162.399 | 0.550× (1.82×) | 750.593 / 1174.847 | 0.639× (1.57×) | −14.9% |
| `2502.02870v1` | 24 | 598.196 / 879.713 | 0.680× (1.47×) | 608.706 / 887.089 | 0.686× (1.46×) | −1.7% |
| `higgs` | 41 | 326.418 / 471.864 | 0.692× (1.45×) | 341.776 / 475.255 | 0.719× (1.39×) | −4.5% |

- On `attention` (6 PNG figures) and `2502.00638v1` (27 pages, image/PDF-heavy), overlapping PDF stream deflation across background workers cuts wall time substantially (−40.4% and −14.9%, respectively).
- On TeX/macro-dominated papers (`2502.02870v1`, `higgs`), the speedup comes almost entirely from single-threaded engine execution (0.686× and 0.719× on a single core vs. 0.680× and 0.692× unpinned).

Raw single-core timings: [`trial/corpus-timing-3e1cab74-2026-12-14/cpu0-pairs.csv`](trial/corpus-timing-3e1cab74-2026-12-14/cpu0-pairs.csv) and [`cpu0-sweep.json`](trial/corpus-timing-3e1cab74-2026-12-14/cpu0-sweep.json).

### Note on PGO training coverage for PNG-heavy papers

`scripts/build-pgo.sh` trains on the five smoke fixtures, the Beamer/PGF transparency fixture, `ricci`, and `bert`. None of those training inputs exercise the PNG image decode/recompress path, so LLVM marks it cold in the PGO build:

- On `2502.02811v1` (20 PNG figures totaling 3.6 MB), the PGO build took 318.3 ms vs. 367.0 ms for pdfTeX (0.867×), whereas a plain `--release` build on `3e1cab74` took ~221 ms.
- On `attention` pinned to CPU 0 (6 PNG figures), the PGO build took 547.7 ms vs. ~469 ms for plain `--release`; when unpinned, the background deflate workers absorbed that difference (326.6 ms).

All reported numbers in the tables above use the unmodified published `scripts/build-pgo.sh` binary consistently across all 24 documents.

## Machine, environment, and method

- **Machine:** Intel Core i5-1135G7 @ 2.40 GHz (4 physical cores / 8 logical CPUs, 8 MiB L3 cache), 6.6 GiB RAM, Linux x86-64.
- **Engine build:** `origin/master` `3e1cab74158cb5e5df9dc46b80bc8a037b96667b`, fat-LTO `dist` profile + PGO via `scripts/build-pgo.sh`, Rust 1.99.1 (`58cf8f9c3`), LLVM 23.1.1.
- **Reference engine:** TinyTeX `pdfTeX 3.141592653-2.6-1.40.29 (TeX Live 2026)`.
- **Harness:** `bench/benchmark-corpus.py` under Python 3.13.7, 2 warm-up pairs and 5 measured alternating pairs per document. Every measured compile runs a fresh process in a freshly copied job directory containing the prepared source and final reference auxiliary files. OS page cache is warm; source copying, BibTeX, EPS conversion, and parity checks run outside the timed interval.
- **Contention check:** `pgrep` confirmed no concurrent `rustc`/`cargo` processes before, between, or after the two sweeps (system load average 0.60 → 1.02 → 1.10). Across the 19 real papers in the unpinned sweep, the full min–max spread of the 5 measured native samples was 0.4%–3.9% of the median.
- **Parity gates:** All 13 texbench cases (5 smoke fixtures + 8 papers) passed semantic, 144 DPI RGB raster, and per-pass auxiliary parity checks. All 11 arXiv compatibility papers ([`ARXIV-COMPATIBILITY.md`](ARXIV-COMPATIBILITY.md)) passed two-pass `scripts/pdf-verify.py` verification (page boxes, normalized page streams, and 144 DPI RGB rasters across 198 pages).

## Reproduction

```sh
export CARGO_TARGET_DIR=/var/tmp/pdflatex-rs-target-docs
export CARGO_INCREMENTAL=0 TMPDIR=/var/tmp
format="$HOME/.cache/latex-rs-build-tmp/schema34/pdflatex.lfmt"
compat=/var/tmp/lrs-public-alpha-corpus.CGCLkg

scripts/build-pgo.sh "$format"

# Full 24-document sweep (unpinned, background PDF worker pool enabled)
python3 bench/benchmark-corpus.py \
  --candidate "$CARGO_TARGET_DIR/pgo/pdflatex-rs" --format "$format" \
  --tex-bin "$HOME/.TinyTeX/bin/x86_64-linux" --compat-cache "$compat" \
  --pairs 5 --warmups 2 --output "$CARGO_TARGET_DIR/sweep-3e1cab74-final"

# Single-core check (taskset -c 0 disables the background PDF worker pool)
taskset -c 0 python3 bench/benchmark-corpus.py \
  --candidate "$CARGO_TARGET_DIR/pgo/pdflatex-rs" --format "$format" \
  --tex-bin "$HOME/.TinyTeX/bin/x86_64-linux" --compat-cache "$compat" \
  --case attention --case 2502.00638v1 --case higgs --case 2502.02870v1 \
  --pairs 5 --warmups 2 --output "$CARGO_TARGET_DIR/sweep-3e1cab74-final-cpu0"
```

| Artifact | SHA-256 |
| --- | --- |
| PGO executable (`3e1cab74`) | `729b3d47aaaf7df6ec4d28cdfd53116fc49dd75d4764927e8059344074a8a3ce` |
| PGO training profile | `2c26ba55a5e5d8baa06c90f99a61305c7227cb592176673c73c6b0e0e3542a1b` |
| Retained schema-34 format (`pdflatex.lfmt`) | `c14592502f209f181e5db24b33c7f1d374922445a4231313e80a8673ef4883a3` |
| TinyTeX executable (`pdftex`) | `1c5ff71156ee990c3a18402cf06d3671ecf748bd84fb3983dbd5d62b600bc40b` |
| TinyTeX `pdflatex.fmt` | `4fb197f633d4b0924776913d11f87e29db1713d37e97b28e764d1e7c01260946` |
