# Bounded checkpoint retention and selection — implementation report

Status: **implemented, focused-tested, not merged and not GO.** This is the
source implementation of the accepted `d530aa08` design and the root
`ROOT-RETENTION-IMPLEMENTATION-PLAN.md` clarifications. Root-owned independent
DS pre-review, final native/genuine suite and Sol HIGH review remain pending.

## Provenance

| Item | Value |
|---|---|
| Base worktree | `d530aa082b0365e8bf6017efe8a7f11921bad8c4` |
| Source code commit | `b10c2f2d6d04f1f921d9be9663cbaf3d682e80e1` |
| Test/proof commit | `63a2a4b5419c3dffdc22c3b4c07d3b1518a21f4c` |
| Branch | `t3/bounded-checkpoint-selection-docs` (existing checkout; no new worktree) |
| Accepted executable source | `c8a03d1695760c2ed06b732cded00d88c80b543f` + comment `381fbb53` |
| Accepted crates tree | `4dd5a417528d96c410dfa7ac3f30318686feaace` |
| Production crates tree (`b10c2f2d`) | `9542ff62b77bc5fde04af27f80bd25f65ce38f46` |
| Source/test crates tree (`63a2a4b5`) | `3fcbac63c71ff58955dde3bf8a8e0e465c852578` |
| Genuine format | 11,326,570 B, SHA `a527f09a4bfdee2c0bcd1457912932d1ccbda9d9ec64d3481dd37c91fa78eaea` |
| Frozen helper | `/var/tmp/lrs-bounded-selection-2026-11-17/helpers/lrs_vm-bounded-selection-final-63a2a4b5`, 107,067,864 B, SHA `bd5e45b8b5873aaa133e07342bcf6d1d3bdcc9e01e98e62100e277e0a8b83909` |

The accepted 770/0/66/schema-33 accounting is input, not a new full-suite
result. Corpus, reference, format and performance campaigns were not run.

## What was implemented

### Original-run lineage

- `RunToken(Arc<()>)` lives in `session/snapshot.rs`, outside `Vm`, `State`,
  `FileLayer`, format and schema. It is opaque, process-local and never
  serialized.
- A token is minted only at the end of a **successful continuity-enabled**
  `Session::start`, after every fallible start step. The ordinary/disabled path
  gets `None` and allocates no new run token or pool bookkeeping.
- `SnapshotLineage::{Original, EditedDescendant}` carries the group identity
  through `CompileAttempt`, `snapshot()` capture, unedited `instantiate`, and
  `instantiate_edited`. Edited branches keep the parent run token but are
  marked descendants. Retention accepts only `Original` snapshots.
- Existing manual snapshot/continuation semantics are otherwise unchanged;
  unedited continuity instantiation remains refused.

### Private retention set

New `session/retention.rs` (crate-private; no re-export or public API):

- `SnapshotRetention::new(NonZeroUsize)` is a positive **count** bound. Zero is
  unrepresentable; there is no RSS/byte budget, default capacity or automatic
  cadence.
- The first retain binds one session token, run token, `DocumentJobKey`,
  actual `vm.job_name`, canonical main/entry/symlink, origin and captured source
  version (raw length/hash, translated hash, line count, xord hash).
- Later retains are typed refusals for `DifferentSession`, `DifferentRun`,
  `DifferentJob`, `DifferentSource`, `DifferentSourceOrigin`,
  `DifferentSourceVersion`, `ContinuityRequired`, `EditedDescendant`,
  `NotSelectable(reason)` and `IdSpaceExhausted`. Some refusals are defensive
  for malformed/internal snapshots: normal continuity capture already rejects
  an unavailable edit baseline before it reaches retention.
- A duplicate `capture_id` returns the existing `AlreadyRetained(id)` without
  eviction or renumbering. A full pool evicts the smallest id (FIFO) and returns
  it for diagnostics.
- `RetentionId` contains an opaque per-pool token plus a checked monotonic
  `u64`. Ids are never reset by remove/clear and never wrap. `remove` rejects an
  id from another pool with `WrongPool`; no bare numeric alias is accepted.
- `clear` empties entries and unbinds affinity but keeps the pool identity and
  monotonic counter. It does not touch the owner, resolver or durable files.

### Selection

`SnapshotRetention::select(&Session, &RunToken, EditedInput)` is read-only:

1. It refuses an unbound/empty pool, a different expected run, a different
   session/cwd/format, a non-current owner/key/scope, or a missing continuity
   owner with typed outcomes.
2. It reads the current edited bytes once for the cheap screen. This read is a
   hint; no bytes from it become the admission input for a disk source.
3. It orders candidates by captured `raw_prefix_len`, `next_line`, and
   `RetentionId`, all descending.
