//! Attempt-local file view and journal.
//!
//! A session attempt never writes a durable file while TeX runs.  Every
//! `\openout` target, the log and the finished PDF live in an in-memory
//! overlay until an explicit commit.  Reads of a path first consult the
//! overlay, then the ordinary filesystem, so a TeX document sees exactly what
//! it would have seen after its own writes without exposing those writes to
//! other processes.
//!
//! This is deliberately *not* a complete model of every filesystem object.
//! Device nodes, FIFOs and sockets are refused as session outputs; regular
//! files, absent files, directories-as-errors and symlinks are supported.

use std::collections::{BTreeMap, HashMap};
use std::ffi::OsString;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use pdflatex_rs_kpse::{Format, Kpse, SearchOrigin};

use super::continuity::{
    ContinuityCommitGuard, ContinuityCommitSeal, DirectoryDelta, DirectoryEntryFacts,
    DirectoryIdentity, ExpectedLocalWorld, KnownFileState, MainSourceIdentity, OwnWriteDelta,
    PublicationReceipt, PublishedFileReceipt, WriteStrategy,
};
use super::edit::EditGuard;
use super::observation::{
    MetaProbeKind, Observation, ObservationLedger, ObservationPolicy, OutputEvent, OutputRole,
    ReadPhase, ResolverBaselineIdentity, SourceOrigin, TargetIdentity, translated_lines_sha256,
};

/// Bound on runtime journal events.  The journal is evidence, not a capsule:
/// overflowing it records one sticky marker instead of refusing the compile.
pub(crate) const MAX_JOURNAL_EVENTS: usize = 262_144;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LookupVia {
    Overlay,
    Local,
    Direct,
    Database,
    Disk,
}

#[derive(Clone, Debug)]
pub(crate) enum LookupOutcome {
    Present { path: PathBuf, via: LookupVia },
    Absent,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ReadMode {
    /// Whole-file read for an ordinary source/package level.  `lines` is the
    /// number of buffered physical lines; the scanner consumes a prefix.
    Source { lines: usize },
    /// Whole-file read through a raw or resource seam.
    Whole,
    /// A raw `\pdffiledump` observation.  The implementation materializes the
    /// logical file, but the journal records the requested/returned range.
    Range {
        offset: usize,
        requested: usize,
        returned: usize,
    },
    /// A whole-file digest observation.
    Digest,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PublishRole {
    Log,
    Output,
    Pdf,
}

impl PublishRole {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            PublishRole::Log => "log",
            PublishRole::Output => "output",
            PublishRole::Pdf => "pdf",
        }
    }
}

#[derive(Clone, Debug)]
pub(crate) enum JournalEvent {
    Lookup {
        format: Format,
        name: Vec<u8>,
        outcome: LookupOutcome,
    },
    SourceOverlay {
        target: PathBuf,
        bytes: usize,
    },
    SourceOpen {
        file_index: usize,
        target: PathBuf,
        prefetched_bytes: usize,
        lines: usize,
    },
    SourceConsumed {
        file_index: usize,
        target: PathBuf,
        consumed_lines: usize,
    },
    OpenInput {
        stream: u8,
        target: PathBuf,
        bytes: usize,
        lines: usize,
    },
    InputConsumed {
        stream: u8,
        target: PathBuf,
        consumed_lines: usize,
    },
    Read {
        target: PathBuf,
        mode: ReadMode,
        result_len: usize,
    },
    Stat {
        target: PathBuf,
        len: Option<u64>,
        modified: Option<i64>,
    },
    OutputOpen {
        stream: u8,
        target: PathBuf,
        created: bool,
        preexisting_symlink: bool,
    },
    OutputWrite {
        stream: u8,
        position: usize,
        len: usize,
        total: usize,
    },
    OutputClose {
        stream: u8,
    },
    LogOpen {
        target: PathBuf,
    },
    PdfWrite {
        target: PathBuf,
        len: usize,
    },
    Publish {
        role: PublishRole,
        target: PathBuf,
        len: usize,
    },
    PublishRefused {
        role: PublishRole,
        target: PathBuf,
        reason: String,
    },
    PublishFailed {
        role: PublishRole,
        target: PathBuf,
        reason: String,
    },
    JournalOverflow,
}

#[derive(Default, Clone)]
pub(crate) struct Journal {
    events: Vec<JournalEvent>,
    overflowed: bool,
}

impl Journal {
    pub(crate) fn record(&mut self, event: JournalEvent) {
        if self.overflowed {
            return;
        }
        if self.events.len() >= MAX_JOURNAL_EVENTS {
            self.overflowed = true;
            self.events.push(JournalEvent::JournalOverflow);
            return;
        }
        self.events.push(event);
    }

    pub(crate) fn events(&self) -> &[JournalEvent] {
        &self.events
    }

    pub(crate) fn overflowed(&self) -> bool {
        self.overflowed
    }

    pub(crate) fn clear(&mut self) {
        self.events.clear();
        self.overflowed = false;
    }

