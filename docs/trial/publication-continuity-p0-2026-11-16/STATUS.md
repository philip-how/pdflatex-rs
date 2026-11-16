# Publication-continuity P0 foundation — status and exact handoff

Actual UTC: launch 2026-11-16T20:48Z; source/test work through
2026-11-16T21:10Z. Branch `t3/publication-continuity-p0`, base
`84d9c0def952f8ec2a8a0c60b06a1696e69d007b` (stable reviewed trial source
`35b1c2c0` / crates `1d04032f`, supplied 699/0/66/schema33). Source commit
`6ec71a0c2ba2b466d63cc74178c0b50b67b417b9`; docs commit is this commit's child
(record the SHA from the push/log). Unmerged, default-off WIP; no support/GO
claim.

Line-digest update from root: approved candidate `4ce1b6d0` / source
`37581f62` was merged separately at `427fcdd2` and pushed trial `e2a07e2f`
(crates `85cd1530`, accepted 705/0/66). It is **not** in this base and this
branch does not import or edit the SourceOpen line-hash seam. Merge forward
before the future coherent integration gate and re-test the combined source.

## What compiled P0 provides

- `ContinuityPolicy::{Disabled (default), Enabled}`. Enabling requires
  `ObservationPolicy::Enabled`; otherwise session construction is typed
  unsupported. Disabled/ordinary/untracked/CLI paths construct no owner and
  perform no extra walks, hashes, stats or receipt work.
- `DocumentJobKey { cwd, output_root, canonical_source, job }`; one key per
  session. A different key is refused (`ScopeChanged`), never silently
  rebound.
- `Session` holds `ContinuityHandle = Rc<RefCell<PublicationOwner>>` beside the
  VM, never inside `Vm`/`FileLayer` or a deep clone. A `CompileAttempt` holds
  one deferred ticket beside its VM.
- `Session::request_source_revision(&CompileRequest)` is the explicit
  coordinator request event for **every** revision, including future
  checkpoint disk/memory edits that never call `Session::start`. It advances
  the checked request epoch first, then mints an immutable
  `SourceRequestToken` stamped with the new epoch and requested source
  identity/digest. Memory bytes are hashed at request time; disk requests carry
  path identity and an intentionally absent digest until a future read-only
  admission reads the source. Checked overflow marks the owner `Unknown` and
  refuses; it never wraps.
- `Session::start` is a convenience caller of the same request event: when
  continuity is on it registers the request before the attempt exists, then
  mints a `DeferredPublicationTicket { request_epoch, expected_head,
  source_sha256: Option }`. Minting never advances the epoch or head. A
  same-byte new memory request is a distinct epoch and revokes the old
  attempt's publication permission while leaving the old token/ticket objects
  immutable.
- `PublicationOwner` exposes latest request epoch, current publication head
  (0 in P0; no positive publication advances it), and sticky
  `Uninitialized | Current(ExpectedLocalWorld) | Unknown`. `Current` is only
  seeded by focused tests in P0; no production admission reaches it.
  `check_publication` reports stale request/head and unknown state.
- Verified own-write receipt producer in `FileLayer::commit`, reachable only
  when explicitly armed (P0 wires no production arming; tests arm it):
  - exact pre-write `KnownFileState::{Absent, Regular{dev,ino,nlink,len,mtime,
    sha256}}` for each role; symlink, `nlink != 1`, non-regular and other
    unsupported states refuse before the first durable write;
  - post-write read-back must be one single-link regular file with exact
    expected bytes/length/hash; write-through must preserve dev/inode;
    new-rename must have been absent;
  - deduplicated affected-parent `DirectoryDelta { before/after {path,dev,ino,
    len,mtime} }`; parent identity change is Unknown; write-through-only
    parents must not change metadata;
  - `Committed.own_writes: Option<OwnWriteDelta>` contains the exact writes and
    directory deltas. Any write failure, partial publication or failed
    post-verification returns `CommitError::ContinuityUnknown` with the files
    already durable; no delete, restore or invented rollback.
- `ExpectedLocalWorld::from_captured` is derived purely from captured
  `LocalBaselineFingerprint` entries (no rescan, refuses overflow/duplicates)
  with an exact encoded `world_digest`.
  `PublicationOwner::apply_verified_receipt` validates `head_before` and
  request epoch, unique id/entry paths and log/PDF roles, exact before facts,
  single-link regular after facts, and directory deltas that exactly cover the
  write parents. It replaces only receipt paths, updates only captured
  directory metadata, recomputes the digest and advances head with checked
  addition. Any mismatch or overflow marks the owner `Unknown`; unchanged
  entries are never adopted.

## What P0 deliberately refuses

- Every continuity-enabled `CompileAttempt::commit` returns
  `CommitError::ContinuityNotReady` before taking the layer or writing anything.
  There is no positive edited-continuity API, no Bound ticket/admission, no
  physical rebind and no head advance in a real session.
- `CompileAttempt::snapshot` on a continuity attempt is refused explicitly:
  P0 has no snapshot ticket binding. This prevents silently resuming without a
  ticket.
- Captured semantic `SourceOpen`/`Read`/`Stat`/`OpenInput`/`Lookup`/absence
  facts remain untouched and authoritative. No baseline exemption, preflight
  waiver, changed-metadata waiver, aux injection or receipt reinterpretation
  was added. Existing edited API/admission code is unchanged.
