//! Crate-private bounded retention and selection of original-run snapshots.
//!
//! This is not a public checkpoint store, a selector daemon or a replacement
//! for edit admission.  It retains complete immutable `SessionSnapshot`s from
//! one successful original continuity run, orders them by immutable captured
//! prefix facts, and calls the unchanged full validator for every returned
//! candidate.  The pool never writes, registers requests, clears resolver
//! caches, runs a compile or publishes.

use std::num::NonZeroUsize;
use std::path::PathBuf;
use std::sync::Arc;

use super::CompileAttempt;
use super::Session;
use super::continuity::{ContinuityError, DocumentJobKey, MainSourceIdentity, PublicationOwnerState};
use super::edit::{
    check_revision_child, revision_from_snapshot, EditAdmissionError, EditMismatch,
    EditSnapshotBaseline, EditUnavailableReason, EditedInput, MainSourceBaseline, MainSourceOrigin,
    SessionEditAdmission, SourceRevisionWitness,
};
use super::snapshot::{
    BranchToken, RunToken, SessionSnapshot, ShippedPageTarget, SnapshotBoundary, SnapshotError,
};

/// A lifetime-bound id.  The opaque pool token prevents a raw numeric id from
/// another pool being accepted by `remove`; ids are also never reused inside
/// one pool.
#[derive(Clone)]
pub(crate) struct RetentionId {
    pool: Arc<()>,
    value: u64,
}

impl RetentionId {
    pub(crate) fn value(&self) -> u64 {
        self.value
    }
}

impl std::fmt::Debug for RetentionId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "RetentionId({})", self.value)
    }
}

impl PartialEq for RetentionId {
    fn eq(&self, other: &RetentionId) -> bool {
        Arc::ptr_eq(&self.pool, &other.pool) && self.value == other.value
    }
}

impl Eq for RetentionId {}

#[derive(Clone, Debug)]
pub(crate) enum RetainOutcome {
    Retained {
        id: RetentionId,
        evicted: Option<RetentionId>,
    },
    AlreadyRetained(RetentionId),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum RetainError {
    DifferentSession,
    DifferentRun,
    DifferentJob,
    DifferentSource,
    DifferentSourceOrigin,
    DifferentSourceVersion,
    ContinuityRequired,
    EditedDescendant,
    /// A promoted pool accepts only promotion-installed staged revisions.
    PromotedPool,
    NotSelectable(EditUnavailableReason),
    IdSpaceExhausted,
}

impl std::fmt::Display for RetainError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            RetainError::DifferentSession => write!(f, "snapshot belongs to another session"),
            RetainError::DifferentRun => write!(f, "snapshot belongs to another original run"),
            RetainError::DifferentJob => write!(f, "snapshot belongs to another job"),
            RetainError::DifferentSource => write!(f, "snapshot belongs to another main source"),
            RetainError::DifferentSourceOrigin => {
                write!(f, "snapshot main source has another origin")
            }
            RetainError::DifferentSourceVersion => {
                write!(f, "snapshot main source has another captured version")
            }
            RetainError::ContinuityRequired => {
                write!(f, "retention requires an opt-in continuity snapshot")
            }
            RetainError::EditedDescendant => {
                write!(f, "an edited descendant is not an original checkpoint")
            }
            RetainError::PromotedPool => {
                write!(f, "a promoted pool accepts only promotion-installed revisions")
            }
            RetainError::NotSelectable(reason) => {
                write!(f, "snapshot edit baseline is not selectable: {reason:?}")
            }
            RetainError::IdSpaceExhausted => write!(f, "retention id space exhausted"),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum RemoveError {
    WrongPool,
}

#[derive(Clone, Debug)]
pub(crate) enum CandidateRejection {
    CapturedAtOrAfterTargetPage {
        captured_pages: i32,
        target_page: i32,
    },
    InexactTargetBoundary {
        boundary: SnapshotBoundary,
        captured_pages: i32,
        target_page: i32,
    },
    PrefixLength {
        prefix_len: u64,
        edited_len: usize,
    },
    PrefixHash {
        prefix_len: u64,
    },
    RequestNotAdvanced {
        current_epoch: u64,
        capture_epoch: u64,
    },
    Admission(EditAdmissionError),
}

#[derive(Clone, Debug)]
pub(crate) struct CandidateFailure {
    pub(crate) id: RetentionId,
    pub(crate) rejection: CandidateRejection,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum SelectionFailureKind {
    EmptyPool,
    WrongRun,
    /// The retained checkpoint/run no longer matches current semantic inputs.
    /// A fresh compile pass and fresh checkpoint are required; the same
    /// continuity Session may still refuse `start` with `StaleWorld`, so a
    /// fresh Session may be the actual recovery.
    NeedsClean {
        detail: String,
    },
    /// The Session/owner/resolver/profile identity cannot be repaired by
    /// retrying selection.
    NeedsNewSession {
        detail: String,
    },
    Unsupported {
        detail: String,
    },
    /// The caller has not registered a source request newer than a candidate's
    /// capture epoch.  Registering the actual current revision may fix this.
    RequestNotAdvanced {
        current_epoch: u64,
        latest_capture_epoch: u64,
    },
    /// A request exists but does not match the actual edited bytes/origin/path.
    /// Merely incrementing the epoch does not fix this category.
    RequestMismatch {
        detail: String,
    },
    InputMismatch {
        detail: String,
    },
    NoPrefixCompatible {
        earliest_prefix_len: u64,
        edited_len: usize,
    },
    /// Every retained checkpoint in the pool was captured at or after the
    /// requested shipped page, so none can pause strictly before it.
    NoCheckpointBeforePage {
        target_page: i32,
        earliest_captured_pages: i32,
    },
    /// Every retained checkpoint in the pool was captured after the requested
    /// shipped page, or at it with an inexact/overshot boundary.
    NoCheckpointAtOrBeforePage {
        target_page: i32,
        earliest_captured_pages: i32,
    },
}

#[derive(Clone, Debug)]
pub(crate) struct SelectionFailure {
    pub(crate) kind: SelectionFailureKind,
    pub(crate) candidates: Vec<CandidateFailure>,
}

impl SelectionFailure {
    fn new(kind: SelectionFailureKind) -> SelectionFailure {
        SelectionFailure {
            kind,
            candidates: Vec::new(),
        }
    }

