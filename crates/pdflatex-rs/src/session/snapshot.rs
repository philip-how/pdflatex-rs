//! Crate-private one-checkpoint in-memory snapshot of a session attempt.
//!
//! This is not a public API, a serialized capsule, a format representation or
//! an incremental editor.  It captures the live interpreter at one stable
//! top-of-`main_control` boundary (after fetch/reswitch, before dispatch) and
//! can produce independent continuations without replaying startup,
//! `\everyjob`, an input prefix or finalization.
//!
//! Supported profile: fixed clock, captured/closed terminal, closed stdin, a
//! session [`FileLayer`](super::io::FileLayer) that has not been committed.
//! Native handles, forwarded terminal bytes, live clocks, active loaded
//! checkpoint guards and unsupported actual state are refused before a
//! snapshot is installed; an omitted owner is never reset to a default.
//!
//! Ownership rules:
//! - `TokenList` (`Rc<[Token]>`), `FontFace`, `ParsedVf` and packet byte
//!   slices are immutable handles; cloning keeps source sharing.
//! - `Eqtb.cs` (`CsTable`) is frozen in-place on the paused attempt into an
//!   immutable compact `Arc<CsBase>` before cloning a `SessionSnapshot`; the
//!   attempt, sibling checkpoints from the same run, and instantiated branches
//!   share that base in O(1) while keeping branch-local internings, frozen
//!   font-slot allocations, and `set_name` overrides in private storage.
//!   Ordinary runs that never take a snapshot never freeze a shared base.
//! - Non-main `State.files[1..]` line banks are frozen in-place on the paused
//!   attempt into immutable `State.shared_file_lines` (`Arc<[Arc<[Vec<u8>]>]>`)
//!   before cloning a `SessionSnapshot`; the attempt, sibling checkpoints, and
//!   instantiated branches share those read-only lines in O(1) while keeping
//!   `FileData.next` cursors, `files[0]` (main source) lines, and newly opened
//!   files private. Ordinary runs never freeze shared file lines, and
//!   `FormatState::capture` materializes them back into `FileData.lines`.
//! - `CharInfoStore` is `Rc<RefCell<Vec<CharInfo>>>` and is mutable.  The
//!   clone keeps one fresh store per source identity, so source `char_base`
//!   aliases survive and branches cannot mutate each other.  `State.fonts` is
//!   the only reachable owner of a `CharInfoStore`; `PdfDocument` and the PDF
//!   font caches own only immutable `Rc<FontFace>` values (audited by type).
//! - The session resolver `Arc<Kpse>` is shared because its `Mutex` state is a
//!   lookup memo cache only, with no TeX-visible mutation or output.  The
//!   snapshot path never calls `clear_caches`.
//! - `Host.term` and native file handles are not captured; a session host with
//!   any of them present is refused.

use std::collections::HashMap;
use std::sync::Arc;

#[cfg(test)]
use crate::ids::TokenList;
use crate::{InputName, Vm};

use super::continuity::ContinuitySnapshot;
use super::edit::{
    self, check_revision_child, EditAdmissionError, EditSnapshotBaseline, EditedInput,
    MainSourceBaseline, MainSourceOrigin, SessionEditAdmission, SourceRevisionProvenance,
    SourceRevisionWitness,
};
use super::{AttemptError, AttemptPhase, AttemptStatus, CompileAttempt, Session};

/// A checked positive shipped-page target.  Zero and negative counts are
/// unrepresentable; [`ShippedPageTarget::new`] is the only constructor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ShippedPageTarget(std::num::NonZeroI32);

/// A page-target request refused before any attempt state is touched.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SnapshotTargetError {
    /// The requested shipped-page target must be positive.
    NonPositive(i32),
}

impl std::fmt::Display for SnapshotTargetError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SnapshotTargetError::NonPositive(pages) => {
                write!(f, "shipped-page target must be positive, got {pages}")
            }
        }
    }
}

impl std::error::Error for SnapshotTargetError {}

/// A progressive paused-owner continuation refused before any attempt state
/// is touched.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SnapshotContinueError {
    /// The owning attempt has not been paused at a supported boundary.
    NotPaused,
    /// The requested target must be strictly later than the actual pages
    /// already shipped.
    NotLater { requested: i32, actual: i32 },
}

impl std::fmt::Display for SnapshotContinueError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SnapshotContinueError::NotPaused => {
                write!(f, "attempt is not paused at a snapshot boundary")
            }
            SnapshotContinueError::NotLater { requested, actual } => write!(
                f,
                "continued shipped-page target {requested} must be later than actual pages {actual}"
            ),
        }
    }
}

impl std::error::Error for SnapshotContinueError {}

impl ShippedPageTarget {
    pub(crate) fn new(pages: i32) -> Result<ShippedPageTarget, SnapshotTargetError> {
        if pages <= 0 {
            return Err(SnapshotTargetError::NonPositive(pages));
        }
        match std::num::NonZeroI32::new(pages) {
            Some(target) => Ok(ShippedPageTarget(target)),
            None => Err(SnapshotTargetError::NonPositive(pages)),
        }
    }

    pub(crate) const fn get(self) -> i32 {
        self.0.get()
    }
}

/// The stable main-control boundaries this core supports.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SnapshotBoundary {
    /// Main source is the current input, no page has shipped, and the job's
    /// auxiliary has been read to EOF.  This is an end-of-preamble position
    /// for the supported LaTeX session profile.
    EndPreamble,
    /// The first loop top after one page has been counted as shipped.
    AfterFirstShipout,
    /// The first loop top at which at least the requested positive number of
    /// pages has been counted as shipped.  One output action can ship more
    /// than one page before this boundary, so [`AttemptStatus::pages`] may
    /// exceed the request; this is not an exact-page or inside-shipout pause.
    AfterShippedPages(ShippedPageTarget),
    /// A clean top-of-`main_control` boundary reached after returning from a
    /// child `\input` (or similar non-main input) back to `File(0)` with an
    /// unread main-source suffix strictly before `target_page`.  Never treated
    /// as an exact-target page boundary.
    MainInputReturn,
}

impl SnapshotBoundary {
    /// Build an explicitly requested positive shipped-page boundary.  A
    /// zero/negative request returns a typed refusal before an attempt runs.
    pub(crate) fn after_shipped_pages(pages: i32) -> Result<SnapshotBoundary, SnapshotTargetError> {
        ShippedPageTarget::new(pages).map(SnapshotBoundary::AfterShippedPages)
    }

    /// True only when this boundary metadata and actual shipped physical page
    /// count genuinely match an exact pause at `target_page`.
    ///
    /// `EndPreamble` is unrelated; `AfterFirstShipout` matches only when both
    /// `target_page` and `actual_shipped_pages` are `1`;
    /// `AfterShippedPages(bound)` matches only when `bound == target_page` and
    /// `actual_shipped_pages == target_page.get()` (rejecting overshot or
    /// mislabeled captures).
    pub(crate) fn matches_exact_shipped_page(
        self,
        actual_shipped_pages: i32,
        target_page: ShippedPageTarget,
    ) -> bool {
        if actual_shipped_pages != target_page.get() {
            return false;
        }
        match self {
            SnapshotBoundary::EndPreamble | SnapshotBoundary::MainInputReturn => false,
            SnapshotBoundary::AfterFirstShipout => target_page.get() == 1,
            SnapshotBoundary::AfterShippedPages(bound) => bound == target_page,
        }
    }
}

