# Paired live edit-to-RGBA raster-transport experiment (2026-12-05)

Status: **COMPLETE — ALL CORRECTNESS, PROCESS, STORAGE, AND PREDECLARED LATENCY CRITERIA PASSED** for this bounded temporary `#[cfg(test)]` research measurement on the accepted three-page `article` fixture. This packet is measurement only: it is not a production source change, API/UI/daemon design, general multi-document performance claim, or authorization for any automatic next stage.

Protected source and configuration were restored **before** this docs-only commit via an unconditional `EXIT` restore trap installed prior to any worktree mutation (`commands/restore-trap.log`: empty `git status --porcelain`, empty `git diff`, empty `git diff --cached`, `HEAD:crates = 475c6a7c95fa465717e14f961f71ddf933defe3e`, protected diff vs accepted `41cc4554d22dbd793dc1fecab4f939ceb37da9df` = 0 bytes).

## Headline paired results (measured pairs 3–9, n = 7, release, CPU3)

| Metric | Arm A (fresh PNG file + engine decoder) | Arm B (P6 stdout + strict bounded P6 parser) | Paired A − B | Per-pair A / B |
|---|---:|---:|---:|---:|
| Min | 128.307 ms | 48.873 ms | +76.781 ms | 2.408× |
| **Median** | **131.327 ms** | **49.611 ms** | **+79.421 ms** | **2.586×** |
| Mean | 130.829 ms | 51.155 ms | +79.673 ms | 2.561× |
| Max | 132.809 ms | 54.546 ms | +82.326 ms | 2.668× |

Context only (never subtracted): the accepted 2026-11-18 live edit-to-RGBA baseline median on the same fixture and nine edits was `131.439 ms`; Arm A reproduced `131.327 ms` live in this paired campaign.

### Predeclared criteria (evaluated separately, all samples retained)

1. **B median ≤ 65.000 ms**: **PASS** — observed `49.611 ms` (`15.389 ms` below target).
2. **Median per-pair (A − B) ≥ 60.000 ms**: **PASS** — observed `+79.421 ms` (`B − A = −79.421 ms`; `+19.421 ms` above target).

Both criteria were predeclared in `primary/PREDECLARED.txt` prior to pair 1. All nine pairs (pairs 1–2 warmup, pairs 3–9 measured) were retained with zero discards, retries, or threshold rescues.

## Per-pair raw timings (all 9 pairs retained)

| Pair | Edit ID | Role | Order | A wall (ms) | B wall (ms) | A − B (ms) | A pre-render (ms) | B pre-render (ms) | A render+decode (ms) | B capture+parse (ms) | A tail cont/commit (ms) | B tail cont/commit (ms) |
|---:|---|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 1 | `EDITED1` | warmup | `A_then_B` | 150.820 | 56.947 | +93.873 | 23.427 | 28.282 | 127.393 | 28.665 | 3.392 / 4.685 | 3.548 / 4.252 |
| 2 | `EDITED2` | warmup | `B_then_A` | 131.085 | 52.856 | +78.229 | 23.342 | 24.434 | 107.743 | 28.422 | 3.638 / 4.262 | 3.410 / 4.724 |
| 3 | `EDITED3` | measured | `A_then_B` | 128.834 | 49.494 | +79.340 | 24.015 | 23.014 | 104.819 | 26.480 | 3.365 / 4.742 | 3.556 / 4.313 |
| 4 | `EDITED4` | measured | `B_then_A` | 131.327 | 54.546 | +76.781 | 22.975 | 25.779 | 108.352 | 28.767 | 3.648 / 4.262 | 3.307 / 4.677 |
| 5 | `EDITED5` | measured | `A_then_B` | 131.844 | 49.519 | +82.326 | 25.493 | 23.451 | 106.351 | 26.067 | 3.379 / 4.776 | 3.619 / 4.186 |
| 6 | `EDITED6` | measured | `B_then_A` | 132.809 | 53.389 | +79.421 | 24.695 | 26.386 | 108.114 | 27.003 | 3.647 / 4.262 | 3.364 / 4.748 |
| 7 | `EDITED7` | measured | `A_then_B` | 130.394 | 48.873 | +81.521 | 24.036 | 23.091 | 106.358 | 25.782 | 3.384 / 4.792 | 3.720 / 4.266 |
| 8 | `EDITED8` | measured | `B_then_A` | 132.285 | 52.657 | +79.628 | 23.594 | 24.021 | 108.691 | 28.636 | 3.620 / 4.347 | 3.321 / 4.757 |
| 9 | `EDITED9` | measured | `A_then_B` | 128.307 | 49.611 | +78.696 | 24.169 | 23.350 | 104.137 | 26.261 | 3.405 / 4.773 | 3.661 / 4.323 |

