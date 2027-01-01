//! P1/P2 private main-source unread-suffix admission and derivation.
//!
//! This module is crate-private and deliberately narrow: one main `FileData`,
//! one identity character translation, an opt-in observation ledger captured
//! with a session snapshot, and an explicit edited raw byte sequence.  It does
//! not expose an editor or a public reuse API.
//!
//! Admission is read-only.  It validates the captured main raw prefix, cursor,
//! pending token, source identity, the complete captured external readset,
//! the resolver provenance and the bounded local baseline before producing a
//! token bound to one exact snapshot.  Derivation clones the paused VM and
//! rewrites only `files[0].lines[next..]` plus a memory source's read-only
//! overlay.  A branch guard rejects late unreceipted observations and commit
//! revalidates the whole readset before any durable publication.

use std::collections::{HashMap, HashSet};
use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use pdflatex_rs_kpse::{Format, Kpse};

use super::continuity::{
    AdmittedChildEdit, ContinuityAdmission, ContinuityTicket, ExpectedLocalWorld,
    MainSourceIdentity, verify_source_request,
};
use super::io::{FileLayer, LookupVia, ReadMode, Target};
use super::observation::{
    env_sha256, translated_lines_sha256, LocalBaselineFingerprint, Observation, ObservationPolicy,
    ResolverBaselineIdentity, SourceOrigin,
};
use super::observation::{MetaProbeKind, ReadPhase, TargetIdentity};
use super::Session;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum EditUnavailableReason {
    ObservationDisabled,
    NoSourceReceipt,
    MultipleSourceReceipts,
    SourceChangedBeforeCapture,
    SourceIdentityChanged(String),
    NonIdentityXord,
    MalformedMainPrefix(String),
    NoUnreadSuffix,
    SecondMainSourceOccurrence,
    MainSourceRawUtility(String),
    MainSourceAliased,
    LocalBaselineUnavailable,
    ResolverBaselineUnavailable,
    ObservationLedgerUnavailable,
    ContinuityUnavailable,
    DerivedGuardMissing,
    DerivedGuardPoisoned(String),
    DerivedObservationClosure(String),
    SourceRevisionMismatch,
    SourceLineBankChanged,
    Unsupported(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum EditAdmissionError {
    Unavailable(EditUnavailableReason),
    DifferentSession,
    SnapshotChanged(String),
    PrefixOrBufferedLineChanged,
    BufferedLineChanged,
    EndLineCharChanged,
    NoUnreadSuffix,
    MainSourceIdentityChanged(String),
    MainSourceChangedAfterCapture(String),
    MainSourceAliased(String),
    MemorySourceRequired,
    DiskSourceRequired,
    ReadsetChanged(EditMismatch),
    ResolverChanged(String),
    LocalBaselineChanged(String),
    Continuity(super::continuity::ContinuityError),
    Unsupported(String),
}

impl std::fmt::Display for EditAdmissionError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            EditAdmissionError::Unavailable(reason) => {
                write!(f, "edit reuse unavailable: {reason:?}")
            }
            EditAdmissionError::DifferentSession => write!(f, "different session identity"),
            EditAdmissionError::SnapshotChanged(reason) => write!(f, "snapshot changed: {reason}"),
            EditAdmissionError::PrefixOrBufferedLineChanged => {
                write!(f, "consumed/buffered raw prefix changed")
            }
            EditAdmissionError::BufferedLineChanged => write!(f, "current buffered line changed"),
            EditAdmissionError::EndLineCharChanged => write!(f, "endlinechar changed"),
            EditAdmissionError::NoUnreadSuffix => write!(f, "no unread suffix"),
            EditAdmissionError::MainSourceIdentityChanged(reason) => {
                write!(f, "main source identity changed: {reason}")
            }
            EditAdmissionError::MainSourceChangedAfterCapture(reason) => {
                write!(f, "main source changed after capture: {reason}")
            }
            EditAdmissionError::MainSourceAliased(reason) => {
                write!(f, "main source is aliased: {reason}")
            }
            EditAdmissionError::MemorySourceRequired => {
                write!(f, "a memory source requires explicit edited bytes")
            }
            EditAdmissionError::DiskSourceRequired => {
                write!(f, "a disk source does not accept memory bytes")
            }
            EditAdmissionError::ReadsetChanged(mismatch) => write!(f, "{mismatch}"),
            EditAdmissionError::ResolverChanged(reason) => {
                write!(f, "resolver baseline changed: {reason}")
            }
            EditAdmissionError::LocalBaselineChanged(reason) => {
                write!(f, "local baseline changed: {reason}")
            }
            EditAdmissionError::Continuity(error) => write!(f, "continuity admission: {error}"),
            EditAdmissionError::Unsupported(reason) => {
                write!(f, "unsupported edit profile: {reason}")
            }
        }
    }
}

impl std::error::Error for EditAdmissionError {}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct EditMismatch {
    pub(crate) category: &'static str,
    pub(crate) detail: String,
}

impl EditMismatch {
    pub(crate) fn new(category: &'static str, detail: impl Into<String>) -> EditMismatch {
        EditMismatch {
            category,
            detail: detail.into(),
        }
    }
}

impl std::fmt::Display for EditMismatch {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.category, self.detail)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MainSourceOrigin {
    Disk,
    SourceOverlay,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct MainSourceBaseline {
    pub(crate) file_index: usize,
    pub(crate) canonical: PathBuf,
    pub(crate) entry_path: PathBuf,
    pub(crate) symlink: Option<PathBuf>,
    pub(crate) inode_at_open: Option<(u64, u64)>,
    pub(crate) nlink_at_open: Option<u64>,
    pub(crate) open_seq: u64,
    pub(crate) origin: MainSourceOrigin,
    pub(crate) raw_len: u64,
    pub(crate) raw_sha256: [u8; 32],
    pub(crate) translated_lines_sha256: [u8; 32],
    pub(crate) line_count: usize,
    pub(crate) xord_sha256: [u8; 32],
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct MainPrefixIdentity {
    pub(crate) next_line: usize,
    pub(crate) line_count: usize,
    pub(crate) translated_prefix_sha256: [u8; 32],
    pub(crate) raw_prefix_len: u64,
    pub(crate) raw_prefix_sha256: [u8; 32],
    pub(crate) end_line_char: i32,
    pub(crate) file_level_index: usize,
    pub(crate) file_level_state: crate::LexState,
    pub(crate) buffer_start: usize,
    pub(crate) buffer_loc: usize,
    pub(crate) buffer_limit: usize,
    pub(crate) buffer_first: usize,
    pub(crate) buffer_sha256: [u8; 32],
    pub(crate) after_token: Option<crate::token::Token>,
    pub(crate) reswitch: bool,
    pub(crate) cur_cmd: u16,
    pub(crate) cur_chr: i32,
    pub(crate) cur_tok: crate::token::Token,
    pub(crate) in_open: usize,
    pub(crate) input_stack_len: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum EditSnapshotBaseline {
    Available {
        source: MainSourceBaseline,
        prefix: MainPrefixIdentity,
    },
    Unavailable(EditUnavailableReason),
}

/// Provenance of the source revision represented by a baseline.  The original
/// variant names the actual captured `SourceOpen`; the derived variant records
/// the immutable original anchor, the immediately selected parent revision and
/// this admitted edit.  It is audit data, not a receipt and never a replacement
/// for the immutable ledger event.  It is fixed-size: no history vector, parent
/// Arc chain, cumulative digest or live owner handle is retained.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum SourceRevisionProvenance {
    OriginalOpen {
        open_seq: u64,
        raw_len: u64,
        raw_sha256: [u8; 32],
        translated_lines_sha256: [u8; 32],
        line_count: usize,
        xord_sha256: [u8; 32],
    },
    DerivedFromEdit {
        // The one physical open this revision descends from.
        original_open_seq: u64,
        original_raw_len: u64,
        original_raw_sha256: [u8; 32],
        original_translated_lines_sha256: [u8; 32],
        original_line_count: usize,
        original_xord_sha256: [u8; 32],
        // The immediately selected revision, not the whole history.
        parent_generation: u64,
        parent_raw_len: u64,
        parent_raw_sha256: [u8; 32],
        // This admitted edit.
        request_epoch: u64,
        admitted_raw_len: u64,
        admitted_raw_sha256: [u8; 32],
        admitted_translated_lines_sha256: [u8; 32],
        admitted_line_count: usize,
    },
}

/// One checked revision identity: generation plus the fixed-size provenance
/// above.  This is plain data and never contains a live owner or a disk read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct SourceRevisionWitness {
    pub(crate) generation: u64,
    pub(crate) provenance: SourceRevisionProvenance,
}

/// Typed refusal from the additive revision-witness shape/coherence checks.
/// It is crate-private and does not replace any existing refusal category.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RevisionWitnessError {
    OriginalGeneration,
    ParentGeneration,
    GenerationOverflow,
    AnchorMismatch,
    ParentRawMismatch,
    AdmittedRawMismatch,
    RequestEpochMismatch,
}

impl SourceRevisionWitness {
    /// Build the `g0` original witness from an actual captured original
    /// baseline.  Generation 0 is the only legal original generation.
    pub(crate) fn original(source: &MainSourceBaseline) -> SourceRevisionWitness {
        SourceRevisionWitness {
            generation: 0,
            provenance: SourceRevisionProvenance::OriginalOpen {
                open_seq: source.open_seq,
                raw_len: source.raw_len,
                raw_sha256: source.raw_sha256,
                translated_lines_sha256: source.translated_lines_sha256,
                line_count: source.line_count,
                xord_sha256: source.xord_sha256,
            },
        }
    }

    /// Current raw facts of this revision: the original open for `OriginalOpen`
    /// and the admitted raw for `DerivedFromEdit`.
    pub(crate) fn current_raw(&self) -> (u64, [u8; 32]) {
        match &self.provenance {
            SourceRevisionProvenance::OriginalOpen {
                raw_len,
                raw_sha256,
                ..
            } => (*raw_len, *raw_sha256),
            SourceRevisionProvenance::DerivedFromEdit {
                admitted_raw_len,
                admitted_raw_sha256,
                ..
            } => (*admitted_raw_len, *admitted_raw_sha256),
        }
    }

    /// Current full translated-line facts of this revision.
    pub(crate) fn current_line_facts(&self) -> ([u8; 32], usize) {
        match &self.provenance {
            SourceRevisionProvenance::OriginalOpen {
                translated_lines_sha256,
                line_count,
                ..
            } => (*translated_lines_sha256, *line_count),
            SourceRevisionProvenance::DerivedFromEdit {
                admitted_translated_lines_sha256,
                admitted_line_count,
                ..
            } => (*admitted_translated_lines_sha256, *admitted_line_count),
        }
    }

    /// Immutable original-anchor facts: open sequence, original raw, original
    /// full line bank/count and xord.
    pub(crate) fn anchor(&self) -> (u64, u64, [u8; 32], [u8; 32], usize, [u8; 32]) {
        match &self.provenance {
            SourceRevisionProvenance::OriginalOpen {
                open_seq,
                raw_len,
                raw_sha256,
                translated_lines_sha256,
                line_count,
                xord_sha256,
            } => (
                *open_seq,
                *raw_len,
                *raw_sha256,
                *translated_lines_sha256,
                *line_count,
                *xord_sha256,
            ),
            SourceRevisionProvenance::DerivedFromEdit {
                original_open_seq,
                original_raw_len,
                original_raw_sha256,
                original_translated_lines_sha256,
                original_line_count,
                original_xord_sha256,
                ..
            } => (
                *original_open_seq,
                *original_raw_len,
                *original_raw_sha256,
                *original_translated_lines_sha256,
                *original_line_count,
                *original_xord_sha256,
            ),
        }
    }

    /// Shape coherence only: an original revision is generation 0 and a derived
    /// revision is exactly one checked step above its parent generation.
    pub(crate) fn validate(&self) -> Result<(), RevisionWitnessError> {
        match &self.provenance {
            SourceRevisionProvenance::OriginalOpen { .. } => {
                if self.generation == 0 {
                    Ok(())
                } else {
                    Err(RevisionWitnessError::OriginalGeneration)
                }
            }
            SourceRevisionProvenance::DerivedFromEdit {
                parent_generation, ..
            } => match parent_generation.checked_add(1) {
                Some(expected) if expected == self.generation => Ok(()),
                Some(_) => Err(RevisionWitnessError::ParentGeneration),
                None => Err(RevisionWitnessError::GenerationOverflow),
            },
        }
    }

    /// Compare the witness's current revision facts against a selected source
    /// baseline.  `open_seq` and xord are the immutable anchor facts every
    /// baseline copies unchanged; current raw and full translated-line facts
    /// must match the selected revision, never the original raw after `g0`.
    pub(crate) fn matches_source(&self, source: &MainSourceBaseline) -> bool {
        self.current_raw() == (source.raw_len, source.raw_sha256)
            && self.current_line_facts() == (source.translated_lines_sha256, source.line_count)
            && self.anchor().0 == source.open_seq
            && self.anchor().5 == source.xord_sha256
    }
}

/// Check that a derived provenance is exactly one checked child of `parent`:
/// parent generation/current raw equality, unchanged original anchor, the exact
/// admitted raw of the binding and the request epoch that authorized it.
pub(crate) fn check_revision_child(
    child: &SourceRevisionProvenance,
    parent: &SourceRevisionWitness,
    request_epoch: u64,
    admitted: (u64, [u8; 32], [u8; 32], usize),
) -> Result<(), RevisionWitnessError> {
    parent.validate()?;
    let SourceRevisionProvenance::DerivedFromEdit {
        original_open_seq,
        original_raw_len,
        original_raw_sha256,
        original_translated_lines_sha256,
        original_line_count,
        original_xord_sha256,
        parent_generation,
        parent_raw_len,
        parent_raw_sha256,
        request_epoch: child_epoch,
        admitted_raw_len,
        admitted_raw_sha256,
        admitted_translated_lines_sha256,
        admitted_line_count,
    } = child
    else {
        return Err(RevisionWitnessError::ParentGeneration);
    };
    let (open_seq, raw_len, raw_sha256, lines, count, xord) = parent.anchor();
    if (*original_open_seq, *original_raw_len, *original_raw_sha256, *original_translated_lines_sha256, *original_line_count, *original_xord_sha256)
        != (open_seq, raw_len, raw_sha256, lines, count, xord)
    {
        return Err(RevisionWitnessError::AnchorMismatch);
    }
    if *parent_generation != parent.generation {
        return Err(RevisionWitnessError::ParentGeneration);
    }
    if (*parent_raw_len, *parent_raw_sha256) != parent.current_raw() {
        return Err(RevisionWitnessError::ParentRawMismatch);
    }
    if (*admitted_raw_len, *admitted_raw_sha256, *admitted_translated_lines_sha256, *admitted_line_count)
        != admitted
    {
        return Err(RevisionWitnessError::AdmittedRawMismatch);
    }
    if *child_epoch != request_epoch {
        return Err(RevisionWitnessError::RequestEpochMismatch);
    }
    Ok(())
}

