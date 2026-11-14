# Edit-aware checkpoint profile (production slice, 2026-11-14)

Status: **crate-private V3 capsule/profile implemented; no CLI flag, no TeX
primitive, no public API, no editor integration, no general incremental-LaTeX
or EOF-boundary claim.** Base `4c2ad662c16b34a0f797924a4c623c361e5a1a59`;
tested source head `00d5b7423c396c6623f5e735da1432867f080c7d`. One batched Sol
HIGH review follows this coherent delta; no self-GO is claimed.

First actual UTC `2026-11-14T06:33:09Z`, final write `2026-11-14T07:00Z`
Saturday. The manager-supplied pause
`75b3d8e5-e3ff-45ee-bf56-ee5278c612be`, bound to
`c5ec5f34-3310-45d2-a5f1-ab3c9e8e6a47`, next `2026-11-16T00:55Z`, was not
independently polled; the hard stop is far outside this run. Manager
notes/PLAN were read and not modified. Budget target 40–55 min, cap 70;
finished inside it.

## Result

The ordinary V2 `inittex-stable-vmode-prefirstshipout` profile is unchanged:
capture still records full source length/SHA-256, `encode`/`decode` still use
the V2 frame and capsule layout, and `resume_and_finish` still requires the
complete source to be byte-identical. The new path is a distinct V3 family:

| Item | V2 ordinary | V3 edit-aware |
|---|---|---|
| Frame | `LRSCKFR2` | `LRSCKFR3` |
| Capsule magic | `LRSCKPT1` | `LRSCKPT3` |
| Envelope version | 2 | 3 |
| Profile | `inittex-stable-vmode-prefirstshipout` v1 | `inittex-stable-vmode-prefirstshipout-edit-prefix` v1 |
| Source contract | full path/len/SHA-256 equality | canonical path + raw consumed/buffered prefix len/SHA-256 equality; unread translated lines may change |
| Resume arguments | capsule + current source path | capsule + current source path; no old-source copy, no separate EditPlan/base capsule |

The V3 capsule embeds `EditPrefixIdentity`:

- `len`: raw byte offset of the first unread physical line;
- `sha256`: SHA-256 of `source[..len]`, including every consumed line and the
  currently buffered line, with raw trailing spaces/CR/LF bytes;
- `next_line`: one-based current buffered line, equal to `FileData.next` and
  `InputState.line`;
- `line_count`: captured physical line count;
- `end_line_char`: the active `\endlinechar` used to store the current line.

The complete ordinary capsule payload is retained in the same V3 envelope:
`BoundaryReport`, `SourceIdentity`, dependencies (including recorded-absent
VF), host identity (clock/printing/TCX/environment), exact log prefix, and the
schema-33 `FormatState`. There are no serde defaults or V2 schema shims.

## Capture contract

V3 capture first runs the existing reviewed boundary validation, then requires
exactly the reviewed extra profile:

- one main `FileData` and the terminal + one file input levels;
- identity `xord` and no `translate_display` TCX profile;
- INITEX, e-TeX, batch, positive outer VMODE before the first shipout, and the
  existing closed no-group/conditional/live-input/default-runtime boundary;
- active supported `\endlinechar` (`0..=255`);
- `FileData.next >= 1` (a current buffered line exists) and
  `FileData.next < lines.len()` (at least one unread physical line);
- the saved source split equals the live `FileData.lines` under identity xord;
- `InputState.line == FileData.next`, `start + current_line.len() == limit`,
  `buffer[start..limit]` equals the current line, `buffer[limit]` equals the
  active `\endlinechar`, `first == limit + 1`, and `loc` is in range.

The raw prefix is located by the `next_line`-th LF in the actual source bytes.
All validation occurs before consuming `State`; a refused capture leaves the
Vm usable. The V3 test hook exits the process at capture, so no finalisation
can append to the committed log.

## Resume contract

V3 resume validates in this order:

1. V3 frame magic, payload length and SHA-256 (accidental corruption);
2. V3 capsule magic/version/engine/profile, before bincode state restore;
3. fresh VM, output-directory binding, simple job/log identity;
4. canonical current-source path; current source length and raw prefix digest;
5. prefix offset is structurally the end of the saved `next_line`-th LF;
6. capsule prefix state association (`file.next`, line count, `\endlinechar`);
7. translated prefix lines equal the saved buffered prefix lines;
8. identity-xord/no-TCX profile on the saved host;
9. complete dependency/lookup contract, including recorded VF absence;
10. host environment, exact log prefix, and absence of PDF/aux;
11. `restore_state` and the restored boundary report;
12. restored one-file/input-level shape, cursor line, current buffer slice,
    endline character, `first`, and `loc` range.

Only after all checks are complete does it splice the current translated lines
after `next_line`; the saved prefix lines, page builder, nodes, macros,
registers and all other state remain from the capsule. It then applies the
saved host, appends to the exact log prefix, installs the existing closed
lookup guard, and runs the shared ordinary continuation/finalisation body.
Late unknown lookups use the accepted log-prefix rollback and only remove
attempt-created outputs. The ordinary `SourceIdentity` full-equality check is
not bypassed by an argument, hash rewrite, filename/fixture branch or caller
boolean; the two entry points are separate typed functions over separate
private resume modes.

## Evidence

Focused run on exact source `00d5b74`:

```
CARGO_TARGET_DIR=/var/tmp/edit-aware-prod-target \
LRS_CHECKPOINT_EVIDENCE_ROOT=/var/tmp/edit-aware-production-evidence-2026-11-14 \
CARGO_INCREMENTAL=0 TMPDIR=/var/tmp \
cargo test --locked --offline -j1 -p lrs-vm --lib checkpoint:: -- \
  --test-threads=1 --nocapture
```

Result: **15 passed / 0 failed / 0 ignored**, 222 filtered out. Log
[`results.log`](edit-aware-checkpoint-production-2026-11-14/results.log)
SHA-256 `be9f9d5752f077bddd2adc3ba0d769e03505f769cb1edcdcee23f07e9fb3fa9c`.

Main positive (`edit-prefix-reuse`, separate OS processes):

1. uninterrupted original baseline;
2. V2 capture at the same source, then actual on-disk edit;
3. V3 capture at the original source, actual on-disk suffix edit (two inserted
   lines, one deleted, changed text);
4. clean independent rebuild of the edited source;
5. fresh Vm/process resume from the serialized V3 capsule and current source.
   The original-source backup is removed while this process runs and is
   recreated only afterwards as evidence; the resume helper receives no old
   source bytes.

| Artifact | Original | Clean edited rebuild | Fresh V3 resume |
|---|---|---|---|
| `spike.log` SHA-256 | `fef37eb44b20ec44ab2bd9a57e7cc500e81b7dfca2c1cf6d00588b61412e9f89` | `aa01876302949a08f6942491380a198617c2091e7bfbd186ded7c79d196638e6` | `aa01876302949a08f6942491380a198617c2091e7bfbd186ded7c79d196638e6` |
| `spike.pdf` SHA-256 | `e00c1c92a7e09882cb307ec48a00a3a169acf34cfbf979af892efc3104a5d08d` | `97ec9b6d278ad7b71a9703dcf5ca4fc5033c872db326297354f9748e70ec3127` | `97ec9b6d278ad7b71a9703dcf5ca4fc5033c872db326297354f9748e70ec3127` |
| `spike.aux` SHA-256 | `b4bc37c008f0d4690ffcb44c6c01207b216effb3f6d71ff69c493d307780922e` | `65d2f0eae65e52003e28fa6053d15ce9e29ca21ff096fe917df67f561a2a10d5` | `65d2f0eae65e52003e28fa6053d15ce9e29ca21ff096fe917df67f561a2a10d5` |

V3 capsule SHA-256: `c7e3c7d692b9c67cb19aba8a7dce3243d5b5545c1ad15ea709d9a73fa446ba33`.
Prefix sampled at 466 raw bytes / 15th line; source 771 B / 25 lines became
820 B / 26 lines. The final log contains the prefix marker exactly once, does
not contain `REPLAYED-EVERYJOB`, contains both inserted suffix lines,
`AFTER-CHECKPOINT-EDITED: PAGE-TWO-MACRO/4242`, and the aux is exactly
`AUX-EDITED: PAGE-TWO-MACRO/4242\n`. Warning positions move from `lines
21--22` in the original to `lines 22--23` in the edited/resumed log.

