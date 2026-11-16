//! Publication-continuity foundation (P0).
//!
//! This module deliberately stops before a positive edited-continuity flow.
//! It provides the concrete serial coordinator state that later admission and
//! commit wiring needs:
//!
//! - one opt-in document/job key and owner, held by [`super::Session`] beside
//!   the VM rather than inside the deep-cloned interpreter graph;
//! - an explicit source-request event for **every** requested revision,
//!   including checkpoint disk/memory edits that never call
//!   [`super::Session::start`].  Registration increments a checked epoch first
//!   and only then mints the token stamped with the new epoch;
//! - a monotonic publication head and sticky `Unknown` state;
//! - verified own-write receipts and an exact-delta representation for the
//!   derived expected local world.
//!
//! A deferred ticket does not authorize publication.  P0 commit wiring refuses
//! with `ContinuityNotReady` until a future admission binds a verified world;
//! ordinary/disabled sessions never construct any of this state.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use super::io::PublishRole;
use super::observation::{LocalBaselineCaps, LocalBaselineFingerprint, LocalEntry, LocalKind};

/// Opt-in publication continuity.  `Disabled` is the ordinary path and adds no
/// walks, hashes, owner allocation or receipt work.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum ContinuityPolicy {
    #[default]
    Disabled,
    Enabled,
}

impl ContinuityPolicy {
    pub(crate) fn is_enabled(self) -> bool {
        matches!(self, ContinuityPolicy::Enabled)
    }
}

/// The one active document/job namespace.  A second key is refused rather
/// than silently rebinding continuity to another document.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct DocumentJobKey {
    pub(crate) cwd: PathBuf,
    pub(crate) output_root: PathBuf,
    pub(crate) canonical_source: PathBuf,
    pub(crate) job: String,
}

impl DocumentJobKey {
    pub(crate) fn new(
        cwd: PathBuf,
        output_root: PathBuf,
        canonical_source: PathBuf,
        job: String,
    ) -> DocumentJobKey {
        DocumentJobKey {
            cwd,
            output_root,
            canonical_source,
            job,
        }
    }
}

/// Explicit source identity for one request event.  A disk request is minted
/// before the coordinator reads the source, so its digest is intentionally
/// absent until a future read-only admission binds it.  A memory request
/// hashes the bytes at registration; two requests with identical bytes still
/// receive distinct epochs and therefore distinct publication permission.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum RequestedSource {
    Disk {
        entry_path: PathBuf,
    },
    Memory {
        logical_path: PathBuf,
        len: u64,
        sha256: [u8; 32],
    },
}

impl RequestedSource {
    pub(crate) fn disk(entry_path: PathBuf) -> RequestedSource {
        RequestedSource::Disk { entry_path }
    }

    pub(crate) fn memory(logical_path: PathBuf, bytes: &[u8]) -> RequestedSource {
        RequestedSource::Memory {
            logical_path,
            len: bytes.len() as u64,
            sha256: crate::checkpoint::sha256(bytes),
        }
    }

    pub(crate) fn sha256(&self) -> Option<[u8; 32]> {
        match self {
            RequestedSource::Disk { .. } => None,
            RequestedSource::Memory { sha256, .. } => Some(*sha256),
        }
    }

    pub(crate) fn identity_path(&self) -> &Path {
        match self {
            RequestedSource::Disk { entry_path } => entry_path,
            RequestedSource::Memory { logical_path, .. } => logical_path,
        }
    }
}

/// Token minted by one explicit source-request event.  It is immutable; a
/// later request makes it stale but never rewrites or invalidates it in place.
#[derive(Clone, Debug)]
pub(crate) struct SourceRequestToken {
    owner_id: Arc<()>,
    key: DocumentJobKey,
    epoch: u64,
    source: RequestedSource,
}

impl SourceRequestToken {
    pub(crate) fn epoch(&self) -> u64 {
        self.epoch
    }

    pub(crate) fn key(&self) -> &DocumentJobKey {
        &self.key
    }

    pub(crate) fn source(&self) -> &RequestedSource {
        &self.source
    }

    fn belongs_to(&self, owner_id: &Arc<()>) -> bool {
        Arc::ptr_eq(&self.owner_id, owner_id)
    }
}