/// Opaque process-local identity for one successful original continuity run.
/// It is group identity only: it never grants publication permission, never
/// replaces the publication request epoch/head, and is never serialized.
#[derive(Clone, Debug)]
pub(crate) struct RunToken(Arc<()>);

impl RunToken {
    pub(crate) fn new() -> RunToken {
        RunToken(Arc::new(()))
    }

    pub(crate) fn same(&self, other: &RunToken) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl PartialEq for RunToken {
    fn eq(&self, other: &RunToken) -> bool {
        self.same(other)
    }
}

impl Eq for RunToken {}

/// Opaque process-local identity for one independently instantiated edited
/// branch.  It is not a publication ticket, is never serialized and is minted
/// only for a continuity branch.
#[derive(Clone, Debug)]
pub(crate) struct BranchToken(Arc<()>);

impl BranchToken {
    pub(crate) fn new() -> BranchToken {
        BranchToken(Arc::new(()))
    }

    pub(crate) fn same(&self, other: &BranchToken) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl PartialEq for BranchToken {
    fn eq(&self, other: &BranchToken) -> bool {
        self.same(other)
    }
}

impl Eq for BranchToken {}

/// Continuity-only lineage.  The ordinary/untracked path carries `None`, so it
/// allocates no run token.  An edited branch keeps the parent run token but is
/// explicitly a descendant and never a retention candidate.
#[derive(Clone, Debug)]
pub(crate) enum SnapshotLineage {
    Original { run: RunToken },
    EditedDescendant { run: RunToken },
    StagedReplacement { run: RunToken },
}

impl SnapshotLineage {
    pub(crate) fn run(&self) -> &RunToken {
        match self {
            SnapshotLineage::Original { run }
            | SnapshotLineage::EditedDescendant { run }
            | SnapshotLineage::StagedReplacement { run } => run,
        }
    }

    pub(crate) fn is_original(&self) -> bool {
        matches!(self, SnapshotLineage::Original { .. })
    }

    pub(crate) fn is_edited(&self) -> bool {
        matches!(self, SnapshotLineage::EditedDescendant { .. })
    }

    pub(crate) fn into_edited(self) -> SnapshotLineage {
        match self {
            SnapshotLineage::Original { run }
            | SnapshotLineage::EditedDescendant { run }
            | SnapshotLineage::StagedReplacement { run } => {
                SnapshotLineage::EditedDescendant { run }
            }
        }
    }
}

/// Plain-data binding for one staged replacement snapshot.  It is not a
/// publication ticket and carries no live owner handle.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct StagedBinding {
    pub(crate) branch_token: BranchToken,
    pub(crate) from_generation: u64,
    pub(crate) to_generation: u64,
    pub(crate) request_epoch: u64,
    pub(crate) head_before: u64,
    pub(crate) head_after: u64,
    pub(crate) source: MainSourceBaseline,
    pub(crate) provenance: SourceRevisionProvenance,
    /// Checked witness of the selected parent revision, carried so a later
    /// admission can rebuild this revision's provenance without trusting a
    /// caller hash or the current disk bytes.
    pub(crate) parent_revision: SourceRevisionWitness,
    pub(crate) current_inode: Option<(u64, u64)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum SnapshotError {
    /// The owning attempt has not been paused at a supported boundary.
    NotPaused,
    /// The attempt/source/host is outside the fixed private profile.
    Unsupported(String),
    /// Restoring into a different `Session` identity/baseline is forbidden.
    DifferentSession,
    /// An edit admission token was produced by a different snapshot.
    AdmissionFromDifferentSnapshot,
}

impl std::fmt::Display for SnapshotError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SnapshotError::NotPaused => write!(f, "attempt is not paused at a snapshot boundary"),
            SnapshotError::Unsupported(reason) => write!(f, "snapshot unsupported: {reason}"),
            SnapshotError::DifferentSession => {
                write!(
                    f,
                    "snapshot belongs to a different session identity/baseline"
                )
            }
            SnapshotError::AdmissionFromDifferentSnapshot => {
                write!(f, "admission token belongs to a different snapshot")
            }
        }
    }
}

struct SnapshotIdentity {
    /// Process-local `Session` identity.  The handle is compared by pointer,
    /// never serialized and never derived from a path or format name.
    session: Arc<()>,
    cwd: std::path::PathBuf,
    format_sha256: [u8; 32],
}

/// An immutable checkpoint that can instantiate independent paused attempts.
pub(crate) struct SessionSnapshot {
    identity: SnapshotIdentity,
    boundary: SnapshotBoundary,
    /// Exact command-line source argument retained for diagnostics; resume
    /// never re-runs startup from it.
    source_arg: String,
    /// Process-local token binding edit admissions to this exact snapshot.
    pub(crate) capture_id: Arc<()>,
    pub(crate) edit_baseline: EditSnapshotBaseline,
    /// Immutable read-only readset evidence captured once for this snapshot
    /// and shared across admissions and derived attempts via `Arc`.
    pub(crate) captured_readset: Option<Arc<edit::CapturedReadset>>,
    pub(crate) vm: Vm,
    /// Continuity-only original-run lineage.  `None` on the ordinary path.
    pub(crate) lineage: Option<SnapshotLineage>,
    /// Plain-data continuity binding captured with this checkpoint.  The
    /// owner handle itself is deliberately absent.
    pub(crate) continuity: Option<ContinuitySnapshot>,
    /// Present only for a staged replacement snapshot; never for an original or
    /// ordinary snapshot.
    pub(crate) staged: Option<StagedBinding>,
}

/// Result of running toward a requested boundary.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RunUntil {
    Paused(AttemptStatus),
    /// The job ended before the requested boundary; the attempt is finished
    /// (not paused) and must be discarded or committed by the normal rules.
    Finished(AttemptStatus),
}

impl CompileAttempt {
    /// Run until `boundary` and stop there without `final_cleanup`, file close
    /// or publication.  The fetched control token remains in the interpreter
    /// state for [`CompileAttempt::try_continue`] to dispatch exactly once.
    pub(crate) fn try_run_until(
        &mut self,
        boundary: SnapshotBoundary,
    ) -> Result<RunUntil, AttemptError> {
        match self.phase {
            AttemptPhase::Prepared => {}
            AttemptPhase::Running => return Err(AttemptError::AlreadyRunning),
            _ => return Err(AttemptError::AlreadyFinished),
        }
        self.phase = AttemptPhase::Running;
        let start = std::time::Instant::now();
        if !self.vm.start_job(&self.source_arg) {
            self.run_time = Some(start.elapsed());
            self.finish_phase();
            return Ok(RunUntil::Finished(self.status));
        }
        if self.vm.fatal {
            self.vm.finish_after_control();
            self.run_time = Some(start.elapsed());
            self.finish_phase();
            return Ok(RunUntil::Finished(self.status));
        }
        let paused = self
            .vm
            .main_control_until(|vm| boundary_reached(vm, boundary));
        self.run_time = Some(start.elapsed());
        if paused {
            self.status = AttemptStatus {
                exit_failure: self.vm.exit_failure(),
                pages: self.vm.total_pages,
            };
            self.phase = AttemptPhase::Paused;
            self.paused_at = Some(boundary);
            return Ok(RunUntil::Paused(self.status));
        }
        self.vm.finish_after_control();
        self.finish_phase();
        Ok(RunUntil::Finished(self.status))
    }

