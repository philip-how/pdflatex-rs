# Matched interactive edit-to-bitmap benchmark: `latex-rs` vs. pinned `pdfTeX` (2026-12-05)

Status: **COMPLETE — ALL CORRECTNESS, PARITY, STRICT-GATE, PROCESS, STORAGE, AND PREDECLARED VALIDITY CHECKS PASSED** for this bounded temporary `#[cfg(test)]` research benchmark on the accepted three-page `article` fixture. This packet measures one matched interactive edit-to-bitmap loop on one fixture only; it is not a production source change, API/UI/daemon design, full-compile speed parity claim, or multi-document generalization, and authorizes no automatic next stage.

Protected source and configuration were restored **before** this docs-only commit via a hardened `EXIT` restore trap armed **only after** a clean expected-HEAD precheck and immediately before `git apply` (`commands/restore-trap.log`: `RESTORE_VERIFICATION=CLEAN_EXACT`, empty `git status --porcelain`, empty `git diff`, empty `git diff --cached`, `HEAD:crates = 475c6a7c95fa465717e14f961f71ddf933defe3e`, protected diff vs. accepted `41cc4554d22dbd793dc1fecab4f939ceb37da9df` = `0` bytes).

## Headline paired results (measured pairs 3–9, n = 7, release, CPU3)

Both arms produce **bit-for-bit identical 150-DPI P6 and 8-bit RGBA pixels (`1241×1754`, `8,706,856` RGBA bytes, `diff_pixels = 0`)** on physical page 2 across all 9 pairs, and their complete three-page PDFs pass the repository's strict gate (`scripts/pdf-verify.py`: page count, MediaBox, whitespace-normalized decompressed content streams, and 144-DPI PyMuPDF RGB rasters on all 3 pages) across P0 and all 9 edits. Output comparability is therefore established for this bounded interactive edit-to-bitmap comparison.

| Metric | Arm A (`latex-rs` continuity preview + P6) | Arm B (fresh `pdfTeX` compile + page-2 P6) | Paired B − A | Per-pair B / A |
|---|---:|---:|---:|---:|
| Min | 48.822 ms | 86.203 ms | +36.597 ms | 1.735× |
| **Median** | **49.042 ms** | **86.441 ms** | **+37.399 ms** | **1.763×** |
| Mean | 49.275 ms | 86.611 ms | +37.336 ms | 1.758× |
| Max | 50.327 ms | 87.565 ms | +37.814 ms | 1.775× |

This compares the two interactive edit-to-bitmap workflows and their endpoints (warmed continuity checkpoint + one-page preview export + P6 render vs. normal fresh `pdfTeX` process + complete PDF + physical page-2 P6 render). It does **not** isolate raw single-pass compiler throughput, measure UI/display latency, or generalize to other fixtures. No historical median is compared or spliced as a paired value.

## Per-pair raw timings (all 9 pairs retained, zero discards)

