# Interactive edit-to-viewport benchmark: `latex-rs` (`51547e6a`) vs. `pdfTeX` on real 27-page arXiv 2401.02010 (2026-12-06)

Status: **COMPLETE — ALL PARITY, ORACLE, STRICT FULL-PDF, AUX-STABILITY, RESTORE, AND STORAGE CHECKS PASSED** for this bounded apples-to-apples interactive benchmark from local `tex-engine-trial` commit `51547e6a34aa93fa8f8583d04a0f0dc583fdabbc`. No production source changes were retained (`restore-trap.log`: `RESTORE_VERIFICATION=CLEAN_EXACT HEAD=51547e6a34aa93fa8f8583d04a0f0dc583fdabbc`).

## Headline paired results (real 27-page arXiv 2401.02010, `150 DPI`, `900×600` RGBA, `n = 5` measured alternating pairs after 2 warmups, CPU3)

Both arms measure **live `main.tex` write -> decoded `900×600` 8-bit RGBA viewport (`2,160,000` bytes at `150 DPI`, `x=150, y=700`)** using the exact same accepted `51547e6a` warm Poppler FreeType-glyph-cached worker code, with separate warm worker processes per arm. Arm B includes fresh `pdfTeX`/`pdflatex` subprocess startup + compilation + `main.pdf` read + byte handoff to its warm worker (selecting original physical page 2 or 27 via a scratch copy changing only `doc->create_page(index)`).

| Scenario | Arm A `latex-rs` edit-to-viewport median (range) | Arm B `pdfTeX` edit-to-viewport median (range) | Paired `B − A` median (range) | Per-pair `B / A` median (range) | Cross-engine pixel parity (all 7 pairs + P0) |
|---|---:|---:|---:|---:|---|
| **Early visible page-2 body edit** (`EndPreamble`, `captured_pages = 0`) | **34.344 ms** (34.043–35.236 ms) | **284.627 ms** (282.549–293.480 ms) | **+250.398 ms** (+247.313 to +259.136 ms) | **8.348×** (8.019×–8.545×) | **0 / 540,000** differing px (`max_ch = 0`) |
| **Late visible page-27 edit** (page-25 retained checkpoint, `captured_pages = 25`) | **27.652 ms** (26.773–28.200 ms) | **279.013 ms** (278.765–280.459 ms) | **+251.361 ms** (+250.565 to +253.282 ms) | **10.090×** (9.885×–10.434×) | **0 / 540,000** differing px (`max_ch = 0`) |

### Compile / export vs. render phase decomposition (measured pairs 3–7, `n = 5`)

Individual phase medians are reported separately for diagnosis and are not summed to claim a wall:

| Scenario & Phase | Arm A `latex-rs` median (range) | Arm B `pdfTeX` median (range) | Notes |
|---|---:|---:|---|
| **Page 2 — pre-raster compile/export** | **26.654 ms** (26.238–27.349 ms) | **271.180 ms** (270.028–280.004 ms) | Arm A: `write 0.136`, `req 0.003`, `select 5.271`, `inst 2.730`, `continue(p1–2) 16.965`, `export 1.591 ms`. Arm B: `write 0.126` (pair 7 had a `7.321 ms` write jitter; median unaffected), `compile 270.997` (`269.799–272.590`), `pdf_read 0.079 ms` (`0.074–0.092`). |
| **Page 2 — warm Poppler raster + handoff** | **7.691 ms** (7.630–7.887 ms) | **13.351 ms** (12.521–13.477 ms) | Paired `B_rast − A_rast`: `+5.660 ms` (`+4.634` to `+5.816 ms`). Arm A sends a `~185 KB` 1-page preview PDF; Arm B sends the `~390 KB` 27-page PDF and opens physical page 2 (`index 1`). |
| **Page 2 — Arm A separate post-preview tail** | **172.668 ms** (172.308–181.482 ms) | — | Outside interactive viewport wall (`continue p3–27: 163.087 ms`, `durable commit: 9.347 ms`). Informational `vp + tail` median `207.544 ms` (`206.666–215.526 ms`). |
| **Page 27 — pre-raster compile/export** | **21.626 ms** (20.663–21.981 ms) | **270.650 ms** (270.313–271.225 ms) | Arm A: `write 0.119`, `req 0.004`, `select 6.669`, `inst 3.234`, `continue(p26–27) 10.767`, `export 0.650 ms`. Arm B: `write 0.092`, `compile 270.427` (`270.066–271.032`), `pdf_read 0.094 ms` (`0.082–0.105`). |
| **Page 27 — warm Poppler raster + handoff** | **6.110 ms** (6.009–6.219 ms) | **8.452 ms** (8.362–9.234 ms) | Paired `B_rast − A_rast`: `+2.337 ms` (`+2.233` to `+3.055 ms`). Arm A sends a `~102 KB` 1-page preview PDF; Arm B sends the `~390 KB` 27-page PDF and opens physical page 27 (`index 26`). |
| **Page 27 — Arm A separate post-preview tail** | **18.100 ms** (17.754–18.653 ms) | — | Outside interactive viewport wall (`continue after p27: 9.341 ms`, `durable commit: 8.738 ms`). Informational `vp + tail` median `45.788 ms` (`44.527–46.853 ms`). |

