# Evidence Audit — Interrupted 2026-11-18 Lossless Raster Transport Experiment

Audit UTC: `2026-12-05T04:00:09Z` (observed via `verify-audit.py`).
Audit base commit: `ba38abebe3ef4003ed335dcc8fec455e8ecfa14e` on isolated branch
`t3/audit-raster-transport-evidence`.
Protected engine/crates state: exact match to accepted
`41cc4554d22dbd793dc1fecab4f939ceb37da9df` / `crates` tree
`475c6a7c95fa465717e14f961f71ddf933defe3e` (0 bytes protected diff across
`crates`, `legacy`, `src` in both this audit worktree and the untouched original
experiment worktree `/home/philip/.t3/worktrees/latex-rs/t3-2087aee5-06d43f0cefd0133e`,
branch `t3/research-pdf-raster-transport-cost`, HEAD
`6b50acedc40c1da2b2bc39d9c284043d64d54da2`).

This is a **read-only evidence audit and docs-only packet** of the already
executed, interrupted November 18 raster transport experiment. No build, timing
rerun, helper execution, renderer invocation, cleanup, manager/root-plan edit,
push, PR, source GO, or next-stage launch was performed. Originals in
`docs/trial/raster-transport-blocked-2026-11-18`,
`/var/tmp/lrs-raster-transport-root-preservation-2026-11-18T1214Z`, and
`/var/tmp/lrs-raster-transport-2026-11-18` were preserved untouched.

---

## 1. Executive Disposition: Technical Interpretability vs. Process Violations

**Verdict: Technically interpretable within its narrow fixed-PDF-to-decoded-bitmap
scope, with material process/governance violations that give root valid grounds
to reject clean-process acceptance.**

1. **Confirmed process violations and documentation/logging gaps (do not waive):**
   - **First-build storage floor violation (hard process failure):** At
     `2026-11-18T12:05:16Z` (`storage-stage-gates.tsv`), `/var/tmp` free space
     was `4,610,686,976 B` (~4.294 GiB) before the campaign's first (and only)
     release build. `ROOT-RASTER-TRANSPORT-PLAN.md` mandated
     `first >= 4 GiB + realistic peak/outputs (at least 500 MB)`
     (`4,794,967,296 B` at decimal 500 MB; `4,819,255,296 B` at binary 500 MiB,
     recorded by the child itself as `strict_reference=4819255296`) and
     explicitly prohibited reinterpreting floors. The child fell short by
     `184,280,320 B` (vs 4 GiB + 500 MB) / `208,568,320 B` (vs 4 GiB + 500 MiB)
     and improperly substituted the later-stage floor (`3,745,513,472 B` = 3 GiB
     + 500 MiB) instead of stopping and preserving WIP.
   - **Lost initial failed-build log:** `commands/failed-dev-commands.txt`
     reports that a `12:05:33Z` release-build attempt failed with
     `cargo: command not found` (exit 127) because `PATH` omitted `~/.cargo/bin`,
     and that its empty log file was overwritten at `12:05:43Z` by the successful
     build (`commands/cargo-release-build.log`). That failure is therefore an
     unverified self-report with no preserved raw log.
   - **Missing renderer help/version pins claimed in notes:**
     `dev-argcheck/DEV-ARGCHECK-FACTS.txt` states `"Full help saved in this
     packet as pdftoppm-help.txt"`, and both `PREDECLARED.txt` files claim
     `renderer_version=25.03.0 (verified by the driver, recorded in pins)`.
     Neither `pdftoppm-help.txt` nor any driver `pdftoppm -v` invocation exists
     in the raw artifacts (packaging was interrupted when OpenCode Go reached its monthly limit).
   - **Minor factual inaccuracies in preserved child notes:**
     - `DEV-ARGCHECK-FACTS.txt` line 19 states `-.ppm` was overwritten by
       "check 3 below", whereas item 5 (`12:01:00.945Z`, probe PDF with `-`
       prefix) actually overwrote `-.ppm` (matching `dev-stdout-probe.ppm`,
       `ab17ca89...`, 6,311,267 B; check 3 wrote `dev-stdout3.ppm`, primary PDF,
       at `11:58:31.652Z`).
     - `commands/failed-dev-commands.txt` line 13 says "four untimed pdftoppm
       invocations" whereas `dev-argcheck/` contains five stderr/output sets and
       `DEV-ARGCHECK-FACTS.txt` enumerates five checks.
   - **Stale intent-to-add index entry left by restore trap:** `driver.sh`'s
     `restore()` ran `git checkout -- crates/lrs-vm/src/session/mod.rs` and
     `rm -f crates/lrs-vm/src/session/raster_transport_tests.rs` without
     un-staging the `git add -N` intent-to-add entry (`restore-trap.log` records
     `[ D crates/lrs-vm/src/session/raster_transport_tests.rs]`,
     `protected_diff_bytes_vs_41cc=0`). Root separately recorded and cleared
     only that stale index entry (`index-entry-before.txt`, `status-before.txt`,
     `status-after.txt`).