    /// Continue a paused attempt until the next safe top-of-`main_control`
    /// boundary at which the actual shipped-page count is at least `target`.
    /// The target is absolute and must be strictly later than the current
    /// actual count; an invalid request is refused before phase/VM/host/output
    /// mutation and leaves the paused owner usable.
    ///
    /// The pending control token is dispatched exactly once with the existing
    /// tracing/reswitch handling.  No `start_job`, `\everyjob` insertion,
    /// source-prefix replay or normal banner runs, and job end before the
    /// target takes the ordinary `Finished`/final-cleanup/file-close path.
    /// `run_time` follows the existing continuation semantics: it records this
    /// most recent segment only.
    pub(crate) fn try_continue_until(
        &mut self,
        target: ShippedPageTarget,
    ) -> Result<RunUntil, SnapshotContinueError> {
        if self.phase != AttemptPhase::Paused {
            return Err(SnapshotContinueError::NotPaused);
        }
        let actual = self.vm.total_pages;
        if target.get() <= actual {
            return Err(SnapshotContinueError::NotLater {
                requested: target.get(),
                actual,
            });
        }
        self.phase = AttemptPhase::Running;
        let start = std::time::Instant::now();
        let paused = self
            .vm
            .main_control_continue_until(|vm| vm.total_pages >= target.get());
        self.run_time = Some(start.elapsed());
        if paused {
            self.status = AttemptStatus {
                exit_failure: self.vm.exit_failure(),
                pages: self.vm.total_pages,
            };
            self.phase = AttemptPhase::Paused;
            self.paused_at = Some(SnapshotBoundary::AfterShippedPages(target));
            return Ok(RunUntil::Paused(self.status));
        }
        self.vm.finish_after_control();
        self.paused_at = None;
        self.finish_phase();
        Ok(RunUntil::Finished(self.status))
    }

    /// True when this paused attempt is at a clean `File(0)` main-source
    /// boundary with no open child input files and a non-empty unread main
    /// suffix, matching `edit::capture_prefix`'s preconditions.
    pub(crate) fn is_paused_at_clean_main_boundary(&self) -> bool {
        self.phase == AttemptPhase::Paused
            && !self.vm.done
            && !self.vm.fatal
            && !self.vm.pdf_aborted
            && is_clean_main_file_boundary(&self.vm)
    }

    /// True when this paused attempt is NOT currently at a clean `File(0)`
    /// boundary (for example, paused inside a child `\input` or `.bbl`), yet
    /// `File(0)` still has unread lines remaining so continuing may reach a
    /// clean `MainInputReturn` before `target_page`.
    pub(crate) fn can_seek_clean_main_boundary(&self) -> bool {
        if self.phase != AttemptPhase::Paused
            || self.vm.done
            || self.vm.fatal
            || self.vm.pdf_aborted
            || is_clean_main_file_boundary(&self.vm)
        {
            return false;
        }
        self.vm
            .files
            .first()
            .is_some_and(|file| file.next > 0 && file.next < self.vm.state.file_lines(0).len())
    }

    /// Continue a paused attempt until either a clean `File(0)` boundary with
    /// unread main suffix is reached strictly before `stop_page`, or at least
    /// `stop_page` pages have shipped (whichever occurs first).
    pub(crate) fn try_continue_until_clean_main_or_page(
        &mut self,
        stop_page: ShippedPageTarget,
    ) -> Result<RunUntil, SnapshotContinueError> {
        if self.phase != AttemptPhase::Paused {
            return Err(SnapshotContinueError::NotPaused);
        }
        let actual = self.vm.total_pages;
        if stop_page.get() <= actual {
            return Err(SnapshotContinueError::NotLater {
                requested: stop_page.get(),
                actual,
            });
        }
        self.phase = AttemptPhase::Running;
        let start = std::time::Instant::now();
        let paused = self.vm.main_control_continue_until(|vm| {
            vm.total_pages >= stop_page.get() || is_clean_main_file_boundary(vm)
        });
        self.run_time = Some(start.elapsed());
        if paused {
            self.status = AttemptStatus {
                exit_failure: self.vm.exit_failure(),
                pages: self.vm.total_pages,
            };
            self.phase = AttemptPhase::Paused;
            self.paused_at = if self.vm.total_pages >= stop_page.get() {
                Some(SnapshotBoundary::AfterShippedPages(stop_page))
            } else {
                Some(SnapshotBoundary::MainInputReturn)
            };
            return Ok(RunUntil::Paused(self.status));
        }
        self.vm.finish_after_control();
        self.paused_at = None;
        self.finish_phase();
        Ok(RunUntil::Finished(self.status))
    }

    /// Continue a paused attempt to normal completion.  Final cleanup and
    /// file close run exactly once here, never at pause or snapshot creation.
    pub(crate) fn try_continue(&mut self) -> Result<AttemptStatus, AttemptError> {
        if self.phase != AttemptPhase::Paused {
            return Err(AttemptError::NotPaused);
        }
        self.phase = AttemptPhase::Running;
        let start = std::time::Instant::now();
        self.vm.main_control_continue();
        self.vm.finish_after_control();
        self.run_time = Some(start.elapsed());
        self.paused_at = None;
        self.finish_phase();
        Ok(self.status)
    }

    /// Freeze the live attempt's immutable prefix (`eqtb.cs`, non-main
    /// `files[1..]`, and `ObservationLedger`) into shared `Arc` storage before
    /// cloning a snapshot.  Sibling checkpoints captured from the same attempt
    /// and all instantiated branches share these read-only banks in O(1) while
    /// subsequent mutations on the attempt or any branch stay strictly private.
    fn freeze_shared_prefix(&mut self) {
        self.vm.state.eqtb.cs.freeze_shared();
        self.vm.state.freeze_shared_files();
        self.vm.host.freeze_observation_ledger_shared();
    }