### One-time setup (separate, outside per-edit loop)

| Scenario | Arm A `Session::new` | Arm A P0 total (27 pages + 4 checkpoints `[EndPreamble, p10, p20, p25]`) | Arm A 4-checkpoint capture-only | Arm A warm worker start | Arm B warm P0 `pdfTeX` | Arm B warm worker start |
|---|---:|---:|---:|---:|---:|---:|
| Page 2 (`p2_early_endpreamble`) | 39.166 ms | 406.104 ms | 41.054 ms | 11.506 ms (`pid 226624`) | 272.672 ms | 5.141 ms (`pid 226626`) |
| Page 27 (`p27_late_page25_checkpoint`) | 22.838 ms | 353.942 ms | 22.370 ms | 5.275 ms (`pid 226638`) | 271.864 ms | 5.197 ms (`pid 226640`) |

## Per-pair raw timings (all 7 pairs retained per scenario, zero discards)

Full TSVs with every subphase column are in `p2_early_endpreamble-rows.tsv` and `p27_late_page25_checkpoint-rows.tsv`.

### Scenario 1: Early page-2 body edit (`EndPreamble`, line 223 `Bergman` -> `Bergm{01..07}`)

| Pair | Role | Order | A pre-rast (ms) | A rast (ms) | A wall (ms) | A tail (ms) | B compile (ms) | B read (ms) | B rast (ms) | B wall (ms) | B − A (ms) | B / A | `diff_px_ab` | `diff_vs_p0` / `prev` | Oracle |
|---:|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|
| 1 | warmup | `A_then_B` | 30.609 | 13.484 | 44.093 | 174.936 | 271.950 | 0.083 | 18.889 | 291.022 | +246.929 | 6.600× | 0 | 273 / 273 | - |
| 2 | warmup | `B_then_A` | 26.156 | 9.158 | 35.314 | 171.656 | 269.530 | 0.069 | 14.223 | 283.977 | +248.663 | 8.041× | 0 | 277 / 107 | - |
| 3 | measured | `A_then_B` | 26.238 | 7.805 | 34.043 | 181.482 | 270.701 | 0.079 | 13.324 | 284.201 | +250.158 | 8.348× | 0 | 263 / 116 | PASS |
| 4 | measured | `B_then_A` | 27.248 | 7.691 | 34.939 | 174.170 | 271.786 | 0.074 | 13.351 | 285.337 | +250.398 | 8.167× | 0 | 274 / 131 | - |
| 5 | measured | `A_then_B` | 26.413 | 7.630 | 34.043 | 172.668 | 270.997 | 0.083 | 13.446 | 284.627 | +250.584 | 8.361× | 0 | 269 / 141 | - |
| 6 | measured | `B_then_A` | 27.349 | 7.887 | 35.236 | 172.308 | 269.799 | 0.077 | 12.521 | 282.549 | +247.313 | 8.019× | 0 | 275 / 134 | - |
| 7 | measured | `A_then_B` | 26.654 | 7.691 | 34.344 | 172.322 | 272.590 | 0.092 | 13.477 | 293.480 | +259.136 | 8.545× | 0 | 289 / 163 | PASS |

### Scenario 2: Late page-27 edit (page-25 checkpoint, `\par Edited page-27 suffix revision {1..7} after retained checkpoint.\par` before `\end{document}`)

| Pair | Role | Order | A pre-rast (ms) | A rast (ms) | A wall (ms) | A tail (ms) | B compile (ms) | B read (ms) | B rast (ms) | B wall (ms) | B − A (ms) | B / A | `diff_px_ab` | `diff_vs_p0` / `prev` | Oracle |
|---:|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|
| 1 | warmup | `A_then_B` | 21.076 | 12.097 | 33.173 | 17.536 | 270.960 | 0.078 | 15.174 | 286.303 | +253.130 | 8.631× | 0 | 18993 / 18993 | - |
| 2 | warmup | `B_then_A` | 20.977 | 6.037 | 27.013 | 17.770 | 273.479 | 0.074 | 9.250 | 282.926 | +255.913 | 10.474× | 0 | 19025 / 114 | - |
| 3 | measured | `A_then_B` | 20.663 | 6.110 | 26.773 | 17.754 | 270.779 | 0.083 | 8.406 | 279.358 | +252.585 | 10.434× | 0 | 19021 / 115 | PASS |
| 4 | measured | `B_then_A` | 21.626 | 6.026 | 27.652 | 18.136 | 270.427 | 0.095 | 8.362 | 279.013 | +251.361 | 10.090× | 0 | 19023 / 133 | - |
| 5 | measured | `A_then_B` | 21.735 | 6.009 | 27.743 | 18.100 | 270.140 | 0.082 | 8.478 | 278.792 | +251.049 | 10.049× | 0 | 19032 / 139 | - |
| 6 | measured | `B_then_A` | 21.981 | 6.219 | 28.200 | 18.653 | 270.066 | 0.094 | 8.452 | 278.765 | +250.565 | 9.885× | 0 | 19041 / 134 | - |
| 7 | measured | `A_then_B` | 20.998 | 6.179 | 27.177 | 17.902 | 271.032 | 0.105 | 9.234 | 280.459 | +253.282 | 10.320× | 0 | 19015 / 159 | PASS |

