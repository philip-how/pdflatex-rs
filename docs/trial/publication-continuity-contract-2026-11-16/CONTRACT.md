# Publication continuity contract

Status: source-backed design only; no implementation, test run, build or GO.
Base `7f0acf9d`; reviewed source `35b1c2c0` / `crates/1d04032f`; source
699/0/66, schema 33. Identities were not re-run or re-hashed here. Selector,
pool and retention policy remain parked.

## 1. Decision

Add one opt-in **document/job publication owner** to the session, outside the
immutable VM: one monotonic publication head plus source-request epoch,
verified post-commit receipts for our own writes, and a derived
`ExpectedLocalWorld` for the current pass-input view. Captured observations and
the captured local baseline remain immutable.

The real filesystem remains the exact pass-input authority. The owner is a
serial-coordinator object, not a VFS. Ordinary CLI, untracked sessions and
disabled profiles keep today's commit path and do no extra walks, hashes or
receipt work. The first slice retains **one** checkpoint `C` and proves
`P0 -> P1 -> P2` in one directory with no reset, restore, deletion, timestamp
rewrite or hidden prefix replay.

## 2. Separate semantic history from physical publication

### Immutable semantic history

`SessionSnapshot.vm`, `EditReadset.observations`, `EditReadset.local_baseline`,
`MainSourceBaseline` and event-time phases stay as captured
([edit.rs:190](../../../crates/lrs-vm/src/session/edit.rs#L190),
[observation.rs:155](../../../crates/lrs-vm/src/session/observation.rs#L155)).
No receipt may delete, downgrade or reinterpret an observation.

- `SourceOpen`/`Read`/`OpenInput`: bytes, ranges/lines and target identity must
  still match. Aux `A -> B` invalidates the old prefix.
- `Stat`: `len`, `mtime`, `inode`, `nlink` must still match
  ([observation.rs:183](../../../crates/lrs-vm/src/session/observation.rs#L183)).
  No metadata waiver: same bytes with a changed observed mtime refuses. If no
  captured observation binds the changed metadata, identical bytes can be
  compatible after the receipt updates only the derived world; that is a
  per-observation fact, not a path/extension rule.
- `Lookup`: absence, origin, precedence and target identity are re-resolved.
  Our own new output satisfying a captured absence is still a change
  (`AbsenceBecamePresent`), including local shadows.
- `OutputVersion`/`OutputWrite` are owned-generation history; never compared to
  durable disk and never rewritten.
- Pre-openout aux/out reads stay `ExternalInputBaseline`; rebinding must not
  relabel them `OwnedOutput` or inject new aux bytes into the VM.

### Mutable physical world (outside the VM)

The owner lives in `Session` as an explicitly shared serial handle, not inside
`Vm`, `FileLayer`, `FileEntry` or a deep-cloned VM graph. Snapshots/attempts
carry the handle **beside** the VM; `deep_clone_vm` cannot traverse it. This is
the explicit external-owner decision; no unsafe `Rc` sharing is added inside VM
state.

```text
ContinuityPolicy { Disabled (default), Enabled }
ContinuityHandle = Rc<RefCell<PublicationOwner>>
DocumentJobKey { cwd, output_root, canonical_source, job }
ExpectedLocalWorld { roots, caps, entries: Vec<LocalEntry>, world_digest }
PhysicalOutputPrecondition {
  id, entry_path, Regular, dev_ino, nlink: 1, len, sha256, parent_identity
}
ContinuityTicket {
  owner, owner_id: Arc<()>, key, request_epoch, expected_head,
  source_sha256: Option<[u8;32]>, world: Deferred | Bound(world, physical)
}
PublicationOwner {
  key: Option<DocumentJobKey>, owner_id: Arc<()>, request_epoch: u64, head: u64,
  state: Uninitialized | Current(ExpectedLocalWorld) | Unknown(String)
}
PublishedFileReceipt {
  role, id, entry_path, WriteThrough | NewRename,
  before: Absent | Regular{dev_ino, nlink},
  after: Regular{dev_ino, nlink, len, sha256}, parent_before, parent_after
}
PublicationReceipt {
  head_before, request_epoch, source_sha256, writes, directories
}
```

`ExpectedLocalWorld` is derived data, not a captured fingerprint. The original
`LocalBaselineFingerprint` remains in `EditReadset`. Future-read guards use
`ExpectedLocalWorld`; captured observations still use the original readset.

## 3. Scope, request epoch and head

Scope is one `DocumentJobKey`: canonical main source, actual job, cwd, output
root. Initial slice supports one active continuity document/job per opt-in
Session; a second key is refused with ScopeChanged and requires a fresh
Session. The prior owner is unchanged. Ordinary disabled sessions retain
their existing multiple-document behavior. Continuity requires `ObservationPolicy::Enabled`; other profiles
are typed unavailable. Snapshot baseline overflow/capture failure disables
continuity only and leaves the ordinary snapshot usable.

`Session::start` when continuity is enabled mints a deferred ticket at the
current `request_epoch` and bumps that epoch. This is the source-request
identity, so a **new memory-source request revokes old publication permission
even when the old branch's private overlay bytes are unchanged**. Snapshots
record the epoch; admission from a stale epoch returns `StaleSourceRequest`
before any durable write.

A ticket binds `expected_head = owner.head` and the request epoch. Both must
still match immediately before the first durable write. A fully verified commit
advances head by one and invalidates outstanding tickets by comparison. It does
not invalidate semantic checkpoints: the same immutable `C` may be admitted
again against the new head. `capture_id` remains the snapshot binding and never
replaces semantic validation.

## 4. Admission (read-only until a ticket is minted)

1. Require snapshot/session identity, source baseline and prefix/cursor/token
   as today ([snapshot.rs:396](../../../crates/lrs-vm/src/session/snapshot.rs#L396)).
2. Read edited bytes (disk entry path or explicit memory bytes); verify raw
   prefix and unread suffix ([edit.rs:1633](../../../crates/lrs-vm/src/session/edit.rs#L1633)).
3. Build the immutable readset from the captured ledger
   ([edit.rs:1740](../../../crates/lrs-vm/src/session/edit.rs#L1740)).
4. Check ticket owner/key/state/request epoch/head; unknown continuity refuses.
5. Validate captured observations against current disk and resolver.
6. Validate the bounded local scan against `ExpectedLocalWorld`; the main
   source is the only permitted difference, the scan detects extras/changes
   but never becomes the next baseline.
7. Verify every physical output precondition; reject symlink, hardlink,
   non-regular, uncovered or absent-expected-but-present states.
8. Mint a Bound ticket with expected-world digest, physical outputs, source
   digest and expected head. Admission never advances head or writes durable
   files; failure leaves snapshot, owner world and durables unchanged.

## 5. Publication and receipts

`CompileAttempt::commit` keeps one entry point. Without a continuity ticket it
is exactly today's `FileLayer::commit` path. With a ticket:

1. Require finished/non-fatal status as today; take the layer.
2. Flush output/log buffers only. If an edit guard exists, revalidate the
   captured readset; always validate the bounded local scan against
   `ExpectedLocalWorld` (including a deferred original `P0` ticket). The scan
   never becomes the next baseline.
3. Recheck owner/key/request epoch/expected head and physical output
   preconditions **before the first durable write**. Each captured output
   `before` state must equal `ExpectedLocalWorld`; content digests for
   previously owned outputs are checked, so same-size/same-inode log/PDF
   tamper refuses.
4. Write in existing order: log, sorted outputs, PDF. After each write verify
   and record its receipt:
   - `WriteThrough`: preexisting single-link regular, same inode, nlink 1,
     declared length/digest, unchanged parent identity.
   - `NewRename`: preexisting absence; after rename regular, nlink 1, declared
     length/digest, unchanged parent identity.
   - Directories: verify parent `(dev,ino)` before/after; update a captured
     parent entry's mtime only when that directory is itself a baseline entry.
5. Verify the receipt covers exactly the published roles and no extra path.
6. Apply the receipt to `ExpectedLocalWorld` by exact delta (created entries,
   replaced length/mtime/inode/nlink/digest, affected directories), then
   `head += 1`. Old tickets now fail by head.
7. Return `Committed` with today's `log/outputs/pdf/journal` plus receipts, and
   `CommittedAttempt.continuity_head`.

A successful publication proves **who changed the durable world**, not that an
old prefix means the same thing. That remains step 2.

## 6. Narrow physical rebinding

After `deep_clone_vm` and `edit::derive`, `instantiate_edited` rebinds only
output physical preconditions from the ticket: `FileEntry.target.inode`,
`FileEntry.base.kind` (`Regular{nlink:1}` so later selection uses write-through)
and `FileEntry.publication_parent`. Never touch `bytes`, `dirty`, output
`position`, logical `mtime`, `generation`, handles, origin, aliases, journal or
ledger events.

An output absent at capture but opened in the prefix may have been created by
`P0`; rebinding makes `P1` write through that inode while retaining the
captured overlay buffer. Symlink, `nlink != 1`, uncovered path or ambiguous
receipt refuses before publication in continuity mode. Ordinary commit keeps
the old symlink/hardlink behavior.

## 7. Failure states

- `StaleSourceRequest` / `StalePublicationHead`: refuse before any write.
- `ContinuityRefused`: ticket, world or physical precondition failed before the
  first durable write; durables untouched.
- `EditEpochChanged`: captured-history validation failed; no write.
- `CommitError::Partial`: part of the transaction is durable; mark owner
  `Unknown`; no delete, restore or invented rollback.
- `ContinuityUnknown`: post-write receipt/advance verification failed; mark
  `Unknown` and stop reuse for that Session. Explicit recovery is a fresh
  ordinary pass or fresh Session, never a durable reset.

No crash-atomic multi-file or race-free claim is added. Existing
no-concurrent-filesystem-mutation limits remain.

## 8. Limits, estimate and deferred work

Initial: one retained checkpoint, one active document/job, single-link regular
outputs covered by captured roots, disk or memory main source, stable feedback
inputs, serial coordination. Background settling is deferred, but when added it
must run only for the latest source/head and must invalidate/recheckpoint on
aux-input promotion. Deferred also: dependency discovery, multiple
jobs/checkpoints, subsecond mtime metadata, outputs outside roots,
symlink/hardlink reconciliation, late packages, cross-job sharing, selectors,
pools, COW/fork, frozen-preview VFS, durable manifests/crash recovery, public
API and external-tool automation.

**Estimate:** 8-11 hours across two windows: owner/ticket/world and session
wiring 2h; admission/guard/rebind 2.5h; receipts/preflight/commit/failure
states 2.5h; P0/P1/P2 and negative proofs 2.5h; debug plus one focused
pre-review 1.5-2h. No performance claim is made.

## 9. Source checks that constrain the design

- No request epoch, source revision, publication head or owner exists today;
  all above are new, not recoverable from `capture_id` or `Session.identity`.
- `Committed` has only paths/lengths; the PDF `Published` event is recorded
  while staging bytes, before durable commit, so it is not a receipt.
- `preflight_commit` already checks old inode/type/absence; a baseline-only fix
  is insufficient. `FileLayer` commit consumes the layer, so receipts must be
  built inside commit after each write.
- `revalidate_local` compares full entries including mtime; a blanket
  "identical bytes" waiver would be false. `Stat` mtime is seconds-resolution
  today ([edit.rs:832](../../../crates/lrs-vm/src/session/edit.rs#L832)); this
  slice does not claim subsecond detection.

## Implemented scope clarification after independent pre-review

Continuity-enabled Sessions refuse a second document/job; use a fresh Session
for that scope. They do not silently downgrade an enabled attempt to ordinary
compilation. Ordinary disabled Sessions are unaffected.

Single-link source inode changes alone do not invalidate suffix admission,
but all directory-world checks still apply. In particular atomic-save
(temp+rename) under a captured source subdirectory can change observed parent
metadata and is conservatively refused. This version does not attribute
source-save directory deltas; no metadata waiver is implied.