- No selector, pool, VFS, daemon, COW, background settling, public API/CLI,
  editor or performance claim. No repeated-publication claim.

## Tests actually run

Build: `CARGO_TARGET_DIR=/var/tmp/hyperref-canonical-role-2026-11-15/target`,
`CARGO_INCREMENTAL=0`, `-j1`, `TMPDIR=/var/tmp`; no duplicate targets.
Headroom checked before each build; no cleanup performed. Free after the final
build/copy: 3013902336 B (~2.81 GiB), above the 1.5 GiB stop line. All 164
executable/format pins were left untouched.

Focused P0 suite (9 tests, all pass):

```
cargo test -p lrs-vm --lib session::continuity_tests -j1 -- --test-threads=1
test result: ok. 9 passed; 0 failed; 0 ignored; 405 filtered out; 4.65–5.06s
```

Names:

- `continuity_disabled_default_constructs_nothing_and_commits_ordinarily`
- `continuity_explicit_requests_revoke_same_byte_memory_permission`
- `continuity_receipt_apply_is_exact_and_replay_is_unknown`
- `continuity_receipt_head_overflow_marks_unknown`
- `continuity_receipt_producer_marks_unknown_after_failed_postverification`
- `continuity_receipt_producer_refuses_hardlink_before_write`
- `continuity_scope_change_and_epoch_overflow_fail_closed`
- `continuity_second_start_same_memory_bytes_revokes_first_ticket`
- `continuity_start_is_a_request_event_and_commit_fails_closed`

Focused ordinary/edited/publisher neighbours, each run separately and passing
on the final source:

- `session::tests::late_publication_failure_is_a_typed_partial`
- `session::tests::symlink_commit_preserves_link_and_retarget_is_refused`
- `session::tests::recovered_tex_error_commits_but_cancelled_attempt_discards`
- `session::edit_admission_tests::edit_negative_published_pass_baseline_change_refused`
- `session::edit_admission_tests::edit_negative_post_admission_external_change_poisons_commit`
- `session::snapshot_tests::snapshot_commit_trial_publishes_exact_finished_bytes_after_uncommitted_checks`

The supplied whole-crate 699/0/66 baseline was **not** re-run. No full suite,
format rebuild, corpus, performance or timing campaign was performed. The
libtest binary lists 414 tests total (405 previous + 9 new). Frozen focused
executable, built from source `6ec71a0c`:

```
/var/tmp/lrs-publication-continuity-p0-2026-11-16/helpers/lrs_vm-libtest-continuity-p0
size 102490048 B
sha256 d3e23e07062be01234edb0cfe6dd285a548a0dfb868f1ad38397d64f6e97f145
--list: 414 tests; the 9 names above are present (not a 0-test binary)
```

## Red/missing-seam note

The decisive red blockers were not committed as positive tests because they
assert today's `LocalBaselineChanged` / stale absent-output preflight, which the
later P1/P2 flow must replace. The missing seams are explicit: continuity
commit is always `NotReady`, continuity snapshot is refused, and no admission
constructs `Current(ExpectedLocalWorld)`. Existing negative precedent tests
listed above still pass unchanged.

## Next bounded steps

P1, next allowed 04:00 UTC window, same branch, stop by 05:45:

1. Read-only admission binds the **latest explicit request** plus **current
   verified head**; derive `ExpectedLocalWorld` only from captured baseline,
   never a post-publication rescan. Old immutable `C` stays semantically
   admissible; do not reject it merely for an older capture request epoch.
2. Replace `DeferredPublicationTicket` use with an explicitly Bound ticket at
   admission, without advancing counters while constructing it. Wire both
   `Session::start` revisions and checkpoint disk/memory edits through
   `request_source_revision`; same-byte requests revoke old attempts.
3. At commit, check owner/key/request epoch/head and physical preconditions
   before the first write, arm the receipt producer, compose `PublicationReceipt`
   from the exact delta, apply it, and map `Partial`/`ContinuityUnknown` to
   owner `Unknown`. No rollback.
4. Rebind only physical `target.inode`, `base.kind` and
   `publication_parent`; never bytes/positions/logical mtime/generations/
   aliases/ledger/history. Keep changed aux/stat/read/lookup absence
   authoritative.
5. P2/integration (10:00 window as fits): C→original P0→E1→E2 in one directory
   with real oracles copied from each pass's actual prepass state, no resets,
   deletes, timestamp rewrites or hidden prefix replay; stale request/head,
   same-byte revocation, pre/post-admission same-size/inode tamper, changed aux,
   captured metadata, own-output satisfies absence, partial→Unknown, and
   symlink/hardlink ordinary-path negatives. Merge forward `427fcdd2`/`e2a07e2f`
   separately, then one coherent DS pre-review, final full native run, genuine
   proofs and root Sol HIGH. Preserve WIP rather than dropping guards to fit a
   window.

Total architecture estimate remains 11–12 h. P0 is unreviewed, unmerged,
default-off and not a supported flow. No manager/PLAN edits, main/trial/sibling
pushes, history rewrite or PR were made. Next paid window: 04:00–05:45 UTC
bounded continuation; next 10:00 UTC full integration as fits.