## Parity, oracle, and strict full-PDF verification

- **Cross-engine decoded viewport parity (`Arm A` vs. `Arm B`)**: **0 / 540,000 differing pixels** (`max_channel_diff = 0`, `mean_abs_channel_diff = 0.000000`) on P0 baseline and across all 14 edited pairs (7 page-2 + 7 page-27).
- **Actual changed viewport pixels**: Every edit changed visible rendered pixels inside `x=150, y=700, 900×600`:
  - Page 2: `263–289` pixels changed vs. P0, `107–163` pixels changed vs. the previous edit.
  - Page 27: `18,993–19,041` pixels changed vs. P0, `114–159` pixels changed vs. the previous edit.
- **Same-owner `latex-rs` clean oracle**: Checked on first measured (`pair 3`) and last measured (`pair 7`) of both scenarios (`4/4 PASS`): exact bit-for-bit RGBA equality against clean-oracle `pdftoppm` rendering and exact committed durable 27-page PDF/log/aux/terminal/status equality via `assert_committed_matches_oracle`.
- **Full 27-page cross-engine strict verification (`scripts/pdf-verify.py`, `full-pdf-verify.txt`)**: Passed (`rc = 0`, `4/4`) on P0 and Pair 7 for both scenarios (27 pages, MediaBox, whitespace-normalized decompressed content streams, and 144-DPI PyMuPDF RGB rasters on all 27 pages). `pdftotext` confirmed edited markers (`Bergm07` on page 2, `Edited page-27 suffix revision 7 after retained checkpoint.` on page 27) in both Arm A 1-page previews and Arm B 27-page PDFs.
- **Aux stability & warm worker reuse**: `main.aux` stayed byte-identical to `d34aa778f18810919300ab5116623fa07f2dd6d4a297e942b045b99c69cffaca` across P0 and all 14 edited pairs on both arms. Each warm worker served all 7 requests without restart (`worker_reqs = (A:7, B:7)` per scenario). Session PDF resource cache hits on Arm A: `(map=7, face=175, subset=247)` on page 2, `(map=0, face=14, subset=217)` on page 27.

## Exact versions, frozen executables, and reproducibility

- **Host & runtime**: Linux `6.17.0-41-generic x86_64`, Intel Core i5-1135G7 @ 2.40 GHz, pinned serially with `taskset -c 3 --test-threads=1` (`load1 = 0.62` pre-run, `0.68` post-run, zero competing compilers/workers).
- **Repository & trees**: `tex-engine-trial` `51547e6a34aa93fa8f8583d04a0f0dc583fdabbc`, `HEAD:crates = 8bc342da9ebe0d4e08978dd9f6fcdaa7e58e84ca`, `HEAD:scripts/preview-worker = e3c90da2b706b8bd32f04f0b03eafbe6da44f9af`.
- **Compilers & tools**:
  - `rustc 1.99.1 (58cf8f9c3 2026-10-13)` / `cargo 1.99.1 (5f94df478 2026-08-27)`
  - `g++ (Ubuntu 15.2.0-4ubuntu4) 15.2.0`
  - `pdfTeX 3.141592653-2.6-1.40.29 (TeX Live 2026)` (`/home/philip/.TinyTeX/bin/x86_64-linux/pdftex`, SHA-256 `1c5ff71156ee990c3a18402cf06d3671ecf748bd84fb3983dbd5d62b600bc40b`)
  - `pdflatex.fmt`: `/home/philip/.TinyTeX/texmf-var/web2c/pdftex/pdflatex.fmt` (SHA-256 `4fb197f633d4b0924776913d11f87e29db1713d37e97b28e764d1e7c01260946`)
  - `latex-rs` genuine format: `/home/philip/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt` (SHA-256 `a527f09a4bfdee2c0bcd1457912932d1ccbda9d9ec64d3481dd37c91fa78eaea`, never rebuilt)
  - Poppler `25.03.0` (`libpoppler-cpp2 25.03.0-10ubuntu0.2`, `/usr/lib/x86_64-linux-gnu/libpoppler-cpp.so.2.0.0`, SHA-256 `8245af49...`; `pdftoppm`/`pdftotext`/`pdfinfo` `25.03.0`); PyMuPDF `1.26.7` (MuPDF `1.26.12`)