/// Rebuild the checked revision witness of a selected immutable snapshot.  An
/// original snapshot supplies its actual original baseline anchor at generation
/// 0; a staged snapshot supplies the checked binding's `to_generation` and
/// provenance.  The snapshot's continuity main identity and edit baseline must
/// agree with the witness; no disk bytes or caller hash are consulted.
pub(crate) fn revision_from_snapshot(
    snapshot: &super::snapshot::SessionSnapshot,
) -> Result<SourceRevisionWitness, EditUnavailableReason> {
    let continuity = snapshot
        .continuity
        .as_ref()
        .ok_or(EditUnavailableReason::ContinuityUnavailable)?;
    let source = match &snapshot.edit_baseline {
        EditSnapshotBaseline::Available { source, .. } => source,
        EditSnapshotBaseline::Unavailable(reason) => return Err(reason.clone()),
    };
    if continuity.main.raw_len != source.raw_len
        || continuity.main.raw_sha256 != source.raw_sha256
    {
        return Err(EditUnavailableReason::SourceRevisionMismatch);
    }
    if let Some(staged) = &snapshot.staged {
        if staged.to_generation != continuity.capture_generation
            || staged.request_epoch != continuity.capture_request_epoch
            || staged.head_before != continuity.capture_head
            || staged.from_generation.checked_add(1) != Some(staged.to_generation)
            || staged.source.raw_len != source.raw_len
            || staged.source.raw_sha256 != source.raw_sha256
            || staged.source.translated_lines_sha256 != source.translated_lines_sha256
            || staged.source.line_count != source.line_count
            || staged.source.open_seq != source.open_seq
        {
            return Err(EditUnavailableReason::SourceRevisionMismatch);
        }
        if staged.parent_revision.generation != staged.from_generation
            || staged
                .parent_revision
                .generation
                .checked_add(1)
                != Some(staged.to_generation)
        {
            return Err(EditUnavailableReason::SourceRevisionMismatch);
        }
        staged
            .parent_revision
            .validate()
            .map_err(|_| EditUnavailableReason::SourceRevisionMismatch)?;
        check_revision_child(
            &staged.provenance,
            &staged.parent_revision,
            staged.request_epoch,
            (
                source.raw_len,
                source.raw_sha256,
                source.translated_lines_sha256,
                source.line_count,
            ),
        )
        .map_err(|_| EditUnavailableReason::SourceRevisionMismatch)?;
        let witness = SourceRevisionWitness {
            generation: staged.to_generation,
            provenance: staged.provenance.clone(),
        };
        witness
            .validate()
            .map_err(|_| EditUnavailableReason::SourceRevisionMismatch)?;
        if !witness.matches_source(source) {
            return Err(EditUnavailableReason::SourceRevisionMismatch);
        }
        Ok(witness)
    } else {
        if !snapshot
            .lineage
            .as_ref()
            .is_some_and(|lineage| lineage.is_original())
        {
            return Err(EditUnavailableReason::SourceRevisionMismatch);
        }
        let witness = SourceRevisionWitness::original(source);
        if !witness.matches_source(source) {
            return Err(EditUnavailableReason::SourceRevisionMismatch);
        }
        Ok(witness)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct DerivedSourceBaseline {
    pub(crate) source: MainSourceBaseline,
    pub(crate) prefix: MainPrefixIdentity,
    pub(crate) provenance: SourceRevisionProvenance,
    /// Current disk inode at stage capture.  Disk only; memory sources have no
    /// inode and still require the identity-xord path.
    pub(crate) current_inode: Option<(u64, u64)>,
}

const MAX_IDENTITY_LINES_CACHE_ENTRIES: usize = 4096;

/// Stores line counts and digests keyed by the freshly verified raw SHA-256.
type IdentityLinesCache = Arc<Mutex<HashMap<[u8; 32], (usize, [u8; 32])>>>;

/// Immutable read-only readset evidence captured once per `SessionSnapshot`
/// and shared across admissions and derived attempts via `Arc`.
///
/// Attempt-owned `OutputWrite` and `OutputVersion` events are omitted here
/// because `EditReadset` queries and `validate_readset` treat them as no-ops;
/// the snapshot's `ObservationLedger` still retains the complete sequence for
/// baseline, aliasing, and staged-closure checks.
pub(crate) struct CapturedReadset {
    pub(crate) observations: Arc<Vec<Observation>>,
    inherited_late_lookups: Arc<[LateLookup]>,
    pub(crate) policy: ObservationPolicy,
    pub(crate) local_baseline: Arc<LocalBaselineFingerprint>,
    pub(crate) resolver_baseline: Arc<ResolverBaselineIdentity>,
    identity_lines_cache: IdentityLinesCache,
}

pub(crate) fn is_readset_observation(event: &Observation) -> bool {
    !matches!(
        event,
        Observation::OutputVersion { .. } | Observation::OutputWrite { .. }
    )
}

pub(crate) fn capture_readset_evidence(vm: &crate::Vm) -> Option<Arc<CapturedReadset>> {
    let ledger = vm.host.observation_ledger()?;
    if !ledger.enabled() {
        return None;
    }
    let local_baseline = ledger.local_baseline_arc()?;
    let resolver_baseline = ledger.resolver_baseline_arc()?;
    let observations: Vec<Observation> = ledger
        .entries()
        .iter()
        .filter(|event| is_readset_observation(event))
        .cloned()
        .collect();
    let inherited_late_lookups: Arc<[LateLookup]> = vm
        .host
        .attempt_layer()
        .and_then(FileLayer::edit_guard)
        .map(|guard| Arc::from(guard.late_lookups.as_slice()))
        .unwrap_or_else(|| Arc::from([]));
    Some(Arc::new(CapturedReadset {
        observations: Arc::new(observations),
        inherited_late_lookups,
        policy: ledger.policy(),
        local_baseline,
        resolver_baseline,
        identity_lines_cache: IdentityLinesCache::default(),
    }))
}

#[derive(Clone)]
pub(crate) struct EditReadset {
    pub(crate) observations: Arc<Vec<Observation>>,
    // A late lookup binds entry spelling/link text as well as canonical target.
    // Ledger replay alone has weaker semantics; preserve these obligations when
    // a promoted snapshot becomes a new admission and guard.
    inherited_late_lookups: Arc<[LateLookup]>,
    /// Captured observation profile.  FieldSensitive legitimately mixes full
    /// `Stat` (import) with scalar probes; any probe under another profile is
    /// a mismatch and fails closed.
    pub(crate) policy: ObservationPolicy,
    pub(crate) local_baseline: Arc<LocalBaselineFingerprint>,
    /// Derived verified current world when continuity is enabled.  Captured
    /// observations/local baseline remain immutable history.
    pub(crate) expected_world: Option<Arc<ExpectedLocalWorld>>,
    pub(crate) resolver_baseline: Arc<ResolverBaselineIdentity>,
    pub(crate) env_sha256: [u8; 32],
    pub(crate) cwd: PathBuf,
    pub(crate) resolver: Arc<Kpse>,
    identity_lines_cache: IdentityLinesCache,
}

#[derive(Clone)]
pub(crate) struct SessionEditAdmission {
    pub(crate) snapshot_id: Arc<()>,
    pub(crate) source: MainSourceBaseline,
    pub(crate) prefix: MainPrefixIdentity,
    pub(crate) replacement_lines: Vec<Vec<u8>>,
    pub(crate) edited_raw: Vec<u8>,
    pub(crate) edited_raw_sha256: [u8; 32],
    pub(crate) readset: EditReadset,
    /// Present only for an opt-in continuity admission; carries the Bound
    /// ticket and exact expected world used by runtime/rebind/commit guards.
    pub(crate) continuity: Option<ContinuityAdmission>,
    /// Checked revision witness of the selected parent snapshot, built from its
    /// immutable binding/baseline.  `None` on the ordinary path and never a
    /// caller-supplied value.
    pub(crate) parent_revision: Option<SourceRevisionWitness>,
    /// Verified single-child edit admitted when `main` is unchanged and
    /// exactly one unobserved existing regular local child changed.
    pub(crate) admitted_child: Option<AdmittedChildEdit>,
}

const MAX_LATE_RESOURCES: usize = 4096;
const MAX_LATE_RESOURCE_BYTES: u64 = 256 * 1024 * 1024;
const MAX_LATE_LOOKUPS: usize = 4096;
const MAX_LATE_LOOKUP_BYTES: usize = 1024 * 1024;

/// Each external request has its own receipt, even if several spellings
/// currently resolve to the same resource. A miss describes the whole search.
#[derive(Clone, Debug)]
struct LateLookup {
    request: Vec<u8>,
    format: Format,
    origin: Option<LookupVia>,
    target: Option<TargetIdentity>,
    absence: bool,
}

#[derive(Clone, Debug)]
pub(crate) struct LateResource {
    pub(crate) target: TargetIdentity,
    pub(crate) whole_sha256: Option<[u8; 32]>,
}

#[derive(Clone)]
pub(crate) struct EditGuard {
    pub(crate) readset: EditReadset,
    pub(crate) source: MainSourceBaseline,
    pub(crate) admitted_raw_sha256: [u8; 32],
    pub(crate) admitted_raw_len: u64,
    pub(crate) admitted_child: Option<AdmittedChildEdit>,
    pub(crate) late_resources: Vec<LateResource>,
    pub(crate) late_hashed_bytes: u64,
    late_lookups: Vec<LateLookup>,
    late_scalar_probes: Vec<(TargetIdentity, MetaProbeKind)>,
    late_lookup_bytes: usize,
    checked_parent_dir_formats: Vec<Format>,
    parent_scan: ParentScanBudget,
    pub(crate) poisoned: Option<EditMismatch>,
}

pub(crate) enum EditedInput<'a> {
    /// Read the edited bytes from the captured source entry path.
    Disk,
    /// Explicit bytes for a memory source overlay.
    Memory(&'a [u8]),
}

impl EditGuard {
    pub(crate) fn new(
        readset: EditReadset,
        source: MainSourceBaseline,
        admitted_raw_sha256: [u8; 32],
        admitted_raw_len: u64,
    ) -> EditGuard {
        EditGuard {
            readset,
            source,
            admitted_raw_sha256,
            admitted_raw_len,
            admitted_child: None,
            late_resources: Vec::new(),
            late_hashed_bytes: 0,
            late_lookups: Vec::new(),
            late_scalar_probes: Vec::new(),
            late_lookup_bytes: 0,
            checked_parent_dir_formats: Vec::new(),
            parent_scan: ParentScanBudget::default(),
            poisoned: None,
        }
    }

    pub(crate) fn with_admitted_child(mut self, child: Option<AdmittedChildEdit>) -> Self {
        self.admitted_child = child;
        self
    }

    /// Move, rather than reconstruct, every inherited late obligation and its
    /// budget/poison state. The new readset contains the cumulative ledger, but
    /// a late lookup's stronger entry/symlink contract must also survive.
    pub(crate) fn inherit_late_obligations(&mut self, previous: EditGuard) {
        self.late_resources = previous.late_resources;
        self.late_hashed_bytes = previous.late_hashed_bytes;
        self.late_lookups = previous.late_lookups;
        self.late_scalar_probes = previous.late_scalar_probes;
        self.late_lookup_bytes = previous.late_lookup_bytes;
        self.poisoned = previous.poisoned;
    }

    fn register_late_resource(&mut self, target: &TargetIdentity) {
        if self
            .late_resources
            .iter()
            .any(|resource| resource.target.id == target.id)
        {
            return;
        }
        if self.late_resources.len() >= MAX_LATE_RESOURCES {
            self.note_poison(EditMismatch::new(
                "LateResourceOverflow",
                "too many late resource lookups",
            ));
            return;
        }
        self.late_resources.push(LateResource {
            target: target.clone(),
            whole_sha256: None,
        });
    }

    fn late_resource_read(&mut self, target: &Target, data: &[u8]) -> bool {
        let Some(resource) = self
            .late_resources
            .iter_mut()
            .find(|resource| resource.target.id == target.id)
        else {
            return false;
        };
        if resource.whole_sha256.is_some() {
            let hash = crate::checkpoint::sha256(data);
            if resource.whole_sha256 != Some(hash) {
                self.note_poison(EditMismatch::new(
                    "LateResourceChanged",
                    target.entry_path.display().to_string(),
                ));
            }
            return true;
        }
        let next = self.late_hashed_bytes.saturating_add(data.len() as u64);
        if next > MAX_LATE_RESOURCE_BYTES {
            self.note_poison(EditMismatch::new(
                "LateResourceOverflow",
                "late resource hash budget exceeded",
            ));
            return true;
        }
        self.late_hashed_bytes = next;
        resource.whole_sha256 = Some(crate::checkpoint::sha256(data));
        true
    }

    pub(crate) fn note_poison(&mut self, mismatch: EditMismatch) {
        if self.poisoned.is_none() {
            self.poisoned = Some(mismatch);
        }
    }

    pub(crate) fn poisoned(&self) -> Option<&EditMismatch> {
        self.poisoned.as_ref()
    }

    pub(crate) fn check_lookup(
        &mut self,
        request: &[u8],
        format: Format,
        origin: Option<LookupVia>,
        target: Option<&TargetIdentity>,
        absence: bool,
    ) {
        if self.poisoned.is_some() {
            return;
        }
        if origin == Some(LookupVia::Overlay) {
            return;
        }
        if let Some(parent_dir) = self
            .admitted_child
            .as_ref()
            .and_then(|child| child.parent_dir.as_ref())
        {
            if !self.checked_parent_dir_formats.contains(&format) {
                if effective_format_can_touch_parent_dir_cached(
                    &self.readset,
                    format,
                    parent_dir,
                    &mut HashSet::new(),
                    &mut self.parent_scan,
                ) {
                    self.note_poison(EditMismatch::new(
                        "AdmittedParentDirObservedLate",
                        format!(
                            "resolver path for {format:?} touches {}",
                            parent_dir.canonical.display()
                        ),
                    ));
                    return;
                }
                self.checked_parent_dir_formats.push(format);
            }
        }
        let bytes = self.late_lookup_bytes.saturating_add(request.len());
        if self.late_lookups.len() >= MAX_LATE_LOOKUPS || bytes > MAX_LATE_LOOKUP_BYTES {
            self.note_poison(EditMismatch::new(
                "LateLookupOverflow",
                "late lookup receipt budget exceeded",
            ));
            return;
        }
        self.late_lookup_bytes = bytes;
        self.late_lookups.push(LateLookup {
            request: request.to_vec(),
            format,
            origin,
            target: target.cloned(),
            absence,
        });
        if let Some(target) = target {
            if target.id == self.source.canonical {
                return;
            }
            if let Some(child) = &self.admitted_child {
                if let Some(parent_dir) = &child.parent_dir {
                    if target_touches_parent_dir(target, parent_dir)
                        || (self.readset.resolver_baseline.casefold
                            && lookup_used_casefold_touching_parent_dir(
                                &self.readset,
                                format,
                                request,
                                target,
                                parent_dir,
                            ))
                    {
                        self.note_poison(EditMismatch::new(
                            "AdmittedParentDirObservedLate",
                            target.entry_path.display().to_string(),
                        ));
                        return;
                    }
                }
                if target.id == child.canonical
                    || target.entry_path == child.canonical
                    || target.inode.is_some()
                        && (target.inode == child.before_inode()
                            || target.inode == child.after_inode())
                {
                    if target.symlink.is_some() || target.entry_path != child.canonical {
                        self.note_poison(EditMismatch::new(
                            "UnreceiptedExternalLookup",
                            target.entry_path.display().to_string(),
                        ));
                        return;
                    }
                    let matches_exact = target.id == child.canonical
                        && target.inode == child.after_inode()
                        && (target.nlink.is_none() || target.nlink == Some(1))
                        && child.verify_current().is_ok();
                    if !matches_exact {
                        self.note_poison(EditMismatch::new(
                            "LocalBaselineChanged",
                            target.entry_path.display().to_string(),
                        ));
                    }
                    return;
                }
            }
            if self.readset.knows_target(&target.id) {
                return;
            }
            if self.readset.local_entry_matches_current(&target.entry_path) {
                return;
            }
            if self.readset.local_world_available()
                && (self.readset.local_covers_path(&target.entry_path)
                    || is_plain_cwd_descendant(&target.entry_path, &self.readset.cwd))
            {
                self.note_poison(EditMismatch::new(
                    "LocalBaselineChanged",
                    target.entry_path.display().to_string(),
                ));
                return;
            }
            if resource_lookup(format, request) {
                // A new font/map/encoding/TFM or microtype font-family cfg
                // resource outside the local baseline is allowed only as a
                // bounded late receipt: its actual lookup target and bytes are
                // hashed on first read and revalidated again at commit.  New
                // packages, arbitrary .cfg files, or arbitrary TeX inputs still
                // poison.
                self.register_late_resource(target);
                return;
            }
            self.note_poison(EditMismatch::new(
                "UnreceiptedExternalLookup",
                format!("{} ({format:?})", String::from_utf8_lossy(request)),
            ));
            return;
        }
        if absence {
            if let Some(parent_dir) = self
                .admitted_child
                .as_ref()
                .and_then(|child| child.parent_dir.as_ref())
            {
                if lookup_request_touches_parent_dir(&self.readset, format, request, parent_dir) {
                    self.note_poison(EditMismatch::new(
                        "AdmittedParentDirObservedLate",
                        String::from_utf8_lossy(request).into_owned(),
                    ));
                    return;
                }
            }
            if let Some(expected) = self.readset.expected_lookup(request, format) {
                if expected.absent {
                    return;
                }
                self.note_poison(EditMismatch::new(
                    "LookupBecameAbsent",
                    format!("{} ({format:?})", String::from_utf8_lossy(request)),
                ));
                return;
            }
            // This provisional miss may search outside cwd. Its receipt must
            // be re-resolved over the full search policy before publication.
            if self.readset.local_covers_path(
                &self
                    .readset
                    .cwd
                    .join(Path::new(std::str::from_utf8(request).unwrap_or(""))),
            ) {
                return;
            }
            self.note_poison(EditMismatch::new(
                "UnreceiptedExternalAbsence",
                format!("{} ({format:?})", String::from_utf8_lossy(request)),
            ));
        }
    }

    pub(crate) fn check_read(&mut self, target: &Target, data: &[u8], phase: ReadPhase) {
        if self.poisoned.is_some() || !matches!(phase, ReadPhase::ExternalInputBaseline) {
            return;
        }
        if target.id == self.source.canonical {
            if crate::checkpoint::sha256(data) != self.admitted_raw_sha256 {
                self.note_poison(EditMismatch::new(
                    "MainSourceChangedAfterAdmission",
                    target.entry_path.display().to_string(),
                ));
            }
            return;
        }
        if let Some(child) = &self.admitted_child {
            if let Some(parent_dir) = &child.parent_dir {
                if target_fields_touch_parent_dir(
                    &target.id,
                    &target.entry_path,
                    target.symlink.as_deref(),
                    target.inode,
                    parent_dir,
                ) {
                    self.note_poison(EditMismatch::new(
                        "AdmittedParentDirObservedLate",
                        target.entry_path.display().to_string(),
                    ));
                    return;
                }
            }
            if target.id == child.canonical
                || target.entry_path == child.canonical
                || target.inode.is_some()
                    && (target.inode == child.before_inode() || target.inode == child.after_inode())
            {
                if target.symlink.is_some() {
                    self.note_poison(EditMismatch::new(
                        "UnsupportedLocalSymlinkRead",
                        target.entry_path.display().to_string(),
                    ));
                    return;
                }
                if target.entry_path != child.canonical {
                    self.note_poison(EditMismatch::new(
                        "UnreceiptedExternalRead",
                        target.entry_path.display().to_string(),
                    ));
                    return;
                }
                let matches_exact = target.id == child.canonical
                    && child
                        .after_regular()
                        .is_some_and(|(dev, ino, nlink, len, _, sha256)| {
                            nlink == 1
                                && target.inode == Some((dev, ino))
                                && data.len() as u64 == len
                                && crate::checkpoint::sha256(data) == sha256
                        });
                if !matches_exact {
                    self.note_poison(EditMismatch::new(
                        "LocalBaselineChanged",
                        target.entry_path.display().to_string(),
                    ));
                }
                return;
            }
        }
        if let Some(expected) = self.readset.expected_whole_hash(&target.id) {
            if crate::checkpoint::sha256(data) != expected {
                self.note_poison(EditMismatch::new(
                    "ExternalInputChanged",
                    target.entry_path.display().to_string(),
                ));
            }
            return;
        }
        if self.late_resource_read(target, data) {
            return;
        }
        if target.symlink.is_some() {
            self.note_poison(EditMismatch::new(
                "UnsupportedLocalSymlinkRead",
                target.entry_path.display().to_string(),
            ));
            return;
        }
        if let Some(entry) = self.readset.local_entry(&target.entry_path) {
            if entry.kind == super::observation::LocalKind::Regular
                && entry.len == data.len() as u64
                && entry.sha256 == Some(crate::checkpoint::sha256(data))
            {
                return;
            }
            self.note_poison(EditMismatch::new(
                "LocalBaselineChanged",
                target.entry_path.display().to_string(),
            ));
            return;
        }
        self.note_poison(EditMismatch::new(
            "UnreceiptedExternalRead",
            target.entry_path.display().to_string(),
        ));
    }

    /// Typed scalar runtime helper: compare only the selected field/phase and
    /// path/symlink provenance from the captured probe.  Never call the
    /// generic inode/nlink metadata check for a scalar receipt. Unreceipted
    /// or mismatched probes fail closed; bounded late-resource results are
    /// retained for fresh publication-epoch replay.
    pub(crate) fn check_scalar_probe(
        &mut self,
        target: &Target,
        probe: &MetaProbeKind,
        phase: ReadPhase,
    ) {
        if self.poisoned.is_some() || !matches!(phase, ReadPhase::ExternalInputBaseline) {
            return;
        }
        if !self.readset.policy.is_field_sensitive() {
            self.note_poison(EditMismatch::new(
                "ScalarProbeProfileMismatch",
                target.entry_path.display().to_string(),
            ));
            return;
        }
        if matches!(probe, MetaProbeKind::Unavailable) {
            self.note_poison(EditMismatch::new(
                "ExternalScalarMetadataUnavailable",
                target.entry_path.display().to_string(),
            ));
            return;
        }
        if target.id == self.source.canonical {
            if self.source.origin == MainSourceOrigin::Disk {
                self.note_poison(EditMismatch::new(
                    "MainSourceObservedByRawUtility",
                    target.entry_path.display().to_string(),
                ));
            }
            return;
        }
        if let Some(child) = &self.admitted_child {
            if let Some(parent_dir) = &child.parent_dir {
                if target_fields_touch_parent_dir(
                    &target.id,
                    &target.entry_path,
                    target.symlink.as_deref(),
                    target.inode,
                    parent_dir,
                ) {
                    self.note_poison(EditMismatch::new(
                        "AdmittedParentDirObservedLate",
                        target.entry_path.display().to_string(),
                    ));
                    return;
                }
            }
            if target.id == child.canonical
                || target.entry_path == child.canonical
                || target.inode.is_some()
                    && (target.inode == child.before_inode() || target.inode == child.after_inode())
            {
                if target.symlink.is_some() {
                    self.note_poison(EditMismatch::new(
                        "UnsupportedLocalSymlinkScalarProbe",
                        target.entry_path.display().to_string(),
                    ));
                    return;
                }
                if target.entry_path != child.canonical {
                    self.note_poison(EditMismatch::new(
                        "UnreceiptedExternalScalarProbe",
                        target.entry_path.display().to_string(),
                    ));
                    return;
                }
                let matches_exact = target.id == child.canonical
                    && child
                        .after_regular()
                        .is_some_and(|(dev, ino, nlink, len, mtime, _)| {
                            nlink == 1
                                && target.inode == Some((dev, ino))
                                && match probe {
                                    MetaProbeKind::Size { len: probed } => *probed == len,
                                    MetaProbeKind::ModDate { mtime: probed } => {
                                        *probed == Some(mtime)
                                    }
                                    MetaProbeKind::Unavailable => false,
                                }
                        });
                if !matches_exact {
                    self.note_poison(EditMismatch::new(
                        "LocalBaselineChanged",
                        target.entry_path.display().to_string(),
                    ));
                }
                return;
            }
        }
        if self
            .late_resources
            .iter()
            .any(|resource| resource.target.id == target.id)
        {
            // A registered late resource may be probed, but every actual
            // scalar result must still hold at the publication epoch.
            if self.late_scalar_probes.len() >= MAX_LATE_LOOKUPS {
                self.note_poison(EditMismatch::new(
                    "LateScalarProbeOverflow",
                    "too many late scalar probes",
                ));
                return;
            }
            self.late_scalar_probes.push((
                TargetIdentity {
                    id: target.id.clone(),
                    entry_path: target.entry_path.clone(),
                    symlink: target.symlink.clone(),
                    inode: target.inode,
                    nlink: None,
                },
                probe.clone(),
            ));
            return;
        }
        let expected = self.readset.expected_scalar_probe(&target.id, probe, phase);
        let Some((recorded_target, recorded_probe, recorded_phase)) = expected else {
            if self.readset.local_world_available() {
                if let Some(entry) = self.readset.local_entry(&target.entry_path) {
                    if target.symlink.is_some() || entry.symlink.is_some() {
                        self.note_poison(EditMismatch::new(
                            "UnsupportedLocalSymlinkScalarProbe",
                            target.entry_path.display().to_string(),
                        ));
                        return;
                    }
                    let expected_path = entry.root.join(&entry.rel_path);
                    // Path equality ignores interior "." but preserves "..". An
                    // unsupported spelling needs a fresh compile even when the
                    // file itself has not changed.
                    if target.entry_path != expected_path {
                        self.note_poison(EditMismatch::new(
                            "UnreceiptedExternalScalarProbe",
                            target.entry_path.display().to_string(),
                        ));
                        return;
                    }
                    let kind_and_inode_match = match entry.kind {
                        super::observation::LocalKind::Regular => target.inode == entry.inode,
                        super::observation::LocalKind::Directory => {
                            target.inode.is_none()
                                && std::fs::symlink_metadata(&expected_path).ok().is_some_and(
                                    |meta| {
                                        use std::os::unix::fs::MetadataExt;
                                        meta.is_dir()
                                            && !meta.file_type().is_symlink()
                                            && Some((meta.dev(), meta.ino())) == entry.inode
                                    },
                                )
                        }
                        _ => false,
                    };
                    let scalar_matches = match probe {
                        MetaProbeKind::Size { len } => entry.len == *len,
                        MetaProbeKind::ModDate { mtime } => entry.mtime == *mtime,
                        MetaProbeKind::Unavailable => false,
                    };
                    if target.id == expected_path && kind_and_inode_match && scalar_matches {
                        return;
                    }
                    self.note_poison(EditMismatch::new(
                        "LocalBaselineChanged",
                        target.entry_path.display().to_string(),
                    ));
                    return;
                }
            }
            self.note_poison(EditMismatch::new(
                "UnreceiptedExternalScalarProbe",
                target.entry_path.display().to_string(),
            ));
            return;
        };
        if !scalar_target_matches(recorded_target, target) {
            self.note_poison(EditMismatch::new(
                "ExternalScalarProvenanceChanged",
                target.entry_path.display().to_string(),
            ));
            return;
        }
        if matches!(recorded_probe, MetaProbeKind::Unavailable)
            || recorded_phase != phase
            || recorded_probe != probe
        {
            self.note_poison(EditMismatch::new(
                "ExternalMetadataChanged",
                target.entry_path.display().to_string(),
            ));
        }
    }

    pub(crate) fn check_metadata(
        &mut self,
        target: &Target,
        len: u64,
        mtime: Option<i64>,
        inode: Option<(u64, u64)>,
        nlink: Option<u64>,
        phase: ReadPhase,
    ) {
        if self.poisoned.is_some() || !matches!(phase, ReadPhase::ExternalInputBaseline) {
            return;
        }
        if target.id == self.source.canonical {
            if self.source.origin == MainSourceOrigin::Disk {
                self.note_poison(EditMismatch::new(
                    "MainSourceObservedByRawUtility",
                    target.entry_path.display().to_string(),
                ));
            }
            return;
        }
        if let Some(child) = &self.admitted_child {
            if let Some(parent_dir) = &child.parent_dir {
                if target_fields_touch_parent_dir(
                    &target.id,
                    &target.entry_path,
                    target.symlink.as_deref(),
                    inode,
                    parent_dir,
                ) {
                    self.note_poison(EditMismatch::new(
                        "AdmittedParentDirObservedLate",
                        target.entry_path.display().to_string(),
                    ));
                    return;
                }
            }
            if target.id == child.canonical
                || target.entry_path == child.canonical
                || inode.is_some()
                    && (inode == child.before_inode() || inode == child.after_inode())
            {
                if target.symlink.is_some() {
                    self.note_poison(EditMismatch::new(
                        "UnsupportedLocalSymlinkStat",
                        target.entry_path.display().to_string(),
                    ));
                    return;
                }
                if target.entry_path != child.canonical {
                    self.note_poison(EditMismatch::new(
                        "UnreceiptedExternalStat",
                        target.entry_path.display().to_string(),
                    ));
                    return;
                }
                let matches_exact = target.id == child.canonical
                    && child.after_regular().is_some_and(
                        |(dev, ino, exp_nlink, exp_len, exp_mtime, _)| {
                            exp_nlink == 1
                                && len == exp_len
                                && mtime == Some(exp_mtime)
                                && inode == Some((dev, ino))
                                && nlink == Some(1)
                        },
                    );
                if !matches_exact {
                    self.note_poison(EditMismatch::new(
                        "LocalBaselineChanged",
                        target.entry_path.display().to_string(),
                    ));
                }
                return;
            }
        }
        if let Some(expected) = self.readset.expected_stat(&target.id) {
            if expected.0 != len
                || expected.1 != mtime
                || expected.2 != inode
                || expected.3 != nlink
            {
                self.note_poison(EditMismatch::new(
                    "ExternalMetadataChanged",
                    target.entry_path.display().to_string(),
                ));
            }
            return;
        }
        if self
            .late_resources
            .iter()
            .any(|resource| resource.target.id == target.id)
        {
            return;
        }
        if target.symlink.is_some() {
            self.note_poison(EditMismatch::new(
                "UnsupportedLocalSymlinkStat",
                target.entry_path.display().to_string(),
            ));
            return;
        }
        if let Some(entry) = self.readset.local_entry(&target.entry_path) {
            if matches!(
                entry.kind,
                super::observation::LocalKind::Regular | super::observation::LocalKind::Directory
            ) && entry.len == len
                && entry.mtime == mtime
                && entry.inode == inode
                && entry.nlink == nlink
            {
                return;
            }
            self.note_poison(EditMismatch::new(
                "LocalBaselineChanged",
                target.entry_path.display().to_string(),
            ));
            return;
        }
        self.note_poison(EditMismatch::new(
            "UnreceiptedExternalStat",
            target.entry_path.display().to_string(),
        ));
    }

    pub(crate) fn check_output(&mut self, target: &Target) {
        if self.poisoned.is_some() {
            return;
        }
        if let Some(child) = &self.admitted_child {
            if super::io::target_aliases_child(target, child) {
                self.note_poison(EditMismatch::new(
                    "AdmittedChildAliasedByOutput",
                    target.entry_path.display().to_string(),
                ));
            }
        }
    }

    pub(crate) fn revalidate(&mut self, layer: &FileLayer) -> Result<(), EditMismatch> {
        if let Some(poison) = &self.poisoned {
            return Err(poison.clone());
        }
        if let Some(child) = &self.admitted_child {
            if let Some(path) = layer.output_aliases_child(child) {
                return Err(EditMismatch::new(
                    "AdmittedChildAliasedByOutput",
                    path.display().to_string(),
                ));
            }
        }
        if self.source.origin == MainSourceOrigin::Disk {
            let bytes = std::fs::read(&self.source.canonical).map_err(|error| {
                EditMismatch::new(
                    "MainSourceChangedAfterAdmission",
                    format!("{}: {error}", self.source.canonical.display()),
                )
            })?;
            if crate::checkpoint::sha256(&bytes) != self.admitted_raw_sha256 {
                return Err(EditMismatch::new(
                    "MainSourceChangedAfterAdmission",
                    self.source.canonical.display().to_string(),
                ));
            }
            if bytes.len() as u64 != self.admitted_raw_len {
                return Err(EditMismatch::new(
                    "MainSourceChangedAfterAdmission",
                    "edited raw length changed",
                ));
            }
            use std::os::unix::fs::MetadataExt;
            let meta = std::fs::metadata(&self.source.canonical).map_err(|error| {
                EditMismatch::new(
                    "MainSourceChangedAfterAdmission",
                    format!("{}: {error}", self.source.canonical.display()),
                )
            })?;
            if meta.nlink() != 1 {
                return Err(EditMismatch::new(
                    "MainSourceChangedAfterAdmission",
                    "main source gained a hard link after capture",
                ));
            }
        } else {
            let bytes = layer
                .source_overlay_bytes(&self.source.canonical)
                .ok_or_else(|| {
                    EditMismatch::new(
                        "MainSourceOverlayMissing",
                        self.source.canonical.display().to_string(),
                    )
                })?;
            if crate::checkpoint::sha256(&bytes) != self.admitted_raw_sha256 {
                return Err(EditMismatch::new(
                    "MainSourceOverlayChanged",
                    self.source.canonical.display().to_string(),
                ));
            }
        }
        if let Some(child) = &self.admitted_child {
            child
                .verify_current()
                .map_err(|detail| EditMismatch::new("LocalBaselineChanged", detail))?;
        }
        let mut cache = ValidationCache::new(
            &self.readset,
            self.readset.resolver.fresh_readonly_validation_view(),
        );
        for lookup in &self.late_lookups {
            validate_late_lookup(&self.readset, &mut cache, lookup)?;
        }
        for resource in &self.late_resources {
            let Some(expected) = resource.whole_sha256 else {
                return Err(EditMismatch::new(
                    "LateResourceUnread",
                    resource.target.entry_path.display().to_string(),
                ));
            };
            let bytes = std::fs::read(&resource.target.id).map_err(|error| {
                EditMismatch::new(
                    "LateResourceMissing",
                    format!("{}: {error}", resource.target.id.display()),
                )
            })?;
            if crate::checkpoint::sha256(&bytes) != expected {
                return Err(EditMismatch::new(
                    "LateResourceChanged",
                    resource.target.id.display().to_string(),
                ));
            }
        }
        for (target, probe) in &self.late_scalar_probes {
            cache.validate_scalar_probe(target, probe)?;
        }
        validate_readset_with_cache(
            &self.readset,
            &self.source,
            self.admitted_child.as_ref(),
            &mut cache,
        )
    }
}

impl EditReadset {
    fn local_world_available(&self) -> bool {
        self.expected_world.is_some() || self.local_baseline.edit_available()
    }

    fn local_entry(&self, path: &Path) -> Option<&super::observation::LocalEntry> {
        match &self.expected_world {
            Some(world) => world.entry_for_path(path),
            None => self.local_baseline.entry_for_path(path),
        }
    }

    fn local_covers_path(&self, path: &Path) -> bool {
        match &self.expected_world {
            Some(world) => world.covers_path(path),
            None => self.local_baseline.covers_path(path),
        }
    }

    fn local_entry_matches_current(&self, path: &Path) -> bool {
        match &self.expected_world {
            Some(world) => world.entry_matches_current(path),
            None => self.local_baseline.entry_matches(path),
        }
    }

    pub(crate) fn knows_target(&self, id: &Path) -> bool {
        self.observations.iter().any(|event| match event {
            Observation::SourceOpen { target, .. } => target.id == id,
            Observation::Read { target, .. } => target.id == id,
            Observation::Stat { target, .. } => target.id == id,
            Observation::MetaProbe { target, .. } => target.id == id,
            Observation::OpenInput { target, .. } => target.id == id,
            Observation::Lookup {
                target: Some(target),
                ..
            } => target.id == id,
            _ => false,
        })
    }

    pub(crate) fn expected_lookup(&self, request: &[u8], format: Format) -> Option<ExpectedLookup> {
        self.observations.iter().find_map(|event| match event {
            Observation::Lookup {
                request: recorded,
                format: recorded_format,
                origin,
                target,
                absence,
                ..
            } if recorded == request && *recorded_format == format => Some(ExpectedLookup {
                absent: *absence,
                target: target.clone(),
                origin: *origin,
            }),
            _ => None,
        })
    }

    fn expected_whole_hash(&self, id: &Path) -> Option<[u8; 32]> {
        for event in self.observations.iter() {
            match event {
                Observation::SourceOpen {
                    target,
                    origin: SourceOrigin::Disk,
                    raw_sha256,
                    ..
                } if target.id == id => return Some(*raw_sha256),
                Observation::Read {
                    target,
                    whole_sha256,
                    phase: ReadPhase::ExternalInputBaseline,
                    ..
                } if target.id == id => return Some(*whole_sha256),
                Observation::OpenInput {
                    target,
                    bytes_sha256,
                    phase: ReadPhase::ExternalInputBaseline,
                    ..
                } if target.id == id => return Some(*bytes_sha256),
                _ => {}
            }
        }
        None
    }

    fn expected_scalar_probe(
        &self,
        id: &Path,
        probe: &MetaProbeKind,
        phase: ReadPhase,
    ) -> Option<(&TargetIdentity, &MetaProbeKind, ReadPhase)> {
        self.observations.iter().find_map(|event| match event {
            Observation::MetaProbe {
                target,
                probe: recorded,
                phase: recorded_phase,
                ..
            } if target.id == id && *recorded_phase == phase && recorded.same_kind(probe) => {
                Some((target, recorded, *recorded_phase))
            }
            _ => None,
        })
    }

    fn validate_policy(&self) -> Result<(), EditMismatch> {
        let has_probe = self
            .observations
            .iter()
            .any(|event| matches!(event, Observation::MetaProbe { .. }));
        if has_probe && !self.policy.is_field_sensitive() {
            return Err(EditMismatch::new(
                "ObservationPolicyMismatch",
                "scalar probe captured under a non-field-sensitive profile",
            ));
        }
        Ok(())
    }

    fn expected_stat(
        &self,
        id: &Path,
    ) -> Option<(u64, Option<i64>, Option<(u64, u64)>, Option<u64>)> {
        self.observations.iter().find_map(|event| match event {
            Observation::Stat {
                target,
                len,
                mtime,
                inode,
                nlink,
                phase: ReadPhase::ExternalInputBaseline,
                ..
            } if target.id == id => Some((*len, *mtime, *inode, *nlink)),
            _ => None,
        })
    }

    #[cfg(test)]
    fn deep_clone_for_test(&self) -> EditReadset {
        EditReadset {
            observations: Arc::new((*self.observations).clone()),
            inherited_late_lookups: Arc::from(self.inherited_late_lookups.as_ref()),
            policy: self.policy,
            local_baseline: Arc::new((*self.local_baseline).clone()),
            expected_world: self
                .expected_world
                .as_ref()
                .map(|world| Arc::new((**world).clone())),
            resolver_baseline: Arc::new((*self.resolver_baseline).clone()),
            env_sha256: self.env_sha256,
            cwd: self.cwd.clone(),
            resolver: Arc::clone(&self.resolver),
            identity_lines_cache: IdentityLinesCache::default(),
        }
    }
}

pub(crate) struct ExpectedLookup {
    pub(crate) absent: bool,
    pub(crate) target: Option<TargetIdentity>,
    pub(crate) origin: Option<LookupVia>,
}

struct ResolvedLookup {
    entry: PathBuf,
    via: LookupVia,
    canonical: Option<PathBuf>,
    symlink: Option<PathBuf>,
}

struct VerifiedExternalFile {
    dev_ino: (u64, u64),
    nlink: u64,
    len: usize,
    raw_sha256: [u8; 32],
    identity_lines: Option<(usize, [u8; 32])>,
    bytes: Option<Vec<u8>>,
    keep_bytes_for_range: bool,
}

impl VerifiedExternalFile {
    fn identity_lines(&mut self, cache: &IdentityLinesCache) -> (usize, [u8; 32]) {
        if let Some(lines) = self.identity_lines {
            return lines;
        }
        let cached = cache
            .lock()
            .ok()
            .and_then(|lines| lines.get(&self.raw_sha256).copied());
        let lines = cached.unwrap_or_else(|| {
            let raw = self
                .bytes
                .as_deref()
                .expect("pre-scanned SourceOpen file retained raw bytes");
            let computed = super::observation::identity_lines_count_and_sha256(raw);
            if let Ok(mut lines) = cache.lock() {
                if lines.len() < MAX_IDENTITY_LINES_CACHE_ENTRIES {
                    lines.insert(self.raw_sha256, computed);
                }
            }
            computed
        });
        self.identity_lines = Some(lines);
        if !self.keep_bytes_for_range {
            self.bytes = None;
        }
        lines
    }
}

struct CachedScalarEntry {
    symlink: Option<PathBuf>,
    canonical: PathBuf,
    meta: Option<(u64, Option<i64>)>,
}

/// Strictly single-validation memoization context created fresh per
/// [`validate_readset`] / [`EditGuard::revalidate`] invocation and dropped on
/// return.  Never persists across validations, so every admission and commit
/// still performs fresh filesystem/resolver verification while avoiding
/// repeated reads, hashes, lookups, scalar probes, and prefix `canonicalize`
/// walks for identical paths/requests within the same validation pass.
struct ValidationCache<'a> {
    view: Kpse,
    lookup_cache: HashMap<(&'a [u8], Format), Option<ResolvedLookup>>,
    canonical_cache: HashMap<OsString, Option<PathBuf>>,
    cwd_entries: Option<Option<HashSet<OsString>>>,
    scalar_entry_cache: HashMap<OsString, CachedScalarEntry>,
    file_cache: HashMap<&'a Path, VerifiedExternalFile>,
    needs_source_lines: HashSet<&'a Path>,
    needs_range_bytes: HashSet<&'a Path>,
}

impl<'a> ValidationCache<'a> {
    fn new(readset: &'a EditReadset, view: Kpse) -> Self {
        let mut needs_source_lines = HashSet::new();
        let mut needs_range_bytes = HashSet::new();
        for event in readset.observations.iter() {
            match event {
                Observation::SourceOpen {
                    file_index,
                    target,
                    origin: SourceOrigin::Disk,
                    ..
                } if *file_index != 0 => {
                    needs_source_lines.insert(target.id.as_path());
                }
                Observation::Read {
                    target,
                    mode: ReadMode::Range { .. },
                    phase: ReadPhase::ExternalInputBaseline,
                    ..
                } => {
                    needs_range_bytes.insert(target.id.as_path());
                }
                _ => {}
            }
        }
        ValidationCache {
            view,
            lookup_cache: HashMap::new(),
            canonical_cache: HashMap::new(),
            cwd_entries: None,
            scalar_entry_cache: HashMap::new(),
            file_cache: HashMap::new(),
            needs_source_lines,
            needs_range_bytes,
        }
    }

    fn canonicalize_cached(&mut self, path: &Path) -> Option<PathBuf> {
        let raw_key = path.as_os_str();
        if let Some(cached) = self.canonical_cache.get(raw_key) {
            return cached.clone();
        }
        let result = self.canonicalize_uncached(path);
        self.canonical_cache
            .insert(raw_key.to_os_string(), result.clone());
        result
    }

    fn canonicalize_uncached(&mut self, path: &Path) -> Option<PathBuf> {
        use std::os::unix::ffi::OsStrExt;
        let bytes = path.as_os_str().as_bytes();
        if bytes == b"/" {
            return Some(PathBuf::from("/"));
        }
        if !bytes.starts_with(b"/") || bytes.ends_with(b"/") {
            return std::fs::canonicalize(path).ok();
        }
        // Only apply parent-memoized single-lstat fast path to strictly
        // normalized absolute paths (no empty/`//`, `.`, or `..` segments).
        if bytes[1..]
            .split(|&b| b == b'/')
            .any(|seg| seg.is_empty() || seg == b"." || seg == b"..")
        {
            return std::fs::canonicalize(path).ok();
        }
        let (Some(parent), Some(file_name)) = (path.parent(), path.file_name()) else {
            return std::fs::canonicalize(path).ok();
        };
        let Some(canon_parent) = self.canonicalize_cached(parent) else {
            return std::fs::canonicalize(path).ok();
        };
        let candidate = canon_parent.join(file_name);
        match std::fs::symlink_metadata(&candidate) {
            Ok(meta) if !meta.file_type().is_symlink() => Some(candidate),
            _ => std::fs::canonicalize(path).ok(),
        }
    }

    fn cwd_may_contain_simple_name(&mut self, cwd: &Path, name: &[u8]) -> bool {
        use std::os::unix::ffi::OsStrExt;
        if name.is_empty() || name.contains(&b'/') || name == b"." || name == b".." {
            return true;
        }
        let entries = self.cwd_entries.get_or_insert_with(|| {
            std::fs::read_dir(cwd)
                .ok()
                .map(|iter| iter.flatten().map(|entry| entry.file_name()).collect())
        });
        match entries {
            Some(set) => set.contains(OsStr::from_bytes(name)),
            None => true,
        }
    }

    fn resolve_lookup(
        &mut self,
        readset: &EditReadset,
        request: &'a [u8],
        format: Format,
    ) -> Option<&ResolvedLookup> {
        let key = (request, format);
        if !self.lookup_cache.contains_key(&key) {
            let check_local = self.cwd_may_contain_simple_name(&readset.cwd, request);
            let resolved = resolve_external_lookup_with_local_hint(
                readset,
                &self.view,
                request,
                format,
                check_local,
            )
            .map(|(entry, via)| {
                let canonical = self.canonicalize_cached(&entry);
                let symlink = std::fs::read_link(&entry).ok();
                ResolvedLookup {
                    entry,
                    via,
                    canonical,
                    symlink,
                }
            });
            self.lookup_cache.insert(key, resolved);
        }
        self.lookup_cache.get(&key).and_then(|entry| entry.as_ref())
    }

    fn validate_scalar_probe(
        &mut self,
        target: &TargetIdentity,
        probe: &MetaProbeKind,
    ) -> Result<(), EditMismatch> {
        if matches!(probe, MetaProbeKind::Unavailable) {
            return validate_scalar_probe(target, probe);
        }
        let entry_key = target.entry_path.as_os_str();
        if !self.scalar_entry_cache.contains_key(entry_key) {
            let entry_meta = std::fs::symlink_metadata(&target.entry_path).map_err(|error| {
                EditMismatch::new(
                    "ExternalScalarEntryMissing",
                    format!("{}: {error}", target.entry_path.display()),
                )
            })?;
            let is_symlink = entry_meta.file_type().is_symlink();
            let current_symlink = if is_symlink {
                Some(std::fs::read_link(&target.entry_path).map_err(|error| {
                    EditMismatch::new(
                        "ExternalScalarProvenanceChanged",
                        format!("{}: {error}", target.entry_path.display()),
                    )
                })?)
            } else {
                None
            };
            if current_symlink != target.symlink {
                return Err(EditMismatch::new(
                    "ExternalScalarProvenanceChanged",
                    target.entry_path.display().to_string(),
                ));
            }
            let Some(canonical) = self.canonicalize_cached(&target.entry_path) else {
                return Err(EditMismatch::new(
                    "ExternalScalarProvenanceChanged",
                    target.entry_path.display().to_string(),
                ));
            };
            if canonical != target.id {
                return Err(EditMismatch::new(
                    "ExternalScalarProvenanceChanged",
                    target.entry_path.display().to_string(),
                ));
            }
            let meta = if !is_symlink && canonical == target.entry_path {
                Some(extract_len_mtime(&entry_meta))
            } else {
                std::fs::metadata(&canonical)
                    .ok()
                    .map(|m| extract_len_mtime(&m))
            };
            self.scalar_entry_cache.insert(
                entry_key.to_os_string(),
                CachedScalarEntry {
                    symlink: current_symlink,
                    canonical,
                    meta,
                },
            );
        }
        let cached = self
            .scalar_entry_cache
            .get(entry_key)
            .expect("inserted scalar entry");
        if cached.symlink != target.symlink || cached.canonical != target.id {
            return Err(EditMismatch::new(
                "ExternalScalarProvenanceChanged",
                target.entry_path.display().to_string(),
            ));
        }
        match probe {
            MetaProbeKind::Size { len } => {
                let Some((actual_len, _)) = cached.meta else {
                    return Err(EditMismatch::new(
                        "ExternalScalarMetadataMissing",
                        target.id.display().to_string(),
                    ));
                };
                if actual_len != *len {
                    return Err(EditMismatch::new(
                        "ExternalScalarSizeChanged",
                        target.id.display().to_string(),
                    ));
                }
            }
            MetaProbeKind::ModDate { mtime } => {
                let Some((_, actual_mtime)) = cached.meta else {
                    return Err(EditMismatch::new(
                        "ExternalScalarMetadataMissing",
                        target.id.display().to_string(),
                    ));
                };
                if actual_mtime != *mtime {
                    return Err(EditMismatch::new(
                        "ExternalScalarDateChanged",
                        target.id.display().to_string(),
                    ));
                }
            }
            MetaProbeKind::Unavailable => unreachable!("handled above"),
        }
        Ok(())
    }

    fn verify_external_file(
        &mut self,
        target: &'a TargetIdentity,
        missing_category: &'static str,
    ) -> Result<&mut VerifiedExternalFile, EditMismatch> {
        use std::collections::hash_map::Entry;
        use std::io::Read as _;
        use std::os::unix::fs::MetadataExt;

        let path = target.id.as_path();
        match self.file_cache.entry(path) {
            Entry::Occupied(occupied) => {
                let file = occupied.into_mut();
                check_target_identity_fields(target, file.dev_ino, file.nlink)?;
                Ok(file)
            }
            Entry::Vacant(vacant) => {
                let mut f = match std::fs::File::open(path) {
                    Ok(f) => f,
                    Err(open_error) => {
                        validate_external_identity(target)?;
                        return Err(EditMismatch::new(
                            missing_category,
                            format!("{}: {open_error}", path.display()),
                        ));
                    }
                };
                let meta = f.metadata().map_err(|error| {
                    EditMismatch::new(
                        "ExternalIdentityMissing",
                        format!("{}: {error}", path.display()),
                    )
                })?;
                let dev_ino = (meta.dev(), meta.ino());
                let nlink = meta.nlink();
                check_target_identity_fields(target, dev_ino, nlink)?;
                let cap = usize::try_from(meta.len())
                    .unwrap_or(0)
                    .min(64 * 1024 * 1024);
                let mut data = Vec::with_capacity(cap);
                f.read_to_end(&mut data).map_err(|error| {
                    EditMismatch::new(missing_category, format!("{}: {error}", path.display()))
                })?;
                let raw_sha256 = crate::checkpoint::sha256(&data);
                let len = data.len();
                let keep_bytes_for_range = self.needs_range_bytes.contains(path);
                let keep_bytes = keep_bytes_for_range || self.needs_source_lines.contains(path);
                Ok(vacant.insert(VerifiedExternalFile {
                    dev_ino,
                    nlink,
                    len,
                    raw_sha256,
                    identity_lines: None,
                    bytes: keep_bytes.then_some(data),
                    keep_bytes_for_range,
                }))
            }
        }
    }
}

/// Validate every external observation in a readset against the current
/// filesystem and the fresh resolver view.  Main-source edits are deliberately
/// excluded here; the guard binds the admitted main bytes separately.
pub(crate) fn validate_readset(
    readset: &EditReadset,
    main: &MainSourceBaseline,
) -> Result<(), EditMismatch> {
    validate_readset_with_child(readset, main, None)
}

fn validate_readset_with_child(
    readset: &EditReadset,
    main: &MainSourceBaseline,
    child: Option<&AdmittedChildEdit>,
) -> Result<(), EditMismatch> {
    let mut cache = ValidationCache::new(
        readset,
        readset.resolver.fresh_readonly_validation_view(),
    );
    validate_readset_with_cache(readset, main, child, &mut cache)
}

fn validate_readset_with_cache<'a>(
    readset: &'a EditReadset,
    main: &MainSourceBaseline,
    child: Option<&AdmittedChildEdit>,
    cache: &mut ValidationCache<'a>,
) -> Result<(), EditMismatch> {
    readset.validate_policy()?;
    revalidate_resolver(readset)?;
    if readset.inherited_late_lookups.len() > MAX_LATE_LOOKUPS
        || readset
            .inherited_late_lookups
            .iter()
            .fold(0usize, |n, lookup| n.saturating_add(lookup.request.len()))
            > MAX_LATE_LOOKUP_BYTES
    {
        return Err(EditMismatch::new(
            "InheritedLateLookupOverflow",
            "inherited lookup budget exceeded",
        ));
    }
    for lookup in readset.inherited_late_lookups.iter() {
        validate_late_lookup(readset, cache, lookup)?;
    }
    for event in readset.observations.iter() {
        match event {
            Observation::SourceOpen {
                file_index,
                target,
                origin,
                raw_sha256,
                translated_lines_sha256: lines_sha,
                line_count,
                ..
            } => {
                if *file_index == 0 {
                    continue;
                }
                match origin {
                    SourceOrigin::Disk => {}
                    SourceOrigin::SourceOverlay => {
                        return Err(EditMismatch::new(
                            "UnsupportedSourceOverlay",
                            target.entry_path.display().to_string(),
                        ));
                    }
                    SourceOrigin::OutputOverlay => continue,
                }
                let file = cache.verify_external_file(target, "ExternalSourceMissing")?;
                if file.raw_sha256 != *raw_sha256 {
                    return Err(EditMismatch::new(
                        "ExternalSourceChanged",
                        target.id.display().to_string(),
                    ));
                }
                let (actual_count, actual_sha) = file.identity_lines(&readset.identity_lines_cache);
                if actual_count != *line_count || actual_sha != *lines_sha {
                    return Err(EditMismatch::new(
                        "ExternalSourceLinesChanged",
                        target.id.display().to_string(),
                    ));
                }
            }
            Observation::Read {
                target,
                mode,
                result_sha256,
                whole_sha256,
                phase: ReadPhase::ExternalInputBaseline,
                ..
            } => {
                let file = cache.verify_external_file(target, "ExternalReadMissing")?;
                let actual_whole_sha256 = file.raw_sha256;
                if actual_whole_sha256 != *whole_sha256 {
                    return Err(EditMismatch::new(
                        "ExternalInputChanged",
                        target.id.display().to_string(),
                    ));
                }
                let actual_result_sha256 = match mode {
                    ReadMode::Range {
                        offset,
                        requested,
                        returned,
                    } => {
                        let start = (*offset).min(file.len);
                        let end = start.saturating_add(*requested).min(file.len);
                        if end.saturating_sub(start) != *returned {
                            return Err(EditMismatch::new(
                                "ExternalRangeShapeChanged",
                                target.id.display().to_string(),
                            ));
                        }
                        if start == 0 && end == file.len {
                            actual_whole_sha256
                        } else {
                            let data = file
                                .bytes
                                .as_deref()
                                .expect("pre-scanned partial Range file retained raw bytes");
                            crate::checkpoint::sha256(&data[start..end])
                        }
                    }
                    _ => actual_whole_sha256,
                };
                if actual_result_sha256 != *result_sha256 {
                    return Err(EditMismatch::new(
                        "ExternalReadResultChanged",
                        target.id.display().to_string(),
                    ));
                }
            }
            Observation::Stat {
                target,
                len,
                mtime,
                inode,
                nlink,
                phase: ReadPhase::ExternalInputBaseline,
                ..
            } => {
                let meta = std::fs::metadata(&target.id).map_err(|error| {
                    EditMismatch::new(
                        "ExternalStatMissing",
                        format!("{}: {error}", target.id.display()),
                    )
                })?;
                use std::os::unix::fs::MetadataExt;
                let observed_mtime = meta
                    .modified()
                    .ok()
                    .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
                    .map(|duration| duration.as_secs() as i64);
                if meta.len() != *len
                    || observed_mtime != *mtime
                    || Some((meta.dev(), meta.ino())) != *inode
                    || Some(meta.nlink()) != *nlink
                {
                    return Err(EditMismatch::new(
                        "ExternalMetadataChanged",
                        target.id.display().to_string(),
                    ));
                }
            }
            Observation::MetaProbe {
                target,
                probe,
                phase,
                ..
            } => {
                if matches!(probe, MetaProbeKind::Unavailable) {
                    return Err(EditMismatch::new(
                        "ExternalScalarMetadataUnavailable",
                        target.entry_path.display().to_string(),
                    ));
                }
                if matches!(phase, ReadPhase::ExternalInputBaseline) {
                    cache.validate_scalar_probe(target, probe)?;
                }
                // Source-overlay/owned-output scalar views are internal and
                // retain their event-time phase/generation; no durable replay.
            }
            Observation::OpenInput {
                target,
                bytes_sha256,
                phase: ReadPhase::ExternalInputBaseline,
                ..
            } => {
                let file = cache.verify_external_file(target, "ExternalInputMissing")?;
                if file.raw_sha256 != *bytes_sha256 {
                    return Err(EditMismatch::new(
                        "ExternalInputChanged",
                        target.id.display().to_string(),
                    ));
                }
            }
            Observation::Lookup {
                request,
                format,
                origin,
                target,
                absence,
                ..
            } => {
                let _ = validate_lookup_observation(
                    readset,
                    cache,
                    request,
                    *format,
                    *origin,
                    target.as_ref(),
                    *absence,
                    "LookupPathChanged",
                )?;
            }
            Observation::OutputVersion { .. } | Observation::OutputWrite { .. } => {
                // Attempt-owned outputs are internal versions; they are not
                // external baselines and are intentionally not compared to
                // durable disk.
            }
            Observation::LedgerOverflow { .. } => {
                return Err(EditMismatch::new(
                    "LedgerOverflow",
                    "captured observation ledger overflowed",
                ));
            }
            Observation::Read { .. } | Observation::Stat { .. } | Observation::OpenInput { .. } => {
                // Source-overlay and owned-output versions are internal.
            }
        }
    }
    revalidate_local(readset, main, child)?;
    Ok(())
}

fn scalar_target_matches(recorded: &TargetIdentity, current: &Target) -> bool {
    recorded.id == current.id
        && recorded.entry_path == current.entry_path
        && recorded.symlink == current.symlink
}

/// Selected-field replay for a producer-typed scalar probe.  Only the actual
/// primitive result is compared; real reads/import/full-stat keep their own
/// identity checks and the local world is validated separately.
pub(crate) fn validate_scalar_probe(
    target: &TargetIdentity,
    probe: &MetaProbeKind,
) -> Result<(), EditMismatch> {
    let entry_meta = std::fs::symlink_metadata(&target.entry_path);
    if matches!(probe, MetaProbeKind::Unavailable) {
        if let Ok(entry_meta) = &entry_meta {
            let current_symlink = if entry_meta.file_type().is_symlink() {
                Some(std::fs::read_link(&target.entry_path).map_err(|error| {
                    EditMismatch::new(
                        "ExternalScalarProvenanceChanged",
                        format!("{}: {error}", target.entry_path.display()),
                    )
                })?)
            } else {
                None
            };
            if current_symlink != target.symlink {
                return Err(EditMismatch::new(
                    "ExternalScalarProvenanceChanged",
                    target.entry_path.display().to_string(),
                ));
            }
        } else if target.symlink.is_some() {
            return Err(EditMismatch::new(
                "ExternalScalarProvenanceChanged",
                target.entry_path.display().to_string(),
            ));
        }
        if std::fs::metadata(&target.id).is_ok() {
            return Err(EditMismatch::new(
                "ExternalScalarMetadataRecovered",
                target.id.display().to_string(),
            ));
        }
        return Ok(());
    }
    let entry_meta = entry_meta.map_err(|error| {
        EditMismatch::new(
            "ExternalScalarEntryMissing",
            format!("{}: {error}", target.entry_path.display()),
        )
    })?;
    let current_symlink = if entry_meta.file_type().is_symlink() {
        Some(std::fs::read_link(&target.entry_path).map_err(|error| {
            EditMismatch::new(
                "ExternalScalarProvenanceChanged",
                format!("{}: {error}", target.entry_path.display()),
            )
        })?)
    } else {
        None
    };
    if current_symlink != target.symlink {
        return Err(EditMismatch::new(
            "ExternalScalarProvenanceChanged",
            target.entry_path.display().to_string(),
        ));
    }
    // Fresh full canonical resolution binds ancestor and leaf symlinks, even
    // when the final entry itself is a symlink.  read_link text alone is not
    // enough.
    {
        let canonical = std::fs::canonicalize(&target.entry_path).map_err(|error| {
            EditMismatch::new(
                "ExternalScalarProvenanceChanged",
                format!("{}: {error}", target.entry_path.display()),
            )
        })?;
        if canonical != target.id {
            return Err(EditMismatch::new(
                "ExternalScalarProvenanceChanged",
                target.entry_path.display().to_string(),
            ));
        }
    }
    let meta = std::fs::metadata(&target.id);
    match probe {
        MetaProbeKind::Size { len } => {
            let meta = meta.map_err(|error| {
                EditMismatch::new(
                    "ExternalScalarMetadataMissing",
                    format!("{}: {error}", target.id.display()),
                )
            })?;
            if meta.len() != *len {
                return Err(EditMismatch::new(
                    "ExternalScalarSizeChanged",
                    target.id.display().to_string(),
                ));
            }
        }
        MetaProbeKind::ModDate { mtime } => {
            let meta = meta.map_err(|error| {
                EditMismatch::new(
                    "ExternalScalarMetadataMissing",
                    format!("{}: {error}", target.id.display()),
                )
            })?;
            let current_mtime = meta
                .modified()
                .ok()
                .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|duration| duration.as_secs() as i64);
            if current_mtime != *mtime {
                return Err(EditMismatch::new(
                    "ExternalScalarDateChanged",
                    target.id.display().to_string(),
                ));
            }
        }
        MetaProbeKind::Unavailable => {
            if meta.is_ok() {
                return Err(EditMismatch::new(
                    "ExternalScalarMetadataRecovered",
                    target.id.display().to_string(),
                ));
            }
        }
    }
    Ok(())
}