| Pair | Edit ID | Role | Order | A wall (ms) | B wall (ms) | B − A (ms) | B / A | A pre-render (ms) | A export PDF (ms) | A raster+parse (ms) | B `pdfTeX` compile (ms) | B raster+parse (ms) | A tail cont / commit (ms) |
|---:|---|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 1 | `EDITED1` | warmup | `A_then_B` | 53.517 | 89.600 | +36.083 | 1.674× | 23.686 | 5.149 | 29.831 | 61.495 | 28.008 | 3.265 / 4.533 |
| 2 | `EDITED2` | warmup | `B_then_A` | 51.745 | 87.800 | +36.055 | 1.697× | 24.603 | 5.042 | 27.142 | 61.265 | 26.514 | 3.268 / 4.612 |
| 3 | `EDITED3` | measured | `A_then_B` | 50.327 | 87.565 | +37.238 | 1.740× | 23.728 | 4.985 | 26.599 | 62.088 | 25.377 | 3.268 / 4.546 |
| 4 | `EDITED4` | measured | `B_then_A` | 49.162 | 86.203 | +37.041 | 1.753× | 24.047 | 4.910 | 25.115 | 61.517 | 24.663 | 3.318 / 4.638 |
| 5 | `EDITED5` | measured | `A_then_B` | 49.817 | 86.414 | +36.597 | 1.735× | 24.736 | 5.252 | 25.081 | 61.689 | 24.630 | 3.274 / 4.559 |
| 6 | `EDITED6` | measured | `B_then_A` | 48.890 | 86.414 | +37.523 | 1.768× | 23.930 | 4.893 | 24.960 | 61.635 | 24.757 | 3.257 / 4.646 |
| 7 | `EDITED7` | measured | `A_then_B` | 48.866 | 86.607 | +37.742 | 1.772× | 23.634 | 4.937 | 25.231 | 61.756 | 24.748 | 3.325 / 4.711 |
| 8 | `EDITED8` | measured | `B_then_A` | 48.822 | 86.636 | +37.814 | 1.775× | 24.129 | 4.942 | 24.693 | 61.684 | 24.932 | 3.512 / 5.141 |
| 9 | `EDITED9` | measured | `A_then_B` | 49.042 | 86.441 | +37.399 | 1.763× | 23.630 | 4.796 | 25.412 | 61.618 | 24.723 | 3.264 / 4.584 |

Exact integer nanosecond rows and all individual phase columns are in `primary/rows.tsv` and `primary/rows-raw-append.log`. Per-row `wall_ns − phase_sum_ns` residuals are nonnegative `18–35 ns` across all 18 arm executions, reflecting only the timer read between `wall` and `t0`.

### Subphase decomposition, order counterbalance, and separate Arm A completion (measured pairs 3–9)

Phases partition each arm's continuous wall; individual phase medians are reported for diagnosis and are never summed to claim a wall:

- **Arm A (`latex-rs`) engine-side pre-render block (`write` + `request` + `admission` + `instantiate` + `continue` + `staged_capture` + `extra_clone` + `export_pdf`)**:
  - Grouped median `23.930 ms` (mean `23.976 ms`, range `23.630–24.736 ms`).
  - Individual phase medians: `write` `0.022 ms`, `request` `0.004 ms`, `admission` `1.029 ms`, `instantiate` `2.927 ms`, `continue` (to shipped page 2) `8.465 ms`, `staged_capture` `3.586 ms`, `extra_clone` `2.861 ms`, **`export_pdf` (one-page preview export + sync + clone drop) `4.937 ms`** (range `4.796–5.252 ms`).
- **Arm B (`pdfTeX`) fresh-process compile-only (`b_pdftex_compile`)**:
  - Median **`61.684 ms`** (mean `61.713 ms`, range `61.517–62.088 ms`); live `main.tex` write median `0.096 ms`.
- **Shared P6 rasterization + bounded capture + strict P6 parse/RGBA conversion**:
  - Arm A (`-f 1 -l 1` on one-page preview PDF): grouped median `25.115 ms` (mean `25.299 ms`, range `24.693–26.599 ms`; `render_capture` median `19.050 ms`, `parse_convert` median `6.017 ms`).
  - Arm B (`-f 2 -l 2` on complete 3-page PDF): grouped median `24.748 ms` (mean `24.833 ms`, range `24.630–25.377 ms`; `render_capture` median `18.773 ms`, `parse_convert` median `5.994 ms`).
  - Paired `B − A` raster+parse median `-0.452 ms` (mean `-0.466 ms`, range `-1.222` to `+0.239 ms`), confirming virtually identical renderer/decoder cost across both arms with zero subprocess skew.
- **Counterbalanced order subsets**:
  - `A_then_B` (pairs 3, 5, 7, 9; n = 4): A median `49.429 ms`, B median `86.524 ms`, paired `B − A` median `+37.319 ms`.
  - `B_then_A` (pairs 4, 6, 8; n = 3): A median `48.890 ms`, B median `86.414 ms`, paired `B − A` median `+37.523 ms`.
  - Order shift on paired `B − A` median is `0.204 ms`.