/// P0 ticket state: a request-bound deferred ticket.  It carries the expected
/// head captured when it was minted; it does not carry or authorize a
/// verified world, so comparison alone never permits a durable write.
#[derive(Clone)]
pub(crate) struct DeferredPublicationTicket {
    handle: ContinuityHandle,
    owner_id: Arc<()>,
    key: DocumentJobKey,
    request_epoch: u64,
    expected_head: u64,
    source_sha256: Option<[u8; 32]>,
}

impl DeferredPublicationTicket {
    /// Mint a deferred ticket for the latest accepted request.  Minting does
    /// not advance the request epoch or publication head.
    pub(crate) fn mint(
        handle: ContinuityHandle,
        token: SourceRequestToken,
    ) -> Result<DeferredPublicationTicket, ContinuityError> {
        let owner = handle.borrow();
        if !token.belongs_to(&owner.owner_id) {
            return Err(ContinuityError::Unknown(
                "source request token belongs to another publication owner".into(),
            ));
        }
        if owner.key.as_ref() != Some(&token.key) {
            return Err(ContinuityError::Unknown(
                "source request token belongs to another document/job".into(),
            ));
        }
        if let PublicationOwnerState::Unknown(reason) = &owner.state {
            return Err(ContinuityError::Unknown(reason.clone()));
        }
        if token.epoch != owner.request_epoch {
            return Err(ContinuityError::StaleSourceRequest {
                expected: owner.request_epoch,
                actual: token.epoch,
            });
        }
        let expected_head = owner.head;
        drop(owner);
        Ok(DeferredPublicationTicket {
            handle,
            owner_id: Arc::clone(&token.owner_id),
            key: token.key,
            request_epoch: token.epoch,
            expected_head,
            source_sha256: token.source.sha256(),
        })
    }

    pub(crate) fn handle(&self) -> &ContinuityHandle {
        &self.handle
    }

    pub(crate) fn key(&self) -> &DocumentJobKey {
        &self.key
    }

    pub(crate) fn request_epoch(&self) -> u64 {
        self.request_epoch
    }

    pub(crate) fn expected_head(&self) -> u64 {
        self.expected_head
    }

    pub(crate) fn source_sha256(&self) -> Option<[u8; 32]> {
        self.source_sha256
    }

    /// P0 is explicitly not ready to publish.  This string is diagnostic
    /// only; callers must never infer permission from it.
    pub(crate) fn not_ready_reason(&self) -> String {
        format!(
            "continuity P0 has no bound admission/world (request epoch {}, expected head {})",
            self.request_epoch, self.expected_head
        )
    }
}

pub(crate) type ContinuityHandle = std::rc::Rc<std::cell::RefCell<PublicationOwner>>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum PublicationOwnerState {
    /// No verified world has been established.
    Uninitialized,
    /// A verified own-publication world is current at `PublicationOwner::head`.
    Current(ExpectedLocalWorld),
    /// Continuity is not usable for this Session.  Sticky until a fresh
    /// Session or an explicit ordinary pass outside continuity.
    Unknown(String),
}

/// Serial coordinator beside the VM.  It is intentionally not reachable from
/// `Vm`, `FileLayer` or a snapshot's deep-cloned interpreter graph.
pub(crate) struct PublicationOwner {
    owner_id: Arc<()>,
    key: Option<DocumentJobKey>,
    request_epoch: u64,
    head: u64,
    state: PublicationOwnerState,
}

impl PublicationOwner {
    pub(crate) fn new() -> PublicationOwner {
        PublicationOwner {
            owner_id: Arc::new(()),
            key: None,
            request_epoch: 0,
            head: 0,
            state: PublicationOwnerState::Uninitialized,
        }
    }

    pub(crate) fn owner_id(&self) -> &Arc<()> {
        &self.owner_id
    }

    pub(crate) fn key(&self) -> Option<&DocumentJobKey> {
        self.key.as_ref()
    }

    pub(crate) fn request_epoch(&self) -> u64 {
        self.request_epoch
    }

    pub(crate) fn head(&self) -> u64 {
        self.head
    }

    pub(crate) fn state(&self) -> &PublicationOwnerState {
        &self.state
    }

    pub(crate) fn current_world(&self) -> Option<&ExpectedLocalWorld> {
        match &self.state {
            PublicationOwnerState::Current(world) => Some(world),
            _ => None,
        }
    }

