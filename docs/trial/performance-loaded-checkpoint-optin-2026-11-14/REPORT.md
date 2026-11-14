# Opt-in loaded-checkpoint tracking: ordinary compilation cost removed

First actual UTC: **2026-11-14T12:01:53Z** (Saturday).  `docs/trial/MANAGER-NOTES.md`
and `docs/trial/PLAN.md` were read first.  The manager's 11:58:19Z check of
enabled/bound pause `75b3d8e5-e3ff-45ee-bf56-ee5278c612be` (manager
`c5ec5f34-3310-45d2-a5f1-ab3c9e8e6a47`, next Monday 2026-11-16T00:55Z) was
accepted as the hard stop.  No children, reviews, PR, new worktree, polling,
main-trial sibling push, manager-doc/PLAN edit, or format build.  This is one
coherent implementation+measurement delta.

## Result in one paragraph

Loaded-checkpoint provenance and raw-utility receipt tracking are now an
explicit crate-private VM initialization mode.  Ordinary `Vm::new` VMs never
canonicalise/hash the 11.3 MB format and never classify, canonicalise, hash or
deduplicate utility observations.  Against the reviewed pre-opt-in V6 release
(`c641df56…`), a paired fresh-process run (CPU 3, retained genuine schema-33
format `a527f09a…`, frozen flags, warm cache, two warmups, n=7 fixed / n=5
real, zero discarded samples) recovered the measured overhead: startup
54.170 → **47.701 ms** (−6.469 ms, 0.881×), hello 76.597 → **70.324 ms**
(−6.273 ms), long 184.803 → **176.687 ms** (−8.116 ms), gx 221.338 →
**212.602 ms** (−8.736 ms), and focused raw utilities 99.950 → **78.717 ms**
(−21.232 ms; 0.788×).  PDF bytes, full aux key union, fonts, CMaps, page
counts, raw-utility marker and status probe are unchanged.  The `\csname`
control remains an unexplained measured anomaly and is reported below rather
than claimed as fixed.

## Identities

| Item | Value |
|---|---|
| Base source | `61a2ba85f408a93e35b4ff7519d029aed78ad035` (docs commit on reviewed engine `e3b442f1d4c5ad3b2282b5bc0294fcb6e3a52109`; engine-tree diff to that source exit 0) |
| Final source | the commit containing this evidence directory; engine changes only in `crates/lrs-vm/src` |
| Pre-opt-in release | `/home/philip/.cache/latex-rs-build-tmp/perf-loaded-candidate-2026-11-14-target/release/lrs-vm`, 4,147,928 B, sha256 `c641df56353d4aed6966f26bd50f3651ddf91280892c5bbed98788e9cfc4a24f` (source `de04df1`, reviewed V6) |
| Opt-in release | `/home/philip/.cache/latex-rs-build-tmp/perf-loaded-optin-2026-11-14-target/release/lrs-vm`, 4,148,376 B, sha256 `bd33e191df828bf76a1c03ee9ca00140ce3922fe5ecf93e08dcc6561e72505f6` |
| Genuine format (reused, immutable) | `/home/philip/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt`, 11,326,570 B, sha256 `a527f09a4bfdee2c0bcd1457912932d1ccbda9d9ec64d3481dd37c91fa78eaea` |
| Third reference (not rebuilt) | pre-opt-in 00d release `7e09d135…`, prior report medians only; clearly cross-session, not a paired engine |
| Toolchain | rustc/cargo 1.99.1; release, `CARGO_INCREMENTAL=0`, `CARGO_BUILD_JOBS=1`, `TMPDIR=/var/tmp`, `SOURCE_DATE_EPOCH=946684800`, `--locked --offline` |

## Implementation contract

**Mode ownership.** `LoadedCheckpointTracking::{Disabled, Enabled}` is chosen
only by the VM constructor.  `Vm::new` (every production caller) selects
`Disabled`; `Vm::new_loaded_checkpoint_tracking` is crate-private and selects
`Enabled`.  There is deliberately no setter, CLI flag, environment variable
or public primitive, so tracking cannot be enabled after a format load, job,
executed prefix or observation.  A late-enable test therefore cannot exist by
construction; the ordinary capture path is exercised as a typed refusal
instead.

**Ordinary load.** `Vm::load_format` computes `LoadedFormatIdentity`
(canonical path, exact byte length, SHA-256, format ident/interaction) only in
tracked mode.  Ordinary mode leaves it `None` and does no `canonicalize` or
full-format hash.  `loaded_format_loaded` records any successful load, so a
tracked non-UTF load is not confused with “never loaded”, and ordinary
non-UTF loads retain their previous successful-execution behaviour.