2. **Why the retained fixed-PDF timing measurements remain technically
   interpretable (subject to the disclosures above):**
   - The recorded free-space endpoints were above the `1.5 GiB`
     (`1,610,612,736 B`) hard stop: `4,571,774,976 B` before runs and
     `4,520,587,264 B` after runs (`~51 MB` delta; root measured
     `4,517,662,720 B` at `12:14Z`). There is no observed output corruption. The driver recorded endpoints without
     enforcing a per-invocation floor. Its restore trap covered the post-build
     driver. Clean pre-mutation checks and build-stage restore coverage are undocumented.
   - All 67/67 raw artifacts (`RAW-MANIFEST.sha256`) and 18/18 blocked-packet
     artifacts (`MANIFEST.sha256`) verify cleanly with zero missing or extra
     files.
   - The frozen release binary matches the canonical target executable byte for
     byte (`2e07e229...`, 10,736,768 B), was frozen (`12:13:20.545Z`) with its
     543-name test list (`12:13:20.582Z`) before the first retained test predeclaration. The driver hashed the helper
     once before the three invocations. Applying the patch from `6b50aced` in
     a temporary directory reproduces the recorded patched-file hashes.
   - Independent five-way pixel verification confirms exact RGBA equality (all
     alpha bytes `255`) between Route A and Route B for both fixed inputs, and
     filesystem mtimes independently corroborate counterbalanced `A_then_B` /
     `B_then_A` execution order.
   - On both inputs, Route B's paired wall reduction (`-76.744 ms` / `3.72x` on
     `primary_edit9`; `-346.781 ms` / `8.74x` on `probe_page27`) exceeds the observed 0.821 ms and 1.744 ms shifts in the paired median by run order.
     The underlying cause of the order association was not measured.

**Grounds to reject vs. accept with annotations:** Root may legitimately
**reject** this run on governance grounds alone (the explicit first-build floor
reinterpretation plus lost initial cargo log and missing help/version pins). If
root instead treats the technical measurement as decision-grade evidence for a
subsequent end-to-end experiment, any reference to these numbers MUST carry the
process-violation disclosure and MUST NOT describe the November 18 run as clean
or process-compliant.

---

## 2. Provenance, Manifest Verification, and Evidentiary Limits

### 2.1 What is Independently Proved