    pub(crate) fn mark_unknown(&mut self, reason: impl Into<String>) {
        if matches!(self.state, PublicationOwnerState::Unknown(_)) {
            return;
        }
        self.state = PublicationOwnerState::Unknown(reason.into());
    }

    /// Register one explicit source request.  This is the coordinator event
    /// used by `Session::start` and by callers that edit checkpoint
    /// disk/memory bytes without starting a new attempt.  The checked epoch is
    /// incremented first; only then is the token minted with that new epoch.
    pub(crate) fn register_request(
        &mut self,
        key: DocumentJobKey,
        source: RequestedSource,
    ) -> Result<SourceRequestToken, ContinuityError> {
        if let PublicationOwnerState::Unknown(reason) = &self.state {
            return Err(ContinuityError::Unknown(reason.clone()));
        }
        if let Some(expected) = &self.key {
            if expected != &key {
                return Err(ContinuityError::ScopeChanged {
                    expected: expected.clone(),
                    actual: key,
                });
            }
        }
        let Some(epoch) = self.request_epoch.checked_add(1) else {
            self.mark_unknown("source request epoch overflow");
            return Err(ContinuityError::RequestEpochOverflow);
        };
        self.key = Some(key.clone());
        self.request_epoch = epoch;
        Ok(SourceRequestToken {
            owner_id: Arc::clone(&self.owner_id),
            key,
            epoch,
            source,
        })
    }

    /// Check that a deferred ticket still matches the latest request and the
    /// current publication head.  This never changes counters.
    pub(crate) fn check_publication(
        &self,
        ticket: &DeferredPublicationTicket,
    ) -> Result<(), ContinuityError> {
        if !Arc::ptr_eq(&self.owner_id, &ticket.owner_id) {
            return Err(ContinuityError::Unknown(
                "publication ticket belongs to another owner".into(),
            ));
        }
        if self.key.as_ref() != Some(&ticket.key) {
            return Err(ContinuityError::Unknown(
                "publication ticket belongs to another document/job".into(),
            ));
        }
        if let PublicationOwnerState::Unknown(reason) = &self.state {
            return Err(ContinuityError::Unknown(reason.clone()));
        }
        if ticket.request_epoch != self.request_epoch {
            return Err(ContinuityError::StaleSourceRequest {
                expected: self.request_epoch,
                actual: ticket.request_epoch,
            });
        }
        if ticket.expected_head != self.head {
            return Err(ContinuityError::StalePublicationHead {
                expected: self.head,
                actual: ticket.expected_head,
            });
        }
        Ok(())
    }

    /// Apply one fully verified own-write receipt.  This is a post-publication
    /// operation: any mismatch or overflow marks continuity `Unknown`, because
    /// bytes may already be durable and no rollback is invented.
    pub(crate) fn apply_verified_receipt(
        &mut self,
        receipt: &PublicationReceipt,
    ) -> Result<(), ContinuityError> {
        let world = match &self.state {
            PublicationOwnerState::Current(world) => world.clone(),
            PublicationOwnerState::Unknown(reason) => {
                return Err(ContinuityError::Unknown(reason.clone()));
            }
            PublicationOwnerState::Uninitialized => {
                return Err(ContinuityError::WorldUnavailable(
                    "no verified publication world has been admitted",
                ));
            }
        };
        let checked = if receipt.head_before != self.head {
            Err(ContinuityError::StalePublicationHead {
                expected: self.head,
                actual: receipt.head_before,
            })
        } else if receipt.request_epoch != self.request_epoch {
            Err(ContinuityError::StaleSourceRequest {
                expected: self.request_epoch,
                actual: receipt.request_epoch,
            })
        } else {
            world.apply_receipt(receipt)
        };
        let next_world = match checked {
            Ok(world) => world,
            Err(error) => {
                self.mark_unknown(format!("verified receipt rejected: {error}"));
                return Err(error);
            }
        };
        let Some(head) = self.head.checked_add(1) else {
            self.mark_unknown("publication head overflow");
            return Err(ContinuityError::HeadOverflow);
        };
        self.head = head;
        self.state = PublicationOwnerState::Current(next_world);
        Ok(())
    }

    #[cfg(test)]
    pub(crate) fn seed_current_for_test(&mut self, world: ExpectedLocalWorld) {
        self.state = PublicationOwnerState::Current(world);
    }

