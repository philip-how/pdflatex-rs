# Seam map: repeated staged refresh (disk main)

Read-only audit of the current checkout at root `3a1d154b`, protected source exact
`fc4cfa57` / crates `34e9563d`. Line numbers are current. This map does not
claim the accepted suite was rerun here.

## 1. Current source facts and required changes

### Session, owner, ticket, generation

| Seam | Current fact | Required for repeated generations |
|---|---|---|
| `Session` ([mod.rs:302](../../../../crates/lrs-vm/src/session/mod.rs#L302)) | `identity`, `env`, `profile`, `resolver`, `format`, `startup`, `continuity: Option<ContinuityHandle>`; owner beside the VM. | No new owner/session. Generation stays on the existing owner; the parent witness is plain data, never a live handle inside the VM. |
| `Session::start` ([mod.rs:600](../../../../crates/lrs-vm/src/session/mod.rs#L600)) | Registers one source request, captures the local baseline once, initializes `ExpectedLocalWorld`, mints a deferred ticket; new run token after setup. | Unchanged. A fresh Session is still a new physical open/world and cannot prove a derived chain. |
| `request_source_revision` ([mod.rs:515](../../../../crates/lrs-vm/src/session/mod.rs#L515)) | Explicit request event; epoch advances before ticket mint. | Unchanged. Each edit still requests a new epoch; promotion requires no newer request. |
| `PublicationOwner` ([continuity.rs:373](../../../../crates/lrs-vm/src/session/continuity.rs#L373)) | `owner_id`, `key`, `latest_source`, `request_epoch`, `head`, `state: Uninitialized/Current/Unknown`, `generation`. | Keep the single owner; promotion advances only `generation` after the commit's verified receipt. |
| `ContinuityTicket` ([continuity.rs:178](../../../../crates/lrs-vm/src/session/continuity.rs#L178)) | Owner id/key/requested source/epoch/expected head/generation/source digest/binding. | Keep generation equality in `mint`, `mint_admission`, `bind_for_commit`, `check_publication`. No ticket is minted at promotion. |
| `check_publication` ([continuity.rs:498](../../../../crates/lrs-vm/src/session/continuity.rs#L498)) | Owner identity, key, Unknown, generation, request epoch, expected head. | Unchanged; it is the stale-lease/direct-publication gate at every generation. |
| `advance_generation` ([continuity.rs:596](../../../../crates/lrs-vm/src/session/continuity.rs#L596)) | Requires `Current`, exact `from`, checked `to = from+1`, exact head/epoch; changes only generation. | Reuse exactly, called once per successful promotion; overflow refuses before a pool swap. |
| `ContinuityCommitSeal` ([continuity.rs:1327](../../../../crates/lrs-vm/src/session/continuity.rs#L1327)) | Minted only after verified receipt/head advance; binds owner/key/branch/epoch/generation/`H->H+1`/source/main/world. | Reuse exactly. No new seal field is required if the staged parent witness is checked against the live pool at promotion. |
| `ContinuitySnapshot` ([continuity.rs:1264](../../../../crates/lrs-vm/src/session/continuity.rs#L1264)) | Key, capture epoch/head/generation, world digest, main. | Keep; staged snapshots stamp `capture_generation = to_generation`, `capture_head = H`. |
| `MainSourceIdentity` ([continuity.rs:1088](../../../../crates/lrs-vm/src/session/continuity.rs#L1088)) | Canonical/entry/job/origin, raw len/hash, inodes (open + current); `verify_current` checks path/nlink/bytes/inode list. | Unchanged; `from_admitted` still builds from the derived baseline with the current inode. |

### Snapshot capture, lineage and staged binding

| Seam | Current fact | Required change |
|---|---|---|
| `SnapshotIdentity` ([snapshot.rs:265](../../../../crates/lrs-vm/src/session/snapshot.rs#L265)) | Session pointer, cwd, format SHA; `same_session` ([snapshot.rs:709](../../../../crates/lrs-vm/src/session/snapshot.rs#L709)). | No generation field is needed; pool/owner generation checks retire old entries/leases. |
| `SnapshotLineage` ([snapshot.rs:186](../../../../crates/lrs-vm/src/session/snapshot.rs#L186)) | `Original`, `EditedDescendant`, `StagedReplacement`; `is_original` only for Original; `into_edited` maps staged to descendant. | Unchanged. Never relabel staged to Original. |
| `StagedBinding` ([snapshot.rs:223](../../../../crates/lrs-vm/src/session/snapshot.rs#L223)) | Branch token, from/to generation, request epoch, head before/after, source, provenance, current inode. | Add the parent witness/anchor to the generalized provenance; keep all existing fields. |
| `snapshot()` ([snapshot.rs:412](../../../../crates/lrs-vm/src/session/snapshot.rs#L412)) | Original-only capture; records `capture_generation = owner.generation()`; refuses edited branches because `capture_edit_baseline` cannot match derived lines. | Unchanged. Do not add a branch escape hatch. |
| `snapshot_staged_replacement` ([snapshot.rs:507](../../../../crates/lrs-vm/src/session/snapshot.rs#L507)) | Paused edited branch; ticket/owner/current world; **hard `generation != 0` refusal** ([snapshot.rs:556](../../../../crates/lrs-vm/src/session/snapshot.rs#L556)); one deep clone; generalized derived capture; staged binding; world validate. | Replace only the hard `generation != 0` refusal with the parent-witness/live-pool check; allow `g>=0`; keep everything else. |
| `instantiate_edited` ([snapshot.rs:728](../../../../crates/lrs-vm/src/session/snapshot.rs#L728)) | Checks `capture_id`, ticket generation == owner generation before cloning; deep clone + `edit::derive`; rebinds outputs; branch token. | Add the parent revision witness carried from the admission to the attempt; keep the stale-generation check before the clone. |

### Edit provenance, guard, readset, admission, derivation

| Seam | Current fact | Required change |
|---|---|---|
| `MainSourceBaseline` ([edit.rs:153](../../../../crates/lrs-vm/src/session/edit.rs#L153)) | Canonical/entry/symlink/inode-at-open/nlink-at-open/open seq/origin/raw len/hash/translated-line hash/count/xord. | Reuse. A derived baseline keeps the original open/path/inode facts and replaces only the current raw/line facts. |
| `SourceRevisionProvenance` ([edit.rs:207](../../../../crates/lrs-vm/src/session/edit.rs#L207)) | OriginalOpen or DerivedFromEdit with parent open seq/raw/epoch/admitted. No parent generation, no separate original raw/line facts. | Generalize as in [CONTRACT.md](CONTRACT.md) §2.2: original anchor facts + parent generation/raw + epoch + admitted. Keep `g0` values identical. |
| `DerivedSourceBaseline` ([edit.rs:224](../../../../crates/lrs-vm/src/session/edit.rs#L224)) | Source, prefix, provenance, current inode. | Keep; add the parent witness input and generalized provenance. |
| `EditReadset` ([edit.rs:234](../../../../crates/lrs-vm/src/session/edit.rs#L234)) | Cumulative observations + `inherited_late_lookups` (repair) + policy/local baseline/expected world/resolver/env/cwd. | Unchanged except the parent witness is carried beside it (attempt/admission), not as an observation. |
| `EditGuard` ([edit.rs:291](../../../../crates/lrs-vm/src/session/edit.rs#L291)) | Readset, parent source baseline, admitted raw hash/len, late resources/lookups/scalars, counters, poison. | Preferred: leave the guard shape unchanged and carry the parent witness on `SessionEditAdmission`/`CompileAttempt`; if placed on the guard, all direct `EditGuard::new` test call sites must be updated. Either way, late obligations stay moved by the existing path. |
| `inherit_late_obligations` ([edit.rs:335](../../../../crates/lrs-vm/src/session/edit.rs#L335)) | Moves resources, hashed bytes, lookups, scalar probes, lookup bytes, poison. | Reuse exactly; no reset/dedup weakening. |
| `validate_readset` ([edit.rs:925](../../../../crates/lrs-vm/src/session/edit.rs#L925)) | Revalidates resolver, inherited late lookups with overflow bounds, and all captured observations. | Unchanged; the inherited lookup count/bytes caps remain cumulative. |
| `validate_late_lookup` ([edit.rs:1389](../../../../crates/lrs-vm/src/session/edit.rs#L1389)) | Exact entry spelling, symlink text, canonical id, origin, then `validate_external_identity` (inode/nlink). | Unchanged; this is the strong validator that must survive both promotions. |
| `capture_edit_baseline` ([edit.rs:1962](../../../../crates/lrs-vm/src/session/edit.rs#L1962)) | Original snapshot capture; one file-0 receipt; actual bytes; full line bank; prefix; raw utility/second open/alias/nlink. | Unchanged. |
| `capture_derived_edit_baseline` ([edit.rs:1726](../../../../crates/lrs-vm/src/session/edit.rs#L1726)) | Actual bytes/line bank/prefix; one receipt; **guard source == receipt raw/line/xord** ([edit.rs:1828](../../../../crates/lrs-vm/src/session/edit.rs#L1828)); disk only; late closure. | Generalize the receipt comparison: anchor == receipt; guard source == parent witness admitted; current bytes/line bank == guard admitted. Keep every other check and the disk-only refusal. |
| `admit` ([edit.rs:2454](../../../../crates/lrs-vm/src/session/edit.rs#L2454)) | Builds source/prefix from snapshot; checks session/prefix/raw prefix/line prefix/unread suffix; readset; continuity admission; full validation. | Add the parent revision witness built from the snapshot's staged binding (or the original baseline at `g0`); everything else unchanged. |
| `build_continuity_admission` ([edit.rs:2523](../../../../crates/lrs-vm/src/session/edit.rs#L2523)) | Key/epoch/capture-generation/source-request/current-world checks; mints bound ticket. | Unchanged; it is the per-generation stale-epoch/generation gate. |
| `derive` ([edit.rs:2703](../../../../crates/lrs-vm/src/session/edit.rs#L2703)) | Truncates/replaces only the main unread suffix or overlay; rebinds resolver; installs a new guard with `admission.source` and admitted bytes. | Carry the parent witness from the admission to the attempt (or guard); keep `install_derived_edit_guard` moving late obligations. |
| `build_readset` ([edit.rs:2658](../../../../crates/lrs-vm/src/session/edit.rs#L2658)) | Copies cumulative ledger and the selected snapshot guard's `late_lookups` into `inherited_late_lookups`. | Unchanged; this is the cross-generation inheritance source. |

### Retention, staging, promotion, selection

| Seam | Current fact | Required change |
|---|---|---|
| `SourceAffinity` ([retention.rs:246](../../../../crates/lrs-vm/src/session/retention.rs#L246)) | Canonical/entry/symlink/origin/raw/line/xord. | Keep; compare to the new revision source. |
| `RetentionAffinity` ([retention.rs:275](../../../../crates/lrs-vm/src/session/retention.rs#L275)) | Session, run, key, job, source affinity. | Add the **source-revision witness** for the pool's current generation. Build it on first original `retain` (`g0`) and on promotion (`g+1`). |
| `StagedReplacement` ([retention.rs:302](../../../../crates/lrs-vm/src/session/retention.rs#L302)) | Capacity, affinity, branch token, source/main options, epoch, head before/after, from/to generation, entries. | Add the branch's **parent revision witness** and the anchor; enforce it in begin/capture/promote. |
| `SnapshotRetention` ([retention.rs:317](../../../../crates/lrs-vm/src/session/retention.rs#L317)) | Capacity, pool id, next id, generation, affinity, entries, one staged set. | Keep one coordinator, capacity `C`, one staged set; no global bytes. |
| `begin_staged` ([retention.rs:375](../../../../crates/lrs-vm/src/session/retention.rs#L375)) | Rejects already-active, empty pool, **`self.generation != 0`** ([retention.rs:386](../../../../crates/lrs-vm/src/session/retention.rs#L386)), **owner generation != 0** ([retention.rs:422](../../../../crates/lrs-vm/src/session/retention.rs#L422)), **ticket generation != 0** ([retention.rs:437](../../../../crates/lrs-vm/src/session/retention.rs#L437)); checks paused/branch/run/session/key/current world/head/epoch. | Replace the hard zero checks with: pool generation == owner == ticket == branch parent generation; branch parent witness == pool affinity witness; checked `g+1`, `H+1`. `g0` becomes the special case, not a bypass. |
| `capture_staged` ([retention.rs:465](../../../../crates/lrs-vm/src/session/retention.rs#L465)) | Calls staged snapshot capture; enforces branch/set epoch/head/generation pair; source/main equality; capacity; duplicate prefix. | Add provenance/anchor/parent-witness equality across entries and against the live pool revision. Keep capacity/dedupe. |
| `promote_staged` ([retention.rs:557](../../../../crates/lrs-vm/src/session/retention.rs#L557)) | Checks staged/seal; owner id/key/gen/head/epoch/world; seal branch/head/epoch/source/main/world; `main.verify_current`; `world.validate_current`; builds offside entries/affinity; `advance_generation`; swaps fields; clears staged. | Add: pool generation == staged from; staged parent witness == live pool affinity witness; new affinity revision witness = `{g+1, staged.provenance}`; preserve every existing check/order and overflow. |
| `retain` ([retention.rs:677](../../../../crates/lrs-vm/src/session/retention.rs#L677)) | Rejects non-original `EditedDescendant`; checks session/run/key/source; duplicate/evict. | Keep for `g0` originals. Add a refusal for an original snapshot into a promoted pool (`generation != 0`) so a promoted pool cannot be refilled with an unanchored original. |
| `select` ([retention.rs:822](../../../../crates/lrs-vm/src/session/retention.rs#L822)) | Pool affinity/run/session/owner key; **owner generation != pool generation -> NeedsNewSession** ([retention.rs:877](../../../../crates/lrs-vm/src/session/retention.rs#L877)); current bytes; prefix screen; epoch; unchanged full admission per candidate. | Keep exactly. After promotion the old pool refuses by generation; the new pool's entries are staged snapshots admitted by the same full path. |
| `clear` ([retention.rs:814](../../../../crates/lrs-vm/src/session/retention.rs#L814)) | Clears entries/affinity/staged; keeps pool id/next id. | Unchanged; it does not reset generation or any budget. |

### IO, commit, publication

| Seam | Current fact | Required change |
|---|---|---|
| `rebind_output_preconditions` ([io.rs:497](../../../../crates/lrs-vm/src/session/io.rs#L497)) | Checks roots/main aliases; rebinds only output inode, single-link base, publication parent. | Unchanged; used by every later selected branch, generation-independent. |
| `install_derived_edit_guard` ([io.rs:639](../../../../crates/lrs-vm/src/session/io.rs#L639)) | Moves prior late obligations into the new guard. | Unchanged; the transitive obligation mechanism. |
| `preflight_commit` ([io.rs:1978](../../../../crates/lrs-vm/src/session/io.rs#L1978)) | Re-resolves target identity/symlink/type/parent/writability. | Unchanged; promotion cannot waive it. |
| `commit` ([io.rs:2429](../../../../crates/lrs-vm/src/session/io.rs#L2429)) | Flush; guard revalidate; sort roles; preflight; source/world guard; plan/write/finish; receipts; head advance; seal. | Unchanged for every generation. No new durable write in staging/promotion. |

## 2. Current RED seams (actual behavior, not hypothetical)

| Evidence | Current fact |
|---|---|
| `refresh_green_stages_early_branch_promotes_and_selects_next_page` ([refresh_tests.rs:1123](../../../../crates/lrs-vm/src/session/refresh_tests.rs#L1123)) | After promotion 1, the late branch selects a promoted page25 and commits head 3, but `begin_staged` returns `StageError::Unsupported` ([refresh_tests.rs:1303](../../../../crates/lrs-vm/src/session/refresh_tests.rs#L1303)). This is the second-edit fallback: safe commit, no refresh. |
| `refresh_real_02010_early_stage_promote_late_selects_new_page` ([refresh_tests.rs:988](../../../../crates/lrs-vm/src/session/refresh_tests.rs#L988)) | Real 02010 P0/early/late one-promotion control; ends at head 3/generation 1. No second stage. |
| `snapshot_staged_replacement` generation refusal | Any staged capture after promotion 1 fails before the clone (actual `Unsupported`). |
| `capture_derived_edit_baseline` receipt comparison | A branch whose guard source is the C1 derived baseline cannot match the original receipt's raw/line facts; the current code returns `SourceRevisionMismatch` before building a baseline. |
| `refresh_promoted_late_lookup_keeps_external_alias_provenance` ([refresh_tests.rs:1608](../../../../crates/lrs-vm/src/session/refresh_tests.rs#L1608)) | One-promotion inherited alias: before admission -> `LateLookupIdentityChanged`; after admission -> `EditEpochChanged`; stable -> exact oracle. This is the precedent to repeat across two promotions, not a done repeated-generation proof. |
| `refresh_derived_source_links_original_open_and_admitted_edit` ([refresh_tests.rs:119](../../../../crates/lrs-vm/src/session/refresh_tests.rs#L119)) | `g0` provenance: parent open seq/raw == original baseline; one receipt; no new `SourceOpen`. This test must keep its values after the provenance generalization. |

## 3. Proposed additions (names are design choices, not a source diff)

```text
edit.rs
  SourceRevisionProvenance::DerivedFromEdit {
    original_* (seq/raw/line/xord), parent_generation, parent_raw_*, request_epoch,
    admitted_*
  }
  SourceRevisionWitness { generation, provenance }
  capture_derived_edit_baseline(vm, ticket, parent: &SourceRevisionWitness)
  SessionEditAdmission.parent_revision: SourceRevisionWitness

snapshot.rs
  StagedBinding: generalized provenance (+ anchor/parent facts)
  CompileAttempt.parent_revision: Option<SourceRevisionWitness>
  snapshot_staged_replacement: parent-witness/live-pool check instead of g==0

retention.rs
  RetentionAffinity.revision: SourceRevisionWitness
  StagedReplacement.parent_revision: SourceRevisionWitness
  StagedReplacement.revision: Option<SourceRevisionWitness>  // cached from entries
  begin_staged: g == pool == owner == ticket == parent.generation; checked g+1/H+1
  capture_staged: provenance/anchor/parent equality across the set
  promote_staged: staged parent == live pool witness; new affinity revision = g+1
  retain: refuse original into a promoted pool

continuity.rs
  no new generation type; reuse PublicationOwner.generation / advance_generation /
  check_publication / ContinuityCommitSeal
  (optional, not minimum: no seal parent field; the live pool equality suffices)

io.rs
  no new commit/write path; install_derived_edit_guard unchanged
```

## 4. Preserved accepted evidence paths

- Accepted source/test facts: `CHECKPOINT-REFRESH-ACCEPTANCE-2026-11-17/`
  (823/0/66, schema 33), `CHECKPOINT-REFRESH-LOOKUP-REPAIR-2026-11-17/`
  (focused 27/0, alias before/after admission, stable oracle).
- One-promotion controlled/real proofs: `CHECKPOINT-REFRESH-FINAL-2026-11-17/`
  (45 checks; page25/generation 1 facts; preserved as historical held evidence,
  not relabeled GO).
- Measurement facts/units: `REFRESH-LATENCY-2026-11-17/ROOT-ASSESSMENT.md`.
  No timing/performance claim in this design.
