# Contract: staged replacement checkpoint generation

Status: docs-only future contract. Source base `24aa681b`; protected accepted
source `18e58220`; no implementation or GO.

This contract is scoped to one opt-in continuity Session, one document/job, one
already-admitted edited branch and one bounded staged replacement set. It is
not a general checkpoint store, automatic refresh, public API, editor protocol,
daemon, cadence or byte-budget system.

## 1. Terms and identities

| Term | Meaning |
|---|---|
| `g` | Checkpoint generation. Continuity Sessions start at 0. Only a successful staged promotion advances it to `g+1`. It is not the publication head and not a source-request epoch. |
| `H` | Publication head before the edited branch commit. |
| `E` | Explicit source-request epoch for the branch's edited revision. |
| `branch` | An attempt produced by `SessionSnapshot::instantiate_edited`; lineage is `EditedDescendant`. |
| `staged set S` | At most capacity `C` snapshots captured from one branch during its normal continuation, before commit. Not selectable. |
| `promoted pool P'` | New `SnapshotRetention` at generation `g+1`, built atomically from `S` after commit. |

Existing identities to preserve:

- `Session` identity is the process-local pointer (`Session.identity`). It is
  not a path, format name or request epoch.
- `capture_id: Arc<()>` binds an admission to one exact immutable snapshot.
- `RunToken` is group identity for one original run; it never grants publication
  permission and is not serialized.
- `DocumentJobKey { cwd, output_root, source_path, memory, job }` is the one
  active document/job scope.
- `ContinuitySnapshot { key, capture_request_epoch, capture_head,
  world_digest, main }` is plain immutable data beside the VM.
- Publication permission remains request epoch + expected head + owner identity.
  `capture_id` and `RunToken` are not tickets.

New generation is an additional retirement dimension. It does **not** replace
source-request epoch, publication head, owner identity, `capture_id` or the
main-source baseline.

## 2. Preconditions for staging

Staging is a new explicit operation on a paused edited branch. It is allowed
only when all are true:

1. `CompileAttempt.phase == Paused` and `paused_at` is a real supported boundary.
2. `lineage == EditedDescendant` and the path came from
   `instantiate_edited`, not an original snapshot.
3. The attempt has a bound continuity ticket from admission. The ticket owner,
   key, request epoch `E`, expected head `H` and generation `g` match the live
   owner.
4. The owner state is `Current(_)`; not `Uninitialized` and not `Unknown`.
5. `layer.edit_guard()` exists, is not poisoned, and carries the parent
   `EditReadset`, original `MainSourceBaseline`, admitted edited raw
   `sha256`/length and its late-resource/lookup/scalar receipts.
6. The observation ledger is enabled, edit-admission available, not overflowed,
   and still has the single original file-0 `SourceOpen`; no second main
   source/alias/raw-utility receipt has appeared.
7. Actual current source bytes still match the guard's admitted digest/length.
8. The full current `FileData.lines` equal `split_lines(actual edited raw,
   identity)` and the current cursor produces a valid `MainPrefixIdentity` with
   an unread suffix.
9. `ExpectedLocalWorld::validate_current` and root identities still match the
   pre-commit physical world.
10. No newer source request has been registered after `E`.
11. First source slice only: `owner.generation == 0`, so the branch parent is
   from the original generation. Staging after a promotion uses A/fresh Session
   until a separate multi-generation provenance contract exists.

If any check fails, `StagedCaptureRefused` is returned before any snapshot is
installed, any durable file is touched, or any owner counter changes. The branch
remains paused and usable.

### Derived source provenance (critical)

`edit::derive` currently rewrites only `files[0].lines[next..]` (or a memory
overlay) and installs:

```text
EditGuard {
  readset: admission.readset,
  source: admission.source,          // parent MainSourceBaseline
  admitted_raw_sha256: edited raw,
  admitted_raw_len: edited raw length,
  ...
}
```