fn extract_len_mtime(meta: &std::fs::Metadata) -> (u64, Option<i64>) {
    let mtime = meta
        .modified()
        .ok()
        .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|duration| duration.as_secs() as i64);
    (meta.len(), mtime)
}

fn check_target_identity_fields(
    target: &TargetIdentity,
    dev_ino: (u64, u64),
    nlink: u64,
) -> Result<(), EditMismatch> {
    if let Some(expected) = target.inode {
        if dev_ino != expected {
            return Err(EditMismatch::new(
                "TargetIdentityChanged",
                target.id.display().to_string(),
            ));
        }
    }
    if let Some(expected) = target.nlink {
        if nlink != expected {
            return Err(EditMismatch::new(
                "TargetIdentityChanged",
                target.id.display().to_string(),
            ));
        }
    }
    Ok(())
}

fn validate_external_identity(target: &TargetIdentity) -> Result<(), EditMismatch> {
    use std::os::unix::fs::MetadataExt;
    let meta = std::fs::metadata(&target.id).map_err(|error| {
        EditMismatch::new(
            "ExternalIdentityMissing",
            format!("{}: {error}", target.id.display()),
        )
    })?;
    check_target_identity_fields(target, (meta.dev(), meta.ino()), meta.nlink())
}

/// Replay FileLayer's external lookup policy without any lossy conversion.
/// UTF-8 requests use configured search precedence; byte-only requests use
/// exact-local then local suffix variants, and never enter Kpse's text path.
fn resolve_external_lookup_with_local_hint(
    readset: &EditReadset,
    view: &Kpse,
    request: &[u8],
    format: Format,
    check_local: bool,
) -> Option<(PathBuf, LookupVia)> {
    use std::os::unix::ffi::OsStrExt;
    if check_local {
        let local = readset
            .cwd
            .join(Path::new(std::ffi::OsStr::from_bytes(request)));
        if crate::host::readable_input(&local) {
            return Some((local, LookupVia::Local));
        }
    }
    if std::str::from_utf8(request).is_err() {
        for variant in crate::host::byte_name_variants(request, format) {
            let path = readset
                .cwd
                .join(Path::new(std::ffi::OsStr::from_bytes(&variant)));
            if crate::host::readable_input(&path) {
                return Some((path, LookupVia::Local));
            }
        }
        return None;
    }
    let (path, origin) = view.find_with_origin(request, format)?;
    let path = if path.is_absolute() {
        path
    } else {
        readset.cwd.join(path)
    };
    if !crate::host::readable_input(&path) {
        return None;
    }
    let origin = match origin {
        pdflatex_rs_kpse::SearchOrigin::Direct => LookupVia::Direct,
        pdflatex_rs_kpse::SearchOrigin::Database => LookupVia::Database,
        pdflatex_rs_kpse::SearchOrigin::Disk => LookupVia::Disk,
    };
    Some((path, origin))
}