    pub(crate) fn take_events(&mut self) -> Vec<JournalEvent> {
        std::mem::take(&mut self.events)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Target {
    /// Canonical identity: followed target for an existing path, canonical
    /// parent plus final name for an absent one.
    pub(crate) id: PathBuf,
    /// Path used to open/read/write.  For a symlink this is the followed
    /// target, which preserves the link itself.
    pub(crate) path: PathBuf,
    /// The path spelling as TeX named it, made absolute under the session
    /// cwd.  Publication checks this directory entry for retargeting.
    pub(crate) entry_path: PathBuf,
    /// Raw symlink value observed at the directory entry, if any.
    pub(crate) symlink: Option<PathBuf>,
    /// Device/inode identity of an existing regular target.
    pub(crate) inode: Option<(u64, u64)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TargetKind {
    Absent,
    Regular { nlink: u64 },
    Other,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct BaseState {
    pub(crate) kind: TargetKind,
    /// Logical modification time for reads of the current view.
    pub(crate) mtime: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum EntryOrigin {
    /// A read-only source overlay installed by the session request.
    Source,
    /// An attempt output (`\openout`, log or PDF).
    Output,
}

#[derive(Clone)]
pub(crate) struct FileEntry {
    pub(crate) target: Target,
    pub(crate) base: BaseState,
    pub(crate) origin: EntryOrigin,
    pub(crate) bytes: Vec<u8>,
    pub(crate) dirty: bool,
    /// Logical mtime used for files this attempt created.
    pub(crate) mtime: i64,
    /// Content revision for released-PDF identity.
    pub(crate) generation: u64,
    /// Optional SHA-256 digest of `bytes`, valid only when its generation
    /// matches `self.generation`.  Populated only when another exact path
    /// (such as `ObservationLedger`) has already hashed `bytes`, and cleared
    /// on every mutation of `bytes`.
    pub(crate) bytes_sha256: Option<(u64, [u8; 32])>,
    /// Bound once for outputs, not on every read/lookup. An absent final
    /// target still needs an unchanged parent directory at publication.
    publication_parent: Option<(u64, u64)>,
}

impl FileEntry {
    pub(crate) fn cached_sha256(&self) -> Option<[u8; 32]> {
        self.bytes_sha256
            .filter(|(generation, _)| *generation == self.generation)
            .map(|(_, digest)| digest)
    }
}

/// Native `Host::open_out` uses a `BufWriter` with an 8 KiB buffer.  Reads
/// and stats see only flushed bytes until close/the buffer fills.
const OUTPUT_BUFFER_CAPACITY: usize = 8 * 1024;

#[derive(Clone, Debug)]
pub(crate) struct OutputHandle {
    pub(crate) stream: u8,
    pub(crate) target: PathBuf,
    /// Logical file offset of the next buffered byte.
    pub(crate) position: usize,
    pub(crate) buffer: Vec<u8>,
}

#[derive(Clone, Debug)]
pub(crate) struct PublishedFile {
    pub(crate) path: PathBuf,
    pub(crate) bytes: usize,
}

struct PlannedWrite {
    role: PublishRole,
    id: PathBuf,
    entry_path: PathBuf,
    strategy: WriteStrategy,
    before: KnownFileState,
}

struct PlannedParent {
    before: DirectoryIdentity,
    before_entries: Vec<DirectoryEntryFacts>,
    creates_entry: bool,
    first_role: PublishRole,
    first_path: PathBuf,
}

struct OwnWritePlan {
    writes: Vec<PlannedWrite>,
    parents: Vec<PlannedParent>,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Committed {
    pub(crate) log: Option<PublishedFile>,
    pub(crate) outputs: Vec<PublishedFile>,
    pub(crate) pdf: Option<PublishedFile>,
    pub(crate) journal: Vec<JournalEvent>,
    /// Exact verified own-write delta, present only when the opt-in receipt
    /// producer was armed.  The ordinary/disabled path leaves this `None`.
    pub(crate) own_writes: Option<OwnWriteDelta>,
    /// Publication head reached by a fully verified continuity commit.
    pub(crate) continuity_head: Option<u64>,
    /// Opaque branch-bound proof minted only for a verified continuity branch
    /// commit.  `None` for ordinary and unedited commits.
    pub(crate) continuity_seal: Option<ContinuityCommitSeal>,
}

impl Committed {
    pub(crate) fn published(&self) -> Vec<PublishedFile> {
        let mut all = Vec::new();
        if let Some(log) = &self.log {
            all.push(log.clone());
        }
        all.extend(self.outputs.iter().cloned());
        if let Some(pdf) = &self.pdf {
            all.push(pdf.clone());
        }
        all
    }
}

#[derive(Clone, Debug)]
pub(crate) enum CommitError {
    /// Fatal interpreter/backend attempt; discarded by policy.
    FatalAttempt,
    /// The attempt never reached a successful completion boundary (it is
    /// still prepared, running or paused).  Nothing was published.
    NotFinished,
    /// Nothing was published.  A preflight condition was known before the
    /// first durable side effect.
    Preflight {
        role: PublishRole,
        path: PathBuf,
        reason: String,
    },
    /// The admitted edit epoch changed after derivation (or a late
    /// unreceipted observation poisoned the branch).  Nothing was published.
    EditEpochChanged { first: String },
    /// Part of the transaction is durable.  There is deliberately no
    /// crash-atomic multi-file promise.
    Partial {
        published: Vec<PublishedFile>,
        role: PublishRole,
        path: PathBuf,
        reason: String,
        /// True when a direct write may have truncated or partially rewritten
        /// this target before failing.
        target_may_be_partial: bool,
    },
    /// Continuity is opted in but no verified world/admission is bound yet.
    /// Refused before the first durable write.
    ContinuityNotReady { reason: String },
    /// A continuity output condition is unsupported before the first durable
    /// write (for example a symlink or multiply linked target).
    ContinuityRefused {
        role: PublishRole,
        path: PathBuf,
        reason: String,
    },
    /// Continuity cannot establish the post-write receipt/world.  Bytes may
    /// already be durable; there is deliberately no rollback.
    ContinuityUnknown {
        published: Vec<PublishedFile>,
        role: PublishRole,
        path: PathBuf,
        reason: String,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum MetadataProbe {
    Generic,
    Size,
    ModDate,
}

/// Private file-layer witness: only `FileLayer::commit` constructs this, after
/// a verified receipt has applied and advanced the owner head.  It makes the
/// opaque branch seal non-forgeable by callers or tests.
pub(crate) struct VerifiedCommitWitness(());

/// One attempt-local file view.
#[derive(Clone)]
pub(crate) struct FileLayer {
    pub(crate) cwd: PathBuf,
    pub(crate) output_root: PathBuf,
    resolver: Arc<Kpse>,
    overlay: BTreeMap<PathBuf, FileEntry>,
    journal: Journal,
    /// Logical mtime for files created/truncated by this attempt.
    attempt_secs: i64,
    log: Option<PathBuf>,
    log_buffer: Vec<u8>,
    pdf: Option<PathBuf>,
    source_lines: HashMap<usize, (PathBuf, usize)>,
    input_streams: HashMap<u8, (Vec<Vec<u8>>, usize, PathBuf)>,
    handles: HashMap<u8, OutputHandle>,
    /// Opt-in typed external-observation owner.  Disabled producers are
    /// no-ops; the ordinary path never hashes or walks for it.
    ledger: ObservationLedger,
    /// Source origin captured by the read that returned the bytes, consumed
    /// by the immediately following `note_source_open`.
    pending_source_read: Option<(TargetIdentity, SourceOrigin)>,
    /// Branch-private edit readset/guard installed only by an admitted
    /// edited derivation.
    edit_guard: Option<EditGuard>,
    /// Opt-in exact own-write receipt producer.  Disabled is the ordinary
    /// path: commit performs no extra stats, reads or hashes.
    capture_own_writes: bool,
    /// Complete continuity guard; present only when every admission, source,
    /// world and receipt condition is bound.
    continuity: Option<ContinuityCommitGuard>,
    #[cfg(test)]
    fail_after_publish: Option<usize>,
    #[cfg(test)]
    fail_own_write_verification_after: Option<usize>,
    #[cfg(test)]
    inject_directory_entry_after_publish: Option<PathBuf>,
}

impl FileLayer {
    pub(crate) fn new(
        cwd: PathBuf,
        output_root: PathBuf,
        resolver: Arc<Kpse>,
        attempt_secs: i64,
    ) -> FileLayer {
        Self::with_policy(
            cwd,
            output_root,
            resolver,
            attempt_secs,
            ObservationPolicy::Disabled,
        )
    }

    pub(crate) fn with_policy(
        cwd: PathBuf,
        output_root: PathBuf,
        resolver: Arc<Kpse>,
        attempt_secs: i64,
        observation: ObservationPolicy,
    ) -> FileLayer {
        FileLayer {
            cwd,
            output_root,
            resolver,
            overlay: BTreeMap::new(),
            journal: Journal::default(),
            attempt_secs,
            log: None,
            log_buffer: Vec::new(),
            pdf: None,
            source_lines: HashMap::new(),
            input_streams: HashMap::new(),
            handles: HashMap::new(),
            ledger: ObservationLedger::new(observation),
            pending_source_read: None,
            edit_guard: None,
            capture_own_writes: false,
            continuity: None,
            #[cfg(test)]
            fail_after_publish: None,
            #[cfg(test)]
            fail_own_write_verification_after: None,
            #[cfg(test)]
            inject_directory_entry_after_publish: None,
        }
    }

    /// Arm the exact own-write receipt producer.  This is only meaningful
    /// once a future admission binds a verified world; P0 commit wiring does
    /// not arm it, so ordinary/disabled publications are unchanged.
    pub(crate) fn arm_own_write_capture(&mut self) {
        self.capture_own_writes = true;
    }

    pub(crate) fn bind_continuity_guard(&mut self, guard: ContinuityCommitGuard) {
        self.continuity = Some(guard);
        self.capture_own_writes = true;
    }

    /// Rebind only physical output preconditions from the verified derived
    /// world.  Buffers, positions, logical mtime, generations, aliases,
    /// handles, journal and ledger are untouched.
    pub(crate) fn rebind_output_preconditions(
        &mut self,
        world: &ExpectedLocalWorld,
        main: &MainSourceIdentity,
    ) -> Result<(), String> {
        world.validate_root_identities().map_err(|error| error.to_string())?;
        let ids: Vec<PathBuf> = self
            .overlay
            .iter()
            .filter(|(_, entry)| entry.origin == EntryOrigin::Output)
            .map(|(id, _)| id.clone())
            .collect();
        for id in ids {
            let (base_kind, target_id, target_entry, target_inode, target_symlink) = {
                let entry = self.overlay.get(&id).ok_or_else(|| {
                    format!("output entry {} disappeared during rebind", id.display())
                })?;
                (
                    entry.base.kind,
                    entry.target.id.clone(),
                    entry.target.entry_path.clone(),
                    entry.target.inode,
                    entry.target.symlink.clone(),
                )
            };
            if target_symlink.is_some() {
                return Err(format!(
                    "continuity output {} is a symlink",
                    target_entry.display()
                ));
            }
            if main.protects(&target_id, target_inode) {
                return Err(format!(
                    "continuity output {} aliases the main source",
                    target_entry.display()
                ));
            }
            let found = world
                .entry_for_path(&target_id)
                .or_else(|| world.entry_for_path(&target_entry));
            match (base_kind, found) {
                (_, Some(captured))
                    if captured.kind == super::observation::LocalKind::Regular
                        && captured.nlink == Some(1) =>
                {
                    let Some((dev, ino)) = captured.inode else {
                        return Err(format!(
                            "captured output {} lacks an inode",
                            target_entry.display()
                        ));
                    };
                    let entry = self
                        .overlay
                        .get_mut(&id)
                        .expect("output entry still present");
                    entry.target.inode = Some((dev, ino));
                    entry.base.kind = TargetKind::Regular { nlink: 1 };
                    entry.publication_parent = Some(world.publication_parent_identity(
                        parent_of(&entry.target.entry_path)
                    ).ok_or_else(|| "output parent has no verified identity".to_string())?);
                }
                (TargetKind::Absent, None) => {
                    // Still absent in the verified world: the normal
                    // same-directory new-rename strategy applies.
                }
                _ => {
                    return Err(format!(
                        "continuity output {} has no compatible regular world entry",
                        target_entry.display()
                    ));
                }
            }
        }
        Ok(())
    }

    pub(crate) fn journal(&self) -> &Journal {
        &self.journal
    }

    pub(crate) fn ledger(&self) -> &ObservationLedger {
        &self.ledger
    }

    pub(crate) fn bind_resolver_baseline(
        &mut self,
        baseline: impl Into<Arc<ResolverBaselineIdentity>>,
    ) {
        self.ledger.bind_resolver_baseline(baseline);
    }

    /// Freeze captured ledger entries into immutable shared prefix storage.
    pub(crate) fn freeze_observation_ledger_shared(&mut self) {
        self.ledger.freeze_shared();
    }

    #[cfg(test)]
    pub(crate) fn unshare_observation_ledger_for_test(&mut self) {
        self.ledger.unshare_for_test();
    }

    /// Capture the bounded local-document baseline once, at snapshot time.
    /// Disabled sessions skip it entirely.  Overflow only makes future edit
    /// reuse unavailable; normal continuation is unchanged.
    pub(crate) fn capture_local_baseline_if_enabled(&mut self) {
        if self.ledger.enabled() && self.ledger.local_baseline().is_none() {
            self.ledger
                .capture_local_baseline(&[self.cwd.clone(), self.output_root.clone()]);
        }
    }

    pub(crate) fn source_overlay_bytes(&self, id: &Path) -> Option<Vec<u8>> {
        self.overlay
            .get(id)
            .or_else(|| {
                self.overlay
                    .values()
                    .find(|entry| entry.target.id == id && entry.origin == EntryOrigin::Source)
            })
            .filter(|entry| entry.origin == EntryOrigin::Source)
            .map(|entry| entry.bytes.clone())
    }

    pub(crate) fn replace_source_overlay_bytes(
        &mut self,
        id: &Path,
        bytes: Vec<u8>,
    ) -> Result<(), String> {
        let key = if self.overlay.contains_key(id) {
            Some(id.to_path_buf())
        } else {
            self.overlay
                .iter()
                .find(|(_, entry)| entry.target.id == id && entry.origin == EntryOrigin::Source)
                .map(|(key, _)| key.clone())
        };
        let entry = key
            .and_then(|key| self.overlay.get_mut(&key))
            .ok_or_else(|| format!("source overlay missing for {}", id.display()))?;
        if entry.origin != EntryOrigin::Source {
            return Err(format!("target {} is not a source overlay", id.display()));
        }
        entry.bytes = bytes;
        entry.bytes_sha256 = None;
        entry.dirty = false;
        Ok(())
    }

    pub(crate) fn rebind_resolver(&mut self, resolver: Arc<Kpse>) {
        self.resolver = resolver;
    }

    pub(crate) fn install_edit_guard(&mut self, guard: EditGuard) {
        self.edit_guard = Some(guard);
    }

    pub(crate) fn install_derived_edit_guard(&mut self, mut guard: EditGuard) {
        if let Some(previous) = self.edit_guard.take() {
            guard.inherit_late_obligations(previous);
        }
        self.edit_guard = Some(guard);
    }

    pub(crate) fn edit_guard(&self) -> Option<&EditGuard> {
        self.edit_guard.as_ref()
    }

    /// Revalidate the installed `EditGuard` without flushing or publishing any
    /// attempt-local outputs.
    pub(crate) fn revalidate_edit_guard(&mut self) -> Result<(), CommitError> {
        if self.edit_guard.is_some() {
            let mut guard = self.edit_guard.take().expect("checked");
            let result = guard.revalidate(self);
            self.edit_guard = Some(guard);
            if let Err(mismatch) = result {
                return Err(CommitError::EditEpochChanged {
                    first: mismatch.to_string(),
                });
            }
        }
        Ok(())
    }

    #[cfg(test)]
    pub(crate) fn edit_guard_mut(&mut self) -> Option<&mut EditGuard> {
        self.edit_guard.as_mut()
    }

    pub(crate) fn output_aliases(&self, id: &Path) -> bool {
        self.overlay
            .values()
            .any(|entry| entry.origin == EntryOrigin::Output && entry.target.id == id)
    }

    pub(crate) fn output_aliases_child(
        &self,
        child: &super::continuity::AdmittedChildEdit,
    ) -> Option<PathBuf> {
        for entry in self.overlay.values() {
            if entry.origin != EntryOrigin::Output {
                continue;
            }
            if target_aliases_child(&entry.target, child) {
                return Some(entry.target.entry_path.clone());
            }
            let current = self.resolve(&entry.target.entry_path);
            if target_aliases_child(&current, child) {
                return Some(entry.target.entry_path.clone());
            }
        }
        None
    }

    fn guard_output(&mut self, target: &Target) {
        if let Some(guard) = self.edit_guard.as_mut() {
            guard.check_output(target);
        }
    }

    fn guard_lookup(
        &mut self,
        request: &[u8],
        format: Format,
        origin: Option<LookupVia>,
        target: Option<&TargetIdentity>,
    ) {
        if let Some(guard) = self.edit_guard.as_mut() {
            guard.check_lookup(request, format, origin, target, target.is_none());
        }
    }

    fn guard_read(&mut self, target: &Target, data: &[u8], phase: ReadPhase) {
        if let Some(guard) = self.edit_guard.as_mut() {
            guard.check_read(target, data, phase);
        }
    }

    fn guard_metadata(
        &mut self,
        target: &Target,
        len: u64,
        mtime: Option<i64>,
        inode: Option<(u64, u64)>,
        nlink: Option<u64>,
        phase: ReadPhase,
    ) {
        if let Some(guard) = self.edit_guard.as_mut() {
            guard.check_metadata(target, len, mtime, inode, nlink, phase);
        }
    }

    /// Test-only view of the attempt-local output union without publishing.
    /// It flushes this layer only; callers use a snapshot-derived branch so a
    /// paused original is never disturbed.
    #[cfg(test)]
    pub(crate) fn artifact_bytes(&mut self) -> Vec<(String, Vec<u8>)> {
        self.flush_outputs();
        self.flush_log_buffer();
        let mut out: Vec<(String, Vec<u8>)> = self
            .overlay
            .iter()
            .filter(|(_, entry)| entry.origin == EntryOrigin::Output && entry.dirty)
            .map(|(_, entry)| {
                let name = entry
                    .target
                    .entry_path
                    .file_name()
                    .map(|name| name.to_string_lossy().into_owned())
                    .unwrap_or_else(|| entry.target.entry_path.display().to_string());
                (name, entry.bytes.clone())
            })
            .collect();
        out.sort_by(|a, b| a.0.cmp(&b.0));
        out
    }

    fn absolute(&self, path: &Path) -> PathBuf {
        if path.is_absolute() {
            path.to_path_buf()
        } else {
            self.cwd.join(path)
        }
    }

    fn entry_for_target(&self, target: &Target) -> Option<&FileEntry> {
        self.overlay.get(&target.id).or_else(|| {
            target.inode.and_then(|inode| {
                self.overlay
                    .values()
                    .find(|entry| entry.target.inode == Some(inode))
            })
        })
    }

    fn absolute_cow<'a>(&self, path: &'a Path) -> std::borrow::Cow<'a, Path> {
        if path.is_absolute() {
            std::borrow::Cow::Borrowed(path)
        } else {
            std::borrow::Cow::Owned(self.cwd.join(path))
        }
    }

    fn overlay_has_exact_file_name(&self, name: &std::ffi::OsStr) -> bool {
        self.overlay
            .keys()
            .any(|id| id.file_name() == Some(name))
    }

    fn has_overlay_path(&self, path: &Path) -> bool {
        if self.overlay.is_empty() {
            return false;
        }
        let entry_path = self.absolute_cow(path);
        match std::fs::symlink_metadata(&entry_path) {
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
                if let Some(file_name) = final_normal_name(&entry_path) {
                    if !self.overlay_has_exact_file_name(file_name) {
                        return false;
                    }
                    let id = canonical_or_parent(&entry_path);
                    return self.overlay.contains_key(&id);
                }
                self.entry_for_target(&self.resolve(path)).is_some()
            }
            _ => self.entry_for_target(&self.resolve(path)).is_some(),
        }
    }

    /// Canonical identity for an arbitrary spelling.  Missing finals use the
    /// canonical parent plus the final name; symlinks are followed, while the
    /// no-follow spelling is retained for publication checks.
    fn resolve(&self, path: &Path) -> Target {
        let entry_path = self.absolute(path);
        let symlink = std::fs::symlink_metadata(&entry_path)
            .ok()
            .filter(|meta| meta.file_type().is_symlink())
            .and_then(|_| std::fs::read_link(&entry_path).ok());
        let followed = if let Some(link) = &symlink {
            if link.is_absolute() {
                link.clone()
            } else {
                entry_path
                    .parent()
                    .unwrap_or_else(|| Path::new("."))
                    .join(link)
            }
        } else {
            entry_path.clone()
        };
        let id = canonical_or_parent(&followed);
        let inode = std::fs::metadata(&id).ok().and_then(|meta| {
            use std::os::unix::fs::MetadataExt;
            meta.is_file().then(|| (meta.dev(), meta.ino()))
        });
        Target {
            path: id.clone(),
            id,
            entry_path,
            symlink,
            inode,
        }
    }

    fn base_state(&self, target: &Target) -> BaseState {
        let meta = std::fs::metadata(&target.path).ok();
        let kind = match &meta {
            None => TargetKind::Absent,
            Some(meta) if meta.is_file() => {
                use std::os::unix::fs::MetadataExt;
                TargetKind::Regular {
                    nlink: meta.nlink(),
                }
            }
            Some(_) => TargetKind::Other,
        };
        let mtime = meta
            .and_then(|meta| meta.modified().ok())
            .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_secs() as i64)
            .unwrap_or(self.attempt_secs);
        BaseState { kind, mtime }
    }

    pub(crate) fn install_source(&mut self, logical_path: &Path, bytes: Vec<u8>) {
        let target = self.resolve(logical_path);
        let base = self.base_state(&target);
        // Unsaved source bytes describe a file staged at attempt start.
        let mtime = self.attempt_secs;
        self.journal.record(JournalEvent::SourceOverlay {
            target: target.id.clone(),
            bytes: bytes.len(),
        });
        self.overlay.insert(
            target.id.clone(),
            FileEntry {
                target,
                base,
                origin: EntryOrigin::Source,
                bytes,
                dirty: false,
                mtime,
                generation: 0,
                bytes_sha256: None,
                publication_parent: None,
            },
        );
    }

    /// Event-time phase for a read/stat of this target.  Overlay origin and
    /// generation are stamped here, never inferred later from a path list.
    fn read_phase(&self, target: &Target) -> ReadPhase {
        match self.entry_for_target(target) {
            Some(entry) if entry.origin == EntryOrigin::Source => ReadPhase::SourceOverlay,
            Some(entry) => ReadPhase::OwnedOutput {
                generation: entry.generation,
            },
            None => ReadPhase::ExternalInputBaseline,
        }
    }

    fn record_lookup(
        &mut self,
        request: &[u8],
        format: Format,
        outcome: Option<(&PathBuf, LookupVia, TargetIdentity)>,
    ) {
        if !self.ledger.enabled() {
            return;
        }
        match outcome {
            Some((_path, via, target)) => self.ledger.record(|seq| Observation::Lookup {
                seq,
                request: request.to_vec(),
                format,
                origin: Some(via),
                target: Some(target),
                absence: false,
            }),
            None => self.ledger.record(|seq| Observation::Lookup {
                seq,
                request: request.to_vec(),
                format,
                origin: None,
                target: None,
                absence: true,
            }),
        }
    }

    /// Attempt lookup.  Local overlay entries shadow the disk only where the
    /// native local-first rule would have selected that local path.
    pub(crate) fn find_file(&mut self, name: &str, format: Format) -> Option<(PathBuf, String)> {
        let local = self.absolute(Path::new(name));
        let display = crate::host::local_display(name);
        let local_missing = matches!(
            std::fs::symlink_metadata(&local),
            Err(err) if err.kind() == std::io::ErrorKind::NotFound
        );
        let may_be_overlay = !self.overlay.is_empty()
            && (!local_missing
                || final_normal_name(&local)
                    .is_none_or(|file_name| self.overlay_has_exact_file_name(file_name)));
        let local_target = if may_be_overlay {
            let target = self.resolve(&local);
            if self.entry_for_target(&target).is_some() {
                self.journal.record(JournalEvent::Lookup {
                    format,
                    name: name.as_bytes().to_vec(),
                    outcome: LookupOutcome::Present {
                        path: local.clone(),
                        via: LookupVia::Overlay,
                    },
                });
                if self.ledger.enabled() {
                    let identity = TargetIdentity::overlay(&target);
                    self.guard_lookup(
                        name.as_bytes(),
                        format,
                        Some(LookupVia::Overlay),
                        Some(&identity),
                    );
                    self.record_lookup(
                        name.as_bytes(),
                        format,
                        Some((&local, LookupVia::Overlay, identity)),
                    );
                }
                return Some((PathBuf::from(name), display));
            }
            Some(target)
        } else {
            None
        };
        if !local_missing && crate::host::readable_input(&local) {
            let local_target = local_target.unwrap_or_else(|| self.resolve(&local));
            self.journal.record(JournalEvent::Lookup {
                format,
                name: name.as_bytes().to_vec(),
                outcome: LookupOutcome::Present {
                    path: local.clone(),
                    via: LookupVia::Local,
                },
            });
            if self.ledger.enabled() {
                let identity = TargetIdentity::capture(&local_target);
                self.guard_lookup(
                    name.as_bytes(),
                    format,
                    Some(LookupVia::Local),
                    Some(&identity),
                );
                self.record_lookup(
                    name.as_bytes(),
                    format,
                    Some((&local, LookupVia::Local, identity)),
                );
            }
            return Some((PathBuf::from(name), display));
        }
        let resolver = self.resolver.clone();
        let found = resolver.find_with_overlay(
            name.as_bytes(),
            format,
            &|path| self.has_overlay_path(path),
            &|| self.overlay.keys().cloned().collect(),
        );
        match found {
            Some((found, origin)) => {
                let resolved = self.absolute(&found);
                let target = self.resolve(&resolved);
                let via = if self.entry_for_target(&target).is_some() {
                    LookupVia::Overlay
                } else {
                    match origin {
                        SearchOrigin::Direct => LookupVia::Direct,
                        SearchOrigin::Database => LookupVia::Database,
                        SearchOrigin::Disk => LookupVia::Disk,
                    }
                };
                if via != LookupVia::Overlay && !crate::host::readable_input(&resolved) {
                    self.journal.record(JournalEvent::Lookup {
                        format,
                        name: name.as_bytes().to_vec(),
                        outcome: LookupOutcome::Absent,
                    });
                    self.guard_lookup(name.as_bytes(), format, None, None);
                    self.record_lookup(name.as_bytes(), format, None);
                    return None;
                }
                self.journal.record(JournalEvent::Lookup {
                    format,
                    name: name.as_bytes().to_vec(),
                    outcome: LookupOutcome::Present {
                        path: found.clone(),
                        via,
                    },
                });
                if self.ledger.enabled() {
                    let identity = if via == LookupVia::Overlay {
                        TargetIdentity::overlay(&target)
                    } else {
                        TargetIdentity::capture(&target)
                    };
                    self.guard_lookup(name.as_bytes(), format, Some(via), Some(&identity));
                    self.record_lookup(name.as_bytes(), format, Some((&found, via, identity)));
                }
                let display = crate::host::local_display(&found.to_string_lossy());
                Some((found, display))
            }
            None => {
                self.journal.record(JournalEvent::Lookup {
                    format,
                    name: name.as_bytes().to_vec(),
                    outcome: LookupOutcome::Absent,
                });
                self.guard_lookup(name.as_bytes(), format, None, None);
                self.record_lookup(name.as_bytes(), format, None);
                None
            }
        }
    }

    pub(crate) fn find_file_bytes(
        &mut self,
        name: &[u8],
        format: Format,
    ) -> Option<(PathBuf, String)> {
        // Native UTF-8 lookup applies the configured search path before the
        // byte-only local suffix fallback. Keep that precedence in sessions.
        if let Ok(text) = std::str::from_utf8(name) {
            return self.find_file(text, format);
        }
        use std::os::unix::ffi::OsStrExt;
        let exact = self.absolute(Path::new(std::ffi::OsStr::from_bytes(name)));
        let exact_target = self.resolve(&exact);
        let exact_name = Path::new(std::ffi::OsStr::from_bytes(name)).to_path_buf();
        if self.entry_for_target(&exact_target).is_some() {
            self.journal.record(JournalEvent::Lookup {
                format,
                name: name.to_vec(),
                outcome: LookupOutcome::Present {
                    path: exact.clone(),
                    via: LookupVia::Overlay,
                },
            });
            if self.ledger.enabled() {
                let identity = TargetIdentity::overlay(&exact_target);
                self.guard_lookup(name, format, Some(LookupVia::Overlay), Some(&identity));
                self.record_lookup(name, format, Some((&exact, LookupVia::Overlay, identity)));
            }
            return Some((
                exact_name.clone(),
                crate::host::local_display(&exact_name.to_string_lossy()),
            ));
        }
        if crate::host::readable_input(&exact) {
            self.journal.record(JournalEvent::Lookup {
                format,
                name: name.to_vec(),
                outcome: LookupOutcome::Present {
                    path: exact.clone(),
                    via: LookupVia::Local,
                },
            });
            if self.ledger.enabled() {
                let identity = TargetIdentity::capture(&exact_target);
                self.guard_lookup(name, format, Some(LookupVia::Local), Some(&identity));
                self.record_lookup(name, format, Some((&exact, LookupVia::Local, identity)));
            }
            return Some((
                exact_name,
                crate::host::local_display(
                    &Path::new(std::ffi::OsStr::from_bytes(name)).to_string_lossy(),
                ),
            ));
        }
        for variant in crate::host::byte_name_variants(name, format) {
            let variant_path = Path::new(std::ffi::OsStr::from_bytes(&variant)).to_path_buf();
            let path = self.absolute(&variant_path);
            let target = self.resolve(&path);
            if self.entry_for_target(&target).is_some() || crate::host::readable_input(&path) {
                let via = if self.entry_for_target(&target).is_some() {
                    LookupVia::Overlay
                } else {
                    LookupVia::Local
                };
                self.journal.record(JournalEvent::Lookup {
                    format,
                    name: name.to_vec(),
                    outcome: LookupOutcome::Present {
                        path: path.clone(),
                        via,
                    },
                });
                if self.ledger.enabled() {
                    let identity = if via == LookupVia::Overlay {
                        TargetIdentity::overlay(&target)
                    } else {
                        TargetIdentity::capture(&target)
                    };
                    self.guard_lookup(name, format, Some(via), Some(&identity));
                    self.record_lookup(name, format, Some((&path, via, identity)));
                }
                return Some((
                    variant_path.clone(),
                    crate::host::local_display(&variant_path.to_string_lossy()),
                ));
            }
        }
        self.journal.record(JournalEvent::Lookup {
            format,
            name: name.to_vec(),
            outcome: LookupOutcome::Absent,
        });
        self.guard_lookup(name, format, None, None);
        self.record_lookup(name, format, None);
        None
    }

    /// Read the current logical bytes for a path.  The overlay wins; otherwise
    /// the read goes to the current on-disk object (never a stale memo).
    pub(crate) fn read_source_lines(
        &mut self,
        path: &Path,
        xord: &[u8; 256],
    ) -> (Vec<u8>, Vec<Vec<u8>>) {
        let target = self.resolve(path);
        let data = match self.entry_for_target(&target) {
            Some(entry) => entry.bytes.clone(),
            None => std::fs::read(&target.path).unwrap_or_default(),
        };
        let lines = crate::host::split_lines(&data, true, xord);
        self.pending_source_read = if self.ledger.enabled() {
            let origin = match self.entry_for_target(&target) {
                Some(entry) if entry.origin == EntryOrigin::Source => SourceOrigin::SourceOverlay,
                Some(entry) if entry.origin == EntryOrigin::Output => SourceOrigin::OutputOverlay,
                _ => SourceOrigin::Disk,
            };
            let identity = match origin {
                SourceOrigin::Disk => TargetIdentity::capture(&target),
                SourceOrigin::SourceOverlay | SourceOrigin::OutputOverlay => {
                    TargetIdentity::overlay(&target)
                }
            };
            Some((identity, origin))
        } else {
            None
        };
        let phase = self.read_phase(&target);
        self.journal.record(JournalEvent::Read {
            target: target.id.clone(),
            mode: ReadMode::Source { lines: lines.len() },
            result_len: data.len(),
        });
        self.guard_read(&target, &data, phase);
        (data, lines)
    }

    pub(crate) fn read_file(&mut self, path: &Path, mode: ReadMode) -> Option<Vec<u8>> {
        self.read_file_with_sha256(path, mode).map(|(data, _)| data)
    }

    pub(crate) fn read_file_with_sha256(
        &mut self,
        path: &Path,
        mode: ReadMode,
    ) -> Option<(Vec<u8>, Option<[u8; 32]>)> {
        let target = self.resolve(path);
        let result = match self.entry_for_target(&target) {
            Some(entry) => Some(entry.bytes.clone()),
            None => std::fs::read(&target.path).ok(),
        };
        let result_len = result.as_ref().map_or(0, Vec::len);
        self.journal.record(JournalEvent::Read {
            target: target.id.clone(),
            mode,
            result_len,
        });
        let mut whole_sha256 = None;
        if let Some(data) = &result {
            let phase = self.read_phase(&target);
            self.guard_read(&target, data, phase);
            whole_sha256 = self.observe_read(&target, mode, data, data);
        }
        result.map(|data| (data, whole_sha256))
    }

    pub(crate) fn read_range(
        &mut self,
        path: &Path,
        offset: usize,
        length: usize,
    ) -> Option<Vec<u8>> {
        let target = self.resolve(path);
        let data = match self.entry_for_target(&target) {
            Some(entry) => entry.bytes.clone(),
            None => std::fs::read(&target.path).ok()?,
        };
        let start = offset.min(data.len());
        let end = start.saturating_add(length).min(data.len());
        let result = data[start..end].to_vec();
        self.journal.record(JournalEvent::Read {
            target: target.id.clone(),
            mode: ReadMode::Range {
                offset,
                requested: length,
                returned: result.len(),
            },
            result_len: result.len(),
        });
        let phase = self.read_phase(&target);
        self.guard_read(&target, &data, phase);
        self.observe_read(
            &target,
            ReadMode::Range {
                offset,
                requested: length,
                returned: result.len(),
            },
            &result,
            &data,
        );
        Some(result)
    }

    fn observe_read(
        &mut self,
        target: &Target,
        mode: ReadMode,
        result: &[u8],
        whole: &[u8],
    ) -> Option<[u8; 32]> {
        if !self.ledger.enabled() || !self.ledger.reserve_hash(whole.len()) {
            return None;
        }
        let result_sha256 = crate::checkpoint::sha256(result);
        let whole_sha256 = if result.len() == whole.len() {
            result_sha256
        } else {
            crate::checkpoint::sha256(whole)
        };
        let phase = self.read_phase(target);
        let identity = match self.entry_for_target(target) {
            Some(_) => TargetIdentity::overlay(target),
            None => TargetIdentity::capture(target),
        };
        self.ledger.record(|seq| Observation::Read {
            seq,
            target: identity,
            mode,
            result_sha256,
            whole_sha256,
            phase,
        });
        Some(whole_sha256)
    }

    pub(crate) fn file_metadata(&mut self, path: &Path) -> Option<(u64, Option<i64>)> {
        self.observe_metadata(path, MetadataProbe::Generic)
    }

    /// `\pdffilesize` seam: returns the actual length and records one
    /// observation.  The field-sensitive profile records only a typed scalar
    /// `Size` probe; V1 `Enabled` keeps the unchanged generic full `Stat`.
    pub(crate) fn file_size(&mut self, path: &Path) -> Option<u64> {
        let kind = if self.ledger.policy().records_scalar_metadata() {
            MetadataProbe::Size
        } else {
            MetadataProbe::Generic
        };
        self.observe_metadata(path, kind).map(|(len, _)| len)
    }

    /// `\pdffilemoddate` seam: returns the actual mtime (`None` means the
    /// caller falls back to its captured epoch) and records one observation.
    pub(crate) fn file_mod_date(&mut self, path: &Path) -> Option<Option<i64>> {
        let kind = if self.ledger.policy().records_scalar_metadata() {
            MetadataProbe::ModDate
        } else {
            MetadataProbe::Generic
        };
        self.observe_metadata(path, kind)
            .map(|(_, modified)| modified)
    }

    fn observe_metadata(&mut self, path: &Path, kind: MetadataProbe) -> Option<(u64, Option<i64>)> {
        let target = self.resolve(path);
        let result = match self.entry_for_target(&target) {
            Some(entry) => Some((entry.bytes.len() as u64, Some(entry.mtime))),
            None => crate::host::Host::file_metadata(&target.path),
        };
        self.journal.record(JournalEvent::Stat {
            target: target.id.clone(),
            len: result.map(|(len, _)| len),
            modified: result.and_then(|(_, modified)| modified),
        });
        if result.is_none() {
            if matches!(kind, MetadataProbe::Generic)
                || (!self.ledger.enabled() && self.edit_guard.is_none())
            {
                return result;
            }
            // Resolved target supplied but metadata read failed.  Record the
            // observed failure shape in FieldSensitive instead of silently
            // dropping the dependency; the primitive still returns its old
            // failure/fallback value unchanged.
            let phase = self.read_phase(&target);
            if let Some(guard) = self.edit_guard.as_mut() {
                guard.check_scalar_probe(&target, &MetaProbeKind::Unavailable, phase);
            }
            if self.ledger.enabled() {
                let identity = match self.entry_for_target(&target) {
                    Some(_) => TargetIdentity::overlay(&target),
                    None => TargetIdentity::capture(&target),
                };
                self.ledger.record(|seq| Observation::MetaProbe {
                    seq,
                    target: identity,
                    probe: MetaProbeKind::Unavailable,
                    phase,
                });
            }
            return result;
        }
        if let Some((len, modified)) = result {
            if !self.ledger.enabled() && self.edit_guard.is_none() {
                return result;
            }
            let phase = self.read_phase(&target);
            let observed = TargetIdentity::capture(&target);
            let probe = match kind {
                MetadataProbe::Generic => None,
                MetadataProbe::Size => Some(MetaProbeKind::Size { len }),
                MetadataProbe::ModDate => Some(MetaProbeKind::ModDate { mtime: modified }),
            };
            match &probe {
                None => {
                    if self.edit_guard.is_some() {
                        self.guard_metadata(
                            &target,
                            len,
                            modified,
                            observed.inode,
                            observed.nlink,
                            phase,
                        );
                    }
                }
                Some(probe) => {
                    // Typed scalar runtime helper: validate the selected scalar
                    // result and provenance under the captured profile.
                    if let Some(guard) = self.edit_guard.as_mut() {
                        guard.check_scalar_probe(&target, probe, phase);
                    }
                }
            }
            if !self.ledger.enabled() {
                return result;
            }
            let identity = match self.entry_for_target(&target) {
                Some(_) => TargetIdentity::overlay(&target),
                None => observed.clone(),
            };
            match probe {
                None => self.ledger.record(|seq| Observation::Stat {
                    seq,
                    target: identity,
                    len,
                    mtime: modified,
                    inode: if matches!(phase, ReadPhase::ExternalInputBaseline) {
                        observed.inode
                    } else {
                        None
                    },
                    nlink: if matches!(phase, ReadPhase::ExternalInputBaseline) {
                        observed.nlink
                    } else {
                        None
                    },
                    phase,
                }),
                Some(probe) => self.ledger.record(|seq| Observation::MetaProbe {
                    seq,
                    target: identity,
                    probe,
                    phase,
                }),
            }
        }
        result
    }

    /// Stat identity for PDF import reuse.  Overlay entries include a content
    /// digest, so a same-length rewrite is a new released-document identity.
    pub(crate) fn stat_identity(&mut self, path: &Path) -> Option<(u64, i64, u64)> {
        let target = self.resolve(path);
        let (len, mtime, generation, bytes_digest) = match self.entry_for_target(&target) {
            Some(entry) => (
                entry.bytes.len() as u64,
                entry.mtime,
                entry.generation,
                entry
                    .cached_sha256()
                    .unwrap_or_else(|| crate::checkpoint::sha256(&entry.bytes)),
            ),
            None => {
                let (len, modified) = crate::host::Host::file_metadata(&target.path)?;
                (len, modified.unwrap_or(self.attempt_secs), 0, [0u8; 32])
            }
        };
        self.journal.record(JournalEvent::Stat {
            target: target.id.clone(),
            len: Some(len),
            modified: Some(mtime),
        });
        if !self.ledger.enabled() && self.edit_guard.is_none() {
            // Preserve the ordinary fast path: no extra metadata read.
            let len = len;
            let mtime = mtime;
            let mut identity = crate::observation_path_bytes(&target.id);
            identity.extend_from_slice(&generation.to_le_bytes());
            identity.extend_from_slice(&bytes_digest);
            let digest = crate::checkpoint::sha256(&identity);
            let ino = u64::from_le_bytes(digest[..8].try_into().expect("eight bytes"));
            return Some((len, mtime, ino));
        }
        let observed = TargetIdentity::capture(&target);
        let phase = self.read_phase(&target);
        if self.edit_guard.is_some() {
            self.guard_metadata(
                &target,
                len,
                Some(mtime),
                observed.inode,
                observed.nlink,
                phase,
            );
        }
        if self.ledger.enabled() {
            let identity = match self.entry_for_target(&target) {
                Some(_) => TargetIdentity::overlay(&target),
                None => observed.clone(),
            };
            let (inode, nlink) = if matches!(phase, ReadPhase::ExternalInputBaseline) {
                (observed.inode, observed.nlink)
            } else {
                (None, None)
            };
            self.ledger.record(|seq| Observation::Stat {
                seq,
                target: identity,
                len,
                mtime: Some(mtime),
                inode,
                nlink,
                phase,
            });
        }
        let mut identity = crate::observation_path_bytes(&target.id);
        identity.extend_from_slice(&generation.to_le_bytes());
        identity.extend_from_slice(&bytes_digest);
        let digest = crate::checkpoint::sha256(&identity);
        let ino = u64::from_le_bytes(digest[..8].try_into().expect("eight bytes"));
        Some((len, mtime, ino))
    }

    pub(crate) fn open_input(&mut self, stream: u8, path: &Path, xord: &[u8; 256]) -> bool {
        let Some(data) = self.read_file(path, ReadMode::Whole) else {
            return false;
        };
        let lines = crate::host::split_lines(&data, false, xord);
        let target = self.resolve(path);
        self.journal.record(JournalEvent::OpenInput {
            stream,
            target: target.id.clone(),
            bytes: data.len(),
            lines: lines.len(),
        });
        if self.ledger.enabled() && self.ledger.reserve_hash(data.len()) {
            let bytes_sha256 = crate::checkpoint::sha256(&data);
            let identity = match self.entry_for_target(&target) {
                Some(_) => TargetIdentity::overlay(&target),
                None => TargetIdentity::capture(&target),
            };
            let phase = self.read_phase(&target);
            self.ledger.record(|seq| Observation::OpenInput {
                seq,
                stream,
                target: identity,
                bytes_sha256,
                lines: lines.len(),
                phase,
            });
        }
        self.input_streams.insert(stream, (lines, 0, target.id));
        true
    }

    pub(crate) fn next_input_line(&mut self, stream: u8, xord: &[u8; 256]) -> Option<Vec<u8>> {
        let (lines, next, _) = self.input_streams.get_mut(&stream)?;
        if *next < lines.len() {
            let line = lines[*next].clone();
            *next += 1;
            // `xord` is applied by `split_lines`; keep the parameter for the
            // caller's symmetry with the native path.
            let _ = xord;
            Some(line)
        } else {
            None
        }
    }

    pub(crate) fn close_input(&mut self, stream: u8) {
        if let Some((_, next, target)) = self.input_streams.remove(&stream) {
            self.journal.record(JournalEvent::InputConsumed {
                stream,
                target,
                consumed_lines: next,
            });
        }
    }

    pub(crate) fn note_source_open(
        &mut self,
        file_index: usize,
        path: &Path,
        raw: &[u8],
        lines: &[Vec<u8>],
        xord: &[u8; 256],
    ) {
        let target = self.resolve(path);
        let pending = self.pending_source_read.take();
        let receipt = if self.ledger.enabled() {
            Some(match pending {
                Some((identity, origin)) if identity.id == target.id => (identity, origin),
                _ => match self.entry_for_target(&target) {
                    Some(entry) if entry.origin == EntryOrigin::Source => (
                        TargetIdentity::overlay(&target),
                        SourceOrigin::SourceOverlay,
                    ),
                    Some(entry) if entry.origin == EntryOrigin::Output => (
                        TargetIdentity::overlay(&target),
                        SourceOrigin::OutputOverlay,
                    ),
                    _ => (TargetIdentity::capture(&target), SourceOrigin::Disk),
                },
            })
        } else {
            None
        };
        self.source_lines
            .insert(file_index, (target.id.clone(), lines.len()));
        self.journal.record(JournalEvent::SourceOpen {
            file_index,
            target: target.id.clone(),
            prefetched_bytes: raw.len(),
            lines: lines.len(),
        });
        if self.ledger.enabled() && self.ledger.reserve_hash(raw.len()) {
            let (identity, origin) = receipt.expect("ledger receipt");
            let raw_sha256 = crate::checkpoint::sha256(raw);
            let xord_sha256 = crate::checkpoint::sha256(xord);
            let translated_lines_sha256 = translated_lines_sha256(lines);
            self.ledger.record(|seq| Observation::SourceOpen {
                seq,
                file_index,
                target: identity,
                origin,
                raw_len: raw.len() as u64,
                raw_sha256,
                xord_sha256,
                translated_lines_sha256,
                line_count: lines.len(),
            });
        }
    }

    pub(crate) fn note_source_consumed(&mut self, file_index: usize, consumed_lines: usize) {
        if let Some((target, _)) = self.source_lines.remove(&file_index) {
            self.journal.record(JournalEvent::SourceConsumed {
                file_index,
                target,
                consumed_lines,
            });
        }
    }

    fn aliases_source(&self, target: &Target) -> bool {
        self.overlay.values().any(|entry| {
            if entry.origin != EntryOrigin::Source {
                return false;
            }
            let same = |source: &Target| {
                source.id == target.id
                    || target
                        .inode
                        .is_some_and(|inode| source.inode == Some(inode))
            };
            same(&entry.target) || same(&self.resolve(&entry.target.entry_path))
        })
    }

    fn preflight_output(&self, target: &Target, stream: u8) -> std::io::Result<()> {
        // An admitted main source is read-only to the branch even after the
        // branch opens a new output or log/PDF target with the same canonical
        // identity or inode.
        if let Some(guard) = &self.edit_guard {
            let current_main_inode =
                std::fs::metadata(&guard.source.canonical)
                    .ok()
                    .and_then(|meta| {
                        use std::os::unix::fs::MetadataExt;
                        meta.is_file().then(|| (meta.dev(), meta.ino()))
                    });
            if target.id == guard.source.canonical
                || (target.inode.is_some()
                    && (target.inode == guard.source.inode_at_open
                        || target.inode == current_main_inode))
            {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::Unsupported,
                    "output target aliases the admitted main source",
                ));
            }
        }
        // A source overlay is read-only even when the output uses its exact
        // name, a symlink spelling, or another hardlink to the same inode.
        if self.aliases_source(target) {
            return Err(std::io::Error::new(
                std::io::ErrorKind::Unsupported,
                "output target aliases the read-only source overlay",
            ));
        }
        let existing = match std::fs::metadata(&target.path) {
            Ok(metadata) => Some(metadata),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
            Err(error) => return Err(error),
        };
        if let Some(meta) = &existing {
            if meta.is_dir() {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::IsADirectory,
                    "output path is a directory",
                ));
            }
            if !meta.is_file() {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::Unsupported,
                    format!(
                        "session output profile supports regular files only: {}",
                        target.entry_path.display()
                    ),
                ));
            }
            if !writable_path(&target.path) {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::PermissionDenied,
                    "output target is not writable",
                ));
            }
        }
        let entry_parent = parent_of(&target.entry_path);
        let target_parent = parent_of(&target.path);
        require_searchable(entry_parent)?;
        if existing.is_none() {
            if target.symlink.is_some() {
                require_searchable(target_parent)?;
                require_writable(target_parent)?;
            } else {
                if target_parent != entry_parent {
                    require_searchable(target_parent)?;
                }
                require_writable(entry_parent)?;
            }
        }
        let _ = stream;
        Ok(())
    }

    pub(crate) fn open_output(&mut self, stream: u8, name: &str) -> std::io::Result<()> {
        let target = self.resolve(Path::new(name));
        self.preflight_output(&target, stream)?;
        if let Some(inode) = target.inode {
            let conflict = self.handles.values().any(|handle| {
                handle.target != target.id
                    && self
                        .overlay
                        .get(&handle.target)
                        .is_some_and(|entry| entry.target.inode == Some(inode))
            });
            if conflict {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::Unsupported,
                    "two concurrent output handles through hardlinked names are unsupported",
                ));
            }
            if let Some(old_id) = self
                .overlay
                .iter()
                .find(|(id, entry)| {
                    **id != target.id
                        && entry.origin == EntryOrigin::Output
                        && entry.target.inode == Some(inode)
                })
                .map(|(id, _)| id.clone())
            {
                if Some(&old_id) == self.log.as_ref() || Some(&old_id) == self.pdf.as_ref() {
                    return Err(std::io::Error::new(
                        std::io::ErrorKind::Unsupported,
                        "hardlink alias of an owned log/PDF target is unsupported",
                    ));
                }
                self.overlay.remove(&old_id);
            } else if self.overlay.iter().any(|(id, entry)| {
                **id != target.id
                    && entry.origin == EntryOrigin::Source
                    && entry.target.inode == Some(inode)
            }) {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::Unsupported,
                    "output through a hardlink alias of the overlaid source is unsupported",
                ));
            }
        }
        let base = self.base_state(&target);
        let created = base.kind == TargetKind::Absent;
        self.journal.record(JournalEvent::OutputOpen {
            stream,
            target: target.id.clone(),
            created,
            preexisting_symlink: target.symlink.is_some(),
        });
        if self.ledger.enabled() {
            let identity = TargetIdentity::capture(&target);
            let preexisting_symlink = target.symlink.is_some();
            self.ledger.record(|seq| Observation::OutputVersion {
                seq,
                role: OutputRole::Output,
                event: OutputEvent::Opened,
                stream: Some(stream),
                target: identity,
                generation: 1,
                bytes_sha256: None,
                len: 0,
                created,
                preexisting_symlink,
            });
        }
        self.guard_output(&target);
        let id = target.id.clone();
        self.overlay.insert(
            id.clone(),
            FileEntry {
                target,
                base,
                origin: EntryOrigin::Output,
                bytes: Vec::new(),
                dirty: true,
                mtime: self.attempt_secs,
                generation: 1,
                bytes_sha256: None,
                publication_parent: directory_identity(parent_of(&id)),
            },
        );
        self.handles.insert(
            stream,
            OutputHandle {
                stream,
                target: id,
                position: 0,
                buffer: Vec::new(),
            },
        );
        Ok(())
    }

    pub(crate) fn open_log(&mut self, name: &str) -> std::io::Result<()> {
        let target = self.resolve(Path::new(name));
        self.preflight_output(&target, u16::MAX as u8)?;
        if let Some(inode) = target.inode {
            if self
                .overlay
                .iter()
                .any(|(id, entry)| *id != target.id && entry.target.inode == Some(inode))
            {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::Unsupported,
                    "log target is hardlinked to another owned target",
                ));
            }
        }
        let base = self.base_state(&target);
        self.journal.record(JournalEvent::LogOpen {
            target: target.id.clone(),
        });
        if self.ledger.enabled() {
            let identity = TargetIdentity::capture(&target);
            self.ledger.record(|seq| Observation::OutputVersion {
                seq,
                role: OutputRole::Log,
                event: OutputEvent::Opened,
                stream: None,
                target: identity,
                generation: 1,
                bytes_sha256: None,
                len: 0,
                created: base.kind == TargetKind::Absent,
                preexisting_symlink: target.symlink.is_some(),
            });
        }
        self.guard_output(&target);
        let id = target.id.clone();
        self.overlay.insert(
            id.clone(),
            FileEntry {
                target,
                base,
                origin: EntryOrigin::Output,
                bytes: Vec::new(),
                dirty: true,
                mtime: self.attempt_secs,
                generation: 1,
                bytes_sha256: None,
                publication_parent: directory_identity(parent_of(&id)),
            },
        );
        self.log = Some(id);
        self.log_buffer.clear();
        Ok(())
    }

    pub(crate) fn write_log(&mut self, bytes: &[u8]) {
        if self.log.is_none() {
            return;
        }
        let mut offset = 0usize;
        while offset < bytes.len() {
            if self.log_buffer.len() == OUTPUT_BUFFER_CAPACITY {
                self.flush_log_buffer();
            }
            let take = (OUTPUT_BUFFER_CAPACITY - self.log_buffer.len()).min(bytes.len() - offset);
            self.log_buffer
                .extend_from_slice(&bytes[offset..offset + take]);
            offset += take;
        }
    }

    pub(crate) fn flush_log_buffer(&mut self) {
        if self.log_buffer.is_empty() {
            return;
        }
        let Some(id) = &self.log else {
            self.log_buffer.clear();
            return;
        };
        let buffered = std::mem::take(&mut self.log_buffer);
        if let Some(entry) = self.overlay.get_mut(id) {
            entry.bytes.extend_from_slice(&buffered);
            entry.dirty = true;
            entry.generation = entry.generation.wrapping_add(1);
            entry.bytes_sha256 = None;
        }
    }

    pub(crate) fn write_output(&mut self, stream: u8, bytes: &[u8]) {
        let Some(handle) = self.handles.get(&stream) else {
            return;
        };
        let id = handle.target.clone();
        let file_position = handle.position + handle.buffer.len();
        let mut offset = 0usize;
        while offset < bytes.len() {
            let (remaining, buffer_empty) = {
                let handle = self.handles.get(&stream).expect("checked");
                (
                    OUTPUT_BUFFER_CAPACITY.saturating_sub(handle.buffer.len()),
                    handle.buffer.is_empty(),
                )
            };
            if remaining == 0 {
                self.flush_handle_buffer(stream);
                continue;
            }
            let take = remaining.min(bytes.len() - offset);
            if buffer_empty && take >= OUTPUT_BUFFER_CAPACITY {
                let position = self.handles.get(&stream).expect("checked").position;
                let Some(entry) = self.overlay.get_mut(&id) else {
                    return;
                };
                write_at(entry, position, &bytes[offset..offset + take]);
                self.handles.get_mut(&stream).expect("checked").position += take;
            } else {
                self.handles
                    .get_mut(&stream)
                    .expect("checked")
                    .buffer
                    .extend_from_slice(&bytes[offset..offset + take]);
            }
            offset += take;
        }
        let total = self.overlay.get(&id).map_or(0, |entry| entry.bytes.len());
        self.journal.record(JournalEvent::OutputWrite {
            stream,
            position: file_position,
            len: bytes.len(),
            total,
        });
        if self.ledger.enabled() && self.ledger.reserve_hash(bytes.len()) {
            if let Some(entry) = self.overlay.get(&id) {
                let identity = TargetIdentity::overlay(&entry.target);
                let generation = entry.generation;
                let written_sha256 = crate::checkpoint::sha256(bytes);
                self.ledger.record(|seq| Observation::OutputWrite {
                    seq,
                    stream,
                    target: identity,
                    generation,
                    position: file_position,
                    written_sha256,
                    written_len: bytes.len(),
                    total_len: total,
                });
            }
        }
    }

    fn flush_handle_buffer(&mut self, stream: u8) {
        let (id, position, buffered) = {
            let Some(handle) = self.handles.get_mut(&stream) else {
                return;
            };
            if handle.buffer.is_empty() {
                return;
            }
            (
                handle.target.clone(),
                handle.position,
                std::mem::take(&mut handle.buffer),
            )
        };
        let Some(entry) = self.overlay.get_mut(&id) else {
            return;
        };
        write_at(entry, position, &buffered);
        if let Some(handle) = self.handles.get_mut(&stream) {
            handle.position = position + buffered.len();
        }
    }

    pub(crate) fn is_output_open(&self, stream: u8) -> bool {
        self.handles.contains_key(&stream)
    }

    pub(crate) fn close_output(&mut self, stream: u8) {
        self.flush_handle_buffer(stream);
        let id = self
            .handles
            .get(&stream)
            .map(|handle| handle.target.clone());
        if self.handles.remove(&stream).is_some() {
            self.journal.record(JournalEvent::OutputClose { stream });
        }
        let Some(id) = id else {
            return;
        };
        if !self.ledger.enabled() {
            return;
        }
        let Some(entry) = self.overlay.get_mut(&id) else {
            return;
        };
        if !self.ledger.reserve_hash(entry.bytes.len()) {
            return;
        }
        let identity = TargetIdentity::overlay(&entry.target);
        let bytes_sha256 = entry
            .cached_sha256()
            .unwrap_or_else(|| crate::checkpoint::sha256(&entry.bytes));
        let generation = entry.generation;
        entry.bytes_sha256 = Some((generation, bytes_sha256));
        let len = entry.bytes.len();
        self.ledger.record(|seq| Observation::OutputVersion {
            seq,
            role: OutputRole::Output,
            event: OutputEvent::Closed,
            stream: Some(stream),
            target: identity,
            generation,
            bytes_sha256: Some(bytes_sha256),
            len,
            created: false,
            preexisting_symlink: false,
        });
    }

    pub(crate) fn flush_outputs(&mut self) {
        let streams: Vec<u8> = self.handles.keys().copied().collect();
        for stream in streams {
            self.flush_handle_buffer(stream);
        }
    }

    pub(crate) fn publish_pdf(&mut self, name: &str, bytes: &[u8]) -> std::io::Result<()> {
        self.publish_pdf_owned(name, bytes.to_vec())
    }

    pub(crate) fn publish_pdf_owned(&mut self, name: &str, bytes: Vec<u8>) -> std::io::Result<()> {
        let target = self.resolve(Path::new(name));
        self.preflight_output(&target, u16::MAX as u8)?;
        let id = target.id.clone();
        if Some(&id) == self.log.as_ref() {
            return Err(std::io::Error::new(
                std::io::ErrorKind::Unsupported,
                "PDF target aliases the log target",
            ));
        }
        if let Some(inode) = target.inode {
            if self
                .overlay
                .iter()
                .any(|(other, entry)| **other != id && entry.target.inode == Some(inode))
            {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::Unsupported,
                    "PDF target is hardlinked to another owned target",
                ));
            }
        }
        let base = match self.entry_for_target(&target) {
            Some(entry) => entry.base,
            None => self.base_state(&target),
        };
        self.journal.record(JournalEvent::PdfWrite {
            target: id.clone(),
            len: bytes.len(),
        });
        let cached_sha256 = if self.ledger.enabled() && self.ledger.reserve_hash(bytes.len()) {
            let identity = TargetIdentity::capture(&target);
            let bytes_sha256 = crate::checkpoint::sha256(&bytes);
            let created = base.kind == TargetKind::Absent;
            let preexisting_symlink = target.symlink.is_some();
            self.ledger.record(|seq| Observation::OutputVersion {
                seq,
                role: OutputRole::Pdf,
                event: OutputEvent::Published,
                stream: None,
                target: identity,
                generation: 1,
                bytes_sha256: Some(bytes_sha256),
                len: bytes.len(),
                created,
                preexisting_symlink,
            });
            Some((1, bytes_sha256))
        } else {
            None
        };
        self.guard_output(&target);
        self.overlay.insert(
            id.clone(),
            FileEntry {
                target,
                base,
                origin: EntryOrigin::Output,
                bytes,
                dirty: true,
                mtime: self.attempt_secs,
                generation: 1,
                bytes_sha256: cached_sha256,
                publication_parent: directory_identity(parent_of(&id)),
            },
        );
        self.pdf = Some(id);
        Ok(())
    }

    fn preflight_commit(&self, roles: &[(PublishRole, PathBuf)]) -> Result<(), CommitError> {
        for (role, id) in roles {
            let entry = self.overlay.get(id).expect("dirty entry");
            let current = self.resolve(&entry.target.entry_path);
            if self.aliases_source(&current) {
                return Err(CommitError::Preflight {
                    role: *role,
                    path: entry.target.entry_path.clone(),
                    reason: "publication target aliases the read-only source overlay".into(),
                });
            }
            if current.id != entry.target.id {
                return Err(CommitError::Preflight {
                    role: *role,
                    path: entry.target.entry_path.clone(),
                    reason: "resolved target changed (symlink chain or parent retargeted) during the attempt".into(),
                });
            }
            if directory_identity(parent_of(&current.path)) != entry.publication_parent {
                return Err(CommitError::Preflight {
                    role: *role,
                    path: entry.target.entry_path.clone(),
                    reason: "publication parent directory changed during the attempt".into(),
                });
            }
            if current.symlink != entry.target.symlink {
                return Err(CommitError::Preflight {
                    role: *role,
                    path: entry.target.entry_path.clone(),
                    reason: "directory entry changed (symlink retargeted) during the attempt"
                        .into(),
                });
            }
            if current.inode != entry.target.inode {
                return Err(CommitError::Preflight {
                    role: *role,
                    path: entry.target.entry_path.clone(),
                    reason: "target identity changed during the attempt".into(),
                });
            }
            let kind = self.base_state(&entry.target).kind;
            let same = match (entry.base.kind, kind) {
                (TargetKind::Absent, TargetKind::Absent) => true,
                (TargetKind::Regular { .. }, TargetKind::Regular { .. }) => true,
                (TargetKind::Other, TargetKind::Other) => true,
                _ => false,
            };
            if !same {
                return Err(CommitError::Preflight {
                    role: *role,
                    path: entry.target.entry_path.clone(),
                    reason: "target type changed during the attempt".into(),
                });
            }
            let parent = parent_of(&entry.target.entry_path);
            if !parent.is_dir() || require_searchable(parent).is_err() {
                return Err(CommitError::Preflight {
                    role: *role,
                    path: entry.target.entry_path.clone(),
                    reason: "output parent disappeared or is not searchable".into(),
                });
            }
            match entry.base.kind {
                TargetKind::Absent if entry.target.symlink.is_some() => {
                    let target_parent = parent_of(&entry.target.path);
                    if !target_parent.is_dir()
                        || require_searchable(target_parent).is_err()
                        || !writable_path(target_parent)
                    {
                        return Err(CommitError::Preflight {
                            role: *role,
                            path: entry.target.entry_path.clone(),
                            reason: "dangling-symlink target parent is not writable".into(),
                        });
                    }
                }
                TargetKind::Absent => {
                    if !writable_path(parent) {
                        return Err(CommitError::Preflight {
                            role: *role,
                            path: entry.target.entry_path.clone(),
                            reason: "output parent is not writable".into(),
                        });
                    }
                }
                _ => {
                    if !writable_path(&entry.target.path) {
                        return Err(CommitError::Preflight {
                            role: *role,
                            path: entry.target.entry_path.clone(),
                            reason: "output target is not writable".into(),
                        });
                    }
                    let target_parent = parent_of(&entry.target.path);
                    if !target_parent.is_dir() || require_searchable(target_parent).is_err() {
                        return Err(CommitError::Preflight {
                            role: *role,
                            path: entry.target.entry_path.clone(),
                            reason: "output target parent disappeared or is not searchable".into(),
                        });
                    }
                }
            }
        }
        Ok(())
    }

    fn write_direct(target: &Target, bytes: &[u8]) -> std::io::Result<()> {
        std::fs::write(&target.path, bytes)
    }

    /// Capture exact pre-write facts for every planned continuity output.
    /// This runs only when the opt-in producer is armed and refuses
    /// symlink/hardlink/non-regular conditions before any durable write.
    fn plan_own_writes(
        &self,
        roles: &[(PublishRole, PathBuf)],
    ) -> Result<OwnWritePlan, CommitError> {
        let mut plan = OwnWritePlan {
            writes: Vec::with_capacity(roles.len()),
            parents: Vec::new(),
        };
        for (role, id) in roles {
            let entry = self.overlay.get(id).expect("dirty entry");
            let entry_path = entry.target.entry_path.clone();
            if let Some(guard) = &self.continuity {
                if !guard.world.covers_publication(&entry.target.id, &entry_path) {
                    return Err(CommitError::ContinuityRefused {
                        role: *role,
                        path: entry_path,
                        reason: "continuity output is outside covered non-symlink directories".into(),
                    });
                }
                if guard.main.protects(&entry.target.id, entry.target.inode)
                    || guard.main.protects(&entry_path, None)
                {
                    return Err(CommitError::ContinuityRefused {
                        role: *role,
                        path: entry_path,
                        reason: "continuity publication aliases the main source".into(),
                    });
                }
                if guard.child_edit.as_ref().is_some_and(|child| {
                    child.protects(&entry.target.id, entry.target.inode)
                        || child.protects(&entry_path, None)
                }) {
                    return Err(CommitError::ContinuityRefused {
                        role: *role,
                        path: entry_path,
                        reason: "continuity publication aliases the admitted child edit".into(),
                    });
                }
            }
            if entry.target.symlink.is_some() {
                return Err(CommitError::ContinuityRefused {
                    role: *role,
                    path: entry_path,
                    reason: "continuity publication refuses a symlink directory entry".into(),
                });
            }
            let strategy = match entry.base.kind {
                TargetKind::Absent => WriteStrategy::NewRename,
                TargetKind::Regular { .. } => WriteStrategy::WriteThrough,
                TargetKind::Other => {
                    return Err(CommitError::ContinuityRefused {
                        role: *role,
                        path: entry_path,
                        reason: "continuity publication supports regular files only".into(),
                    });
                }
            };
            let before = KnownFileState::capture_before(&entry_path).map_err(|reason| {
                CommitError::ContinuityRefused {
                    role: *role,
                    path: entry_path.clone(),
                    reason,
                }
            })?;
            match (&before, strategy) {
                (KnownFileState::Absent, WriteStrategy::NewRename) => {}
                (KnownFileState::Regular { nlink: 1, .. }, WriteStrategy::WriteThrough) => {}
                _ => {
                    return Err(CommitError::ContinuityRefused {
                        role: *role,
                        path: entry_path,
                        reason: "pre-write state is not an absent path or single-link regular file"
                            .into(),
                    });
                }
            }
            let parent_path = parent_of(&entry_path).to_path_buf();
            let parent = DirectoryIdentity::capture(&parent_path).map_err(|reason| {
                CommitError::ContinuityRefused {
                    role: *role,
                    path: entry_path.clone(),
                    reason,
                }
            })?;
            match plan
                .parents
                .iter_mut()
                .find(|parent| parent.before.path == parent_path)
            {
                Some(existing) => {
                    if existing.before != parent {
                        return Err(CommitError::ContinuityRefused {
                            role: *role,
                            path: entry_path,
                            reason: "publication parent changed while planning receipts".into(),
                        });
                    }
                    existing.creates_entry |= strategy == WriteStrategy::NewRename;
                }
                None => {
                    let before_entries =
                        DirectoryEntryFacts::capture_dir(&parent_path).map_err(|reason| {
                            CommitError::ContinuityRefused {
                                role: *role,
                                path: entry_path.clone(),
                                reason,
                            }
                        })?;
                    plan.parents.push(PlannedParent {
                        before: parent,
                        before_entries,
                        creates_entry: strategy == WriteStrategy::NewRename,
                        first_role: *role,
                        first_path: entry_path.clone(),
                    });
                }
            }
            plan.writes.push(PlannedWrite {
                role: *role,
                id: entry.target.id.clone(),
                entry_path,
                strategy,
                before,
            });
        }
        Ok(plan)
    }

    fn finish_own_writes(
        plan: OwnWritePlan,
        writes: Vec<PublishedFileReceipt>,
        published: &[PublishedFile],
    ) -> Result<OwnWriteDelta, CommitError> {
        let mut directories = Vec::with_capacity(plan.parents.len());
        for parent in &plan.parents {
            let after = DirectoryIdentity::capture(&parent.before.path).map_err(|reason| {
                CommitError::ContinuityUnknown {
                    published: published.to_vec(),
                    role: parent.first_role,
                    path: parent.first_path.clone(),
                    reason,
                }
            })?;
            if !parent.before.same_identity(&after) {
                return Err(CommitError::ContinuityUnknown {
                    published: published.to_vec(),
                    role: parent.first_role,
                    path: parent.first_path.clone(),
                    reason: "publication parent identity changed during commit".into(),
                });
            }
            if !parent.creates_entry && parent.before != after {
                return Err(CommitError::ContinuityUnknown {
                    published: published.to_vec(),
                    role: parent.first_role,
                    path: parent.first_path.clone(),
                    reason: "directory metadata changed without a creating write".into(),
                });
            }
            let after_entries =
                DirectoryEntryFacts::capture_dir(&parent.before.path).map_err(|reason| {
                    CommitError::ContinuityUnknown {
                        published: published.to_vec(),
                        role: parent.first_role,
                        path: parent.first_path.clone(),
                        reason,
                    }
                })?;
            let mut expected = parent.before_entries.clone();
            for write in &writes {
                if write.entry_path.parent() != Some(parent.before.path.as_path()) {
                    continue;
                }
                let Some(name) = write.entry_path.file_name() else {
                    return Err(CommitError::ContinuityUnknown {
                        published: published.to_vec(),
                        role: parent.first_role,
                        path: parent.first_path.clone(),
                        reason: "published entry has no final name".into(),
                    });
                };
                let (dev, ino, nlink, len, mtime, _) =
                    write.after.regular().expect("verified after is regular");
                let facts = DirectoryEntryFacts {
                    name: name.to_os_string(),
                    kind: super::observation::LocalKind::Regular,
                    symlink: None,
                    dev,
                    ino,
                    nlink,
                    len,
                    mtime,
                };
                match write.strategy {
                    WriteStrategy::NewRename => {
                        if expected.iter().any(|entry| entry.name == name) {
                            return Err(CommitError::ContinuityUnknown {
                                published: published.to_vec(),
                                role: parent.first_role,
                                path: parent.first_path.clone(),
                                reason: "new publication entry already existed after commit".into(),
                            });
                        }
                        expected.push(facts);
                    }
                    WriteStrategy::WriteThrough => {
                        let Some(existing) = expected.iter_mut().find(|entry| entry.name == name)
                        else {
                            return Err(CommitError::ContinuityUnknown {
                                published: published.to_vec(),
                                role: parent.first_role,
                                path: parent.first_path.clone(),
                                reason: "write-through entry disappeared after commit".into(),
                            });
                        };
                        if !existing.matches_known(&write.before) {
                            return Err(CommitError::ContinuityUnknown {
                                published: published.to_vec(),
                                role: parent.first_role,
                                path: parent.first_path.clone(),
                                reason: "write-through entry changed before commit".into(),
                            });
                        }
                        *existing = facts;
                    }
                }
            }
            // A directory entry in this parent may itself be a directory whose
            // child publication changed its metadata.  That is an exact own
            // delta, but only when a write lies beneath that directory.
            for entry in &mut expected {
                if entry.kind != super::observation::LocalKind::Directory {
                    continue;
                }
                let child_path = parent.before.path.join(&entry.name);
                if plan
                    .writes
                    .iter()
                    .any(|write| write.entry_path.starts_with(&child_path))
                {
                    let Some(actual) = after_entries
                        .iter()
                        .find(|candidate| candidate.name == entry.name)
                    else {
                        return Err(CommitError::ContinuityUnknown {
                            published: published.to_vec(),
                            role: parent.first_role,
                            path: parent.first_path.clone(),
                            reason: "published child directory disappeared".into(),
                        });
                    };
                    if actual.kind != super::observation::LocalKind::Directory {
                        return Err(CommitError::ContinuityUnknown {
                            published: published.to_vec(),
                            role: parent.first_role,
                            path: parent.first_path.clone(),
                            reason: "published child directory changed type".into(),
                        });
                    }
                    *entry = actual.clone();
                }
            }
            expected.sort_by(|a, b| a.name.cmp(&b.name));
            if expected != after_entries {
                return Err(CommitError::ContinuityUnknown {
                    published: published.to_vec(),
                    role: parent.first_role,
                    path: parent.first_path.clone(),
                    reason: "directory entry delta contains an unexpected change".into(),
                });
            }
            directories.push(DirectoryDelta {
                before: parent.before.clone(),
                after,
                before_entries: parent.before_entries.clone(),
                after_entries,
            });
        }
        Ok(OwnWriteDelta {
            writes,
            directories,
        })
    }

    fn write_new(target: &Target, bytes: &[u8], serial: u64) -> std::io::Result<()> {
        static NEXT_TEMP: AtomicU64 = AtomicU64::new(0);
        let n = NEXT_TEMP.fetch_add(1, Ordering::Relaxed) ^ serial;
        let parent = parent_of(&target.entry_path);
        use std::os::unix::ffi::OsStrExt;
        let digest = crate::checkpoint::sha256(
            target
                .entry_path
                .file_name()
                .map(|name| name.as_bytes())
                .unwrap_or(b"output"),
        );
        let short = &digest[..8];
        let temp_name = format!(
            ".lrs-{}-{}-{n}.tmp",
            std::process::id(),
            crate::pdfutil::escape_hex(short)
                .iter()
                .map(|&byte| byte as char)
                .collect::<String>()
        );
        let temp = parent.join(OsString::from(temp_name));
        let result = (|| {
            let mut file = std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&temp)?;
            file.write_all(bytes)?;
            file.flush()?;
            drop(file);
            std::fs::rename(&temp, &target.entry_path)
        })();
        if result.is_err() {
            let _ = std::fs::remove_file(&temp);
        }
        result
    }

    /// Publish dirty entries.  Order is log, ordinary outputs (path sorted),
    /// then PDF.  Existing regular files and symlink targets are written
    /// through directly to preserve their inode/link semantics; only a path
    /// absent at open uses a same-directory temp + rename.  A mid-commit
    /// failure is reported with the files already published.
    pub(crate) fn commit(mut self) -> Result<Committed, CommitError> {
        self.flush_outputs();
        self.flush_log_buffer();
        if self.edit_guard.is_some() {
            let mut guard = self.edit_guard.take().expect("checked");
            let result = guard.revalidate(&self);
            self.edit_guard = Some(guard);
            if let Err(mismatch) = result {
                let reason = mismatch.to_string();
                self.journal.record(JournalEvent::PublishRefused {
                    role: PublishRole::Output,
                    target: PathBuf::new(),
                    reason: reason.clone(),
                });
                return Err(CommitError::EditEpochChanged { first: reason });
            }
        }
        let mut roles: Vec<(PublishRole, PathBuf)> = Vec::new();
        if let Some(log) = &self.log {
            roles.push((PublishRole::Log, log.clone()));
        }
        let mut outputs: Vec<PathBuf> = self
            .overlay
            .iter()
            .filter(|(id, entry)| {
                entry.origin == EntryOrigin::Output
                    && entry.dirty
                    && Some(*id) != self.log.as_ref()
                    && Some(*id) != self.pdf.as_ref()
            })
            .map(|(id, _)| id.clone())
            .collect();
        outputs.sort();
        roles.extend(outputs.into_iter().map(|id| (PublishRole::Output, id)));
        if let Some(pdf) = &self.pdf {
            roles.push((PublishRole::Pdf, pdf.clone()));
        }

        if let Err(error) = self.preflight_commit(&roles) {
            if let CommitError::Preflight { role, path, reason } = &error {
                self.journal.record(JournalEvent::PublishRefused {
                    role: *role,
                    target: path.clone(),
                    reason: reason.clone(),
                });
            }
            return Err(error);
        }

        // Continuity verifies the complete guard and the current derived
        // world immediately before the first durable write.  Any missing or
        // stale condition refuses without writing.
        if let Some(guard) = &self.continuity {
            guard
                .verify_before_write()
                .map_err(|error| CommitError::ContinuityRefused {
                    role: PublishRole::Output,
                    path: guard.main.canonical.clone(),
                    reason: error.to_string(),
                })?;
            guard
                .world
                .validate_current_with_child(&guard.main.canonical, guard.child_edit.as_ref())
                .map_err(|error| CommitError::ContinuityRefused {
                    role: PublishRole::Output,
                    path: guard.main.canonical.clone(),
                    reason: error.to_string(),
                })?;
            let overlay = self.source_overlay_bytes(&guard.main.canonical);
            guard
                .main
                .verify_current(overlay.as_deref())
                .map_err(|error| CommitError::ContinuityRefused {
                    role: PublishRole::Output,
                    path: guard.main.canonical.clone(),
                    reason: error.to_string(),
                })?;
        }

        // Capture the opt-in plan before any durable write.  Ordinary/disabled
        // commits skip every extra stat/read/hash below.
        let own_plan = if self.capture_own_writes {
            Some(self.plan_own_writes(&roles)?)
        } else {
            None
        };
        let mut own_receipts: Vec<PublishedFileReceipt> = Vec::new();
        let mut committed = Committed::default();
        let mut published = Vec::new();
        for (index, (role, id)) in roles.iter().enumerate() {
            let entry = self.overlay.get(id).expect("dirty entry");
            let path = entry.target.entry_path.clone();
            let bytes = &entry.bytes;
            let result = match entry.base.kind {
                TargetKind::Absent if entry.target.symlink.is_none() => {
                    Self::write_new(&entry.target, bytes, index as u64)
                }
                _ => Self::write_direct(&entry.target, bytes),
            };
            match result {
                Ok(()) => {
                    let file = PublishedFile {
                        path: path.clone(),
                        bytes: bytes.len(),
                    };
                    self.journal.record(JournalEvent::Publish {
                        role: *role,
                        target: path,
                        len: bytes.len(),
                    });
                    published.push(file.clone());
                    if let Some(plan) = &own_plan {
                        let planned = &plan.writes[index];
                        #[cfg(test)]
                        if self.fail_own_write_verification_after == Some(published.len()) {
                            return Err(CommitError::ContinuityUnknown {
                                published,
                                role: *role,
                                path: planned.entry_path.clone(),
                                reason: "injected post-write receipt verification failure".into(),
                            });
                        }
                        let after = KnownFileState::capture_verified_after_with_sha256(
                            &planned.entry_path,
                            bytes,
                            entry.cached_sha256(),
                        )
                        .map_err(|reason| CommitError::ContinuityUnknown {
                            published: published.clone(),
                            role: *role,
                            path: planned.entry_path.clone(),
                            reason,
                        })?;
                        if planned.strategy == WriteStrategy::WriteThrough {
                            let before = planned
                                .before
                                .regular()
                                .expect("planned write-through before");
                            let after_regular = after.regular().expect("verified after is regular");
                            if before.0 != after_regular.0 || before.1 != after_regular.1 {
                                return Err(CommitError::ContinuityUnknown {
                                    published,
                                    role: *role,
                                    path: planned.entry_path.clone(),
                                    reason: "write-through changed the target identity".into(),
                                });
                            }
                        }
                        own_receipts.push(PublishedFileReceipt {
                            role: planned.role,
                            id: planned.id.clone(),
                            entry_path: planned.entry_path.clone(),
                            strategy: planned.strategy,
                            before: planned.before.clone(),
                            after,
                        });
                    }
                    #[cfg(test)]
                    if self.fail_after_publish == Some(published.len()) {
                        let (next_role, next_id) = roles[index + 1].clone();
                        let next_path = self
                            .overlay
                            .get(&next_id)
                            .expect("next dirty entry")
                            .target
                            .entry_path
                            .clone();
                        if own_plan.is_some() {
                            return Err(CommitError::ContinuityUnknown {
                                published,
                                role: next_role,
                                path: next_path,
                                reason: "injected late publication failure".into(),
                            });
                        }
                        return Err(CommitError::Partial {
                            published,
                            role: next_role,
                            path: next_path,
                            reason: "injected late publication failure".into(),
                            target_may_be_partial: false,
                        });
                    }
                    match role {
                        PublishRole::Log => committed.log = Some(file),
                        PublishRole::Output => committed.outputs.push(file),
                        PublishRole::Pdf => committed.pdf = Some(file),
                    }
                }
                Err(error) => {
                    let reason = format!("cannot publish {}: {error}", path.display());
                    self.journal.record(JournalEvent::PublishFailed {
                        role: *role,
                        target: path.clone(),
                        reason: reason.clone(),
                    });
                    if own_plan.is_some() {
                        return Err(CommitError::ContinuityUnknown {
                            published,
                            role: *role,
                            path,
                            reason,
                        });
                    }
                    return Err(CommitError::Partial {
                        published,
                        role: *role,
                        path,
                        reason,
                        target_may_be_partial: !(entry.base.kind == TargetKind::Absent
                            && entry.target.symlink.is_none()),
                    });
                }
            }
        }
        if let Some(plan) = own_plan {
            #[cfg(test)]
            if let Some(path) = &self.inject_directory_entry_after_publish {
                std::fs::write(path, b"unexpected\n").expect("inject directory entry");
            }
            let delta = Self::finish_own_writes(plan, own_receipts, &published)?;
            if let Some(guard) = self.continuity.take() {
                let path = guard.main.entry_path.clone();
                if let Some(child) = &guard.child_edit {
                    if let Err(reason) = child.verify_current() {
                        return Err(CommitError::ContinuityUnknown {
                            published,
                            role: PublishRole::Output,
                            path: child.canonical.clone(),
                            reason: format!("admitted child changed during publication: {reason}"),
                        });
                    }
                }
                let receipt = PublicationReceipt::from_verified_delta(
                    guard.ticket.expected_head(),
                    guard.ticket.request_epoch(),
                    guard.ticket.source_sha256(),
                    Some(guard.main.entry_path.clone()),
                    delta.clone(),
                )
                .with_child_edit(guard.child_edit.clone());
                let ticket = guard.ticket.clone();
                let main = guard.main.clone();
                let branch_token = guard.branch_token.clone();
                let handle = ticket.handle();
                let result = {
                    let mut owner = handle.borrow_mut();
                    owner.apply_verified_receipt(&receipt).map(|()| {
                        (
                            owner.head(),
                            owner.current_world().map(ExpectedLocalWorld::world_digest),
                        )
                    })
                };
                match result {
                    Ok((head, Some(world_digest))) => {
                        committed.continuity_head = Some(head);
                        if let Some(branch) = branch_token {
                            let Some(seal) = ContinuityCommitSeal::from_verified_commit(
                                &ticket,
                                branch,
                                main,
                                world_digest,
                                head,
                                VerifiedCommitWitness(()),
                            ) else {
                                return Err(CommitError::ContinuityUnknown {
                                    published,
                                    role: PublishRole::Output,
                                    path,
                                    reason: "verified commit could not mint its branch seal".into(),
                                });
                            };
                            committed.continuity_seal = Some(seal);
                        }
                    }
                    Ok((_, None)) => {
                        return Err(CommitError::ContinuityUnknown {
                            published,
                            role: PublishRole::Output,
                            path,
                            reason: "verified commit left no current world".into(),
                        });
                    }
                    Err(error) => {
                        return Err(CommitError::ContinuityUnknown {
                            published,
                            role: PublishRole::Output,
                            path,
                            reason: format!("verified publication receipt failed: {error}"),
                        });
                    }
                }
            }
            committed.own_writes = Some(delta);
        }
        committed.journal = self.journal.take_events();
        Ok(committed)
    }
}