**Ordinary utilities.** The four file-utility primitives branch on tracking
**before** `classify_raw_file_observation` and before constructing
`RawFileObservation`.  Ordinary mode does no canonicalisation, ownership
classification, result hashing, ledger append or dedup scan; the primitive
returns exactly the same bytes and errors.  `note_raw_file_observation` also
ignores recording on a disabled VM as defence in depth.

**Ledger lifecycle.** A successful format load clears the runtime receipt
ledger and preserves the construction-time policy.  The handler-table rebuild
now runs before the restored State is committed, so a load that fails before
commit leaves the previous State and ledger untouched.  A new VM starts with
an independent empty ledger.  Failed-load and successful-reset behaviour is
covered by `loaded_raw_observation_ledger_is_runtime_local_and_reset_by_format_load`.

**Fail-closed capture/resume.** V6 `validate_loaded_capture` and
`check_fresh_loaded_vm` reject a tracking-disabled VM with
`CheckpointError::TrackingDisabled` before reading source/history, hashing
files, opening append handles or creating output.  A tracked non-UTF format
load succeeds ordinarily but capture is refused with a specific
“no representable UTF-8 canonical identity” reason.  No capsule layout,
profile version, engine identity, format-33 layout, serde schema or receipt /
aux / history check was relaxed.  V2/V3 INITEX profiles are untouched.

## A. Ordinary compilation: pre-opt-in V6 vs final opt-in

Method: the retained `bench_paired.py` LIST helper, fresh process and fresh
directory per sample, CPU 3, alternating engine order, two discarded warmups,
n=7 for fixed workloads and n=5 for the two real warm-aux cases, zero samples
discarded, load1 limits enforced.  Paired ratios are medians of per-repetition
candidate/baseline wall ratios (a list, no dedup).

| Workload | n | V6 baseline median ± MAD ms | opt-in candidate median ± MAD ms | Δ ms | ratio of medians | paired ratio |
|---|---:|---:|---:|---:|---:|---:|
| startup + format load | 7 | 54.170 ± 0.085 | **47.701 ± 0.236** | **−6.469** | **0.881** | **0.880** |
| macro `\csname` ×10⁶ | 7 | 539.796 ± 29.232 | 510.946 ± 11.279 | −28.850 | 0.947 | 0.969 |
| macro `\ifx` ×10⁶ | 7 | 461.401 ± 1.423 | 460.087 ± 4.167 | −1.314 | 0.997 | 0.998 |
| hello, 1 page | 7 | 76.597 ± 0.221 | **70.324 ± 0.530** | **−6.273** | **0.918** | **0.917** |
| long, 55 pages | 7 | 184.803 ± 0.341 | **176.687 ± 0.494** | **−8.116** | **0.956** | **0.958** |
| xcolor+graphicx+hyperref, 1 page | 7 | 221.338 ± 1.138 | **212.602 ± 0.700** | **−8.736** | **0.961** | **0.964** |
| focused raw utilities, 1 page | 7 | 99.950 ± 0.274 | **78.717 ± 0.329** | **−21.232** | **0.788** | **0.789** |
| arXiv:2611.14493, 10 pages, warm aux | 5 | 1058.079 ± 5.331 | 1048.151 ± 1.687 | −9.928 | 0.991 | 0.991 |
| arXiv:2401.02010, 27 pages, warm aux | 5 | 405.119 ± 0.868 | 397.919 ± 2.740 | −7.199 | 0.982 | 0.983 |

CPU medians track wall time (startup 53.646 → 47.183 ms; RSS 47.2 → 47.0 MB).
The prior report's retained 00d preloaded reference (not rebuilt; cross-session)
was 48.307 / 70.262 / 179.356 / 213.185 / 79.414 ms for startup/hello/long/gx/
raw utilities.  The new medians (47.701 / 70.324 / 176.687 / 212.602 / 78.717)
are back at that reference level: fixed-workload ordinary compilation no longer
pays the measurable V6 provenance/receipt cost.  Real-case cross-session values
are not directly comparable; the paired comparison above is the claim.

### Unexplained `\csname` result

The primary run has the candidate faster than the V6 baseline (paired 0.969),
but against the retained 00d reference median 504.261 ms the candidate is
510.946 ms (+6.685 ms, +1.3 %).  A single bounded replica of the two macro
controls (n=7 each, zero discarded) gave candidate `\csname` 562.388 ± 13.915
versus same-run V6 513.522 ± 3.172 (ratio of medians 1.095, paired 0.985)
with candidate samples of 498.788, 497.652, 576.302, 566.823, 567.109,
562.388 and 497.837 ms (zero-based repetitions 0–6). The low samples are
repetitions 0, 1 and 6; the high samples are repetitions 2–5. The previous
range description mistakenly treated cumulative running medians as samples.  `\ifx` was 463.240 versus 458.205 (1.011, paired 1.009).
The `\csname` path executes no format hash or raw utility after load, and this
work did not touch macro dispatch.  The anomaly therefore **persists and is
unexplained**; it is not dismissed as noise, calibrated away, or claimed as a
regression fix.  No further campaign was run.

