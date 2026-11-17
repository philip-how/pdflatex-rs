# Field-sensitive scalar P2: semantic/physical matrix and real-article control

Actual UTC 2026-11-17T10:01–10:13Z, stage stop 12:35. Same branch
`t3/field-sensitive-metadata`, checkout
`t3-280bfabf-c090f48dd579d931`. Source base `9f2c862d`, feature source commit
**`beed3fc5`**. Unmerged/no GO. Accepted trial remains a5450f42 /
738/0/66/schema33; no new full suite. Predecessor evidence is preserved
unchanged.

## What changed in this window

- Real 02010 exposed one legal-neighbour gap: an edited pass probed a newly
  discovered font `.fd` resource whose lookup was already registered as a
  bounded late resource, but the scalar runtime helper treated the probe as
  unreceipted and poisoned commit. Fix: a scalar probe is allowed only for an
  already-registered late resource target, matching the existing generic
  `check_metadata` policy; unknown late paths still fail closed. The real
  article edited pass then completed exactly.
- New focused units only; no validation was weakened.

## Actual matrix executed

All runs are against source `beed3fc5`; module logs beside this file.

| Area | Actual check | Actual result |
|---|---|---|
| Normal article | `continuity_field_sensitive_normal_aux_c_p0_e1_e2`: ordinary two-page article, real aux, no `\nofiles`, one C → P0→E1→E2 same dir; per-pass actual-prepass clean oracles | PASS, exact artifacts/terminal/status/pages/durable, aux equal P0/E1/E2, PDFs distinct, heads1→2→3, C immutable |
| Real 02010 | warm-aux P0 exact vs clean oracle; append one visible edit; same C admission | PASS: unedited P0 exact; edited admission **succeeded**, exact clean-oracle match, aux bytes stable, head2. One edited real-paper pass only; no repeated-paper claim |
| Date Some→Some | external `\pdffilemoddate` target; mtime +1 day; oracle proves formatted result differs; admission | PASS refusal `ExternalScalarDateChanged`, no writes/head change, C immutable |
| Date None fallback | pre-epoch mtime, captured `ModDate{mtime:None}`; P0 and E1 with per-pass env-aware clean oracles | PASS positive; fallback date equals oracle each pass; head1→2 |
| Date None→Some | pre-epoch → usable mtime | PASS refusal `ExternalScalarDateChanged` |
| Date Some→None | usable mtime → pre-epoch | PASS refusal `ExternalScalarDateChanged` |
| Size | same length + changed mtime | PASS admission/publish |
| Size length | changed length | PASS refusal `ExternalScalarSizeChanged` |
| Size inode | same-length same-bytes atomic replacement, new inode | PASS scalar admission/publish |
| Real read | same replacement read via `\input` | PASS refusal through inode/source identity, not scalar waiver |
| Late scalar | length changed after admission, before commit | PASS `CommitError::EditEpochChanged`, no publication/head change |
| Local world | local `main.log` mtime-only touch before admission | PASS refusal through local world |
| Changed aux bytes | same-length valid changed aux → old C; then fresh ordinary pass + new C2 | PASS old C refused via source/read hashes; fresh C2 admitted |
| Digest/range | external file digest + range; change outside range; restore; change inside range | PASS whole binding refuses both `ExternalInputChanged`; restored admits; C immutable |
| Zero-length dump | `\pdffiledump length 0` on absent path | PASS compile; no lookup/read receipt for that path |
| Lookup absence | external absence becomes present before admission | PASS refusal `AbsenceBecamePresent` |
| Provenance | ancestor symlink retarget with unchanged leaf; leaf-text retarget | PASS `ExternalScalarProvenanceChanged` |
| Phase/profile | overlay receipt vs external actual; forged Enabled policy with scalar probe | PASS `UnreceiptedExternalScalarProbe` / `ObservationPolicyMismatch` |
| Unavailable | captured failed metadata probe; late unavailable | PASS admission refusal / runtime poison; Date None distinct |
| Main utility | `\pdffilesize{main.tex}` and `\pdffilemoddate{main.tex}` | PASS conservative `MainSourceRawUtility` |
| Root replacement | FieldSensitive copy of root-replacement test at before-admission/before-rebind/before-commit | PASS all three, child facts preserved, no publication |
| V1 neighbours | full `observation_tests`, `edit_admission_tests`, `continuity_tests` modules, including output alias/hardlink/coverage, stale tickets, receipts, local worlds, lookup retargets | PASS all |
| Raw utilities | `session::tests::raw_utilities_cover_missing_zero_length_source_and_ranges` | PASS |
| Import Stat | `session::tests::imported_pdf_stat_and_reread_between_attempts` | PASS; full import Stat remains strict |

## Counts and evidence

- `observation_tests`: 27 passed / 0 failed
- `edit_admission_tests`: 43 passed / 0 failed
- `continuity_tests`: 48 passed / 0 failed
- Affected exact session tests: 2 passed
- **120 focused test names actually executed**, 0 failed. 118 are the three-module
  filter set; 2 are exact `session::tests` controls. This is not the 738 suite.
- Frozen focused helper: `helpers/lrs_vm-field-sensitive-p2` outside the repo
  at `/var/tmp/lrs-field-sensitive-p2-2026-11-17/helpers/lrs_vm-field-sensitive-p2`,
  105880952 B, SHA-256
  `5accaa49dab92c96bde6a4635772752c70b9675e470a7888d09d0d9ad075e3dc`,
  full `--list` 475 test names (477 list lines), built from the exact content committed as
  `beed3fc5`. Frozen-helper executions of the normal-aux and real-02010
  proofs are in the retained logs and evidence below; format SHA
  `a527f09a…eaea`, size 11326570, unchanged.
- `evidence/normal-aux/*` retains summary/terminal/durable/prepass for P0,
  E1, E2 and three clean oracles; `evidence/real-02010/*` retains the same
  for P0 and E1 only. Original test asserted the two clean oracles in memory
  but did not retain their artifacts; the final root packet adds oracle saving.
  Original full candidate artifacts remain in
  `/var/tmp/lrs-field-sensitive-p2-2026-11-17/evidence`.

## Remaining unknowns / not claimed

- The normal-aux fixture has no explicit everyjob/prefix replay marker; the
  exact per-pass equality, distinct edits and existing continuation tests
  cover continuation semantics, but this is not a new direct marker-count
  claim.
- No final broad native suite, genuine full-suite helper, corpus, reference,
  performance or format campaign; root-owned DS pre-review and any repairs are
  still pending.
- Real 02010: one edited pass from old C actually demonstrated; repeated
  real-paper editing and byte-stable aux for arbitrary papers are not claimed.
- Root replacement negative is a FieldSensitive copy of the shared V1 path;
  other alias/coverage negatives are the unchanged V1 controls that ran green.
- No support/GO/merge/public API/editor/speed/schema/corpus claim.
- Storage after runs/helper freeze: 3602853888 B free, above the 1.5 GiB
  floor; no duplicate target or cleanup.

Root evidence correction after PRE-review: this packet has 32 evidence files /
8 summaries, not 32 summaries. Frozen helper and original git history remain
unchanged; missing original real-oracle artifacts are not reconstructed.