| Artifact / Pin | Verified Fact |
|---|---|
| Fixed input `primary_edit9` | `/var/tmp/lrs-preview-latency-2026-11-18-1056/primary/preview/preview-9.pdf`, `57,374 B`, SHA256 `7eeee7d5fd631601019aabe708948d3a9880692ddb6ae9bf533583450b528ff3`; byte-identical to accepted `docs/trial/edited-page-preview-latency-2026-11-18/primary/preview/preview-9.pdf`; 1 page A4 (`595.276 x 841.89 pts`). |
| Fixed input `probe_page27` | `/var/tmp/lrs-preview-latency-2026-11-18-1056/probe/probe-preview.pdf`, `389,401 B`, SHA256 `a45155b8afe79c6d1d041b5a05705fe2c59bce5f119bea5486a4f132410c657f`; byte-identical to accepted `docs/trial/edited-page-preview-latency-2026-11-18/probe/probe-preview.pdf`; 1 page letter (`612 x 792 pts`). |
| Built tree identity | Local base `6b50acedc40c1da2b2bc39d9c284043d64d54da2` (`crates` = `475c6a7c...`, 0 B protected diff vs `41cc4554`) PLUS `commands/temporary-cfgtest.patch` (`43,287 B`, SHA256 `1a129dff5bec2cded2e694a86d52d51147ea68bce9f406f9d2a55ad45853908e`, 2 files, all `#[cfg(test)]`). Temporary-directory reconstruction reproduces both `commands/worktree-patched-file-sha256.txt` digests (`mod.rs` `f95b4dca...`, `raster_transport_tests.rs` `4d92e012...`). |
| Copied Route A helpers | `render_page`, `decode_png_rgba`, `assert_bitmaps_equal`, and `pdf_text` in `temporary-cfgtest.patch` are character-for-character identical to accepted `docs/trial/edited-page-preview-latency-2026-11-18/commands/temporary-cfgtest.patch`. |
| Frozen release helper | `/var/tmp/lrs-raster-transport-2026-11-18/commands/frozen/lrs_vm-raster-transport-release`, `10,736,768 B`, SHA256 `2e07e229a32af4c89661a562dceca6a0dfdc277fba8c41c15a7d1db90424f20c`, mtime `2026-11-18T12:13:20.545Z`. Byte-identical to canonical target output `/var/tmp/hyperref-canonical-role-2026-11-15/target/release/deps/lrs_vm-2e9ad020dd81c7a8` (mtime `12:13:05.426Z`, listed in `cargo-release-build.log:98`). Read-only binary scan confirms embedded test names, `LRS_TRANSPORT_PROOF`, P6 parser error strings, input PDF SHA256 constants, and both text markers. |
| Test list (`543` names) | `commands/frozen/test-list.txt` (`12:13:20.582Z`) has exactly `543` `: test` lines = exact `540` base `lrs-vm` tests from the accepted helper plus `3` new `session::raster_transport_tests::*` tests. |
| Manifests & preservation | `docs/trial/raster-transport-blocked-2026-11-18/MANIFEST.sha256` passes `18/18`; `RAW-MANIFEST.sha256` passes `67/67` against `/var/tmp/lrs-raster-transport-2026-11-18` (exact file count `67`); preservation bundle matches blocked docs byte-for-byte (excluding `README.md`/`MANIFEST.sha256`). |
| Host renderer package | Read-only `dpkg-query` reports `poppler-utils 25.03.0-10ubuntu0.2`; `/usr/bin/pdftoppm` (`39,592 B`) has mtime `2026-06-05`, predating the Nov 18 run (zero `pdftoppm` invocation in this audit). |

### 2.2 What Cannot Be Proved From Retained Evidence

1. **No binary-from-source reproducibility build:** Rebuilding is prohibited by
   audit rules. Patch reconstruction, canonical-target hash match, build-log
   executable path, mtime ordering (`patch 12:05:21Z -> build 12:13:05Z ->
   freeze 12:13:20Z -> retained test records 12:13:44-49Z`), test list, and embedded binary
   literals provide strong provenance, but do not cryptographically prove no
   transient edit existed during the build window.
2. **Exact `cargo` CLI flags and environment variables:** `cargo-release-build.log`
   proves the canonical target path, `release [optimized]` profile, 7m 21s wall
   duration, and that 20 executable paths were printed, but does **not** record the shell command line or
   verify `CARGO_INCREMENTAL=0`, `-j1`, `TMPDIR=/var/tmp`, or absence of
   competing host processes during compilation.