4. It screens only admission-necessary conditions: edited length, captured raw
   prefix hash, and `owner.request_epoch() > capture_request_epoch`.
5. Every remaining candidate calls the **unchanged**
   `SessionSnapshot::admit_main_suffix_edit` exactly once. At most one call per
   entry; no retry, no negative cache, no second validator. The first full
   admission success wins.
6. A success returns `SelectedCheckpoint { id, Arc<SessionSnapshot>,
   SessionEditAdmission }`. Eviction/remove/clear cannot orphan the lease;
   `instantiate()` consumes lease + admission through the existing
   `instantiate_edited`, which performs the one VM clone and checks `capture_id`.

Selection never registers a source request, starts a compile, clears resolver
caches, publishes, resets/deletes outputs, writes durable state or adopts an
unrelated disk checkpoint. Captured `capture_head`/`world_digest` are never used
for current admissibility; only the live owner request epoch/head/current world
and the unchanged full readset/local-world/resolver checks decide.

Typed outcomes are `NeedsClean`, `NeedsNewSession`, `Unsupported`,
`RequestNotAdvanced`, `RequestMismatch`, `InputMismatch`, `NoPrefixCompatible`,
`WrongRun` and `EmptyPool`. Candidate failures retain the exact
`EditAdmissionError`/`EditMismatch` category for diagnostics, including the
distinction between an epoch that was never advanced and a latest-request digest
that does not match the actual bytes.

## Focused proof results

All results below are actual executions. The frozen debug helper was executed
directly (no recompilation) for the final list; logs are in `logs/`.

| Run | Result |
|---|---|
| New retention unit tests | 17 passed / 0 failed |
| New retention integration tests | 6 passed / 0 failed |
| Existing snapshot controls | 7 passed |
| Existing progressive-pause controls | 6 passed |
| Existing field-sensitive controls | 30 passed |
| Existing continuity controls (4 names) | 4 passed |
| **Focused total** | **70 executions / 68 unique names, 0 failed** |

`TEST-NAMES.txt` lists the 23 new tests with the actual `: test` suffix; the
count is 23 names, not 23 lines of prose. The accepted full 770-test suite was
not rerun here.

### Primary capacity-4 proof

One original continuity owner captured **EndPreamble, page 10, page 20 and page
25** from a 27-page controlled normal article with a real, stable aux. P0 then
five persistent edits were made later-to-earlier. Expected ids are recomputed
from actual captured raw prefixes, not printed page labels:

| Edit | Selected id | Actual raw prefix | Result |
|---|---:|---:|---|
| E1 end (page 27) | 3 (page25 capture) | 791 / next line 52 | exact clean oracle, head 2 |
| E2 middle (page 23) | 2 (page20) | 641 / 42 | exact, head 3 |
| E3 earlier (page 13) | 1 (page10) | 341 / 22 | exact, head 4 |
| E4 early body (page 2) | 0 (EndPreamble) | 62 / 3 | exact, head 5 |
| E5 repeat end (page 26) | 0 (EndPreamble) | 62 / 3 | exact, head 6 |

Every pass matched an independent ordinary clean oracle copied from the actual
pre-publication directory: PDF/log/all published outputs, terminal, status,
pages and durable bytes. `main.aux` bytes were stable; PDF/log/aux inodes stayed
write-through; no output file was deleted or reset; the four retained captures
and their `capture_id`s remained immutable. Evidence:
`evidence/retention-*` and `evidence/retention-oracle-*`.

### Required negatives and boundary proofs

- Capacity 1 FIFO eviction; duplicate capture; remove; clear; id monotonicity
  and overflow; cross-pool id refusal; lease after eviction and after clear.
- Wrong Session, new run, ordinary/disabled retention, edited descendant,
  synthetic wrong job/source/origin/version affinity mutations.
- Empty pool, wrong run, request-not-advanced, request-digest mismatch,
  input-kind mismatch, no-prefix/edit-before-earliest, no unread suffix.
- Source tamper after selection refuses before publication; two outstanding
  leases from the same capture with a later request/head refuse the stale one.
- The selector aux test proves refusal, actual same-Session `StaleWorld`, and
  fresh-Session/C2 recovery. Its unchanged-main selection refusal can arise
  from `NoUnreadSuffix` before aux validation; it does not isolate that check.
  Changed-aux readset refusal with a prefix-compatible suffix edit is pinned
  separately by `continuity_field_sensitive_changed_aux_bytes_refuse_and_fresh_c2_recovers`,
  independently rerun at final review. No reseed/automatic clean.
