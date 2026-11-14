# Edit-aware prefix reuse — test-only experiment (2026-11-14)

Status: **research result, crate-private `cfg(test)` prototype only.** Base
`a782a7e` (reviewed engine `12c0253`, merge `ff5dd8b`, full suite
566/0/25, schema 33). No production checkpoint API/contract change, no
format change, no CLI flag, no public incremental-LaTeX or speed claim, no
merge. Actual UTC at start `2026-11-14T06:00:38Z`, report written
`06:13Z`, Saturday paid window. The manager-supplied Monday
`2026-11-16T00:55:00Z` pause was not independently polled here. Budget
25–35 min, cap 45; finished well inside it. `docs/trial/PLAN.md` and
manager notes were not modified.

## Result

The production resume remains unchanged: it still rejects **any** source
change by full SHA-256/length equality (`validate_source_identity`). The
smallest defensible extra boundary found here is:

> the raw byte offset of the first physical source line that has **not**
> been read into `FileData` (`file.next`), after binding the entire
> consumed/buffered raw prefix and the live current-line cursor.

A separate-process proof now accepts exactly that suffix edit:

1. original process runs the fixture up to the checkpoint trigger and exits
   at capture;
2. the test edits `src/spike.tex` on disk **after** capture (inserts two
   suffix lines, deletes one suffix line, changes suffix text); the prefix
   through the trigger line is byte-identical;
3. a fresh-process, fresh-`Vm` edited continuation accepts the validated
   edit plan;
4. an independent clean rebuild of the edited source runs in its own
   directory/process.

Final resumed `spike.log`, `spike.pdf` and `spike.aux` are **byte-identical**
to the clean edited rebuild. The original uninterrupted run differs from
both: the edit changed the log, PDF and aux, and shifted log line-number
warnings from `lines 21--22` to `lines 22--23`. The saved prefix was not
replayed (prefix marker appears exactly once; startup banner absent from
the resume terminal; `\everyjob` not re-injected).

## Source/input audit and invariants

Relevant implementation: [`input.rs`](/home/philip/.t3/worktrees/latex-rs/t3-62363ec5-89c0e3169a7df996/crates/lrs-vm/src/input.rs),
[`lib.rs` `InputState`/`FileData`](/home/philip/.t3/worktrees/latex-rs/t3-62363ec5-89c0e3169a7df996/crates/lrs-vm/src/lib.rs:93),
[`host.rs` `read_file_lines`/`split_lines`](/home/philip/.t3/worktrees/latex-rs/t3-62363ec5-89c0e3169a7df996/crates/lrs-vm/src/host.rs:504),
[`checkpoint.rs`](/home/philip/.t3/worktrees/latex-rs/t3-62363ec5-89c0e3169a7df996/crates/lrs-vm/src/checkpoint.rs:856),
[`edit_reuse.rs`](/home/philip/.t3/worktrees/latex-rs/t3-62363ec5-89c0e3169a7df996/crates/lrs-vm/src/checkpoint/edit_reuse.rs).

| Object | Observed dependency | Rule used by the experiment |
|---|---|---|
| `FileData.lines` | Whole source split by LF, CR-before-LF removed, trailing spaces trimmed, bytes mapped by TCX `xord` | Capsule lines must equal the packet independent split of the original source under identity TCX |
| `FileData.next` | Count of physical lines already read by `read_next_line` | First unread line; must be `>=1` and `< lines.len()` |
| `InputState.line` | Incremented by `read_next_line` | Must equal `FileData.next` (1-based current line) |
| `InputState.start/loc/limit` | `store_line` sets `start`, `loc`, `limit = start + line.len()` with `\endlinechar` at `limit`; `get_next` consumes from `loc` | Restored `start + current_line.len() == limit`; `buffer[start..limit]` equals the original current line; `buffer[limit]` equals the active `\endlinechar` |
| `buffer`, `first` | Current line only; `reduce_expanded` can rewrite it | `first == limit + 1`; a rewritten/expanded buffer fails the line comparison and is refused |
| token lookahead | Hook runs at top of `main_control_loop` after the trigger token was fetched/dispatched; boundary rejects token-list input, backed-up token and non-empty top list | No next buffered token is treated as consumed; edits must start at the next unread **line**, not merely at `loc` |
| `SourceIdentity` | Capture requires full disk bytes/length and buffered lines equality; resume requires full bytes/length/SHA equality | Ordinary resume still rejects the edited source; the edit plan separately binds original bytes to the capsule and edited bytes to a fresh SHA-256 |
| TCX / host | `translate_display`, `xord`, `xprn` captured and validated on resume | Non-identity/non-`None` TCX rejected by the edit plan; changed TCX environment still rejected by `validate_environment` |
| resources | `dependencies` (map/TFM/Type1/encoding/VF) checked before restore | Unchanged code path; negative control mutating a TFM hash refuses before log append/output |
| boundary profile | one main `FileData`, terminal + one file level, INITEX, e-TeX, batch, positive VMODE, empty nest/current list, no groups/conditionals, no output routine/marks/inserts, no PDF/page yet, default runtime | Reused unchanged from the reviewed capsule boundary; the edit plan adds no relaxation |