fn validate_lookup_observation<'a, 'c>(
    readset: &EditReadset,
    cache: &'c mut ValidationCache<'a>,
    request: &'a [u8],
    format: Format,
    origin: Option<LookupVia>,
    target: Option<&TargetIdentity>,
    absence: bool,
    identity_mismatch_category: &'static str,
) -> Result<Option<&'c ResolvedLookup>, EditMismatch> {
    if origin == Some(LookupVia::Overlay) {
        return Ok(None);
    }
    let found = cache.resolve_lookup(readset, request, format);
    if absence {
        return if found.is_none() {
            Ok(None)
        } else {
            Err(EditMismatch::new(
                "AbsenceBecamePresent",
                String::from_utf8_lossy(request).into_owned(),
            ))
        };
    }
    let Some(resolved) = found else {
        return Err(EditMismatch::new(
            "LookupBecameAbsent",
            String::from_utf8_lossy(request).into_owned(),
        ));
    };
    let canonical = resolved.canonical.as_deref().unwrap_or(&resolved.entry);
    if target.is_some_and(|target| target.id != canonical) || origin != Some(resolved.via) {
        return Err(EditMismatch::new(
            "LookupPathChanged",
            String::from_utf8_lossy(request).into_owned(),
        ));
    }
    if let Some(target) = target {
        if resolved.entry != target.entry_path || resolved.symlink != target.symlink {
            return Err(EditMismatch::new(
                identity_mismatch_category,
                target.entry_path.display().to_string(),
            ));
        }
    }
    Ok(Some(resolved))
}

fn validate_late_lookup<'a>(
    readset: &EditReadset,
    cache: &mut ValidationCache<'a>,
    lookup: &'a LateLookup,
) -> Result<(), EditMismatch> {
    let selected = validate_lookup_observation(
        readset,
        cache,
        &lookup.request,
        lookup.format,
        lookup.origin,
        lookup.target.as_ref(),
        lookup.absence,
        "LateLookupIdentityChanged",
    )?;
    let Some(target) = &lookup.target else {
        return Ok(());
    };
    let Some(resolved) = selected else {
        return Err(EditMismatch::new(
            "LookupBecameAbsent",
            target.entry_path.display().to_string(),
        ));
    };
    if resolved.entry != target.entry_path
        || Some(resolved.via) != lookup.origin
        || resolved.canonical.as_ref() != Some(&target.id)
        || resolved.symlink != target.symlink
    {
        return Err(EditMismatch::new(
            "LateLookupIdentityChanged",
            target.entry_path.display().to_string(),
        ));
    }
    validate_external_identity(target)
}

fn revalidate_local(
    readset: &EditReadset,
    main: &MainSourceBaseline,
    child: Option<&AdmittedChildEdit>,
) -> Result<(), EditMismatch> {
    if let Some(world) = &readset.expected_world {
        world
            .validate_current_with_child(&main.canonical, child)
            .map_err(|error| {
                EditMismatch::new("LocalBaselineChanged", format!("derived world: {error}"))
            })?;
        return Ok(());
    }
    let expected = &readset.local_baseline;
    if !expected.edit_available() {
        return Err(EditMismatch::new(
            "LocalBaselineUnavailable",
            "captured local baseline overflowed",
        ));
    }
    if let Some(child) = child {
        let world = ExpectedLocalWorld::from_captured(expected)
            .map_err(|error| EditMismatch::new("LocalBaselineUnavailable", format!("{error}")))?;
        world
            .validate_current_with_child(&main.canonical, Some(child))
            .map_err(|error| EditMismatch::new("LocalBaselineChanged", format!("{error}")))?;
        return Ok(());
    }
    let current = LocalBaselineFingerprint::capture(&expected.roots, expected.caps);
    if !current.edit_available() {
        return Err(EditMismatch::new(
            "LocalBaselineUnavailable",
            "current local baseline overflowed",
        ));
    }
    let filter =
        |entry: &super::observation::LocalEntry| entry.root.join(&entry.rel_path) != main.canonical;
    let expected_entries: Vec<_> = expected
        .entries
        .iter()
        .filter(|entry| filter(entry))
        .collect();
    let current_entries: Vec<_> = current
        .entries
        .iter()
        .filter(|entry| filter(entry))
        .collect();
    if expected_entries.len() != current_entries.len() {
        return Err(EditMismatch::new(
            "LocalBaselineChanged",
            "entry count changed",
        ));
    }
    for (expected, current) in expected_entries.iter().zip(current_entries.iter()) {
        if expected.rel_path != current.rel_path
            || expected.kind != current.kind
            || expected.len != current.len
            || expected.mtime != current.mtime
            || expected.inode != current.inode
            || expected.nlink != current.nlink
            || expected.symlink != current.symlink
            || expected.sha256 != current.sha256
        {
            return Err(EditMismatch::new(
                "LocalBaselineChanged",
                expected.rel_path.display().to_string(),
            ));
        }
    }
    Ok(())
}

fn revalidate_resolver(readset: &EditReadset) -> Result<(), EditMismatch> {
    let baseline = &readset.resolver_baseline;
    for file in &baseline.config_files {
        let bytes = std::fs::read(&file.path).map_err(|error| {
            EditMismatch::new(
                "ResolverConfigMissing",
                format!("{}: {error}", file.path.display()),
            )
        })?;
        if crate::checkpoint::sha256(&bytes) != file.sha256 {
            return Err(EditMismatch::new(
                "ResolverConfigChanged",
                file.path.display().to_string(),
            ));
        }
    }
    for db in &baseline.databases {
        let ls_r = db.root.join("ls-R");
        if db.loaded {
            let bytes = std::fs::read(&ls_r).map_err(|error| {
                EditMismatch::new(
                    "ResolverDatabaseMissing",
                    format!("{}: {error}", ls_r.display()),
                )
            })?;
            if Some(crate::checkpoint::sha256(&bytes)) != db.ls_r_sha256 {
                return Err(EditMismatch::new(
                    "ResolverDatabaseChanged",
                    ls_r.display().to_string(),
                ));
            }
            let aliases = db.root.join("aliases");
            match db.aliases_sha256 {
                Some(expected) => {
                    let bytes = std::fs::read(&aliases).map_err(|error| {
                        EditMismatch::new(
                            "ResolverAliasesMissing",
                            format!("{}: {error}", aliases.display()),
                        )
                    })?;
                    if crate::checkpoint::sha256(&bytes) != expected {
                        return Err(EditMismatch::new(
                            "ResolverAliasesChanged",
                            aliases.display().to_string(),
                        ));
                    }
                }
                None => {
                    if aliases.exists() {
                        return Err(EditMismatch::new(
                            "ResolverAliasesAppeared",
                            aliases.display().to_string(),
                        ));
                    }
                }
            }
        } else if ls_r.exists() {
            return Err(EditMismatch::new(
                "ResolverDatabaseAppeared",
                ls_r.display().to_string(),
            ));
        }
    }
    Ok(())
}

pub(crate) fn env_matches(session: &Session, baseline: &ResolverBaselineIdentity) -> bool {
    env_sha256(&session.env.vars) == baseline.env_sha256
}

/// Compare the captured main prefix/cursor/pending token with the live VM.
pub(crate) fn main_prefix_matches(
    vm: &crate::Vm,
    source: &MainSourceBaseline,
    prefix: &MainPrefixIdentity,
) -> Result<(), EditAdmissionError> {
    if vm.done || vm.fatal || vm.pdf_aborted {
        return Err(EditAdmissionError::SnapshotChanged(
            "captured VM is not live".into(),
        ));
    }
    let file = vm
        .files
        .get(source.file_index)
        .ok_or_else(|| EditAdmissionError::SnapshotChanged("main FileData index missing".into()))?;
    if file.next != prefix.next_line || file.lines.len() != prefix.line_count {
        return Err(EditAdmissionError::PrefixOrBufferedLineChanged);
    }
    if translated_lines_sha256(&file.lines) != source.translated_lines_sha256 {
        return Err(EditAdmissionError::PrefixOrBufferedLineChanged);
    }
    if translated_lines_sha256(&file.lines[..prefix.next_line]) != prefix.translated_prefix_sha256 {
        return Err(EditAdmissionError::PrefixOrBufferedLineChanged);
    }
    let elc = vm.eqtb.int_par(crate::eqtb::END_LINE_CHAR_CODE);
    if elc != prefix.end_line_char || !(0..=255).contains(&elc) {
        return Err(EditAdmissionError::EndLineCharChanged);
    }
    if vm.first != prefix.buffer_first || vm.in_open != prefix.in_open {
        return Err(EditAdmissionError::BufferedLineChanged);
    }
    let level = vm
        .input_stack
        .get(prefix.file_level_index)
        .ok_or_else(|| EditAdmissionError::SnapshotChanged("input level missing".into()))?;
    if !matches!(level.name, crate::InputName::File(file_index) if file_index as usize == source.file_index)
        || level.state != prefix.file_level_state
        || level.start != prefix.buffer_start
        || level.loc != prefix.buffer_loc
        || level.limit != prefix.buffer_limit
        || level.line as usize != prefix.next_line
        || vm.input_stack.len() != prefix.input_stack_len
    {
        return Err(EditAdmissionError::BufferedLineChanged);
    }
    if prefix.buffer_limit < prefix.buffer_start
        || prefix.buffer_limit >= vm.buffer.len()
        || prefix.buffer_loc < prefix.buffer_start
        || prefix.buffer_loc > prefix.buffer_limit + 1
    {
        return Err(EditAdmissionError::BufferedLineChanged);
    }
    if vm.buffer[prefix.buffer_limit] != elc as u8 {
        return Err(EditAdmissionError::EndLineCharChanged);
    }
    let buffer = &vm.buffer[prefix.buffer_start..=prefix.buffer_limit];
    if crate::checkpoint::sha256(buffer) != prefix.buffer_sha256 {
        return Err(EditAdmissionError::BufferedLineChanged);
    }
    let current_line = &file.lines[prefix.next_line - 1];
    if current_line.len() + prefix.buffer_start != prefix.buffer_limit {
        return Err(EditAdmissionError::BufferedLineChanged);
    }
    if vm.after_token != prefix.after_token
        || vm.reswitch != prefix.reswitch
        || vm.cur_cmd != prefix.cur_cmd
        || vm.cur_chr != prefix.cur_chr
        || vm.cur_tok != prefix.cur_tok
    {
        return Err(EditAdmissionError::SnapshotChanged(
            "pending control token/cursor changed".into(),
        ));
    }
    Ok(())
}

/// Capture only the actual main-source identity from the live observation
/// ledger.  Unlike [`capture_edit_baseline`] this does not require a paused
/// cursor or unread suffix, so commit-time source binding works after the
/// attempt has finished.
pub(crate) fn capture_main_source_baseline(
    vm: &crate::Vm,
) -> Result<MainSourceBaseline, EditUnavailableReason> {
    let ledger = vm
        .host
        .observation_ledger()
        .ok_or(EditUnavailableReason::ObservationDisabled)?;
    if !ledger.enabled() {
        return Err(EditUnavailableReason::ObservationDisabled);
    }
    let mut receipts = ledger.entries().iter().filter_map(|event| match event {
        Observation::SourceOpen {
            file_index,
            target,
            origin,
            raw_len,
            raw_sha256,
            xord_sha256,
            translated_lines_sha256,
            line_count,
            seq,
        } if *file_index == 0 => Some((
            *seq,
            target.clone(),
            *origin,
            *raw_len,
            *raw_sha256,
            *xord_sha256,
            *translated_lines_sha256,
            *line_count,
        )),
        _ => None,
    });
    let Some((
        open_seq,
        target,
        origin,
        raw_len,
        raw_sha256,
        xord_sha256,
        translated_lines_sha256,
        line_count,
    )) = receipts.next()
    else {
        return Err(EditUnavailableReason::NoSourceReceipt);
    };
    if receipts.next().is_some() {
        return Err(EditUnavailableReason::MultipleSourceReceipts);
    }
    let identity: [u8; 256] = std::array::from_fn(|i| i as u8);
    if vm.host.xord != identity || crate::checkpoint::sha256(&identity) != xord_sha256 {
        return Err(EditUnavailableReason::NonIdentityXord);
    }
    let origin = match origin {
        SourceOrigin::Disk => MainSourceOrigin::Disk,
        SourceOrigin::SourceOverlay => MainSourceOrigin::SourceOverlay,
        SourceOrigin::OutputOverlay => return Err(EditUnavailableReason::MainSourceAliased),
    };
    let actual_bytes = match origin {
        MainSourceOrigin::Disk => std::fs::read(&target.id)
            .map_err(|_| EditUnavailableReason::SourceChangedBeforeCapture)?,
        MainSourceOrigin::SourceOverlay => vm
            .host
            .source_overlay_bytes(&target.id)
            .ok_or(EditUnavailableReason::SourceChangedBeforeCapture)?,
    };
    if actual_bytes.len() as u64 != raw_len
        || crate::checkpoint::sha256(&actual_bytes) != raw_sha256
    {
        return Err(EditUnavailableReason::SourceChangedBeforeCapture);
    }
    Ok(MainSourceBaseline {
        file_index: 0,
        canonical: target.id,
        entry_path: target.entry_path,
        symlink: target.symlink,
        inode_at_open: target.inode,
        nlink_at_open: target.nlink,
        open_seq,
        origin,
        raw_len,
        raw_sha256,
        translated_lines_sha256,
        line_count,
        xord_sha256,
    })
}