    /// Capture the paused interpreter.  The clone is staged locally; any
    /// refusal leaves the owning attempt paused and fully usable.
    pub(crate) fn snapshot(&mut self) -> Result<SessionSnapshot, SnapshotError> {
        if self.phase != AttemptPhase::Paused {
            return Err(SnapshotError::NotPaused);
        }
        if self.vm.loaded_checkpoint_tracking != crate::LoadedCheckpointTracking::Disabled {
            return Err(SnapshotError::Unsupported(
                "active loaded-checkpoint tracking guards are not snapshotable".into(),
            ));
        }
        if self.vm.done || self.vm.fatal || self.vm.pdf_aborted {
            return Err(SnapshotError::Unsupported(
                "attempt is not a live paused state".into(),
            ));
        }
        let boundary = self.paused_at.ok_or(SnapshotError::NotPaused)?;
        self.vm
            .host
            .validate_snapshot_host()
            .map_err(SnapshotError::Unsupported)?;
        if let Some(ticket) = &self.continuity {
            let owner = ticket.handle().borrow();
            owner
                .check_publication(ticket)
                .map_err(|error| SnapshotError::Unsupported(error.to_string()))?;
            if owner.current_world().is_none() {
                return Err(SnapshotError::Unsupported(
                    "continuity owner has no verified current world".into(),
                ));
            }
        }
        // Freeze the attempt's immutable prefix before cloning so sibling
        // checkpoints from this run (EndPreamble, p1, p2, ...) and every
        // instantiated branch share read-only CS names, non-main source lines,
        // and observation-ledger chunks in O(1).  The local directory baseline
        // is still captured strictly on the clone below so the paused original
        // stays untouched and later checkpoints observe their own capture time.
        self.freeze_shared_prefix();
        let mut vm = deep_clone_vm(&self.vm).map_err(SnapshotError::Unsupported)?;
        // The bounded local baseline is captured once, on the snapshot clone,
        // so the paused original stays untouched.  Disabled sessions no-op.
        vm.host.capture_local_baseline_if_observed();
        let edit_baseline = edit::capture_edit_baseline(&vm);
        let continuity = match &self.continuity {
            Some(ticket) => {
                let source = match &edit_baseline {
                    EditSnapshotBaseline::Available { source, .. } => source,
                    EditSnapshotBaseline::Unavailable(reason) => {
                        return Err(SnapshotError::Unsupported(format!(
                            "continuity snapshot requires a main edit baseline: {reason:?}"
                        )));
                    }
                };
                super::continuity::verify_source_request(
                    ticket.key(),
                    ticket.requested_source(),
                    source,
                    &vm.job_name,
                    source.raw_sha256,
                )
                .map_err(|error| SnapshotError::Unsupported(error.to_string()))?;
                let current_inode = if source.origin == MainSourceOrigin::Disk {
                    use std::os::unix::fs::MetadataExt;
                    std::fs::metadata(&source.canonical)
                        .ok()
                        .filter(|meta| meta.is_file())
                        .map(|meta| (meta.dev(), meta.ino()))
                } else {
                    None
                };
                let main = super::continuity::MainSourceIdentity::from_baseline(
                    source,
                    current_inode,
                    &vm.job_name,
                );
                let owner = ticket.handle().borrow();
                owner
                    .check_publication(ticket)
                    .map_err(|error| SnapshotError::Unsupported(error.to_string()))?;
                let world = owner.current_world().ok_or_else(|| {
                    SnapshotError::Unsupported(
                        "continuity owner has no verified current world".into(),
                    )
                })?;
                world
                    .validate_current(&main.canonical)
                    .map_err(|error| SnapshotError::Unsupported(error.to_string()))?;
                Some(super::continuity::ContinuitySnapshot {
                    key: ticket.key().clone(),
                    capture_request_epoch: owner.request_epoch(),
                    capture_head: owner.head(),
                    capture_generation: owner.generation(),
                    world_digest: world.world_digest(),
                    main,
                })
            }
            None => None,
        };
        let captured_readset = edit::capture_readset_evidence(&vm);
        Ok(SessionSnapshot {
            identity: SnapshotIdentity {
                session: Arc::clone(&self.session_identity()),
                cwd: self.session_cwd(),
                format_sha256: self.session_format_sha256(),
            },
            boundary,
            source_arg: self.source_arg.clone(),
            capture_id: Arc::new(()),
            edit_baseline,
            captured_readset,
            vm,
            lineage: self.lineage.clone(),
            continuity,
            staged: None,
        })
    }

    /// Capture one immutable staged replacement from a paused edited branch.
    /// All source/guard/world/owner checks happen before cloning; failure
    /// leaves the branch untouched.
    pub(crate) fn snapshot_staged_replacement(&mut self) -> Result<SessionSnapshot, SnapshotError> {
        if self.phase != AttemptPhase::Paused {
            return Err(SnapshotError::NotPaused);
        }
        if self.vm.loaded_checkpoint_tracking != crate::LoadedCheckpointTracking::Disabled {
            return Err(SnapshotError::Unsupported(
                "active loaded-checkpoint tracking guards are not snapshotable".into(),
            ));
        }
        if self.vm.done || self.vm.fatal || self.vm.pdf_aborted {
            return Err(SnapshotError::Unsupported(
                "attempt is not a live paused state".into(),
            ));
        }
        let boundary = self.paused_at.ok_or(SnapshotError::NotPaused)?;
        let branch_token = self
            .branch_token
            .as_ref()
            .ok_or_else(|| {
                SnapshotError::Unsupported("staged capture needs an edited branch".into())
            })?
            .clone();
        let lineage = self.lineage.as_ref().ok_or_else(|| {
            SnapshotError::Unsupported("staged capture needs continuity lineage".into())
        })?;
        if !lineage.is_edited() {
            return Err(SnapshotError::Unsupported(
                "staged capture needs an edited continuity branch".into(),
            ));
        }
        let run = lineage.run().clone();
        let ticket = self.continuity.as_ref().ok_or_else(|| {
            SnapshotError::Unsupported("staged capture needs a continuity ticket".into())
        })?;
        let (key, request_epoch, generation, head, world) = {
            let owner = ticket.handle().borrow();
            owner
                .check_publication(ticket)
                .map_err(|error| SnapshotError::Unsupported(error.to_string()))?;
            let world = owner.current_world().cloned().ok_or_else(|| {
                SnapshotError::Unsupported("continuity owner has no verified current world".into())
            })?;
            (
                ticket.key().clone(),
                ticket.request_epoch(),
                owner.generation(),
                owner.head(),
                world,
            )
        };
        let parent_revision = self.parent_revision.as_ref().ok_or_else(|| {
            SnapshotError::Unsupported(
                "staged capture needs a checked parent revision witness".into(),
            )
        })?;
        parent_revision.validate().map_err(|error| {
            SnapshotError::Unsupported(format!("invalid parent revision witness: {error:?}"))
        })?;
        if parent_revision.generation != generation
            || ticket.generation() != generation
            || generation.checked_add(1).is_none()
        {
            return Err(SnapshotError::Unsupported(
                "branch parent revision generation does not match the live checkpoint".into(),
            ));
        }
        let to_generation = generation
            .checked_add(1)
            .ok_or_else(|| SnapshotError::Unsupported("checkpoint generation overflow".into()))?;
        let head_after = head
            .checked_add(1)
            .ok_or_else(|| SnapshotError::Unsupported("publication head overflow".into()))?;
        self.vm
            .host
            .validate_snapshot_host()
            .map_err(SnapshotError::Unsupported)?;
        let derived =
            edit::capture_derived_edit_baseline_with_parent(&self.vm, ticket, parent_revision)
                .map_err(|reason| SnapshotError::Unsupported(format!("derived source: {reason:?}")))?;
        check_revision_child(
            &derived.provenance,
            parent_revision,
            request_epoch,
            (
                derived.source.raw_len,
                derived.source.raw_sha256,
                derived.source.translated_lines_sha256,
                derived.source.line_count,
            ),
        )
        .map_err(|error| {
            SnapshotError::Unsupported(format!("derived revision is not a checked child: {error:?}"))
        })?;
        SourceRevisionWitness {
            generation: to_generation,
            provenance: derived.provenance.clone(),
        }
        .validate()
        .map_err(|error| {
            SnapshotError::Unsupported(format!("invalid derived revision witness: {error:?}"))
        })?;
        let main = super::continuity::MainSourceIdentity::from_admitted(
            &derived.source,
            derived.source.raw_len,
            derived.source.raw_sha256,
            derived.current_inode,
            &self.vm.job_name,
        );
        super::continuity::verify_source_request(
            &key,
            ticket.requested_source(),
            &derived.source,
            &self.vm.job_name,
            derived.source.raw_sha256,
        )
        .map_err(|error| SnapshotError::Unsupported(error.to_string()))?;
        world
            .validate_current(&main.canonical)
            .map_err(|error| SnapshotError::Unsupported(error.to_string()))?;
        let staged = StagedBinding {
            branch_token,
            from_generation: generation,
            to_generation,
            request_epoch,
            head_before: head,
            head_after,
            source: derived.source.clone(),
            provenance: derived.provenance,
            parent_revision: parent_revision.clone(),
            current_inode: derived.current_inode,
        };
        let continuity = super::continuity::ContinuitySnapshot {
            key,
            capture_request_epoch: request_epoch,
            capture_head: head,
            capture_generation: to_generation,
            world_digest: world.world_digest(),
            main,
        };
        self.freeze_shared_prefix();
        let vm = deep_clone_vm(&self.vm).map_err(SnapshotError::Unsupported)?;
        let captured_readset = edit::capture_readset_evidence(&vm);
        Ok(SessionSnapshot {
            identity: SnapshotIdentity {
                session: Arc::clone(&self.session_identity()),
                cwd: self.session_cwd(),
                format_sha256: self.session_format_sha256(),
            },
            boundary,
            source_arg: self.source_arg.clone(),
            capture_id: Arc::new(()),
            edit_baseline: EditSnapshotBaseline::Available {
                source: derived.source,
                prefix: derived.prefix,
            },
            captured_readset,
            vm,
            lineage: Some(SnapshotLineage::StagedReplacement { run }),
            continuity: Some(continuity),
            staged: Some(staged),
        })
    }