    #[cfg(test)]
    pub(crate) fn set_request_epoch_for_test(&mut self, epoch: u64) {
        self.request_epoch = epoch;
    }

    #[cfg(test)]
    pub(crate) fn set_head_for_test(&mut self, head: u64) {
        self.head = head;
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum ContinuityError {
    Disabled,
    InvalidRequest(String),
    Unknown(String),
    ScopeChanged {
        expected: DocumentJobKey,
        actual: DocumentJobKey,
    },
    RequestEpochOverflow,
    HeadOverflow,
    StaleSourceRequest {
        expected: u64,
        actual: u64,
    },
    StalePublicationHead {
        expected: u64,
        actual: u64,
    },
    WorldUnavailable(&'static str),
    ReceiptRefused(String),
}

impl std::fmt::Display for ContinuityError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ContinuityError::Disabled => write!(f, "publication continuity is disabled"),
            ContinuityError::InvalidRequest(reason) => {
                write!(f, "invalid continuity source request: {reason}")
            }
            ContinuityError::Unknown(reason) => {
                write!(f, "publication continuity is unknown: {reason}")
            }
            ContinuityError::ScopeChanged { expected, actual } => write!(
                f,
                "continuity scope changed (expected {}:{} -> {:?}, actual {}:{} -> {:?})",
                expected.cwd.display(),
                expected.job,
                expected.canonical_source,
                actual.cwd.display(),
                actual.job,
                actual.canonical_source
            ),
            ContinuityError::RequestEpochOverflow => {
                write!(f, "source request epoch overflow")
            }
            ContinuityError::HeadOverflow => write!(f, "publication head overflow"),
            ContinuityError::StaleSourceRequest { expected, actual } => write!(
                f,
                "stale source request (latest epoch {expected}, ticket {actual})"
            ),
            ContinuityError::StalePublicationHead { expected, actual } => write!(
                f,
                "stale publication head (current {expected}, ticket {actual})"
            ),
            ContinuityError::WorldUnavailable(reason) => {
                write!(f, "verified publication world unavailable: {reason}")
            }
            ContinuityError::ReceiptRefused(reason) => {
                write!(f, "publication receipt refused: {reason}")
            }
        }
    }
}

impl std::error::Error for ContinuityError {}

/// Exact known physical file state around one own write.  Only regular
/// single-link files and confirmed absence are representable; anything else
/// must refuse before the first durable write.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum KnownFileState {
    Absent,
    Regular {
        dev: u64,
        ino: u64,
        nlink: u64,
        len: u64,
        mtime: i64,
        sha256: [u8; 32],
    },
}

impl KnownFileState {
    /// Capture a pre-write state without adopting anything.  Symlinks,
    /// multi-link files and non-regular objects are outside the P0 profile.
    pub(crate) fn capture_before(path: &Path) -> Result<KnownFileState, String> {
        use std::os::unix::fs::MetadataExt;
        let meta = match std::fs::symlink_metadata(path) {
            Ok(meta) => meta,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return Ok(KnownFileState::Absent);
            }
            Err(error) => return Err(format!("cannot stat {}: {error}", path.display())),
        };
        if meta.file_type().is_symlink() {
            return Err(format!("{} is a symlink", path.display()));
        }
        if !meta.is_file() {
            return Err(format!("{} is not a regular file", path.display()));
        }
        if meta.nlink() != 1 {
            return Err(format!(
                "{} has {} links (continuity requires one)",
                path.display(),
                meta.nlink()
            ));
        }
        let bytes = std::fs::read(path)
            .map_err(|error| format!("cannot read {}: {error}", path.display()))?;
        if bytes.len() as u64 != meta.len() {
            return Err(format!(
                "{} changed while being receipted ({} vs {} bytes)",
                path.display(),
                bytes.len(),
                meta.len()
            ));
        }
        Ok(KnownFileState::Regular {
            dev: meta.dev(),
            ino: meta.ino(),
            nlink: meta.nlink(),
            len: meta.len(),
            mtime: seconds(&meta),
            sha256: crate::checkpoint::sha256(&bytes),
        })
    }

    /// Verify the post-write bytes and metadata.  A partial or mismatched
    /// post-state is a failure (the caller turns it into `ContinuityUnknown`);
    /// it is never repaired here.
    pub(crate) fn capture_verified_after(
        path: &Path,
        expected: &[u8],
    ) -> Result<KnownFileState, String> {
        use std::os::unix::fs::MetadataExt;
        let meta = std::fs::symlink_metadata(path)
            .map_err(|error| format!("cannot stat {} after write: {error}", path.display()))?;
        if meta.file_type().is_symlink() {
            return Err(format!("{} became a symlink after write", path.display()));
        }
        if !meta.is_file() {
            return Err(format!(
                "{} is not a regular file after write",
                path.display()
            ));
        }
        if meta.nlink() != 1 {
            return Err(format!(
                "{} has {} links after write (continuity requires one)",
                path.display(),
                meta.nlink()
            ));
        }
        let bytes = std::fs::read(path)
            .map_err(|error| format!("cannot read {} after write: {error}", path.display()))?;
        if bytes != expected || meta.len() != expected.len() as u64 {
            return Err(format!(
                "{} post-write bytes/metadata differ from the write",
                path.display()
            ));
        }
        Ok(KnownFileState::Regular {
            dev: meta.dev(),
            ino: meta.ino(),
            nlink: meta.nlink(),
            len: meta.len(),
            mtime: seconds(&meta),
            sha256: crate::checkpoint::sha256(&bytes),
        })
    }

    pub(crate) fn regular(&self) -> Option<(u64, u64, u64, u64, i64, [u8; 32])> {
        match self {
            KnownFileState::Absent => None,
            KnownFileState::Regular {
                dev,
                ino,
                nlink,
                len,
                mtime,
                sha256,
            } => Some((*dev, *ino, *nlink, *len, *mtime, *sha256)),
        }
    }
}