## B. Verification and checkpoint behaviour

**Native full suite, final source, run once** (`cargo test -p lrs-vm -p lrs-kpse
--locked --offline`): **573 passed / 0 failed / 47 ignored** across 24 result
sections (the prior 45 ignored plus the two new opt-in negatives).  The first
suite invocation was retained but predates a corrected assertion in one
ignored test; the final source was rerun once and is the total reported here
(logs below).  All previously nonignored checkpoint/V2/V3 controls are green.

**Focused loaded controls** (retained genuine format, `--ignored
--test-threads=1`): **21 passed / 0 failed**, plus the new ordinary/tracked
in-process control **1 passed / 0 failed**.  This includes the existing
fresh-process capture→exit→fresh resume article log/PDF/aux equality, original
raw alias/after-capture dependency negatives, persisted receipt validation,
F1/F3/F4/F5 and late-rollback controls.  The initialization was updated where
needed: capture/probe/resume helper processes now opt in before loading the
bound format; the baseline `run` helper stays ordinary and outputs remain
byte-identical.

New or extended focused cases:

* `ordinary_mode_is_untracked_while_tracked_mode_records_receipts` — ordinary
  ASCII format load has no identity/ledger; ordinary utilities record nothing;
  the tracked VM records real class/aux and four explicit utility receipts;
  ordinary and tracked log/PDF/aux bytes are equal.
* `loaded_capture_and_resume_require_explicit_tracking` — ordinary capture is
  refused at the marker with the tracking reason (exit 20) and no
  capsule/PDF; ordinary resume of a valid tracked capsule exits 43 before
  touching captured log/aux and creates no PDF; both avoid
  `LogMismatch`/`OutputExists` masking.
* `loaded_format_non_utf8_target_is_valid_for_ordinary_execution` — ordinary
  non-UTF load still succeeds and is untracked; a tracked non-UTF load also
  succeeds but capture is refused for lack of a representable canonical
  identity.
* `loaded_raw_observation_ledger_is_runtime_local_and_reset_by_format_load` —
  failed load leaves the previous ledger, successful load clears it while
  preserving policy, and unrelated VMs stay empty.

**Untimed output equivalence** (fresh directories, outside timings; reused
corrected LIST/verification helper): candidate PDF bytes equal the V6 baseline
for hello, long, gx and raw utilities; real cases equal both the baseline and
the retained candidate hashes; strict `scripts/pdf-verify.py` exit 0 (long
55/55 pages including rasters; real 10/10 and 27/27).  Text extraction, font
inventory after subset-prefix stripping and decoded `ToUnicode`/CMaps are
equal for every pair; the complete aux-suffix key union agrees; the raw-utility
marker is exactly `RAWUTIL-CALLS=500SIZE=1152
MD5=2B7F3738A30A0A15E615C85C772370FA`; status probe equals pdfTeX; zero `!`
log lines and all exits 0.  `verification-candidate.json` records PASS.

## Limits and remaining risks

* One machine, one pinned CPU, warm cache, `powersave`; no cold-cache,
  thermal, interactive-editor or general-LaTeX timing claim.
* The V6 comparison isolates the opt-in change at the binary/source-revision
  level, not canonicalisation from SHA inside the removed path; the raw-utility
  delta is not phase-instrumented.
* `\csname` remains a real, unexplained measured anomaly as described above;
  no blanket no-regression claim follows.
* The tracked profile still carries its reviewed V6 limitations (unchanged
  article/one-aux pre-first-shipout, known continuation resources, exact bound
  format/environment, no public checkpoint CLI/editor API, no general
  filesystem/crash transaction guarantee).  This change does not make restart
  faster; the prior 2.30× capture+resume cost remains.
* The non-UTF tracked refusal is a deliberate fail-closed limitation, not a
  path-identity feature.
* No full 108-case corpus, reference campaign, format rebuild or broad
  profiling was run.

## Reproduction

Committed here: `bench_paired.py`, `verify_outputs.py`, `rawutil.tex`,
`raw-data.txt`, `raw-paired-primary.json`, `raw-paired-replica1.json`,
`verification-candidate.json`, `loaded-focused.log`, `tracking-optin-test.log`,
`full-suite.log`, `verify.log`, `commands.sh`, and self-excluding
`MANIFEST.sha256`.

Raw cache outside git: `/home/philip/.cache/latex-rs-perf-loaded-optin-2026-11-14/`
with all sample CSV/JSON, logs and verification output; its own
`raw-sha256.txt` covers every retained file.  The pre-opt-in target, genuine
format, prior evidence and release binaries were not modified; the only new
build target is `perf-loaded-optin-2026-11-14-target`.