/// Capture a read-only derived source baseline from an already-admitted edited
/// branch.  The original physical `SourceOpen` remains the ledger truth; this
/// function only proves that the branch's current full line bank and prefix are
/// the original open plus the guard-bound admitted edit.  It never appends a
/// `SourceOpen`, rewrites the parent baseline or adopts arbitrary disk bytes.
pub(crate) fn capture_derived_edit_baseline(
    vm: &crate::Vm,
    ticket: &ContinuityTicket,
) -> Result<DerivedSourceBaseline, EditUnavailableReason> {
    // The accepted g0 test keeps its two-argument call shape.  The witness is
    // rebuilt from the actual guard source and then rechecked below against the
    // one original receipt and the ticket generation.
    let witness = {
        let layer = vm
            .host
            .attempt_layer()
            .ok_or(EditUnavailableReason::DerivedGuardMissing)?;
        let guard = layer
            .edit_guard()
            .ok_or(EditUnavailableReason::DerivedGuardMissing)?;
        SourceRevisionWitness::original(&guard.source)
    };
    capture_derived_edit_baseline_with_parent(vm, ticket, &witness)
}

pub(crate) fn capture_derived_edit_baseline_with_parent(
    vm: &crate::Vm,
    ticket: &ContinuityTicket,
    parent_revision: &SourceRevisionWitness,
) -> Result<DerivedSourceBaseline, EditUnavailableReason> {
    let layer = vm
        .host
        .attempt_layer()
        .ok_or(EditUnavailableReason::DerivedGuardMissing)?;
    let guard = layer
        .edit_guard()
        .ok_or(EditUnavailableReason::DerivedGuardMissing)?;
    if let Some(mismatch) = guard.poisoned() {
        return Err(EditUnavailableReason::DerivedGuardPoisoned(format!(
            "{}: {}",
            mismatch.category, mismatch.detail
        )));
    }
    parent_revision
        .validate()
        .map_err(|_| EditUnavailableReason::SourceRevisionMismatch)?;
    if ticket.generation() != parent_revision.generation
        || !parent_revision.matches_source(&guard.source)
    {
        return Err(EditUnavailableReason::SourceRevisionMismatch);
    }
    ticket
        .handle()
        .borrow()
        .check_publication(ticket)
        .map_err(|_| EditUnavailableReason::SourceRevisionMismatch)?;
    if ticket.source_sha256() != Some(guard.admitted_raw_sha256) {
        return Err(EditUnavailableReason::SourceRevisionMismatch);
    }
    verify_source_request(
        ticket.key(),
        ticket.requested_source(),
        &guard.source,
        &vm.job_name,
        guard.admitted_raw_sha256,
    )
    .map_err(|_| EditUnavailableReason::SourceRevisionMismatch)?;
    let request_epoch = ticket.request_epoch();
    let ledger = vm
        .host
        .observation_ledger()
        .ok_or(EditUnavailableReason::ObservationDisabled)?;
    if !ledger.enabled() {
        return Err(EditUnavailableReason::ObservationDisabled);
    }
    if !ledger
        .local_baseline()
        .is_some_and(|local| local.edit_available())
    {
        return Err(EditUnavailableReason::LocalBaselineUnavailable);
    }
    if ledger.resolver_baseline().is_none() {
        return Err(EditUnavailableReason::ResolverBaselineUnavailable);
    }
    if !ledger.edit_admission_available() {
        return Err(EditUnavailableReason::ObservationLedgerUnavailable);
    }

    let mut receipts = ledger.entries().iter().filter_map(|event| match event {
        Observation::SourceOpen {
            file_index,
            target,
            origin,
            raw_len,
            raw_sha256,
            xord_sha256,
            translated_lines_sha256,
            line_count,
            seq,
        } if *file_index == 0 => Some((
            *seq,
            target.clone(),
            *origin,
            *raw_len,
            *raw_sha256,
            *xord_sha256,
            *translated_lines_sha256,
            *line_count,
        )),
        _ => None,
    });
    let Some((
        open_seq,
        target,
        receipt_origin,
        receipt_raw_len,
        receipt_raw_sha256,
        receipt_xord_sha256,
        receipt_lines_sha256,
        receipt_line_count,
    )) = receipts.next()
    else {
        return Err(EditUnavailableReason::NoSourceReceipt);
    };
    if receipts.next().is_some() {
        return Err(EditUnavailableReason::MultipleSourceReceipts);
    }

    let parent = &guard.source;
    let receipt_origin = match receipt_origin {
        SourceOrigin::Disk => MainSourceOrigin::Disk,
        SourceOrigin::SourceOverlay => MainSourceOrigin::SourceOverlay,
        SourceOrigin::OutputOverlay => {
            return Err(EditUnavailableReason::MainSourceAliased);
        }
    };
    if parent_revision.generation == 0 {
        // Accepted g0 equivalence: the guard source is the original baseline
        // and every receipt value/refusal stays exactly as before.
        if !matches!(
            parent_revision.provenance,
            SourceRevisionProvenance::OriginalOpen { .. }
        ) || parent.open_seq != open_seq
            || parent.canonical != target.id
            || parent.raw_len != receipt_raw_len
            || parent.raw_sha256 != receipt_raw_sha256
            || parent.xord_sha256 != receipt_xord_sha256
            || parent.origin != receipt_origin
            || parent.translated_lines_sha256 != receipt_lines_sha256
            || parent.line_count != receipt_line_count
        {
            return Err(EditUnavailableReason::SourceRevisionMismatch);
        }
    } else {
        // At g>=1 the physical receipt is still the immutable original open,
        // while the selected parent's current raw/line facts come from the
        // checked revision witness, not from the original raw.
        let (anchor_open, anchor_raw_len, anchor_raw_sha, anchor_lines, anchor_count, anchor_xord) =
            parent_revision.anchor();
        if !matches!(
            parent_revision.provenance,
            SourceRevisionProvenance::DerivedFromEdit { .. }
        ) || parent.canonical != target.id
            || parent.origin != receipt_origin
            || parent.open_seq != open_seq
            || anchor_open != open_seq
            || anchor_raw_len != receipt_raw_len
            || anchor_raw_sha != receipt_raw_sha256
            || anchor_lines != receipt_lines_sha256
            || anchor_count != receipt_line_count
            || anchor_xord != receipt_xord_sha256
            || parent_revision.current_raw() != (parent.raw_len, parent.raw_sha256)
            || parent_revision.current_line_facts()
                != (parent.translated_lines_sha256, parent.line_count)
        {
            return Err(EditUnavailableReason::SourceRevisionMismatch);
        }
    }

    if parent.origin != MainSourceOrigin::Disk {
        return Err(EditUnavailableReason::Unsupported(
            "staged refresh first slice supports disk main sources only".into(),
        ));
    }

    let identity: [u8; 256] = std::array::from_fn(|i| i as u8);
    if vm.host.xord != identity || crate::checkpoint::sha256(&identity) != parent.xord_sha256 {
        return Err(EditUnavailableReason::NonIdentityXord);
    }

    let (actual_bytes, current_inode) = match parent.origin {
        MainSourceOrigin::Disk => {
            use std::os::unix::fs::MetadataExt;
            let canonical = std::fs::canonicalize(&parent.entry_path)
                .map_err(|_| EditUnavailableReason::SourceChangedBeforeCapture)?;
            if canonical != parent.canonical {
                return Err(EditUnavailableReason::SourceIdentityChanged(
                    "captured path resolves to a different canonical target".into(),
                ));
            }
            let meta = std::fs::metadata(&parent.canonical)
                .map_err(|_| EditUnavailableReason::SourceChangedBeforeCapture)?;
            if !meta.is_file() || meta.nlink() != 1 {
                return Err(EditUnavailableReason::MainSourceAliased);
            }
            let bytes = std::fs::read(&parent.entry_path)
                .map_err(|_| EditUnavailableReason::SourceChangedBeforeCapture)?;
            (bytes, Some((meta.dev(), meta.ino())))
        }
        MainSourceOrigin::SourceOverlay => {
            let bytes = vm
                .host
                .source_overlay_bytes(&parent.canonical)
                .ok_or(EditUnavailableReason::SourceChangedBeforeCapture)?;
            (bytes, None)
        }
    };
    if actual_bytes.len() as u64 != guard.admitted_raw_len
        || crate::checkpoint::sha256(&actual_bytes) != guard.admitted_raw_sha256
    {
        return Err(EditUnavailableReason::SourceChangedBeforeCapture);
    }

    let lines = crate::host::split_lines(&actual_bytes, true, &identity);
    let Some(file) = vm.files.first() else {
        return Err(EditUnavailableReason::NoSourceReceipt);
    };
    if file.next == 0 || file.next >= lines.len() {
        return Err(EditUnavailableReason::NoUnreadSuffix);
    }
    if file.lines != lines {
        return Err(EditUnavailableReason::SourceLineBankChanged);
    }
    let (prefix, reason) = capture_prefix(vm, file.next, &actual_bytes, &lines);
    if let Some(reason) = reason {
        return Err(reason);
    }

    if ledger.entries().iter().any(|event| match event {
        Observation::OpenInput {
            target: observed, ..
        } => aliases(observed, &target),
        _ => false,
    }) {
        return Err(EditUnavailableReason::SecondMainSourceOccurrence);
    }
    if let Some(detail) = ledger.entries().iter().find_map(|event| match event {
        Observation::Read {
            target: observed,
            mode,
            ..
        } if aliases(observed, &target) => Some(match mode {
            ReadMode::Digest => "pdfmdfivesum file".to_string(),
            ReadMode::Range { .. } => "pdffiledump".to_string(),
            ReadMode::Whole => "whole-file read".to_string(),
            ReadMode::Source { .. } => "source read".to_string(),
        }),
        Observation::Stat {
            target: observed, ..
        }
        | Observation::MetaProbe {
            target: observed, ..
        } if aliases(observed, &target) => Some("file metadata utility".to_string()),
        _ => None,
    }) {
        return Err(EditUnavailableReason::MainSourceRawUtility(detail));
    }
    if vm.host.output_aliases(&target.id) || !main_is_unambiguous(ledger, &target) {
        return Err(EditUnavailableReason::MainSourceAliased);
    }
    if parent.origin == MainSourceOrigin::Disk && parent.nlink_at_open != Some(1) {
        return Err(EditUnavailableReason::MainSourceAliased);
    }
    guard_late_observation_closure(guard, ledger)?;

    let admitted_lines = translated_lines_sha256(&lines);
    let source = MainSourceBaseline {
        raw_len: actual_bytes.len() as u64,
        raw_sha256: guard.admitted_raw_sha256,
        translated_lines_sha256: admitted_lines,
        line_count: lines.len(),
        ..parent.clone()
    };
    // The original anchor is copied unchanged from the checked selected-parent
    // witness; the immediate parent current facts are that witness's current
    // raw/line facts; the admitted facts are this branch's guard bytes and the
    // actual full translated line bank proven above.
    let (original_open_seq, original_raw_len, original_raw_sha256, original_lines, original_count, original_xord) =
        parent_revision.anchor();
    let provenance = SourceRevisionProvenance::DerivedFromEdit {
        original_open_seq,
        original_raw_len,
        original_raw_sha256,
        original_translated_lines_sha256: original_lines,
        original_line_count: original_count,
        original_xord_sha256: original_xord,
        parent_generation: parent_revision.generation,
        parent_raw_len: parent_revision.current_raw().0,
        parent_raw_sha256: parent_revision.current_raw().1,
        request_epoch,
        admitted_raw_len: guard.admitted_raw_len,
        admitted_raw_sha256: guard.admitted_raw_sha256,
        admitted_translated_lines_sha256: admitted_lines,
        admitted_line_count: lines.len(),
    };
    Ok(DerivedSourceBaseline {
        source,
        prefix,
        provenance,
        current_inode,
    })
}

/// Capture the immutable main-source edit baseline from the snapshot clone.
/// Any unsupported/ambiguous state is recorded as `Unavailable`; capture never
/// blocks ordinary snapshot continuation.
pub(crate) fn capture_edit_baseline(vm: &crate::Vm) -> EditSnapshotBaseline {
    let Some(ledger) = vm.host.observation_ledger() else {
        return EditSnapshotBaseline::Unavailable(EditUnavailableReason::ObservationDisabled);
    };
    if !ledger.enabled() {
        return EditSnapshotBaseline::Unavailable(EditUnavailableReason::ObservationDisabled);
    }
    if !ledger
        .local_baseline()
        .is_some_and(|local| local.edit_available())
    {
        return EditSnapshotBaseline::Unavailable(EditUnavailableReason::LocalBaselineUnavailable);
    }
    if ledger.resolver_baseline().is_none() {
        return EditSnapshotBaseline::Unavailable(
            EditUnavailableReason::ResolverBaselineUnavailable,
        );
    }
    if !ledger.edit_admission_available() {
        return EditSnapshotBaseline::Unavailable(
            EditUnavailableReason::ObservationLedgerUnavailable,
        );
    }
    let mut receipts = ledger
        .entries()
        .iter()
        .filter_map(|event| match event {
            Observation::SourceOpen {
                file_index,
                target,
                origin,
                raw_len,
                raw_sha256,
                xord_sha256,
                translated_lines_sha256: lines_sha,
                line_count,
                seq,
                ..
            } => Some((
                *seq,
                *file_index,
                target.clone(),
                *origin,
                *raw_len,
                *raw_sha256,
                *xord_sha256,
                *lines_sha,
                *line_count,
            )),
            _ => None,
        })
        .filter(|receipt| receipt.1 == 0);
    let Some(receipt) = receipts.next() else {
        return EditSnapshotBaseline::Unavailable(EditUnavailableReason::NoSourceReceipt);
    };
    if receipts.next().is_some() {
        return EditSnapshotBaseline::Unavailable(EditUnavailableReason::MultipleSourceReceipts);
    }
    let (
        open_seq,
        file_index,
        target,
        origin,
        raw_len,
        raw_sha256,
        xord_sha256,
        lines_sha,
        line_count,
    ) = receipt;
    let identity: [u8; 256] = std::array::from_fn(|i| i as u8);
    if vm.host.xord != identity || crate::checkpoint::sha256(&identity) != xord_sha256 {
        return EditSnapshotBaseline::Unavailable(EditUnavailableReason::NonIdentityXord);
    }
    let Some(file) = vm.files.first() else {
        return EditSnapshotBaseline::Unavailable(EditUnavailableReason::NoSourceReceipt);
    };
    if file.next == 0 || file.next >= file.lines.len() {
        return EditSnapshotBaseline::Unavailable(EditUnavailableReason::NoUnreadSuffix);
    }
    if file.lines.len() != line_count || translated_lines_sha256(&file.lines) != lines_sha {
        return EditSnapshotBaseline::Unavailable(
            EditUnavailableReason::SourceChangedBeforeCapture,
        );
    }
    let origin = match origin {
        SourceOrigin::Disk => MainSourceOrigin::Disk,
        SourceOrigin::SourceOverlay => MainSourceOrigin::SourceOverlay,
        SourceOrigin::OutputOverlay => {
            return EditSnapshotBaseline::Unavailable(EditUnavailableReason::MainSourceAliased);
        }
    };
    let actual_bytes = match origin {
        MainSourceOrigin::Disk => match std::fs::read(&target.id) {
            Ok(bytes) => bytes,
            Err(_) => {
                return EditSnapshotBaseline::Unavailable(
                    EditUnavailableReason::SourceChangedBeforeCapture,
                );
            }
        },
        MainSourceOrigin::SourceOverlay => match vm.host.source_overlay_bytes(&target.id) {
            Some(bytes) => bytes,
            None => {
                return EditSnapshotBaseline::Unavailable(
                    EditUnavailableReason::SourceChangedBeforeCapture,
                );
            }
        },
    };
    if actual_bytes.len() as u64 != raw_len
        || crate::checkpoint::sha256(&actual_bytes) != raw_sha256
    {
        return EditSnapshotBaseline::Unavailable(
            EditUnavailableReason::SourceChangedBeforeCapture,
        );
    }
    if ledger.entries().iter().any(|event| match event {
        Observation::OpenInput {
            target: observed, ..
        } => aliases(observed, &target),
        _ => false,
    }) {
        return EditSnapshotBaseline::Unavailable(
            EditUnavailableReason::SecondMainSourceOccurrence,
        );
    }
    if let Some(detail) = ledger.entries().iter().find_map(|event| match event {
        Observation::Read {
            target: observed,
            mode,
            ..
        } if aliases(observed, &target) => Some(match mode {
            ReadMode::Digest => "pdfmdfivesum file".to_string(),
            ReadMode::Range { .. } => "pdffiledump".to_string(),
            ReadMode::Whole => "whole-file read".to_string(),
            ReadMode::Source { .. } => "source read".to_string(),
        }),
        Observation::Stat {
            target: observed, ..
        }
        | Observation::MetaProbe {
            target: observed, ..
        } if aliases(observed, &target) => Some("file metadata utility".to_string()),
        _ => None,
    }) {
        return EditSnapshotBaseline::Unavailable(EditUnavailableReason::MainSourceRawUtility(
            detail,
        ));
    }
    if origin == MainSourceOrigin::Disk && target.nlink != Some(1) {
        // In-place editing a multiply linked source changes every alias and
        // cannot be represented by the one captured canonical path.
        return EditSnapshotBaseline::Unavailable(EditUnavailableReason::MainSourceAliased);
    }
    if vm.host.output_aliases(&target.id) || !main_is_unambiguous(ledger, &target) {
        return EditSnapshotBaseline::Unavailable(EditUnavailableReason::MainSourceAliased);
    }
    let (prefix, reason) = capture_prefix(vm, file.next, &actual_bytes, &file.lines);
    if let Some(reason) = reason {
        return EditSnapshotBaseline::Unavailable(reason);
    }
    EditSnapshotBaseline::Available {
        source: MainSourceBaseline {
            file_index,
            canonical: target.id.clone(),
            entry_path: target.entry_path.clone(),
            symlink: target.symlink.clone(),
            inode_at_open: target.inode,
            nlink_at_open: target.nlink,
            open_seq,
            origin,
            raw_len,
            raw_sha256,
            translated_lines_sha256: lines_sha,
            line_count,
            xord_sha256,
        },
        prefix,
    }
}

fn main_is_unambiguous(
    ledger: &super::observation::ObservationLedger,
    main: &TargetIdentity,
) -> bool {
    for event in ledger.entries() {
        match event {
            Observation::SourceOpen {
                file_index, target, ..
            } => {
                if *file_index != 0 && aliases(target, main) {
                    return false;
                }
            }
            Observation::Read { target, .. }
            | Observation::Stat { target, .. }
            | Observation::MetaProbe { target, .. }
            | Observation::OpenInput { target, .. } => {
                if aliases(target, main) {
                    return false;
                }
            }
            Observation::OutputVersion { target, .. } | Observation::OutputWrite { target, .. } => {
                if aliases(target, main) {
                    return false;
                }
            }
            _ => {}
        }
    }
    true
}

fn guard_late_observation_closure(
    guard: &EditGuard,
    ledger: &super::observation::ObservationLedger,
) -> Result<(), EditUnavailableReason> {
    late_receipts_match(
        &guard.late_resources,
        &guard.late_lookups,
        &guard.late_scalar_probes,
        ledger,
    )
}

fn late_receipts_match(
    resources: &[LateResource],
    lookups: &[LateLookup],
    scalars: &[(TargetIdentity, MetaProbeKind)],
    ledger: &super::observation::ObservationLedger,
) -> Result<(), EditUnavailableReason> {
    if ledger.overflowed() || ledger.unavailable().is_some() {
        return Err(EditUnavailableReason::ObservationLedgerUnavailable);
    }
    for resource in resources {
        let Some(expected) = resource.whole_sha256 else {
            return Err(EditUnavailableReason::DerivedObservationClosure(
                "late resource was never read".into(),
            ));
        };
        let found = ledger.entries().iter().any(|event| match event {
            Observation::Read {
                target,
                whole_sha256,
                phase: ReadPhase::ExternalInputBaseline,
                ..
            } => target == &resource.target && *whole_sha256 == expected,
            Observation::SourceOpen {
                target,
                raw_sha256,
                file_index,
                origin: SourceOrigin::Disk,
                ..
            } if *file_index != 0 => target == &resource.target && *raw_sha256 == expected,
            Observation::OpenInput {
                target,
                bytes_sha256,
                phase: ReadPhase::ExternalInputBaseline,
                ..
            } => target == &resource.target && *bytes_sha256 == expected,
            _ => false,
        });
        if !found {
            return Err(EditUnavailableReason::DerivedObservationClosure(format!(
                "late resource {} hash has no matching ledger read/open receipt",
                resource.target.entry_path.display()
            )));
        }
    }
    for lookup in lookups {
        let found = ledger.entries().iter().any(|event| match event {
            Observation::Lookup {
                request,
                format,
                origin,
                target,
                absence,
                ..
            } => {
                request == &lookup.request
                    && *format == lookup.format
                    && *origin == lookup.origin
                    && *absence == lookup.absence
                    && match (&lookup.target, target) {
                        (Some(expected), Some(actual)) => expected == actual,
                        (None, None) => true,
                        _ => false,
                    }
            }
            _ => false,
        });
        if !found {
            return Err(EditUnavailableReason::DerivedObservationClosure(
                "late lookup has no matching ledger Lookup".into(),
            ));
        }
    }
    for (target, probe) in scalars {
        let found = ledger.entries().iter().any(|event| match event {
            Observation::MetaProbe {
                target: observed,
                probe: recorded,
                phase: ReadPhase::ExternalInputBaseline,
                ..
            } => {
                observed.id == target.id
                    && observed.entry_path == target.entry_path
                    && observed.symlink == target.symlink
                    && recorded == probe
            }
            _ => false,
        });
        if !found {
            return Err(EditUnavailableReason::DerivedObservationClosure(
                "late scalar probe has no matching ledger MetaProbe".into(),
            ));
        }
    }
    Ok(())
}

fn is_plain_cwd_descendant(path: &Path, cwd: &Path) -> bool {
    let Ok(rel) = path.strip_prefix(cwd) else {
        return false;
    };
    !rel.as_os_str().is_empty()
        && rel.components().all(|comp| {
            matches!(
                comp,
                std::path::Component::Normal(_) | std::path::Component::CurDir
            )
        })
}