/// Exact directory facts captured before and after the publication writes.
/// Only identity and `len`/`mtime` are recorded; entries are never scanned or
/// adopted wholesale.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct DirectoryIdentity {
    pub(crate) path: PathBuf,
    pub(crate) dev: u64,
    pub(crate) ino: u64,
    pub(crate) len: u64,
    pub(crate) mtime: i64,
}

impl DirectoryIdentity {
    pub(crate) fn capture(path: &Path) -> Result<DirectoryIdentity, String> {
        use std::os::unix::fs::MetadataExt;
        let meta = std::fs::metadata(path)
            .map_err(|error| format!("cannot stat directory {}: {error}", path.display()))?;
        if !meta.is_dir() {
            return Err(format!("{} is not a directory", path.display()));
        }
        Ok(DirectoryIdentity {
            path: path.to_path_buf(),
            dev: meta.dev(),
            ino: meta.ino(),
            len: meta.len(),
            mtime: seconds(&meta),
        })
    }

    pub(crate) fn same_identity(&self, other: &DirectoryIdentity) -> bool {
        self.path == other.path && self.dev == other.dev && self.ino == other.ino
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct DirectoryDelta {
    pub(crate) before: DirectoryIdentity,
    pub(crate) after: DirectoryIdentity,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum WriteStrategy {
    /// The target existed as a regular single-link file and was written
    /// through, preserving its inode.
    WriteThrough,
    /// The target was absent and was created with a same-directory rename.
    NewRename,
}

/// Exact delta for one own write.  `id` is the canonical target used by the
/// attempt layer; `entry_path` is the exact directory entry spelling.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PublishedFileReceipt {
    pub(crate) role: PublishRole,
    pub(crate) id: PathBuf,
    pub(crate) entry_path: PathBuf,
    pub(crate) strategy: WriteStrategy,
    pub(crate) before: KnownFileState,
    pub(crate) after: KnownFileState,
}

/// Verified producer output from one commit.  `directories` is deduplicated by
/// path and must correspond exactly to the parents of `writes`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct OwnWriteDelta {
    pub(crate) writes: Vec<PublishedFileReceipt>,
    pub(crate) directories: Vec<DirectoryDelta>,
}

/// Attributed publication receipt.  It becomes usable only after the owner
/// verifies the exact delta against its current world and advances `head`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PublicationReceipt {
    pub(crate) head_before: u64,
    pub(crate) request_epoch: u64,
    pub(crate) source_sha256: Option<[u8; 32]>,
    pub(crate) writes: Vec<PublishedFileReceipt>,
    pub(crate) directories: Vec<DirectoryDelta>,
}