    fn session_identity(&self) -> Arc<()> {
        // The attempt's session handle is carried in the host's resolver
        // identity?  No: keep the handle on the attempt below.
        Arc::clone(&self.session_identity)
    }

    fn session_cwd(&self) -> std::path::PathBuf {
        self.session_cwd.clone()
    }

    fn session_format_sha256(&self) -> [u8; 32] {
        self.session_format_sha256
    }
}

impl SessionSnapshot {
    pub(crate) fn boundary(&self) -> SnapshotBoundary {
        self.boundary
    }

    /// Actual shipped physical page count captured in this immutable snapshot.
    pub(crate) fn shipped_pages(&self) -> i32 {
        self.vm.total_pages
    }

    /// True only when this snapshot's actual shipped page count and genuine
    /// boundary metadata exactly match `target_page`.
    pub(crate) fn is_exact_target_page(&self, target_page: ShippedPageTarget) -> bool {
        self.boundary
            .matches_exact_shipped_page(self.shipped_pages(), target_page)
    }

    pub(crate) fn lineage(&self) -> Option<&SnapshotLineage> {
        self.lineage.as_ref()
    }

    pub(crate) fn run_token(&self) -> Option<&RunToken> {
        self.lineage.as_ref().map(SnapshotLineage::run)
    }

    pub(crate) fn session_token(&self) -> &Arc<()> {
        &self.identity.session
    }

    #[cfg(test)]
    pub(crate) fn force_edited_descendant_for_test(mut self) -> SessionSnapshot {
        self.lineage = self.lineage.map(SnapshotLineage::into_edited);
        self
    }

    /// Instantiate an independent paused attempt from this immutable
    /// snapshot.  The same session identity and immutable launch baseline are
    /// required; startup, `\everyjob` and source prefixes are not replayed.
    pub(crate) fn instantiate(&self, session: &Session) -> Result<CompileAttempt, SnapshotError> {
        if !Arc::ptr_eq(&self.identity.session, &session.identity) {
            return Err(SnapshotError::DifferentSession);
        }
        if self.continuity.is_some() {
            return Err(SnapshotError::Unsupported(
                "continuity P1 does not enable unedited snapshot instantiation".into(),
            ));
        }
        if self.identity.cwd != session.env.cwd
            || self.identity.format_sha256 != session.format.sha256
        {
            return Err(SnapshotError::DifferentSession);
        }
        let vm = deep_clone_vm(&self.vm).map_err(SnapshotError::Unsupported)?;
        let status = AttemptStatus {
            exit_failure: vm.exit_failure(),
            pages: vm.total_pages,
        };
        Ok(CompileAttempt {
            vm,
            source_arg: self.source_arg.clone(),
            prepared: std::time::Instant::now(),
            setup: std::time::Duration::ZERO,
            run_time: None,
            status,
            phase: AttemptPhase::Paused,
            paused_at: Some(self.boundary),
            session_identity: Arc::clone(&self.identity.session),
            session_cwd: self.identity.cwd.clone(),
            session_format_sha256: self.identity.format_sha256,
            lineage: self.lineage.clone(),
            continuity: None,
            branch_token: None,
            parent_revision: None,
            #[cfg(test)]
            continuity_fail_after: None,
            #[cfg(test)]
            continuity_inject_entry_after_publish: None,
        })
    }

    pub(crate) fn same_session(&self, session: &Session) -> bool {
        Arc::ptr_eq(&self.identity.session, &session.identity)
            && self.identity.cwd == session.env.cwd
            && self.identity.format_sha256 == session.format.sha256
    }

    /// Pure, read-only admission of one main-source unread-suffix edit.
    /// Failure leaves the snapshot, paused owner and durable outputs
    /// byte-identical.
    pub(crate) fn admit_main_suffix_edit(
        &self,
        session: &Session,
        edited: EditedInput<'_>,
    ) -> Result<SessionEditAdmission, EditAdmissionError> {
        edit::admit(self, session, edited)
    }

    /// Watch-scoped read-only admission of either one main-source unread-suffix
    /// edit or one unobserved regular local child edit when `main` is unchanged.
    pub(crate) fn admit_main_suffix_or_unobserved_child_edit(
        &self,
        session: &Session,
        edited: EditedInput<'_>,
    ) -> Result<SessionEditAdmission, EditAdmissionError> {
        edit::admit_or_unobserved_child(self, session, edited)
    }