3. **Lost `12:05:33Z` `cargo: command not found` log:** Overwritten at
   `12:05:43Z`; cannot be independently verified beyond `failed-dev-commands.txt`.
4. **Driver-side `pdftoppm` version/help verification on 2026-11-18:** `driver.sh`
   never invokes `pdftoppm -v`, and `pdftoppm-help.txt` is absent. Version
   `25.03.0` is corroborated by `dpkg-query` and binary mtime, not by a saved
   Nov 18 driver pin.
5. **Runtime CPU affinity and background host load:** `taskset -c 3` is present
   in `driver.sh` (lines 32, 39, 46), but the test binary did not log
   `sched_getaffinity`, and host CPU/IO load during `12:13:44-49Z` is unrecorded.
6. **Non-retained intermediate PPM/RGBA bytes for pairs 1-8:** All 18 per-pair
   PNG files (`render/pair-01-a.png`..`pair-09-a.png` x 2) are retained and
   independently hashed on disk, whereas PPM and raw RGBA buffers were written
   only for representative pair 9 (content-addressed per the plan). Identity of
   pairs 1-8 PPM/RGBA bytes therefore relies on executed in-process assertions
   and per-row SHA256 digests recorded in `rows.tsv` and `content-address.tsv`.
7. **Original primary bytes of `dev-argcheck/-.ppm`:** Overwritten by check 5
   with the probe image (`12:01:00.945Z`); only the zero-byte `dev-stdout.ppm`
   (`11:58:21.749Z`) survives from check 1.

---

## 3. Timing Boundaries, Flags, Pairing, and Order Analysis

### 3.1 Wall Boundaries and Flags

- **Route A (`run_arm_a`, `temporary-cfgtest.patch:388-402`):**
  `wall = Instant::now()`, `t0 = Instant::now()`,
  `render_page(pdf, 1, png)` invoking
  `/usr/bin/pdftoppm -png -r 150 -f 1 -l 1 -singlefile <pdf> <fresh-stem>`,
  `t1`, `decode_png_rgba(png)` (`std::fs::read` + `crate::pdf::image::parse_image`
  + `crate::pdf::image::decode_png` [zlib inflate + scanline unfilter + `Vec<u16>`
  unpack in `crates/lrs-vm/src/pdf/image.rs:1007-1060`] + RGB-to-RGBA `Vec<u8>`
  with alpha `255`), `t2`.
- **Route B (`run_arm_b`, `temporary-cfgtest.patch:406-420`):**
  `wall = Instant::now()`, `t0 = Instant::now()`,
  `render_ppm_stdout(pdf)` invoking
  `/usr/bin/pdftoppm -r 150 -f 1 -l 1 -singlefile <pdf>` (prefix omitted so
  Poppler writes binary P6 to stdout, captured via `Command::output()`), `t1`,
  `parse_p6_rgba(&ppm)` (strict P6 header validation + exact byte-count check +
  RGB-to-RGBA `Vec<u8>` with alpha `255`), `t2`.
- **No work moved outside timers:** All required process launch/wait, output
  transport, parsing/decoding, and RGBA allocation/conversion run inside
  `[wall, t2]`. SHA256 hashing, equality/alpha assertions, `pdftotext`,
  `rows.tsv`/`rows-raw-append.log`/`facts.txt`, and representative file writes
  execute strictly outside timers.
- **Reconciliation:** `rows.tsv` records `wall - (phase1 + phase2)` with exact
  sign (`a_wall_minus_phases_ns`: `19-48 ns` primary, `18-51 ns` probe;
  `b_wall_minus_phases_ns`: `19-36 ns` primary, `18-26 ns` probe). All 18 rows
  reconcile exactly and match the data lines of `rows-raw-append.log`. Both
  serializations came from the same in-memory row formatter.

