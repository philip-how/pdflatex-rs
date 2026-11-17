# Field-sensitive scalar P1a validator internals

Actual UTC window 2026-11-17T00:05–00:15Z, HARDSTOP 00:30Z. Same checkout and
branch `t3/field-sensitive-metadata`, source base `75c660f2`, feature source
commit **`cff0bb8d`**. Unmerged/no GO. The edited-flow gate remains explicitly
closed: `FieldSensitiveEditNotReady` at capture/admission and
`edit_admission_available() == false` for `FieldSensitive`.

## Implemented internals

- `validate_readset` now dispatches `Observation::MetaProbe` to
  `validate_scalar_probe` for `ExternalInputBaseline` observations:
  - `Size` compares the actual returned length only.
  - `ModDate` compares the actual `Option<i64>` mtime/fallback result, so
    `None→Some` and `Some→None` transitions refuse.
  - Both check entry path/canonical/symlink provenance; they do **not** apply
    generic inode/nlink identity (no reintroduced overcapture).
  - Source-overlay/owned-output scalar phases remain internal event-time
    views; durable commit replay stays for the later complete gate.
- Typed runtime helper `EditGuard::check_scalar_probe` compares the selected
  field, phase and path/symlink provenance; unreceipted or mismatched probes
  poison. It is never used as an `Enabled` fallback.
- Resolved-target metadata failure now records
  `MetaProbeKind::Unavailable` (explicit failure shape) while the primitive
  still returns its original failure/fallback value. A true lookup absence
  records only `Lookup { absence: true }` and never calls the scalar seam.
  `ModDate { mtime: None }` remains a valid no-usable-mtime fallback, not a
  failure.
- V1 `Enabled` full `Stat`, Disabled no-receipt path, PDF-import identity,
  reads/source/digest/range, main-source raw-utility conservatism, local world,
  root identity, tickets and receipts are unchanged.

## Actual focused execution

Run through the canonical serial target (no new frozen helper):

```sh
CARGO_INCREMENTAL=0 CARGO_TARGET_DIR=/var/tmp/hyperref-canonical-role-2026-11-15/target \
  TMPDIR=/var/tmp cargo test -p lrs-vm --lib --offline 'session::observation_tests'
# same for session::edit_admission_tests and session::continuity_tests
```

- observation_tests: **26 passed / 0 failed**
- edit_admission_tests: **39 passed / 0 failed**
- continuity_tests: **33 passed / 0 failed**
- Total **98 focused passes**; not a new 738 full-suite run (baseline remains
  738/0/66/schema 33). Logs beside this file are from source commit `cff0bb8d`.

The new units exercise real producer → readset/guard dataflow: missing
metadata explicit failure + recovery refusal, size-equal/changed-mtime pass
with date refusal, changed-length size refusal, true lookup absence with no
probe, and the armed runtime guard passing then poisoning on changed length.

## Corrected helper provenance (preserve original metadata)

The P0 frozen helper `/var/tmp/lrs-field-sensitive-p0-2026-11-16/helpers/lrs_vm-field-sensitive-p0`
is unchanged: 105440256 B, SHA-256
`41baf00561a816b9c8fd10e9b17a7a8f3f9eaea1b483634eb0c30759271438b3`.
Its `--list` actually contains **451** names, not 94; 94 was the owner-executed
focused total (23+38+33). Its recorded `source_head` 58035ee0 is the build
parent of the working tree; the P0 feature source commit is cdbb1111. Root did
not rebuild or independently execute P0 tests; P1a did not modify the helper.

## Remaining P1b / activation gates

- Complete admission/profile binding, commit-time external scalar replay,
  runtime epoch/source/request guards, main-source utility and unknown-late
  probe matrix, and keep the gate closed until all negative proofs pass.
- Later coherent work still needs normal-article C→P0→E1→E2 stable-aux,
  date-`None`/date-policy, changed-aux fresh-C2, external size/date/inode
  distinction, real-paper control, V1 strict negative and review/final suite.
- No positive FieldSensitive edited/continuity flow, proof, performance or
  support claim in P1a.