Exact nanosecond rows and all 10 individual phase columns per arm are in `primary/rows.tsv`. Per-row `wall_ns − phase_sum_ns` residuals are nonnegative `19–92 ns` across all 18 arm executions, reflecting only the timer read between `wall` and `t0`.

### Phase-group and order-subset summary (measured pairs 3–9)

Phases partition each arm's continuous wall; individual phase medians are reported for diagnosis and are not summed to claim a wall:

- **Engine-side pre-render block (`write` + `request` + `admission` + `instantiate` + `continue` + `staged_capture` + `extra_clone` + `export_pdf`)**:
  - Arm A median `24.036 ms` (mean `24.140 ms`, range `22.975–25.493 ms`)
  - Arm B median `23.451 ms` (mean `24.156 ms`, range `23.014–26.386 ms`)
  - Paired `A − B` pre-render mean `-0.016 ms` (median `+0.820 ms`, range `-2.804` to `+2.041 ms`), confirming equivalent live engine-side work on both independent chains.
- **Rasterization + transport + decode block**:
  - Arm A (`render` + `decode`): median `106.358 ms` (individual phase medians: `render` `85.704 ms`, `decode` `20.653 ms`)
  - Arm B (`render_capture` + `parse_convert`): median `26.480 ms` (individual phase medians: `render_capture` `19.727 ms`, `parse_convert` `7.094 ms`)
  - Paired `A − B` raster+decode median `+80.055 ms` (range `+77.876` to `+81.112 ms`).
  - As in the exploratory fixed-PDF audit, the two phases compare bundled transport+decode work and do not isolate separate causal savings from PNG compression, file IO, pipe capture, or decode.
- **Counterbalanced order subsets**:
  - `A_then_B` (pairs 3, 5, 7, 9; n = 4): A median `129.614 ms`, B median `49.506 ms`, paired `A − B` median `+80.431 ms`.
  - `B_then_A` (pairs 4, 6, 8; n = 3): A median `132.285 ms`, B median `53.389 ms`, paired `A − B` median `+79.421 ms`.
  - The order shift on the paired `A − B` median is `1.010 ms` (well below the `79.421 ms` paired reduction). Both arms ran `2.671–3.883 ms` slower on `B_then_A` pairs; no unmeasured allocation/cache mechanism is claimed.
- **Separate tail continuation & same-owner commit (outside bitmap wall, NOT summed)**:
  - Arm A medians: tail continue `3.405 ms`, tail commit `4.742 ms`.
  - Arm B medians: tail continue `3.556 ms`, tail commit `4.323 ms`.

## Experimental protocol and correctness verification

