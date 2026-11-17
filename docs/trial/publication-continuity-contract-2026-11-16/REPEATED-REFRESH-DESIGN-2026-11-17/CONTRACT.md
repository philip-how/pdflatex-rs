# Contract: bounded repeated staged refresh generations (disk main)

Status: docs-only future contract. Source base
`3a1d154b` (protected source exact `fc4cfa57` / crates `34e9563d`, accepted
823/0/66/schema 33). No implementation, test, build or GO is authorized by this
document. It extends the accepted [staged replacement
contract](../../CHECKPOINT-REFRESH-DESIGN-2026-11-17/CONTRACT.md) and the accepted
[lookup repair](../../CHECKPOINT-REFRESH-LOOKUP-REPAIR-2026-11-17/REPORT.md) for
the same one opt-in continuity Session/document/job, **disk main only**.

## 1. Terms and identities

| Term | Meaning |
|---|---|
| `g` | Checkpoint generation. A continuity Session starts at 0. Only a successful staged promotion advances it by exactly one. It is not the publication head or the source-request epoch. |
| `H` | Publication head before the edited branch commit. |
| `E` | Explicit source-request epoch for the branch's edited revision. |
| `C0` | The original physical revision captured by the one `SourceOpen` and its original snapshots at `g0`. |
| `C1`, `C2` | Revisions produced by the first and second committed edits and installed by promotion at `g1`, `g2`. A promoted revision is **not** Original and never becomes one by relabeling. |
| `parent revision` | The revision whose snapshot the branch selected: C0 for early1, C1 for early2. |
| `anchor` | The immutable facts of the one physical file-0 `SourceOpen`: open sequence, canonical/entry path, symlink text, origin, open inode/nlink, raw length/hash, xord hash, translated-line hash/count. |
| `source-revision witness` | `(generation, provenance)` for one revision: OriginalOpen at `g0`, or DerivedFromEdit with the anchor, parent generation/raw, request epoch and admitted raw at `g>=1`. |
| `branch` | An attempt produced by `SessionSnapshot::instantiate_edited`; lineage is `EditedDescendant`. |
| `staged set S` | At most capacity `C` snapshots captured from one branch during its normal continuation, before commit. Not selectable. |
| `promoted pool P'` | New `SnapshotRetention` at generation `g+1`, built offside from `S` after the branch's verified commit. |

Existing identities preserved: `Session.identity` (process-local pointer),
`capture_id` (one immutable snapshot), `RunToken` (one original run; never a
publication permission), `DocumentJobKey`, `BranchToken` (one instantiated
branch; not a ticket), `ContinuitySnapshot { key, capture_request_epoch,
capture_head, capture_generation, world_digest, main }`, and publication
permission = owner identity + key + request epoch + expected head + generation.

Generation is an additional retirement dimension. It does not replace the
request epoch, publication head, owner identity, `capture_id`, branch token or
main-source baseline.

## 2. Source revision provenance and the anchor

### 2.1 Current facts that constrain the design