- **Separate Arm A post-preview completion (outside interactive bitmap wall, NOT summed into headline wall)**:
  - Same-owner tail continuation to page 3 (`a_tail_continue`): median `3.274 ms` (mean `3.317 ms`, range `3.257–3.512 ms`).
  - Same-owner commit (`a_tail_commit`): median `4.638 ms` (mean `4.689 ms`, range `4.546–5.141 ms`).
  - Combined post-preview finish (`a_tail_continue + a_tail_commit`): median `7.903 ms` (mean `8.006 ms`, range `7.814–8.653 ms`).
  - Separate informational context (not the preview-ready wall): per-pair `a_wall + a_tail_finish` has median `57.118 ms` (range `56.793–58.141 ms`), leaving a per-pair margin of `+29.424 ms` median (range `+28.764` to `+29.705 ms`) below Arm B's `86.441 ms` edit-to-bitmap wall even if durable 3-page publication is included.

## Experimental protocol, pins, and correctness verification

- **Pinned executables & formats (verified before mutation, inside the campaign predeclaration, and rehashed after completion)**:
  - `latex-rs` genuine format: `/home/philip/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt` (`11,326,570` B, SHA-256 `a527f09a4bfdee2c0bcd1457912932d1ccbda9d9ec64d3481dd37c91fa78eaea`, unchanged, never rebuilt).
  - `pdfTeX` executable: `/home/philip/.TinyTeX/bin/x86_64-linux/pdftex` (`2,405,736` B, SHA-256 `1c5ff71156ee990c3a18402cf06d3671ecf748bd84fb3983dbd5d62b600bc40b`, `pdfTeX 3.141592653-2.6-1.40.29 (TeX Live 2026)`).
  - `pdfTeX` format: `/home/philip/.TinyTeX/texmf-var/web2c/pdftex/pdflatex.fmt` (`2,314,253` B, SHA-256 `4fb197f633d4b0924776913d11f87e29db1713d37e97b28e764d1e7c01260946`, unchanged, never rebuilt).
  - Renderer/inspection tools: `/usr/bin/pdftoppm` `25.03.0` (`6c315e59...`), `/usr/bin/pdftotext` `25.03.0` (`451784e2...`), `/usr/bin/pdfinfo` `25.03.0` (`5ca99a66...`).
- **Fixture & independent warmed chains**:
  - Same accepted three-page `article` (`source_sha256 = 59292b0e...`), `loom.png` (`c0e573b8...`), `embedded.pdf` (`806c35be...`), and nine edited markers (`EDITED1`..`EDITED9`) as `docs/trial/live-paired-raster-2026-12-05`.
  - Independent directories (`run-a` for `latex-rs`, `run-b` for `pdfTeX`) verified to hold identical `main.tex`, `loom.png`, and `embedded.pdf` bytes on distinct inodes before every pair (`primary/prepass-{a,b}-*-inventory.tsv`).
  - Each engine ran 2 warm baseline passes to settle its own aux plus 1 untimed P0 pass (warm page caches, zero artificial startup sleep). Both engines settled independently to the exact same 373-byte `main.aux` (`a01076693f4c1baade7bca37f872169f7d94d0d156e5ef118ce4eeb4655fff0a`), which remained byte-stable through P0 and all 9 edits.
  - Arm B `pdfTeX` invocation: `-progname=pdflatex -interaction=batchmode -halt-on-error -no-shell-escape -fmt=/home/philip/.TinyTeX/texmf-var/web2c/pdftex/pdflatex.fmt -jobname=main main.tex` with reproducible environment `SOURCE_DATE_EPOCH=946684800 FORCE_SOURCE_DATE=1 TZ=UTC LC_ALL=C LANG=C TMPDIR=/var/tmp`. Full `pdftex` terminal stdout, stderr, `main.log`, `main.aux`, `main.pdf`, exit code (`0`), `!` error count (`0`), warning count (`0` on warm pass 2, P0, and all 9 edits), and page count (`3`) preserved for every pass (`primary/pdftex-warm/`, `primary/pdftex-outputs/`).
