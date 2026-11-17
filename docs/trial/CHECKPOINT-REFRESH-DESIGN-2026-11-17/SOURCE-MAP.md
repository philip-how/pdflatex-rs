# Source map: current checkpoint/edit/publication seams and proposed staged additions

Status: source audit at `24aa681b` (inherits protected source `18e58220`).
No source was modified. Line numbers are current checkout line numbers.

## 1. Current source facts that constrain the design

### Session, request and world

| Seam | Current facts | Consequence |
|---|---|---|
| `Session` ([mod.rs:298](../../../crates/lrs-vm/src/session/mod.rs#L298)) | `identity`, `env`, `profile`, `resolver`, `resolver_baseline`, `format`, `startup`, `continuity: Option<ContinuityHandle>`; owner is beside the VM. | New generation belongs on the existing owner, not inside `Vm`/`FileLayer`. |
| `Session::start` ([mod.rs:590](../../../crates/lrs-vm/src/session/mod.rs#L590)) | Clears resolver caches; registers one source request; captures the local baseline once; initializes `ExpectedLocalWorld` from captured facts; mints a deferred ticket; allocates a new `RunToken` only after successful setup ([mod.rs:629](../../../crates/lrs-vm/src/session/mod.rs#L629), [mod.rs:696](../../../crates/lrs-vm/src/session/mod.rs#L696), [mod.rs:713](../../../crates/lrs-vm/src/session/mod.rs#L713)). | A fresh Session is a real new physical `SourceOpen`/world. It cannot prove an edited branch's history. |
| `request_source_revision` ([mod.rs:515](../../../crates/lrs-vm/src/session/mod.rs#L515)) | Explicit request event for every revision; epoch advances before ticket mint. | Branch capture must still use the branch's `E`; promotion must require no newer request. |
| `PublicationOwner` ([continuity.rs:364](../../../crates/lrs-vm/src/session/continuity.rs#L364)) | `owner_id`, `key`, `latest_source`, `request_epoch`, `head`, `state: Uninitialized/Current/Unknown`. | Add generation here as the single retirement counter. No owner reseed. |
| `ContinuityTicket` ([continuity.rs:178](../../../crates/lrs-vm/src/session/continuity.rs#L178)) | Owner id, key, requested source, request epoch, expected head, source digest, binding. | Add generation; every publication guard must compare it. |

### Snapshot capture and lineage

| Seam | Current facts | Consequence |
|---|---|---|
| `SnapshotIdentity` ([snapshot.rs:219](../../../crates/lrs-vm/src/session/snapshot.rs#L219)) | `session: Arc<()>`, cwd, format SHA. | Add generation; `same_session` must compare it for promotion retirement. |
| `SnapshotLineage` ([snapshot.rs:162](../../../crates/lrs-vm/src/session/snapshot.rs#L162)) | `Original { run }` or `EditedDescendant { run }`; `is_original`; `into_edited`. | Add a separate `StagedReplacement { run }`; `run()` and `into_edited()` must handle it, while `is_original` stays false. Do not flip descendants to Original. |
| `SessionSnapshot` ([snapshot.rs:228](../../../crates/lrs-vm/src/session/snapshot.rs#L228)) | `identity`, `boundary`, `source_arg`, `capture_id`, `edit_baseline`, `vm`, `lineage`, `continuity`. | Add only staged binding/provenance fields; no owner handle in VM. |
| `CompileAttempt` ([mod.rs:773](../../../crates/lrs-vm/src/session/mod.rs#L773)) | `vm`, phase/status, session identity/cwd/format, continuity ticket, lineage. | Add an edited-branch `branch_token` only; ordinary attempts stay `None`. |
| `CompileAttempt::snapshot` ([snapshot.rs:363](../../../crates/lrs-vm/src/session/snapshot.rs#L363)) | Requires paused; deep clones VM; captures local baseline; calls `capture_edit_baseline`; matches ticket source; builds `ContinuitySnapshot`; validates current world. | Current path is for originals. Edited branch fails at baseline because its lines are derived. |
| `SessionSnapshot::instantiate_edited` ([snapshot.rs:553](../../../crates/lrs-vm/src/session/snapshot.rs#L553)) | Deep clones, calls `edit::derive`, rebinds output preconditions, attaches admission ticket, marks lineage `EditedDescendant`. | Staged snapshots must use this same path after selection; no new instantiate semantics. |
| `same_session` ([snapshot.rs:534](../../../crates/lrs-vm/src/session/snapshot.rs#L534)) | Pointer-equals session, cwd and format. | Add generation equality for old pool/lease refusal. |

### Edit admission, derivation and guard

| Seam | Current facts | Consequence |
|---|---|---|
| `MainSourceBaseline` ([edit.rs:147](../../../crates/lrs-vm/src/session/edit.rs#L147)) | canonical/entry path, symlink, inode/nlink at open, `open_seq`, origin, raw len/hash, translated line hash/count, xord. | A derived source can reuse the shape, but must preserve provenance and not claim a new open. |
| `EditSnapshotBaseline` ([edit.rs:188](../../../crates/lrs-vm/src/session/edit.rs#L188)) | `Available { source, prefix }` or typed unavailable. | Staged capture needs a derived `Available` built from the branch, not from the original `SourceOpen`. |
| `EditGuard` ([edit.rs:250](../../../crates/lrs-vm/src/session/edit.rs#L250)) | Readset, parent source, admitted raw hash/len, late resources/hashes/lookups/scalar probes, poison. | This is the branch's exact admitted-revision proof. `capture_derived` may trust its digest only after independent actual-byte and line-bank checks. |
| `capture_main_source_baseline` ([edit.rs:1565](../../../crates/lrs-vm/src/session/edit.rs#L1565)) | Commit-time source identity from the single original file-0 `SourceOpen`; no cursor requirement. Used when a ticket has no bound main. | Not sufficient for staged capture: it cannot bind edited lines/current prefix. Keep it unchanged. |
| `capture_edit_baseline` ([edit.rs:1656](../../../crates/lrs-vm/src/session/edit.rs#L1656)) | Requires one file-0 `SourceOpen`; `file.lines` must equal original `line_count`/translated hash; actual disk/overlay bytes must equal original raw hash; checks raw utility/second open/alias/nlink; captures prefix. | The exact current RED for edited branches: derived lines fail the original line/raw checks. Do not weaken this original path. |
| `capture_prefix` ([edit.rs:1896](../../../crates/lrs-vm/src/session/edit.rs#L1896)) | Validates current main level/cursor/buffer, endline char, pending token, line boundary and hashes; emits `MainPrefixIdentity`. | Reuse unchanged for derived capture; it is the cursor proof, not a source-open proof. |
| `admit` ([edit.rs:2040](../../../crates/lrs-vm/src/session/edit.rs#L2040)) | Verifies snapshot identity/source/prefix; reads edited bytes; checks raw prefix and unread suffix; builds readset + continuity admission; validates readset/env; returns replacement lines and ticket. | Staged snapshots still use this unchanged full admission after selection. |
| `derive` ([edit.rs:2274](../../../crates/lrs-vm/src/session/edit.rs#L2274)) | Truncates/replaces only `files[0].lines[next..]`, updates memory overlay, rebinds resolver, installs guard with **`admission.source` (parent)** and edited digest/length ([edit.rs:2314](../../../crates/lrs-vm/src/session/edit.rs#L2314)). | This is why `capture_edit_baseline` cannot simply be called on the branch, and why a derived provenance record is mandatory. |
| `build_readset` ([edit.rs:2236](../../../crates/lrs-vm/src/session/edit.rs#L2236)) | Copies ledger observations, local baseline, resolver baseline, env/cwd; continuity admission supplies `expected_world`. | Staged snapshots retain immutable branch observations; no new observations are fabricated. |
| `build_continuity_admission` ([edit.rs:2109](../../../crates/lrs-vm/src/session/edit.rs#L2109)) | Requires key match, owner epoch > snapshot capture epoch, latest source/world; verifies source request; builds `main` from admitted bytes; mints bound ticket. | Next edit after promotion uses this exact admission; no re-ticket at promotion. |
| `EditGuard::revalidate` ([edit.rs:643](../../../crates/lrs-vm/src/session/edit.rs#L643)) | Re-reads source, checks admitted hash/len/nlink or overlay hash; revalidates late lookups/resources/scalars; then full readset. | Branch commit cannot succeed with a stale source or late resource; promotion can rely on commit success, then re-check source/world. |

### Continuity identity and commit

| Seam | Current facts | Consequence |
|---|---|---|
| `MainSourceIdentity` ([continuity.rs:988](../../../crates/lrs-vm/src/session/continuity.rs#L988)) | Canonical/entry path, job, origin, raw len/hash, inodes; `verify_current` checks current source; `protects` blocks output aliases. | Derived source identity uses `from_admitted` with edited bytes and current inode; no new source-open fiction. |
| `verify_source_request` ([continuity.rs:1122](../../../crates/lrs-vm/src/session/continuity.rs#L1122)) | Job, origin, memory digest, exact/default/canonical path matching; no extension guessing beyond default `.tex` and canonical candidate. | Staged capture and promotion call this; source revision hash is separately verified against guard. |
| `ContinuitySnapshot` ([continuity.rs:1174](../../../crates/lrs-vm/src/session/continuity.rs#L1174)) | Plain `key`, `capture_request_epoch`, `capture_head`, `world_digest`, `main`; owner handle absent. | Add `capture_generation`; staged snapshots stamp pre-commit `H` and future `g+1` in their staged binding. |
| `PublicationOwner::check_publication` ([continuity.rs:483](../../../crates/lrs-vm/src/session/continuity.rs#L483)) | Owner identity, key, Unknown, request epoch, expected head. | Add generation comparison; this is the stale-lease publication gate. |
| `mint_admission` ([continuity.rs:233](../../../crates/lrs-vm/src/session/continuity.rs#L233)) | Latest request, current world digest, actual source digest; expected head copied from owner. | After promotion, next selection mints a `g+1` ticket; old `g` ticket cannot commit. |
| `apply_verified_receipt` ([continuity.rs:518](../../../crates/lrs-vm/src/session/continuity.rs#L518)) | Applies exact delta, advances head, marks Unknown on mismatch. | Promotion does not replace this; it runs only after this has succeeded. |
| `ContinuityCommitGuard` ([continuity.rs:1194](../../../crates/lrs-vm/src/session/continuity.rs#L1194)) | Ticket, expected world, main; `verify_before_write` checks owner/world. | Generation comparison flows through `check_publication`; no new durable-write path. |

### File layer, commit and rebind

| Seam | Current facts | Consequence |
|---|---|---|
| `FileLayer` ([io.rs:387](../../../crates/lrs-vm/src/session/io.rs#L387)) | Overlay, journal, ledger, `edit_guard`, own-write capture, continuity guard; owner not inside. | Staged clone copies layer; promotion does not mutate it. |
| `rebind_output_preconditions` ([io.rs:489](../../../crates/lrs-vm/src/session/io.rs#L489)) | Checks root identities/main aliases; rebinds only output inode, single-link base, publication parent. | Future selected staged branch uses this exact seam after commit. |
| `preflight_commit` ([io.rs:1978](../../../crates/lrs-vm/src/session/io.rs#L1978)) | Re-resolves target identity/symlink/type/parent/writability. | Remains authoritative for every candidate; promotion cannot waive it. |
| `commit` ([io.rs:2409](../../../crates/lrs-vm/src/session/io.rs#L2409)) | Flushes; revalidates guard; sorts roles; preflight; continuity source/world guard before first write; plans own writes; writes log/outputs/PDF; verifies receipts; applies world delta/head. | Unchanged. A staged snapshot's later commit goes through it. |
| `plan_own_writes` ([io.rs:2092](../../../crates/lrs-vm/src/session/io.rs#L2092)) / `finish_own_writes` ([io.rs:2210](../../../crates/lrs-vm/src/session/io.rs#L2210)) | Exact pre/post regular/symlink/nlink/parent/entry facts, no coverage waiver. | Unchanged; current world post-commit is exact. |

### Retention and selection

| Seam | Current facts | Consequence |
|---|---|---|
| `SnapshotRetention` ([retention.rs:268](../../../crates/lrs-vm/src/session/retention.rs#L268)) | Capacity, pool token, monotonic ids, optional affinity, entries. | Add optional generation bound on first retain/begin and a staged set; keep active capacity semantics. |
| `retain` ([retention.rs:311](../../../crates/lrs-vm/src/session/retention.rs#L311)) | Requires same session; rejects non-original with `EditedDescendant`; checks job/key/source origin/version; duplicate capture id; id monotonic; evicts smallest id at capacity. | Preserve exactly for originals; do not teach it to accept descendants. Promotion is a separate method. |
| `select` ([retention.rs:455](../../../crates/lrs-vm/src/session/retention.rs#L455)) | Checks affinity/run/session/owner/key/Unknown/uninitialized; screens actual source prefix; request epoch; calls unchanged full `admit_main_suffix_edit` per candidate. | Add generation check before admission; keep full admission and per-candidate rejection evidence. |
| `SelectedCheckpoint` ([retention.rs:195](../../../crates/lrs-vm/src/session/retention.rs#L195)) | Holds id, snapshot, admission; `instantiate` uses `instantiate_edited`. | Old lease has old ticket generation/head; no new lease invalidation mechanism is needed beyond ticket checks. |
| `SourceAffinity` ([retention.rs:215](../../../crates/lrs-vm/src/session/retention.rs#L215)) | Canonical/entry path, symlink, origin, raw len/hash, line hash/count, xord. | Staged affinity uses derived source; old affinity remains old version. |

## 2. Proposed new fields and functions

### `session/edit.rs`

New types/operations:

```text
SourceRevisionProvenance {
  OriginalOpen { open_seq, raw_sha256, raw_len },
  DerivedFromEdit {
    base_open_seq,
    parent_raw_sha256,
    parent_raw_len,
    edit_request_epoch,
    admitted_raw_sha256,
    admitted_raw_len,
  }
}

SourceRevision {
  baseline: MainSourceBaseline,   // current edited raw/lines + original open path/origin/open_seq
  provenance: SourceRevisionProvenance,
}
```

New function:

```text
capture_derived_edit_baseline(vm: &Vm)
  -> Result<(EditSnapshotBaseline, SourceRevision), EditUnavailableReason>
```

Required behavior:

- Require exactly one file-0 `SourceOpen`; preserve its `open_seq` and parent
  raw identity for provenance.
- Require `layer.edit_guard()`; reject poisoned guard.
- Require ledger edit-admission available; reject overflow/unavailable.
- Require actual disk source (or explicitly in-scope memory overlay) to match
  `guard.admitted_raw_sha256`/length.
- Require full `file.lines == split_lines(actual, identity)` and current
  `capture_prefix` success.
- Reuse `capture_edit_baseline`'s raw-utility/second-open/alias/nlink/
  source-changed checks against the **full branch ledger**, not just the
  original prefix.
- Build a derived `MainSourceBaseline` with parent path/origin/open facts and
  current admitted raw/line facts.
- First slice requires the selected parent to be an original snapshot and
  `owner.generation == 0`; a parent that is itself `StagedReplacement` or a
  later generation is refused for promotion and uses A/fresh Session. The
  one-hop `DerivedFromEdit` record is not a persistent chain.
- Return refusal if any existing check cannot be expressed without a waiver.

No change to `capture_edit_baseline` for originals and no change to `admit`
validation order.

### `session/snapshot.rs`

New fields:

```text
SnapshotIdentity.generation: u64
CompileAttempt.branch_token: Option<Arc<()>>   // edited branch only
SnapshotLineage::StagedReplacement { run: RunToken }
StagedBinding {
  branch_token: Arc<()>,
  from_generation, to_generation,
  request_epoch, head_before, head_after,
  source: SourceRevision,
}
SessionSnapshot.staged: Option<StagedBinding>
```

New operation:

```text
CompileAttempt::snapshot_staged_replacement()
  -> Result<SessionSnapshot, SnapshotError>
```

Rules:

- paused edited branch only; continuity bound ticket; guard present/unpoisoned;
  source derived proof; owner Current; no newer request; `H`/`E`/`g` exact;
- deep clone VM once; capture derived baseline on the clone; do not mutate the
  branch;
- `lineage = StagedReplacement`, `staged.to_generation = g+1`;
- `continuity.main` derived, `capture_head = H`,
  `capture_generation = g+1`; no fake `SourceOpen`;
- `world.validate_current` at pre-commit physical world; source request verified;
- return typed refusal without installing the clone on any failure.

Modify `same_session` to compare generation. Keep `snapshot()` for originals;
do not add a branch escape hatch to it.

### `session/continuity.rs`

New field/operation:

```text
PublicationOwner.generation: u64
ContinuityTicket.generation: u64
ContinuitySnapshot.capture_generation: u64
ContinuityError::StaleGeneration { expected, actual }

PublicationOwner::promote_generation(
  from: u64, to: u64, expected_head: u64, expected_epoch: u64
) -> Result<(), ContinuityError>
```

- Requires `Current`, exact head/epoch/generation, checked `from+1 == to`.
- Sets only generation; never head, epoch, world, key or source.
- Called only by successful promotion after pool build.
- `mint`, `mint_admission`, `bind_for_commit`, `check_publication` copy/compare
  generation.
- `apply_verified_receipt` remains head/receipt based; promotion occurs after it
  and does not replay it.

### `session/retention.rs`

New types/operations:

```text
StagedReplacement {
  capacity, from_generation, to_generation,
  request_epoch, head_before, head_after,
  key, run, branch_token, source_revision,
  entries: Vec<StagedEntry>,   // bounded by capacity
}

begin_staged(&self, session: &Session) -> Result<StagedReplacement, RetainError>
StagedReplacement::capture(&mut self, branch: &CompileAttempt) -> Result<StagedId, StageError>
StagedReplacement::promote(self, pool: SnapshotRetention, session: &Session,
                           committed: &CommittedAttempt)
  -> Result<SnapshotRetention, PromoteError>
```

- `begin_staged` validates session/pool/owner/generation and takes capacity `C`;
  it does not remove old entries.
- `capture` calls the branch capture method, enforces set consistency/capacity/
  dedupe, and never mutates the old pool.
- `promote` validates commit receipt/owner/source/world/generation; rejects an
  empty set; builds a new pool with a new pool token and generation `g+1`;
  advances owner generation only after all entries are accepted; returns the new
  pool. Old pool remains generation `g` and cannot be selected after retirement.
- `retain` still rejects `EditedDescendant` and `StagedReplacement`.
- `select` adds pool/session generation equality before existing screens; all
  existing candidate rejection and full admission behavior remains.

### `session/mod.rs`

New read-only helper:

```text
Session::continuity_generation() -> Option<u64>
```

Used by `same_session` and retention checks. No public API, no new owner, no
second Session.

## 3. Current source-backed RED and current positive evidence

| Evidence | Current fact |
|---|---|
| `retention_edited_branch_is_flagged_descendant_and_capture_refuses` ([retention_tests.rs:186](../../../crates/lrs-vm/src/session/retention_tests.rs#L186)) | An edited branch `snapshot()` must fail `Unsupported` because the main edit baseline is unavailable. This is the actual current RED seam. |
| `capture_edit_baseline` original line/raw check ([edit.rs:1735](../../../crates/lrs-vm/src/session/edit.rs#L1735)) | Original `SourceOpen` line hash/raw hash no longer match the branch's derived full line bank. |
| `derive` guard install ([edit.rs:2314](../../../crates/lrs-vm/src/session/edit.rs#L2314)) | Guard source is the parent baseline; a future derived baseline must be explicit. |
| `retention_selected_lease_survives_capacity_eviction` ([retention_tests.rs:636](../../../crates/lrs-vm/src/session/retention_tests.rs#L636)) | Strong Arc leases survive eviction; generation is required to retire them safely. |
| `continuity_normal_aux_old_c_refuses_and_fresh_c2_captures` ([continuity_tests.rs:1409](../../../crates/lrs-vm/src/session/continuity_tests.rs#L1409)) | Old checkpoint refuses after changed aux; fresh C2 works. This is the changed-aux recovery precedent. |
| `continuity_field_sensitive_changed_aux_bytes_refuse_and_fresh_c2_recovers` ([continuity_tests.rs:2680](../../../crates/lrs-vm/src/session/continuity_tests.rs#L2680)) | Field-sensitive aux bytes are exact; no waiver for staged reuse. |
| `continuity_stale_head_after_admission_refuses_without_writes` ([continuity_tests.rs:1306](../../../crates/lrs-vm/src/session/continuity_tests.rs#L1306)) | Existing head guard is the model for stale staged leases. |

These are existing positives/negatives. This design does not relabel any of them
as a new-feature green.

## 4. Preserved ordinary/disabled path

No new owner, generation, staging vector, scan or hash is allocated when
`ContinuityPolicy::Disabled`. `Session::start`, `CompileAttempt::snapshot`,
`FileLayer::commit`, `preflight_commit`, ordinary `retain`/`select` and all
existing tests retain their current semantics. New capture/promotion methods are
only reachable from the opt-in staged path and do not alter original snapshot
capture.