/// True for standard `microtype` per-font-family configuration basenames
/// (`mt-<family>.cfg`) with no path separators or traversal components.
pub(crate) fn is_microtype_font_cfg(request: &[u8]) -> bool {
    let Some(stem) = request
        .strip_prefix(b"mt-")
        .and_then(|rest| rest.strip_suffix(b".cfg"))
    else {
        return false;
    };
    !stem.is_empty()
        && stem
            .iter()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'+'))
}

fn resource_lookup(format: Format, request: &[u8]) -> bool {
    resource_format(format)
        || (format == Format::Tex
            && (request.ends_with(b".fd") || is_microtype_font_cfg(request)))
}

fn resource_format(format: Format) -> bool {
    matches!(
        format,
        Format::Tfm
            | Format::Vf
            | Format::Type1
            | Format::Enc
            | Format::Map
            | Format::Pk
            | Format::OpenType
            | Format::TrueType
            | Format::Afm
            | Format::Base
            | Format::Gf
            | Format::Ofm
            | Format::Ovf
    )
}

fn aliases(a: &TargetIdentity, b: &TargetIdentity) -> bool {
    a.id == b.id || (a.inode.is_some() && a.inode == b.inode)
}

fn capture_prefix(
    vm: &crate::Vm,
    next_line: usize,
    raw: &[u8],
    lines: &[Vec<u8>],
) -> (MainPrefixIdentity, Option<EditUnavailableReason>) {
    let elc = vm.eqtb.int_par(crate::eqtb::END_LINE_CHAR_CODE);
    if !(0..=255).contains(&elc) {
        return (
            empty_prefix(next_line, lines),
            Some(EditUnavailableReason::NonIdentityXord),
        );
    }
    let line = &lines[next_line - 1];
    let mut found: Option<(usize, &crate::InputState)> = None;
    for (index, level) in vm.input_stack.iter().enumerate().rev() {
        if matches!(level.name, crate::InputName::File(0))
            && level.state != crate::LexState::TokenList
            && level.line as usize == next_line
            && level.start + line.len() == level.limit
        {
            if found.is_some() {
                return (
                    empty_prefix(next_line, lines),
                    Some(EditUnavailableReason::MalformedMainPrefix(
                        "multiple active main file levels".into(),
                    )),
                );
            }
            found = Some((index, level));
        }
    }
    let Some((file_level_index, level)) = found else {
        return (
            empty_prefix(next_line, lines),
            Some(EditUnavailableReason::MalformedMainPrefix(
                "no active main file level".into(),
            )),
        );
    };
    if vm.first != level.limit + 1
        || level.loc < level.start
        || level.loc > level.limit + 1
        || level.limit >= vm.buffer.len()
        || vm.buffer[level.limit] != elc as u8
    {
        return (
            empty_prefix(next_line, lines),
            Some(EditUnavailableReason::MalformedMainPrefix(
                "cursor/buffer shape".into(),
            )),
        );
    }
    let current_line = &lines[next_line - 1];
    let expected = {
        let mut bytes = current_line.clone();
        bytes.push(elc as u8);
        bytes
    };
    if vm.buffer[level.start..=level.limit] != expected {
        return (
            empty_prefix(next_line, lines),
            Some(EditUnavailableReason::MalformedMainPrefix(
                "buffered line bytes".into(),
            )),
        );
    }
    let Some(prefix_len) = crate::host::raw_prefix_len(raw, next_line) else {
        return (
            empty_prefix(next_line, lines),
            Some(EditUnavailableReason::MalformedMainPrefix(
                "raw prefix line boundary".into(),
            )),
        );
    };
    (
        MainPrefixIdentity {
            next_line,
            line_count: lines.len(),
            translated_prefix_sha256: translated_lines_sha256(&lines[..next_line]),
            raw_prefix_len: prefix_len as u64,
            raw_prefix_sha256: crate::checkpoint::sha256(&raw[..prefix_len]),
            end_line_char: elc,
            file_level_index,
            file_level_state: level.state,
            buffer_start: level.start,
            buffer_loc: level.loc,
            buffer_limit: level.limit,
            buffer_first: vm.first,
            buffer_sha256: crate::checkpoint::sha256(&vm.buffer[level.start..=level.limit]),
            after_token: vm.after_token,
            reswitch: vm.reswitch,
            cur_cmd: vm.cur_cmd,
            cur_chr: vm.cur_chr,
            cur_tok: vm.cur_tok,
            in_open: vm.in_open,
            input_stack_len: vm.input_stack.len(),
        },
        None,
    )
}

fn empty_prefix(next_line: usize, lines: &[Vec<u8>]) -> MainPrefixIdentity {
    MainPrefixIdentity {
        next_line,
        line_count: lines.len(),
        translated_prefix_sha256: [0; 32],
        raw_prefix_len: 0,
        raw_prefix_sha256: [0; 32],
        end_line_char: 0,
        file_level_index: 0,
        file_level_state: crate::LexState::MidLine,
        buffer_start: 0,
        buffer_loc: 0,
        buffer_limit: 0,
        buffer_first: 0,
        buffer_sha256: [0; 32],
        after_token: None,
        reswitch: false,
        cur_cmd: 0,
        cur_chr: 0,
        cur_tok: crate::token::Token::none(),
        in_open: 0,
        input_stack_len: 0,
    }
}

fn detect_single_changed_regular_child(
    readset: &EditReadset,
    main: &MainSourceBaseline,
) -> Result<Option<AdmittedChildEdit>, EditMismatch> {
    if let Some(world) = &readset.expected_world {
        return world
            .detect_single_changed_regular_child(&main.canonical)
            .map_err(|error| {
                EditMismatch::new("LocalBaselineChanged", format!("derived world: {error}"))
            });
    }
    let expected = &readset.local_baseline;
    if !expected.edit_available() {
        return Err(EditMismatch::new(
            "LocalBaselineUnavailable",
            "captured local baseline overflowed",
        ));
    }
    let world = ExpectedLocalWorld::from_captured(expected)
        .map_err(|error| EditMismatch::new("LocalBaselineUnavailable", format!("{error}")))?;
    world
        .detect_single_changed_regular_child(&main.canonical)
        .map_err(|error| EditMismatch::new("LocalBaselineChanged", format!("{error}")))
}

fn target_touches_child(target: &TargetIdentity, child: &AdmittedChildEdit) -> bool {
    target.id == child.canonical
        || target.entry_path == child.canonical
        || (target.inode.is_some()
            && (target.inode == child.before_inode() || target.inode == child.after_inode()))
}

// Bound each admission and each resumed guard across all search roots and
// formats. Count hidden and regular entries too, even when no stat is needed.
#[derive(Clone, Default)]
struct ParentScanBudget {
    dirs: usize,
    probes: usize,
}

impl ParentScanBudget {
    fn exhausted(&mut self) -> bool {
        self.probes += 1;
        self.probes > 8192
    }
}

fn path_or_ancestor_aliases_parent_dir(
    path: &Path,
    parent_dir: &super::continuity::AdmittedParentDirUpdate,
) -> bool {
    if parent_dir.matches_target_or_alias(path, path, None) {
        return true;
    }
    let mut cur = path;
    while let Some(parent) = cur.parent() {
        if parent.as_os_str().is_empty() {
            break;
        }
        if parent_dir.matches_target_or_alias(parent, parent, None) {
            return true;
        }
        cur = parent;
    }
    false
}

fn target_fields_touch_parent_dir(
    id: &Path,
    entry_path: &Path,
    symlink: Option<&Path>,
    inode: Option<(u64, u64)>,
    parent_dir: &super::continuity::AdmittedParentDirUpdate,
) -> bool {
    if parent_dir.matches_target_or_alias(id, entry_path, inode) {
        return true;
    }
    if symlink.is_some() || entry_path != id {
        return path_or_ancestor_aliases_parent_dir(entry_path, parent_dir)
            || path_or_ancestor_aliases_parent_dir(id, parent_dir);
    }
    false
}

fn target_touches_parent_dir(
    target: &TargetIdentity,
    parent_dir: &super::continuity::AdmittedParentDirUpdate,
) -> bool {
    target_fields_touch_parent_dir(
        &target.id,
        &target.entry_path,
        target.symlink.as_deref(),
        target.inode,
        parent_dir,
    )
}

fn parse_expanded_search_element(
    cwd: &Path,
    raw: &str,
) -> Option<(bool, PathBuf, bool, Vec<String>)> {
    let (db_only, raw) = match raw.strip_prefix("!!") {
        Some(rest) => (true, rest),
        None => (false, raw),
    };
    if raw.is_empty() {
        return None;
    }
    let absolute = raw.starts_with('/');
    let (base_raw, suffix) = match raw.find("//") {
        Some(pos) => (&raw[..pos], Some(&raw[pos + 2..])),
        None => (raw, None),
    };
    let base_trimmed = base_raw.trim_end_matches('/');
    let base = if base_trimmed.is_empty() {
        if absolute { "/" } else { "." }
    } else {
        base_trimmed
    };
    let base_path = Path::new(base);
    let resolved_base = if base_path.is_absolute() {
        base_path.to_path_buf()
    } else {
        cwd.join(base_path)
    };
    let mut explicit_special_dirs = Vec::new();
    if let Some(rest) = suffix {
        for seg in rest.split('/') {
            if !seg.is_empty() && seg != "." && (seg == ".." || seg.starts_with('.')) {
                explicit_special_dirs.push(seg.to_string());
            }
        }
    }
    Some((
        db_only,
        resolved_base,
        suffix.is_some(),
        explicit_special_dirs,
    ))
}

fn element_backed_by_loaded_db(readset: &EditReadset, resolved_base: &Path) -> bool {
    let base = resolved_base.to_string_lossy();
    let base = base.trim_end_matches('/');
    readset.resolver_baseline.databases.iter().any(|db| {
        if !db.loaded {
            return false;
        }
        let root = db.root.to_string_lossy();
        let root = root.trim_end_matches('/');
        base == root || base.strip_prefix(root).is_some_and(|r| r.starts_with('/'))
    })
}

fn recursive_search_base_can_touch_parent_dir(
    resolved_base: &Path,
    explicit_special_dirs: &[String],
    parent_dir: &super::continuity::AdmittedParentDirUpdate,
    budget: &mut ParentScanBudget,
) -> bool {
    use std::collections::VecDeque;
    use std::io::ErrorKind;
    use std::os::unix::fs::MetadataExt;

    if explicit_special_dirs.iter().any(|seg| seg == "..") {
        return true;
    }
    let root_meta = match std::fs::metadata(resolved_base) {
        Ok(meta) => meta,
        Err(err) if matches!(err.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory) => {
            return false;
        }
        Err(_) => return true,
    };
    if !root_meta.is_dir() {
        return false;
    }
    let root_key = (root_meta.dev(), root_meta.ino());
    if root_key == (parent_dir.dev, parent_dir.ino) {
        return true;
    }
    match std::fs::canonicalize(resolved_base) {
        Ok(canon) if parent_dir.canonical.starts_with(&canon) => return true,
        Ok(_) => {}
        Err(_) => return true,
    }

    let mut visited: HashSet<(u64, u64)> = HashSet::new();
    visited.insert(root_key);
    let mut queue: VecDeque<PathBuf> = VecDeque::new();
    queue.push_back(resolved_base.to_path_buf());

    let consider_candidate_dir = |candidate: PathBuf,
                                  visited: &mut HashSet<(u64, u64)>,
                                  queue: &mut VecDeque<PathBuf>|
     -> bool {
        let meta = match std::fs::metadata(&candidate) {
            Ok(meta) => meta,
            Err(err) if matches!(err.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory) => {
                return false;
            }
            Err(_) => return true,
        };
        if !meta.is_dir() {
            return false;
        }
        let key = (meta.dev(), meta.ino());
        if key == (parent_dir.dev, parent_dir.ino) {
            return true;
        }
        match std::fs::canonicalize(&candidate) {
            Ok(canon) if parent_dir.canonical.starts_with(&canon) => return true,
            Ok(_) => {}
            Err(_) => return true,
        }
        if visited.insert(key) {
            if visited.len() > 256 {
                return true;
            }
            queue.push_back(candidate);
        }
        false
    };

    while let Some(dir) = queue.pop_front() {
        budget.dirs += 1;
        if budget.dirs > 256 {
            return true;
        }
        let Ok(iter) = std::fs::read_dir(&dir) else {
            return true;
        };
        for entry in iter {
            if budget.exhausted() {
                return true;
            }
            let Ok(entry) = entry else {
                return true;
            };
            let name = entry.file_name();
            if name.to_string_lossy().starts_with('.') {
                continue;
            }
            if entry.file_type().is_ok_and(|ft| ft.is_file()) {
                continue;
            }
            if consider_candidate_dir(entry.path(), &mut visited, &mut queue) {
                return true;
            }
        }
        for special in explicit_special_dirs {
            if budget.exhausted()
                || consider_candidate_dir(dir.join(special), &mut visited, &mut queue)
            {
                return true;
            }
        }
    }
    false
}

fn resolver_baseline_touches_parent_dir(
    readset: &EditReadset,
    parent_dir: &super::continuity::AdmittedParentDirUpdate,
) -> bool {
    if readset.resolver_baseline.casefold && parent_dir_has_case_collision(readset, parent_dir) {
        return true;
    }
    for cfg in &readset.resolver_baseline.config_files {
        if cfg.path.starts_with(&readset.cwd)
            || path_or_ancestor_aliases_parent_dir(&cfg.path, parent_dir)
        {
            return true;
        }
    }
    for db in &readset.resolver_baseline.databases {
        if path_or_ancestor_aliases_parent_dir(&db.root, parent_dir) {
            return true;
        }
        if std::fs::canonicalize(&db.root)
            .ok()
            .is_some_and(|canon| parent_dir.canonical.starts_with(&canon))
        {
            return true;
        }
    }
    false
}

fn effective_format_can_touch_parent_dir_cached(
    readset: &EditReadset,
    format: Format,
    parent_dir: &super::continuity::AdmittedParentDirUpdate,
    checked_recursive_bases: &mut HashSet<(PathBuf, Vec<String>)>,
    budget: &mut ParentScanBudget,
) -> bool {
    for raw_path in readset.resolver.expand_path(format) {
        if budget.exhausted() {
            return true;
        }
        let Some(raw) = raw_path.to_str() else {
            return true;
        };
        let Some((db_only, resolved_base, has_recurse, explicit_special_dirs)) =
            parse_expanded_search_element(&readset.cwd, raw)
        else {
            continue;
        };
        if path_or_ancestor_aliases_parent_dir(&resolved_base, parent_dir) {
            return true;
        }
        if db_only || element_backed_by_loaded_db(readset, &resolved_base) {
            continue;
        }
        if has_recurse {
            let key = (resolved_base.clone(), explicit_special_dirs.clone());
            if checked_recursive_bases.insert(key)
                && recursive_search_base_can_touch_parent_dir(
                    &resolved_base,
                    &explicit_special_dirs,
                    parent_dir,
                    budget,
                )
            {
                return true;
            }
        }
    }
    false
}

fn lookup_request_touches_parent_dir(
    readset: &EditReadset,
    format: Format,
    request: &[u8],
    parent_dir: &super::continuity::AdmittedParentDirUpdate,
) -> bool {
    use std::os::unix::ffi::OsStrExt;
    let raw = Path::new(std::ffi::OsStr::from_bytes(request));
    let abs = if raw.is_absolute() {
        raw.to_path_buf()
    } else {
        readset.cwd.join(raw)
    };
    if path_or_ancestor_aliases_parent_dir(&abs, parent_dir) {
        return true;
    }
    if raw.is_absolute() {
        return false;
    }
    let has_slash = request.contains(&b'/');
    if !has_slash && format != Format::Pk {
        return false;
    }
    for raw_path in readset.resolver.expand_path(format) {
        let Some(raw_str) = raw_path.to_str() else {
            return true;
        };
        let Some((db_only, resolved_base, has_recurse, _)) =
            parse_expanded_search_element(&readset.cwd, raw_str)
        else {
            continue;
        };
        if db_only || has_recurse || element_backed_by_loaded_db(readset, &resolved_base) {
            continue;
        }
        if has_slash {
            let candidate = resolved_base.join(raw);
            if path_or_ancestor_aliases_parent_dir(&candidate, parent_dir) {
                return true;
            }
        }
        if format == Format::Pk {
            let req_str = String::from_utf8_lossy(request);
            let dpi = req_str
                .rsplit_once('.')
                .and_then(|(_, suffix)| {
                    suffix
                        .strip_suffix("pk")
                        .or_else(|| suffix.strip_suffix("gf"))
                })
                .and_then(|digits| digits.parse::<u32>().ok())
                .unwrap_or(600);
            let dpi_dir = resolved_base.join(format!("dpi{dpi}"));
            if path_or_ancestor_aliases_parent_dir(&dpi_dir, parent_dir) {
                return true;
            }
        }
    }
    false
}

fn parent_dir_has_case_collision(
    readset: &EditReadset,
    parent_dir: &super::continuity::AdmittedParentDirUpdate,
) -> bool {
    let entries = match &readset.expected_world {
        Some(world) => world.entries(),
        None => readset.local_baseline.entries.as_slice(),
    };
    let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();
    for entry in entries {
        if entry.root == parent_dir.root
            && entry.rel_path.parent() == Some(parent_dir.rel_path.as_path())
        {
            if let Some(name) = entry.rel_path.file_name() {
                if !seen.insert(name.to_string_lossy().to_lowercase()) {
                    return true;
                }
            }
        }
    }
    false
}

fn lookup_exact_case_match(request: &[u8], target: &TargetIdentity) -> bool {
    let Some(req_str) = std::str::from_utf8(request).ok() else {
        return false;
    };
    let Some(req_name) = Path::new(req_str).file_name().and_then(|s| s.to_str()) else {
        return false;
    };
    let Some(actual_name) = target.entry_path.file_name().and_then(|s| s.to_str()) else {
        return false;
    };
    actual_name == req_name
        || actual_name
            .strip_prefix(req_name)
            .is_some_and(|rest| rest.starts_with('.'))
}

fn lookup_used_casefold_touching_parent_dir(
    readset: &EditReadset,
    format: Format,
    request: &[u8],
    target: &TargetIdentity,
    parent_dir: &super::continuity::AdmittedParentDirUpdate,
) -> bool {
    if lookup_exact_case_match(request, target) {
        return false;
    }
    let in_parent = target.entry_path.parent() == Some(parent_dir.canonical.as_path())
        || target.id.parent() == Some(parent_dir.canonical.as_path());
    in_parent || lookup_request_touches_parent_dir(readset, format, request, parent_dir)
}

fn readset_observed_child(
    snapshot: &super::snapshot::SessionSnapshot,
    readset: &EditReadset,
    child: &AdmittedChildEdit,
) -> Option<&'static str> {
    if snapshot.vm.host.output_aliases(&child.canonical)
        || snapshot
            .vm
            .host
            .attempt_layer()
            .and_then(|layer| layer.output_aliases_child(child))
            .is_some()
    {
        return Some("output aliases child");
    }
    if let Some(parent_dir) = &child.parent_dir {
        if resolver_baseline_touches_parent_dir(readset, parent_dir) {
            return Some("resolver baseline touches parent dir");
        }
        let mut formats: Vec<Format> = vec![Format::Tex];
        for lookup in readset.inherited_late_lookups.iter() {
            if lookup.origin != Some(LookupVia::Overlay) && !formats.contains(&lookup.format) {
                formats.push(lookup.format);
            }
        }
        for event in readset.observations.iter() {
            if let Observation::Lookup { format, origin, .. } = event {
                if *origin != Some(LookupVia::Overlay) && !formats.contains(format) {
                    formats.push(*format);
                }
            }
        }
        let mut checked_recursive_bases = HashSet::new();
        let mut budget = ParentScanBudget::default();
        for format in formats {
            if effective_format_can_touch_parent_dir_cached(
                readset,
                format,
                parent_dir,
                &mut checked_recursive_bases,
                &mut budget,
            ) {
                return Some("resolver effective path touches parent dir");
            }
        }
    }
    if readset.inherited_late_lookups.iter().any(|lookup| {
        if lookup
            .target
            .as_ref()
            .is_some_and(|target| target_touches_child(target, child))
        {
            return true;
        }
        if let Some(parent_dir) = &child.parent_dir {
            if lookup.target.as_ref().is_some_and(|target| {
                target_touches_parent_dir(target, parent_dir)
                    || (readset.resolver_baseline.casefold
                        && lookup_used_casefold_touching_parent_dir(
                            readset,
                            lookup.format,
                            &lookup.request,
                            target,
                            parent_dir,
                        ))
            }) {
                return true;
            }
            if lookup.absence
                && lookup_request_touches_parent_dir(
                    readset,
                    lookup.format,
                    &lookup.request,
                    parent_dir,
                )
            {
                return true;
            }
        }
        false
    }) {
        return Some("inherited late lookup observed child or parent dir");
    }
    if readset.observations.iter().any(|event| {
        let touches_child = match event {
            Observation::SourceOpen { target, .. }
            | Observation::Read { target, .. }
            | Observation::Stat { target, .. }
            | Observation::MetaProbe { target, .. }
            | Observation::OpenInput { target, .. } => target_touches_child(target, child),
            Observation::Lookup {
                target: Some(target),
                ..
            } => target_touches_child(target, child),
            _ => false,
        };
        if touches_child {
            return true;
        }
        let Some(parent_dir) = &child.parent_dir else {
            return false;
        };
        match event {
            Observation::SourceOpen { target, .. }
            | Observation::Read { target, .. }
            | Observation::Stat { target, .. }
            | Observation::MetaProbe { target, .. }
            | Observation::OpenInput { target, .. } => {
                target_touches_parent_dir(target, parent_dir)
            }
            Observation::Lookup {
                request,
                format,
                target,
                absence,
                ..
            } => {
                target.as_ref().is_some_and(|t| {
                    target_touches_parent_dir(t, parent_dir)
                        || (readset.resolver_baseline.casefold
                            && lookup_used_casefold_touching_parent_dir(
                                readset, *format, request, t, parent_dir,
                            ))
                }) || (*absence
                    && lookup_request_touches_parent_dir(readset, *format, request, parent_dir))
            }
            _ => false,
        }
    }) {
        return Some("readset observation touched child or parent dir");
    }
    if let Some(ledger) = snapshot.vm.host.observation_ledger() {
        if ledger.entries().iter().any(|event| match event {
            Observation::OutputWrite { target, .. } | Observation::OutputVersion { target, .. } => {
                target_touches_child(target, child)
                    || child.parent_dir.as_ref().is_some_and(|parent_dir| {
                        target_touches_parent_dir(target, parent_dir)
                            || target.id.starts_with(&parent_dir.canonical)
                            || target.entry_path.starts_with(&parent_dir.canonical)
                    })
            }
            _ => false,
        }) {
            return Some("ledger output touched child or parent dir");
        }
    }
    None
}

/// Compute the edited suffix and validate raw-prefix/line association.
pub(crate) fn admit(
    snapshot: &super::snapshot::SessionSnapshot,
    session: &Session,
    edited: EditedInput<'_>,
) -> Result<SessionEditAdmission, EditAdmissionError> {
    admit_inner(snapshot, session, edited, false)
}

