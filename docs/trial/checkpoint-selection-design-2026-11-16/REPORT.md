# Bounded same-run checkpoint retention and selection — design contract

Actual UTC 2026-11-16T19:13Z design start (packet 19:26Z, Monday). **Docs-only
design; no source, test, build, benchmark, helper hash, corpus, format,
manager/PLAN edit, PR, new worktree, child agent or model review.** Base
`deed58be695c31365e98f378e5cfd48b50bf975a`; reviewed source
`35b1c2c02cf8bfa34f0382f867d8f12e5fda29ff`, crates tree
`1d04032fdb2a093a0d6be03b6ad27a04de30d49e`; supplied accounting remains
**699 passed / 0 failed / 66 ignored**, schema 33, protected
crates/scripts/bench/Cargo/vendor/.cargo diff empty. This is a proposal, not a
source GO, editor API, production policy or speed/corpus claim.

The accepted building blocks are read first: the private complete
`SessionSnapshot`, the opt-in observation/readset, `admit_main_suffix_edit`,
`instantiate_edited`, the runtime guard and commit poison, and the accepted
progressive paused-owner continuation. The later-page research assessment is
used as measurement evidence only; its fixture reset is explicitly **not**
carried into production semantics. The accepted progressive proof already
manually kept page-1/page-10 snapshots from one owner and branched both
exactly; this design replaces only that manual container with a bounded,
deterministic index and selection wrapper. It does not change pausing,
continuation, admission, guard or commit.

## Decision in one page

Design the smallest coherent slice as a **private, single-original-run,
caller-sized count retention set**:

1. `SnapshotRetention` holds up to a caller-supplied positive **count**
   (`NonZeroUsize`) of complete snapshots from one original compile/job/run.
   Zero is unrepresentable. There is no RSS/byte budget and no automatic
   page cadence.
2. Each retained snapshot carries a small **index record**: original-run token,
   session/cwd/format, exact job name, canonical source identity and origin,
   original source version, captured raw prefix identity, resolver/environment
   digest, an event-time input/aux-out epoch digest, boundary/page diagnostics
   and a monotonic retain sequence. The index never contains source or
   dependency bytes and is never a dependency proof.
3. `select` is a **read-only candidate order plus full-validator loop**. It
   ranks candidates by the greatest captured consumed/buffered raw prefix whose
   stored prefix hash matches the edited raw prefix, then calls the *existing*
   `SessionSnapshot::admit_main_suffix_edit` on each candidate in deterministic
   order. No shortcut admission is created; no index value replaces the full
   readset, runtime guard or commit check.
4. Failure is typed: `NeedsClean` (same Session, but a fresh attempt/pass and
   new checkpoint are required) or `NeedsNewSession` (Session/cwd/format/env/
   resolver/observation profile changed). No automatic clean compile, external
   tool or durable reset is started.
5. Edited descendants are not selection candidates. They carry an explicit
   edited lineage and are refused by `SnapshotRetention`; manual snapshot
   continuation remains available exactly as today.
6. The real-editor finding is the limiting one: the current bounded local
   baseline compares **every** entry under the document/output root except the
   main source. A real published edit rewrites log/PDF (and often aux/out), so
   older snapshots normally become `NeedsClean`. The research harness restored
   its template between publications; that is measurement isolation, not a
   production operation. This design never silently resets durable aux/out,
   never exempts paths, and never compares an attempt-owned output to disk.
   Warm *settled* reuse is possible only while the captured external inputs,
   local entries and metadata still validate; otherwise a fresh pass must be
   recheckpointed.
7. Consequence: this first slice is useful for **one selected publication per
   retained original run** (choose the best checkpoint for the current edit).
   Cross-publish retention is not claimed and should not be marketed until an
   explicit event-time output-generation/local-baseline model is separately
   reviewed. Sections 5.5 and 8.4 give the evidence and stop conditions.

## 1. What already exists (source-backed ownership)

### 1.1 Session and attempt