    /// Derive an independent paused branch from a previously admitted edit.
    /// Only the main source suffix and a memory source overlay are rewritten.
    pub(crate) fn instantiate_edited(
        &self,
        mut admission: SessionEditAdmission,
    ) -> Result<CompileAttempt, SnapshotError> {
        if !Arc::ptr_eq(&self.capture_id, &admission.snapshot_id) {
            return Err(SnapshotError::AdmissionFromDifferentSnapshot);
        }
        if let Some(continuity) = &admission.continuity {
            let ticket = &continuity.ticket;
            if ticket.generation() != ticket.handle().borrow().generation() {
                return Err(SnapshotError::Unsupported(
                    "stale checkpoint generation".into(),
                ));
            }
        }
        let parent_revision = match &admission.continuity {
            Some(_) => Some(admission.parent_revision.clone().ok_or_else(|| {
                SnapshotError::Unsupported(
                    "continuity branch has no checked parent revision witness".into(),
                )
            })?),
            None => None,
        };
        let vm = deep_clone_vm(&self.vm).map_err(SnapshotError::Unsupported)?;
        let mut vm = edit::derive(self, &mut admission, vm)
            .map_err(|error| SnapshotError::Unsupported(error.to_string()))?;
        let branch_token = admission.continuity.as_ref().map(|_| BranchToken::new());
        if let Some(continuity) = &admission.continuity {
            let layer = vm
                .host
                .attempt_layer_mut()
                .ok_or_else(|| SnapshotError::Unsupported("attempt layer missing".into()))?;
            layer
                .rebind_output_preconditions(&continuity.expected_world, &continuity.main)
                .map_err(SnapshotError::Unsupported)?;
        }
        let continuity = admission.continuity.map(|continuity| continuity.ticket);
        let status = AttemptStatus {
            exit_failure: vm.exit_failure(),
            pages: vm.total_pages,
        };
        Ok(CompileAttempt {
            vm,
            source_arg: self.source_arg.clone(),
            prepared: std::time::Instant::now(),
            setup: std::time::Duration::ZERO,
            run_time: None,
            status,
            phase: AttemptPhase::Paused,
            paused_at: Some(self.boundary),
            session_identity: Arc::clone(&self.identity.session),
            session_cwd: self.identity.cwd.clone(),
            session_format_sha256: self.identity.format_sha256,
            lineage: self.lineage.clone().map(SnapshotLineage::into_edited),
            continuity,
            branch_token,
            parent_revision,
            #[cfg(test)]
            continuity_fail_after: None,
            #[cfg(test)]
            continuity_inject_entry_after_publish: None,
        })
    }

    /// Read-only view of the captured interpreter for crate tests.
    #[cfg(test)]
    pub(crate) fn captured_vm(&self) -> &Vm {
        &self.vm
    }

    /// Flatten the shared control-sequence base back into private storage so
    /// paired release benchmarks can compare the unshared baseline against
    /// shared snapshot instantiation on the exact same captured state.
    #[cfg(test)]
    pub(crate) fn unshare_cs_table_for_test(&mut self) {
        self.vm.state.eqtb.cs.unshare_for_test();
    }

    #[cfg(test)]
    pub(crate) fn unshare_file_lines_for_test(&mut self) {
        self.vm.state.materialize_shared_files();
    }

    /// Flatten shared observation-ledger storage and drop pre-captured readset
    /// evidence so paired release benchmarks can compare the pre-change
    /// unshared capture/admission path against the shared path on the exact
    /// same captured state.
    #[cfg(test)]
    pub(crate) fn unshare_readset_capture_for_test(&mut self) {
        self.vm.host.unshare_observation_ledger_for_test();
        self.captured_readset = None;
    }

    #[cfg(test)]
    pub(crate) fn observation_ledger(&self) -> Option<&super::ObservationLedger> {
        self.vm.host.observation_ledger()
    }

    /// Cheap diagnostic digest of the mutable graph.  This is a test aid, not
    /// a serialization or a completeness proof; semantic independence is
    /// checked by continuing a later branch and comparing full outputs.
    #[cfg(test)]
    pub(crate) fn fingerprint(&self) -> String {
        fingerprint(&self.vm)
    }
}

#[inline]
pub(super) fn matches_aux_display(display: &str, job_name: &str) -> bool {
    if job_name.is_empty() {
        return false;
    }
    let Some(stem) = display.strip_suffix(".aux") else {
        return false;
    };
    let Some(prefix) = stem.strip_suffix(job_name) else {
        return false;
    };
    prefix.is_empty() || prefix.ends_with('/')
}

fn is_clean_main_file_boundary(vm: &Vm) -> bool {
    let elc = vm.eqtb.int_par(crate::eqtb::END_LINE_CHAR_CODE);
    if !(0..=255).contains(&elc) {
        return false;
    }
    let Some(file) = vm.files.first() else {
        return false;
    };
    let main_lines = vm.state.file_lines(0);
    let next_line = file.next;
    if next_line == 0 || next_line >= main_lines.len() {
        return false;
    }
    if vm
        .input_stack
        .iter()
        .any(|level| matches!(level.name, InputName::File(fid) if fid != 0))
    {
        return false;
    }
    let line_len = main_lines[next_line - 1].len();
    let mut found: Option<&crate::InputState> = None;
    for level in vm.input_stack.iter().rev() {
        if matches!(level.name, InputName::File(0))
            && level.state != crate::LexState::TokenList
            && level.line as usize == next_line
            && level.start + line_len == level.limit
        {
            if found.is_some() {
                return false;
            }
            found = Some(level);
        }
    }
    let Some(level) = found else {
        return false;
    };
    vm.first == level.limit + 1
        && level.loc >= level.start
        && level.loc <= level.limit + 1
        && level.limit < vm.buffer.len()
        && vm.buffer[level.limit] == elc as u8
}

/// True at LaTeX2e's final `\ignorespaces` token at the very end of `\document`
/// (after `.aux` input, `begindocument`, `\@preamblecmds`, and
/// `begindocument/end` have all finished, with only exhausted token-list frames
/// above `InputName::File(0)`).  Pausing here keeps body lines immediately
/// following `\begin{document}` (e.g. `\title`, `\maketitle`,
/// `\begin{abstract}`, `\includepdf`) unread in the main-source suffix instead
/// of letting `\ignorespaces` expand them before `EndPreamble` triggers.
fn is_end_of_document_ignorespaces(vm: &Vm) -> bool {
    if vm.cur_cmd != crate::cmd::IGNORE_SPACES
        || vm.after_token.is_some()
        || !is_clean_main_file_boundary(vm)
    {
        return false;
    }
    let Some(main_idx) = vm.input_stack.iter().rposition(|level| {
        matches!(level.name, InputName::File(0)) && level.state != crate::LexState::TokenList
    }) else {
        return false;
    };
    let above = &vm.input_stack[main_idx + 1..];
    !above.is_empty()
        && above.iter().all(|level| {
            level.state == crate::LexState::TokenList
                && level.index != crate::U_TEMPLATE
                && level.loc >= level.token_list_len()
        })
}

fn boundary_reached(vm: &Vm, boundary: SnapshotBoundary) -> bool {
    match boundary {
        SnapshotBoundary::AfterFirstShipout => vm.total_pages >= 1,
        SnapshotBoundary::AfterShippedPages(target) => vm.total_pages >= target.get(),
        SnapshotBoundary::MainInputReturn => is_clean_main_file_boundary(vm),
        SnapshotBoundary::EndPreamble => {
            if vm.total_pages != 0
                || vm.job_name.is_empty()
                || (!matches!(vm.cur_input().name, InputName::File(0))
                    && !is_end_of_document_ignorespaces(vm))
            {
                return false;
            }
            vm.files.iter().enumerate().any(|(fid, file)| {
                matches_aux_display(&file.display, &vm.job_name)
                    && file.next >= vm.state.file_lines(fid).len()
            })
        }
    }
}