### 3.2 Sample Completeness, Counterbalancing, and Independent Mtime Corroboration

- Both inputs executed **9 pairs total** (`pair 1-2` warmups `measured=false`,
  `pair 3-9` measured `measured=true`, `n=7`), with no discards, retries, or threshold rescue in the retained record.
- Counterbalanced order: odd pairs (`1, 3, 5, 7, 9`) ran `A_then_B`; even pairs
  (`2, 4, 6, 8`) ran `B_then_A` (`4 A_then_B` and `3 B_then_A` in the 7 measured
  pairs).
- **Independent filesystem mtime corroboration:** Consecutive PNG modification
  intervals `mtime(pair k+1) - mtime(pair k)` strictly alternate:
  - `primary_edit9`: odd-to-even gaps `176-185 ms` (`B + B + A_render`),
    even-to-odd gaps `124-126 ms` (`A_decode + A_render`).
  - `probe_page27`: odd-to-even gaps `494-502 ms`, even-to-odd gaps
    `410-411 ms`.
  The A-side timestamps corroborate the declared order. They do not directly
  timestamp the B invocations.

### 3.3 Audited Measured Results (`n=7`, pairs 3-9, fixed-PDF-to-decoded-bitmap ONLY)

**Scope warning:** These timings measure **fixed-PDF-to-decoded-bitmap cost
only** (one host, CPU 3, warm cache, two already-frozen one-page PDFs, one
`pdftoppm 25.03.0` `-r 150` configuration). They exclude disk editing, source
request, admission, VM instantiation/continuation, staged capture, cloning, PDF
export/sync, same-owner commit, client transport, and UI rendering. **Do not
subtract these medians from the prior `131.439 ms` end-to-end wall median, and
do not assign the saving solely to PNG encoding or solely to PNG decoding** —
Route B changes transport, encoding, and decoding together.

#### Primary input: `primary_edit9` (`1241x1754`, A4, 28,776 B PNG vs 6,530,159 B PPM)

| Metric (measured `n=7`, pairs 3-9) | Min (ms) | Median (ms) | Mean (ms) | Max (ms) |
|---|---:|---:|---:|---:|
| Route A wall (`a_wall`) | 102.974 | **105.980** | 105.560 | 107.804 |
| Route B wall (`b_wall`) | 26.270 | **27.905** | 28.455 | 31.060 |
| **Paired delta (`b - a`)** | **-79.222** | **-76.744** | **-77.104** | **-75.414** |
| Route A phase 1 (`a_render`) | 86.335 | 86.482 | 86.546 | 87.003 |
| Route A phase 2 (`a_decode`) | 16.626 | 19.205 | 19.014 | 21.404 |
| Route B phase 1 (`b_render_capture`) | 19.009 | 21.117 | 21.137 | 23.274 |
| Route B phase 2 (`b_parse_convert`) | 6.615 | 7.749 | 7.318 | 7.838 |

- Per-pair wall speedup (`a_wall / b_wall`): min `3.47x`, median `3.72x`, max
  `3.96x` (reduction `71.19%-74.75%`, median `73.11%`).
- Warmups (retained, not in `n=7`): pair 1 (`A_then_B`) `109.752` vs `29.183 ms`
  (`-80.570 ms`); pair 2 (`B_then_A`) `110.377` vs `27.958 ms` (`-82.419 ms`).

#### Probe input: `probe_page27` (`1275x1650`, letter, 403,953 B PNG vs 6,311,267 B PPM)