- **Cross-engine parity & repository strict gate**:
  - All 9 pairs achieved exact 150-DPI P6 (`6,530,159` B, 17-byte header `P6\n1241 1754\n255\n`) and 8-bit RGBA (`8,706,856` B, `1241×1754`, alpha 255) byte equality across Arm A preview, Arm B `pdfTeX` physical page 2, and Arm A clean oracle physical page 2 (`diff_pixels_a_b = 0`, `max_channel_diff_a_b = 0`, `mean_abs_channel_diff_a_b = 0.000000`).
  - Untimed repository strict gate (`scripts/pdf-verify.py`, checking page count, MediaBox, whitespace-normalized decompressed content streams, and 144-DPI PyMuPDF RGB rasters on all 3 pages) passed (`rc=0`) between Arm A's complete 3-page PDF and Arm B's complete 3-page `pdfTeX` PDF on **P0 and all 9 pairs (`10/10`)** (`primary/strict-gate-pdf-verify.txt`).
  - Complete edited markers (`Selected page two EDITEDk text A B a.`) and resolved cross-reference (`Ref 1`) verified via `pdftotext` on Arm A's 1-page preview (with page 1 and page 3 text absent), Arm A's 3-page oracle physical page 2, and Arm B's 3-page `pdfTeX` physical page 2 across all 9 pairs.
  - Pair 9's Arm A preview PDF (`7eeee7d5...`) and both arms' RGBA (`03c57b1e...`) match the accepted 2026-11-18 and 2026-12-05 edit-9 artifacts bit-for-bit.
- **Arm A (`latex-rs`) internal oracle & continuity checks**:
  - `FieldSensitive` observation + `ContinuityPolicy::Enabled` + fixed clock `946684800s/0us`, unchanged `snapshot_staged_replacement`, `deep_clone_vm`, and PDF finalizer.
  - Same-owner commit matched independent prepass clean oracles (`oracle0-a`, `oracle1-a`..`oracle9-a`) on `assert_same_pass` (artifacts, durable bytes, terminal, status), durable PDF bytes, published name union (no preview path/name), byte-stable aux, head/epoch progression (`1→10`, `generation = 0`), branch-token continuity seal binding, and immutable `EndPreamble` checkpoint `C` (`fe3d1df92895c54f`) + staged snapshots.
- **Runtime affinity, load, and interference**:
  - Executed serially under `taskset -c 3` with `--test-threads=1`. Verified in-process via `sched_getaffinity`, `sched_getcpu`, `/proc/self/status` `Cpus_allowed_list`, `/proc/loadavg`, and `/proc/<pid>/comm` scan at start, before/after every pair, and at end (`[3]`, `running_cpu=3`, `cpus_allowed_list=3`, `load1 = 0.92–0.93 <= 2.0`, `competing_procs = NONE` across all 20 checkpoints in `primary/affinity-load.tsv`). `VmRSS` settled at `132,796–154,788 kB` and `VmHWM` plateaued at `184,188 kB` from pair 6 through pair 9.

## Driver, subprocess, and failure-retention hardening (gaps fixed from prior run)

All gaps noted in `docs/trial/live-paired-raster-2026-12-05/{ROOT-ASSESSMENT,INDEPENDENT-REVIEW}.md` were fixed and verified before timing:

1. **Arming restore trap safely & failing on restore error (`commands/run-experiment.sh`)**: Pre-mutation checks (exact expected HEAD `ea42b346...`, crates tree `475c6a7c...`, zero protected diff vs. `41cc4554...`, clean `git status`/`diff`/`diff --cached`, zero competing compilers via exact `pgrep -xa`, patch `--check`, all 6 pin SHA-256s, and `pre_mutation` storage gate) all execute **before** `trap restore EXIT` is armed (immediately prior to `git apply`). On exit, `restore()` checks every restoration command's return code and verifies post-restore HEAD, crates tree, empty status/diff/cached-diff, zero protected diff, and removal of the temporary test file; any failure logs `RESTORE_VERIFICATION=FAILED` and forces a nonzero exit. Failing test exit codes are never masked by post-test storage logging.
2. **Checked bounded failure-byte retention before refusal (`controls/CONTROLS-RESULT.txt`, `controls/control-*-retention/REFUSAL-capture-or-parse.txt`)**: Capture overrun, timeout, nonzero exit, P6 parse errors, and pixel/dimension/alpha mismatches preserve raw bytes **before** refusal, tagging complete captures (`raw-complete.ppm`, `capture_completeness=COMPLETE`) separately from capped prefixes (`raw-truncated-prefix.ppm`, `capture_completeness=TRUNCATED_PREFIX_AT_BOUND`, `capture_limit_bytes=...`), and verifying every saved file by readback byte equality and SHA-256 (`write_and_verify` / `copy_and_verify`, no ignored write errors). Both retention paths are exercised directly in `live_paired_pdftex_controls`.
3. **Concurrent bounded stdout/stderr + explicit subprocess deadlines without arm skew**: Both renderer arms invoke the identical single-threaded non-blocking `poll(2)` runner `run_command_bounded_deadline` (`pdftoppm`: stdout capped at `6,530,206` B with immediate kill + prefix return on overrun, stderr capped at `65,536` B with drain-after-cap to prevent pipe-full deadlock, monotonic deadline `30,000 ms`; `pdftex`: stdout/stderr each capped at `65,536` B, monotonic deadline `60,000 ms`). Controls directly verified concurrent 96 KiB stderr flood + stdout completion without deadlock (`stderr_len=65536 truncated=true`) and 150 ms deadline termination (`actual_elapsed_ms=151`).
   - *Documented limits*: The 1 Hz `build-space-trace.tsv` logs rather than aborts mid-link; compiler concurrency is verified at pre-mutation and at all 20 in-process campaign checkpoints rather than via a host-wide OS lock; P6 strict header grammar and fixture bounds (`1241×1754`, `6,530,206` B) are scoped to this pinned Poppler/article fixture.

## Process, build, storage, and development runs

- **Single clean run (`run-20261205T081829Z`)**: Zero failed development runs occurred; the first release build succeeded with zero `lrs-vm` warnings (only the 2 pre-existing `vendor/lopdf` warnings) and both tests passed on their first invocation.
- **Build & frozen helper**: Built strictly serially via `CARGO_INCREMENTAL=0 CARGO_TARGET_DIR=/var/tmp/hyperref-canonical-role-2026-11-15/target TMPDIR=/var/tmp cargo test -p lrs-vm --lib --release --no-run -j1 --message-format=json-render-diagnostics`. Helper frozen BEFORE execution (`11,000,368` B, SHA-256 `42c71825...`, `542` `--list` names: `540` base + `2` new), re-hashed before each exact test invocation (`1 passed; 541 filtered out` each).
- **Storage gates (`commands/storage-stage-gates.tsv`, `STORAGE.txt`)**: All 7 stage gates passed with large margins (`6,015,340,544` B pre-mutation and `6,014,980,096` B pre-build vs. `5,368,709,120` B first-build floor; observed 1 Hz build min `5,991,284,736` B, peak drop `23,695,360` B; post-run free `5,871,259,648` B vs. `3,745,513,472` B later-stage floor and `1,610,612,736` B hard stop; raw evidence tree `146 MiB` across `289` files). Zero cleanup or cache eviction performed.

## Scope and boundaries

- Single host (Intel i5-1135G7), single accepted three-page `article` fixture, single edit location (`EDITED1`..`EDITED9`), 150 DPI, `n = 7` measured pairs after 2 warmups, serial CPU3.
- Measures interactive edit-to-decoded-RGBA latency (with `latex-rs` post-preview finish/commit and `pdfTeX` compile-only reported separately); excludes UI/client display, cancellation, full-document multi-pass cold builds, and other corpora.
- Full test suite (`540` base tests filtered out), corpus runs, and format builds were not run.
- No production source changes retained; local docs-only commit only (no PR, push, or automatic next stage).