impl PublicationReceipt {
    pub(crate) fn from_verified_delta(
        head_before: u64,
        request_epoch: u64,
        source_sha256: Option<[u8; 32]>,
        delta: OwnWriteDelta,
    ) -> PublicationReceipt {
        PublicationReceipt {
            head_before,
            request_epoch,
            source_sha256,
            writes: delta.writes,
            directories: delta.directories,
        }
    }
}

/// Derived current publication world.  The captured local baseline remains
/// immutable history; this type is built from captured facts and changed only
/// by verified own-write receipts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ExpectedLocalWorld {
    roots: Vec<PathBuf>,
    caps: LocalBaselineCaps,
    entries: Vec<LocalEntry>,
    world_digest: [u8; 32],
}

impl ExpectedLocalWorld {
    pub(crate) fn from_captured(
        captured: &LocalBaselineFingerprint,
    ) -> Result<ExpectedLocalWorld, ContinuityError> {
        if captured.overflow.is_some() {
            return Err(ContinuityError::WorldUnavailable(
                "captured local baseline overflowed",
            ));
        }
        let mut entries = captured.entries.clone();
        entries.sort_by(|a, b| a.root.cmp(&b.root).then(a.rel_path.cmp(&b.rel_path)));
        for pair in entries.windows(2) {
            if pair[0].root == pair[1].root && pair[0].rel_path == pair[1].rel_path {
                return Err(ContinuityError::WorldUnavailable(
                    "captured local baseline has duplicate entries",
                ));
            }
        }
        if entries.iter().any(|entry| entry.kind == LocalKind::Other) {
            return Err(ContinuityError::WorldUnavailable(
                "captured local baseline contains an unsupported object",
            ));
        }
        let world_digest = world_digest(&captured.roots, captured.caps, &entries);
        Ok(ExpectedLocalWorld {
            roots: captured.roots.clone(),
            caps: captured.caps,
            entries,
            world_digest,
        })
    }

    pub(crate) fn roots(&self) -> &[PathBuf] {
        &self.roots
    }

    pub(crate) fn caps(&self) -> LocalBaselineCaps {
        self.caps
    }

    pub(crate) fn entries(&self) -> &[LocalEntry] {
        &self.entries
    }

    pub(crate) fn world_digest(&self) -> [u8; 32] {
        self.world_digest
    }

    fn apply_receipt(
        &self,
        receipt: &PublicationReceipt,
    ) -> Result<ExpectedLocalWorld, ContinuityError> {
        if receipt.writes.is_empty() {
            return Err(ContinuityError::ReceiptRefused(
                "publication receipt has no writes".into(),
            ));
        }
        let mut next = self.clone();
        let mut written_paths: Vec<PathBuf> = Vec::new();
        let mut log_seen = false;
        let mut pdf_seen = false;

        for write in &receipt.writes {
            let mut candidates = vec![&write.id];
            if write.entry_path != write.id {
                candidates.push(&write.entry_path);
            }
            for path in candidates {
                if written_paths.contains(path) {
                    return Err(ContinuityError::ReceiptRefused(format!(
                        "duplicate publication path {}",
                        path.display()
                    )));
                }
                written_paths.push(path.clone());
            }
            match write.role {
                PublishRole::Log => {
                    if log_seen {
                        return Err(ContinuityError::ReceiptRefused(
                            "duplicate log publication".into(),
                        ));
                    }
                    log_seen = true;
                }
                PublishRole::Pdf => {
                    if pdf_seen {
                        return Err(ContinuityError::ReceiptRefused(
                            "duplicate PDF publication".into(),
                        ));
                    }
                    pdf_seen = true;
                }
                PublishRole::Output => {}
            }

            let after = match &write.after {
                KnownFileState::Regular {
                    nlink: 1,
                    dev,
                    ino,
                    len,
                    mtime,
                    sha256,
                } => (*dev, *ino, *len, *mtime, *sha256),
                _ => {
                    return Err(ContinuityError::ReceiptRefused(format!(
                        "post-write state for {} is not a single-link regular file",
                        write.entry_path.display()
                    )));
                }
            };
            if write.id != write.entry_path
                && self.locate(&write.id) != self.locate(&write.entry_path)
            {
                return Err(ContinuityError::ReceiptRefused(format!(
                    "canonical/publication spelling disagreement for {}",
                    write.entry_path.display()
                )));
            }
            let Some((root, rel)) = self.locate(&write.entry_path) else {
                return Err(ContinuityError::ReceiptRefused(format!(
                    "publication path {} is outside the captured roots",
                    write.entry_path.display()
                )));
            };
            let index = self.entry_index(&root, &rel);
            match (&write.before, write.strategy) {
                (KnownFileState::Absent, WriteStrategy::NewRename) => {
                    if index.is_some() {
                        return Err(ContinuityError::ReceiptRefused(format!(
                            "new publication {} already has a captured entry",
                            write.entry_path.display()
                        )));
                    }
                    next.entries.push(entry_from_receipt(&root, &rel, after));
                }
                (KnownFileState::Regular { .. }, WriteStrategy::WriteThrough) => {
                    let Some(index) = index else {
                        return Err(ContinuityError::ReceiptRefused(format!(
                            "write-through publication {} has no captured entry",
                            write.entry_path.display()
                        )));
                    };
                    if !entry_matches_known(&self.entries[index], &write.before) {
                        return Err(ContinuityError::ReceiptRefused(format!(
                            "pre-write facts for {} do not match the captured world",
                            write.entry_path.display()
                        )));
                    }
                    next.entries[index] = entry_from_receipt(&root, &rel, after);
                }
                _ => {
                    return Err(ContinuityError::ReceiptRefused(format!(
                        "strategy/before mismatch for {}",
                        write.entry_path.display()
                    )));
                }
            }
        }

        self.apply_directory_deltas(receipt, &mut next)?;
        next.entries
            .sort_by(|a, b| a.root.cmp(&b.root).then(a.rel_path.cmp(&b.rel_path)));
        next.world_digest = world_digest(&next.roots, next.caps, &next.entries);
        Ok(next)
    }