- **Fixture (`arxiv 2401.02010`)**: `/home/philip/.cache/latex-rs-perf-fontfor-2026-11-14/verification/runs/arxiv-2401.02010/candidate/{main.tex,main.aux}` (`main.tex` SHA-256 `8ecf590f...`, `main.aux` SHA-256 `d34aa778...`).
- **Frozen executables (in `/var/tmp/lrs-pdftex-02010-bench-2026-12-06/`)**:
  - Benchmark test binary (`51547e6a` + `bench.patch`, built serially in sole canonical target `/var/tmp/hyperref-canonical-role-2026-11-15/target` with `-j1 CARGO_INCREMENTAL=0 TMPDIR=/var/tmp`, 0 `lrs-vm` warnings, `587` tests):
    `/var/tmp/lrs-pdftex-02010-bench-2026-12-06/lrs_vm-51547e6a-bench-release` (`11,960,456` B, SHA-256 `d9a78a808addf734021e7ff4e985a176dbca8cde1c75580e80e5ed3227e0ce2c`)
  - Arm A unmodified `51547e6a` worker (`create_page(0)`, matches `/var/tmp/lrs-poppler-worker-ft-cache-candidate` bit-for-bit):
    `/var/tmp/lrs-pdftex-02010-bench-2026-12-06/workers/lrs-poppler-worker-51547e6a` (`74,184` B, SHA-256 `d5d4f5d283c0b3def269d88a1e8c5d36e6962e1cb89292eefbe4aa36b6d50098`)
  - Arm B scratch workers (diff in `worker-page-index.diff`, changing only `create_page` index):
    - Physical page 2 (`index 1`): `/var/tmp/lrs-pdftex-02010-bench-2026-12-06/workers/lrs-poppler-worker-51547e6a-pidx1` (`74,184` B, SHA-256 `6e7ac9066f4656ab70db5f665868bc48545064bea074b6d7ef9bea8cd3fbfa33`)
    - Physical page 27 (`index 26`): `/var/tmp/lrs-pdftex-02010-bench-2026-12-06/workers/lrs-poppler-worker-51547e6a-pidx26` (`74,184` B, SHA-256 `0ca1ff64a2f26e3e742eb4aa40c73f4ae5f337bc1be8a739333384be3dd8a8bd`)
- **Storage gates**: `pre_mutation = 4,904,660,992 B`, `pre_build = 4,904,501,248 B` (>= `4,819,255,296 B` = 4 GiB + 500 MiB), observed 1-Hz build minimum `4,879,269,888 B` (peak drop `25.2 MiB`), `post_build = 4,913,967,104 B`, `post_run = 4,883,820,544 B` (>= `3,745,513,472 B` = 3 GiB + 500 MiB and `1.5 GiB` hard stop). No cache cleanup performed; all old receipts preserved.
- **Reproduce directly from frozen executables**:
  ```bash
  RUN_DIR=/var/tmp/lrs-pdftex-02010-bench-2026-12-06
  LRS_BENCH_OUT_DIR="$RUN_DIR/outputs" \
  LRS_BENCH_WORKER_A="$RUN_DIR/workers/lrs-poppler-worker-51547e6a" \
  LRS_BENCH_WORKER_B_P2="$RUN_DIR/workers/lrs-poppler-worker-51547e6a-pidx1" \
  LRS_BENCH_WORKER_B_P27="$RUN_DIR/workers/lrs-poppler-worker-51547e6a-pidx26" \
  TMPDIR=/var/tmp \
    taskset -c 3 "$RUN_DIR/lrs_vm-51547e6a-bench-release" \
      session::retained_preview_tests::paired_release_02010_interactive_vs_pdftex_perf \
      --exact --ignored --nocapture --test-threads=1
  ```

## Scope and boundaries

- Single host (Intel i5-1135G7), single real 27-page paper (`arxiv 2401.02010`), stable `main.aux`, warm filesystem, two single-edit interactive scenarios (early page 2 from `EndPreamble`, late page 27 from page-25 retained checkpoint), `150 DPI` `900×600` RGBA viewport, `n = 5` measured alternating pairs after 2 warmups.
- Compares interactive edit-to-viewport preview workflows (prepared `latex-rs` Session + retained checkpoints + 1-page preview export + warm Poppler worker vs. fresh `pdfTeX` process + full 27-page PDF read + separate warm Poppler worker on the original physical page). Does not claim cold-build full-document parity, UI/display latency, multi-document generalization, or aux-changing multi-pass convergence.