- A nearer capture failing full validation falls back to an older capture. Two
  variants were exercised:
  - **external TeX input added later:** the older capture is admission-valid but
    the unchanged suffix guard refuses `UnreceiptedExternalLookup` before any
    write. This is an honest limitation, not a selector waiver; a fresh pass is
    required.
  - **late map resource:** the older capture re-reads the changed resource as a
    bounded late resource, publishes, and matches its clean oracle exactly.
    Evidence: `evidence-resource/`.
- Existing real-02010 single-edit continuity control still passes. No claim is
  made for real-article multi-location pool selection.

## Limits and open items for root

1. **No selector/performance/memory claim.** Count 4 is a proof setting, not a
   product default. Snapshots remain full direct copies; no COW/fork/RSS budget.
2. **FieldSensitive aux caveat.** The capacity-4 proof uses the accepted
   `ObservationPolicy::FieldSensitive` to tolerate the ordinary aux
   metadata/byte stability accepted by the repeated-edit tests. Strict
   `Enabled` full-stat aux was observed to refuse after P0 on aux metadata (the
   pre-existing admission rule); no waiver was added.
3. **Full-validation fallback is admission-valid, not suffix-runnable.** The
   selector does not simulate the unread suffix. A new external TeX input can
   still be refused by the existing runtime guard after selection; that guard
   was left unchanged. Positive fallback is proven for a bounded late resource,
   and prefix-screen fallback is proven in the primary proof.
4. **Sticky-world recovery.** A fresh start in the same continuity Session after
   a local/source change returns `StaleWorld`; the actual clean path is a fresh
   Session/C2. No owner reseeding or automatic recovery was added.
5. **Synthetic affinity tests.** Wrong job/source/origin/version affinity guards
   are exercised by mutating a test snapshot; the normal owner API refuses those
   scope changes before such a second snapshot can be created.
6. **No final gate.** Root DS pre-review/repairs, final native/genuine suite,
   helper/list verification and Sol HIGH remain required. No merge/PR/push to
   main/trial/sibling is part of this work.

## Storage and build discipline

- First build was started with 4,618,559,488 B free; the canonical target host
  later showed 4,429,873,152 B free. The hard 1.5 GiB floor was never
  approached.
- Only `/var/tmp/hyperref-canonical-role-2026-11-15/target` was used, with
  `CARGO_INCREMENTAL=0 -j1 TMPDIR=/var/tmp`. No duplicate target, old proof,
  helper, format, source or history was deleted. The accepted format was read
  only.
- The final debug helper is frozen at the path/hash above. Full evidence and
  raw logs are retained both under `/var/tmp/lrs-bounded-selection-2026-11-17/`
  and in this packet; `MANIFEST.sha256` is self-excluding and the fresh
  `git archive` check is recorded in `EVIDENCE.md`.
- No full suite, corpus, reference, format, performance or timing campaign was
  run. No manager/PLAN/source GO edit; no children/models/Arena/review launch.

## Root pre-review dispositions (historical packet, source63)

Independent DS PRE-GO: no material finding; complete report is retained in the
final root packet. This original23-test/70-execution packet remains historical.
Root subsequently added3 tests (same-prefix ties/agreement, remove-all affinity
and clear/new-run selection, Unknown owner no mutation), removed the unused
RetainError::Unsupported and inaccessible stored diagnostics, and formatted
touched module/tests with the installed rustfmt. Final suite/helper are in the
separate bounded-checkpoint-selection-final-2026-11-17 packet.

The count bounds entries in this pool only. Outstanding selection leases and
caller-held ids are additional strong references outside the count; evicted
snapshots held by leases may remain live. There is no RSS/byte/global snapshot
count guarantee, and clear is not revocation of an existing admission ticket.

Negative mapping to unchanged accepted controls (all in final native suite):
raw-main utility→field_sensitive_main_raw_metadata_utility_stays_unavailable;
source aliases→edit_negative_branch_output_cannot_alias_admitted_main_source /
continuity_main_source_output_alias_refused; lookup changes→
edit_negative_lookup_absence_became_present /
edit_review_late_font_lookup_revalidates_request_and_alias_identity; roots→
continuity_root_replacement_preserving_children_refuses_at_every_stage;
partial/Unknown→continuity_actual_commit_partial_marks_owner_unknown plus the
new direct retention_unknown_owner_refuses_without_mutating_pool_or_counters.
These accepted guard-path controls are not all retention-specific test cases;
the pool forwards the same unmodified admission and branch commit paths.

Authoritative originalfocused logs are frozen-final-unit17 +frozen-final-
integration6. frozen-helper-integration is an earlier5-test run;
retention-all-final2 includes an unrelated scanner test and is exploratory.
Neither changes the23 new-name pin. No source/default-path/runtime guarantee
is inferred from historical mixed log names.