    fn with_candidates(
        kind: SelectionFailureKind,
        candidates: Vec<CandidateFailure>,
    ) -> SelectionFailure {
        SelectionFailure { kind, candidates }
    }
}

pub(crate) enum SelectionOutcome {
    Selected(SelectedCheckpoint),
    NotSelected(SelectionFailure),
}

pub(crate) struct SelectedCheckpoint {
    pub(crate) id: RetentionId,
    pub(crate) snapshot: Arc<SessionSnapshot>,
    pub(crate) admission: SessionEditAdmission,
}

impl SelectedCheckpoint {
    /// Create the one independent branch for this selection.  This is the only
    /// whole-VM clone in the selection flow and goes through the existing
    /// `instantiate_edited` capture-id check.
    pub(crate) fn instantiate(self) -> Result<CompileAttempt, SnapshotError> {
        let SelectedCheckpoint {
            id: _,
            snapshot,
            admission,
        } = self;
        snapshot.instantiate_edited(admission)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum StageError {
    EmptyPool,
    AlreadyActive,
    NoActive,
    Capacity,
    DifferentBranch,
    Duplicate,
    Snapshot(String),
    SourceMismatch,
    Unsupported(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum PromoteError {
    NoStaged,
    NoSeal,
    Empty,
    WrongBranchSeal,
    WrongOwner,
    WrongKey,
    StaleHead,
    StaleRequest,
    StaleGeneration,
    StaleSource(String),
    StaleWorld(String),
    Overflow(String),
    Owner(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct SourceAffinity {
    canonical: PathBuf,
    entry_path: PathBuf,
    symlink: Option<PathBuf>,
    origin: MainSourceOrigin,
    open_seq: u64,
    raw_len: u64,
    raw_sha256: [u8; 32],
    translated_lines_sha256: [u8; 32],
    line_count: usize,
    xord_sha256: [u8; 32],
}

impl SourceAffinity {
    fn from_baseline(source: &MainSourceBaseline) -> SourceAffinity {
        SourceAffinity {
            canonical: source.canonical.clone(),
            entry_path: source.entry_path.clone(),
            symlink: source.symlink.clone(),
            origin: source.origin,
            open_seq: source.open_seq,
            raw_len: source.raw_len,
            raw_sha256: source.raw_sha256,
            translated_lines_sha256: source.translated_lines_sha256,
            line_count: source.line_count,
            xord_sha256: source.xord_sha256,
        }
    }
}

fn revision_matches_affinity(witness: &SourceRevisionWitness, source: &SourceAffinity) -> bool {
    witness.validate().is_ok()
        && witness.current_raw() == (source.raw_len, source.raw_sha256)
        && witness.current_line_facts() == (source.translated_lines_sha256, source.line_count)
        && witness.anchor().0 == source.open_seq
        && witness.anchor().5 == source.xord_sha256
}

fn source_matches_affinity(source: &MainSourceBaseline, affinity: &SourceAffinity) -> bool {
    source.canonical == affinity.canonical
        && source.entry_path == affinity.entry_path
        && source.symlink == affinity.symlink
        && source.origin == affinity.origin
        && source.open_seq == affinity.open_seq
        && source.raw_len == affinity.raw_len
        && source.raw_sha256 == affinity.raw_sha256
        && source.translated_lines_sha256 == affinity.translated_lines_sha256
        && source.line_count == affinity.line_count
        && source.xord_sha256 == affinity.xord_sha256
}

#[derive(Clone, Debug)]
struct RetentionAffinity {
    session: Arc<()>,
    run: RunToken,
    key: DocumentJobKey,
    job_name: String,
    source: SourceAffinity,
    /// Checked source-revision witness of this pool generation.  Built from the
    /// original baseline at `g0` and from the accepted staged revision on
    /// promotion.
    revision: SourceRevisionWitness,
}

#[derive(Clone, Debug)]
struct PrefixIndex {
    raw_prefix_len: u64,
    raw_prefix_sha256: [u8; 32],
    next_line: usize,
    capture_request_epoch: u64,
}

struct RetainedSnapshot {
    id: RetentionId,
    snapshot: Arc<SessionSnapshot>,
    prefix: PrefixIndex,
}

struct StagedEntry {
    snapshot: Arc<SessionSnapshot>,
    prefix: PrefixIndex,
}

struct StagedReplacement {
    capacity: NonZeroUsize,
    affinity: RetentionAffinity,
    branch: BranchToken,
    source: Option<SourceAffinity>,
    main: Option<MainSourceIdentity>,
    request_epoch: u64,
    head_before: u64,
    head_after: u64,
    from_generation: u64,
    to_generation: u64,
    /// Checked witness of the live pool revision the branch selected.
    parent_revision: SourceRevisionWitness,
    /// Checked revision witness installed by the first captured entry, cached
    /// only after exact equality with every later entry.
    revision: Option<SourceRevisionWitness>,
    entries: Vec<StagedEntry>,
}

/// Deterministic count-bounded retention set for one original run.
pub(crate) struct SnapshotRetention {
    capacity: NonZeroUsize,
    pool_id: Arc<()>,
    next_id: u64,
    generation: u64,
    affinity: Option<RetentionAffinity>,
    entries: Vec<RetainedSnapshot>,
    staged: Option<StagedReplacement>,
}

impl SnapshotRetention {
    pub(crate) fn new(capacity: NonZeroUsize) -> SnapshotRetention {
        SnapshotRetention {
            capacity,
            pool_id: Arc::new(()),
            next_id: 0,
            generation: 0,
            affinity: None,
            entries: Vec::new(),
            staged: None,
        }
    }

    pub(crate) fn capacity(&self) -> NonZeroUsize {
        self.capacity
    }

    pub(crate) fn len(&self) -> usize {
        self.entries.len()
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub(crate) fn run_token(&self) -> Option<&RunToken> {
        self.affinity.as_ref().map(|affinity| &affinity.run)
    }

    pub(crate) fn generation(&self) -> u64 {
        self.generation
    }

    pub(crate) fn staged_len(&self) -> usize {
        self.staged.as_ref().map_or(0, |staged| staged.entries.len())
    }

    pub(crate) fn has_staged(&self) -> bool {
        self.staged.is_some()
    }

    pub(crate) fn staged_matches_branch(&self, branch: &BranchToken) -> bool {
        self.staged
            .as_ref()
            .is_some_and(|staged| staged.branch.same(branch))
    }

    pub(crate) fn cancel_staged_for_branch(&mut self, branch: &BranchToken) -> bool {
        if self.staged_matches_branch(branch) {
            self.staged = None;
            true
        } else {
            false
        }
    }

    #[cfg(test)]
    pub(crate) fn set_next_id_for_test(&mut self, next_id: u64) {
        self.next_id = next_id;
    }

    #[cfg(test)]
    pub(crate) fn affinity_revision_for_test(&self) -> Option<&SourceRevisionWitness> {
        self.affinity.as_ref().map(|affinity| &affinity.revision)
    }

    #[cfg(test)]
    pub(crate) fn staged_parent_revision_for_test(&self) -> Option<&SourceRevisionWitness> {
        self.staged.as_ref().map(|staged| &staged.parent_revision)
    }

    #[cfg(test)]
    pub(crate) fn staged_revision_for_test(&self) -> Option<&SourceRevisionWitness> {
        self.staged.as_ref().and_then(|staged| staged.revision.as_ref())
    }

    /// Begin the one active staged replacement set for this coordinator.  The
    /// active pool is not changed.  Only one set may be active.
    pub(crate) fn begin_staged(
        &mut self,
        session: &Session,
        branch: &CompileAttempt,
    ) -> Result<(), StageError> {
        if self.staged.is_some() {
            return Err(StageError::AlreadyActive);
        }
        if self.entries.is_empty() || self.affinity.is_none() {
            return Err(StageError::EmptyPool);
        }
        if branch.phase() != super::AttemptPhase::Paused {
            return Err(StageError::Unsupported("branch is not paused".into()));
        }
        let branch_token = branch
            .branch_token()
            .ok_or_else(|| StageError::Unsupported("no edited branch token".into()))?
            .clone();
        let Some(lineage) = branch.lineage() else {
            return Err(StageError::Unsupported("no continuity lineage".into()));
        };
        if !lineage.is_edited() {
            return Err(StageError::DifferentBranch);
        }
        if branch
            .vm()
            .host
            .attempt_layer()
            .and_then(super::io::FileLayer::edit_guard)
            .is_some_and(|guard| guard.admitted_child.is_some())
        {
            return Err(StageError::Unsupported(
                "child-edit branch does not stage replacement checkpoints".into(),
            ));
        }
        let affinity = self.affinity.as_ref().expect("checked").clone();
        let Some(branch_run) = branch.run_token() else {
            return Err(StageError::DifferentBranch);
        };
        if !affinity.run.same(branch_run) {
            return Err(StageError::DifferentBranch);
        }
        if !self.entries[0].snapshot.same_session(session) {
            return Err(StageError::Unsupported("different session".into()));
        }
        let ticket = branch
            .continuity_ticket()
            .ok_or_else(|| StageError::Unsupported("no continuity ticket".into()))?;
        let handle = session
            .continuity_owner()
            .ok_or_else(|| StageError::Unsupported("continuity disabled".into()))?;
        {
            let owner = handle.borrow();
            if owner.key() != Some(&affinity.key) {
                return Err(StageError::Unsupported("owner scope changed".into()));
            }
            if !matches!(owner.state(), PublicationOwnerState::Current(_)) {
                return Err(StageError::Unsupported(
                    "owner has no current verified world".into(),
                ));
            }
            if owner.generation() != self.generation
                || ticket.generation() != self.generation
                || affinity.revision.generation != self.generation
                || owner.head() != ticket.expected_head()
                || owner.request_epoch() != ticket.request_epoch()
            {
                return Err(StageError::Unsupported(
                    "branch ticket generation is not current".into(),
                ));
            }
        }
        // Positive parentage: the branch's checked admission witness, its guard
        // source and the live pool revision must describe the same selected
        // revision.  Zero is only the special case, never a bypass.
        let parent_revision = branch.parent_revision().ok_or_else(|| {
            StageError::Unsupported("branch has no checked parent revision witness".into())
        })?;
        let Some(branch_source) = branch.edit_source_baseline() else {
            return Err(StageError::Unsupported(
                "branch has no selected source baseline".into(),
            ));
        };
        if parent_revision.generation != self.generation
            || !revision_matches_affinity(parent_revision, &affinity.source)
            || &affinity.revision != parent_revision
            || !source_matches_affinity(branch_source, &affinity.source)
            || !parent_revision.matches_source(branch_source)
        {
            return Err(StageError::Unsupported(
                "branch parent revision does not match the live pool revision".into(),
            ));
        }
        let to_generation = self
            .generation
            .checked_add(1)
            .ok_or_else(|| StageError::Unsupported("checkpoint generation overflow".into()))?;
        self.staged = Some(StagedReplacement {
            capacity: self.capacity,
            affinity,
            branch: branch_token,
            source: None,
            main: None,
            request_epoch: ticket.request_epoch(),
            head_before: ticket.expected_head(),
            head_after: ticket
                .expected_head()
                .checked_add(1)
                .ok_or_else(|| StageError::Unsupported("publication head overflow".into()))?,
            from_generation: self.generation,
            to_generation,
            parent_revision: parent_revision.clone(),
            revision: None,
            entries: Vec::new(),
        });
        Ok(())
    }

    /// Capture one actual page-boundary staged snapshot.  No active pool entry
    /// is changed; the set remains bounded by the pool capacity.
    pub(crate) fn capture_staged(
        &mut self,
        branch: &mut CompileAttempt,
    ) -> Result<(), StageError> {
        let snapshot = branch
            .snapshot_staged_replacement()
            .map_err(|error| StageError::Snapshot(error.to_string()))?;
        let staged = self.staged.as_mut().ok_or(StageError::NoActive)?;
        let binding = snapshot
            .staged
            .as_ref()
            .ok_or_else(|| StageError::Snapshot("snapshot has no staged binding".into()))?;
        if !branch
            .branch_token()
            .is_some_and(|token| token.same(&staged.branch))
            || !binding.branch_token.same(&staged.branch)
        {
            return Err(StageError::DifferentBranch);
        }
        if binding.request_epoch != staged.request_epoch
            || binding.head_before != staged.head_before
            || binding.head_after != staged.head_after
            || binding.from_generation != staged.from_generation
            || binding.to_generation != staged.to_generation
        {
            return Err(StageError::SourceMismatch);
        }
        let revision = SourceRevisionWitness {
            generation: binding.to_generation,
            provenance: binding.provenance.clone(),
        };
        check_revision_child(
            &binding.provenance,
            &staged.parent_revision,
            binding.request_epoch,
            (
                binding.source.raw_len,
                binding.source.raw_sha256,
                binding.source.translated_lines_sha256,
                binding.source.line_count,
            ),
        )
        .map_err(|_| StageError::SourceMismatch)?;
        let Some(child_generation) = staged.parent_revision.generation.checked_add(1) else {
            return Err(StageError::SourceMismatch);
        };
        if revision.generation != staged.to_generation || revision.generation != child_generation {
            return Err(StageError::SourceMismatch);
        }
        let Some(continuity) = snapshot.continuity.as_ref() else {
            return Err(StageError::SourceMismatch);
        };
        if continuity.capture_request_epoch != staged.request_epoch
            || continuity.capture_head != staged.head_before
            || continuity.capture_generation != staged.to_generation
        {
            return Err(StageError::SourceMismatch);
        }
        if !staged
            .affinity
            .run
            .same(snapshot.run_token().ok_or(StageError::DifferentBranch)?)
        {
            return Err(StageError::DifferentBranch);
        }
        let source = SourceAffinity::from_baseline(&binding.source);
        if let Some(existing) = &staged.source {
            if existing != &source || staged.main.as_ref() != Some(&continuity.main) {
                return Err(StageError::SourceMismatch);
            }
        }
        if let Some(existing) = &staged.revision {
            if existing != &revision {
                return Err(StageError::SourceMismatch);
            }
        }
        let (raw_prefix_len, raw_prefix_sha256, next_line) =
            match &snapshot.edit_baseline {
                EditSnapshotBaseline::Available { prefix, .. } => {
                    (prefix.raw_prefix_len, prefix.raw_prefix_sha256, prefix.next_line)
                }
                EditSnapshotBaseline::Unavailable(reason) => {
                    return Err(StageError::Snapshot(format!(
                        "derived baseline unavailable: {reason:?}"
                    )));
                }
            };
        if staged.entries.len() >= staged.capacity.get() {
            return Err(StageError::Capacity);
        }
        if staged.entries.iter().any(|entry| {
            entry.prefix.raw_prefix_len == raw_prefix_len
                && entry.prefix.raw_prefix_sha256 == raw_prefix_sha256
                && entry.prefix.next_line == next_line
        }) {
            return Err(StageError::Duplicate);
        }
        // Every fallible check passed: publish set metadata and the entry
        // together.  No earlier error may have mutated the set.
        if staged.source.is_none() {
            staged.source = Some(source);
            staged.main = Some(continuity.main.clone());
        }
        if staged.revision.is_none() {
            staged.revision = Some(revision);
        }
        staged.entries.push(StagedEntry {
            snapshot: Arc::new(snapshot),
            prefix: PrefixIndex {
                raw_prefix_len,
                raw_prefix_sha256,
                next_line,
                capture_request_epoch: staged.request_epoch,
            },
        });
        Ok(())
    }

    pub(crate) fn cancel_staged(&mut self) -> bool {
        self.staged.take().is_some()
    }

    /// Build a complete offside pool, advance the live generation exactly once,
    /// then swap the active entries.  Any refusal leaves the old pool and live
    /// pre-promotion state untouched.  The post-commit head is never rolled back.
    pub(crate) fn promote_staged(
        &mut self,
        session: &Session,
        committed: &super::CommittedAttempt,
    ) -> Result<u64, PromoteError> {
        let staged = self.staged.as_ref().ok_or(PromoteError::NoStaged)?;
        if staged.entries.is_empty() {
            return Err(PromoteError::Empty);
        }
        let seal = committed
            .continuity_seal
            .as_ref()
            .ok_or(PromoteError::NoSeal)?;
        let source = staged.source.as_ref().ok_or(PromoteError::StaleSource(
            "staged set has no captured source".into(),
        ))?;
        let main = staged.main.as_ref().ok_or(PromoteError::StaleSource(
            "staged set has no captured main identity".into(),
        ))?;
        let live_affinity = self.affinity.as_ref().ok_or(PromoteError::StaleSource(
            "live pool has no captured affinity".into(),
        ))?;
        if staged.parent_revision != live_affinity.revision
            || self.generation != live_affinity.revision.generation
            || self.generation != staged.from_generation
            || staged.parent_revision.generation != self.generation
            || staged.to_generation
                != self
                    .generation
                    .checked_add(1)
                    .ok_or_else(|| {
                        PromoteError::Overflow("checkpoint generation overflow".into())
                    })?
            || staged.affinity.source != live_affinity.source
            || !revision_matches_affinity(&staged.parent_revision, &live_affinity.source)
        {
            return Err(PromoteError::StaleGeneration);
        }
        let revision = staged.revision.as_ref().ok_or(PromoteError::StaleSource(
            "staged set has no checked revision witness".into(),
        ))?;
        if revision.generation != staged.to_generation
            || check_revision_child(
                &revision.provenance,
                &staged.parent_revision,
                staged.request_epoch,
                (
                    source.raw_len,
                    source.raw_sha256,
                    source.translated_lines_sha256,
                    source.line_count,
                ),
            )
            .is_err()
            || revision.current_raw() != (source.raw_len, source.raw_sha256)
            || revision.current_line_facts()
                != (source.translated_lines_sha256, source.line_count)
        {
            return Err(PromoteError::StaleSource(
                "staged revision witness is incoherent".into(),
            ));
        }
        let handle = session
            .continuity_owner()
            .ok_or_else(|| PromoteError::Owner("continuity disabled".into()))?;
        let (owner_id, owner_key, owner_generation, owner_head, owner_epoch, world) = {
            let owner = handle.borrow();
            (
                Arc::clone(owner.owner_id()),
                owner.key().cloned(),
                owner.generation(),
                owner.head(),
                owner.request_epoch(),
                owner.current_world().cloned().ok_or_else(|| {
                    PromoteError::Owner("owner has no current verified world".into())
                })?,
            )
        };
        if !seal.same_owner(&owner_id) {
            return Err(PromoteError::WrongOwner);
        }
        if !seal.binds_branch(&staged.branch) {
            return Err(PromoteError::WrongBranchSeal);
        }
        if owner_key.as_ref() != Some(&staged.affinity.key) || seal.key() != &staged.affinity.key {
            return Err(PromoteError::WrongKey);
        }
        if owner_generation != staged.from_generation
            || seal.generation() != staged.from_generation
        {
            return Err(PromoteError::StaleGeneration);
        }
        if owner_head != staged.head_after
            || seal.head_before() != staged.head_before
            || seal.head_after() != staged.head_after
            || committed.continuity_head != Some(staged.head_after)
        {
            return Err(PromoteError::StaleHead);
        }
        if owner_epoch != staged.request_epoch || seal.request_epoch() != staged.request_epoch {
            return Err(PromoteError::StaleRequest);
        }
        if seal.source_sha256() != source.raw_sha256 || seal.main() != main {
            return Err(PromoteError::StaleSource(
                "seal source or main identity differs".into(),
            ));
        }
        if seal.world_digest() != world.world_digest() {
            return Err(PromoteError::StaleWorld(
                "seal world digest differs".into(),
            ));
        }
        main.verify_current(None)
            .map_err(|error| PromoteError::StaleSource(error.to_string()))?;
        world
            .validate_current(&main.canonical)
            .map_err(|error| PromoteError::StaleWorld(error.to_string()))?;
        let new_pool_id = Arc::new(());
        let mut new_entries = Vec::with_capacity(staged.entries.len());
        for (value, entry) in staged.entries.iter().enumerate() {
            new_entries.push(RetainedSnapshot {
                id: RetentionId {
                    pool: Arc::clone(&new_pool_id),
                    value: value as u64,
                },
                snapshot: Arc::clone(&entry.snapshot),
                prefix: entry.prefix.clone(),
            });
        }
        let new_next_id = new_entries.len() as u64;
        let new_affinity = RetentionAffinity {
            session: Arc::clone(&staged.affinity.session),
            run: staged.affinity.run.clone(),
            key: staged.affinity.key.clone(),
            job_name: staged.affinity.job_name.clone(),
            source: source.clone(),
            revision: revision.clone(),
        };
        handle
            .borrow_mut()
            .advance_generation(
                staged.from_generation,
                staged.to_generation,
                staged.head_after,
                staged.request_epoch,
            )
            .map_err(|error| match error {
                ContinuityError::GenerationOverflow => {
                    PromoteError::Overflow("checkpoint generation overflow".into())
                }
                other => PromoteError::Owner(other.to_string()),
            })?;
        self.pool_id = new_pool_id;
        self.next_id = new_next_id;
        self.generation = staged.to_generation;
        self.affinity = Some(new_affinity);
        self.entries = new_entries;
        self.staged = None;
        Ok(self.generation)
    }

    /// Retain one original continuity snapshot.  A duplicate capture returns
    /// its existing id and does not evict or renumber anything.  A full pool
    /// evicts the smallest (oldest) id before insertion.
    pub(crate) fn retain(
        &mut self,
        session: &Session,
        snapshot: Arc<SessionSnapshot>,
    ) -> Result<RetainOutcome, RetainError> {
        if !snapshot.same_session(session) {
            return Err(RetainError::DifferentSession);
        }
        let Some(lineage) = snapshot.lineage() else {
            return Err(RetainError::ContinuityRequired);
        };
        if !lineage.is_original() {
            return Err(RetainError::EditedDescendant);
        }
        if self.generation != 0 {
            return Err(RetainError::PromotedPool);
        }
        let run = lineage.run().clone();
        let Some(continuity) = snapshot.continuity.as_ref() else {
            return Err(RetainError::ContinuityRequired);
        };
        let (source, prefix) = match &snapshot.edit_baseline {
            EditSnapshotBaseline::Available { source, prefix } => (source, prefix),
            EditSnapshotBaseline::Unavailable(reason) => {
                return Err(RetainError::NotSelectable(reason.clone()));
            }
        };
        if snapshot.vm.job_name != continuity.key.job {
            return Err(RetainError::DifferentJob);
        }
        let source_affinity = SourceAffinity::from_baseline(source);
        // Preserve the accepted affinity/refusal categories before the additive
        // checked revision reconstruction.
        if let Some(affinity) = &self.affinity {
            if !Arc::ptr_eq(&affinity.session, snapshot.session_token()) {
                return Err(RetainError::DifferentSession);
            }
            if !affinity.run.same(&run) {
                return Err(RetainError::DifferentRun);
            }
            if affinity.job_name != snapshot.vm.job_name
                || affinity.key.job != continuity.key.job
            {
                return Err(RetainError::DifferentJob);
            }
            if affinity.key != continuity.key {
                return Err(RetainError::DifferentSource);
            }
            if affinity.source.origin != source_affinity.origin {
                return Err(RetainError::DifferentSourceOrigin);
            }
            if affinity.source.canonical != source_affinity.canonical
                || affinity.source.entry_path != source_affinity.entry_path
                || affinity.source.symlink != source_affinity.symlink
            {
                return Err(RetainError::DifferentSource);
            }
            if affinity.source.raw_len != source_affinity.raw_len
                || affinity.source.raw_sha256 != source_affinity.raw_sha256
                || affinity.source.translated_lines_sha256
                    != source_affinity.translated_lines_sha256
                || affinity.source.line_count != source_affinity.line_count
                || affinity.source.xord_sha256 != source_affinity.xord_sha256
                || affinity.source.open_seq != source_affinity.open_seq
            {
                return Err(RetainError::DifferentSourceVersion);
            }
        }
        let revision =
            revision_from_snapshot(&snapshot).map_err(RetainError::NotSelectable)?;
        let candidate = RetentionAffinity {
            session: Arc::clone(snapshot.session_token()),
            run,
            key: continuity.key.clone(),
            job_name: snapshot.vm.job_name.clone(),
            source: source_affinity,
            revision,
        };
        if let Some(affinity) = &self.affinity {
            if affinity.revision != candidate.revision {
                return Err(RetainError::DifferentSourceVersion);
            }
        }

        if let Some(existing) = self
            .entries
            .iter()
            .find(|entry| Arc::ptr_eq(&entry.snapshot.capture_id, &snapshot.capture_id))
        {
            return Ok(RetainOutcome::AlreadyRetained(existing.id.clone()));
        }

        let Some(next_id) = self.next_id.checked_add(1) else {
            return Err(RetainError::IdSpaceExhausted);
        };
        let id = RetentionId {
            pool: Arc::clone(&self.pool_id),
            value: self.next_id,
        };
        self.next_id = next_id;

        let evicted = if self.entries.len() >= self.capacity.get() {
            let position = self
                .entries
                .iter()
                .enumerate()
                .min_by_key(|(_, entry)| entry.id.value)
                .map(|(position, _)| position)
                .expect("non-empty full pool");
            Some(self.entries.remove(position).id)
        } else {
            None
        };

        if self.affinity.is_none() {
            self.affinity = Some(candidate);
        }
        let prefix = PrefixIndex {
            raw_prefix_len: prefix.raw_prefix_len,
            raw_prefix_sha256: prefix.raw_prefix_sha256,
            next_line: prefix.next_line,
            capture_request_epoch: continuity.capture_request_epoch,
        };
        self.entries.push(RetainedSnapshot {
            id: id.clone(),
            snapshot,
            prefix,
        });
        Ok(RetainOutcome::Retained { id, evicted })
    }

    /// Remove one entry by an id from this exact pool.  The returned snapshot
    /// is a strong lease; callers that already hold a selection lease are not
    /// affected by removal.
    pub(crate) fn remove(
        &mut self,
        id: &RetentionId,
    ) -> Result<Option<Arc<SessionSnapshot>>, RemoveError> {
        if !Arc::ptr_eq(&id.pool, &self.pool_id) {
            return Err(RemoveError::WrongPool);
        }
        let Some(position) = self
            .entries
            .iter()
            .position(|entry| entry.id.value == id.value)
        else {
            return Ok(None);
        };
        Ok(Some(self.entries.remove(position).snapshot))
    }

    /// Clear entries and unbind affinity.  The opaque pool identity and the
    /// monotonic id counter survive, so an old id cannot alias a later entry.
    pub(crate) fn clear(&mut self) {
        self.entries.clear();
        self.affinity = None;
        self.staged = None;
    }

    /// Read-only selection.  Every candidate that reaches admission calls the
    /// unchanged `admit_main_suffix_edit` once; at most one call per entry.
    pub(crate) fn select(
        &self,
        session: &Session,
        expected_run: &RunToken,
        edited: EditedInput<'_>,
    ) -> SelectionOutcome {
        self.select_with_page_mode(session, expected_run, edited, PageSelectionMode::Any, false)
    }

    /// Read-only selection restricted to retained checkpoints whose actual
    /// captured shipped page count is strictly before `target_page`.
    /// Filtering on actual captured pages happens before candidate ranking and
    /// admission, reusing the exact session, continuity, world, prefix and
    /// full edit-admission checks of [`SnapshotRetention::select`].
    pub(crate) fn select_before_page(
        &self,
        session: &Session,
        expected_run: &RunToken,
        edited: EditedInput<'_>,
        target_page: ShippedPageTarget,
    ) -> SelectionOutcome {
        self.select_with_page_mode(
            session,
            expected_run,
            edited,
            PageSelectionMode::StrictlyBefore(target_page),
            false,
        )
    }

    /// Opt-in read-only selection that considers a verified exact-target
    /// retained checkpoint ahead of checkpoints strictly before `target_page`.
    ///
    /// An at-target checkpoint is eligible only when its actual shipped page
    /// count equals `target_page` and its genuine boundary metadata matches
    /// `target_page` (never `EndPreamble`, never overshot or mislabeled).
    /// After-target captures are always excluded before ranking and admission.
    /// Every eligible candidate undergoes the exact unchanged session,
    /// continuity, world, prefix, request-epoch, and `admit_main_suffix_edit`
    /// checks; if an exact-target candidate is rejected, earlier checkpoints
    /// are tried in the existing fallback order.
    pub(crate) fn select_at_or_before_page(
        &self,
        session: &Session,
        expected_run: &RunToken,
        edited: EditedInput<'_>,
        target_page: ShippedPageTarget,
    ) -> SelectionOutcome {
        self.select_with_page_mode(
            session,
            expected_run,
            edited,
            PageSelectionMode::ExactOrBefore(target_page),
            false,
        )
    }

    /// Watch-scoped variant of [`SnapshotRetention::select_at_or_before_page`]
    /// that also permits admitting one unobserved regular local child edit when
    /// `main` is unchanged on disk.
    pub(crate) fn select_at_or_before_page_allowing_child_edit(
        &self,
        session: &Session,
        expected_run: &RunToken,
        edited: EditedInput<'_>,
        target_page: ShippedPageTarget,
    ) -> SelectionOutcome {
        self.select_with_page_mode(
            session,
            expected_run,
            edited,
            PageSelectionMode::ExactOrBefore(target_page),
            true,
        )
    }

    fn select_with_page_mode(
        &self,
        session: &Session,
        expected_run: &RunToken,
        edited: EditedInput<'_>,
        page_mode: PageSelectionMode,
        allow_child_edit: bool,
    ) -> SelectionOutcome {
        let Some(affinity) = &self.affinity else {
            return SelectionOutcome::NotSelected(SelectionFailure::new(
                SelectionFailureKind::EmptyPool,
            ));
        };
        if self.entries.is_empty() {
            return SelectionOutcome::NotSelected(SelectionFailure::new(
                SelectionFailureKind::EmptyPool,
            ));
        }
        if !affinity.run.same(expected_run) {
            return SelectionOutcome::NotSelected(SelectionFailure::new(
                SelectionFailureKind::WrongRun,
            ));
        }
        if !self.entries[0].snapshot.same_session(session) {
            return SelectionOutcome::NotSelected(SelectionFailure::new(
                SelectionFailureKind::NeedsNewSession {
                    detail: "snapshot pool belongs to another Session/cwd/format".into(),
                },
            ));
        }
        let Some(handle) = session.continuity_owner() else {
            return SelectionOutcome::NotSelected(SelectionFailure::new(
                SelectionFailureKind::Unsupported {
                    detail: "continuity is disabled for this Session".into(),
                },
            ));
        };
        let (owner_key, owner_generation, request_epoch, owner_unknown, owner_uninitialized) = {
            let owner = handle.borrow();
            (
                owner.key().cloned(),
                owner.generation(),
                owner.request_epoch(),
                match owner.state() {
                    PublicationOwnerState::Unknown(reason) => Some(reason.clone()),
                    _ => None,
                },
                matches!(owner.state(), PublicationOwnerState::Uninitialized),
            )
        };
        if owner_key.as_ref() != Some(&affinity.key) {
            return SelectionOutcome::NotSelected(SelectionFailure::new(
                SelectionFailureKind::NeedsNewSession {
                    detail: "owner document/job scope changed".into(),
                },
            ));
        }
        if owner_generation != self.generation {
            return SelectionOutcome::NotSelected(SelectionFailure::new(
                SelectionFailureKind::NeedsNewSession {
                    detail: "checkpoint generation is stale".into(),
                },
            ));
        }
        if let Some(reason) = owner_unknown {
            return SelectionOutcome::NotSelected(SelectionFailure::new(
                SelectionFailureKind::NeedsNewSession {
                    detail: format!("continuity owner is Unknown: {reason}"),
                },
            ));
        }
        if owner_uninitialized {
            return SelectionOutcome::NotSelected(SelectionFailure::new(
                SelectionFailureKind::NeedsNewSession {
                    detail: "continuity owner has no verified current world".into(),
                },
            ));
        }

        let screen = match (&affinity.source.origin, edited) {
            (MainSourceOrigin::Disk, EditedInput::Disk) => {
                match std::fs::read(&affinity.source.entry_path) {
                    Ok(bytes) => bytes,
                    Err(error) => {
                        return SelectionOutcome::NotSelected(SelectionFailure::new(
                            SelectionFailureKind::NeedsClean {
                                detail: format!(
                                    "current edited source unavailable at {}: {error}",
                                    affinity.source.entry_path.display()
                                ),
                            },
                        ));
                    }
                }
            }
            (MainSourceOrigin::SourceOverlay, EditedInput::Memory(bytes)) => bytes.to_vec(),
            (MainSourceOrigin::Disk, EditedInput::Memory(_)) => {
                return SelectionOutcome::NotSelected(SelectionFailure::new(
                    SelectionFailureKind::InputMismatch {
                        detail: "a disk source does not accept memory bytes".into(),
                    },
                ));
            }
            (MainSourceOrigin::SourceOverlay, EditedInput::Disk) => {
                return SelectionOutcome::NotSelected(SelectionFailure::new(
                    SelectionFailureKind::InputMismatch {
                        detail: "a memory source requires explicit edited bytes".into(),
                    },
                ));
            }
        };
        let disk_input = affinity.source.origin == MainSourceOrigin::Disk;
        let mut candidates = Vec::new();
        let mut order: Vec<(usize, bool)> = Vec::with_capacity(self.entries.len());
        let mut earliest_captured_pages: Option<i32> = None;
        for (index, entry) in self.entries.iter().enumerate() {
            let captured_pages = entry.snapshot.shipped_pages();
            earliest_captured_pages = Some(match earliest_captured_pages {
                Some(earliest) => earliest.min(captured_pages),
                None => captured_pages,
            });
            match page_mode {
                PageSelectionMode::Any => {
                    order.push((index, false));
                }
                PageSelectionMode::StrictlyBefore(target_page) => {
                    if captured_pages >= target_page.get() {
                        candidates.push(CandidateFailure {
                            id: entry.id.clone(),
                            rejection: CandidateRejection::CapturedAtOrAfterTargetPage {
                                captured_pages,
                                target_page: target_page.get(),
                            },
                        });
                        continue;
                    }
                    order.push((index, false));
                }
                PageSelectionMode::ExactOrBefore(target_page) => {
                    if captured_pages < target_page.get() {
                        order.push((index, false));
                    } else if entry.snapshot.is_exact_target_page(target_page) {
                        order.push((index, true));
                    } else if captured_pages == target_page.get() {
                        candidates.push(CandidateFailure {
                            id: entry.id.clone(),
                            rejection: CandidateRejection::InexactTargetBoundary {
                                boundary: entry.snapshot.boundary(),
                                captured_pages,
                                target_page: target_page.get(),
                            },
                        });
                    } else {
                        candidates.push(CandidateFailure {
                            id: entry.id.clone(),
                            rejection: CandidateRejection::CapturedAtOrAfterTargetPage {
                                captured_pages,
                                target_page: target_page.get(),
                            },
                        });
                    }
                }
            }
        }
        match page_mode {
            PageSelectionMode::Any => {}
            PageSelectionMode::StrictlyBefore(target_page) if order.is_empty() => {
                return SelectionOutcome::NotSelected(SelectionFailure::with_candidates(
                    SelectionFailureKind::NoCheckpointBeforePage {
                        target_page: target_page.get(),
                        earliest_captured_pages: earliest_captured_pages.unwrap_or(0),
                    },
                    candidates,
                ));
            }
            PageSelectionMode::ExactOrBefore(target_page) if order.is_empty() => {
                return SelectionOutcome::NotSelected(SelectionFailure::with_candidates(
                    SelectionFailureKind::NoCheckpointAtOrBeforePage {
                        target_page: target_page.get(),
                        earliest_captured_pages: earliest_captured_pages.unwrap_or(0),
                    },
                    candidates,
                ));
            }
            _ => {}
        }
        let earliest_prefix_len = order
            .iter()
            .map(|&(index, _)| self.entries[index].prefix.raw_prefix_len)
            .min()
            .unwrap_or(0);
        order.sort_by(|&(a, a_exact), &(b, b_exact)| {
            let left = &self.entries[a].prefix;
            let right = &self.entries[b].prefix;
            b_exact
                .cmp(&a_exact)
                .then_with(|| right.raw_prefix_len.cmp(&left.raw_prefix_len))
                .then_with(|| right.next_line.cmp(&left.next_line))
                .then_with(|| self.entries[b].id.value.cmp(&self.entries[a].id.value))
        });

        let mut prefix_compatible = 0usize;
        let mut latest_capture_epoch = 0u64;
        let mut admission_attempted = false;
        let mut recoveries: Vec<(Recovery, String)> = Vec::new();
        for (index, _is_exact) in order {
            let entry = &self.entries[index];
            let prefix_len = entry.prefix.raw_prefix_len;
            if screen.len() < prefix_len as usize {
                candidates.push(CandidateFailure {
                    id: entry.id.clone(),
                    rejection: CandidateRejection::PrefixLength {
                        prefix_len,
                        edited_len: screen.len(),
                    },
                });
                continue;
            }
            if crate::checkpoint::sha256(&screen[..prefix_len as usize])
                != entry.prefix.raw_prefix_sha256
            {
                candidates.push(CandidateFailure {
                    id: entry.id.clone(),
                    rejection: CandidateRejection::PrefixHash { prefix_len },
                });
                continue;
            }
            prefix_compatible += 1;
            if request_epoch <= entry.prefix.capture_request_epoch {
                latest_capture_epoch = latest_capture_epoch.max(entry.prefix.capture_request_epoch);
                candidates.push(CandidateFailure {
                    id: entry.id.clone(),
                    rejection: CandidateRejection::RequestNotAdvanced {
                        current_epoch: request_epoch,
                        capture_epoch: entry.prefix.capture_request_epoch,
                    },
                });
                continue;
            }
            let input = if disk_input {
                EditedInput::Disk
            } else {
                EditedInput::Memory(&screen)
            };
            admission_attempted = true;
            let admit_res = if allow_child_edit {
                entry
                    .snapshot
                    .admit_main_suffix_or_unobserved_child_edit(session, input)
            } else {
                entry.snapshot.admit_main_suffix_edit(session, input)
            };
            match admit_res {
                Ok(admission) => {
                    return SelectionOutcome::Selected(SelectedCheckpoint {
                        id: entry.id.clone(),
                        snapshot: Arc::clone(&entry.snapshot),
                        admission,
                    });
                }
                Err(error) => {
                    let recovery = classify_admission_error(&error);
                    recoveries.push((recovery, error.to_string()));
                    candidates.push(CandidateFailure {
                        id: entry.id.clone(),
                        rejection: CandidateRejection::Admission(error),
                    });
                }
            }
        }

        if !admission_attempted {
            if prefix_compatible == 0 {
                return SelectionOutcome::NotSelected(SelectionFailure::with_candidates(
                    SelectionFailureKind::NoPrefixCompatible {
                        earliest_prefix_len,
                        edited_len: screen.len(),
                    },
                    candidates,
                ));
            }
            return SelectionOutcome::NotSelected(SelectionFailure::with_candidates(
                SelectionFailureKind::RequestNotAdvanced {
                    current_epoch: request_epoch,
                    latest_capture_epoch,
                },
                candidates,
            ));
        }

        let kind = if let Some((_, detail)) = recoveries
            .iter()
            .find(|(recovery, _)| *recovery == Recovery::NeedsNewSession)
        {
            SelectionFailureKind::NeedsNewSession {
                detail: detail.clone(),
            }
        } else if let Some((_, detail)) = recoveries
            .iter()
            .find(|(recovery, _)| *recovery == Recovery::Unsupported)
        {
            SelectionFailureKind::Unsupported {
                detail: detail.clone(),
            }
        } else if let Some((_, detail)) = recoveries
            .iter()
            .find(|(recovery, _)| *recovery == Recovery::InputMismatch)
        {
            SelectionFailureKind::InputMismatch {
                detail: detail.clone(),
            }
        } else if let Some((_, detail)) = recoveries
            .iter()
            .find(|(recovery, _)| *recovery == Recovery::RequestMismatch)
        {
            SelectionFailureKind::RequestMismatch {
                detail: detail.clone(),
            }
        } else {
            SelectionFailureKind::NeedsClean {
                detail: "no retained checkpoint passed full admission; a fresh pass and fresh \
                         checkpoint are required (a fresh Session may be needed if the current \
                         owner world cannot be reinitialized)"
                    .into(),
            }
        };
        SelectionOutcome::NotSelected(SelectionFailure::with_candidates(kind, candidates))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PageSelectionMode {
    Any,
    StrictlyBefore(ShippedPageTarget),
    ExactOrBefore(ShippedPageTarget),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Recovery {
    NeedsClean,
    NeedsNewSession,
    Unsupported,
    RequestMismatch,
    InputMismatch,
}

fn classify_admission_error(error: &EditAdmissionError) -> Recovery {
    match error {
        EditAdmissionError::Unavailable(_) | EditAdmissionError::Unsupported(_) => {
            Recovery::Unsupported
        }
        EditAdmissionError::DifferentSession => Recovery::NeedsNewSession,
        EditAdmissionError::ResolverChanged(_) => Recovery::NeedsNewSession,
        EditAdmissionError::ReadsetChanged(EditMismatch { category, .. })
            if category.starts_with("Resolver") =>
        {
            Recovery::NeedsNewSession
        }
        EditAdmissionError::MemorySourceRequired | EditAdmissionError::DiskSourceRequired => {
            Recovery::InputMismatch
        }
        EditAdmissionError::Continuity(error) => match error {
            ContinuityError::Disabled => Recovery::Unsupported,
            ContinuityError::InvalidRequest(_) => Recovery::RequestMismatch,
            ContinuityError::Unknown(_)
            | ContinuityError::ScopeChanged { .. }
            | ContinuityError::RequestEpochOverflow
            | ContinuityError::HeadOverflow
            | ContinuityError::GenerationOverflow
            | ContinuityError::StaleGeneration { .. }
            | ContinuityError::StaleWorld(_)
            | ContinuityError::WorldUnavailable(_)
            | ContinuityError::ReceiptRefused(_) => Recovery::NeedsNewSession,
            ContinuityError::StaleSourceRequest { .. }
            | ContinuityError::StalePublicationHead { .. }
            | ContinuityError::SourceRequestMismatch(_) => Recovery::RequestMismatch,
            ContinuityError::MainSourceChanged(_) => Recovery::NeedsClean,
        },
        EditAdmissionError::SnapshotChanged(_)
        | EditAdmissionError::PrefixOrBufferedLineChanged
        | EditAdmissionError::BufferedLineChanged
        | EditAdmissionError::EndLineCharChanged
        | EditAdmissionError::NoUnreadSuffix
        | EditAdmissionError::MainSourceIdentityChanged(_)
        | EditAdmissionError::MainSourceChangedAfterCapture(_)
        | EditAdmissionError::MainSourceAliased(_)
        | EditAdmissionError::ReadsetChanged(_)
        | EditAdmissionError::LocalBaselineChanged(_) => Recovery::NeedsClean,
    }
}