The raw prefix bound is `prefix_len = banks[file.next].0`, where `banks`
records each retained physical line's raw half-open span including its LF.
The edit must preserve `edited[..prefix_len] == original[..prefix_len]`.
Therefore the last consumed newline at `prefix_len-1` and every byte of the
buffered current line are immutable. Edits that only alter trailing spaces
or line endings without changing a translated unread line are also refused,
so a no-op cannot be counted as reuse.

## Executed evidence

Script:
[`scripts/checkpoint/run-edit-reuse-evidence.sh`](/home/philip/.t3/worktrees/latex-rs/t3-62363ec5-89c0e3169a7df996/scripts/checkpoint/run-edit-reuse-evidence.sh)

```
CARGO_TARGET_DIR=/var/tmp/edit-reuse-target \
LRS_CHECKPOINT_EVIDENCE_ROOT=/var/tmp/edit-reuse-evidence \
CARGO_INCREMENTAL=0 TMPDIR=/var/tmp \
cargo test -j1 -p lrs-vm --lib checkpoint:: -- --test-threads=1 --nocapture
```

Result: **11 passed / 0 failed / 0 ignored** in the focused `checkpoint::`
module (222 filtered out). This includes the retained unchanged-source
production controls (`independent_process_checkpoint_resume_matches_uninterrupted`,
`changed_source_is_rejected_before_side_effects`, capsule/output/boundary
controls) and the new edit-reuse test. No full suite, corpus, format build,
benchmark or timing run was performed.

Fixture shape: one main file, INITEX, `\pdfoutput=1`, positive VMODE after a
paragraph, no group/stream/output effect before the boundary. The prefix
defines `\later` and `\count255=4242`; the suffix uses both after capture.
The edit plan measured `prefix=466` bytes, `next_line=15`, original 771 B,
edited 820 B, 25 → 26 physical lines.

| Artifact | Original uninterrupted | Clean edited rebuild | Fresh-VM edited resume |
|---|---|---|---|
| `spike.log` SHA-256 | `d3301a5c13e19fa301fc435a1ebbaa7d4eadcab097f3e506529c0b1c47f10b23` | `adf3258f1a2835537aee941152af056abfbd65fedb8f8d65421f5bec452330dd` | `adf3258f1a2835537aee941152af056abfbd65fedb8f8d65421f5bec452330dd` |
| `spike.pdf` SHA-256 | `e00c1c92a7e09882cb307ec48a00a3a169acf34cfbf979af892efc3104a5d08d` | `97ec9b6d278ad7b71a9703dcf5ca4fc5033c872db326297354f9748e70ec3127` | `97ec9b6d278ad7b71a9703dcf5ca4fc5033c872db326297354f9748e70ec3127` |
| `spike.aux` SHA-256 | `b4bc37c008f0d4690ffcb44c6c01207b216effb3f6d71ff69c493d307780922e` | `65d2f0eae65e52003e28fa6053d15ce9e29ca21ff096fe917df67f561a2a10d5` | `65d2f0eae65e52003e28fa6053d15ce9e29ca21ff096fe917df67f561a2a10d5` |

Capsule SHA-256: `4257b6adf9ec2e636aa9e2e33f36878acc3183655b8263c978c5f3583138000d`.
Aux content is exactly `AUX-EDITED: PAGE-TWO-MACRO/4242\n`; the final log
contains `AFTER-CHECKPOINT-EDITED: PAGE-TWO-MACRO/4242` and the inserted
suffix markers.

Archived evidence (self-excluded `MANIFEST.sha256`, plus `HASHES.sha256`):
[`docs/trial/edit-aware-prefix-reuse-2026-11-14`](/home/philip/.t3/worktrees/latex-rs/t3-62363ec5-89c0e3169a7df996/docs/trial/edit-aware-prefix-reuse-2026-11-14)
— `MANIFEST.sha256` SHA-256 `087fb3cf545905e14b60698d5b37ac9e69f974689f0af7b89d7aa692d262cc31`.
Ignored `.log/.pdf/.aux` evidence is force-added so a fresh checkout verifies
it.

## Negative controls (all refused before touching committed artifacts)

Each refusal was checked against the successful capture's log, PDF, aux and
capsule bytes; all remained unchanged. No refusal created or truncated
outputs.

- edit at the consumed boundary byte (`prefix_len-1`, the last consumed
  newline) — plan refusal, exit 42;
- edit overlapping the buffered current line (`prefix_len-2`) — plan
  refusal, exit 42;