- `edit::derive` replaces only `files[0].lines[next..]` (or the memory overlay)
  and installs `EditGuard { readset, source: admission.source (the parent
  baseline), admitted_raw_sha256/len, ... }`
  ([edit.rs:2703](../../../../crates/lrs-vm/src/session/edit.rs#L2703)).
- `capture_derived_edit_baseline` proves the branch against the actual bytes,
  full translated line bank and cursor prefix, but compares the **guard source**
  to the one file-0 `SourceOpen` receipt:
  `parent.raw_len/raw_sha256/translated_lines_sha256/line_count/xord_sha256`
  must equal the original receipt
  ([edit.rs:1726](../../../../crates/lrs-vm/src/session/edit.rs#L1726),
  [edit.rs:1828](../../../../crates/lrs-vm/src/session/edit.rs#L1828)).
  At `g0` the guard source is the original baseline, so this is correct. After
  promotion the guard source is the derived C1 baseline, so the same comparison
  fails. That is the concrete repeated-generation blocker.
- The current provenance shape is
  `OriginalOpen { open_seq, raw_len, raw_sha256 }` or
  `DerivedFromEdit { parent_open_seq, parent_raw_len, parent_raw_sha256,
  request_epoch, admitted_raw_len, admitted_raw_sha256 }`
  ([edit.rs:207](../../../../crates/lrs-vm/src/session/edit.rs#L207)). It has no
  parent generation and no separate original raw/line facts, so it cannot
  honestly describe a revision whose parent is itself derived.

### 2.2 Required provenance model

Keep the enum crate-private and plain data; do not serialize it, do not put a
live owner handle in it, and do not append any observation.

```text
SourceRevisionProvenance {
  OriginalOpen {
    open_seq, raw_len, raw_sha256,
    translated_lines_sha256, line_count, xord_sha256,
  },
  DerivedFromEdit {
    // The one physical open this revision descends from.
    original_open_seq: u64,
    original_raw_len: u64,
    original_raw_sha256: [u8;32],
    original_translated_lines_sha256: [u8;32],
    original_line_count: usize,
    original_xord_sha256: [u8;32],

    // The immediately selected revision, not the whole history.
    parent_generation: u64,
    parent_raw_len: u64,
    parent_raw_sha256: [u8;32],

    // This admitted edit.
    request_epoch: u64,
    admitted_raw_len: u64,
    admitted_raw_sha256: [u8;32],
  }
}

SourceRevisionWitness {
  generation: u64,                  // 0 for C0, g for a promoted Cg
  provenance: SourceRevisionProvenance,
}
```

At `g0`, `parent_generation = 0` and
`parent_raw_* = original_raw_* = the original open facts`; every accepted
`g0` assertion retains the same values. At `g>=1`, `parent_generation = g`,
`parent_raw_*` is the selected promoted revision (Cg), and `original_*` is still
C0. The existing `parent_open_seq` name should become `original_open_seq` so a
future implementer cannot compare it to a parent that has no open; the one
focused `g0` test is updated mechanically with the same value.

Define the **current raw** of a witness as follows: for `OriginalOpen` it is the
provenance/baseline original raw (C0); for `DerivedFromEdit` it is
`admitted_raw_*` (Cg). A parent witness is compared by
`(generation, current_raw_len, current_raw_sha256, anchor facts)`. This is the
only value a child may claim as `parent_raw_*`; it is not a caller-supplied
disk hash.

The invariant path/origin/inode/nlink facts stay in the copied
`MainSourceBaseline` (`..parent.clone()`), not duplicated in the provenance:
`capture_derived_edit_baseline` already re-canonicalizes the entry, checks the
current single-link regular inode, and compares canonical/entry/symlink/origin
against the receipt. The provenance carries only the facts that legitimately
change between revisions (raw, translated lines, xord, seq/generation/epoch), so
the witness is O(1) per revision.

### 2.3 No fake open, no relabel

- The original file-0 `SourceOpen` remains the only physical open receipt in the
  inherited ledger. No `Observation::SourceOpen` is appended, mutated or
  synthesized by staging or promotion.
- A derived revision's `MainSourceBaseline.open_seq` is the **original** open
  sequence, copied unchanged. Its `inode_at_open`/`nlink_at_open` remain the
  original open facts; the current inode at capture is a separate
  `current_inode` field and is checked against the actual metadata.
- `SourceRevisionProvenance::OriginalOpen` is used only for an actual original
  snapshot. A staged snapshot is `StagedReplacement` lineage and a branch is
  `EditedDescendant`; `is_original()` stays false. Promotion never rewrites
  lineage or provenance to Original.
- No path may adopt arbitrary disk bytes: the admitted raw must equal the
  guard's admitted hash/len, the full line bank must equal
  `split_lines(actual, identity)`, and `capture_prefix` must succeed. A failure
  returns a typed refusal and installs no staged snapshot.
- The parent is the **selected snapshot's revision**, not necessarily the
  immediately preceding disk revision. A later disk edit (for example the
  intermediate late1 edit) may already be present in the actual current unread
  suffix when early2 is admitted; the branch's prefix must still be a byte
  prefix of the admitted revision, the full admitted line bank is the actual
  current revision, and the request epoch binds that explicit request. The
  witness does not pretend to have reviewed every intermediate physical byte;
  it proves the selected prefix's origin and the actual admitted revision. This
  is the same one-hop semantics the accepted `g0` design uses for multiple disk
  edits between the original snapshot and the admitted edit.
- Admission rebuilds the parent witness from the selected snapshot and refuses
  on incoherence: for a staged snapshot it requires
  `staged.to_generation == continuity.capture_generation`,
  `staged.provenance.admitted_raw_* == edit_baseline.source.raw_*`,
  `staged.from_generation + 1 == staged.to_generation`, and a legal
  original/parent shape; for an original snapshot it uses the baseline's
  original facts as the `OriginalOpen` witness at generation 0. The branch
  carries this checked witness; it is not a caller value and not a disk hash.

### 2.4 What is trusted, inherited and independently rechecked

"Trusted" means immutable evidence created by an earlier verified step.
"Rechecked" means a live check at this edge, not a replay of the whole history.

| Edge | Trusted | Inherited | Independently rechecked |
|---|---|---|---|
| C0 original capture | Session identity, actual open bytes/metadata | ledger observations/local baseline/resolver | one file-0 `SourceOpen`; actual bytes hash/len; full line bank; prefix; raw utility/second open/output alias/nlink; source request (`capture_edit_baseline`) |
| edit1 admission | C0 snapshot baseline/`capture_id` | captured observations, local baseline, resolver | full `admit`: prefix/cursor/raw prefix/unread suffix, readset, resolver/env, world/ticket, source request |
| C1 stage | branch guard/admitted A1 | C0 anchor/provenance, late obligations | actual A1 vs guard; full line bank; prefix; one receipt vs anchor; raw utility/second open/alias/nlink; late closure; pool revision/generation |
| early1 commit | branch VM/guard | ledger | existing guard revalidate, readset/world, source/ticket/head, preflight, verified receipts, head advance |
| C1 promotion | verified commit seal + owner | staged set | seal owner/branch/gen/head/epoch/source/main/world; current source; world/roots; staged parent = pool revision; build offside; advance gen |
| late1 admission | C1 snapshot | inherited late obligations/anchor | full `admit`; generation/epoch/head; source request; prefix/actual A2 |
| early2 admission | C1 snapshot | same | full `admit`; generation/epoch/head; prefix/actual A3; inherited late lookups validated |
| C2 stage | branch guard/admitted A3 | C1 revision witness + anchor + late obligations | same as C1 stage, plus parent witness = live pool revision and parent generation |
| early2 commit | branch VM/guard | ledger | same existing commit path |
| C2 promotion | verified commit seal + owner | staged set | same as C1 promotion, `g1 -> g2`, `H3 -> H4`, source A3 |
| late2 admission | C2 snapshot | inherited late obligations/anchor | full `admit`; generation 2; prefix/actual A4 |

The design's soundness argument is an induction over **verified commits and
promotions**, not a retained edit history: each edge rechecks its immediate
parent and the immutable anchor; the previous promotion's
seal/owner/head/world checks attest the earlier edge. The design does not claim
to re-prove the entire byte history at `gN`, and it does not let a
caller-supplied generation/head stand in for the witness.

## 3. Staging at generation `g` (generalizes the accepted `g0` path)

`begin_staged` and `capture_staged` remain the only capture entry points and
remain separate from `retain`.

### 3.1 Begin

Allowed only when all hold; otherwise `StagedCaptureRefused`/`StageError` with
no staged entry, no durable write, no owner counter change, and the branch
paused/usable:

1. `CompileAttempt.phase == Paused` at a supported boundary; the accepted
   staged-capture safety preconditions remain: loaded-checkpoint tracking is
   `Disabled`, and the attempt is not done/fatal/pdf-aborted. Lineage is
   `EditedDescendant`; branch token exists; the attempt came from
   `instantiate_edited`.
2. The branch has a bound continuity ticket and a **parent revision witness**
   captured at admission. The ticket owner/key/request epoch `E`/expected head
   `H`/generation `g` match the live owner; no newer request.
3. Owner state is `Current(_)`; key/source/run/session match the pool affinity.
4. The pool has an affinity and at least one entry; its generation is `g`; the
   branch parent witness equals the pool affinity's source-revision witness
   (generation, current raw hash/len, anchor), and the guard source's
   canonical/entry/symlink/origin match the pool affinity's `SourceAffinity`.
   At `g0` this is exactly the accepted original-parent check.
5. `g.checked_add(1)` succeeds; `H.checked_add(1)` succeeds.
6. The guard exists, is unpoisoned, and carries the parent readset, original
   baseline, admitted raw hash/len, late resources/lookups/scalar probes and
   their cumulative budgets/poison.
7. The ledger is enabled, edit-admission available, not overflowed, and still
   has exactly one file-0 `SourceOpen`; no second main open/raw utility/output
   alias.
8. Actual current disk bytes still match the guard's admitted hash/len; the full
   line bank and current cursor/prefix can be proven (section 3.2).
9. `ExpectedLocalWorld::validate_current` and root identities still match the
   pre-commit physical world.

The only change from the accepted `begin_staged` is that the hard `g == 0`
refusal is replaced by the **positive** parent-witness equality in (2)/(4) and
the checked `g+1`. A branch whose parent is not the live pool revision, or whose
witness is missing/mismatched, is refused. The `g0` case is the special case
`parent_generation = 0`, `parent_raw = anchor raw`.

An original snapshot admitted at `g > 0` through a direct new-run path (outside
the promoted pool) may finish/commit as an ordinary edited branch, but its
parent witness is generation 0 while the owner is `g`; `begin_staged` refuses.
That path requires a fresh Session; it cannot promote into the existing owner.

### 3.2 Capture one entry

`capture_staged` calls `snapshot_staged_replacement` (one deep clone; no branch
mutation) and then enforces set invariants. `snapshot_staged_replacement` must:

- require paused edited branch, branch token, continuity ticket, owner
  `check_publication`, `Current` world, and the branch parent witness above;
- compute `to_generation = g+1` and `head_after = H+1` with checked arithmetic;
- deep-clone the VM once and call the generalized
  `capture_derived_edit_baseline(&vm, ticket, &parent_witness)`:
  - exactly one file-0 `SourceOpen`; no second open;
  - the receipt's original facts equal `provenance.original_*` and the copied
    baseline's open seq/paths/origin; this is the anchor check that replaces
    only the old `guard.source == receipt` raw/line comparison;
  - the guard source's raw hash/len equal the parent witness's **current raw**
    hash/len (`OriginalOpen`: original raw; `DerivedFromEdit`: admitted raw);
    the branch's selected parent is that witness;
  - actual disk bytes equal the guard's admitted hash/len; full line bank equals
    `split_lines(actual, identity)`; `capture_prefix` succeeds; unread suffix
    remains;
  - raw utility/second main open/output alias/hardlink/source-changed checks are
    the same as today, against the full branch ledger;
  - `guard_late_observation_closure` on the cumulative guard/ledger; poison and
    overflow refuse;
  - build the derived `MainSourceBaseline` with the original paths/open facts
    and the current admitted raw/translated-line facts;
  - build the new provenance:
    `original_*` copied unchanged from the parent witness (at `g0`, from the
    guard's original baseline), `parent_generation = parent_witness.generation`,
    `parent_raw_* = parent_witness current raw_*`,
    `request_epoch = E`, `admitted_* = guard.admitted_*`.
- verify the current source request and build `MainSourceIdentity::from_admitted`
  with the current inode; `world.validate_current(&main.canonical)`;
- build `StagedBinding { branch_token, from_generation: g, to_generation: g+1,
  request_epoch: E, head_before: H, head_after: H+1, source, provenance,
  current_inode }` and `ContinuitySnapshot { capture_request_epoch: E,
  capture_head: H, capture_generation: g+1, world_digest, main }`;
- install nothing unless every check passes.

`capture_staged` additionally requires: same session/run/branch token/key/
generation pair/epoch/head pair; the same source affinity and `main` across
entries; the same provenance/anchor; capacity `C`; no duplicate
boundary/prefix key. A set entry from a different admission branch is never
mixed even with the same source/head/epoch. Capture never publishes, commits,
clears the old pool, advances head/epoch/generation, reseeds the owner or
mutates the branch.

### 3.3 Set invariants

- At most `C` entries; at least one is needed to promote; empty never advances.
- All entries are immutable, deep-cloned snapshots stamped `g+1`.
- `lineage = StagedReplacement { run }`, never `Original`.
- The staged set's parent witness/source/anchor is constant.
- All entries share the same new revision witness (generation `g+1`, provenance
  with parent `g`, admitted current raw); the set may cache it from the first
  entry after checking equality across all entries. Promotion uses that cached
  witness for the new pool affinity.
- `retain` still rejects `EditedDescendant`; `retain` also refuses an original
  snapshot into a pool whose generation is not 0, so a promoted pool cannot be
  refilled with an unanchored original. Promotion is the only installer of
  staged entries.

## 4. Commit and atomic promotion `g -> g+1`

Promotion is invoked only after the branch's real `CompileAttempt::commit()`
returns success. The commit path is unchanged: flush, guard revalidation, full
readset/world/source/ticket checks, preflight, durable writes, verified receipts,
head advance and seal mint
([io.rs:2429](../../../../crates/lrs-vm/src/session/io.rs#L2429)).
The seal is minted only after the verified receipt advanced the live head
([continuity.rs:1327](../../../../crates/lrs-vm/src/session/continuity.rs#L1327));
it binds owner, key, branch token, request epoch, generation, `H -> H+1`, source
digest, main identity and world digest.

Promotion requires all of:

1. A non-empty staged set and a seal.
2. `owner_id/key` match; owner state `Current(_)`, not `Unknown`.
3. Owner generation `g` equals pool generation and staged `from_generation` and
   seal generation.
4. Owner head `H+1`, staged `head_before = H`, `head_after = H+1`, seal
   `head_before/head_after` exact, `committed.continuity_head == Some(H+1)`.
5. Owner request epoch `E` equals staged/ seal epoch; no newer request.
6. Seal source digest/main equals the staged source/main; every staged entry's
   source/provenance/main is identical, and the source affinity's raw/
   translated-line/xord facts equal the provenance's admitted/current facts.
7. The staged **parent witness** equals the live pool affinity's source-revision
   witness (generation `g`, current raw hash/len, anchor). This is the new
   parentage check; it is required in addition to the seal.
8. Current source `main.verify_current(None)` still has the same canonical/entry
   path, single-link regular identity and admitted raw hash/len; current
   `ExpectedLocalWorld::validate_current(&main.canonical)` and root identities
   still match; no source/world readset is recomputed from disk and adopted.
9. `to_generation = g+1` and `head_after` did not overflow.

Then build a complete new pool **offside**:

- new pool token, generation `g+1`, capacity `C`;
- new entries from exactly the staged set, fresh monotonic ids, no old-generation
  mixing;
- new `RetentionAffinity` with the same session/run/key/job and the new
  `SourceAffinity` + `SourceRevisionWitness { generation: g+1,
  provenance: staged.provenance }`.

Only after the new pool is fully built/validated:

1. `owner.advance_generation(g, g+1, H+1, E)` — requires `Current`, exact
   `from`, `to == from+1` (checked add), exact head and epoch; overflow refuses;
   it changes only generation.
2. Atomically in the single-threaded coordinator: assign `pool_id`, `next_id`,
   `generation`, `affinity`, `entries`; clear `staged`.

If any pre-check or build fails, generation/head/epoch/world/old pool/old
entries are unchanged; the staged set is not partially installed. If the
generation advance fails, no pool field is assigned. After the advance, the
assignments are infallible moves; there is no durable I/O. This is in-memory
serial atomicity only; no crash-atomic or filesystem transaction claim.

On success the old pool is generation `g`; its select/ids/leases/direct
snapshots are stale for new work. Dropping old Arcs is normal ownership; no
delete/reset/rollback/adoption.

### 4.1 Bounded growth across arbitrary generations

- **Witness/provenance size is O(1) per snapshot**: anchor raw/line/xord/seq
  (constant), parent generation/raw (constant), request epoch/admitted (constant)
  and the unchanged path/inode facts already in the baseline. There is no
  retained edit-chain vector and no per-generation history object.
- **Retained snapshots are O(C) per generation**: at most `C` active entries and
  `C` staged entries per coordinator. The promoted pool replaces the previous
  pool; the old pool is not chained into the new one. Peak distinct snapshots
  are `2C` plus caller-held leases; the transient promotion build shares the
  staged Arcs, so it does not deep-clone another `C` VMs.
- **Validation per edge is O(1) plus existing capped work**: parent witness
  equality, anchor receipt equality, generation/head/epoch/overflow checks are
  constant; the unchanged full admission/commit still walks the inherited
  observation ledger and the inherited late obligations, which are bounded by
  the existing cumulative caps. Promotion is `O(C)` over the staged set plus the
  existing `O(world)` validation.
- **Cumulative costs do not reset**: the ledger and late-obligation counters are
  inherited and bounded by their existing caps; a long-lived Session can
  eventually refuse on overflow and requires a fresh Session/ordinary pass.
  This is intentional bounded failure, not a settling or performance claim.
- **Proof/artefact size** is controlled by the retained `C` snapshots and the
  selected actual facts at each pass, not by `g`; logs may record each
  generation but are not authority and are not loaded as a chain.
- **No global byte/RSS bound**: the count cap is per coordinator; extra
  coordinators, caller leases and transient clones are outside it. No per-
  generation byte budget is inferred from allocator-sensitive RSS.

### 4.2 Atomic swap order and failure ownership

The only mutating order allowed is:

1. read-only promotion prechecks (owner/seal/staged set/parent/source/world/
   roots);
2. build the complete new pool entries and affinity offside;
3. `advance_generation(from, to, head_after, epoch)` exactly once;
4. assign the new pool fields and clear the staged set (infallible moves).

Any failure at 1 or 2 leaves the old pool, head, epoch, generation and world
unchanged; the staged set is not partially installed. Failure at 3 leaves all
pool fields unchanged. After 4 the old pool is retired by generation; there is
no durable write in 1-4. If the branch commit itself fails pre-write, there is
no seal and no promotion. If it fails post-write (`Partial`/`Unknown`), the
owner is `Unknown`, no seal is minted, the actual post-commit head/world stand,
and there is no rollback/reseed/adoption; the explicit recovery is a fresh pass
or fresh Session. If promotion fails after a successful commit, the post-commit
head/world are actual, the old pool remains selectable at the old generation,
and the staged set remains until cancelled or superseded; no rollback is
invented.

## 5. Coordinators, selection, leases and stale generations

- One `SnapshotRetention` coordinator per active pool: at most `C` active
  entries + `C` staged entries. Peak distinct snapshots `2C` plus caller-held
  strong leases; the transient promotion build holds at most `2C` distinct
  snapshots and `O(C)` Arc references. Count cap is not a byte/RSS bound.
- `select` requires owner generation == pool generation before screening;
  otherwise `NeedsNewSession` (generation stale). The promoted pool's entries
  continue to use the unchanged full `admit_main_suffix_edit`; branch
  `instantiate` checks ticket generation == owner generation before the deep
  clone, so a stale lease refuses before cloning.
- Old pool after promotion: select refuses by generation; old ids are
  `WrongPool`; old direct snapshot admission refuses `StaleGeneration` by
  `capture_generation`; old lease commit refuses `StaleGeneration`/
  `StalePublicationHead` before any durable write.
- Multiple coordinators: only one can promote per generation because the owner
  generation is shared. A second pool at an older generation refuses select or
  promotion `StaleGeneration`; a second pool at the same generation may select,
  but the first successful promotion advances the owner and the loser's staged
  set refuses by generation/head. No partial swap, no cross-coordinator adoption.
  The parent witness equality is revision-level, not a pool-id binding; a branch
  from the same session/run/source revision can only stage into a coordinator
  whose live pool has that exact revision, and the first promotion retires the
  other coordinator. Cross-pool same-revision staging is not a supported product
  path; it is covered by the stale-generation rules, not by a new mixing rule.
- Cancel: `cancel_staged` drops the set; old pool/head/epoch/generation
  unchanged; no durable write. Retry: a new `begin_staged` is allowed; a
  consumed/failed set is never reused implicitly.
- Capacity: `StagingFull` leaves prior entries/branch intact; the branch can
  still finish/commit.
- Generation overflow: if `g+1` overflows, staging/promotion refuses
  `GenerationOverflow`; pool/owner unchanged. Head overflow refuses likewise.
- Ordinary/disabled fast path: no owner/generation/staging allocation, no extra
  walk/hash/stat, exactly today's behavior.

## 6. Budgets, obligations, poison, overflow (no resets)

- Late lookups/resources/scalar probes and their count/request-byte/
  resource-hash counters are **moved** from the selected snapshot's guard into
  each derived guard by `install_derived_edit_guard` /
  `inherit_late_obligations`
  ([edit.rs:335](../../../../crates/lrs-vm/src/session/edit.rs#L335),
  [io.rs:639](../../../../crates/lrs-vm/src/session/io.rs#L639)). The new
  readset also carries `inherited_late_lookups` and validates them with the
  exact `validate_late_lookup` entry/symlink/canonical/inode/nlink validator
  ([edit.rs:1389](../../../../crates/lrs-vm/src/session/edit.rs#L1389)).
- No generation resets a counter. Each generation's branch inherits the
  cumulative obligations and adds its own; exceeding the existing caps refuses
  (`InheritedLateLookupOverflow`, `LateResource*`, `ObservationLedgerUnavailable`).
  Poison moves; a poisoned guard cannot stage/commit.
- The observation ledger is cumulative; no raw receipt is dropped or truncated.
  Ledger overflow/unavailability refuses edit admission/staging.
- The publication world/head/receipts are not replayed, dropped or re-derived by
  promotion. Promotion only advances generation after the commit's verified
  receipt already advanced head/world.
- No guard waiver: main source, readset, world, runtime, late closure, commit
  poison and all existing refusal paths stay exact. The new parent/anchor checks
  are additive.
- Selected-field/phase semantics: scalars retain the accepted no-inode/nlink
  selected-field semantics; actual reads/imports/full `Stat` remain strict;
  `ReadPhase` is inherited, not rewritten. Memory main sources remain
  unsupported in this slice.

## 7. Failure and lifecycle table

| Event | Required result |
|---|---|
| Branch not paused / no branch token / no lineage / no ticket / no parent witness | Typed stage refusal; no staged entry, no state change; branch usable. |
| Parent witness != live pool revision, wrong generation/run/key/session | Typed stage/promotion refusal; no entry/pool change. |
| Guard poisoned / ledger overflow/unavailable / late overflow | Typed stage refusal; no entry. |
| Source bytes/line bank/prefix differ from guard | `SourceChangedSinceAdmission` / prefix refusal; no entry. |
| Anchor vs the one receipt differs (seq/raw/line/xord/path/origin) | `SourceRevisionMismatch`; no entry; no fake open. |
| Second main open/raw utility/output alias/hardlink | Existing typed refusal; no entry. |
| More than `C` captures | `StagingFull`; prior entries intact; branch still commit-capable. |
| Commit pre-write refusal (`Preflight`, `ContinuityRefused`, `EditEpochChanged`, `StaleSourceRequest`, `StalePublicationHead`, `StaleGeneration`) | No seal/promotion; old pool/head/gen unchanged. |
| Commit `Partial`/`ContinuityUnknown` | No seal/promotion; owner `Unknown`; no rollback/invention; fresh pass/Session required. |
| Promotion seal/owner/key/gen/head/epoch/source/main/world/root/parent mismatch | `PromotionRefused`; generation/pool unchanged; staged set not installed. |
| Promotion build failure after some entries | No installation; old pool unchanged; set dropped atomically by value. |
| Promotion success | New pool `g+1`; old generation select/lease/id/direct admission stale; next late request can select the new checkpoint. |
| Changed semantic aux after a promotion | Next admission/commit's existing readset/world/source guard refuses; fresh pass/C2 required; no automatic rebase/settling. |
| Aux changed before C2 staging | `StaleWorld`/`External...`; no staged entry; fresh pass/C2. |
| Owner `Unknown` | Staging/promotion/selection refuse; no reuse in that Session. |
| Cancel/discard branch | Staged set/branch effects drop; old pool/head/gen untouched. |
| Double promotion of one set | `NoStaged`/generation/head refusal; no duplicate pool/head. |
| Stale old lease/pool/id/direct snapshot | `StaleGeneration`/`NeedsNewSession`/`WrongPool` before writes. |

## 8. Explicit non-changes and scope

- `ContinuityPolicy::Disabled` ordinary fast path unchanged.
- Original capture, `capture_edit_baseline`, `admit`, `derive`'s suffix rewrite,
  `FileLayer::preflight_commit/commit`, write order, own-write receipts, world
  delta, head advance, `rebind_output_preconditions` and all existing guards
  unchanged except the additive parent-witness plumbing and the generalized
  derived-baseline receipt comparison described above.
- Public/crate API surface, ordinary tests/semantics, schema 33, corpus
  references and formats unchanged. No public API/editor/daemon/cadence/COW/
  fork/capsule/race/crash-atomic/performance claim.
- Disk main only; memory main, second main open, raw utilities, imports/full
  `Stat`, date/scalar provenance, multiple jobs, cross-job sharing and automatic
  selection/cadence remain out of scope. A fresh Session/C2 is the explicit
  fallback for memory, changed semantic aux, owner Unknown, or a parent witness
  the implementation cannot prove.

## 9. `g0` equivalence (the existing guard must stay intact)

At generation 0 the generalized code must be a strict superset of the accepted
checks, with identical values and refusal categories:

- `parent_generation == 0`; the anchor is the original snapshot baseline; the
  parent raw/line/xord equal the anchor; the one receipt check is exactly the
  accepted check.
- Owner/pool/ticket/seal generation `0`; `to = 1`; `H -> H+1`.
- No staged entry can be created without the live pool revision equality, so a
  caller cannot bypass the old `g == 0` refusal by claiming a different parent
  at generation 0.
- The accepted `refresh_green...` and all `g0` negative/lifecycle tests pass
  unchanged; a focused equivalence assertion records the same provenance,
  generation, head/epoch and refusal categories.
- The implementation may keep a literal `g == 0` branch that calls the accepted
  checks unchanged and use the parent-witness branch only for `g >= 1`. That is
  preferred if it makes the equivalence auditable; the `g0` guard is never
  removed or weakened.
- The existing `capture_derived_edit_baseline(vm, ticket)` call used by the
  accepted `g0` test can remain as a wrapper that builds the `OriginalOpen`
  witness from the guard source; the parent-aware logic is an internal function
  used by staged capture. The `g0` test keeps its call shape and values; only
  the additive provenance fields and the `parent_open_seq` ->
  `original_open_seq` rename are mechanical.

If this equivalence cannot be shown, do not implement the generalization.

## 10. Alternatives compared

| Alternative | Size/validation | Why not chosen |
|---|---|---|
| Retain the full edit chain vector per revision | `O(g)` size and validation; unbounded history | Violates the bounded requirement; no extra soundness over the per-edge checks; duplicates the ledger. |
| Parentless anchor + current admitted flatten | `O(1)` | Loses the immediate parent; cannot prove the selected snapshot was the live pool revision or that this revision is a child of the previous generation; a coordinator/caller could mix an unrelated admitted revision. |
| Cumulative chain digest only | `O(1)` size | Self-asserted unless each edge is validated; cannot replace the anchor/receipt or the live parent equality; would be a second truth to maintain. May be added later as non-authoritative audit data only. |
| Fresh Session per edit | New physical open/world/request | Safe fallback, but resets the owner/pool and cannot refresh again without the same gap; defeats sustained editing; caller serialization/retirement burden. |
| Remove the `g0` refusal and compare only current raw/line | `O(1)` | Unsound: loses the original anchor and parent chain; allows a forged parent/relabel; forbidden. |
| One-hop linked witness + immutable anchor + live pool equality + seal (chosen) | `O(1)` per revision; `O(1)` new checks per edge; cumulative late/ledger costs remain capped | Minimum sound representation; preserves the accepted `g0` path; no unbounded history; induction over verified promotions. |

If the chosen witness cannot be carried/checked as specified, the safe
recommendation is the fresh-Session/C2 fallback plus a separate provenance-
retention design, not deleting the guard.