| Metric (measured `n=7`, pairs 3-9) | Min (ms) | Median (ms) | Mean (ms) | Max (ms) |
|---|---:|---:|---:|---:|
| Route A wall (`a_wall`) | 388.466 | **390.650** | 391.028 | 393.477 |
| Route B wall (`b_wall`) | 42.385 | **44.554** | 44.723 | 46.370 |
| **Paired delta (`b - a`)** | **-348.405** | **-346.781** | **-346.305** | **-344.019** |
| Route A phase 1 (`a_render`) | 368.753 | 369.131 | 369.148 | 369.659 |
| Route A phase 2 (`a_decode`) | 19.203 | 21.897 | 21.880 | 24.459 |
| Route B phase 1 (`b_render_capture`) | 35.902 | 37.837 | 37.636 | 38.897 |
| Route B phase 2 (`b_parse_convert`) | 6.459 | 7.473 | 7.087 | 7.551 |

- Per-pair wall speedup (`a_wall / b_wall`): min `8.49x`, median `8.74x`, max
  `9.18x` (reduction `88.22%-89.11%`, median `88.56%`).
- Warmups (retained, not in `n=7`): pair 1 (`A_then_B`) `393.471` vs `46.451 ms`
  (`-347.020 ms`); pair 2 (`B_then_A`) `394.096` vs `44.650 ms` (`-349.446 ms`).

#### Observed order-correlated clustering and memory retention note

Both inputs exhibit a small bimodal cluster correlated with pair order:
- `primary_edit9`: `A_then_B` (`n=4`) medians `a_wall=103.388` (`a_decode=16.646`),
  `b_wall=27.245` (`b_parse=6.723`), `b-a=-76.214 ms`; `B_then_A` (`n=3`) medians
  `a_wall=107.755` (`a_decode=21.321`), `b_wall=30.593` (`b_parse=7.790`),
  `b-a=-77.035 ms`.
- `probe_page27`: `A_then_B` (`n=4`) medians `a_wall=388.869` (`a_decode=19.602`),
  `b_wall=44.194` (`b_parse=6.543`), `b-a=-345.363 ms`; `B_then_A` (`n=3`) medians
  `a_wall=393.433` (`a_decode=24.302`), `b_wall=46.336` (`b_parse=7.538`),
  `b-a=-347.107 ms`.

Note also that `run_transport_campaign` retains all 9 `ppms`, `a_rgbas`, and
`b_rgbas` vectors in memory across the loop (`~210 MB` accumulated per campaign)
rather than dropping them between pairs. The order-related shift in `b - a` is
`< 2 ms` (`~1-2%` of the effect on primary and `< 0.6%` on probe) and does not
alter the qualitative conclusion; the cause of the decode/parse cluster is not
inferred here without targeted instrumentation.

---

## 4. Strict P6 Parsing, Independent Pixel Equality, Text Markers, and Row Refs

1. **Five-way independent pixel equality (both inputs):**
   Using Pillow (`PIL.Image`) and an independent Python P6 parser in
   `verify-audit.py`, the following five RGBA byte streams are **byte-for-byte
   identical** with **100% alpha = 255** and exact full byte counts:
   (1) Pillow decode of retained `render/pair-09-a.png`,
   (2) Pillow decode of retained `ppm-representative-pair-09.ppm`,
   (3) independent Python strict-P6 parse of `ppm-representative-pair-09.ppm`,
   (4) retained `rgba-representative-a-pair-09.bin`, and
   (5) retained `rgba-representative-b-pair-09.bin`.
   - `primary_edit9`: `1241x1754`, `8,706,856 B`, RGBA SHA256
     `03c57b1e27255f606912cf13b02bdae430eff7c558a6f7f4004b5d59ca5b26bc`, PPM
     header `b'P6\n1241 1754\n255\n'` (17 B) + `6,530,142 B` RGB = `6,530,159 B`.
     All 9 PNGs match accepted `preview-9.png` (`b17c8472...`).
   - `probe_page27`: `1275x1650`, `8,415,000 B`, RGBA SHA256
     `2313d4d57d68e9e789742460fc66d04896de17c53aa8de939371866da88332d1` (matching
     the accepted `INDEPENDENT-REVIEW.md` page-27 RGBA digest), PPM header
     `b'P6\n1275 1650\n255\n'` (17 B) + `6,311,250 B` RGB = `6,311,267 B`. All 9
     PNGs match accepted `probe-preview.png` (`0509e169...`).