    fn apply_directory_deltas(
        &self,
        receipt: &PublicationReceipt,
        next: &mut ExpectedLocalWorld,
    ) -> Result<(), ContinuityError> {
        if receipt.directories.is_empty() {
            return Err(ContinuityError::ReceiptRefused(
                "publication receipt has no directory deltas".into(),
            ));
        }
        let mut seen: Vec<&Path> = Vec::new();
        for delta in &receipt.directories {
            if seen.iter().any(|path| *path == delta.before.path.as_path()) {
                return Err(ContinuityError::ReceiptRefused(format!(
                    "duplicate directory delta {}",
                    delta.before.path.display()
                )));
            }
            seen.push(&delta.before.path);
            if !delta.before.same_identity(&delta.after) {
                return Err(ContinuityError::ReceiptRefused(format!(
                    "directory identity changed for {}",
                    delta.before.path.display()
                )));
            }
            if !receipt.writes.iter().any(|write| {
                write
                    .entry_path
                    .parent()
                    .is_some_and(|parent| parent == delta.before.path)
            }) {
                return Err(ContinuityError::ReceiptRefused(format!(
                    "directory delta {} has no publication",
                    delta.before.path.display()
                )));
            }
            let Some((root, rel)) = self.locate(&delta.before.path) else {
                // The captured root itself is not an entry and is never
                // adopted; only captured directory entries are updated.
                continue;
            };
            let Some(index) = self.entry_index(&root, &rel) else {
                continue;
            };
            if next.entries[index].kind != LocalKind::Directory {
                return Err(ContinuityError::ReceiptRefused(format!(
                    "directory delta {} addresses a non-directory entry",
                    delta.before.path.display()
                )));
            }
            if next.entries[index].inode != Some((delta.before.dev, delta.before.ino))
                || next.entries[index].len != delta.before.len
                || next.entries[index].mtime != Some(delta.before.mtime)
            {
                return Err(ContinuityError::ReceiptRefused(format!(
                    "directory facts for {} do not match the captured world",
                    delta.before.path.display()
                )));
            }
            next.entries[index].len = delta.after.len;
            next.entries[index].mtime = Some(delta.after.mtime);
        }
        for write in &receipt.writes {
            let Some(parent) = write.entry_path.parent() else {
                return Err(ContinuityError::ReceiptRefused(format!(
                    "publication {} has no parent",
                    write.entry_path.display()
                )));
            };
            if !seen.iter().any(|path| *path == parent) {
                return Err(ContinuityError::ReceiptRefused(format!(
                    "missing directory delta for {}",
                    parent.display()
                )));
            }
        }
        Ok(())
    }