- **Fixture & chains**: Accepted three-page `article` fixture (`source_sha256 = 59292b0e...`, `loom.png = c0e573b8...`, `embedded.pdf = 806c35be...`), genuine format `/home/philip/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt` (`a527f09a...`, read-only, never rebuilt), fixed clock `946684800s/0us`, `FieldSensitive` observation + `ContinuityPolicy::Enabled`, captured terminal, closed stdin, declared 2-pass warm baseline with byte-stable aux (`a01076693f4c1baade7bca37f872169f7d94d0d156e5ef118ce4eeb4655fff0a`). Two independent chains (`run-a`, `run-b`) copied from the warm baseline each captured their own immutable `EndPreamble` checkpoint `C` (identical fingerprint `fe3d1df92895c54f`, distinct `Arc` identity), completed ordinary P0 against independent prepass clean oracles (`oracle0-a`, `oracle0-b`), and then executed pairs 1–9 (`EDITED1`..`EDITED9`). No second corpus case was run.
- **No shared exports**: Each arm wrote its own live `main.tex`, admitted/instantiated/continued to actual shipped page 2, ran unchanged `snapshot_staged_replacement` and `deep_clone_vm`, finalized its own fresh one-page preview PDF (`preview-a/pair-XX-a.pdf`, `preview-b/pair-XX-b.pdf` with `create_new` + `sync_all`), and invoked only its one timed `/usr/bin/pdftoppm` (`25.03.0`, sha256 `6c315e59...`) command (`primary/argv.tsv`).
- **Arm A**: `/usr/bin/pdftoppm -png -r 150 -f 1 -l 1 -singlefile <preview_pdf_a> <fresh_png_stem>` + exact accepted engine `parse_image`/`decode_png` + RGBA conversion.
- **Arm B**: `/usr/bin/pdftoppm -r 150 -f 1 -l 1 -singlefile <preview_pdf_b>` (output prefix omitted for true binary P6 stdout), captured under explicit fixture bound (`6,530,206 B = 1241*1754*3 + 64`) and parsed by strict bounded 8-bit RGB P6 parser (`width <= 1241`, `height <= 1754`, `rgb <= 6,530,142`, `rgba <= 8,706,856`, checked multiplications and `try_reserve_exact`, exact single separator byte before binary payload).
- **Exact parity across all 9 pairs**:
  - Cross-arm full RGBA byte equality, clean edited page 2 full RGBA byte equality, exact `1241×1754` dimensions (`8,706,856` RGBA bytes), alpha 255 on all pixels, and exact 17-byte-header P6 length (`6,530,159` bytes) passed on all 9 pairs.
  - Pair 9's preview PDF (`7eeee7d5...`) and RGBA (`03c57b1e...`) match the accepted 2026-11-18 edit-9 preview PDF and RGBA bit-for-bit.
  - Both chains' same-owner commits matched their independent prepass clean oracles on `assert_same_pass` (artifacts, durable bytes, terminal, status), durable PDF bytes, published name union (no preview path/name), byte-stable warm aux, expected head/epoch progression (`1→10`, `generation = 0`), continuity seal binding each owner's branch token, and immutable `C` + staged snapshots.
  - Independent verification via `verify-packet.py` (Python + Pillow 12.0.0 + independent pure-Python P6 parser + `pdfinfo` + `pdftotext`, never executing the Rust test helper or `pdftoppm`) independently confirmed all 9 pairs' PNGs, clean PNGs, CAS PPMs, CAS RGBAs, 18 preview PDFs, and 18 oracle PDFs.
- **Buffer lifetimes & mismatch preservation**:
  - For dimension/alpha/RGBA mismatches among successfully decoded bitmaps, the harness attempts to save `arm-a.png`, `arm-b.ppm`, `arm-a-rgba.bin`, `arm-b-rgba.bin`, `clean-page2.png`, `clean-page2-rgba.bin`, both preview PDFs, and `REFUSAL-pixel-mismatch.txt` before panicking. The writes are best effort. Earlier capture or parser failures can discard raw bytes before reaching this branch. No mismatches or capture/parse failures occurred in the measured campaign.
  - On success, `b.ppm` and `rgba` are content-addressed outside timers (`primary/content-address.tsv`) and all per-pair raster and snapshot buffers are dropped at the end of each pair. Runtime `/proc/self/status` telemetry (`primary/affinity-load.tsv`) shows `VmRSS` flat at `164–179 MB` across pairs 2–9 and `VmHWM` plateauing at `221,504 kB` from pair 4 through pair 9. Note: inside the timer, Arm A's `decode_png_rgba` drops its temporary PNG `Vec<u8>` before returning, whereas Arm B returns its raw `ppm: Vec<u8>` past the timer stop so it can be hashed and content-addressed outside timers (then dropped at pair end).