/// Opt-in watch-scoped admission that also admits a single unobserved regular
/// local child edit when `main` is unchanged on disk.
pub(crate) fn admit_or_unobserved_child(
    snapshot: &super::snapshot::SessionSnapshot,
    session: &Session,
    edited: EditedInput<'_>,
) -> Result<SessionEditAdmission, EditAdmissionError> {
    admit_inner(snapshot, session, edited, true)
}

fn admit_inner(
    snapshot: &super::snapshot::SessionSnapshot,
    session: &Session,
    edited: EditedInput<'_>,
    allow_child_edit: bool,
) -> Result<SessionEditAdmission, EditAdmissionError> {
    let (source, prefix) = match &snapshot.edit_baseline {
        EditSnapshotBaseline::Available { source, prefix } => (source.clone(), prefix.clone()),
        EditSnapshotBaseline::Unavailable(reason) => {
            return Err(EditAdmissionError::Unavailable(reason.clone()));
        }
    };
    if !snapshot.same_session(session) {
        return Err(EditAdmissionError::DifferentSession);
    }
    main_prefix_matches(&snapshot.vm, &source, &prefix)?;
    let edited_raw = match (source.origin, edited) {
        (MainSourceOrigin::Disk, EditedInput::Disk) => read_disk_edited(&source)?,
        (MainSourceOrigin::SourceOverlay, EditedInput::Memory(bytes)) => bytes.to_vec(),
        (MainSourceOrigin::SourceOverlay, EditedInput::Disk) => {
            return Err(EditAdmissionError::MemorySourceRequired);
        }
        (MainSourceOrigin::Disk, EditedInput::Memory(_)) => {
            return Err(EditAdmissionError::DiskSourceRequired);
        }
    };
    if edited_raw.len() < prefix.raw_prefix_len as usize {
        return Err(EditAdmissionError::PrefixOrBufferedLineChanged);
    }
    let prefix_len = prefix.raw_prefix_len as usize;
    if crate::checkpoint::sha256(&edited_raw[..prefix_len]) != prefix.raw_prefix_sha256 {
        return Err(EditAdmissionError::PrefixOrBufferedLineChanged);
    }
    if crate::host::raw_prefix_len(&edited_raw, prefix.next_line) != Some(prefix_len) {
        return Err(EditAdmissionError::PrefixOrBufferedLineChanged);
    }
    let identity: [u8; 256] = std::array::from_fn(|i| i as u8);
    let mut lines = crate::host::split_lines(&edited_raw, true, &identity);
    if lines.len() <= prefix.next_line {
        return Err(EditAdmissionError::NoUnreadSuffix);
    }
    if lines[..prefix.next_line] != snapshot.vm.files[0].lines[..prefix.next_line] {
        return Err(EditAdmissionError::PrefixOrBufferedLineChanged);
    }
    let edited_raw_sha256 = crate::checkpoint::sha256(&edited_raw);
    let same_lines = translated_lines_sha256(&lines) == source.translated_lines_sha256;
    let same_raw = edited_raw_sha256 == source.raw_sha256;
    if same_lines != same_raw {
        return Err(EditAdmissionError::NoUnreadSuffix);
    }
    let main_unchanged = same_lines && same_raw;
    if main_unchanged && (!allow_child_edit || source.origin != MainSourceOrigin::Disk) {
        return Err(EditAdmissionError::NoUnreadSuffix);
    }
    let mut readset = build_readset(snapshot, session)?;
    let continuity = build_continuity_admission(
        snapshot,
        session,
        &source,
        edited_raw.len() as u64,
        edited_raw_sha256,
    )?;
    if let Some(admission) = &continuity {
        readset.expected_world = Some(Arc::clone(&admission.expected_world));
    }
    let admitted_child = if main_unchanged {
        let Some(child) = detect_single_changed_regular_child(&readset, &source)
            .map_err(EditAdmissionError::ReadsetChanged)?
        else {
            return Err(EditAdmissionError::NoUnreadSuffix);
        };
        let current_main_inode = {
            use std::os::unix::fs::MetadataExt;
            std::fs::metadata(&source.canonical)
                .ok()
                .filter(|meta| meta.is_file())
                .map(|meta| (meta.dev(), meta.ino()))
        };
        if child.protects(&source.canonical, source.inode_at_open)
            || child.protects(&source.entry_path, current_main_inode)
        {
            return Err(EditAdmissionError::ReadsetChanged(EditMismatch::new(
                "LocalBaselineChanged",
                format!("child aliases main source: {}", child.rel_path.display()),
            )));
        }
        if let Some(why) = readset_observed_child(snapshot, &readset, &child) {
            return Err(EditAdmissionError::ReadsetChanged(EditMismatch::new(
                "LocalBaselineChanged",
                format!(
                    "child observed before checkpoint ({why}): {}",
                    child.rel_path.display()
                ),
            )));
        }
        Some(child)
    } else {
        None
    };
    validate_readset_with_child(&readset, &source, admitted_child.as_ref())
        .map_err(EditAdmissionError::ReadsetChanged)?;
    if !env_matches(session, &readset.resolver_baseline) {
        return Err(EditAdmissionError::ResolverChanged(
            "captured environment digest changed".into(),
        ));
    }
    let parent_revision = match &continuity {
        Some(_) => Some(revision_from_snapshot(snapshot).map_err(EditAdmissionError::Unavailable)?),
        None => None,
    };
    let next_line = prefix.next_line;
    let replacement_lines = lines.split_off(next_line);
    Ok(SessionEditAdmission {
        snapshot_id: Arc::clone(&snapshot.capture_id),
        source,
        prefix,
        replacement_lines,
        edited_raw_sha256,
        edited_raw,
        readset,
        continuity,
        parent_revision,
        admitted_child,
    })
}

fn build_continuity_admission(
    snapshot: &super::snapshot::SessionSnapshot,
    session: &Session,
    source: &MainSourceBaseline,
    edited_raw_len: u64,
    edited_sha: [u8; 32],
) -> Result<Option<ContinuityAdmission>, EditAdmissionError> {
    let Some(handle) = session.continuity_owner() else {
        return Ok(None);
    };
    let snapshot_continuity =
        snapshot
            .continuity
            .as_ref()
            .ok_or(EditAdmissionError::Unavailable(
                EditUnavailableReason::ContinuityUnavailable,
            ))?;
    let (key, latest_source, world) = {
        let owner = handle.borrow();
        let key = owner.key().cloned().ok_or_else(|| {
            EditAdmissionError::Continuity(super::continuity::ContinuityError::WorldUnavailable(
                "no document/job key has been requested",
            ))
        })?;
        if !key.same_document(&snapshot_continuity.key) {
            return Err(EditAdmissionError::Continuity(
                super::continuity::ContinuityError::SourceRequestMismatch(
                    "request does not belong to the snapshot document/job".into(),
                ),
            ));
        }
        if owner.request_epoch() <= snapshot_continuity.capture_request_epoch {
            return Err(EditAdmissionError::Continuity(
                super::continuity::ContinuityError::SourceRequestMismatch(
                    "no explicit source request has been registered for this edited revision"
                        .into(),
                ),
            ));
        }
        if snapshot_continuity.capture_generation != owner.generation() {
            return Err(EditAdmissionError::Continuity(
                super::continuity::ContinuityError::StaleGeneration {
                    expected: owner.generation(),
                    actual: snapshot_continuity.capture_generation,
                },
            ));
        }
        let latest = owner.latest_source().cloned().ok_or_else(|| {
            EditAdmissionError::Continuity(super::continuity::ContinuityError::WorldUnavailable(
                "no explicit source request has been registered",
            ))
        })?;
        let world = owner.current_world().cloned().ok_or_else(|| {
            EditAdmissionError::Continuity(super::continuity::ContinuityError::WorldUnavailable(
                "continuity owner has no verified current world",
            ))
        })?;
        (key, latest, world)
    };
    verify_source_request(&key, &latest_source, source, &key.job, edited_sha)
        .map_err(EditAdmissionError::Continuity)?;
    let current_inode = if source.origin == MainSourceOrigin::Disk {
        use std::os::unix::fs::MetadataExt;
        std::fs::metadata(&source.canonical)
            .ok()
            .filter(|meta| meta.is_file())
            .map(|meta| (meta.dev(), meta.ino()))
    } else {
        None
    };
    let main = MainSourceIdentity::from_admitted(
        source,
        edited_raw_len,
        edited_sha,
        current_inode,
        &key.job,
    );
    let ticket = ContinuityTicket::mint_admission(
        handle.clone(),
        edited_sha,
        main.clone(),
        world.world_digest(),
    )
    .map_err(EditAdmissionError::Continuity)?;
    Ok(Some(ContinuityAdmission {
        ticket,
        expected_world: Arc::new(world),
        main,
    }))
}

fn read_disk_edited(source: &MainSourceBaseline) -> Result<Vec<u8>, EditAdmissionError> {
    use std::os::unix::fs::MetadataExt;
    let current = std::fs::canonicalize(&source.entry_path).map_err(|error| {
        EditAdmissionError::MainSourceIdentityChanged(format!(
            "{}: {error}",
            source.entry_path.display()
        ))
    })?;
    if current != source.canonical {
        return Err(EditAdmissionError::MainSourceIdentityChanged(
            "captured path resolves to a different canonical target".into(),
        ));
    }
    let meta = std::fs::metadata(&source.canonical).map_err(|error| {
        EditAdmissionError::MainSourceIdentityChanged(format!(
            "{}: {error}",
            source.canonical.display()
        ))
    })?;
    if meta.nlink() != 1 {
        return Err(EditAdmissionError::MainSourceIdentityChanged(
            "source gained a hard link after capture".into(),
        ));
    }
    let inode = (meta.dev(), meta.ino());
    if Some(inode) != source.inode_at_open {
        // An inode change alone is allowed for a single-link file at the
        // same canonical identity. All other admission checks still apply:
        // atomic saves can change captured parent-directory metadata and
        // therefore be refused by the local-world validation.
        if source.nlink_at_open != Some(1) || meta.nlink() != 1 {
            return Err(EditAdmissionError::MainSourceIdentityChanged(
                "inode changed for a multiply linked source".into(),
            ));
        }
    }
    std::fs::read(&source.entry_path).map_err(|error| {
        EditAdmissionError::MainSourceChangedAfterCapture(format!(
            "{}: {error}",
            source.entry_path.display()
        ))
    })
}

fn build_readset(
    snapshot: &super::snapshot::SessionSnapshot,
    session: &Session,
) -> Result<EditReadset, EditAdmissionError> {
    if let Some(captured) = snapshot.captured_readset.as_ref() {
        return Ok(EditReadset {
            observations: Arc::clone(&captured.observations),
            inherited_late_lookups: Arc::clone(&captured.inherited_late_lookups),
            policy: captured.policy,
            local_baseline: Arc::clone(&captured.local_baseline),
            expected_world: None,
            resolver_baseline: Arc::clone(&captured.resolver_baseline),
            env_sha256: env_sha256(&session.env.vars),
            cwd: session.env.cwd.clone(),
            resolver: Arc::clone(session.resolver()),
            identity_lines_cache: Arc::clone(&captured.identity_lines_cache),
        });
    }
    let ledger = snapshot
        .vm
        .host
        .observation_ledger()
        .ok_or(EditAdmissionError::Unavailable(
            EditUnavailableReason::ObservationDisabled,
        ))?;
    let local = ledger
        .local_baseline()
        .ok_or(EditAdmissionError::Unavailable(
            EditUnavailableReason::LocalBaselineUnavailable,
        ))?
        .clone();
    let resolver_baseline = ledger
        .resolver_baseline()
        .ok_or(EditAdmissionError::Unavailable(
            EditUnavailableReason::ResolverBaselineUnavailable,
        ))?
        .clone();
    let resolver = Arc::new(session.resolver().fresh_memo_view());
    Ok(EditReadset {
        observations: Arc::new(ledger.entries().iter().cloned().collect()),
        inherited_late_lookups: snapshot
            .vm
            .host
            .attempt_layer()
            .and_then(FileLayer::edit_guard)
            .map(|guard| Arc::from(guard.late_lookups.as_slice()))
            .unwrap_or_else(|| Arc::from([])),
        policy: ledger.policy(),
        local_baseline: Arc::new(local),
        expected_world: None,
        resolver_baseline: Arc::new(resolver_baseline),
        env_sha256: env_sha256(&session.env.vars),
        cwd: session.env.cwd.clone(),
        resolver,
        identity_lines_cache: IdentityLinesCache::default(),
    })
}

/// Rewrite the cloned VM for an admitted edit.  Only the main `FileData`
/// unread suffix (and a memory source's read-only overlay) changes.
pub(crate) fn derive(
    snapshot: &super::snapshot::SessionSnapshot,
    admission: &mut SessionEditAdmission,
    mut vm: crate::Vm,
) -> Result<crate::Vm, EditAdmissionError> {
    if !Arc::ptr_eq(&snapshot.capture_id, &admission.snapshot_id) {
        return Err(EditAdmissionError::Unsupported(
            "admission token belongs to another snapshot".into(),
        ));
    }
    main_prefix_matches(&vm, &admission.source, &admission.prefix)?;
    let file = vm
        .files
        .get_mut(admission.source.file_index)
        .ok_or_else(|| {
            EditAdmissionError::SnapshotChanged("main FileData missing at derivation".into())
        })?;
    if file.next != admission.prefix.next_line {
        return Err(EditAdmissionError::PrefixOrBufferedLineChanged);
    }
    file.lines.truncate(admission.prefix.next_line);
    file.lines
        .extend(std::mem::take(&mut admission.replacement_lines));
    let edited_raw_len = admission.edited_raw.len() as u64;
    let layer = vm
        .host
        .attempt_layer_mut()
        .ok_or_else(|| EditAdmissionError::SnapshotChanged("attempt layer missing".into()))?;
    match admission.source.origin {
        MainSourceOrigin::Disk => {}
        MainSourceOrigin::SourceOverlay => {
            layer
                .replace_source_overlay_bytes(
                    &admission.source.canonical,
                    std::mem::take(&mut admission.edited_raw),
                )
                .map_err(EditAdmissionError::Unsupported)?;
        }
    }
    let branch_resolver = Arc::new(admission.readset.resolver.fresh_memo_view());
    layer.rebind_resolver(Arc::clone(&branch_resolver));
    let readset = {
        #[cfg(test)]
        if snapshot.captured_readset.is_none() {
            admission.readset.deep_clone_for_test()
        } else {
            admission.readset.clone()
        }
        #[cfg(not(test))]
        {
            admission.readset.clone()
        }
    };
    let guard = EditGuard::new(
        readset,
        admission.source.clone(),
        admission.edited_raw_sha256,
        edited_raw_len,
    )
    .with_admitted_child(admission.admitted_child.clone());
    layer.install_derived_edit_guard(guard);
    Ok(vm)
}

#[cfg(test)]
mod refresh_closure_tests {
    use super::super::observation::ObservationLedger;
    use super::*;

    fn target() -> TargetIdentity {
        TargetIdentity {
            id: "/font.tfm".into(),
            entry_path: "/font.tfm".into(),
            symlink: None,
            inode: Some((1, 2)),
            nlink: Some(1),
        }
    }

    #[test]
    fn refresh_scalar_closure_binds_value_provenance_and_phase() {
        let target = target();
        let probe = MetaProbeKind::Size { len: 7 };
        for variant in 0..5 {
            let mut ledger = ObservationLedger::new(ObservationPolicy::FieldSensitive);
            let mut observed = target.clone();
            if variant == 2 {
                observed.entry_path = "/different.tfm".into()
            }
            if variant == 4 {
                observed.inode = Some((1, 3))
            }
            ledger.record(|seq| Observation::MetaProbe {
                seq,
                target: observed,
                probe: if variant == 1 {
                    MetaProbeKind::Size { len: 8 }
                } else {
                    probe
                },
                phase: if variant == 3 {
                    ReadPhase::OwnedOutput { generation: 1 }
                } else {
                    ReadPhase::ExternalInputBaseline
                },
            });
            assert_eq!(
                late_receipts_match(&[], &[], &[(target.clone(), probe)], &ledger).is_ok(),
                variant == 0 || variant == 4
            );
        }
    }

    #[test]
    fn refresh_resource_closure_binds_target_hash_and_disk_origin() {
        let target = target();
        let resources = [LateResource {
            target: target.clone(),
            whole_sha256: Some([7; 32]),
        }];
        for variant in 0..5 {
            let mut ledger = ObservationLedger::new(ObservationPolicy::FieldSensitive);
            let mut observed = target.clone();
            if variant == 2 {
                observed.symlink = Some("other".into())
            }
            ledger.record(|seq| Observation::SourceOpen {
                seq,
                file_index: if variant == 4 { 0 } else { 1 },
                target: observed,
                origin: if variant == 3 {
                    SourceOrigin::OutputOverlay
                } else {
                    SourceOrigin::Disk
                },
                raw_len: 1,
                raw_sha256: if variant == 1 { [8; 32] } else { [7; 32] },
                xord_sha256: [0; 32],
                translated_lines_sha256: [0; 32],
                line_count: 1,
            });
            assert_eq!(
                late_receipts_match(&resources, &[], &[], &ledger).is_ok(),
                variant == 0
            );
        }
        let mut overflow = ObservationLedger::new(ObservationPolicy::FieldSensitive);
        assert!(!overflow.reserve_hash(usize::MAX));
        assert!(late_receipts_match(&[], &[], &[], &overflow).is_err());
    }

    #[test]
    fn refresh_lookup_closure_binds_alias_identity_and_absence() {
        let target = target();
        let lookup = LateLookup {
            request: b"font".to_vec(),
            format: Format::Tfm,
            origin: Some(LookupVia::Database),
            target: Some(target.clone()),
            absence: false,
        };
        for variant in 0..4 {
            let mut ledger = ObservationLedger::new(ObservationPolicy::FieldSensitive);
            let mut observed = target.clone();
            if variant == 1 {
                observed.entry_path = "/alias.tfm".into()
            }
            ledger.record(|seq| Observation::Lookup {
                seq,
                request: if variant == 2 {
                    b"other".to_vec()
                } else {
                    b"font".to_vec()
                },
                format: Format::Tfm,
                origin: Some(LookupVia::Database),
                target: Some(observed),
                absence: variant == 3,
            });
            assert_eq!(
                late_receipts_match(
                    std::slice::from_ref(&LateResource {
                        target: target.clone(),
                        whole_sha256: None
                    }),
                    &[],
                    &[],
                    &ledger
                )
                .is_err(),
                true
            );
            assert_eq!(
                late_receipts_match(&[], std::slice::from_ref(&lookup), &[], &ledger).is_ok(),
                variant == 0
            );
        }
    }
}

#[cfg(test)]
mod validate_readset_read_tests {
    use std::os::unix::fs::MetadataExt;

    use super::super::observation::LocalBaselineCaps;
    use super::*;

    #[test]
    fn subdir_atomic_recursive_budget_counts_hidden_files_across_roots() {
        let fixture = ReadFixture::new("recursive-budget");
        let root = &fixture.root;
        let canonical = root.join("parent");
        std::fs::create_dir(&canonical).unwrap();
        let meta = std::fs::metadata(&canonical).unwrap();
        let parent = super::super::continuity::AdmittedParentDirUpdate {
            root: root.clone(),
            rel_path: "parent".into(),
            canonical,
            dev: meta.dev(),
            ino: meta.ino(),
            nlink: meta.nlink(),
            before_len: 0,
            before_mtime: 0,
            after_len: 0,
            after_mtime: 0,
            after_mtime_nsec: 0,
            after_ctime: 0,
            after_ctime_nsec: 0,
        };
        let mut budget = ParentScanBudget {
            dirs: 0,
            probes: 8191,
        };
        for (name, refuse) in [("a", false), ("b", true)] {
            let dir = root.join(name);
            std::fs::create_dir(&dir).unwrap();
            std::fs::write(dir.join(".hidden"), b"").unwrap();
            assert_eq!(
                recursive_search_base_can_touch_parent_dir(&dir, &[], &parent, &mut budget),
                refuse
            );
        }
    }

    struct ReadFixture {
        root: PathBuf,
        main: MainSourceBaseline,
        base_readset: EditReadset,
    }