/// The complete typed copy.  Destructuring of `Vm` and `State` is exhaustive:
/// adding an owner is a compile error until this module gives it an explicit
/// sharing/capture decision.
pub(crate) fn deep_clone_vm(vm: &Vm) -> Result<Vm, String> {
    let Vm {
        state,
        handlers,
        host,
        loaded_format,
        loaded_format_loaded,
        loaded_checkpoint_tracking,
        ini,
        shell_escape,
        expr_had_error,
        primitive_payload,
        reswitch,
        cancel_boundary,
        disc_stack,
        eqno,
        set_box_allowed,
        scan_toks_head,
        scan_toks_spare,
        param_scan_arg_start,
        param_scan_open_brace,
        pdf_doc,
        pending_png_cache: _,
        pdf_font_cache,
        pdf_font_attrs,
        font_codes,
        font_expand,
        pdf_vf,
        pdf_color,
        pdf_regex,
        pdf_graphics,
        pdf_marks,
        pdf_meta,
        completed_preview_semantics_error,
        pdf_last_annot,
        pdf_last_link,
        doing_leaders,
        pdf_last_x_pos,
        pdf_last_y_pos,
        pdf_retval,
        pdf_pending_objects,
        pdf_last_ximage_pages,
        pdf_last_ximage_colordepth,
        pdf_warn_pagebox,
        pdf_transparent_page_group,
        pdf_transparent_page_group_written,
        pdf_page_group_val,
        pdf_image_config,
        pdf_form_active,
        pdf_shipping_page,
        pdf_cur_page_height,
        pdf_aborted,
        pdf_workers: _,
        raw_file_observations,
        raw_file_observation_overflow,
        raw_file_observation_phases,
        loaded_input_reads,
        loaded_input_read_overflow,
        loaded_output_opens,
        loaded_event_seq,
    } = vm;
    Ok(Vm {
        state: deep_clone_state(state),
        handlers: handlers.clone(),
        host: host.clone_session_host()?,
        loaded_format: loaded_format.clone(),
        loaded_format_loaded: *loaded_format_loaded,
        loaded_checkpoint_tracking: *loaded_checkpoint_tracking,
        ini: *ini,
        shell_escape: shell_escape.clone(),
        expr_had_error: *expr_had_error,
        primitive_payload: primitive_payload.clone(),
        reswitch: *reswitch,
        cancel_boundary: *cancel_boundary,
        disc_stack: disc_stack.clone(),
        eqno: eqno.clone(),
        set_box_allowed: *set_box_allowed,
        scan_toks_head: scan_toks_head.clone(),
        scan_toks_spare: scan_toks_spare.clone(),
        param_scan_arg_start: *param_scan_arg_start,
        param_scan_open_brace: *param_scan_open_brace,
        pdf_doc: pdf_doc.clone(),
        pending_png_cache: crate::pdf::font::PendingPngQueue::default(),
        pdf_font_cache: pdf_font_cache.clone(),
        pdf_font_attrs: pdf_font_attrs.clone(),
        font_codes: font_codes.clone(),
        font_expand: font_expand.clone(),
        pdf_vf: pdf_vf.clone(),
        pdf_color: pdf_color.clone(),
        pdf_regex: pdf_regex.clone(),
        pdf_graphics: pdf_graphics.clone(),
        pdf_marks: pdf_marks.clone(),
        pdf_meta: pdf_meta.clone(),
        completed_preview_semantics_error: completed_preview_semantics_error.clone(),
        pdf_last_annot: *pdf_last_annot,
        pdf_last_link: *pdf_last_link,
        doing_leaders: *doing_leaders,
        pdf_last_x_pos: *pdf_last_x_pos,
        pdf_last_y_pos: *pdf_last_y_pos,
        pdf_retval: *pdf_retval,
        pdf_pending_objects: pdf_pending_objects.clone(),
        pdf_last_ximage_pages: *pdf_last_ximage_pages,
        pdf_last_ximage_colordepth: *pdf_last_ximage_colordepth,
        pdf_warn_pagebox: *pdf_warn_pagebox,
        pdf_transparent_page_group: *pdf_transparent_page_group,
        pdf_transparent_page_group_written: *pdf_transparent_page_group_written,
        pdf_page_group_val: *pdf_page_group_val,
        pdf_image_config: *pdf_image_config,
        pdf_form_active: pdf_form_active.clone(),
        pdf_shipping_page: *pdf_shipping_page,
        pdf_cur_page_height: *pdf_cur_page_height,
        pdf_aborted: *pdf_aborted,
        pdf_workers: crate::pdf::worker::PdfWorkPool::new(),
        raw_file_observations: raw_file_observations.clone(),
        raw_file_observation_overflow: *raw_file_observation_overflow,
        raw_file_observation_phases: raw_file_observation_phases.clone(),
        loaded_input_reads: loaded_input_reads.clone(),
        loaded_input_read_overflow: *loaded_input_read_overflow,
        loaded_output_opens: loaded_output_opens.clone(),
        loaded_event_seq: *loaded_event_seq,
    })
}