pub(crate) fn target_aliases_child(
    target: &Target,
    child: &super::continuity::AdmittedChildEdit,
) -> bool {
    if child.protects(&target.id, target.inode)
        || child.protects(&target.entry_path, None)
        || child.protects(&target.path, None)
    {
        return true;
    }
    if let Some(parent_dir) = &child.parent_dir {
        // Creating a sibling would invalidate the pinned directory during commit.
        if parent_dir.matches_target_or_alias(&target.id, &target.entry_path, target.inode)
            || target.id.starts_with(&parent_dir.canonical)
            || target.entry_path.starts_with(&parent_dir.canonical)
            || target.path.starts_with(&parent_dir.canonical)
        {
            return true;
        }
    }
    for candidate in [&target.entry_path, &target.id, &target.path] {
        if let Ok(canonical) = std::fs::canonicalize(candidate) {
            if canonical == child.canonical {
                return true;
            }
        }
        if let Ok(meta) = std::fs::metadata(candidate) {
            use std::os::unix::fs::MetadataExt;
            if child.protects(candidate, Some((meta.dev(), meta.ino()))) {
                return true;
            }
        }
    }
    false
}

/// Canonicalize an existing path, or canonicalize its parent and append the
/// final component for a missing path.  The result is a stable attempt-local
/// identity; it is not promised to survive external directory renames.
fn canonical_or_parent(path: &Path) -> PathBuf {
    let mut followed = path.to_path_buf();
    // canonicalize follows complete chains only when the final target exists.
    // Follow final dangling links too, so their absent target has an identity.
    // Cycles remain bounded and are rejected by output metadata preflight.
    for _ in 0..40 {
        if let Ok(canonical) = std::fs::canonicalize(&followed) {
            return canonical;
        }
        let Ok(link) = std::fs::read_link(&followed) else {
            break;
        };
        followed = if link.is_absolute() {
            link
        } else {
            parent_of(&followed).join(link)
        };
    }
    let path = followed.as_path();
    let parent = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty());
    let name = path.file_name();
    match (parent, name) {
        (Some(parent), Some(name)) => match std::fs::canonicalize(parent) {
            Ok(parent) => parent.join(name),
            Err(_) => path.to_path_buf(),
        },
        _ => path.to_path_buf(),
    }
}