2. **Complete text markers:** Independent `/usr/bin/pdftotext <pdf> -` and
   `/usr/bin/pdfinfo` match saved `input-text.txt` byte-for-byte on both inputs,
   confirming 1 page each and exact single occurrence of
   `"Selected page two EDITED9 text A B a."` (`primary_edit9`) and
   `"Edited suffix after the captured warm-aux first page."` (`probe_page27`).
3. **All retained row references:** All 18 `png-inventory.tsv` paths (9 + 9) and
   all 54 `content-address.tsv` references (9 x 3 x 2) exist on disk and match
   their recorded SHA256 digests and `rows.tsv` entries.
4. **Static audit of `parse_p6_rgba` (`temporary-cfgtest.patch:273-363`):**
   - Correctly enforces `"P6"`, single whitespace byte (`0x20|0x09|0x0A|0x0D|0x0C`)
     between tokens, checked decimal `u32` width/height (`>= 1`), `maxval == 255`,
     **exactly one** separator byte after maxval (so binary pixels starting with
     `0x0A`/`0x20`/`0x0D` are never consumed as header whitespace), checked `u64`
     `w * h * 3`, and exact raster length `actual == expected`.
   - Static hygiene notes: (a) stricter than generic Netpbm (rejects `#`
     comments, `0x0B` vertical tab, and multi-whitespace runs — appropriate here
     because no silent fallback or normalization occurs); (b) line 350-351 computes
     `width as usize * height as usize * 4` without `checked_mul` (safe on
     64-bit after `actual == expected`, but should use `checked_mul` if ever
     promoted beyond temporary test code); (c) line 614 asserts `pixels * 3 + 17`,
     which assumes a 17-byte header (true for 4-digit x 4-digit dimensions here,
     not general); (d) line 622 passes literal `"{label} pair {pair} pixels"`
     instead of `format!(...)` (cosmetic only; line 621 asserts equality first).

---

## 5. Executed Tests vs. Statically Inferred Coverage

- **Actually executed (3 of 543 names in frozen helper; serial `taskset -c 3`,
  one `--exact` test per invocation, `542 filtered out` each):**
  1. `session::raster_transport_tests::raster_transport_primary_edit9` (`ok`, `1.44s`)
  2. `session::raster_transport_tests::raster_transport_probe_page27` (`ok`, `4.14s`)
  3. `session::raster_transport_tests::raster_transport_parser_negative_controls`
     (`ok`, `0.02s`) — executed 14 negative cases (`wrong_magic_p5`,
     `wrong_magic_lowercase`, `magic_not_followed_by_whitespace`,
     `bad_width_nonnumeric`, `bad_height_nonnumeric`, `empty_width_token`,
     `unsupported_maxval_16bit`, `unsupported_maxval_zero`, `truncated_raster`,
     `trailing_extra_data`, `width_token_overflow`, `pixel_count_overflow`,
     `raster_two_bytes_short`, `zero_width`), 2 tiny positive controls
     (`binary_as_whitespace_preserved`, `positive_tiny`), and 1 representative
     PPM (`primary-out/ppm-representative-pair-09.ppm`).
- **NOT executed (statically inferred or uncovered):**
  - The `540` base `lrs-vm` tests were filtered out; the accepted
    `834/0/66/schema 33` suite was NOT rerun.
  - `probe-out/ppm-representative-pair-09.ppm` was NOT passed to
    `raster_transport_parser_negative_controls` (though parsed 9x in
    `raster_transport_probe_page27` and independently verified here).
  - Parser edge cases verified only statically by code reading (not executed in
    controls): `#` comment lines, zero height (`1 0`), truncated header before
    maxval, `0x0B` vertical tab, non-UTF8 magic bytes, and 32-bit `usize`
    overflow in `pixels * 4`.
  - No live TeX edit, VM/session/capture/export/commit pipeline, multi-page PDF,
    cold-cache, alternate DPI, or production API/UI code was executed.

