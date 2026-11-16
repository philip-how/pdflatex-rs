# Field-sensitive scalar metadata: bounded P0 producer stage

Actual UTC: prepared parent **58035ee0c736e321c5c84a2a9b4bd2842d9e8676**
(continuity merge 183df5a5, accepted source a5450f42/crates be17fb8e).
Branch `t3/field-sensitive-metadata`; unmerged, no source GO. Work window
2026-11-16T23:45Z–2026-11-17T00:00Z, within the 00:30Z hard stop.

## Implemented (P0 only)

- New opt-in `ObservationPolicy::FieldSensitive` beside unchanged
  `Disabled`/`Enabled`; it satisfies the existing observation/continuation
  gate explicitly.
- New typed `Observation::MetaProbe { probe: Size { len } | ModDate { mtime:
  Option<i64> }, target, phase }`. `Size` carries the actual returned length;
  `ModDate` carries the actual mtime or `None` when the primitive's captured
  epoch fallback is used.
- Producers: `FileLayer::file_size` / `file_mod_date` behind
  `Host::file_size_io` / `file_mod_date_io`, used only by
  `pdfutil::file_size_observed_io` / `file_mod_date_observed`. Exactly one
  receipt per probe call (typed in `FieldSensitive`, unchanged generic full
  `Stat` in `Enabled`); journal `Stat` diagnostics unchanged.
- Generic full `Stat` remains for PDF import identity (`stat_identity`) and
  any V1 consumer. `Read`/`SourceOpen`/`OpenInput`/lookup/local-world/
  continuity receipts unchanged.
- `FieldSensitive` edited reuse is explicitly unavailable:
  `EditUnavailableReason::FieldSensitiveEditNotReady` at snapshot capture and
  main-source baseline capture. `validate_readset` fails closed on any
  `MetaProbe`; an armed guard poisons on a scalar probe. `main_is_unambiguous`
  and raw-metadata-utility detection classify `MetaProbe` as a main metadata
  observation, so size/date on `main.tex` cannot open a bypass.
- Ordinary `Disabled` path adds no receipt work, IO, hashing or traversal.

## Tests actually run (focused, not the supplied 738 suite)

Focused binary `/var/tmp/lrs-field-sensitive-p0-2026-11-16/helpers/lrs_vm-field-sensitive-p0`
(105440256 B, SHA-256
`41baf00561a816b9c8fd10e9b17a7a8f3f9eaea1b483634eb0c30759271438b3`):

- `session::observation_tests`: **23 passed / 0 failed** (includes actual
  size/mtime, missing-target honesty, Enabled full-Stat unchanged, Disabled
  no probes, overlay/owned generation phases and single receipt, PDF-import
  full Stat).
- `session::edit_admission_tests`: **38 passed / 0 failed** (includes
  `FieldSensitive` admission refusing with the typed error before writes).
- `session::continuity_tests`: **33 passed / 0 failed** (includes unchanged
  `continuity_normal_aux_old_c_refuses_and_fresh_c2_captures`).

Total 94 focused tests, all green. This is **not** a new full-suite result:
the supplied baseline remains 738 passed / 0 failed / 66 ignored / schema 33.
Logs and exact test list are beside this file; commands were:

```sh
CARGO_INCREMENTAL=0 CARGO_TARGET_DIR=/var/tmp/hyperref-canonical-role-2026-11-15/target \
  TMPDIR=/var/tmp cargo test -p lrs-vm --lib --offline 'session::observation_tests'
# same for session::edit_admission_tests and session::continuity_tests
```

Disk headroom after the build/helper: 2033176576 B free (above the 1.5 GiB
floor). No cleanup was performed; source/history/proofs/helpers/formats are
untouched.

## Deliberately not done / P1 handoff

- No scalar readset/runtime/commit/profile validator; no positive-only edited
  API. `FieldSensitive` edited reuse must stay unavailable until P1 completes:
  dispatch admission/runtime/commit by probe kind, keep `Lookup` absence/
  retarget and local-world exact, preserve full import `Stat`, then run the
  ranked proof matrix.
- No first normal-article C→P0→E1→E2 reuse proof, no changed-aux fresh-C2
  proof, no date-`None`-under-date-policy dynamic proof, no real-paper repeat
  claim, no performance claim, no support promotion or merge.