`Session` owns the opaque process-local identity `Arc<()>`, captured
environment, resolver `Arc<Kpse>`, immutable resolver baseline, format bytes
and startup timing ([session/mod.rs:275](../../../crates/lrs-vm/src/session/mod.rs#L275)).
`Session::start` clears only volatile resolver memo caches, creates a fresh
`FileLayer`, binds the captured resolver baseline, creates the VM, restores the
format and applies the requested job name
([session/mod.rs:475](../../../crates/lrs-vm/src/session/mod.rs#L475)). The
attempt's `run`/job identity is not stored today.

`CompileAttempt` owns the live `Vm`, `source_arg`, phase, pause boundary,
session identity/cwd/format SHA
([session/mod.rs:598](../../../crates/lrs-vm/src/session/mod.rs#L598)). It has
no original-run token, no job identity and no lineage. `try_run_until` runs the
startup prefix and pauses at a stable top-of-`main_control` boundary
([snapshot.rs:196](../../../crates/lrs-vm/src/session/snapshot.rs#L196));
`try_continue_until` dispatches the already-fetched pending token exactly once
and keeps the same owner
([snapshot.rs:248](../../../crates/lrs-vm/src/session/snapshot.rs#L248)).

### 1.2 Snapshot

`SessionSnapshot` currently owns:

- `SnapshotIdentity { session: Arc<()>, cwd, format_sha256 }`,
- the pause `boundary`,
- diagnostic `source_arg`,
- a per-capture `capture_id: Arc<()>`,
- the captured `EditSnapshotBaseline`,
- the complete deep-cloned `Vm`
  ([snapshot.rs:162](../../../crates/lrs-vm/src/session/snapshot.rs#L162),
  [snapshot.rs:171](../../../crates/lrs-vm/src/session/snapshot.rs#L171)).

`CompileAttempt::snapshot` stages a typed deep clone, captures the bounded
local baseline on the clone, computes the edit baseline and installs a fresh
`capture_id`; a refusal leaves the owner untouched
([snapshot.rs:301](../../../crates/lrs-vm/src/session/snapshot.rs#L301)).
`instantiate` checks only the same session handle, cwd and format SHA
([snapshot.rs:358](../../../crates/lrs-vm/src/session/snapshot.rs#L358),
[snapshot.rs:387](../../../crates/lrs-vm/src/session/snapshot.rs#L387)).
`instantiate_edited` additionally requires the admission's `capture_id` to be
the same allocation ([snapshot.rs:406](../../../crates/lrs-vm/src/session/snapshot.rs#L406)).

The snapshot is a full deep copy, not COW/fork/shared pages
([snapshot.rs:479](../../../crates/lrs-vm/src/session/snapshot.rs#L479)). It is
not serialized and has no public surface.

### 1.3 Edit baseline, admission, readset and guard

`MainSourceBaseline` already binds `file_index`, canonical/entry paths, symlink,
inode/nlink at open, open sequence, `Disk` vs `SourceOverlay`, whole original
raw length/hash, translated-lines hash, line count and xord hash
([edit.rs:140](../../../crates/lrs-vm/src/session/edit.rs#L140)).
`MainPrefixIdentity` already binds the consumed/buffered line, translated
prefix hash, raw prefix length/hash, endlinechar, file-level/cursor/buffer
state, pending token/reswitch/current command and input-stack depth
([edit.rs:157](../../../crates/lrs-vm/src/session/edit.rs#L157)).
`EditSnapshotBaseline` is either `Available { source, prefix }` or a typed
`Unavailable(reason)` ([edit.rs:181](../../../crates/lrs-vm/src/session/edit.rs#L181)).

`SessionEditAdmission` owns the snapshot's `capture_id`, source/prefix,
replacement lines, edited raw bytes/hash and the validated `EditReadset`
([edit.rs:200](../../../crates/lrs-vm/src/session/edit.rs#L200)).
`EditReadset` owns the captured observations, bounded local baseline, immutable
resolver baseline, captured environment digest, cwd and a fresh resolver
([edit.rs:190](../../../crates/lrs-vm/src/session/edit.rs#L190)).
`admit_main_suffix_edit` is pure/read-only: it checks session identity, captured
prefix/cursor/pending token, edited raw prefix and unread suffix, then builds
and validates the complete readset
([edit.rs:1633](../../../crates/lrs-vm/src/session/edit.rs#L1633)).
`instantiate_edited`/`derive` clones the snapshot VM, rewrites only
`files[main].lines[prefix.next_line..]` plus a memory source overlay, installs
the guard and rebinds a fresh resolver memo view
([edit.rs:1776](../../../crates/lrs-vm/src/session/edit.rs#L1776)).

`validate_readset` re-reads every external source/read/stat/open-input, replays
lookups through a fresh resolver memo view, revalidates the resolver
configuration/`ls-R`/`aliases`, and rewrites/compares the bounded local
fingerprint ([edit.rs:718](../../../crates/lrs-vm/src/session/edit.rs#L718),
[edit.rs:1052](../../../crates/lrs-vm/src/session/edit.rs#L1052),
[edit.rs:1104](../../../crates/lrs-vm/src/session/edit.rs#L1104)).
The runtime guard rejects late unreceipted reads/lookups/metadata and main
source changes ([edit.rs:420](../../../crates/lrs-vm/src/session/edit.rs#L420),
[edit.rs:475](../../../crates/lrs-vm/src/session/edit.rs#L475)); commit
revalidates before the first durable publication and returns
`CommitError::EditEpochChanged` on mismatch
([io.rs:1890](../../../crates/lrs-vm/src/session/io.rs#L1890)).

### 1.4 Event-time file-layer ownership

`FileLayer` is one attempt-local overlay/journal/ledger/guard owner
([io.rs:332](../../../crates/lrs-vm/src/session/io.rs#L332)). `read_phase`
stamps `SourceOverlay`, `OwnedOutput { generation }` or
`ExternalInputBaseline` at the actual read
([io.rs:637](../../../crates/lrs-vm/src/session/io.rs#L637)).
`SourceOpen` receipts carry raw/translated hashes
([io.rs:1199](../../../crates/lrs-vm/src/session/io.rs#L1199)); `open_output`
records an owned output version with generation 1
([io.rs:1356](../../../crates/lrs-vm/src/session/io.rs#L1356)); writes advance
the generation ([io.rs:2110](../../../crates/lrs-vm/src/session/io.rs#L2110)).
There is no path exemption and no deduplication across phases.

### 1.5 Fields that already exist

| Needed binding | Existing owner/field | Status |
|---|---|---|
| Same Session | `SnapshotIdentity.session: Arc<()>`; `same_session`/`instantiate` | exists |
| Cwd / format | `SnapshotIdentity.cwd`, `format_sha256` | exists |
| Disk vs memory source | `MainSourceOrigin::{Disk, SourceOverlay}` | exists |
| Canonical/entry/symlink/inode/nlink | `MainSourceBaseline`, `TargetIdentity` | exists |
| Original raw version | `raw_len`, `raw_sha256`, `translated_lines_sha256`, `line_count`, `xord_sha256`, `open_seq` | exists |
| Consumed/buffered raw prefix | `raw_prefix_len`, `raw_prefix_sha256`, `next_line`, translated prefix, buffer/pending-token identity | exists |
| Bounded local baseline | `LocalBaselineFingerprint` captured on the snapshot clone | exists |
| Resolver baseline | `ResolverBaselineIdentity` in the cloned ledger; `fresh_memo_view` | exists in ledger, not in the snapshot key |
| Environment digest | `ResolverBaselineIdentity.env_sha256`; `env_matches` | exists in ledger |
| Aux/out event-time observations | `SourceOpen`/`Read`/`Stat`/`OpenInput` phases; `OutputVersion` generation | exists as raw observations |
| Admission token binding | `capture_id` allocation equality | exists |
| Full validator/guard/commit | `admit`, `validate_readset`, `EditGuard`, `FileLayer::commit` | exists; must remain authoritative |

### 1.6 Fields that need addition for this slice

| Addition | Why | Where |
|---|---|---|
| Opaque `RunToken(Arc<()>)` minted once per `Session::start` | Distinguishes two compiles/jobs even with identical source bytes; never serialized or path-derived | `Session::start`, `CompileAttempt`, `SessionSnapshot` |
| `JobIdentity { run, job_name, source_arg }` | Same source bytes under a different `-jobname` are different output namespaces; `\jobname` is actual capture state | `CompileAttempt`, `SessionSnapshot` |
| `SnapshotLineage::{Original, EditedDescendant{parent_capture}}` | Makes edited descendants explicit instead of relying on a later `Unavailable` inference | `CompileAttempt`, `derive`, `SessionSnapshot` |
| `SnapshotKey`/`SnapshotIndex` | Small ranking/compatibility metadata: source key, prefix key, resolver/env digest, input epoch digest, boundary/pages, retain sequence | new `session/retention.rs` |
| `InputEpochId` and `AuxOutStamp` | Bind captured external input and owned-output generation for aux/out without treating them as proof; event-time phase retained | new retention helper over the cloned ledger |
| `SnapshotRetention` | Count-bounded set, deterministic retain order/eviction, no automatic cadence | new `session/retention.rs` |
| `SelectionOutcome` + typed reasons | `Admitted`, `NeedsClean`, `NeedsNewSession`; read-only failure detail | new `session/retention.rs` |
| Explicit `Unavailable(EditedDescendant)`/retain refusal | Prevents an edited branch snapshot from becoming a selection candidate | retention boundary; optional capture reason |

No change is needed in `dispatch`, `main_control`, ordinary CLI, format,
schema, corpus, or the public surface.

## 2. Invariants the slice must preserve

1. **Same Session.** Selection is only for the exact `Session` identity, cwd
   and immutable format SHA. A different Session is `NeedsNewSession`.
2. **Same original run.** A retained set is scoped to one `RunToken` minted by
   `Session::start`. A new `Session::start` is a new run, even in the same
   Session; cross-run selection is refused. This is how identical source bytes
   cannot mix jobs.
3. **Same job.** Exact captured `vm.job_name` must match. `source_arg` is
   diagnostic; it is not the job identity. Wrong job name => no selection.
4. **Same canonical source and origin.** Canonical target, `Disk` vs
   `SourceOverlay`, entry path/symlink/inode at open, and open sequence are
   bound. Two distinct files with identical bytes are not interchangeable.
5. **Same original source version.** Whole raw length/SHA, translated-lines
   SHA, line count and xord SHA must match. A byte-identical atomic-save
   replacement is still admitted only through the existing admission rules
   (single link, same canonical target); the index does not invent a new
   source identity.
6. **Same environment/resolver baseline.** The captured
   `ResolverBaselineIdentity.digest` and `env_sha256` must match the current
   Session. Resolver memo state is never shared as a proof; admission still
   builds a fresh memo view.
7. **Aux/out input generation is event-time.** Pre-open aux/out reads are
   external-input baselines; post-open reads are owned-output generations.
   Equal bytes at different phases are different observations. The index binds
   both, but only the external baseline is compared with durable disk.
8. **Prefix rank is only a rank.** Candidate ordering uses the greatest
   captured raw prefix length whose stored prefix hash matches the edited raw
   prefix. This is a cheap gate; it never writes a `SessionEditAdmission` and
   never replaces `admit_main_suffix_edit`, the runtime guard or commit.
9. **No reset.** Selection/admission/eviction/clear never write, truncate,
   rename, chmod, utime or delete durable inputs/outputs; never clear the
   Session resolver; never restore a template; never exempt aux/out/PDF/log
   from the local baseline. The only publication remains an explicit finished
   branch commit, unchanged.
10. **Edited descendants are not candidates.** A snapshot derived from an
    edited branch carries `EditedDescendant` lineage and is refused for
    retention/selection. Its continuation path remains the existing private
    one; no chained-edit claim is made.
11. **Lifetime is ownership, not a global token.** A selection that returns an
    admission also returns an `Arc<SessionSnapshot>` (or equivalent lease), so
    pool eviction/clear cannot orphan the token. `SessionEditAdmission` binds
    `capture_id`; `instantiate_edited` still checks it. Branches own their deep
    clone and guard and are independent of the pool.
12. **No automatic cadence.** No pause/snapshot on every page, no hook in
    `main_control`, no implicit `AfterShippedPages` walk. The caller explicitly
    pauses and retains.

## 3. Proposed private API

Names are illustrative; visibility stays `pub(crate)` and no type is
re-exported publicly.

```rust
pub(crate) struct RunToken(Arc<()>); // Clone; equality only by Arc::ptr_eq

pub(crate) struct JobIdentity {
    run: RunToken,
    job_name: String,   // actual vm.job_name at capture
    source_arg: String, // diagnostic only
}

pub(crate) enum SnapshotLineage {
    Original { run: RunToken },
    EditedDescendant { run: RunToken, parent_capture: Arc<()> },
}

pub(crate) struct SnapshotKey {
    session: Arc<()>,
    cwd: PathBuf,
    format_sha256: [u8; 32],
    run: RunToken,
    job_name: String,
    source: SourceKey,
    resolver_digest: [u8; 32],
    env_sha256: [u8; 32],
    input_epoch: InputEpochId,
}

pub(crate) struct SourceKey {
    canonical: PathBuf,
    entry_path: PathBuf,
    symlink: Option<PathBuf>,
    inode_at_open: Option<(u64, u64)>,
    nlink_at_open: Option<u64>,
    open_seq: u64,
    origin: MainSourceOrigin,
    raw_len: u64,
    raw_sha256: [u8; 32],
    translated_lines_sha256: [u8; 32],
    line_count: usize,
    xord_sha256: [u8; 32],
}

pub(crate) struct PrefixKey {
    next_line: usize,
    line_count: usize,
    raw_prefix_len: u64,
    raw_prefix_sha256: [u8; 32],
    translated_prefix_sha256: [u8; 32],
}

pub(crate) enum AuxOutKind { Aux, Out }

pub(crate) struct AuxOutStamp {
    kind: AuxOutKind,
    target: PathBuf,          // canonical target id
    entry_path: PathBuf,
    symlink: Option<PathBuf>,
    inode: Option<(u64, u64)>,
    nlink: Option<u64>,
    phase: ReadPhase,         // ExternalInputBaseline or OwnedOutput{generation}
    generation: Option<u64>,  // owned-output generation, when applicable
    len: Option<u64>,         // absent for an output open with no bytes yet
    sha256: Option<[u8; 32]>, // absent for an output open with no bytes yet
    seq: u64,                 // actual ledger sequence, never renumbered
}

pub(crate) struct InputEpochId([u8; 32]); // digest over captured event-time observations

pub(crate) struct RetainedSnapshot {
    id: u64,                    // retain sequence, deterministic
    snapshot: Arc<SessionSnapshot>,
    key: SnapshotKey,
    prefix: PrefixKey,
    boundary: SnapshotBoundary,
    pages: i32,
    aux_out: Vec<AuxOutStamp>,
    input_epoch: InputEpochId,
}

pub(crate) struct SnapshotRetention {
    capacity: NonZeroUsize,
    next_id: u64,
    scope: Option<RetentionScope>, // fixed by first retain
    entries: Vec<RetainedSnapshot>,
}
```

`SessionSnapshot`/`CompileAttempt` additions are small: the run token, job
identity, lineage, and any accessors needed by the retention module. The
snapshot may expose `run_identity`, `job_identity`, `lineage` and
`selection_prefix` to the sibling module; those are not public.

`InputEpochId` is built once at `retain` from the cloned ledger in actual
observation order: all external-input source/read/stat/open-input observations,
lookup requests/origins/absences, and owned-output target/generation events,
with domain tags and content hashes. Source/open observations carried by an
attempt-owned output overlay or a memory source overlay are internal versions,
not external inputs, and are excluded from the external stamp set. It is a
provenance digest, not a freshness proof and not an equality requirement across
snapshots. `AuxOutStamp`
is the small explicit subset for the exact current job:
`cwd / <job_name>.aux` and `cwd / <job_name>.out` (absolute canonical target
ids, no suffix heuristics across jobs). A pre-open stamp is an external input;
a post-open stamp is an owned output and is never compared to durable disk. If
the job name is empty or the ledger is disabled/overflowed, the snapshot is
not selectable.

### 3.1 Retention API

```rust
impl SnapshotRetention {
    pub(crate) fn new(capacity: NonZeroUsize) -> SnapshotRetention;
    pub(crate) fn retain(&mut self, snapshot: Arc<SessionSnapshot>)
        -> Result<RetainOutcome, RetainError>;
    pub(crate) fn select(
        &self,
        session: &Session,
        expected_run: &RunToken,
        edited: EditedInput<'_>,
    ) -> SelectionOutcome;
    pub(crate) fn remove(&mut self, id: u64) -> bool;
    pub(crate) fn clear(&mut self);
    pub(crate) fn len(&self) -> usize;
    pub(crate) fn capacity(&self) -> NonZeroUsize;
}
```

`expected_run` is the current original attempt's run token (available from
`CompileAttempt::run_identity`/`SessionSnapshot::run_identity`). A pointer
mismatch is a new run, not a retained candidate: same Session but a fresh
attempt/pass => `NeedsClean`; a different Session => `NeedsNewSession`. The
pool thus cannot silently select a checkpoint from an earlier compile merely
because paths, bytes or job name happen to match.

- `retain` first fixes a `RetentionScope` from the snapshot key: session/cwd/
  format, run, job, source, resolver/env. The per-candidate prefix, boundary,
  page count and input epoch are intentionally not scope equality; they vary
  across useful checkpoints. Any later snapshot that differs from the scope is
  refused with a typed `RetainError` (`DifferentSession`, `DifferentRun`,
  `DifferentJob`, `DifferentSource`, `DifferentResolver`, `EditedDescendant`,
  `NotSelectable`, ...). The caller keeps its Arc; refusal is non-destructive.
  The capacity is therefore per original run; a new compile needs a new set.
- `retain` refuses `EditedDescendant` and any `EditSnapshotBaseline::
  Unavailable` snapshot. Such snapshots remain usable through the existing
  manual snapshot/continuation path; they are simply not selection candidates.
- `capacity` is a **count**. Zero is impossible by type. There is no byte/RSS
  budget; a snapshot is the existing full deep copy. Callers choose a count
  from measured memory, not from a heuristic inside the pool.
- **Eviction policy (initial hypothesis):** when full, evict the entry with
  the lowest `id` (oldest retain sequence) and return it in
  `RetainOutcome { retained: id, evicted: Option<id> }`. This is deterministic,
  bounded by the small retain vector, and preserves the latest checkpoint. It
  is **not calibrated** and is not presented as an optimal policy; a
  prefix-stratified eviction experiment is deferred until there is evidence.
  If the caller wants no eviction, it can choose a capacity it does not exceed
  or call `remove` explicitly. If it wants prefix coverage rather than recency,
  it can choose insertion/removal order explicitly; the pool does not invent an
  unmeasured coverage heuristic. `id` is never reused; `clear` drops the
  entries but keeps the monotonic counter, so a stale id cannot alias a later
  snapshot.
- `clear`/drop only drops owned Arcs. It does not touch the Session resolver,
  snapshots held by callers, branches, admissions or durable files.
- There is no automatic retention hook. The caller pauses with an explicit
  boundary and calls `retain`.
- The set is process-local and single-threaded; the snapshot graph contains
  `Rc` owners, so no concurrent retention/selection or cross-thread claim is
  made.

### 3.2 Selection API and outcome

```rust
pub(crate) enum SelectionOutcome {
    Admitted {
        retained_id: u64,
        snapshot: Arc<SessionSnapshot>, // lease; pool eviction cannot orphan it
        admission: SessionEditAdmission,
    },
    NeedsClean(SelectionFailure),
    NeedsNewSession(SelectionFailure),
}

pub(crate) struct SelectionFailure {
    reason: SelectionReason,
    tried: Vec<CandidateFailure>, // bounded by capacity; deterministic order
}
```

Reasons are typed (with a detail string where the existing error is textual):
`NoRetainedCandidate`, `DifferentSession`, `DifferentCwd`, `DifferentFormat`,
`ObservationProfileUnavailable`, `ResolverChanged`, `RunMismatch`,
`JobMismatch`, `SourceMismatch`, `SourceVersionChanged`, `InputEpochChanged`,
`AuxOutInputChanged`, `PrefixChanged`, `NoUnreadSuffix`,
`ReadsetChanged(EditMismatch)`, `LocalBaselineChanged`, `MainSourceChanged`,
`CandidateUnavailable(EditUnavailableReason)`.

`NeedsClean` means: same Session, but no retained candidate can safely take
this edit; start a fresh attempt/pass over the current durable inputs and
capture a new set if reuse is still wanted. `NeedsNewSession` means: the
Session/cwd/format/env/resolver/observation profile itself differs; a new
Session is required. Neither outcome runs a compile, external tool, cleanup or
disk reset.

### 3.3 Why an opaque lineage, and why edited descendants are refused

`capture_id` is minted per snapshot and only proves "this admission token came
from this exact snapshot allocation" ([snapshot.rs:178](../../../crates/lrs-vm/src/session/snapshot.rs#L178),
[snapshot.rs:410](../../../crates/lrs-vm/src/session/snapshot.rs#L410)). It is
not a run identity: two snapshots of the same original compile have different
`capture_id`s, and two different compiles can have identical source bytes. A
shared `RunToken` is therefore needed to say "these are checkpoints of one
original compile/job", while the job name and canonical source/version are
needed to say "this is the same output namespace and source".

An edited branch starts from a cloned VM whose main `FileData.lines` have been
truncated and replaced with admitted edited lines; its `MainSourceBaseline`
still describes the **original** disk/overlay bytes. Its `edit_baseline` is
normally `Unavailable` because the translated-line hash no longer matches the
source receipt. Relying only on that indirect hash mismatch would be fragile:
a future edit path, a memory source, or a coincidental line translation could
make the state ambiguous. The lineage marker makes the rule explicit:
`EditedDescendant` snapshots are not retention/selection candidates. The
marker is an opaque `Arc<()>` plus the parent `capture_id`; it is not a hash of
paths, not a serialized id and not a fabricated source version.

## 4. Selection order and full validation

### 4.1 Candidate order

For each retained entry:

1. **Scope gate (index only).** Require the fixed scope/session/cwd/format,
   the expected run-token pointer, and the Session's immutable
   resolver/environment digest. A run mismatch is `NeedsClean` (fresh
   attempt/pass); a session/cwd/format/env/resolver mismatch is
   `NeedsNewSession`. Index-level resolver comparison is against the Session's
   captured baseline; full admission re-reads config/DB bytes and may turn a
   resolver mismatch into `NeedsNewSession`.
2. **Source/job/version gate (index only).** Require exact job name, canonical
   source + origin, and original source version. Same raw bytes under another
   job/source are not candidates.
3. **Prefix gate (read-only, no admission).** Let
   `n = candidate.prefix.raw_prefix_len` (through the current buffered line).
   Require `n <= edited_raw.len()` and
   `sha256(&edited_raw[..n]) == candidate.prefix.raw_prefix_sha256`.
   The edited raw bytes are obtained from the explicit memory input or a
   read-only read of the captured entry path; they are never written to the
   snapshot and never treated as the original source version.
4. **Aux/out event-time gate (optional prefilter).** For each captured
   `AuxOutStamp` whose phase is `ExternalInputBaseline`, compare the current
   durable target bytes/len (and any captured stat identity) with the stamp.
   A mismatch is a candidate skip with `AuxOutInputChanged`. This is only a
   prefilter; full admission still revalidates. `OwnedOutput` stamps are never
   compared to disk.
5. **Full admission.** Call the existing
   `snapshot.admit_main_suffix_edit(session, edited)` for this exact candidate.
   This is the only source of a `SessionEditAdmission`. If it succeeds, return
   the Arc lease + admission; no further candidates are tried.
6. **Fallback.** On a candidate-local failure (`PrefixChanged`,
   `NoUnreadSuffix`, `ReadsetChanged`, `LocalBaselineChanged`,
   `MainSourceChanged`, `AuxOutInputChanged`), record it and continue with the
   next older candidate in deterministic order. An older candidate is tried
   **only** through the same full `admit` call with its own snapshot, source,
   prefix and readset. Never borrow a newer admission, its replacement lines or
   its guard. A `ReadsetChanged` whose mismatch category is resolver
   config/database/aliases is a Session baseline change: record and stop as
   `NeedsNewSession`; non-resolver readset/local failures are `NeedsClean`
   candidates.
7. **Global stop.** `DifferentSession`/session/cwd/format/env/resolver/
   observation-profile failure is `NeedsNewSession` and stops the loop. A
   `MemorySourceRequired`/`DiskSourceRequired` mismatch is a source-mode
   failure and does not silently convert bytes between modes; if no candidate
   matches, `NeedsClean`.
8. **No candidate.** Return `NeedsClean` with the deterministic failure list.
   An empty retention set also yields `NeedsClean` (a new attempt/checkpoint is
   needed), not `NeedsNewSession`.

### 4.2 Ranking

Sort candidates by:

```text
(raw_prefix_len descending,
 next_line descending,
 retain_id descending)   // stable monotonic id, never a pointer
```

The largest captured prefix whose hash matches is the best candidate; ties are
deterministic. The sort is a copy; `select` does not reorder the pool. In
effect this finds the greatest retained prefix that does not cross the first
changed byte, but it discovers that fact by hash-testing each candidate's own
boundary rather than by retaining the original raw bytes.

The phrase "longest unchanged prefix" needs a qualification. The snapshot
retains **hashes**, not the original raw source bytes. Therefore the design
tests each candidate's own prefix hash against the edited bytes; it does not
claim to compute a global longest common prefix. If a future slice wants exact
longest-prefix skip-ahead, it must add a bounded original-raw-prefix capture or
line-boundary sample index; this slice deliberately does not retain raw source
bytes (stale/unsafe and unnecessary for the full validator).

### 4.3 Read-only and failure ordering

`select` takes `&self`; it does not mutate the pool, snapshots, Session
resolver, disk or outputs. `admit` itself is pure/read-only: it reads the
edited bytes and current dependencies, re-resolves through a fresh memo view,
and returns an owned token or a typed error. `retain`/`remove`/`clear` mutate
only the pool's owned Arcs/index and never call `clear_caches` or any
filesystem write. A refused selection leaves every snapshot, owner and durable
file byte/metadata-identical.

## 5. Aux/out input generation and the real editor

### 5.1 Event-time ownership, not a path exemption

The readset keeps these phases distinct:

- `ExternalInputBaseline`: a pass-2 `main.aux`/`main.out` read before this
  attempt's own `\openout` for that name.
- `OwnedOutput { generation }`: a read/stat after this attempt truncated/wrote
  the target; the bytes are the attempt's internal version.
- `SourceOverlay`: a read of the memory main-source overlay.
- Lookup absence/presence: a first-class observation.

Equal bytes at different phases are different observations
([observation.rs:127](../../../crates/lrs-vm/src/session/observation.rs#L127)).
`FileLayer::read_phase` stamps the phase at the actual read
([io.rs:637](../../../crates/lrs-vm/src/session/io.rs#L637)). The guard compares
only external-input observations with durable disk; owned-output versions are
internal and are not compared to disk
([edit.rs:420](../../../crates/lrs-vm/src/session/edit.rs#L420),
[edit.rs:886](../../../crates/lrs-vm/src/session/edit.rs#L886)).

The retention index must preserve that distinction. `AuxOutStamp` records
`phase` and, for owned output, `generation`; only external stamps are a
selection prefilter. This is how a snapshot's **input generation** is kept
separate from its own **output generation**.

### 5.2 When warm settled outputs allow reuse

Reuse is allowed only when the existing full validator agrees. In practice:

| Situation | Admission result | Decision |
|---|---|---|
| Same original run, no publication between capture and edit; source/prefix/readset/local/resolver still exact | `Ok` | reuse allowed |
| A prior published pass rewrote aux/out to new bytes | external aux/out stamp or local baseline mismatch | `NeedsClean`; fresh pass/recheckpoint |
| A prior published pass rewrote aux/out to identical bytes but new mtime/inode, or rewrote log/PDF | local baseline/stat mismatch | `NeedsClean` under the current guard; do not reset timestamps or exempt outputs |
| Aux/out bytes and **all** captured local entries/metadata are genuinely unchanged (settled and not rewritten) | `Ok` if every other readset entry matches | reuse allowed; still full validation |
| Missing aux/out became present, present disappeared, or a new local file appeared | local baseline entry count/absence mismatch | `NeedsClean` |
| A dependency changed then reverted to the exact captured bytes/metadata | admission may pass; no special case | full validator decides |
| An attempt-owned output is read after `\openout` | `OwnedOutput`; not compared to disk | internal continuation only; never a durable-input proof |
| External tool (BibTeX/Biber/makeindex) ran between passes | aux/out/local baseline changed | `NeedsClean`; run the tool outside the session and start a fresh attempt |

"Warm settled" is not a semantic waiver. It means byte- and
metadata/identity-identical captured entries, verified by the current guard. A
real commit writes log and PDF, so a normal published edit almost always
invalidates older snapshots even when aux/out settle. This is intentional
conservatism, not a defect to paper over with a reset.

### 5.3 Research reset is measurement-only

The later-page research reset the run directory in place before every branch
sample and verified every non-main entry against the template
([later-page REPORT:35](../later-page-checkpoint-2026-11-16/REPORT.md#L35));
the progressive proof restored the template by overwriting files in place and
removing published extras between publications
([progressive-pause REPORT:72](../progressive-pause-2026-11-16/REPORT.md#L72)).
Those were necessary to compare branches against identical pass inputs. They
are **not** an operation this design may perform and are not evidence that a
production editor can reset durable aux/out to keep stale snapshots valid.

The current local validator compares every entry under the captured roots
except the main source
([edit.rs:1052](../../../crates/lrs-vm/src/session/edit.rs#L1052));
`LocalBaselineFingerprint::capture` includes regular files, directories,
symlinks, metadata and content hashes
([observation.rs:402](../../../crates/lrs-vm/src/session/observation.rs#L402)).
`FileLayer::commit` publishes log, path-sorted outputs and PDF
([io.rs:1890](../../../crates/lrs-vm/src/session/io.rs#L1890)). Therefore a
publication changes the local baseline; the design must return `NeedsClean`,
not rewrite the baseline.

### 5.4 Decision after output/input generation advances

- **Aux/out input generation changed:** `NeedsClean`. Start a fresh attempt
  (a fresh pass over the current durable inputs) and capture new checkpoints.
  Do not restore old aux/out. For a settled document, the fresh pass may
  produce the same aux/out; that new run is the valid baseline.
- **Output generation changed (log/PDF/aux/out published):**
  `NeedsClean`, even if bytes happen to match, because the captured local
  metadata/identity and external inputs are the production proof. Do not add
  output-role exemptions in this slice.
- **Session/env/resolver/format changed:** `NeedsNewSession`.
- **No candidate / edit consumed / no unread suffix:** `NeedsClean`; rewind or
  source surgery is not allowed.
- **Later failure inside a selected branch:** the existing guard poisons and
  commit returns `EditEpochChanged`; the pool cannot clear it. Discard the
  branch. Do not automatically retry or clean; a caller may later choose a
  fresh attempt.

### 5.5 Challenge: is useful selection sound under current limits?

The design is **sound** because it never replaces full admission. It is not
**useful for every editor flow**:

1. **Cross-publish retention is not useful with the current local baseline.**
   A normal commit publishes log/PDF; old snapshots fail `LocalBaselineChanged`
   on the next edit. The research's reset made cross-publication reuse look
   easier than production. This slice should therefore claim only one selected
   publication per retained original run, not persistent cross-edit
   checkpoints. A new untracked file in the document/output root (including an
   editor temp file) also changes the local entry count and refuses; there is
   no glob exemption.
2. **Failed-candidate validation is not free.** Later-page taps measured
   `validate_readset` at 11.35–13.67 ms and admission at 12.107–13.666 ms
   across the page-1/10/20/25 rows (page-25 admission 13.666 ms); page-25
   continuation was 32.309 ms. With capacity 4, a four-candidate fallback that
   reaches the oldest could spend roughly 45–55 ms before continuation,
   comparable to the page-25 remaining work. A successful first candidate is
   cheap; a failed chain can erase the saved page work. The index prefix/aux
   gate is required before full admission, and a stop condition is required if
   measurements show more than one failed full admission is common. No
   cross-candidate readset cache or validation-epoch grouping is proposed in
   this slice; each candidate uses its own immutable readset, and the separate
   lookup-replay experiment may inform a later optimization.
3. **Snapshot memory is a full deep copy.** The retained-payload research saw
   an allocator-sensitive marginal of 0–9.5 MiB between one and eight copies;
   that is not a per-snapshot byte number and does not justify a byte policy.
   Capacity 2–4 is only a hypothesis. A page-per-snapshot/COW design is not
   authorized by this design or by the research.
4. **Readset/local caps can make a later snapshot ineligible.** The observation
   ledger cap is 65,536 entries; the page-25 research used 8,693 (13.3%) with
   227 unread source lines. The local baseline is capped at 10,000 entries and
   256 MiB of hashed regular-file bytes. A larger document/output root can
   overflow and become `EditUnavailable`; retention cannot fix that. A bounded
   pool may retain fewer useful candidates than its count suggests. Overflow
   is a typed `NeedsClean`/not-selectable, never a weakened readset.
5. **Late resources can still poison a selected branch.** The guard allows
   bounded late font/map/style resources and late lookups, but a new package or
   other unreceipted read poisons; commit can refuse after continuation. That
   is safe but can consume work. Selection cannot predict it; no early
   admission success is a publication promise.
6. **Prefix ranking cannot see the whole edited suffix.** It only tests the
   captured prefix hash. A candidate may pass the prefix gate and fail
   translated-prefix/buffer/pending-token/readset checks; full admission is
   mandatory. The design does not retain raw source bytes to compute a global
   common prefix.

Recommendation: proceed only with the private same-run, one-publication
selection prototype, using capacity 1–2 control rows first and 3–4 only as a
configurable hypothesis. Do **not** claim persistent cross-edit reuse, and do
**not** add any local-baseline/output-role exemption, until a separate reviewed
slice models event-time output generation and proves it against a real
published-edit sequence without resetting durable files.

## 6. Hazard matrix

| Hazard | Existing guard/evidence | Selection behavior | Required addition/decision |
|---|---|---|---|
| Wrong job name | `vm.job_name` actual; log/aux/PDF names depend on it; `start_job` opens log after job name is known ([lib.rs:1741](../../../crates/lrs-vm/src/lib.rs#L1741)) | exact `job_name` mismatch => skip or `NeedsClean`; never match by source bytes | `JobIdentity` stored in snapshot/index |
| Same source bytes, different file/job | canonical id + origin in `MainSourceBaseline`; session identity | canonical/origin/job/run must match before any admission | `SnapshotKey`; no byte-only dedup |
| Repeated source input | `capture_edit_baseline` refuses multiple main receipts and `SecondMainSourceOccurrence`; `main_is_unambiguous` catches read/stat/open-input/output aliases ([edit.rs:1276](../../../crates/lrs-vm/src/session/edit.rs#L1276), [edit.rs:1431](../../../crates/lrs-vm/src/session/edit.rs#L1431)) | snapshot is not selectable; manual continuation unchanged | retain eligibility check |
| Raw main utility | capture refuses main-source `Read`/`Stat` raw utilities ([edit.rs:1379](../../../crates/lrs-vm/src/session/edit.rs#L1379)); guard can poison late metadata | no raw-file helper is used to rank; index never treats utility output as proof | keep capture refusal; no new route |
| Dependency changed | `validate_readset` re-reads external source/read/stat/open-input and re-resolves lookups ([edit.rs:718](../../../crates/lrs-vm/src/session/edit.rs#L718)) | full admission fails => `NeedsClean`; no candidate fallback bypass | unchanged |
| Missing → present / present → missing | lookup absence re-resolution; local baseline entry count; `ExternalSourceMissing`/`LocalBaselineChanged` | full admission fails => `NeedsClean` | unchanged |
| Symlink retarget / casefold shadow | `TargetIdentity` canonical/entry/symlink/inode; `read_disk_edited` canonicalizes; fresh resolver view; local symlink entries | source key canonical; mismatch/skip; full admission authoritative | no path-only matching |
| Metadata-only change | `Stat` len/mtime/inode/nlink and local baseline mtime/inode/nlink ([edit.rs:816](../../../crates/lrs-vm/src/session/edit.rs#L816), [edit.rs:1085](../../../crates/lrs-vm/src/session/edit.rs#L1085)) | candidate fails; `NeedsClean`; do not reset timestamps | unchanged |
| Prefix/buffer changed | `main_prefix_matches` checks cursor/buffer/endlinechar/pending token ([edit.rs:1175](../../../crates/lrs-vm/src/session/edit.rs#L1175)) | prefix-hash gate then full admission; older candidate may still validate | no rewind/prefix replay |
| Edit consumed (read-ahead) | `NoUnreadSuffix`/`PrefixOrBufferedLineChanged`; later-page source cursor evidence | candidate skipped; older candidate full-validated; all fail => `NeedsClean` | no source surgery |
| Commit poison after admission | `EditGuard::revalidate` before publication; `CommitError::EditEpochChanged` ([edit.rs:550](../../../crates/lrs-vm/src/session/edit.rs#L550), [io.rs:1890](../../../crates/lrs-vm/src/session/io.rs#L1890)) | selection token already returned; caller must discard/retry fresh; pool cannot clear poison | unchanged |
| Evicted admission token | `capture_id` equality; no VM in token | return Arc lease with admission; no lease => typed pool miss, never use-after-free | `SelectionOutcome::Admitted` owns snapshot Arc |
| Pending branch lifetime | captured `after_token`; `instantiate_edited` deep-clones | branch owns its clone/guard; pool clear/eviction does not affect it | no shared mutable token |
| Pool clear/cancel | no global state; Snapshot is in-memory | drop only; no clean compile, no resolver clear, no disk write | explicit `clear`/`Drop` |
| Aux/out input generation | `ReadPhase`/`OutputVersion` event time | external stamps prefiltered; owned output never compared to disk; full admission decides | `AuxOutStamp`/`InputEpochId` index fields |
| Published edit / local baseline | all local entries except main; commit publishes log/PDF | old snapshot => `NeedsClean`; fresh pass/recheckpoint; **no reset or exemption** | policy decision documented in §5 |

## 7. Index metadata vs retained bytes vs validation

| Layer | Contents | Bound | Is it proof? |
|---|---|---|---|
| Snapshot index | `SnapshotKey`, `PrefixKey`, source/version hashes, job/run ids, resolver/env digests, input epoch/aux stamps, boundary/pages, retain id | O(capacity) small records; no source/dependency bytes | **No**; ranking/compatibility hint only |
| Retained snapshot bytes | Full deep-cloned `Vm` (tokens, node arena, font/PDF/image/import state, source line banks/input stack, overlay/journal/ledger/local baseline) | Count only; caller chooses; no RSS/byte budget | Captured state, not a dependency proof |
| Full admission | Current source/edited bytes, prefix/buffer/token, complete readset, local baseline, resolver config/DB, fresh memo view | Existing observation/local caps; overflow => unavailable | **Yes**, for admission of this candidate |
| Runtime guard | Every later read/stat/lookup/open-input vs readset/local baseline; late-resource/lookup caps | Existing caps | Refuses unreceipted/late changes |
| Commit | Complete readset revalidation before first durable side effect | Existing guard | **Yes**, final publication gate |

`InputEpochId` is a digest over captured event-time observations (including
external input phases and owned-output generations). It binds provenance; it
does not prove that unobserved distribution files are unchanged, and it is not
a byte budget. `AuxOutStamp` is similarly a selection hint. The only actual
dependency validation remains `validate_readset` + guard + commit. The full VM
still contains its existing translated source line banks/buffered input; those
are captured interpreter state, not a new raw-source identity and not used as
the original raw proof. The index adds no raw source bytes.

## 8. Implementation estimate and execution plan

### 8.1 Smallest implementation estimate

Docs-only estimate, not a commitment:

| Step | Work | Estimate |
|---|---|---:|
| 0 | `RunToken`/lineage/job fields on attempt/snapshot; edited-descendant capture reason | 40–60 min |
| 1 | `SnapshotKey`/`PrefixKey`/`InputEpochId`/`AuxOutStamp` derived from existing baselines/ledger; retention module | 60–90 min |
| 2 | `SnapshotRetention` capacity/eviction/clear; `select` prefix gate + full `admit` loop + typed outcomes | 60–90 min |
| 3 | Focused positive/negative tests (below), no corpus/timing campaign | 90–150 min |
| 4 | One coherent independent pre-review; owner repairs | external to estimate |
| **Total** | | **≈3.5–5.5 h** |

The earlier edit-admission contract estimated 3–4 h for its coherent slice; the
retention/index layer adds roughly 1–1.5 h. A 1–2 h attempt would either omit
the full-validator fallback or produce index-only types with no exact positive
case; do not claim a selection feature from that.

### 8.2 Positive execution plan

All rows use the existing fixed-clock/closed-stdin/captured-terminal profile,
one Session, one original run, actual guards, and **no template restore in the
live run directory**. Clean comparisons use a separate fixture copy or an
in-memory map captured from a clean run, never a rewrite of the candidate's
durable inputs.

1. **One run, two/three retained checkpoints.** 02010 warm-aux; pause page 1,
   page 10, page 20; retain 3 (capacity 3). Assert retained keys share
   run/job/source/version; prefixes strictly increase; snapshot fingerprints
   unchanged after later captures.
2. **Best-candidate selection.** Edit near the end, after all captured
   prefixes. `select` ranks page 20 first; one full admission succeeds;
   `instantiate_edited` continues; branch artifact map/terminal equal the clean
   edited map from the separate fixture; the paused owner and other snapshots
   remain unchanged.
3. **Fallback only through full validation.** Edit between page-10 and page-20
   prefixes: page-20 prefix gate fails; page-10 full admission succeeds; branch
   exact against its own clean map; no newer admission/replacement bytes are
   reused.
4. **Older candidate still exact.** Edit before page-10 prefix but after page-1
   prefix: page-20/page-10 skipped by prefix; page-1 full admission succeeds;
   exact branch. This proves the ranking is not a single hardcoded page.
5. **Capacity 1 control.** One retained snapshot behaves like the accepted
   manual one-checkpoint path; exactness unchanged.
6. **Capacity 4 hypothesis.** Four retained checkpoints (only as a policy
   hypothesis); record selection order, admission count, capture/RSS and
   continuation; no production default.
7. **Clear/evict lifetime.** Select and instantiate, then `clear`/evict the
   pool; branch continues and commits exact; no orphan token use; old paused
   owner unaffected.
8. **Edited descendant refusal.** Snapshot an edited branch, attempt `retain`;
   typed refusal; continuation of that snapshot still works if manually used;
   no chained-edit claim.

### 8.3 Negative execution plan (read-only, durable inventory asserted)

1. Same source bytes, different `-jobname`: no candidate; `NeedsClean`/
   `NeedsNewSession` with no branch; durable files unchanged.
2. Different Session/cwd/format/env/resolver: `NeedsNewSession`; pool
   unchanged.
3. Observation policy disabled or resolver baseline unavailable: snapshot not
   selectable; manual continuation still works.
4. Changed consumed prefix: prefix gate/full admission refuses; no mutation.
5. Edit before every retained prefix or edit consumed by read-ahead:
   `NeedsClean`; no rewind/source rewrite.
6. Cached aux changed after capture/admission: full admission refuses or
   commit poisons `EditEpochChanged`; durable files unchanged; owner/branch
   drop semantics as accepted.
7. Present→missing or missing→present aux/out/local file: `NeedsClean`; do
   not create/restore it.
8. Metadata-only dependency change (same bytes, new mtime/inode): refusal;
   no timestamp reset.
9. Symlink retarget/casefold shadow/new local shadow: refusal; no path-only
   acceptance.
10. Second main source occurrence/raw main utility: snapshot not selectable.
11. Published edit then old snapshot with settled aux/out but changed
    log/PDF: `NeedsClean` due to local baseline; **assert the design never
    resets the output directory or exempts log/PDF/aux/out**. Then start a
    fresh attempt and capture a new set; prove the new set selects exact.
12. Eviction/clear while an admission exists: selection lease still valid;
    a bare retain id returns typed pool miss, no panic; branch commit exact.
13. Cancellation/drop during selection: no durable writes, no clean compile,
    no resolver clear, owner/snapshots unchanged.
14. Reserved/stale candidate: `retained_id` after `remove` -> typed miss; no
    aliasing to another snapshot's `capture_id`.

### 8.4 Next proof

After design review, the next bounded proof is **not** a production pool claim;
it is a test-only measurement of this contract on the retained 02010 fixture:

- capacity 1, 2, 3 and 4 as a policy hypothesis (no hardcoded production
  number);
- capture/index/retain cost, prefix-gate cost, number of full admissions per
  edit, admission/continuation/commit cost, and whole-process RSS;
- one publication, no live-directory reset; after the publication, show the
  old pool returns `NeedsClean` because the local baseline/output generation
  advanced; start a fresh pass and show the new pool can select;
- one wrong-job and one different-session negative; one edited-descendant
  refusal; one eviction/clear lifetime row;
- stop if selection overhead exceeds saved continuation, if more than one
  failed full admission is typical, or if the local-baseline invalidation makes
  even the intended one-edit flow refuse. No production code or claim until a
  separate coherent implementation is reviewed.

## 9. Boundaries and status

This design does **not** implement or approve:

- automatic selection, automatic page cadence, a public API, CLI/editor route,
  daemon, preview, capsule, schema/format change, corpus/gate/font change;
- COW/fork/shared page pool; full-copy snapshots remain the implementation;
- cross-publication retention or any durable aux/out reset/path exemption;
- a positive-only reuse path without full admission/guard/commit;
- an automatic clean fallback or external tool invocation;
- a race-free filesystem snapshot or concurrent-editor publication claim. A
  source/aux change during selection is caught by the admission hash/stat
  checks or later by the guard/commit; it is not prevented by this design;
- a speed, editor-latency, pdfTeX-comparison, corpus or general-validity claim.

Source remains the reviewed private progressive-pause state: 699 passed / 0
failed / 66 ignored, schema 33; corpus remains 106 verified full passes plus the
accepted 14505 reference bug (strict FAIL) / 08149 compare-budget NOVERDICT out
of 108; font six only; V12 parked; no 100% parity/general waiver. Protected
source is unchanged by this docs-only packet.

## 10. Provenance and reproduction

- Base `deed58be695c31365e98f378e5cfd48b50bf975a`; reviewed source
  `35b1c2c02cf8bfa34f0382f867d8f12e5fda29ff`; crates tree
  `1d04032fdb2a093a0d6be03b6ad27a04de30d49e`.
- Read: `docs/trial/session-edit-admission-contract-2026-11-16/REPORT.md`,
  `SEAM-TABLE.md`, `ROOT-IMPLEMENTATION-PLAN.md`;
  `private-session-snapshot-core-2026-11-16/REPORT.md`;
  `progressive-pause-2026-11-16/CONTRACT.md`, `REPORT.md`,
  `ROOT-ACCEPTANCE.md`; `later-page-checkpoint-2026-11-16/REPORT.md`,
  `ROOT-ASSESSMENT.md`; `edited-suffix-latency-2026-11-16/ROOT-ASSESSMENT.md`;
  `persistent-session-foundation-2026-11-15/REPORT.md`; the source seams in
  `SEAM-MAP.md`.
- No build, test, benchmark, hash helper, corpus, format, filesystem sweep or
  fixture-tree copy was run. `REPRO.md` records the read-only verification
  commands and the fresh-archive manifest check.
- No Arena, model review, child agent, PR, new worktree, manager/PLAN edit or
  main/trial/sibling push was used. This report is not a self-GO.
