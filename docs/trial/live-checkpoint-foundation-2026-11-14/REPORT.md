# Live checkpoint foundation — implementation report (2026-11-14)

Status: **crate-private experimental prototype, first fail-closed slice.
No public checkpoint API, CLI flag, TeX primitive, magic package/CS name,
production fast path, `.lfmt` schema change, or incremental-edit support.**

- Work window: 2026-11-14T04:20Z–04:50Z Saturday (paid window; manager notes
  and PLAN read, not edited).
- Base: `f1470c4`. Current engine content `85b210d`, schema 33.
- Tested source/test tree: `684b29d77e869e16799a63eeac92957d9167ca01`
  (this report is the only later content).
- Retained release binary, genuine schema-33 format, other worktrees and
  manager-owned files were not modified. No full 108-document run and no
  format rebuild. The retained artifacts still verify:
  - release `perf-macro-2026-11-14-target/release/lrs-vm`
    `6381f0ccf08ae070d9146f3005e737226867278bf334a7a4b4b12e9542ebed95`;
  - format `etex-middle-delimiters-2026-11-13/pdflatex.lfmt`
    `a527f09a4bfdee2c0bcd1457912932d1ccbda9d9ec64d3481dd37c91fa78eaea`.

## What was built

`crates/lrs-vm/src/checkpoint.rs` (crate-private; `mod checkpoint`, not a
public module) implements:

- profile `inittex-stable-vmode-prefirstshipout` v1;
- `CheckpointCapsule`, a distinct bincode envelope (`LRSCKPT1`, envelope
  version 1, engine identity, profile/version) around the existing
  `FormatState` — `.lfmt` capture/schema/loading are untouched;
- typed `CheckpointError` / `BoundaryViolation` failure reasons;
- live-boundary validation (state + Vm/PDF runtime + Host streams);
- source identity (canonical path, length, SHA-256, and equality between the
  buffered `FileData.lines` and current source bytes through the same
  split/TCX path);
- dependency allowlist (TFMs, default `pdftex.map`, Type1/encoding files)
  with path and SHA-256 revalidation;
- committed-log-prefix transaction and append-mode resume;
- `main_control_resume`, a dedicated dispatcher entry that skips the
  `everyjob` injection; ordinary `main_control` is refactored to share the
  loop, with unchanged behavior;
- a test-only trigger in the dispatcher loop (`#[cfg(test)]`), selecting the
  call site only. Production builds have no per-token checkpoint overhead.
  The only production loop change is extracting the existing body into a
  private `main_control_loop` so resume can enter it without `everyjob`; the
  per-token work is unchanged and no speed claim is made.

Supporting runtime assertions were added to existing stores (`FontCodeStore`,
`FontExpandStore`, `FontAttrStore`, `VfStore`, `FontCache`, `ColorStacks`,
`GraphicsState`, `PdfMarks`, `PdfMetadata`, `MatchState`, `SourceCache`,
`ObjectStore`) and `Host` now records created `\openout` names so a closed
stream's durable effect is rejected. None of these changes alter ordinary
compilation or `.lfmt` serialization.

### Missing field found by independent restart

The spike did not catch that `SemanticNest::clang` is `#[serde(skip)]`:
`recover_clang` infers `prev_graf % 65536`, which is wrong at a vertical
boundary after a paragraph (`prev_graf` holds the previous line count). V1
captures the exact live `clang` in the boundary report and reapplies it after
restore; `delim_ptr` is required absent. This failure was fixed by extending
the checkpoint contract, not by treating the format DTO as complete.

## Supported profile (honest scope)

Capture is allowed only for deterministic INITEX, e-TeX, batch mode, one main
source file, positive outer vertical mode, empty current contribution list,
no groups/save stack, no conditionals, no alignment/box-spec context, no live
scanner/dispatch transient, no inserts/marks/output routine, no open or
previously-created output files, no open input streams, no PDF
document/objects/images/imports, no shipped page, and all uncaptured font/PDF
runtime stores at their post-`Vm::new` defaults. The page builder may hold
unshipped material.

Ordinary LaTeX article flow is **rejected**: it opens document groups and an
aux stream before the first shipout. This slice does not advertise general
LaTeX resume.

## Rejected conditions (tested)

Changed source, changed TFM dependency, wrong engine identity, wrong profile,
wrong envelope version, truncated/corrupt capsule, changed log prefix,
pre-existing PDF output, live save group, active conditional, macro/token-list
input level, open input stream, previously-created output file, non-default
font attribute runtime, and a shipped page. Rejections occur before any
capsule/output write and leave the log/PDF/aux untouched. A rejected capture
leaves the Vm usable: the continued run's log/PDF/aux match the uninterrupted
run.

## I/O contract

- Resume validates envelope, fresh Vm, output directory, job/log identity,
  source, dependencies, host environment, exact log prefix and absent
  PDF/aux **before** restoring state or touching outputs.