    impl Drop for ReadFixture {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.root);
        }
    }

    impl ReadFixture {
        fn new(label: &str) -> ReadFixture {
            let root = std::env::temp_dir().join(format!(
                "lrs-validate-readset-read-{label}-{}-{}",
                std::process::id(),
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_nanos()
            ));
            let cnf_dir = root.join("cnf");
            std::fs::create_dir_all(&cnf_dir).unwrap();
            std::fs::write(cnf_dir.join("texmf.cnf"), b"TEXINPUTS = .\n").unwrap();
            let main_path = root.join("main.tex");
            std::fs::write(&main_path, b"main\n").unwrap();
            let canonical_root = std::fs::canonicalize(&root).unwrap();
            let canonical_main = std::fs::canonicalize(&main_path).unwrap();

            let env_pairs = vec![
                ("TEXMFCNF".to_string(), cnf_dir.display().to_string()),
                ("TEXINPUTS".to_string(), canonical_root.display().to_string()),
            ];
            let resolver = Arc::new(
                Kpse::with_env_at_tracked(
                    "pdflatex",
                    canonical_root.join("bin"),
                    env_pairs.clone(),
                    &canonical_root,
                )
                .unwrap(),
            );
            let env_map: std::collections::HashMap<String, String> =
                env_pairs.into_iter().collect();
            let resolver_baseline = ResolverBaselineIdentity::capture(
                &resolver.source_provenance(),
                &env_map,
            )
            .expect("resolver baseline");
            let local_baseline = LocalBaselineFingerprint::capture(
                std::slice::from_ref(&canonical_root),
                LocalBaselineCaps::default(),
            );
            assert!(local_baseline.edit_available());

            let main = MainSourceBaseline {
                file_index: 0,
                canonical: canonical_main.clone(),
                entry_path: canonical_main,
                symlink: None,
                inode_at_open: None,
                nlink_at_open: Some(1),
                open_seq: 0,
                origin: MainSourceOrigin::Disk,
                raw_len: 5,
                raw_sha256: crate::checkpoint::sha256(b"main\n"),
                translated_lines_sha256: [0; 32],
                line_count: 1,
                xord_sha256: [0; 32],
            };
            let base_readset = EditReadset {
                observations: Arc::new(Vec::new()),
                inherited_late_lookups: Arc::from([]),
                policy: ObservationPolicy::Enabled,
                local_baseline: Arc::new(local_baseline),
                expected_world: None,
                resolver_baseline: Arc::new(resolver_baseline),
                env_sha256: env_sha256(&env_map),
                cwd: canonical_root,
                resolver,
                identity_lines_cache: IdentityLinesCache::default(),
            };
            ReadFixture {
                root,
                main,
                base_readset,
            }
        }

        fn write_external_file(&self, name: &str, bytes: &[u8]) -> TargetIdentity {
            let ext_dir = self.root.join("ext");
            std::fs::create_dir_all(&ext_dir).unwrap();
            let path = ext_dir.join(name);
            std::fs::write(&path, bytes).unwrap();
            let canonical = std::fs::canonicalize(&path).unwrap();
            let meta = std::fs::metadata(&canonical).unwrap();
            TargetIdentity {
                id: canonical.clone(),
                entry_path: canonical,
                symlink: None,
                inode: Some((meta.dev(), meta.ino())),
                nlink: Some(meta.nlink()),
            }
        }

        fn readset_with_read(
            &self,
            target: TargetIdentity,
            mode: ReadMode,
            result_sha256: [u8; 32],
            whole_sha256: [u8; 32],
        ) -> EditReadset {
            let mut readset = self.base_readset.clone();
            readset.local_baseline = Arc::new(LocalBaselineFingerprint::capture(
                std::slice::from_ref(&self.base_readset.cwd),
                LocalBaselineCaps::default(),
            ));
            Arc::make_mut(&mut readset.observations).push(Observation::Read {
                seq: 1,
                target,
                mode,
                result_sha256,
                whole_sha256,
                phase: ReadPhase::ExternalInputBaseline,
            });
            readset
        }
    }

    #[test]
    fn validate_readset_full_slice_reads_still_check_distinct_result_hash_and_order() {
        let fixture = ReadFixture::new("full-slice");
        let data = b"0123456789abcdef";
        let target = fixture.write_external_file("data.bin", data);
        let whole_sha = crate::checkpoint::sha256(data);
        let mut wrong_result_sha = whole_sha;
        wrong_result_sha[0] ^= 1;
        let mut wrong_whole_sha = whole_sha;
        wrong_whole_sha[1] ^= 1;

        let full_modes = [
            ReadMode::Whole,
            ReadMode::Digest,
            ReadMode::Source { lines: 1 },
            ReadMode::Range {
                offset: 0,
                requested: data.len(),
                returned: data.len(),
            },
            ReadMode::Range {
                offset: 0,
                requested: data.len() + 32,
                returned: data.len(),
            },
        ];

        for mode in full_modes {
            let valid = fixture.readset_with_read(target.clone(), mode, whole_sha, whole_sha);
            validate_readset(&valid, &fixture.main)
                .unwrap_or_else(|err| panic!("expected Ok for {mode:?}, got {err:?}"));

            // Matching whole_sha256 with distinct wrong stored result_sha256 must still fail.
            let forged_result =
                fixture.readset_with_read(target.clone(), mode, wrong_result_sha, whole_sha);
            let err = validate_readset(&forged_result, &fixture.main)
                .expect_err("wrong stored result_sha256 must be rejected");
            assert_eq!(err.category, "ExternalReadResultChanged", "mode={mode:?}");

            // Wrong whole_sha256 + wrong result_sha256 must report ExternalInputChanged first.
            let forged_both = fixture.readset_with_read(
                target.clone(),
                mode,
                wrong_result_sha,
                wrong_whole_sha,
            );
            let err = validate_readset(&forged_both, &fixture.main)
                .expect_err("wrong whole_sha256 must be rejected");
            assert_eq!(err.category, "ExternalInputChanged", "mode={mode:?}");
        }
    }

    #[test]
    fn validate_readset_partial_range_hashes_slice_and_preserves_error_order() {
        let fixture = ReadFixture::new("partial-range");
        let data = b"0123456789abcdef";
        let target = fixture.write_external_file("slice.bin", data);
        let whole_sha = crate::checkpoint::sha256(data);
        let slice_sha = crate::checkpoint::sha256(&data[2..7]);
        let empty_sha = crate::checkpoint::sha256(b"");
        let mut wrong_whole_sha = whole_sha;
        wrong_whole_sha[0] ^= 1;
        let mut wrong_slice_sha = slice_sha;
        wrong_slice_sha[0] ^= 1;

        let partial = ReadMode::Range {
            offset: 2,
            requested: 5,
            returned: 5,
        };
        let valid = fixture.readset_with_read(target.clone(), partial, slice_sha, whole_sha);
        validate_readset(&valid, &fixture.main).expect("matching partial range must pass");

        // Storing whole_sha as result_sha256 on a partial range must fail (never reuse whole hash).
        let whole_as_result =
            fixture.readset_with_read(target.clone(), partial, whole_sha, whole_sha);
        let err = validate_readset(&whole_as_result, &fixture.main)
            .expect_err("partial range with whole digest as result must fail");
        assert_eq!(err.category, "ExternalReadResultChanged");

        let wrong_slice =
            fixture.readset_with_read(target.clone(), partial, wrong_slice_sha, whole_sha);
        let err = validate_readset(&wrong_slice, &fixture.main)
            .expect_err("partial range with corrupted slice digest must fail");
        assert_eq!(err.category, "ExternalReadResultChanged");

        // Shape mismatch takes precedence over result digest mismatch.
        let bad_shape = ReadMode::Range {
            offset: 2,
            requested: 5,
            returned: 4,
        };
        let shape_err = validate_readset(
            &fixture.readset_with_read(target.clone(), bad_shape, wrong_slice_sha, whole_sha),
            &fixture.main,
        )
        .expect_err("range shape mismatch must fail");
        assert_eq!(shape_err.category, "ExternalRangeShapeChanged");

        // Whole mismatch takes precedence over both range shape and result digest mismatch.
        let whole_err = validate_readset(
            &fixture.readset_with_read(target.clone(), bad_shape, wrong_slice_sha, wrong_whole_sha),
            &fixture.main,
        )
        .expect_err("whole mismatch must precede shape mismatch");
        assert_eq!(whole_err.category, "ExternalInputChanged");

        // Empty slice of a non-empty file is still a partial range, not the full slice.
        for empty_partial in [
            ReadMode::Range {
                offset: 4,
                requested: 0,
                returned: 0,
            },
            ReadMode::Range {
                offset: data.len(),
                requested: 4,
                returned: 0,
            },
        ] {
            let ok =
                fixture.readset_with_read(target.clone(), empty_partial, empty_sha, whole_sha);
            validate_readset(&ok, &fixture.main)
                .unwrap_or_else(|err| panic!("expected Ok for {empty_partial:?}, got {err:?}"));

            let bad =
                fixture.readset_with_read(target.clone(), empty_partial, whole_sha, whole_sha);
            let err = validate_readset(&bad, &fixture.main)
                .expect_err("empty partial range with whole digest must fail");
            assert_eq!(
                err.category, "ExternalReadResultChanged",
                "mode={empty_partial:?}"
            );
        }

        // Empty file: clamped range [0..0] is the identical full slice; still checks result hash.
        let empty_target = fixture.write_external_file("empty.bin", b"");
        let mut wrong_empty_sha = empty_sha;
        wrong_empty_sha[0] ^= 1;
        for empty_full in [
            ReadMode::Range {
                offset: 0,
                requested: 0,
                returned: 0,
            },
            ReadMode::Range {
                offset: 5,
                requested: 10,
                returned: 0,
            },
        ] {
            let ok = fixture.readset_with_read(
                empty_target.clone(),
                empty_full,
                empty_sha,
                empty_sha,
            );
            validate_readset(&ok, &fixture.main)
                .unwrap_or_else(|err| panic!("expected Ok for {empty_full:?}, got {err:?}"));

            let bad = fixture.readset_with_read(
                empty_target.clone(),
                empty_full,
                wrong_empty_sha,
                empty_sha,
            );
            let err = validate_readset(&bad, &fixture.main)
                .expect_err("empty file with wrong result hash must fail");
            assert_eq!(
                err.category, "ExternalReadResultChanged",
                "mode={empty_full:?}"
            );
        }
    }

    #[test]
    fn validate_readset_interacts_cleanly_with_observe_read_records() {
        let fixture = ReadFixture::new("observe-read");
        let data = b"abcdef0123456789";
        let target = fixture.write_external_file("observed.bin", data);

        let mut layer = FileLayer::with_policy(
            fixture.base_readset.cwd.clone(),
            fixture.base_readset.cwd.clone(),
            Arc::clone(&fixture.base_readset.resolver),
            946_684_800,
            ObservationPolicy::Enabled,
        );
        assert_eq!(layer.read_file(&target.id, ReadMode::Whole).as_deref(), Some(data.as_slice()));
        assert_eq!(layer.read_file(&target.id, ReadMode::Digest).as_deref(), Some(data.as_slice()));
        assert_eq!(layer.read_range(&target.id, 0, data.len()).as_deref(), Some(data.as_slice()));
        assert_eq!(layer.read_range(&target.id, 3, 4).as_deref(), Some(&data[3..7]));

        let reads: Vec<Observation> = layer
            .ledger()
            .entries()
            .iter()
            .filter(|event| matches!(event, Observation::Read { .. }))
            .cloned()
            .collect();
        assert_eq!(reads.len(), 4);

        let mut readset = fixture.base_readset.clone();
        readset.local_baseline = Arc::new(LocalBaselineFingerprint::capture(
            std::slice::from_ref(&fixture.base_readset.cwd),
            LocalBaselineCaps::default(),
        ));
        readset.observations = Arc::new(reads);
        validate_readset(&readset, &fixture.main)
            .expect("all observe_read records must validate cleanly");

        // Flip result_sha256 on each recorded Observation::Read independently.
        for idx in 0..readset.observations.len() {
            let mut forged = readset.clone();
            match &mut Arc::make_mut(&mut forged.observations)[idx] {
                Observation::Read { result_sha256, .. } => result_sha256[0] ^= 0xff,
                _ => unreachable!(),
            }
            let err = validate_readset(&forged, &fixture.main)
                .expect_err("forged result_sha256 on observe_read record must fail");
            assert_eq!(err.category, "ExternalReadResultChanged", "index={idx}");
        }
    }

    #[test]
    fn validate_readset_single_pass_cache_preserves_duplicates_symlinks_and_freshness() {
        let fixture = ReadFixture::new("single-pass-cache");
        let data = b"line one  \r\nline two\n";
        let target = fixture.write_external_file("shared.tex", data);
        let raw_sha = crate::checkpoint::sha256(data);
        let (line_count, lines_sha) = super::super::observation::identity_lines_count_and_sha256(data);
        let slice_sha = crate::checkpoint::sha256(&data[5..10]);
        let mut wrong_sha = raw_sha;
        wrong_sha[0] ^= 0x55;
        let mut wrong_lines_sha = lines_sha;
        wrong_lines_sha[0] ^= 0x33;

        // Also create a local lookup target + symlinked file + symlinked dir for canonicalize parity.
        let lookup_path = fixture.root.join("pkg.tex");
        std::fs::write(&lookup_path, b"\\relax\n").unwrap();
        let lookup_canon = std::fs::canonicalize(&lookup_path).unwrap();
        let lookup_meta = std::fs::metadata(&lookup_canon).unwrap();
        let lookup_target = TargetIdentity {
            id: lookup_canon.clone(),
            entry_path: lookup_canon.clone(),
            symlink: None,
            inode: Some((lookup_meta.dev(), lookup_meta.ino())),
            nlink: Some(lookup_meta.nlink()),
        };

        let link_file = fixture.root.join("ext").join("link_shared.tex");
        std::os::unix::fs::symlink(&target.id, &link_file).unwrap();
        let link_dir = fixture.root.join("ext_link");
        std::os::unix::fs::symlink(fixture.root.join("ext"), &link_dir).unwrap();
        let dangling = fixture.root.join("ext").join("dangling.tex");
        std::os::unix::fs::symlink(fixture.root.join("ext").join("missing_target.tex"), &dangling)
            .unwrap();

        let make_readset = |observations: Vec<Observation>| -> EditReadset {
            let mut readset = fixture.base_readset.clone();
            readset.local_baseline = Arc::new(LocalBaselineFingerprint::capture(
                std::slice::from_ref(&fixture.base_readset.cwd),
                LocalBaselineCaps::default(),
            ));
            readset.observations = Arc::new(observations);
            readset
        };

        // 1. Canonicalize cache parity across normal, symlink file, symlink dir, trailing slash,
        //    dot/dotdot, dangling symlink, and missing paths.
        let mut cache = ValidationCache::new(
            &fixture.base_readset,
            fixture.base_readset.resolver.fresh_memo_view(),
        );
        let probe_paths = [
            target.id.clone(),
            lookup_canon.clone(),
            link_file.clone(),
            link_dir.join("shared.tex"),
            link_dir.join("link_shared.tex"),
            PathBuf::from(format!("{}/", target.id.display())),
            PathBuf::from(format!("{}/.", target.id.display())),
            fixture.root.join("ext").join("..").join("ext").join("shared.tex"),
            dangling.clone(),
            fixture.root.join("ext").join("does_not_exist.tex"),
        ];
        for path in &probe_paths {
            let expected = std::fs::canonicalize(path).ok();
            let got1 = cache.canonicalize_cached(path);
            let got2 = cache.canonicalize_cached(path);
            assert_eq!(got1, expected, "first canonicalize_cached mismatch for {}", path.display());
            assert_eq!(got2, expected, "cached canonicalize_cached mismatch for {}", path.display());
        }

        // 2. Duplicate observations across OpenInput, SourceOpen, Read(Whole), Read(Range),
        //    Lookup, and MetaProbe (Size + ModDate on same entry_path).
        let target_meta = std::fs::metadata(&target.id).unwrap();
        let (target_len, target_mtime) = extract_len_mtime(&target_meta);
        let base_obs = vec![
            Observation::OpenInput {
                seq: 1,
                stream: 0,
                target: target.clone(),
                bytes_sha256: raw_sha,
                lines: line_count,
                phase: ReadPhase::ExternalInputBaseline,
            },
            Observation::SourceOpen {
                seq: 2,
                file_index: 1,
                target: target.clone(),
                origin: SourceOrigin::Disk,
                raw_len: data.len() as u64,
                raw_sha256: raw_sha,
                translated_lines_sha256: lines_sha,
                line_count,
                xord_sha256: [0; 32],
            },
            Observation::Read {
                seq: 3,
                target: target.clone(),
                mode: ReadMode::Whole,
                result_sha256: raw_sha,
                whole_sha256: raw_sha,
                phase: ReadPhase::ExternalInputBaseline,
            },
            Observation::Read {
                seq: 4,
                target: target.clone(),
                mode: ReadMode::Range {
                    offset: 5,
                    requested: 5,
                    returned: 5,
                },
                result_sha256: slice_sha,
                whole_sha256: raw_sha,
                phase: ReadPhase::ExternalInputBaseline,
            },
            Observation::Lookup {
                seq: 5,
                request: b"pkg.tex".to_vec(),
                format: Format::Tex,
                origin: Some(LookupVia::Local),
                target: Some(lookup_target.clone()),
                absence: false,
            },
            Observation::Lookup {
                seq: 6,
                request: b"pkg.tex".to_vec(),
                format: Format::Tex,
                origin: Some(LookupVia::Local),
                target: Some(lookup_target.clone()),
                absence: false,
            },
            Observation::MetaProbe {
                seq: 7,
                target: target.clone(),
                probe: MetaProbeKind::Size { len: target_len },
                phase: ReadPhase::ExternalInputBaseline,
            },
            Observation::MetaProbe {
                seq: 8,
                target: target.clone(),
                probe: MetaProbeKind::ModDate {
                    mtime: target_mtime,
                },
                phase: ReadPhase::ExternalInputBaseline,
            },
        ];
        let mut valid = make_readset(base_obs.clone());
        valid.policy = ObservationPolicy::FieldSensitive;
        validate_readset(&valid, &fixture.main).expect("valid duplicated readset must pass");

        let make_fs_readset = |obs: Vec<Observation>| -> EditReadset {
            let mut r = make_readset(obs);
            r.policy = ObservationPolicy::FieldSensitive;
            r
        };

        // Forged inode on the cached second observation (SourceOpen) must still fail closed.
        let mut forged_inode = base_obs.clone();
        if let Observation::SourceOpen { target, .. } = &mut forged_inode[1] {
            target.inode = Some((0, 0));
        }
        assert_eq!(
            validate_readset(&make_fs_readset(forged_inode), &fixture.main)
                .expect_err("forged inode on cached file must fail")
                .category,
            "TargetIdentityChanged"
        );

        // Forged translated_lines_sha256 on SourceOpen after OpenInput must still fail closed.
        let mut forged_lines = base_obs.clone();
        if let Observation::SourceOpen {
            translated_lines_sha256,
            ..
        } = &mut forged_lines[1]
        {
            *translated_lines_sha256 = wrong_lines_sha;
        }
        assert_eq!(
            validate_readset(&make_fs_readset(forged_lines), &fixture.main)
                .expect_err("forged lines digest on SourceOpen after OpenInput must fail")
                .category,
            "ExternalSourceLinesChanged"
        );

        // Forged partial range digest after Read(Whole) must still fail closed.
        let mut forged_range = base_obs.clone();
        if let Observation::Read { result_sha256, .. } = &mut forged_range[3] {
            *result_sha256 = wrong_sha;
        }
        assert_eq!(
            validate_readset(&make_fs_readset(forged_range), &fixture.main)
                .expect_err("forged partial range digest on cached file must fail")
                .category,
            "ExternalReadResultChanged"
        );

        // Forged second Lookup (same request/format) must still fail closed.
        let mut forged_lookup_origin = base_obs.clone();
        if let Observation::Lookup { origin, .. } = &mut forged_lookup_origin[5] {
            *origin = Some(LookupVia::Disk);
        }
        assert_eq!(
            validate_readset(&make_fs_readset(forged_lookup_origin), &fixture.main)
                .expect_err("forged origin on cached duplicate lookup must fail")
                .category,
            "LookupPathChanged"
        );

        let mut forged_lookup_absence = base_obs.clone();
        if let Observation::Lookup { absence, .. } = &mut forged_lookup_absence[5] {
            *absence = true;
        }
        assert_eq!(
            validate_readset(&make_fs_readset(forged_lookup_absence), &fixture.main)
                .expect_err("forged absence on cached duplicate lookup must fail")
                .category,
            "AbsenceBecamePresent"
        );

        // Forged second MetaProbe (ModDate / provenance on cached entry_path) must still fail closed.
        let mut forged_probe_date = base_obs.clone();
        if let Observation::MetaProbe { probe, .. } = &mut forged_probe_date[7] {
            *probe = MetaProbeKind::ModDate {
                mtime: target_mtime.map(|m| m.saturating_sub(10)),
            };
        }
        assert_eq!(
            validate_readset(&make_fs_readset(forged_probe_date), &fixture.main)
                .expect_err("forged ModDate on cached scalar entry must fail")
                .category,
            "ExternalScalarDateChanged"
        );

        let mut forged_probe_id = base_obs.clone();
        if let Observation::MetaProbe { target, .. } = &mut forged_probe_id[7] {
            target.id = lookup_canon.clone();
        }
        assert_eq!(
            validate_readset(&make_fs_readset(forged_probe_id), &fixture.main)
                .expect_err("forged canonical id on cached scalar entry must fail")
                .category,
            "ExternalScalarProvenanceChanged"
        );

        // 3. Freshness across consecutive validate_readset calls (no cross-call caching).
        let mut mutated = data.to_vec();
        mutated[0] = b'L';
        std::fs::write(&target.id, &mutated).unwrap();
        assert_eq!(
            validate_readset(&valid, &fixture.main)
                .expect_err("in-place mutation must be caught on next validate_readset")
                .category,
            "ExternalInputChanged"
        );
    }

    #[test]
    fn identity_lines_memo_preserves_readset_checks() {
        let fixture = ReadFixture::new("identity-lines-memo");
        let data = b"alpha line  \r\nbeta line\n";
        let target = fixture.write_external_file("pkg_src.tex", data);
        let raw_sha256 = crate::checkpoint::sha256(data);
        let (line_count, lines_sha256) =
            super::super::observation::identity_lines_count_and_sha256(data);
        let mut readset = fixture.readset_with_read(
            target.clone(),
            ReadMode::Range {
                offset: 1,
                requested: 3,
                returned: 3,
            },
            crate::checkpoint::sha256(&data[1..4]),
            raw_sha256,
        );
        let source_open = |line_count, translated_lines_sha256| Observation::SourceOpen {
            seq: 0,
            file_index: 1,
            target: target.clone(),
            origin: SourceOrigin::Disk,
            raw_len: data.len() as u64,
            raw_sha256,
            translated_lines_sha256,
            line_count,
            xord_sha256: [0; 32],
        };
        Arc::make_mut(&mut readset.observations).insert(0, source_open(line_count, lines_sha256));

        validate_readset(&readset, &fixture.main).expect("first validation populates the memo");
        assert_eq!(
            readset.identity_lines_cache.lock().unwrap().get(&raw_sha256),
            Some(&(line_count, lines_sha256))
        );
        validate_readset(&readset, &fixture.main).expect("warm memo preserves the partial range");

        let mut wrong_lines_sha256 = lines_sha256;
        wrong_lines_sha256[0] ^= 1;
        for forged in [
            source_open(line_count + 1, lines_sha256),
            source_open(line_count, wrong_lines_sha256),
        ] {
            let mut forged_readset = readset.clone();
            Arc::make_mut(&mut forged_readset.observations)[0] = forged;
            assert_eq!(
                validate_readset(&forged_readset, &fixture.main)
                    .expect_err("cached bytes still require the correct line evidence")
                    .category,
                "ExternalSourceLinesChanged"
            );
        }

        let before = std::fs::metadata(&target.id).unwrap();
        let mtime = before.modified().unwrap();
        let mut changed = data.to_vec();
        changed[0] = b'A';
        std::fs::write(&target.id, changed).unwrap();
        std::fs::File::options()
            .write(true)
            .open(&target.id)
            .unwrap()
            .set_modified(mtime)
            .unwrap();
        let after = std::fs::metadata(&target.id).unwrap();
        assert_eq!(after.len(), before.len());
        assert_eq!((after.dev(), after.ino()), (before.dev(), before.ino()));
        assert_eq!(after.modified().unwrap(), mtime);
        assert_eq!(
            validate_readset(&readset, &fixture.main)
                .expect_err("cached line evidence still requires a fresh raw hash")
                .category,
            "ExternalSourceChanged"
        );

        let replacement = target.id.with_extension("tmp");
        std::fs::write(&replacement, data).unwrap();
        std::fs::rename(&replacement, &target.id).unwrap();
        assert_eq!(
            validate_readset(&readset, &fixture.main)
                .expect_err("cached bytes still require the captured inode")
                .category,
            "TargetIdentityChanged"
        );
    }

    #[test]
    fn identity_lines_memo_stops_growing_at_its_bound() {
        let cache = IdentityLinesCache::default();
        for index in 0..=MAX_IDENTITY_LINES_CACHE_ENTRIES {
            let raw = index.to_string().into_bytes();
            let expected = super::super::observation::identity_lines_count_and_sha256(&raw);
            let raw_sha256 = crate::checkpoint::sha256(&raw);
            let mut file = VerifiedExternalFile {
                dev_ino: (0, 0),
                nlink: 1,
                len: raw.len(),
                raw_sha256,
                identity_lines: None,
                bytes: Some(raw),
                keep_bytes_for_range: false,
            };
            assert_eq!(file.identity_lines(&cache), expected);
        }
        assert_eq!(cache.lock().unwrap().len(), MAX_IDENTITY_LINES_CACHE_ENTRIES);
    }
}