- **Runtime affinity**: Executed serially under `taskset -c 3` with `--test-threads=1`, and verified in-process via `sched_getaffinity`, `sched_getcpu`, and `/proc/self/status` `Cpus_allowed_list` at start, before/after every pair, and at end (`[3]`, `running_cpu=3`, `cpus_allowed_list=3` across all 20 checkpoints in `primary/affinity-load.tsv`, plus `controls/CONTROLS-RESULT.txt`).
- **Parser controls (`controls/CONTROLS-RESULT.txt`)**: All 14 preserved negative controls + 8 additional strict header/dimension/RGB-bound/RGBA-expansion-bound negative controls (`22` rejections total), bounded-stream exact-limit pass and limit+1 rejection, both binary-as-whitespace hazard tests (`0x0A`/`0x20`/`0x0D`/`0x09`/`0x0C` preserved intact), tiny positive test, and live pair-9 representative CAS PPM parse passed (`exit=0`).

## Process, storage, and failed development runs

- **Driver & build**: `commands/run-experiment.sh` installed its `EXIT` restore trap at `2026-12-05T04:25:50Z` BEFORE any worktree mutation, recorded `commands/pre-mutation-check.txt` (`CLEAN_EXACT`, `0` competing compilers), recorded `commands/renderer-pin.txt` (`pdftoppm -v`, `-h`, binary sha256), applied the staged 4-file `#[cfg(test)]` patch (`9743bcf2...`), verified reverse applicability, built strictly `-p lrs-vm --lib --release --no-run -j1` in the sole canonical target `/var/tmp/hyperref-canonical-role-2026-11-15/target` (`CARGO_INCREMENTAL=0`, `TMPDIR=/var/tmp`), froze the resulting helper (`10,940,296` B, sha256 `1b82ce00...`, 542 `--list` names) BEFORE execution, re-hashed it before EACH of the 2 test invocations, and restored the worktree cleanly on exit (`commands/restore-trap.log`).
- **Storage gates (`commands/storage-stage-gates.tsv`, `STORAGE.txt`)**: All 7 stage checks passed with large margins (`5,684,592,640` B pre-mutation and `5,684,334,592` B pre-build vs. `5,368,709,120` B first-build floor; observed 1 Hz build min free `5,652,361,216` B, peak drop `31,973,376` B; post-run free `5,531,131,904` B vs. `3,745,513,472` B later-stage floor and `1,610,612,736` B hard stop). Zero cleanup or cache eviction was performed.
- **Failed development runs (preserved with unique logs, nonzero exit codes propagated)**:
  1. `failed-dev-runs/run-20261205T042215Z` (`exit=101`): first release compile failed on one closure lifetime annotation in `assert_inventories_content_equal`. Restore trap fired cleanly (`protected_diff_41cc_to_HEAD_bytes=0`).
  2. `failed-dev-runs/run-20261205T042323Z` (`exit=8`): release build succeeded with two vendor warnings and zero errors, then driver's Cargo JSON extractor looked for target name `"lrs-vm"` instead of the `[lib]` target name `"lrs_vm"`. Restore trap fired cleanly (`protected_diff_41cc_to_HEAD_bytes=0`).
  - No engine source, guard, fixture, renderer flag, or acceptance criterion was modified.

## Scope and boundaries

- Single host, single three-page `article` fixture, single edit location (`EDITED1`..`EDITED9`), 150 DPI, `n = 7` measured pairs after 2 warmups, serial CPU3.
- Measures in-process bitmap-ready diagnostic latency only; excludes UI/client display, cancellation, display tickets, and multi-page/real-paper corpora.
- Full test suite (`540` base tests filtered out) and corpus/format builds were not run.
- No production source changes retained; no PR, push, or automatic next stage.