([edit.rs:2274](../../../crates/lrs-vm/src/session/edit.rs#L2274),
[edit.rs:2314](../../../crates/lrs-vm/src/session/edit.rs#L2314)).

The guard's `source` is deliberately the original captured baseline, not a fake
new `SourceOpen`. A staged snapshot must therefore carry **two** facts:

1. the actual current source revision (edited raw length/hash, full translated
   line digest/count, canonical/entry path, origin, inode facts); and
2. a provenance record:

```text
SourceRevisionProvenance::DerivedFromEdit {
  base_open_seq,                 // original SourceOpen sequence
  parent_raw_sha256,             // guard.source.raw_sha256
  parent_raw_len,
  edit_request_epoch,            // E
  admitted_raw_sha256,           // guard.admitted_raw_sha256
  admitted_raw_len,              // guard.admitted_raw_len
  branch_head_before: H,
}
```

No `Observation::SourceOpen` is appended, mutated or synthesized. The original
`SourceOpen` remains the only physical open receipt in the ledger. A derived
snapshot is a child of that open plus the in-memory admitted edit. Any proposal
that cannot state this provenance must refuse rather than claim a fresh open.

Initial slice scope: the staged branch's selected parent is an **original**
snapshot and the owner generation is 0. A second promotion whose parent is
itself promoted/staged is out of scope for this feature; that case uses A/fresh
Session until a separate provenance-retention design proves the chain.
`SourceRevision` still records parent hash/generation so the one-hop record is
unambiguous and a later chain cannot be silently misread as an original open.

The proof obligation is exact:

- `std::fs::read` the actual disk source (or, if memory is in scope, the
  branch's source-overlay bytes) and require hash/length equal to the guard.
- Require `split_lines(actual, identity)` to equal the full `files[0].lines`.
- Require `capture_prefix(vm, files[0].next, actual, lines)` to succeed. The
  existing function already checks cursor, buffered line, input stack,
  line-count, prefix hashes, endline char, pending control token and reswitch.
- Re-run the same main-source refusal checks as `capture_edit_baseline`:
  exactly one file-0 `SourceOpen`; identity xord; no raw utility read/stat/
  digest/range on the main alias; no `OpenInput`/second occurrence; no output
  alias; single-link disk source; source not changed before capture.
- Build the derived `MainSourceBaseline` by copying the parent's canonical
  path, entry path, symlink, origin and `open_seq`, but replacing raw length/
  hash, translated-lines hash/count with the current admitted revision. Inode
  facts remain the original open facts plus current admitted metadata.
- `MainSourceIdentity` is built with `from_admitted` and the current inode, then
  `verify_source_request` is called with the edited source digest. The request
  is still the one explicit edit request, not a new one.

If the current source no longer matches the guard, or if the line bank/prefix
cannot be proven, no staged snapshot is created. There is no fallback to
scanning disk and adopting the result.

## 3. Staged set S

Each staged snapshot is immutable and has:

- same session identity, `DocumentJobKey`, `RunToken`, job name;
- same process-local `branch_token` minted by `instantiate_edited`; entries
  captured from a different admission branch are never mixed even if they have
  the same request epoch/head/source bytes;
- `lineage = StagedReplacement { run }`, never `Original`;
- `edit_baseline` containing the derived source and current prefix;
- `continuity` with the branch request epoch `E`, pre-commit head `H`, current
  pre-commit world digest and derived `MainSourceIdentity`;
- `staged` binding with:
  - `branch_token` (opaque process-local branch identity);
  - `from_generation = g`;
  - `to_generation = g+1`;
  - `request_epoch = E`;
  - `head_before = H`;
  - `head_after = H+1`;
  - `source_revision` and its `DerivedFromEdit` provenance;
  - the branch boundary/prefix key.

`S` invariants:

- capacity `C` equal to the active pool capacity; at most `C` snapshots and at
  least one for promotion; an empty set never advances generation;
- no duplicate boundary/prefix key; a duplicate is `AlreadyStaged` or a typed
  conflict, never a second promotion candidate;
- all entries have the same session, run, branch token, key, generation pair,
  epoch, head pair and source revision;
- capture never publishes, commits, clears the old pool, advances head/epoch/
  generation, reseeds the owner or mutates the branch;
- capture of one entry is a deep clone; a later failure cannot leave a partial
  entry.

The existing `SnapshotRetention::retain` still rejects `EditedDescendant` and
continues to reject `StagedReplacement`. Promotion is the only path that can
install a staged replacement, and it is separate from `retain`.

## 4. Commit and atomic promotion

Promotion is invoked only after the branch's real `CompileAttempt::commit()`
returns success. The commit path is unchanged: flush, edit-guard revalidation,
full readset/world/source/ticket checks, preflight, durable writes, verified
receipts and head advance ([io.rs:2409](../../../crates/lrs-vm/src/session/io.rs#L2409),
[io.rs:2461](../../../crates/lrs-vm/src/session/io.rs#L2461),
[io.rs:2627](../../../crates/lrs-vm/src/session/io.rs#L2627)).

Promotion requires all of:

1. `committed.continuity_head == Some(H+1)`;
2. `owner.head() == H+1`;
3. `owner.request_epoch() == E` and `owner.latest_source` still identifies the
   branch's admitted source; no newer request;
4. `owner.state == Current(world)`; not Unknown;
5. `owner.generation == g`;
6. for a disk main source, current source still has the same canonical/entry
   path, single-link regular identity and admitted raw hash/length; for a
   memory main source, the latest request's len/hash still match (first slice
   may scope this out and use A instead);
7. `world.validate_current(&main.canonical)` and root identities still match;
8. every `S` entry still satisfies its staged invariants and generation
   `g+1`; no source/world readset is recomputed from disk and adopted.

Promotion builds a complete new `SnapshotRetention` in local state:

- new pool token (`pool_id`), generation `g+1`, capacity `C`;
- new `RetentionAffinity` with the same session/run/key/source revision and the
  derived source hash;
- exactly the `S` entries, with monotonically fresh pool ids;
- no intermixing of old generation entries.

Only after the new pool has been fully built and validated does the owner
advance `generation` from `g` to `g+1`. If building/validation fails, owner
generation, head, request epoch, old pool and old entries are unchanged; the
staged set is discarded and `S` is not partially promoted.

On success the old pool is generation `g` and all its entries/leases are stale
for new selection. The caller should replace the active pool with the returned
`P'`; a stale old pool is refused, not silently used as fallback.

This is in-memory, serial-coordination atomicity only. No crash-atomic or
filesystem-transaction guarantee is added. If the process dies after commit but
before promotion, there is no persisted staged/pool state to recover; that is a
cleanly lost refresh, not a false promotion.

## 5. Publication ownership and current world

Promotion does not create a new publication owner or a new world. It advances
only the generation on the existing owner after its current post-commit world
already contains the exact verified own-write delta.

- `ExpectedLocalWorld` after commit remains the only derived current world.
- `FileLayer::rebind_output_preconditions` is still the only physical rebind
  for a later selected branch; it changes only output target inode,
  `base.kind`/single-link regular and `publication_parent`. Buffers, positions,
  logical mtime, generations, handles, origin, aliases, journal and ledger stay
  unchanged ([io.rs:489](../../../crates/lrs-vm/src/session/io.rs#L489)).
- The staged snapshots' pre-commit output overlays are not durable truth. The
  next admission's current owner world and the existing commit preflight/
  receipt logic remain authoritative.
- A changed aux/log/PDF/other world entry after commit is either caught by
  promotion's `validate_current` or by the next admission/commit; no path
  injects old aux bytes, rewrites observations or adopts disk.
- The main source is never an own output; `MainSourceIdentity::protects` and
  the existing alias/preflight checks remain exact.

## 6. Generation, pools, leases and count cap

Add generation to the existing coordinator and snapshot identity:

- `PublicationOwner.generation: u64`;
- `ContinuityTicket.generation: u64` (copied by `mint`, `mint_admission` and
  `bind_for_commit`);
- `SnapshotIdentity.generation: u64`, compared by `same_session`;
- `ContinuitySnapshot.capture_generation: u64` for audit;
- `RetentionAffinity.generation: u64`;
- `SnapshotRetention.generation: Option<u64>`, bound on the first original
  `retain` or staged `begin_staged`. An empty pool has `None` and still selects
  as `EmptyPool`; a new original run after a promotion binds the current
  session generation on its first entry.

Rules:

- Ordinary/disabled Sessions have no continuity owner and behave exactly as
  today. Their snapshots are unchanged and no generation allocation is made.
- Initial continuity generation is 0. Original P0/edit reuse without promotion
  keeps the current tests and behavior.
- `check_publication` requires ticket generation == owner generation in addition
  to owner identity, key, request epoch and expected head.
- `SnapshotRetention::select` requires a bound pool generation equal to the
  session/owner generation and `same_session` (including generation) before
  admission; an unbound empty pool still reports `EmptyPool`.
- A staged snapshot is stamped `g+1`; it is not selectable at `g`.
- Promotion advances owner generation exactly once from `g` to `g+1` and
  returns the pool at `g+1`.
- Old strong `Arc<SessionSnapshot>` leases remain alive and immutable. A lease
  admitted before promotion carries a `g` ticket, so commit refuses
  `StaleGeneration` or `StalePublicationHead`; a lease selected from an old pool
  after promotion fails `same_session`/generation before admission. Old
  `RetentionId`s are from the old pool token and return `WrongPool` against the
  new pool.
- `RetainError::EditedDescendant` remains for ordinary edited branches.
  `StagedReplacement` is not accepted by `retain`; only promotion accepts it.

Count cap:

- `C` bounds the active pool; `C` separately bounds the staged set. Peak live
  entries can be `2C` while the old pool is still active, plus caller-held
  leases. This is a **count** bound, not a global byte/RSS bound.
- No unbounded second pool is introduced. The staged set is a fixed-capacity
  vector; exceeding `C` is a typed `StagingFull` and leaves prior entries and
  the branch intact.
- Promotion installs at most `C` entries. Dropping the old pool/leases is normal
  Rust ownership; no allocator/RSS claim is made.

## 7. Failure and lifecycle table

| Event | Required result |
|---|---|
| Branch not paused, not an admitted descendant, or no guard | `StagedCaptureRefused`; no state change. |
| Ledger overflow/unavailable, guard poisoned, late-resource/lookup/scalar overflow | `StagedCaptureRefused`; no staged entry. |
| Raw main utility/second open/output alias/`NoUnreadSuffix`/prefix mismatch | Existing typed refusal; no staged entry. |
| Source bytes/line bank differ from admitted guard | `SourceChangedSinceAdmission`; no staged entry. |
| More than `C` captures | `StagingFull`; prior set intact; branch can still finish/commit. |
| Branch commit pre-write refusal (`Preflight`, `ContinuityRefused`, `EditEpochChanged`, `StaleSourceRequest`, `StalePublicationHead`, `StaleGeneration`) | No promotion; old pool/head/generation unchanged; staged set unpromoted. |
| Branch commit `Partial` or `ContinuityUnknown` | No promotion; owner `Unknown`; no rollback/invention; fresh Session/ordinary pass required. |
| Client discards/cancels branch | Staged set and branch local effects drop; old pool untouched. |
| Promotion source/head/request/generation/world/ticket mismatch | `PromotionRefused`; generation and old pool unchanged; staged set not installed. |
| Promotion build failure after some entries | No installation; old pool unchanged; `S` dropped atomically by value. |
| Promotion success | New pool `g+1`; old generation select/lease refusal; next request can select new near-page checkpoint. |
| Stale old lease after promotion | `StaleGeneration`/`StalePublicationHead` before any durable write. |
| Stale old pool after promotion | `NeedsNewSession`/generation refusal before admission. |
| Aux/other input changed after commit | Next admission/commit's existing readset/world guard refuses; a fresh pass is required. No automatic rebase. |
| Owner `Unknown` | Staging/promotion/selection refuse; no reuse in that Session. |

## 8. Explicit non-changes

- `ContinuityPolicy::Disabled` ordinary fast path: no extra owner, generation,
  walk, hash, stat or staging allocation.
- Original snapshot capture and `capture_edit_baseline` path unchanged for
  non-staged captures.
- `edit::admit` full prefix/readset/world/resolver/env validation unchanged;
  a staged snapshot still calls the unchanged `admit_main_suffix_edit` after
  selection.
- `EditGuard` late-resource/lookup/scalar/poison validation unchanged.
- `FileLayer::preflight_commit`, `commit`, write order, own-write receipts,
  world delta, head advance and failure semantics unchanged.
- `validate_readset`, full `Stat`, scalar probes, reads, digests, ranges,
  imports, lookups, absences, retargets, raw main, second opens, aliases,
  roots/current world and runtime guards unchanged.
- Existing public/crate API surface and ordinary tests unchanged except the
  private staged path and its proof tests.
- No performance, public API, editor, daemon, cadence, COW/fork, capsule or
  schema claim.

## 9. Alternative A contract summary (fallback)

A fresh Session/new run/new pool is allowed as a separate recovery/refresh path.
It must use actual current source and filesystem; it must not use stale old
snapshots or copy oracle outputs. One fresh capture run can publish its one-pass
result directly; no preceding clean pass is needed for that factual result. If
the current edit changes semantic aux, an ordinary pass must first
produce/commit that aux before a capture run can make useful new checkpoints;
one clean pass is not a guaranteed settling proof. Settling is caller policy,
not guaranteed. The old Session must not publish concurrently; caller
serialization and retirement are obligations. Old pool selection in the new
Session is `NeedsNewSession` by session identity. A is the fallback when B's
promotion refuses, the owner is Unknown, or semantic aux changed and a fresh
pass is required.
