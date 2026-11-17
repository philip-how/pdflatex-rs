# Proof plan: repeated staged refresh generations (disk main)

Status: future test design only. No test was added or run; no build/source change.
Base root `3a1d154b`; protected source `fc4cfa57` / crates `34e9563d`; accepted
823/0/66/schema 33. This plan does not authorize implementation.

## 1. Decisive current RED (must fail before implementation)

The RED is the actual second-stage path, not a hypothetical. Drive the accepted
green through P0 -> early1 stage/commit/promote -> late1 commit, then:

1. Apply an early2 edit after the preamble and request epoch 4.
2. Select the **promoted C1 preamble** (full admission succeeds today).
3. Instantiate the branch (succeeds today).
4. Call `begin_staged` -> current
   `StageError::Unsupported("chained staged promotion is unsupported in this
   slice")`; or call `snapshot_staged_replacement` -> current
   `SnapshotError::Unsupported` at the `generation != 0` check
   ([snapshot.rs:556](../../../../crates/lrs-vm/src/session/snapshot.rs#L556),
   [retention.rs:386](../../../../crates/lrs-vm/src/session/retention.rs#L386),
   [retention.rs:422](../../../../crates/lrs-vm/src/session/retention.rs#L422)).
5. Assert no staged entry, no owner/pool/head/epoch/generation change, no
   durable file change, branch still paused.

A second, source-level RED: on that branch, call
`capture_derived_edit_baseline`; current result is `SourceRevisionMismatch`
because the guard source is the C1 derived baseline while the one receipt is the
C0 original ([edit.rs:1828](../../../../crates/lrs-vm/src/session/edit.rs#L1828)).
This is the exact seam the design generalizes. The existing `refresh_green...`
late-branch `begin_staged` refusal
([refresh_tests.rs:1303](../../../../crates/lrs-vm/src/session/refresh_tests.rs#L1303))
is the current control and must not be relabeled as a new green.

## 2. Controlled fixture and primary two-promotion sequence

Use a deterministic small/27-page article with actual page markers after the
preamble and after page25, fixed clock, batch/closed terminal/stdin, normal
stack, one serial owner, cap 4, genuine format. The fixture must expose actual
cursor/raw-prefix facts; do not infer page locations from printed labels.

### 2.1 P0 original pool and publication

1. Continuity Session, cap 4, one original `RunToken`.
2. Pause at actual `EndPreamble`, page10, page20, page25; retain originals
   `Cpre, C10, C20, C25`; assert head 0/epoch 1/generation 0, four entries,
   immutable captures.
3. Copy the actual pre-P0 inputs to a separate oracle sibling; run an ordinary
   clean oracle; compare in memory. Finish P0; exact oracle; commit head 1;
   assert durable outputs/inodes/write-through and no production reset/delete/
   mtime repair.
4. Record original fingerprints/ids/source facts; they must never change.

### 2.2 early1 -> stage C1 -> commit -> promote g1

5. Write one same-length visible prose edit **after the preamble raw prefix and
   before page10**; measure/copy the actual aux bytes; request epoch 2. Build an
   ordinary clean oracle from this pass's actual edited bytes/metadata.
6. Select the original preamble (`Cpre`), not page10/20/25. Instantiate.
7. `begin_staged` at generation 0 must succeed with the accepted parent
   semantics: parent generation 0, parent raw = anchor raw = C0, `H=1 -> 2`,
   epoch 2, `to_generation=1`.
8. Continue to actual page10/page20/page25; `capture_staged` each. Assert:
   - `lineage = StagedReplacement`, `capture_generation=1`,
     `capture_head=1`, `capture_request_epoch=2`;
   - source raw/len = A1 (the edited revision), full line bank/prefix valid;
   - provenance `original_* = C0`, `parent_generation=0`,
     `parent_raw_* = C0`, `admitted_* = A1`;
   - exactly one file-0 `SourceOpen` in the inherited ledger; no new/fake
     SourceOpen; no second main open/raw utility/output alias;
   - each entry is non-selectable; set ≤ capacity; no duplicate prefix.
9. Finish the branch; exact ordinary oracle (PDF/log/aux/named-output union/
   terminal/status/pages); commit head 2; seal present; promote g1. Assert pool
   generation 1, affinity source/revision witness = A1/g1/parent0/anchor C0,
   owner head 2/epoch 2/generation 1, staged set empty; old pool/ids/leases/
   direct snapshots stale (generation/head) before any write; old captures
   unchanged.

### 2.3 late1 (first refresh use, no promotion)

10. Write one same-length late edit **after page25**; measure aux; request
    epoch 3; ordinary oracle from actual bytes/metadata.
11. Select the promoted C1 page25 (not C1 preamble, not old C0); assert
    `capture_generation=1`, staged provenance/source A1, full admission ran.
12. Finish; exact oracle; commit head 3; generation remains 1; old C1 snapshots
    immutable. This is the accepted first-refresh behavior.

### 2.4 early2 from promoted preamble -> stage C2 -> commit -> promote g2

13. Write a second same-length early edit **after the preamble and before
    page10**; measure aux; request epoch 4; ordinary oracle from actual
    bytes/metadata.
14. Select the **promoted C1 preamble** (not C0; not C1 page10/20/25). Assert
    its `capture_generation=1`, source A1, provenance parent0/anchor C0, and
    that its prefix is a byte prefix of the actual A3 edit. Full admission must
    succeed.
15. Instantiate; `begin_staged` at generation 1 must now succeed **only** with
    parent witness == live pool revision (g1, A1, anchor C0). A parent claimed
    as C0 or any other source/generation must refuse.
16. Continue to actual page10/page20/page25; `capture_staged` each. Assert:
    - `from_generation=1`, `to_generation=2`, `capture_generation=2`,
      `capture_head=3`, `head_after=4`, `request_epoch=4`;
    - source raw/len = A3; full actual line bank and prefix/cursor proven;
    - provenance `original_* = C0` (unchanged), `parent_generation=1`,
      `parent_raw_* = A1`, `admitted_* = A3`;
    - one file-0 receipt remains the C0 open; no fake open; no Original relabel;
    - inherited late obligations/poison/budgets present and not reset;
    - set capacity/dedupe/same-branch/same-source invariants hold.
17. Finish; exact oracle; commit head 4; seal present; promote g2. Assert new
    pool generation 2, affinity revision witness = A3/g2/parent1/anchor C0,
    owner head 4/epoch 4/generation 2, staged set empty; old gen1 pool/ids/
    leases/direct snapshots stale before any write; all old captures unchanged.

### 2.5 late2 after both promotions

18. Write one same-length late edit **after page25**; measure aux; request epoch
    5; ordinary oracle from actual bytes/metadata.
19. Select the **new C2 page25**, not old C1 page25 and not preamble. Assert:
    `capture_generation=2`, staged provenance parent1/anchor C0/source A3,
    actual page25 prefix length/next-line, full admission at epoch 5.
20. Finish; exact oracle; commit head 5; generation stays 2; durable outputs/
    inodes/write-through exact; no reset/delete/mtime repair/extra clean pass;
    old captures remain immutable; production never ran a hidden ordinary pass
    between early2 commit and late2 selection.

### 2.6 Facts recorded at every pass

For each production pass and each staged/selected snapshot record actual:
`request_epoch`, owner head before/after, generation, staged from/to,
`capture_generation`, `capture_head`, source raw len/SHA-256, translated-line
hash/count, boundary, prefix raw len/SHA/next-line, capture id, pool id,
selected id, seal head/epoch/generation/source/main/world, commit status/pages,
artifact/terminal bytes, durable names/inodes and oracle equality.

## 3. Exact oracle rules (no resets, no extra clean pass)

- Every production pass gets an independent **ordinary clean oracle** in a
  separate sibling context, copied from that pass's actual pre-attempt input
  bytes and metadata (including the edited source and aux). Oracles are compared
  in memory and retained separately; never adopted into production.
- Require exact PDF/log/aux and the full named-output union bytes, terminal
  bytes, status/pages, commit paths/lengths/head and durable files. Do not seed
  an oracle from stale post-compile outputs.
- Same production directory for P0 -> early1 -> late1 -> early2 -> late2. No
  reset, delete, restore, re-copy, mtime rewrite, extra production clean pass,
  retry or threshold rescue.
- Preserve/hash all old snapshots, pool entries, leases, staged sets and
  receipts. A capture fingerprint or retained original must not change.
- Record failures as results, not retries. No hidden fallback to a fresh
  Session inside a production pass.
- The only ordinary clean Sessions are the separate oracle contexts. Count
  production file-0 `SourceOpen`/start events: P0 has one; each branch inherits
  the original ledger and adds none. Assert no duplicate production clean pass
  and no startup/prefix replay inside branches (terminal marker/counter exactly
  once per branch).

## 4. Inherited external alias across two promotions (decisive transitive test)

Fixture: an external valid TFM alias outside the document/output roots is
looked up and read by an actual producer in the early1 branch before C1
staging. Its canonical file bytes/dev/inode/nlink stay unchanged. It is **not
looked up again** in the later suffix, so only the inherited obligation can
protect it. Mutate only the symlink text from an absolute target to a relative
path that resolves to the same canonical file (the accepted same-canonical
mutation), then also test an equivalent leaf/ancestor spelling change.

| Case | Mutation point | Required refusal | State after refusal |
|---|---|---|---|
| stable | none | exact late2 publication | head 5/generation 2, exact oracle |
| A | after C1 promotion, before early2 admission | `LateLookupIdentityChanged` via inherited lookup at full admission | no branch/admission, no staged entry, no write; head 2/gen 1 unchanged |
| B | after early2 admission, before early2 commit (before or after C2 capture) | `CommitError::EditEpochChanged` with `LateLookupIdentityChanged` before durable effects | no seal, no promotion; head 3/gen 1/world unchanged; branch discarded; any captured set is not promotable and is cancelled |
| C | after C2 promotion, before late2 admission | `LateLookupIdentityChanged` via inherited lookup at full admission | no branch/admission, no write; head 4/gen 2 unchanged |
| D | after late2 admission, before late2 commit | `EditEpochChanged` with `LateLookupIdentityChanged` before durable effects | no write; head 4/gen 2 unchanged; no promotion |
| E | stable at all four points | exact late2 publication | head 5/gen 2; one alias lookup in early1, none later; inherited resource count/hash budget preserved |

Assert the alias's canonical file is unchanged and the mutation is only link
text/spelling; this distinguishes the strong late-lookup validator from a weak
ledger replay. Do not use a forged lookup record. The stable neighbor runs
first. This matrix is required in addition to the accepted one-promotion
`refresh_promoted_late_lookup_keeps_external_alias_provenance`.

## 5. Third-generation boundedness control

After C2, run a small controlled third early edit from the C2 preamble, stage
page10/page20, commit, promote C3. Assert:

- provenance generation 3, parent generation 2, parent raw A3, anchor C0
  unchanged, request epoch/new head exact;
- pool generation 3, old gen2 pool/leases/direct snapshots stale; staged set
  empty; distinct retained snapshots ≤ 2C plus caller leases; no edit-chain
  vector/history field; witness/anchor size constant; no per-generation budget
  reset;
- late-obligation counters are cumulative and still bounded; one exact small
  oracle for the third pass; no reset/delete/mtime repair/extra clean pass.

This control proves the mechanism generalizes; it is not a third full 27-page or
real-paper performance campaign.

## 6. Real 2401.02010 control

Repeat the primary on the retained real stable-aux fixture, cap 4, actual
`EndPreamble`/page10/page20/page25, using the accepted early line-178 edit and
late line-1520 edit plus a second same-length early/late pair. Before each edit,
measure that the aux bytes are byte-identical; do not assume stability. Require:

- early1 stage at actual page10/20/25, exact commit, promote g1;
- late1 selects the new page25, exact commit;
- early2 from the promoted preamble, stage/promote g2;
- late2 selects the **new C2 page25**, exact publication at head 5/gen 2;
- per-pass ordinary oracles from actual edited bytes/metadata; same production
  directory; no resets/deletes/mtime repair/extra clean pass; immutable old
  captures; exact named-output union/terminal/status/pages/inodes.
- If the chosen second edit changes aux, stop this control and use the
  changed-aux/fresh-pass negative; do not claim settling. Record capture
  overhead but do not optimize or use it as a performance exit.

## 7. Negatives ranked by new invariants (not blind suite repetition)

### 7.1 Parentage, anchor and generation (new)

| Negative | Setup | Required result |
|---|---|---|
| `negative_repeated_parent_not_pool` | At g1, stage a branch whose parent witness is C0/another source | `StageError::Unsupported`/`DifferentBranch`; no entry; branch usable |
| `negative_repeated_parent_generation` | Claim parent generation 0 at g1, or g at g0 | Refusal; no entry; g0 guard intact |
| `negative_repeated_anchor` | Change original seq/raw/line/xord in the witness vs the one receipt | `SourceRevisionMismatch`; no entry; no fake open |
| `negative_repeated_generation_skip` | Promote g1->g3 or g0->g2 | `StaleGeneration`/`Overflow`; no swap |
| `negative_repeated_double_promote` | Promote the same set twice | `NoStaged`/generation/head refusal; no duplicate pool |
| `negative_repeated_stale_lease` | Hold a g1 lease, promote g2, instantiate/commit | `StaleGeneration` before clone/write; durables unchanged |
| `negative_repeated_stale_pool` | Select old g1 pool after g2 | `NeedsNewSession`; no admission/write |
| `negative_repeated_old_id` | Remove an old id from the new pool | `WrongPool`; no removal |
| `negative_repeated_direct_snapshot` | Admit an old staged snapshot directly | `StaleGeneration`; no write |
| `negative_repeated_wrong_seal` | Seal from another branch/owner/key/gen | Typed seal refusal; no generation advance |
| `negative_repeated_stale_head` | Advance head between C2 staging and promotion | `StaleHead`; old pool/gen unchanged |
| `negative_repeated_stale_request` | New request after staging | `StaleRequest`; no promotion |
| `negative_repeated_stale_source` | Change source bytes/path/inode after staging | `StaleSource`; no promotion; no adoption |
| `negative_repeated_stale_world` | Change aux/output/root entry after commit before promotion | `StaleWorld`; no promotion |
| `negative_repeated_root_swap` | Replace cwd/output root preserving children | Refusal; no cross-root publish |
| `negative_repeated_cancel_retry` | Cancel staged set, then begin again | Cancel drops only; retry succeeds; no write on cancel |
| `negative_repeated_capacity` | Exceed C entries | `StagingFull`; prior set/branch intact |
| `negative_repeated_second_coordinator` | Two coordinators; one promotes | Loser stale by generation; no partial swap |
| `negative_repeated_overflow` | g = MAX-1 -> MAX, then stage | `GenerationOverflow`; pool intact |

### 7.2 Transitive obligations (new)

| Negative | Setup | Required result |
|---|---|---|
| alias A-D | Section 4 | Exact `LateLookupIdentityChanged`/`EditEpochChanged`; no writes; stable exact |
| `negative_repeated_late_resource_changed` | Change an inherited late resource after C1 or C2 staging | `LateResourceChanged` at revalidation/commit; no seal/promotion |
| `negative_repeated_late_resource_unread` | Inherit/register a late resource never read | `LateResourceUnread`; no entry/commit |
| `negative_repeated_scalar` | Change only the scalar-selected field (size/mtime) with same path | Scalar provenance/inherited check; exact selected-field semantics; no waiver |
| `negative_repeated_budget` | Add inherited lookups beyond the cumulative count/byte cap | `InheritedLateLookupOverflow` at admission; no entry; no reset |
| `negative_repeated_poison` | Poison the guard after staging | No commit seal/promotion; old pool intact |

### 7.3 Scope/unsupported and existing neighbors

| Negative | Setup | Required result |
|---|---|---|
| `negative_repeated_memory` | Memory main staging at g1 | `Unsupported` disk-only; fresh Session fallback |
| `negative_repeated_raw_second_open` | Raw utility/second main open/output alias/hardlink | Existing typed refusal; no entry |
| `negative_repeated_changed_aux` | Early2 changes semantic aux bytes | Aux-related admission/commit refusal; fresh pass/C2; no settling claim |
| `negative_repeated_changed_stat` | Same bytes, changed mtime/inode/len/nlink on a captured external file | Full `Stat`/scalar refusal; no waiver |
| `negative_repeated_changed_read` | Same-size different bytes in a captured read/open | `ExternalInputChanged`/`ExternalSourceChanged`; no adoption |
| `negative_repeated_lookup_absence` | A negative lookup becomes present (own output/shadow) | `AbsenceBecamePresent`; no waiver |
| `negative_repeated_lookup_retarget` | Ancestor/leaf symlink retarget while spelling unchanged | Retarget/alias refusal |
| `negative_repeated_disabled` | Ordinary/disabled session | No owner/generation/staging allocation; today's behavior |
| `negative_repeated_cancel_discard` | Discard branch after staging | Set/branch drop; old pool/head/gen unchanged |

Legal unchanged neighbors: `refresh_green...`, `refresh_real_02010...`,
`refresh_staged_lifecycle_capacity_cancel_and_single_active`,
`refresh_stale_head/source/request/world...`, `refresh_wrong_branch_seal...`,
`refresh_promotion_root_swap...`, `refresh_promoted_late_lookup...`,
`refresh_derived_*`, `refresh_verified_commit_seal...`,
`refresh_failed_commit...`, `refresh_stale_generation...`,
`refresh_ordinary_attempt...`, and the accepted retention/continuity tests.
Do not run one new broad campaign; map each negative to the affected existing
test and add only the repeated-generation-specific cases.

## 8. `g0` regression / equivalence

- Re-run the accepted `g0 -> g1` controlled and real controls unchanged.
- Assert the generalized provenance at g0 has `parent_generation=0`,
  `original_* = parent_* = C0`, same `capture_generation=1`, same head/epoch and
  the same refusal categories for stale/wrong/alias/second-open cases.
- Assert a caller cannot bypass the g0 guard by claiming a different parent at
  g0: the live pool revision equality refuses it.
- Assert all existing snapshots/pools/leases/fingerprints are unchanged; no
  existing positive is relabeled.

## 9. Acceptance criteria and estimate

First green acceptance requires:

1. The controlled primary two-promotion sequence with exact actual-input
   oracles, no resets/deletes/mtime repair/extra production clean pass, and
   late2 selecting the new C2 page25.
2. The alias matrix across two promotions (stable + before/after admission +
   before/after commit at both generations).
3. The new parentage/anchor/generation/overflow/stale/lease negatives.
4. The inherited resource/scalar/budget/poison negatives.
5. The gen0 regression/equivalence and ordinary/disabled neighbor.
6. The third-generation boundedness control.
7. The real 02010 control only if stable aux is measured; otherwise the
   changed-aux/fresh-pass negative is the result.

Estimate 11–14 h across two windows: RED + provenance/witness + g0 regression
2.5–3.5 h; staging/promotion/retirement/overflow 2–2.5 h; controlled green +
alias + negatives + third-gen 4–5 h; real control 1–1.5 h; pre-review/repair
1.5–2 h. First decisive controlled green about 4–5 h after the seams. No build,
test, benchmark, model, child, Arena or implementation authorization is implied
by this plan.