#[allow(clippy::too_many_lines)]
fn deep_clone_state(state: &crate::State) -> crate::State {
    let crate::State {
        eqtb,
        nodes,
        nest,
        cur_list,
        box_specs,
        box_contexts,
        depth_threshold,
        breadth_max,
        display_prefix,
        font_in_short_display,
        fonts,
        font_param_tables,
        hyph,
        param_stack,
        param_tokens,
        param_tokens_pin,
        param_reclaim_to,
        cond,
        shown_mode,
        is_in_csname,
        pdf,
        pdf_objects,
        pdf_images,
        pdf_image_data,
        pdf_imports,
        input_stack,
        buffer,
        first,
        in_open,
        files,
        shared_file_lines,
        pseudo_files,
        read_open,
        open_parens,
        force_eof,
        par_loc,
        temp_head,
        pstack,
        cur_val,
        cur_order,
        radix,
        align_state,
        align_stack,
        preamble,
        cur_align,
        cur_span,
        cur_loop,
        cur_head,
        cur_tail,
        scanner_status,
        warning_index,
        long_state,
        name_in_progress,
        cur_cmd,
        cur_chr,
        cur_cs,
        cur_tok,
        mode,
        interaction,
        history,
        error_count,
        help_line,
        help_ptr,
        use_err_help,
        long_help_seen,
        deletions_allowed,
        done,
        fatal,
        selector,
        old_setting,
        term_offset,
        file_offset,
        tally,
        max_print_line,
        error_line,
        half_error_line,
        trick_buf,
        trick_count,
        first_count,
        string_buf,
        context_l,
        log_name,
        log_opened,
        job_name,
        format_ident,
        first_input_line,
        etex,
        startup_done,
        after_token,
        dead_cycles,
        total_pages,
        output_active,
        pack_begin_line,
        adjust_active,
        adjust_head,
        adjust_tail,
        page_head,
        page_tail,
        page_contents,
        page_goal,
        page_total,
        page_depth,
        page_stretch,
        page_shrink,
        page_max_depth,
        best_page_break,
        least_page_cost,
        best_size,
        page_ins,
        hold_head,
        hold_tail,
        top_mark,
        first_mark,
        bot_mark,
        mark_classes,
        insert_stack,
        last_penalty,
        last_kern,
        last_glue,
        last_node_type,
        last_badness,
        insert_penalties,
        mag_set,
        split_first_mark,
        split_bot_mark,
    } = state;
    crate::State {
        eqtb: eqtb.clone(),
        nodes: nodes.clone(),
        nest: nest.clone(),
        cur_list: cur_list.clone(),
        box_specs: box_specs.clone(),
        box_contexts: box_contexts.clone(),
        depth_threshold: *depth_threshold,
        breadth_max: *breadth_max,
        display_prefix: display_prefix.clone(),
        font_in_short_display: *font_in_short_display,
        fonts: deep_clone_fonts(fonts),
        font_param_tables: font_param_tables.clone(),
        hyph: hyph.clone(),
        param_stack: param_stack.clone(),
        param_tokens: param_tokens.clone(),
        param_tokens_pin: *param_tokens_pin,
        param_reclaim_to: *param_reclaim_to,
        cond: cond.clone(),
        shown_mode: *shown_mode,
        is_in_csname: *is_in_csname,
        pdf: pdf.clone(),
        pdf_objects: pdf_objects.clone(),
        pdf_images: pdf_images.clone(),
        pdf_image_data: pdf_image_data.clone(),
        pdf_imports: pdf_imports.clone(),
        input_stack: input_stack.clone(),
        buffer: buffer.clone(),
        first: *first,
        in_open: *in_open,
        files: files.clone(),
        shared_file_lines: shared_file_lines.clone(),
        pseudo_files: pseudo_files.clone(),
        read_open: *read_open,
        open_parens: *open_parens,
        force_eof: *force_eof,
        par_loc: *par_loc,
        temp_head: temp_head.clone(),
        pstack: pstack.clone(),
        cur_val: cur_val.clone(),
        cur_order: *cur_order,
        radix: *radix,
        align_state: *align_state,
        align_stack: align_stack.clone(),
        preamble: *preamble,
        cur_align: *cur_align,
        cur_span: *cur_span,
        cur_loop: *cur_loop,
        cur_head: *cur_head,
        cur_tail: *cur_tail,
        scanner_status: *scanner_status,
        warning_index: *warning_index,
        long_state: *long_state,
        name_in_progress: *name_in_progress,
        cur_cmd: *cur_cmd,
        cur_chr: *cur_chr,
        cur_cs: *cur_cs,
        cur_tok: *cur_tok,
        mode: *mode,
        interaction: *interaction,
        history: *history,
        error_count: *error_count,
        help_line: help_line.clone(),
        help_ptr: *help_ptr,
        use_err_help: *use_err_help,
        long_help_seen: *long_help_seen,
        deletions_allowed: *deletions_allowed,
        done: *done,
        fatal: *fatal,
        selector: *selector,
        old_setting: *old_setting,
        term_offset: *term_offset,
        file_offset: *file_offset,
        tally: *tally,
        max_print_line: *max_print_line,
        error_line: *error_line,
        half_error_line: *half_error_line,
        trick_buf: trick_buf.clone(),
        trick_count: *trick_count,
        first_count: *first_count,
        string_buf: string_buf.clone(),
        context_l: *context_l,
        log_name: log_name.clone(),
        log_opened: *log_opened,
        job_name: job_name.clone(),
        format_ident: format_ident.clone(),
        first_input_line: first_input_line.clone(),
        etex: *etex,
        startup_done: *startup_done,
        after_token: *after_token,
        dead_cycles: *dead_cycles,
        total_pages: *total_pages,
        output_active: *output_active,
        pack_begin_line: *pack_begin_line,
        adjust_active: *adjust_active,
        adjust_head: *adjust_head,
        adjust_tail: *adjust_tail,
        page_head: *page_head,
        page_tail: *page_tail,
        page_contents: *page_contents,
        page_goal: *page_goal,
        page_total: *page_total,
        page_depth: *page_depth,
        page_stretch: *page_stretch,
        page_shrink: *page_shrink,
        page_max_depth: *page_max_depth,
        best_page_break: *best_page_break,
        least_page_cost: *least_page_cost,
        best_size: *best_size,
        page_ins: page_ins.clone(),
        hold_head: *hold_head,
        hold_tail: *hold_tail,
        top_mark: top_mark.clone(),
        first_mark: first_mark.clone(),
        bot_mark: bot_mark.clone(),
        mark_classes: mark_classes.clone(),
        insert_stack: insert_stack.clone(),
        last_penalty: *last_penalty,
        last_kern: *last_kern,
        last_glue: *last_glue,
        last_node_type: *last_node_type,
        last_badness: *last_badness,
        insert_penalties: *insert_penalties,
        mag_set: *mag_set,
        split_first_mark: split_first_mark.clone(),
        split_bot_mark: split_bot_mark.clone(),
    }
}

/// Clone fonts while preserving actual `char_base` alias identity.  A real
/// TFM gets an independent store; an automatically expanded font shares its
/// base's store and that relation survives capture.
pub(crate) fn deep_clone_fonts(fonts: &[crate::fonts::FontInfo]) -> Vec<crate::fonts::FontInfo> {
    let mut aliases: HashMap<usize, crate::fonts::CharInfoStore> = HashMap::new();
    fonts
        .iter()
        .map(|font| {
            let mut copy = font.clone();
            let identity = font.char_info.identity();
            let store = aliases
                .entry(identity)
                .or_insert_with(|| copy.char_info.clone());
            copy.char_info = store.shared();
            copy
        })
        .collect()
}

/// The pending control token list and input depth are the continuation.  Kept
/// explicit so the retained module names what resume must not re-fetch.
#[cfg(test)]
pub(crate) fn pending_tokens(vm: &Vm) -> (Option<TokenList>, usize) {
    (
        vm.after_token.map(|token| TokenList::new(vec![token])),
        vm.input_stack.len(),
    )
}

#[cfg(test)]
fn fingerprint(vm: &Vm) -> String {
    use std::hash::{Hash, Hasher};
    let layer = vm.host.journal().map(|journal| journal.events().len());
    let inputs: Vec<(usize, usize, usize, usize)> = vm
        .input_stack
        .iter()
        .map(|level| (level.start, level.loc, level.limit, level.token_list_len()))
        .collect();
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    vm.job_name.hash(&mut hasher);
    vm.total_pages.hash(&mut hasher);
    vm.cur_cmd.hash(&mut hasher);
    vm.cur_chr.hash(&mut hasher);
    vm.cur_tok.hash(&mut hasher);
    vm.mode.hash(&mut hasher);
    vm.history.hash(&mut hasher);
    vm.fatal.hash(&mut hasher);
    vm.nodes.live_count().hash(&mut hasher);
    vm.eqtb.meanings.len().hash(&mut hasher);
    vm.eqtb.save_stack.len().hash(&mut hasher);
    vm.state.files.len().hash(&mut hasher);
    vm.state.fonts.len().hash(&mut hasher);
    vm.state.pdf_image_data.len().hash(&mut hasher);
    vm.state.pdf_imports.open_count().hash(&mut hasher);
    vm.pdf_doc
        .as_ref()
        .map_or(0, |doc| doc.page_count())
        .hash(&mut hasher);
    inputs.hash(&mut hasher);
    layer.hash(&mut hasher);
    format!("{:016x}", hasher.finish())
}