fn writable_path(path: &Path) -> bool {
    use std::os::unix::ffi::OsStrExt;
    let Ok(name) = std::ffi::CString::new(path.as_os_str().as_bytes()) else {
        return false;
    };
    // SAFETY: name is NUL-terminated and access does not retain its pointer.
    unsafe { libc::access(name.as_ptr(), libc::W_OK) == 0 }
}

fn final_normal_name(path: &Path) -> Option<&std::ffi::OsStr> {
    // Path components normalize trailing separators and dots. Such spellings
    // need full resolution because the normalized file may have an inode alias.
    let name = path.file_name()?;
    let raw = path.as_os_str().as_encoded_bytes();
    raw.ends_with(name.as_encoded_bytes()).then_some(name)
}

fn parent_of(path: &Path) -> &Path {
    path.parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."))
}

fn directory_identity(path: &Path) -> Option<(u64, u64)> {
    use std::os::unix::fs::MetadataExt;
    std::fs::metadata(path)
        .ok()
        .filter(|meta| meta.is_dir())
        .map(|meta| (meta.dev(), meta.ino()))
}

fn require_searchable(path: &Path) -> std::io::Result<()> {
    if !path.is_dir() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::NotADirectory,
            "output parent is not a directory",
        ));
    }
    use std::os::unix::ffi::OsStrExt;
    let Ok(name) = std::ffi::CString::new(path.as_os_str().as_bytes()) else {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "path contains NUL",
        ));
    };
    // SAFETY: name is NUL-terminated and access does not retain its pointer.
    if unsafe { libc::access(name.as_ptr(), libc::X_OK) } == 0 {
        Ok(())
    } else {
        Err(std::io::Error::new(
            std::io::ErrorKind::PermissionDenied,
            "output parent is not searchable",
        ))
    }
}