Suffix crosscases on their own fresh captures (all exact log/PDF/aux equality
with the separate clean edited rebuild):

| Case | Raw prefix | Source bytes |
|---|---|---|
| CRLF throughout | 481 B | 796 -> 846 |
| trailing spaces on consumed/buffered lines | 472 B | 777 -> 826 |
| no final newline | 466 B | 770 -> 819 |
| reverse net deletion | 466 B | 820 -> 771 |

## Fresh-capture negative controls

Each refusal used its own fresh V3 capture (not a stale completed output).
Unless noted, the committed log and capsule bytes remained unchanged and no
PDF/aux were created:

- edit inside a consumed line's raw trailing spaces -> `SourceMismatch: raw
  consumed/buffered source prefix changed`;
- edit inside the current buffered line -> same raw-prefix refusal;
- restored `loc = limit + 2` -> `UnsupportedBoundary: buffer cursor is
  inconsistent`;
- mutated prefix digest -> raw-prefix `SourceMismatch`;
- mutated prefix `next_line`, source length, or profile/version/engine/TCX
  metadata -> `InvalidCapsule`, `UnsupportedVersion`, `IncompatibleEngine` or
  `IncompatibleProfile` as appropriate;
- alternative canonical source path -> path `SourceMismatch`;
- flipped payload byte without reframing -> `InvalidCapsule: edit-aware
  capsule integrity check failed`; truncated frame -> same refusal family;
- changed `LRS_LOG_OPENOUT`, TFM dependency hash, or recorded-absent VF
  appearance -> `EnvironmentMismatch` or `DependencyMismatch` before append;
- pre-existing PDF/aux -> `OutputExists`; both stale files retained
  byte-for-byte and the log/capsule unchanged;
- late unknown `\openin` after aux/PDF activity -> `ContinuationLookup`;
  log restored to the captured prefix and attempt-created PDF/aux removed;
- second open of an attempt-owned `repeat.txt` path -> accepted; final
  log/PDF/aux/`repeat.txt` match a clean edited rebuild and `repeat.txt` is
  exactly `SECOND\n`.

The unchanged-source V2 profile still passes its independent-process control
and still rejects the edited source with `SourceMismatch`. The V2 and V3
decoders reject each other's frames.

## Full suite and retained schema

One final full Rust run on the source tree committed as `00d5b74` (source files
unchanged between run and commit):

```
CARGO_INCREMENTAL=0 TMPDIR=/var/tmp CARGO_TARGET_DIR=/var/tmp/edit-aware-prod-target \
cargo test --locked --offline -j1 -p lrs-vm -p lrs-kpse
```

Exit 0: **571 passed / 0 failed / 25 ignored** across 24 result sections,
including format-reload equivalence. Log
[`full-suite.log`](edit-aware-checkpoint-production-2026-11-14/full-suite.log)
SHA-256 `5e4c188e93f929055b210e599937405e3c11b2f49d3f2dca7af7973252e4b63e`.
No full-108 corpus, reference/format rebuild, benchmark or timing claim.

A genuine retained schema-33 format was loaded explicitly:
`/home/philip/.cache/latex-rs-build-tmp/pdf-font-attributes-2026-11-13/pdflatex.lfmt`,
11326528 B SHA-256
`a14707ec3fdda05f8bc4134374b36f204b33a7ab6c329d6888e3823aafb0c224`.
`actual_real_format_map_and_primitives` passed (1 passed, 0 failed, 26
filtered), reporting 5617 glyph entries (5404 numeric, 213 raw, 0 undefined;
953 TFM keys). Log
[`retained-format.log`](edit-aware-checkpoint-production-2026-11-14/retained-format.log)
SHA-256 `5f553d32ba72d4c3faf718142d85d5219d3853bb49bb05d899590448ba0ab604`.
No `.lfmt` layout change; the schema remains 33.

## Limits / not claimed

- Not ordinary LaTeX: the reviewed no-group/no-conditional/no-live-input,
  pre-first-shipout boundary is unchanged; aux/output activity before capture
  remains rejected.
- Not a PDF transaction, editor invalidation algorithm, external-source
  tracker, or generic font/resource model. The closed existing lookup list,
  recorded VF absence, output ownership and rollback scope are reused as-is.
- No TCX profile: identity `xord`, no `translate_display`; any TCX is refused
  at capture and by the saved-host profile check at resume.
- Source edits must preserve the entire raw consumed/buffered prefix, including
  trailing spaces and CRLF bytes. Editing the current buffered line, even
  without changing its token meaning, is refused.
- Capture needs at least one unread physical line. The exercised suffix edits
  add/delete/change unread lines while at least one remains. Removal of the
  entire unread suffix is not claimed as a tested EOF-boundary case.
- No public CLI, primitive, API, normal dispatch hook, per-token branch or
  performance claim. The V3 path is reached only by crate-private callers and
  the test-only trigger. No benchmark was run because no per-token normal
  dispatch path was changed.
- No additional serde-skipped input/runtime field was required. The existing
  `SemanticNest::clang`/`delim_ptr` boundary handling is reused unchanged;
  `FormatEqtb::int_par` is a read-only compatibility accessor, not a schema
  change.
- Existing corpus limitations (`14505` RED, `08149` NO VERDICT, font-six
  deferral) are unchanged and out of scope.

## Files and evidence integrity

Source: `crates/lrs-vm/src/checkpoint.rs` (V3 metadata, shared typed resume),
`crates/lrs-vm/src/checkpoint/edit_aware.rs` (V3 capsule/frame/capture/resume
validation), `crates/lrs-vm/src/checkpoint/tests.rs` (focused process tests),
`crates/lrs-vm/src/eqtb.rs` (read-only `FormatEqtb::int_par`),
`crates/lrs-vm/src/host.rs` (`split_lines` crate visibility for the exact
split). The reviewed test-only `edit_reuse.rs` and its two tests are replaced
by the production profile and focused tests. Script:
`scripts/checkpoint/run-edit-aware-checkpoint-evidence.sh`.

Evidence directory
[`docs/trial/edit-aware-checkpoint-production-2026-11-14/`](edit-aware-checkpoint-production-2026-11-14/)
contains the runnable focused result, main positive and crosscase artifacts,
selected negative captures, full-suite and retained-format logs.
`MANIFEST.sha256` SHA-256
`487be019d9076a0a292bec86de07cbbf0f81c89270a8e44919f1559d6aa8f2f6`;
`HASHES.sha256` SHA-256
`7f1c426318e10bde2568be23e62878367dafb05ffba991043334d1ee6c5d7edf`.
Ignored `.log/.pdf/.aux` evidence is force-added so a fresh checkout verifies
it. A `git archive HEAD` extraction of the evidence directory independently
passed both `sha256sum -c MANIFEST.sha256` and `sha256sum -c HASHES.sha256`
(96 files, all tracked). `git diff --check` reports only intentional CRLF/
trailing-space fixture bytes and TeX log whitespace in that evidence; the
source, script and report diff check is clean. No retained unrelated
target/binary/evidence was deleted or overwritten; the build used one own
target under `/var/tmp` with `CARGO_INCREMENTAL=0`.

Delivery: own feature branch `t3/edit-aware-checkpoint`, base
`4c2ad662c16b34a0f797924a4c623c361e5a1a59`, source/test commit
`00d5b7423c396c6623f5e735da1432867f080c7d`, evidence commit
`39894f0619aec4d1b7681c9b595e31caa698c9b3`. The final remote SHA is
re-verified after the final docs-only push; no PR was created.

## Review status

No self-GO. This is the actual coherent production delta for one batched
focused Sol HIGH review; merge and any broader acceptance remain manager
decisions.

## Independent review and integration

Batched HIGH **GO** exactfb93877f2f1347ae03a5825670324a2b965283b1:
/var/tmp/review-prod-fb93877/REVIEW.md. Independent focused15/0 and extra
local process controls passed. All96 evidence files/hash lists checked;
supplied571/0/25 accounting verified. Reviewed engine/scripts/bench/Cargo/
vendor tree merged unchanged asf26f73f. This approval remains restricted to
compiled crate-private INITEX edit-prefix support and its documented rollback
scope, not general LaTeX, editor integration or performance.