---

## 6. Single Strongest Follow-Up (Not Executed)

### Recommended Follow-Up: Paired End-to-End Edit-to-Decoded-Bitmap Experiment

- **Why this is the strongest next step:** The audited fixed-PDF data already
  show a very large paired drop (`-76.744 ms` primary, `-346.781 ms` probe) with
  exact RGBA parity, and show that Route A's `pdftoppm -png` write/render phase
  (`86.5 ms` primary / `369.1 ms` probe) vs Route B's `pdftoppm` P6 stdout
  capture (`21.1 ms` / `37.8 ms`) accounts for most of the delta. What remains
  unproved is whether that gain actually materializes inside a **live
  continuous edit-to-decoded-bitmap pipeline** (source write through decoded
  RGBA, with unchanged admission, VM continuation, staged capture, export, and
  same-owner oracle commit) under clean process compliance.
- **Falsifiable question:** *On the accepted 3-page `article` fixture (edits 3-9
  after 2 warmups, serial CPU 3, warm cache, exact RGBA equality, byte-stable
  aux, and unchanged same-owner oracle commit, with strict first-build storage
  preflight >= 4 GiB + 500 MiB, saved `cargo` command/`pdftoppm -v`/`-h` pins,
  and per-pair buffer drops so memory does not accumulate across iterations),
  does switching preview raster transport from `pdftoppm -png` file + engine
  `decode_png` to `pdftoppm` binary P6 stdout + strict P6-to-RGBA reduce the
  fresh Route B median edit-to-RGBA wall to `<= 65 ms` and yield a median
  per-edit reduction of `>= 60 ms` against fresh Route A walls in the same
  campaign?* The historical `131.439 ms` wall is context. Use independent
  equivalent edit chains with one timed render per arm and track same-owner
  tail continuation and commit separately.
- **Alternatives (and why secondary):**
  1. *Clean-process fixed-PDF rerun only:* Appropriate **only** if root enforces
     a strict zero-waiver governance gate on the November 18 storage floor
     violation and lost cargo log before allowing any end-to-end step; fixes
     process provenance and pins `pdftoppm -v`/`-h` and `cargo` env/flags, but
     does not test end-to-end edit-to-bitmap latency.
  2. *Factor-isolation micro-benchmark* (e.g., `pdftoppm -png` stdout vs file,
     or swapping `decode_png` for a faster PNG decoder while keeping `-png`):
     Isolates libpng encode vs disk IO vs Rust inflate/unfilter, but `a_decode`
     is only `19-22 ms` total while `a_render - b_render_capture` is `~65 ms`
     (primary) and `~331 ms` (probe), so optimizing PNG decode alone cannot
     capture most of the observed reduction.
  3. *In-process PDF renderer / persistent renderer worker:* Targets the
     remaining `~28 ms` (primary) / `~45 ms` (probe) Route B cost (process spawn
     + PDF re-parse + Splash rasterization), but requires new dependencies or
     IPC/lifecycle architecture; premature before confirming the zero-dependency
     P6-stdout win end-to-end.

---

## 7. Reproducible Verification Commands

```bash
# 1. Run standalone verifier from a complete checkout. Patch reconstruction uses scratch files:
python3 docs/trial/raster-transport-evidence-audit-2026-12-05/verify-audit.py

# 2. Verify exact protected engine/crates state against accepted 41cc4554 / 475c6a7c:
git rev-parse HEAD:crates
git diff 41cc4554d22dbd793dc1fecab4f939ceb37da9df -- crates legacy src | wc -c

# 3. Verify self-excluded manifest inside a fresh git archive:
#    (see ARCHIVE-VERIFY.txt)
```