fn require_writable(path: &Path) -> std::io::Result<()> {
    if !path.is_dir() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::NotADirectory,
            "output parent is not a directory",
        ));
    }
    if writable_path(path) {
        Ok(())
    } else {
        Err(std::io::Error::new(
            std::io::ErrorKind::PermissionDenied,
            "output parent is not writable",
        ))
    }
}

fn write_at(entry: &mut FileEntry, position: usize, bytes: &[u8]) {
    if entry.bytes.len() < position {
        entry.bytes.resize(position, 0);
    }
    let end = position.saturating_add(bytes.len());
    if entry.bytes.len() < end {
        entry.bytes.resize(end, 0);
    }
    entry.bytes[position..end].copy_from_slice(bytes);
    entry.dirty = true;
    entry.generation = entry.generation.wrapping_add(1);
    entry.bytes_sha256 = None;
}

#[cfg(test)]
impl FileLayer {
    pub(crate) fn fail_after_publications(&mut self, count: usize) {
        self.fail_after_publish = Some(count);
    }

    pub(crate) fn fail_own_write_verification_after(&mut self, count: usize) {
        self.fail_own_write_verification_after = Some(count);
    }

    pub(crate) fn inject_directory_entry_after_publish(&mut self, path: PathBuf) {
        self.inject_directory_entry_after_publish = Some(path);
    }

    pub(crate) fn overlay_cached_sha256(&self, name: &str) -> Option<[u8; 32]> {
        let target = self.resolve(Path::new(name));
        self.overlay.get(&target.id).and_then(FileEntry::cached_sha256)
    }

    pub(crate) fn set_overlay_cached_sha256_for_test(&mut self, name: &str, digest: [u8; 32]) {
        let target = self.resolve(Path::new(name));
        let entry = self
            .overlay
            .get_mut(&target.id)
            .expect("overlay entry must exist");
        entry.bytes_sha256 = Some((entry.generation, digest));
    }
}