    fn locate(&self, path: &Path) -> Option<(PathBuf, PathBuf)> {
        let canonical = std::fs::canonicalize(path).ok();
        for candidate in std::iter::once(path.to_path_buf()).chain(canonical) {
            for root in &self.roots {
                let Ok(rel) = candidate.strip_prefix(root) else {
                    continue;
                };
                if rel.as_os_str().is_empty() {
                    continue;
                }
                return Some((root.clone(), rel.to_path_buf()));
            }
        }
        None
    }

    fn entry_index(&self, root: &Path, rel: &Path) -> Option<usize> {
        self.entries
            .iter()
            .position(|entry| entry.root == root && entry.rel_path == rel)
    }
}

fn entry_from_receipt(
    root: &Path,
    rel: &Path,
    (dev, ino, len, mtime, sha256): (u64, u64, u64, i64, [u8; 32]),
) -> LocalEntry {
    LocalEntry {
        root: root.to_path_buf(),
        rel_path: rel.to_path_buf(),
        kind: LocalKind::Regular,
        symlink: None,
        len,
        mtime: Some(mtime),
        inode: Some((dev, ino)),
        nlink: Some(1),
        sha256: Some(sha256),
    }
}

fn entry_matches_known(entry: &LocalEntry, known: &KnownFileState) -> bool {
    let KnownFileState::Regular {
        dev,
        ino,
        nlink,
        len,
        mtime,
        sha256,
    } = known
    else {
        return false;
    };
    entry.kind == LocalKind::Regular
        && entry.symlink.is_none()
        && entry.inode == Some((*dev, *ino))
        && entry.nlink == Some(*nlink)
        && entry.len == *len
        && entry.mtime == Some(*mtime)
        && entry.sha256 == Some(*sha256)
}

fn seconds(meta: &std::fs::Metadata) -> i64 {
    meta.modified()
        .ok()
        .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|duration| duration.as_secs() as i64)
        .unwrap_or(0)
}

fn world_digest(roots: &[PathBuf], caps: LocalBaselineCaps, entries: &[LocalEntry]) -> [u8; 32] {
    let mut bytes = Vec::new();
    bytes.extend_from_slice(b"lrs-publication-world-v1\0");
    bytes.extend_from_slice(&(roots.len() as u64).to_le_bytes());
    for root in roots {
        push_path(&mut bytes, root);
    }
    bytes.extend_from_slice(&(caps.max_entries as u64).to_le_bytes());
    bytes.extend_from_slice(&caps.max_hashed_bytes.to_le_bytes());
    bytes.extend_from_slice(&(entries.len() as u64).to_le_bytes());
    for entry in entries {
        push_path(&mut bytes, &entry.root);
        push_path(&mut bytes, &entry.rel_path);
        bytes.push(match entry.kind {
            LocalKind::Directory => 0,
            LocalKind::Regular => 1,
            LocalKind::Symlink => 2,
            LocalKind::Other => 3,
        });
        match &entry.symlink {
            Some(link) => {
                bytes.push(1);
                push_path(&mut bytes, link);
            }
            None => bytes.push(0),
        }
        bytes.extend_from_slice(&entry.len.to_le_bytes());
        match entry.mtime {
            Some(mtime) => {
                bytes.push(1);
                bytes.extend_from_slice(&mtime.to_le_bytes());
            }
            None => bytes.push(0),
        }
        match entry.inode {
            Some((dev, ino)) => {
                bytes.push(1);
                bytes.extend_from_slice(&dev.to_le_bytes());
                bytes.extend_from_slice(&ino.to_le_bytes());
            }
            None => bytes.push(0),
        }
        match entry.nlink {
            Some(nlink) => {
                bytes.push(1);
                bytes.extend_from_slice(&nlink.to_le_bytes());
            }
            None => bytes.push(0),
        }
        match entry.sha256 {
            Some(sha256) => {
                bytes.push(1);
                bytes.extend_from_slice(&sha256);
            }
            None => bytes.push(0),
        }
    }
    crate::checkpoint::sha256(&bytes)
}

fn push_path(bytes: &mut Vec<u8>, path: &Path) {
    use std::os::unix::ffi::OsStrExt;
    let raw = path.as_os_str().as_bytes();
    bytes.extend_from_slice(&(raw.len() as u64).to_le_bytes());
    bytes.extend_from_slice(raw);
}