- edit inside the earlier consumed prefix (byte 0) — plan refusal, exit 42;
- malformed cursor mapping (restored `loc = limit + 2`) — restored-state
  identity refusal, exit 40;
- changed TFM dependency hash — preflight `DependencyMismatch`, exit 40;
- changed log/output environment (`LRS_LOG_OPENOUT=0`) — preflight
  `EnvironmentMismatch`, exit 40;
- changed source path (same bytes at `spike-other.tex`) — plan refusal
  (canonical path identity), exit 42;
- ordinary production `resume` on the same edited source — still
  `SourceMismatch`, exit 40, with log/capsule untouched.

## Honest limits / exclusions

- Supported class only: no TCX (identity `xord`, no `translate_display`),
  one main file, INITEX positive VMODE pre-first-shipout, the reviewed
  no-group/no-stream/default-runtime boundary, active `\endlinechar`, and a
  suffix starting at the first unread physical line. This is not general
  LaTeX, not a PDF transaction, not external-source tracking, not a new
  font/resource model, and not a generic invalidation algorithm.
- An edit that changes the current buffered line, even if its token meaning
  would be unchanged, is refused. Edits to trailing spaces/CRs inside the
  prefix are refused because the raw prefix is bound, not just the
  translated lines.
- A checkpoint taken on the final line (no unread suffix line) cannot use
  this edit class. EOF insertion, line renumbering of already-consumed
  lines, and token-level edits within a buffered line are unsupported.
- Source path, host/TCX profile, log policy, shell status and the closed
  resource dependency set are deliberately not relaxed; they reuse the
  accepted production checks.
- No production code path was changed: `edit_reuse` is `#[cfg(test)]`; the
  ordinary `encode`/`decode`/`resume_and_finish`/full-source tests and
  contract are untouched. No editor API, public feature, or timing claim.
- This result does not make edited resume production-ready. A production
  design would need an explicit versioned edit profile and source identity
  carrying the consumed-prefix digest plus the first unread line, but that
  remains unmerged work outside this slice.

## Files changed (UNMERGED, for manager assessment/review)

- `crates/lrs-vm/src/checkpoint/edit_reuse.rs` — new `cfg(test)` typed plan
  and edited-resume path; no production items.
- `crates/lrs-vm/src/checkpoint.rs` — only `#[cfg(test)] mod edit_reuse;`.
- `crates/lrs-vm/src/checkpoint/tests.rs` — new fixture, helper role and
  end-to-end/negative test.
- `scripts/checkpoint/run-edit-reuse-evidence.sh` — runnable reproduction.
- `docs/trial/edit-aware-prefix-reuse-2026-11-14/` — evidence and
  self-excluded manifest.

## Manager repairs after focused HIGH HOLD (2026-11-14)

Review of exact60a11e5: /var/tmp/review-edit-60a11e/REVIEW.md. The positive
reuse result passed independently; two material corrections were required.

R1: EditPlan now stores SHA-256 of the exact capsule encoding and validates
that fingerprint against the capsule supplied to edited resume before other
restoration/output work. This binds all original source/TCX/state fields,
not just normalized lines. A new actual two-capture in-process test creates
capsules A and B at the same source path, adding consumed trailing spaces for
B so normalized lines/cursors agree while raw source hashes differ. Pairing
plan A with capsule B rejects for the capsule-association reason and preserves
B's log/capsule bytes, with no PDF/aux created.

R2 evidence correction: the original malformed-cursor control above was
masked by LogMismatch after the successful resumed run. It did not prove
cursor validation. The repaired test makes its own fresh capture with exact
log prefix and absent PDF/aux, then changes loc to limit+2. It explicitly
requires UnsupportedBoundary and "buffer cursor is inconsistent", and checks
unchanged log/capsule plus absent PDF/aux. Historical evidence is retained.

All **12 focused checkpoint tests passed** on the repaired source, including
the positive edited-rebuild equality and ordinary unchanged-source tests.
New evidence: edit-aware-prefix-reuse-repair-2026-11-14/, results.log and
self-excluded MANIFEST.sha256. All intended files are force-added. Script now
uses that separate directory and expects12tests, preserving original evidence.
No full-suite/corpus/format run, no production-source behavior or schema change.
The repairs remain unmerged pending one fresh focused HIGH recheck.

## Independent recheck and merge

Focused HIGH recheck **GO** for exact7b75001d06faca701664593afe84fb00b1891087:
/var/tmp/review-edit-7b75001/REVIEW.md. Fresh independent compilation passed
12 focused tests; association/cursor refusals and positive edited output
comparisons passed. All23 repair evidence hashes verified. Test-only source
merged unchanged as3ef85de. Production resume still requires unchanged source;
no edited production resume, general LaTeX support or timing claim. Full-suite
566/0/25 remains the last actual full run, not a new total on this test-only head.
