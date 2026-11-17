# Guarded staged-refresh P1: activation handoff

Status: **P1 private feature implemented and focused green/negative proven; not a
source GO and not merged.** Actual UTC 2026-11-17 17:52–18:33Z. Same feature
branch/checkout. Root plan/docs merge `823715a0` (root `ec760d67`); accepted
protected source `18e582204eb3560b441f59fd089b689de14fdae8` remains unchanged;
accepted 796/0/66/schema33 was not rerun.

Source commit: `1d6e9b5557f0e222839198b7d79d7f61fe181f55` (7 files, 1,482
insertions, 32 deletions). P0 source commits `2773aeac` + `f64056a0` and docs
`5dbede51` are preserved. No manager, PLAN or root-plan file was edited.

## 1. Implemented P1

### Actual late-observation closure

`capture_derived_edit_baseline` no longer refuses every guard-only receipt.
It now maps each guard receipt to an actual immutable ledger observation:

- late resource whole-file hash to `Read`, external `SourceOpen` (including
  `.fd`/input reads) or `OpenInput` bytes;
- late lookup request/format/origin/target/absence to `Lookup`;
- late scalar probe target/kind/phase to `MetaProbe`;
- missing, unread, conflicting, poisoned, or overflowed state refuses with
  `DerivedObservationClosure`/`DerivedGuardPoisoned`.

The real 2401.02010 early branch actually produced late `.fd`, TFM, VF, PFB,
encoding and map resources; the closure accepted only those with ledger
receipts and passed the exact late-page control.

### Staged capture and ownership

- `SessionSnapshot.staged: Option<StagedBinding>` records branch token,
  generation pair, request, head pair, derived source, provenance and current
  inode.
- `SnapshotLineage::StagedReplacement` is distinct from `Original` and
  `EditedDescendant`; ordinary `translated retain` still rejects descendants.
- `SnapshotRetention` owns **one** active staged set (`Option`) with capacity
  `C`; a second `begin_staged` refuses `AlreadyActive`; cancel/drop is explicit;
  staging overflow refuses without evicting active entries.
- `snapshot_staged_replacement` deep-clones the paused branch, captures derived
  source facts, verifies the original `SourceOpen`/admission/prefix/cursor and
  creates an immutable staged snapshot. No `SourceOpen` is fabricated.
- `capture_staged` enforces same branch token, session/run/key, request/head,
  generation, source/main, capacity and duplicate-prefix facts.

### Seal-bound transactional promotion

`SnapshotRetention::promote_staged(&mut self, session, committed)`:

- requires the P0 opaque `ContinuityCommitSeal` with the private verified-commit
  witness;
- validates exact owner/key/branch/source/request/generation/head
  `H -> H+1`/main/current-world seal facts against the live owner;
- rejects another branch's seal even with equal source/request/head;
- validates current source and the complete `ExpectedLocalWorld`/root state;
- builds a complete new pool with new pool token and ids **offside**;
- advances the existing owner generation exactly once via the production
  checked transition;
- swaps pool token/affinity/entries only after all checks; any error preserves
  the caller's old pool, generation and immutable captures; a post-commit head
  is never rolled back;
- performs no durable write, owner reseed, disk adoption or hidden clean pass.

The old generation/ids/direct snapshot admissions and selected leases are
stale after promotion. New promoted snapshots still go through the unchanged
full admission, runtime guard and commit paths.

## 2. Actual tests

Focused P1 command:
`cargo test -j1 -p lrs-vm --lib refresh_ -- --nocapture`
**20 passed / 0 failed / 0 ignored / 502 filtered out** (21.92s).

Focused accepted controls: **19 passed / 0 failed / 0 ignored / 503 filtered
out** (15.08s). No full 796 suite, corpus, reference, format or performance
campaign was run.

P1 proof rows include:

- controlled stable-aux 27-page production directory: P0 original pool →
  early edit selects preamble → branch stages page10/20/25 → exact ordinary
  oracle + real commit → seal promotion → next late edit selects promoted
  checkpoint → exact ordinary oracle + commit;
- real 2401.02010: early line-178 `classical -> classic01`, branch stages
  page10/20/25, exact oracle/commit, seal promotion, late line-1520
  `variety -> varie01`, promoted page25 selection, exact oracle/commit;
- actual late `.fd`/font/map positive closure;
- wrong-branch seal refusal with old pool/head preserved;
- stale source, head, request, world and generation refusals with old pool
  preserved;
- old pool id `WrongPool`, old direct snapshot `StaleGeneration`, old selected
  lease `StaleGeneration`;
- double promotion `NoStaged`;
- capacity, single-active, cancel/drop, mixed branch and unread/missing
  guard-only receipt refusals;
- changed-aux invalidation after promotion, with accepted fresh-Session/C2
  control (existing `continuity_normal_aux_old_c_refuses_and_fresh_c2_captures`);
- ordinary P0/P1/P2 smoke, stale head/request, overflow, root replacement,
  lookup absence/present, raw main, second open, hardlink, external change,
  metadata/read controls.

The old/new source, helper and logs are retained externally; this packet
includes the raw focused logs and exact list.

## 3. Remaining honest gaps / no GO

The following were not independently rerun or exhaustively covered in this
stage and remain for root/independent review:

- final full 796-suite/corpus/reference/format campaign;
- exhaustive late lookup/scalar overflow and every metadata/import/read/range
  combination (existing controls mapped, not all rerun);
- changed-aux fresh C2 was rerun, but not every staged candidate/aux lifecycle
  combination;
- real02010 late-font/aux control passed once; no statistical or performance
  claim;
- no explicit terminal marker beyond exact terminal/oracle equality for every
  branch; source architecture has no start/everyjob/prefix replay path;
- no public API/editor/daemon/cadence/COW/fork/capsule/schema or speed claim.

This is a coherent private feature handoff, not a merge, GO, review waiver or
final acceptance. Root owns independent DS pre-review, repairs, final native
genuine helper and Sol HIGH.

## 4. Pins / storage

- P1 helper: `/var/tmp/lrs-refresh-p1-2026-11-17/helpers/lrs_vm-refresh-p1-1d6e9b55`
  107,892,040 B SHA256
  `8a3aac410dd630c8d5ba77ef9bfb7b258d39d853528c5c474468e46e92ab120c`.
- P0 helper remains untouched at
  `/var/tmp/lrs-refresh-p0-2026-11-17/helpers/lrs_vm-refresh-p0-f64056a0`.
- Frozen format unchanged: 11,326,570 B SHA256
  `a527f09a4bfdee2c0bcd1457912932d1ccbda9d9ec64d3481dd37c91fa78eaea`.
- P1 pre-build root free `4,523,352,064 B`; after P1 source/evidence helper copy
  `4,389,347,328 B`; canonical target only, serial, `CARGO_INCREMENTAL=0`,
  `-j1`, `TMPDIR=/var/tmp`. No cleanup, duplicate target, old proof/source/
  helper/format deletion or 1.5 GiB approach.
- Accepted 18e ancestor, source tail clean, both remotes at the final exact
  feature head after the docs commit.

No manager/PLAN/root-plan edit, no manager notes change, no children/models/
Arena/reviews/PR/main/trial/sibling push. Root owns cancellation and the next
stage.
