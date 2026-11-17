# Field-sensitive scalar P1b: guarded activation

Actual UTC 2026-11-17T04:04–04:21Z, HARDSTOP 05:45. Same branch
`t3/field-sensitive-metadata`, source base `6629cdaa`, feature source commit
**`1dcae005`** plus follow-up unit commit **`3e2baa4d`**. Unmerged/no GO. Accepted trial remains a5450f42 /
738/0/66/schema33; this is not a new full suite.

## Activation boundary

Both staging gates are removed together with the scalar guard set:

- `EditUnavailableReason::FieldSensitiveEditNotReady` is gone;
  `edit_admission_available()` is true for a non-overflowed FieldSensitive
  ledger.
- `EditReadset` now carries the captured `ObservationPolicy`. Admission, the
  derived runtime guard and fresh commit replay use that captured policy,
  not a path/extension inference. A scalar probe under any other profile
  fails closed with `ObservationPolicyMismatch`.
- FieldSensitive legitimately mixes full `Stat` imports with scalar probes;
  only unknown/unvalidated shapes refuse.

## Guards completed

- Admission `validate_readset` dispatches `MetaProbe` by selected field:
  Size compares actual length; ModDate compares actual `Option<i64>`
  mtime/fallback; both re-check entry spelling, symlink text and **fresh
  canonical equality of `entry_path` to the recorded id even when the final
  entry is a symlink** (ancestor retarget caught).
- Captured `MetaProbeKind::Unavailable` refuses edited reuse with
  `ExternalScalarMetadataUnavailable`; a late Unavailable probe poisons.
  Ordinary compilation still emits the explicit event and returns the exact
  old size/date fallback. Valid `ModDate{mtime:None}` remains a real
  no-usable-mtime fallback and preserves `None↔Some` transitions.
- Runtime `check_scalar_probe` filters external phase **before** kind/id, so
  SourceOverlay/OwnedOutput receipts can never validate an external probe.
  Provenance compares id/entry path/symlink text; unreceipted or mismatched
  probes and profile mismatch poison immediately. Generic inode/nlink is not
  applied to a successful scalar result.
- Fresh commit replay runs the same readset validation before durable
  publication; late scalar length change refuses with
  `CommitError::EditEpochChanged` and no published bytes/head change.
- Main `\pdffilesize{main.tex}` / `\pdffilemoddate{main.tex}` remain
  conservative `MainSourceRawUtility` refusals. Lookup request/format/origin/
  absence, reads/source/openin/digest/range, full import `Stat`, local world,
  root identity, tickets and commit poison are unchanged.

## Actual focused execution

Canonical serial target (`CARGO_INCREMENTAL=0`, jobs1, TMPDIR=/var/tmp),
unfrozen test binary
`/var/tmp/hyperref-canonical-role-2026-11-15/target/debug/deps/lrs_vm-a7deaa6d1f4f3644`
(105785120 B, SHA-256
`0e20c3d89da1654f9fdb0143f38bebe68784709f63fc8c062f85df06dc87776c`,
111 matching listed names):

- `session::observation_tests`: 27 passed / 0 failed
- `session::edit_admission_tests`: 43 passed / 0 failed
- `session::continuity_tests`: 41 passed / 0 failed
- **111 focused passes**, all from source `3e2baa4d`; logs beside this file.

Headline positive: `continuity_field_sensitive_normal_aux_c_p0_e1_e2` —
ordinary two-page `article`, real byte-stable `main.aux`, no `\nofiles`, one
immutable C, original P0 then E1 and E2 from the same C in the same directory,
no reset/deletion/output-timestamp rewrite/hidden prefix replay. Each pass is
compared against a clean ordinary oracle copied from that pass's actual
prepass filesystem; PDF/log/aux/terminal/status/pages/durable bytes match the
oracle, E1/E2 PDFs differ, aux bytes are equal across P0/E1/E2, and the C
fingerprint/capture id stay unchanged with heads 1→2→3.

Focused negatives/units include: size same-length mtime pass + changed-length
refusal, same-result inode replacement passing the scalar gate while a real
`\input` read of the same replacement refuses via inode identity, date
`None→Some` fallback refusal, captured/late Unavailable refusal,
ancestor and leaf symlink retarget refusal, overlay-vs-external phase refusal,
profile mismatch, absence→present refusal, main raw metadata utility refusal,
late commit length change with no publication, changed aux bytes → old C
refusal then fresh ordinary pass/new C2 that admits again, and unchanged V1
normal-aux strict negative.

## Still required at 10 (not claimed tonight)

- Digest/range/import identity negative reruns; zero-length dump; lookup
  retarget/alias; current-root replacement; output alias/coverage regressions;
  local mtime-only late change via world.
- Real-article control; full coherent negative matrix rerun, independent DS
  pre-review/owner repairs, final native suite with genuine proofs and frozen
  helper/list/raw logs, then root Sol HIGH.
- No support/GO/merge/public API/editor/speed/corpus/schema claim. Old P0
  helper `/var/tmp/lrs-field-sensitive-p0-2026-11-16/helpers/lrs_vm-field-sensitive-p0`
  remains unchanged (451 listed names, 94 executed P0 total, build-parent
  provenance as corrected in P1A-STATUS); no new helper was frozen.

Storage headroom after focused runs: 3304652800 B free, above the 1.5 GiB
floor; no cleanup or duplicate target used.