- Restore does not call `load_format`; there is no scrub hidden behind a
  checkpoint. The log is reopened append-only, never with `File::create`.
- Startup banner, first input line, executed tokens and `everyjob` are not
  replayed. The log prefix is reconstructed as file bytes only; the terminal
  does not receive it again.
- A successful capture consumes the session at the boundary; the private test
  hook exits immediately so no finalisation can append to the prefix.

## Independent-process evidence

`scripts/checkpoint/run-checkpoint-evidence.sh` runs seven focused controls
under an own target (`CARGO_INCREMENTAL=0`, `TMPDIR=/var/tmp`). The green case
uses three separate OS processes: uninterrupted, capture, fresh-Vm resume.

Artifacts (`docs/trial/live-checkpoint-foundation-2026-11-14/evidence/`):

```
capture capsule  486,221 B  SHA256 d8ec7bd42f86be3cd32ac4cd3855434483bb3a892f1082f5a83b8115392752d9
final log            837 B  SHA256 983eee9b0d31d8461784093073c049c841ced4ae68cd32bc70b87001fe9d3fee
final PDF         17,299 B  SHA256 e00c1c92a7e09882cb307ec48a00a3a169acf34cfbf979af892efc3104a5d08d
final aux             25 B  SHA256 b4bc37c008f0d4690ffcb44c6c01207b216effb3f6d71ff69c493d307780922e
```

The uninterrupted and resumed log/PDF/aux are byte-identical (the hashes above
are shared by both; the capture log is the exact prefix of the final log).
The aux is created only after the checkpoint and contains
`AUX: PAGE-TWO-MACRO/4242`; the post-checkpoint macro/register continuation is
present; `REPLAYED-EVERYJOB` is absent. Resume stdout contains no startup
banner.

Focused evidence log: `evidence/results.log`
(SHA256 `2fce97e8596d46504e60532db63659c785b173a74d47cd3e8ed30aad682f26d9`).
Self-excluding evidence manifest:
`evidence/MANIFEST.sha256`
(SHA256 `a4e1b4e017575b5d661111115719d9860bd3011a437103588fd1b601c17f33bc`).

## Validation

Final full suite at the tested source/test tree:

```
cargo test -j1 -p lrs-vm -p lrs-kpse
563 passed / 0 failed / 25 ignored
```

Base was 556/0/25; the seven new checkpoint tests account for the difference.
All existing font, macro, trace, format-reload and real-format gates remain
unchanged. Full log: `evidence/full-suite.log`
(SHA256 `ab339347627376681fbae2748a58d390b9fb82fbef5a71668d46fa1eb715945a`).

Focused checkpoint run: `7 passed / 0 failed / 0 ignored` (222 filtered).
The test process helper is itself one of the seven and is a no-op unless the
role environment variable is set.

## Explicitly not done / not claimed

- No general LaTeX resume; groups/aux streams before first shipout are
  rejected.
- No edit reuse: full source equality is required; any edit invalidates the
  capsule.
- No page-boundary or PDF output transaction; the spike's post-shipout PDF
  loss is retained as a rejected checkpoint, not a repaired capability.
- No images, imported PDFs, VF, font expansion, color/graphics/regex runtime,
  marks/inserts, open streams, or arbitrary external effects.
- No engine restart from a build hash: the envelope identity is an explicit
  version string. Source/dependency hashes are not a signature or an
  adversarial integrity mechanism.
- No speedup, memory, or incremental-edit latency claim. Mid-document resume
  in ordinary `load_format` remains unsupported.

## Manager review follow-up — 2026-11-14

HIGH review of 1152d0e is **HOLD**, report
`/var/tmp/review-checkpoint-1152d0e/REVIEW.md`. R1 future dependency/negative VF
lookup closure remains open. R2 omitted effective `LRS_LOG_OPENOUT` validation
and R3 silent decodable payload corruption were repaired by the manager:
V2 framing validates SHA-256 before decoding; effective log policy is captured
and checked using the same function as ordinary openout. All seven focused
checkpoint tests passed on the repaired source, including changed launch
values `0`/`false` and a one-bit saved-register mutation that remains valid
bincode. Rejections preserve log/PDF/aux. No full-suite rerun at this step.
The 563/0/25 result and V1 capsule hashes above remain historical evidence.
No source has merged into trial, and no dependency completeness claim is made
until R1 repair and a fresh focused HIGH recheck.

**R1 repaired 2026-11-14** at tested head `cc02b90`: see
`REPORT-R1-2026-11-14.md`. The closed continuation lookup contract records
positive TFM/map/Type1/encoding entries and negative VF probes, revalidates
them before append, and enforces the same keys in the resolver during resume.
Separate evidence is under `evidence-r1-2026-11-14/`; the V1 evidence above
remains historical. The full suite on the repaired source is 565/0/25.
One fresh Sol HIGH recheck is still required; this is not a merge GO.
