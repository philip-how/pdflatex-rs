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

use super::edit::{MainSourceBaseline, MainSourceOrigin};
use super::io::{PublishRole, VerifiedCommitWitness};
use super::observation::{LocalBaselineCaps, LocalBaselineFingerprint, LocalEntry, LocalKind};
use super::snapshot::BranchToken;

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

/// The one active document/job namespace.  `source_path` is the caller's
/// declared spelling made absolute under the session cwd; it is not
/// canonicalized or extension-guessed here.  Admission binds it to the actual
/// main `SourceOpen` receipt before publication.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct DocumentJobKey {
    pub(crate) cwd: PathBuf,
    pub(crate) output_root: PathBuf,
    pub(crate) source_path: PathBuf,
    pub(crate) memory: bool,
    pub(crate) job: String,
}

impl DocumentJobKey {
    pub(crate) fn new(
        cwd: PathBuf,
        output_root: PathBuf,
        source_path: PathBuf,
        memory: bool,
        job: String,
    ) -> DocumentJobKey {
        DocumentJobKey {
            cwd,
            output_root,
            source_path,
            memory,
            job,
        }
    }

    pub(crate) fn same_document(&self, other: &DocumentJobKey) -> bool {
        self.cwd == other.cwd
            && self.output_root == other.output_root
            && self.source_path == other.source_path
            && self.memory == other.memory
            && self.job == other.job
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

    pub(crate) fn declared_path(&self) -> &Path {
        self.identity_path()
    }

    pub(crate) fn is_memory(&self) -> bool {
        matches!(self, RequestedSource::Memory { .. })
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
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum TicketBinding {
    /// Request-bound but no verified world/main-source binding yet.
    Deferred,
    /// Bound to a verified world digest and the actual main-source identity.
    Bound {
        world_digest: [u8; 32],
        main: MainSourceIdentity,
    },
}

#[derive(Clone)]
pub(crate) struct ContinuityTicket {
    handle: ContinuityHandle,
    owner_id: Arc<()>,
    key: DocumentJobKey,
    requested_source: RequestedSource,
    request_epoch: u64,
    expected_head: u64,
    generation: u64,
    source_sha256: Option<[u8; 32]>,
    binding: TicketBinding,
}

impl ContinuityTicket {
    /// Mint a deferred ticket for the latest accepted request.  Minting does
    /// not advance the request epoch or publication head.
    pub(crate) fn mint(
        handle: ContinuityHandle,
        token: SourceRequestToken,
    ) -> Result<ContinuityTicket, ContinuityError> {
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
        let generation = owner.generation;
        drop(owner);
        Ok(ContinuityTicket {
            handle,
            owner_id: Arc::clone(&token.owner_id),
            key: token.key,
            requested_source: token.source.clone(),
            request_epoch: token.epoch,
            expected_head,
            generation,
            source_sha256: token.source.sha256(),
            binding: TicketBinding::Deferred,
        })
    }

    /// Mint a fully bound ticket for the latest explicit request, current
    /// verified head and actual admitted source bytes.  This performs only
    /// read-only checks and never advances counters.
    pub(crate) fn mint_admission(
        handle: ContinuityHandle,
        actual_source_sha256: [u8; 32],
        main: MainSourceIdentity,
        world_digest: [u8; 32],
    ) -> Result<ContinuityTicket, ContinuityError> {
        let owned_handle = ContinuityHandle::clone(&handle);
        let owner = handle.borrow();
        let key = owner.key.clone().ok_or_else(|| {
            ContinuityError::WorldUnavailable("no document/job key has been requested")
        })?;
        let latest_source = owner.latest_source.clone().ok_or_else(|| {
            ContinuityError::WorldUnavailable("no explicit source request has been registered")
        })?;
        if let Some(declared) = latest_source.sha256() {
            if declared != actual_source_sha256 {
                return Err(ContinuityError::SourceRequestMismatch(
                    "latest request digest does not match admitted source bytes".into(),
                ));
            }
        }
        match &owner.state {
            PublicationOwnerState::Unknown(reason) => {
                return Err(ContinuityError::Unknown(reason.clone()));
            }
            PublicationOwnerState::Uninitialized => {
                return Err(ContinuityError::WorldUnavailable(
                    "no verified publication world has been initialised",
                ));
            }
            PublicationOwnerState::Current(world) if world.world_digest() != world_digest => {
                return Err(ContinuityError::StaleWorld(
                    "admission world digest does not match the owner".into(),
                ));
            }
            PublicationOwnerState::Current(_) => {}
        }
        Ok(ContinuityTicket {
            owner_id: Arc::clone(&owner.owner_id),
            request_epoch: owner.request_epoch,
            expected_head: owner.head,
            generation: owner.generation,
            handle: owned_handle,
            key,
            requested_source: latest_source,
            source_sha256: Some(actual_source_sha256),
            binding: TicketBinding::Bound { world_digest, main },
        })
    }

    pub(crate) fn bind_for_commit(
        &self,
        actual_source_sha256: [u8; 32],
        main: MainSourceIdentity,
        world_digest: [u8; 32],
    ) -> ContinuityTicket {
        let mut bound = self.clone();
        bound.source_sha256 = Some(actual_source_sha256);
        bound.binding = TicketBinding::Bound { world_digest, main };
        bound
    }

    pub(crate) fn handle(&self) -> &ContinuityHandle {
        &self.handle
    }

    pub(crate) fn key(&self) -> &DocumentJobKey {
        &self.key
    }

    pub(crate) fn requested_source(&self) -> &RequestedSource {
        &self.requested_source
    }

    pub(crate) fn request_epoch(&self) -> u64 {
        self.request_epoch
    }

    pub(crate) fn expected_head(&self) -> u64 {
        self.expected_head
    }

    pub(crate) fn generation(&self) -> u64 {
        self.generation
    }

    pub(crate) fn source_sha256(&self) -> Option<[u8; 32]> {
        self.source_sha256
    }

    pub(crate) fn binding(&self) -> &TicketBinding {
        &self.binding
    }

    pub(crate) fn bound_world_digest(&self) -> Option<[u8; 32]> {
        match &self.binding {
            TicketBinding::Deferred => None,
            TicketBinding::Bound { world_digest, .. } => Some(*world_digest),
        }
    }

    pub(crate) fn bound_main(&self) -> Option<&MainSourceIdentity> {
        match &self.binding {
            TicketBinding::Deferred => None,
            TicketBinding::Bound { main, .. } => Some(main),
        }
    }

    pub(crate) fn not_ready_reason(&self) -> String {
        match &self.binding {
            TicketBinding::Deferred => format!(
                "continuity ticket has no bound admission/world (request epoch {}, expected head {})",
                self.request_epoch, self.expected_head
            ),
            TicketBinding::Bound { .. } => "continuity commit guard is not complete".to_string(),
        }
    }
}

pub(crate) type DeferredPublicationTicket = ContinuityTicket;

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
    latest_source: Option<RequestedSource>,
    request_epoch: u64,
    head: u64,
    generation: u64,
    state: PublicationOwnerState,
}

impl PublicationOwner {
    pub(crate) fn new() -> PublicationOwner {
        PublicationOwner {
            owner_id: Arc::new(()),
            key: None,
            latest_source: None,
            request_epoch: 0,
            head: 0,
            generation: 0,
            state: PublicationOwnerState::Uninitialized,
        }
    }

    pub(crate) fn owner_id(&self) -> &Arc<()> {
        &self.owner_id
    }

    pub(crate) fn key(&self) -> Option<&DocumentJobKey> {
        self.key.as_ref()
    }

    pub(crate) fn latest_source(&self) -> Option<&RequestedSource> {
        self.latest_source.as_ref()
    }

    pub(crate) fn request_epoch(&self) -> u64 {
        self.request_epoch
    }

    pub(crate) fn head(&self) -> u64 {
        self.head
    }

    pub(crate) fn generation(&self) -> u64 {
        self.generation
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

    /// Establish the initial derived world exactly once from captured facts.
    /// It is never re-seeded by scanning arbitrary disk afterwards.
    pub(crate) fn initialize_world(
        &mut self,
        world: ExpectedLocalWorld,
    ) -> Result<(), ContinuityError> {
        match &self.state {
            PublicationOwnerState::Uninitialized => {
                self.state = PublicationOwnerState::Current(world);
                Ok(())
            }
            PublicationOwnerState::Current(existing)
                if existing.world_digest() == world.world_digest() =>
            {
                Ok(())
            }
            PublicationOwnerState::Current(_) => Err(ContinuityError::StaleWorld(
                "an initial verified world already exists with different facts".into(),
            )),
            PublicationOwnerState::Unknown(reason) => Err(ContinuityError::Unknown(reason.clone())),
        }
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
        self.latest_source = Some(source.clone());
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
        if ticket.generation != self.generation {
            return Err(ContinuityError::StaleGeneration {
                expected: self.generation,
                actual: ticket.generation,
            });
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

    /// Checked live generation transition used only by a seal-verified
    /// promotion after its complete offside pool has been built.  It never
    /// advances the head or request epoch.
    pub(crate) fn advance_generation(
        &mut self,
        from: u64,
        to: u64,
        expected_head: u64,
        expected_epoch: u64,
    ) -> Result<(), ContinuityError> {
        if !matches!(self.state, PublicationOwnerState::Current(_)) {
            return Err(ContinuityError::WorldUnavailable(
                "generation advance requires a current world",
            ));
        }
        if self.generation != from {
            return Err(ContinuityError::StaleGeneration {
                expected: self.generation,
                actual: from,
            });
        }
        let next = from
            .checked_add(1)
            .ok_or(ContinuityError::GenerationOverflow)?;
        if to != next {
            return Err(ContinuityError::StaleGeneration {
                expected: next,
                actual: to,
            });
        }
        if self.head != expected_head {
            return Err(ContinuityError::StalePublicationHead {
                expected: self.head,
                actual: expected_head,
            });
        }
        if self.request_epoch != expected_epoch {
            return Err(ContinuityError::StaleSourceRequest {
                expected: self.request_epoch,
                actual: expected_epoch,
            });
        }
        self.generation = to;
        Ok(())
    }

    #[cfg(test)]
    pub(crate) fn set_head_for_test(&mut self, head: u64) {
        self.head = head;
    }

    /// Test-only wrapper around the checked generation transition.  Production
    /// callers must go through seal-verified promotion.
    #[cfg(test)]
    pub(crate) fn advance_generation_for_test(&mut self, to: u64) -> Result<(), ContinuityError> {
        let from = self.generation;
        self.advance_generation(from, to, self.head, self.request_epoch)
    }

    #[cfg(test)]
    pub(crate) fn set_generation_for_test(&mut self, generation: u64) {
        self.generation = generation;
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
    GenerationOverflow,
    StaleSourceRequest {
        expected: u64,
        actual: u64,
    },
    StalePublicationHead {
        expected: u64,
        actual: u64,
    },
    StaleGeneration {
        expected: u64,
        actual: u64,
    },
    SourceRequestMismatch(String),
    StaleWorld(String),
    MainSourceChanged(String),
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
                "continuity scope changed (expected {}:{} -> {:?} memory={}, actual {}:{} -> {:?} memory={})",
                expected.cwd.display(),
                expected.job,
                expected.source_path,
                expected.memory,
                actual.cwd.display(),
                actual.job,
                actual.source_path,
                actual.memory
            ),
            ContinuityError::RequestEpochOverflow => {
                write!(f, "source request epoch overflow")
            }
            ContinuityError::HeadOverflow => write!(f, "publication head overflow"),
            ContinuityError::GenerationOverflow => write!(f, "checkpoint generation overflow"),
            ContinuityError::StaleSourceRequest { expected, actual } => write!(
                f,
                "stale source request (latest epoch {expected}, ticket {actual})"
            ),
            ContinuityError::StalePublicationHead { expected, actual } => write!(
                f,
                "stale publication head (current {expected}, ticket {actual})"
            ),
            ContinuityError::StaleGeneration { expected, actual } => write!(
                f,
                "stale checkpoint generation (current {expected}, ticket {actual})"
            ),
            ContinuityError::SourceRequestMismatch(reason) => {
                write!(f, "source request mismatch: {reason}")
            }
            ContinuityError::StaleWorld(reason) => {
                write!(f, "stale publication world: {reason}")
            }
            ContinuityError::MainSourceChanged(reason) => {
                write!(f, "main source changed: {reason}")
            }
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
        use sha2::{Digest, Sha256};
        use std::io::Read;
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
        let mut file = std::fs::File::open(path)
            .map_err(|error| format!("cannot read {}: {error}", path.display()))?;
        let opened_meta = file
            .metadata()
            .map_err(|error| format!("cannot stat {}: {error}", path.display()))?;
        if opened_meta.dev() != meta.dev() || opened_meta.ino() != meta.ino() {
            return Err(format!(
                "{} changed identity while being receipted",
                path.display()
            ));
        }
        let mut hasher = Sha256::new();
        let mut buf = [0u8; 32 * 1024];
        let mut total = 0u64;
        loop {
            match file.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => {
                    total = total.saturating_add(n as u64);
                    hasher.update(&buf[..n]);
                }
                Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(error) => return Err(format!("cannot read {}: {error}", path.display())),
            }
        }
        if total != meta.len() {
            return Err(format!(
                "{} changed while being receipted ({} vs {} bytes)",
                path.display(),
                total,
                meta.len()
            ));
        }
        Ok(KnownFileState::Regular {
            dev: meta.dev(),
            ino: meta.ino(),
            nlink: meta.nlink(),
            len: meta.len(),
            mtime: seconds(&meta),
            sha256: hasher.finalize().into(),
        })
    }

    /// Verify the post-write bytes and metadata.  A partial or mismatched
    /// post-state is a failure (the caller turns it into `ContinuityUnknown`);
    /// it is never repaired here.
    pub(crate) fn capture_verified_after(
        path: &Path,
        expected: &[u8],
    ) -> Result<KnownFileState, String> {
        Self::capture_verified_after_with_sha256(path, expected, None)
    }

    /// Verify the post-write bytes and metadata by freshly reading every byte
    /// from disk and comparing byte-for-byte against `expected`.  When the
    /// caller already computed `sha256(expected)` for the exact immutable
    /// written buffer, that digest is reused only after the fresh read proves
    /// every byte on disk equals `expected` identically.
    pub(crate) fn capture_verified_after_with_sha256(
        path: &Path,
        expected: &[u8],
        expected_sha256: Option<[u8; 32]>,
    ) -> Result<KnownFileState, String> {
        use sha2::{Digest, Sha256};
        use std::io::Read;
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
        let mut file = std::fs::File::open(path)
            .map_err(|error| format!("cannot read {} after write: {error}", path.display()))?;
        let opened_meta = file
            .metadata()
            .map_err(|error| format!("cannot stat {} after write: {error}", path.display()))?;
        if opened_meta.dev() != meta.dev() || opened_meta.ino() != meta.ino() {
            return Err(format!(
                "{} post-write bytes/metadata differ from the write",
                path.display()
            ));
        }
        let mut hasher = expected_sha256.is_none().then(Sha256::new);
        let mut buf = [0u8; 32 * 1024];
        let mut offset = 0usize;
        loop {
            match file.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => {
                    let Some(end) = offset.checked_add(n) else {
                        return Err(format!(
                            "{} post-write bytes/metadata differ from the write",
                            path.display()
                        ));
                    };
                    if end > expected.len() || buf[..n] != expected[offset..end] {
                        return Err(format!(
                            "{} post-write bytes/metadata differ from the write",
                            path.display()
                        ));
                    }
                    if let Some(ref mut hasher) = hasher {
                        hasher.update(&buf[..n]);
                    }
                    offset = end;
                }
                Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(error) => {
                    return Err(format!(
                        "cannot read {} after write: {error}",
                        path.display()
                    ));
                }
            }
        }
        if offset != expected.len() || meta.len() != expected.len() as u64 {
            return Err(format!(
                "{} post-write bytes/metadata differ from the write",
                path.display()
            ));
        }
        let sha256 = match (expected_sha256, hasher) {
            (Some(digest), None) => {
                debug_assert_eq!(digest, crate::checkpoint::sha256(expected));
                digest
            }
            (_, Some(hasher)) => hasher.finalize().into(),
            (None, None) => unreachable!("hasher initialized when expected_sha256 is None"),
        };
        Ok(KnownFileState::Regular {
            dev: meta.dev(),
            ino: meta.ino(),
            nlink: meta.nlink(),
            len: meta.len(),
            mtime: seconds(&meta),
            sha256,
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

/// One directory-entry fact used only to prove the bounded before/after entry
/// delta around our own writes.  It is never adopted as a new baseline and
/// does not hash unrelated file contents.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct DirectoryEntryFacts {
    pub(crate) name: std::ffi::OsString,
    pub(crate) kind: LocalKind,
    pub(crate) symlink: Option<PathBuf>,
    pub(crate) dev: u64,
    pub(crate) ino: u64,
    pub(crate) nlink: u64,
    pub(crate) len: u64,
    pub(crate) mtime: i64,
}

impl DirectoryEntryFacts {
    pub(crate) fn capture_dir(path: &Path) -> Result<Vec<DirectoryEntryFacts>, String> {
        use std::os::unix::fs::MetadataExt;
        let read_dir = std::fs::read_dir(path)
            .map_err(|error| format!("cannot read directory {}: {error}", path.display()))?;
        let mut entries = Vec::new();
        for child in read_dir {
            let child = child.map_err(|error| format!("cannot read directory entry: {error}"))?;
            let child_path = child.path();
            let meta = std::fs::symlink_metadata(&child_path).map_err(|error| {
                format!(
                    "cannot stat directory entry {}: {error}",
                    child_path.display()
                )
            })?;
            let file_type = meta.file_type();
            let kind = if file_type.is_symlink() {
                LocalKind::Symlink
            } else if file_type.is_dir() {
                LocalKind::Directory
            } else if file_type.is_file() {
                LocalKind::Regular
            } else {
                LocalKind::Other
            };
            let symlink = if kind == LocalKind::Symlink {
                std::fs::read_link(&child_path).ok()
            } else {
                None
            };
            entries.push(DirectoryEntryFacts {
                name: child.file_name(),
                kind,
                symlink,
                dev: meta.dev(),
                ino: meta.ino(),
                nlink: meta.nlink(),
                len: meta.len(),
                mtime: seconds(&meta),
            });
        }
        entries.sort_by(|a, b| a.name.cmp(&b.name));
        Ok(entries)
    }

    pub(crate) fn from_local(entry: &LocalEntry) -> Option<DirectoryEntryFacts> {
        let (dev, ino) = entry.inode?;
        let nlink = entry.nlink?;
        let mtime = entry.mtime?;
        Some(DirectoryEntryFacts {
            name: entry.rel_path.file_name()?.to_os_string(),
            kind: entry.kind,
            symlink: entry.symlink.clone(),
            dev,
            ino,
            nlink,
            len: entry.len,
            mtime,
        })
    }

    pub(crate) fn matches_known(&self, known: &KnownFileState) -> bool {
        let KnownFileState::Regular {
            dev,
            ino,
            nlink,
            len,
            mtime,
            ..
        } = known
        else {
            return false;
        };
        self.kind == LocalKind::Regular
            && self.symlink.is_none()
            && self.dev == *dev
            && self.ino == *ino
            && self.nlink == *nlink
            && self.len == *len
            && self.mtime == *mtime
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct DirectoryDelta {
    pub(crate) before: DirectoryIdentity,
    pub(crate) after: DirectoryIdentity,
    /// Sorted exact directory-entry facts before the first write.
    pub(crate) before_entries: Vec<DirectoryEntryFacts>,
    /// Sorted exact directory-entry facts after the last write.
    pub(crate) after_entries: Vec<DirectoryEntryFacts>,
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
/// Verified metadata transition for the immediate non-symlink parent
/// directory of an [`AdmittedChildEdit`] when an editor atomically replaces
/// the child file inside a subdirectory.  Directory identity (`dev`, `ino`,
/// `nlink`) must remain unchanged; exact pre-edit and post-edit `(len, mtime)`
/// are pinned and re-verified through publication.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct AdmittedParentDirUpdate {
    pub(crate) root: PathBuf,
    pub(crate) rel_path: PathBuf,
    pub(crate) canonical: PathBuf,
    pub(crate) dev: u64,
    pub(crate) ino: u64,
    pub(crate) nlink: u64,
    pub(crate) before_len: u64,
    pub(crate) before_mtime: i64,
    pub(crate) after_len: u64,
    pub(crate) after_mtime: i64,
    pub(crate) after_mtime_nsec: i64,
    pub(crate) after_ctime: i64,
    pub(crate) after_ctime_nsec: i64,
}

impl AdmittedParentDirUpdate {
    pub(crate) fn matches_before(&self, entry: &LocalEntry) -> bool {
        entry.root == self.root
            && entry.rel_path == self.rel_path
            && entry.kind == LocalKind::Directory
            && entry.symlink.is_none()
            && entry.inode == Some((self.dev, self.ino))
            && entry.nlink == Some(self.nlink)
            && entry.len == self.before_len
            && entry.mtime == Some(self.before_mtime)
            && entry.sha256.is_none()
    }

    pub(crate) fn matches_after(&self, entry: &LocalEntry) -> bool {
        entry.root == self.root
            && entry.rel_path == self.rel_path
            && entry.kind == LocalKind::Directory
            && entry.symlink.is_none()
            && entry.inode == Some((self.dev, self.ino))
            && entry.nlink == Some(self.nlink)
            && entry.len == self.after_len
            && entry.mtime == Some(self.after_mtime)
            && entry.sha256.is_none()
    }

    pub(crate) fn matches_target_or_alias(
        &self,
        target_id: &Path,
        target_entry: &Path,
        target_inode: Option<(u64, u64)>,
    ) -> bool {
        if target_id == self.canonical
            || target_entry == self.canonical
            || target_inode == Some((self.dev, self.ino))
        {
            return true;
        }
        for candidate in [target_entry, target_id] {
            if std::fs::canonicalize(candidate)
                .ok()
                .is_some_and(|canon| canon == self.canonical)
            {
                return true;
            }
            if let Ok(meta) = std::fs::metadata(candidate) {
                use std::os::unix::fs::MetadataExt;
                if (meta.dev(), meta.ino()) == (self.dev, self.ino) {
                    return true;
                }
            }
        }
        false
    }

    pub(crate) fn verify_current(&self) -> Result<(), String> {
        let canonical = std::fs::canonicalize(&self.canonical).map_err(|error| {
            format!(
                "admitted child parent {} canonicalize failed: {error}",
                self.canonical.display()
            )
        })?;
        if canonical != self.canonical {
            return Err(format!(
                "admitted child parent {} canonical identity changed",
                self.canonical.display()
            ));
        }
        let meta = std::fs::symlink_metadata(&self.canonical).map_err(|error| {
            format!(
                "admitted child parent {} stat failed: {error}",
                self.canonical.display()
            )
        })?;
        if !meta.is_dir() || meta.file_type().is_symlink() {
            return Err(format!(
                "admitted child parent {} is not a non-symlink directory",
                self.canonical.display()
            ));
        }
        use std::os::unix::fs::MetadataExt;
        let mtime = meta
            .modified()
            .ok()
            .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|duration| duration.as_secs() as i64);
        if (meta.dev(), meta.ino()) != (self.dev, self.ino)
            || meta.nlink() != self.nlink
            || meta.len() != self.after_len
            || mtime != Some(self.after_mtime)
            || meta.mtime_nsec() != self.after_mtime_nsec
            || meta.ctime() != self.after_ctime
            || meta.ctime_nsec() != self.after_ctime_nsec
        {
            return Err(format!(
                "admitted child parent {} metadata changed after admission",
                self.canonical.display()
            ));
        }
        Ok(())
    }
}

/// Verified single-file edit of one existing regular single-link local child
/// file that was never observed before the selected checkpoint.  Carries both
/// the exact pre-edit world entry state and the exact freshly verified
/// post-edit state; never weakens full local scans, symlink/hardlink checks,
/// or main-source identity.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct AdmittedChildEdit {
    pub(crate) root: PathBuf,
    pub(crate) rel_path: PathBuf,
    pub(crate) canonical: PathBuf,
    pub(crate) before: KnownFileState,
    pub(crate) after: KnownFileState,
    pub(crate) parent_dir: Option<AdmittedParentDirUpdate>,
}

impl AdmittedChildEdit {
    pub(crate) fn before_inode(&self) -> Option<(u64, u64)> {
        self.before.regular().map(|(dev, ino, ..)| (dev, ino))
    }

    pub(crate) fn after_inode(&self) -> Option<(u64, u64)> {
        self.after.regular().map(|(dev, ino, ..)| (dev, ino))
    }

    pub(crate) fn after_regular(&self) -> Option<(u64, u64, u64, u64, i64, [u8; 32])> {
        self.after.regular()
    }

    pub(crate) fn protects(&self, path: &Path, inode: Option<(u64, u64)>) -> bool {
        path == self.canonical
            || inode
                .is_some_and(|id| Some(id) == self.before_inode() || Some(id) == self.after_inode())
    }

    /// Re-verify live canonical non-symlink identity, non-symlink ancestor
    /// chain up to `root`, single-link regular file type, exact `(dev, ino)`,
    /// `len`, `mtime`, and full-file `sha256` against `self.after`.
    pub(crate) fn verify_current(&self) -> Result<(), String> {
        let canonical = std::fs::canonicalize(&self.canonical).map_err(|error| {
            format!(
                "admitted child {} canonicalize failed: {error}",
                self.canonical.display()
            )
        })?;
        if canonical != self.canonical {
            return Err(format!(
                "admitted child {} canonical identity changed",
                self.canonical.display()
            ));
        }
        let mut parent = self.canonical.parent().ok_or_else(|| {
            format!(
                "admitted child {} has no parent directory",
                self.canonical.display()
            )
        })?;
        loop {
            let meta = std::fs::symlink_metadata(parent).map_err(|error| {
                format!(
                    "admitted child parent {} stat failed: {error}",
                    parent.display()
                )
            })?;
            if !meta.is_dir() || meta.file_type().is_symlink() {
                return Err(format!(
                    "admitted child parent {} is not a non-symlink directory",
                    parent.display()
                ));
            }
            if parent == self.root {
                break;
            }
            parent = parent.parent().ok_or_else(|| {
                format!(
                    "admitted child {} escaped root {}",
                    self.canonical.display(),
                    self.root.display()
                )
            })?;
        }
        let current = KnownFileState::capture_before(&self.canonical)?;
        if current != self.after {
            return Err(format!(
                "admitted child {} changed after admission",
                self.canonical.display()
            ));
        }
        if let Some(parent_dir) = &self.parent_dir {
            parent_dir.verify_current()?;
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PublicationReceipt {
    pub(crate) head_before: u64,
    pub(crate) request_epoch: u64,
    pub(crate) source_sha256: Option<[u8; 32]>,
    /// Exact main-source entry path when this publication was continuity-bound.
    /// The main source is validated separately and is never treated as an own
    /// output or directory-entry delta.
    pub(crate) main_entry: Option<PathBuf>,
    /// Verified single-child edit admitted for this continuity branch, if any.
    pub(crate) child_edit: Option<AdmittedChildEdit>,
    pub(crate) writes: Vec<PublishedFileReceipt>,
    pub(crate) directories: Vec<DirectoryDelta>,
}

impl PublicationReceipt {
    pub(crate) fn from_verified_delta(
        head_before: u64,
        request_epoch: u64,
        source_sha256: Option<[u8; 32]>,
        main_entry: Option<PathBuf>,
        delta: OwnWriteDelta,
    ) -> PublicationReceipt {
        PublicationReceipt {
            head_before,
            request_epoch,
            source_sha256,
            main_entry,
            child_edit: None,
            writes: delta.writes,
            directories: delta.directories,
        }
    }

    pub(crate) fn with_child_edit(mut self, child_edit: Option<AdmittedChildEdit>) -> Self {
        self.child_edit = child_edit;
        self
    }
}

/// Actual main-source identity bound to continuity.  It is derived from the
/// captured `SourceOpen` baseline and current admitted metadata, never from a
/// guessed `.tex` name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct MainSourceIdentity {
    pub(crate) canonical: PathBuf,
    pub(crate) entry_path: PathBuf,
    pub(crate) job: String,
    pub(crate) origin: MainSourceOrigin,
    pub(crate) raw_len: u64,
    pub(crate) raw_sha256: [u8; 32],
    pub(crate) inodes: Vec<(u64, u64)>,
}

impl MainSourceIdentity {
    pub(crate) fn from_baseline(
        baseline: &MainSourceBaseline,
        current_inode: Option<(u64, u64)>,
        job: &str,
    ) -> MainSourceIdentity {
        Self::from_admitted(
            baseline,
            baseline.raw_len,
            baseline.raw_sha256,
            current_inode,
            job,
        )
    }

    pub(crate) fn from_admitted(
        baseline: &MainSourceBaseline,
        raw_len: u64,
        raw_sha256: [u8; 32],
        current_inode: Option<(u64, u64)>,
        job: &str,
    ) -> MainSourceIdentity {
        let mut inodes = Vec::new();
        if let Some(inode) = baseline.inode_at_open {
            inodes.push(inode);
        }
        if let Some(inode) = current_inode {
            if !inodes.contains(&inode) {
                inodes.push(inode);
            }
        }
        MainSourceIdentity {
            canonical: baseline.canonical.clone(),
            entry_path: baseline.entry_path.clone(),
            job: job.to_string(),
            origin: baseline.origin,
            raw_len,
            raw_sha256,
            inodes,
        }
    }

    /// True when a publication target could overwrite the main source or one
    /// of its captured/admitted aliases.
    pub(crate) fn protects(&self, target_id: &Path, inode: Option<(u64, u64)>) -> bool {
        target_id == self.canonical
            || target_id == self.entry_path
            || inode.is_some_and(|inode| self.inodes.contains(&inode))
    }

    pub(crate) fn verify_current(&self, overlay: Option<&[u8]>) -> Result<(), ContinuityError> {
        match self.origin {
            MainSourceOrigin::SourceOverlay => {
                let bytes = overlay.ok_or_else(|| {
                    ContinuityError::MainSourceChanged(
                        "memory source overlay is missing at commit".into(),
                    )
                })?;
                if bytes.len() as u64 != self.raw_len
                    || crate::checkpoint::sha256(bytes) != self.raw_sha256
                {
                    return Err(ContinuityError::MainSourceChanged(
                        "memory source bytes differ from the admitted revision".into(),
                    ));
                }
            }
            MainSourceOrigin::Disk => {
                use std::os::unix::fs::MetadataExt;
                if overlay.is_some() {
                    return Err(ContinuityError::MainSourceChanged(
                        "disk source unexpectedly has an overlay at commit".into(),
                    ));
                }
                let meta = std::fs::metadata(&self.canonical).map_err(|error| {
                    ContinuityError::MainSourceChanged(format!(
                        "{}: {error}",
                        self.canonical.display()
                    ))
                })?;
                if !meta.is_file() || meta.nlink() != 1 {
                    return Err(ContinuityError::MainSourceChanged(
                        "main source is not a single-link regular file".into(),
                    ));
                }
                let inode = (meta.dev(), meta.ino());
                if !self.inodes.is_empty() && !self.inodes.contains(&inode) {
                    return Err(ContinuityError::MainSourceChanged(
                        "main source inode changed after admission".into(),
                    ));
                }
                let bytes = std::fs::read(&self.entry_path).map_err(|error| {
                    ContinuityError::MainSourceChanged(format!(
                        "{}: {error}",
                        self.entry_path.display()
                    ))
                })?;
                if bytes.len() as u64 != self.raw_len
                    || crate::checkpoint::sha256(&bytes) != self.raw_sha256
                {
                    return Err(ContinuityError::MainSourceChanged(
                        "main source bytes differ from the admitted revision".into(),
                    ));
                }
                let canonical = std::fs::canonicalize(&self.entry_path).map_err(|error| {
                    ContinuityError::MainSourceChanged(format!(
                        "{}: {error}",
                        self.entry_path.display()
                    ))
                })?;
                if canonical != self.canonical {
                    return Err(ContinuityError::MainSourceChanged(
                        "main source canonical identity changed".into(),
                    ));
                }
            }
        }
        Ok(())
    }
}

/// Read-only source request check against the actual captured main
/// `SourceOpen` baseline.  Exact spelling, default `.tex`, canonical alias and
/// memory logical-path forms are accepted only when they identify the actual
/// main source; everything else is a typed refusal.
pub(crate) fn verify_source_request(
    key: &DocumentJobKey,
    source: &RequestedSource,
    main: &MainSourceBaseline,
    job: &str,
    actual_source_sha256: [u8; 32],
) -> Result<(), ContinuityError> {
    if key.job != job {
        return Err(ContinuityError::SourceRequestMismatch(format!(
            "requested job {:?} does not match actual job {:?}",
            key.job, job
        )));
    }
    let memory = source.is_memory();
    let actual_memory = main.origin == MainSourceOrigin::SourceOverlay;
    if memory != actual_memory {
        return Err(ContinuityError::SourceRequestMismatch(
            "requested source origin does not match the actual main source".into(),
        ));
    }
    if let Some(declared) = source.sha256() {
        if declared != actual_source_sha256 {
            return Err(ContinuityError::SourceRequestMismatch(
                "requested source digest does not match the actual revision bytes".into(),
            ));
        }
    }
    let declared = source.declared_path();
    let mut candidates: Vec<PathBuf> = vec![declared.to_path_buf()];
    if declared.extension().is_none() {
        candidates.push(declared.with_extension("tex"));
    }
    if let Ok(canonical) = std::fs::canonicalize(declared) {
        candidates.push(canonical);
    }
    let matched = candidates
        .iter()
        .any(|candidate| candidate == &main.entry_path || candidate == &main.canonical);
    if !matched {
        return Err(ContinuityError::SourceRequestMismatch(format!(
            "requested source {} does not identify actual main {} / {}",
            declared.display(),
            main.entry_path.display(),
            main.canonical.display()
        )));
    }
    Ok(())
}

/// Immutable continuity binding captured with `C`.  It is plain data beside
/// the VM; no owner handle is reachable through deep cloning.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ContinuitySnapshot {
    pub(crate) key: DocumentJobKey,
    pub(crate) capture_request_epoch: u64,
    pub(crate) capture_head: u64,
    pub(crate) capture_generation: u64,
    pub(crate) world_digest: [u8; 32],
    pub(crate) main: MainSourceIdentity,
}

/// Read-only admission result: a fresh Bound ticket for the latest explicit
/// request/current head plus the exact expected world used by runtime guards
/// and physical rebinding.
#[derive(Clone)]
pub(crate) struct ContinuityAdmission {
    pub(crate) ticket: ContinuityTicket,
    pub(crate) expected_world: Arc<ExpectedLocalWorld>,
    pub(crate) main: MainSourceIdentity,
}

/// Commit-time continuity context held beside the attempt/layer.
#[derive(Clone)]
pub(crate) struct ContinuityCommitGuard {
    pub(crate) ticket: ContinuityTicket,
    pub(crate) world: ExpectedLocalWorld,
    pub(crate) main: MainSourceIdentity,
    /// Present only for an edited continuity branch.  The commit layer mints
    /// the opaque seal from this exact token on verified success.
    pub(crate) branch_token: Option<BranchToken>,
    /// Verified single-child edit admitted for this branch, if any.
    pub(crate) child_edit: Option<AdmittedChildEdit>,
}

impl ContinuityCommitGuard {
    pub(crate) fn verify_before_write(&self) -> Result<(), ContinuityError> {
        let owner = self.ticket.handle().borrow();
        owner.check_publication(&self.ticket)?;
        let world = owner.current_world().ok_or_else(|| {
            ContinuityError::WorldUnavailable("owner has no current verified world")
        })?;
        if Some(world.world_digest()) != self.ticket.bound_world_digest() {
            return Err(ContinuityError::StaleWorld(
                "owner world digest no longer matches the ticket".into(),
            ));
        }
        if world.world_digest() != self.world.world_digest() {
            return Err(ContinuityError::StaleWorld(
                "commit world digest no longer matches the ticket".into(),
            ));
        }
        Ok(())
    }

    pub(crate) fn mark_unknown(&self, reason: impl Into<String>) {
        self.ticket
            .handle()
            .borrow_mut()
            .mark_unknown(reason.into());
    }
}

/// Opaque process-local proof that one exact edited branch completed a
/// verified continuity commit.  It is minted only by `FileLayer::commit` after
/// the receipt has advanced the live head.  It is not serializable, not a
/// formatted receipt and not constructible from a caller-supplied head.
#[derive(Clone, Debug)]
pub(crate) struct ContinuityCommitSeal {
    owner_id: Arc<()>,
    key: DocumentJobKey,
    branch: BranchToken,
    request_epoch: u64,
    generation: u64,
    head_before: u64,
    head_after: u64,
    source_sha256: [u8; 32],
    main: MainSourceIdentity,
    world_digest: [u8; 32],
}

impl ContinuityCommitSeal {
    /// The only constructor.  Returns `None` unless the ticket is fully bound,
    /// the head advance is exactly one, and the source digest is present.  The
    /// private file-layer witness proves this is called only after a verified
    /// receipt advanced the live head.
    pub(crate) fn from_verified_commit(
        ticket: &ContinuityTicket,
        branch: BranchToken,
        main: MainSourceIdentity,
        world_digest: [u8; 32],
        head_after: u64,
        _witness: VerifiedCommitWitness,
    ) -> Option<ContinuityCommitSeal> {
        let source_sha256 = ticket.source_sha256()?;
        let head_before = ticket.expected_head();
        let expected_head_after = head_before.checked_add(1)?;
        if expected_head_after != head_after {
            return None;
        }
        Some(ContinuityCommitSeal {
            owner_id: Arc::clone(&ticket.owner_id),
            key: ticket.key.clone(),
            branch,
            request_epoch: ticket.request_epoch,
            generation: ticket.generation,
            head_before,
            head_after,
            source_sha256,
            main,
            world_digest,
        })
    }

    pub(crate) fn binds_branch(&self, branch: &BranchToken) -> bool {
        self.branch.same(branch)
    }

    pub(crate) fn head_before(&self) -> u64 {
        self.head_before
    }

    pub(crate) fn head_after(&self) -> u64 {
        self.head_after
    }

    pub(crate) fn request_epoch(&self) -> u64 {
        self.request_epoch
    }

    pub(crate) fn generation(&self) -> u64 {
        self.generation
    }

    pub(crate) fn source_sha256(&self) -> [u8; 32] {
        self.source_sha256
    }

    pub(crate) fn main(&self) -> &MainSourceIdentity {
        &self.main
    }

    pub(crate) fn key(&self) -> &DocumentJobKey {
        &self.key
    }

    pub(crate) fn world_digest(&self) -> [u8; 32] {
        self.world_digest
    }

    pub(crate) fn same_owner(&self, owner_id: &Arc<()>) -> bool {
        Arc::ptr_eq(&self.owner_id, owner_id)
    }
}

/// Derived current publication world.  The captured local baseline remains
/// immutable history; this type is built from captured facts and changed only
/// by verified own-write receipts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ExpectedLocalWorld {
    roots: Vec<PathBuf>,
    root_identities: Vec<(PathBuf, (u64, u64))>,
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
        if captured.root_identities.len() != captured.roots.len()
            || captured.root_identities.iter().map(|(path, _)| path)
                .ne(captured.roots.iter())
        {
            return Err(ContinuityError::WorldUnavailable(
                "captured root identities do not cover the roots",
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
        let world_digest = world_digest(&captured.roots, &captured.root_identities, captured.caps, &entries);
        Ok(ExpectedLocalWorld {
            roots: captured.roots.clone(),
            root_identities: captured.root_identities.clone(),
            caps: captured.caps,
            entries,
            world_digest,
        })
    }

    pub(crate) fn roots(&self) -> &[PathBuf] {
        &self.roots
    }

    pub(crate) fn validate_root_identities(&self) -> Result<(), ContinuityError> {
        use std::os::unix::fs::MetadataExt;
        if self.root_identities.len() != self.roots.len() {
            return Err(ContinuityError::StaleWorld("missing root identity".into()));
        }
        for (root, (dev, ino)) in &self.root_identities {
            let meta = std::fs::symlink_metadata(root).map_err(|error| {
                ContinuityError::StaleWorld(format!("root identity unavailable: {error}"))
            })?;
            if !meta.is_dir() || meta.file_type().is_symlink()
                || (meta.dev(), meta.ino()) != (*dev, *ino)
            {
                return Err(ContinuityError::StaleWorld(format!(
                    "root identity changed: {}", root.display()
                )));
            }
        }
        Ok(())
    }

    /// Identity justified by the captured world, never adopted from live disk.
    pub(crate) fn publication_parent_identity(&self, path: &Path) -> Option<(u64, u64)> {
        self.root_identities.iter().find(|(root, _)| root == path)
            .map(|(_, identity)| *identity)
            .or_else(|| self.entry_for_path(path)
                .filter(|entry| entry.kind == LocalKind::Directory && entry.symlink.is_none())
                .and_then(|entry| entry.inode))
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

    /// Lexical captured-world lookup.  Never consults changing disk state.
    pub(crate) fn entry_for_path(&self, path: &Path) -> Option<&LocalEntry> {
        let (root, rel) = self.locate(path)?;
        self.entry_index(&root, &rel)
            .map(|index| &self.entries[index])
    }

    pub(crate) fn covers_path(&self, path: &Path) -> bool {
        self.locate(path).is_some()
    }

    /// Pre-write coverage check, separate from pure receipt application.
    /// Both spellings must identify the same captured entry; every parent
    /// within its root must be a captured, non-symlink directory.
    pub(crate) fn covers_publication(&self, id: &Path, entry: &Path) -> bool {
        let Some((root, relative)) = self.locate(entry) else {
            return false;
        };
        if self.locate(id) != Some((root.clone(), relative))
            || entry
                .components()
                .any(|part| matches!(part, std::path::Component::ParentDir))
        {
            return false;
        }
        let Some(mut parent) = entry.parent() else {
            return false;
        };
        loop {
            let Ok(metadata) = std::fs::symlink_metadata(parent) else {
                return false;
            };
            if !metadata.is_dir() || metadata.file_type().is_symlink() {
                return false;
            }
            if parent == root {
                return self.validate_root_identities().is_ok();
            }
            if !self.entry_for_path(parent).is_some_and(|entry| {
                entry.kind == LocalKind::Directory && entry.symlink.is_none()
            }) {
                return false;
            }
            let Some(next) = parent.parent() else {
                return false;
            };
            parent = next;
        }
    }

    /// Compare one current local path with this derived world entry.  This is
    /// a read-only check; a successful comparison never replaces the entry.
    pub(crate) fn entry_matches_current(&self, path: &Path) -> bool {
        use std::os::unix::fs::MetadataExt;
        let Some(entry) = self.entry_for_path(path) else {
            return false;
        };
        let Ok(meta) = std::fs::symlink_metadata(path) else {
            return false;
        };
        let file_type = meta.file_type();
        let kind = if file_type.is_symlink() {
            LocalKind::Symlink
        } else if file_type.is_dir() {
            LocalKind::Directory
        } else if file_type.is_file() {
            LocalKind::Regular
        } else {
            LocalKind::Other
        };
        if kind != entry.kind
            || meta.len() != entry.len
            || Some((meta.dev(), meta.ino())) != entry.inode
            || Some(meta.nlink()) != entry.nlink
        {
            return false;
        }
        if kind == LocalKind::Symlink {
            return std::fs::read_link(path).ok() == entry.symlink;
        }
        if kind == LocalKind::Regular {
            let Ok(bytes) = std::fs::read(path) else {
                return false;
            };
            return entry.sha256 == Some(crate::checkpoint::sha256(&bytes));
        }
        true
    }

    /// Read-only validation of the current bounded local scan against this
    /// derived world, excluding the main source.  The scan is compared and
    /// discarded; it never becomes the next baseline.
    pub(crate) fn validate_current(&self, main: &Path) -> Result<(), ContinuityError> {
        self.validate_current_with_child(main, None)
    }

    /// Read-only full-scan validation against this derived world, excluding
    /// `main` and allowing at most one verified `child` whose live disk state
    /// must match `child.after` while its world entry matches `child.before`.
    pub(crate) fn validate_current_with_child(
        &self,
        main: &Path,
        child: Option<&AdmittedChildEdit>,
    ) -> Result<(), ContinuityError> {
        self.validate_root_identities()?;
        let current = LocalBaselineFingerprint::capture(&self.roots, self.caps);
        if !current.edit_available() {
            return Err(ContinuityError::StaleWorld(
                "current local scan overflowed or is unavailable".into(),
            ));
        }
        let expected: Vec<_> = self
            .entries
            .iter()
            .filter(|entry| entry.root.join(&entry.rel_path) != main)
            .collect();
        let actual: Vec<_> = current
            .entries
            .iter()
            .filter(|entry| entry.root.join(&entry.rel_path) != main)
            .collect();
        if expected.len() != actual.len() {
            return Err(ContinuityError::StaleWorld(
                "main-independent local entry count changed".into(),
            ));
        }
        let mut matched_child = false;
        let mut matched_parent_dir = false;
        for (expected, actual) in expected.iter().zip(actual.iter()) {
            if let Some(admitted) = child {
                if expected.root == admitted.root && expected.rel_path == admitted.rel_path {
                    if actual.root != admitted.root
                        || actual.rel_path != admitted.rel_path
                        || !entry_matches_known(expected, &admitted.before)
                        || !entry_matches_known(actual, &admitted.after)
                    {
                        return Err(ContinuityError::StaleWorld(format!(
                            "admitted child changed: {}",
                            expected.rel_path.display()
                        )));
                    }
                    matched_child = true;
                    continue;
                }
                if let Some(parent_dir) = &admitted.parent_dir {
                    if expected.root == parent_dir.root && expected.rel_path == parent_dir.rel_path
                    {
                        if !parent_dir.matches_before(expected) || !parent_dir.matches_after(actual)
                        {
                            return Err(ContinuityError::StaleWorld(format!(
                                "admitted child parent directory changed: {}",
                                expected.rel_path.display()
                            )));
                        }
                        matched_parent_dir = true;
                        continue;
                    }
                }
            }
            if expected.root != actual.root
                || expected.rel_path != actual.rel_path
                || expected.kind != actual.kind
                || expected.len != actual.len
                || expected.mtime != actual.mtime
                || expected.inode != actual.inode
                || expected.nlink != actual.nlink
                || expected.symlink != actual.symlink
                || expected.sha256 != actual.sha256
            {
                return Err(ContinuityError::StaleWorld(format!(
                    "local entry changed: {}",
                    expected.rel_path.display()
                )));
            }
        }
        if let Some(admitted) = child {
            if !matched_child {
                return Err(ContinuityError::StaleWorld(format!(
                    "admitted child missing from world: {}",
                    admitted.rel_path.display()
                )));
            }
            if let Some(parent_dir) = &admitted.parent_dir {
                if !matched_parent_dir {
                    return Err(ContinuityError::StaleWorld(format!(
                        "admitted child parent directory missing from world: {}",
                        parent_dir.rel_path.display()
                    )));
                }
            }
            admitted
                .verify_current()
                .map_err(ContinuityError::StaleWorld)?;
        }
        Ok(())
    }

    /// Full bounded local scan looking for at most one modified existing
    /// single-link regular local child file (excluding `main`), optionally
    /// accompanied solely by a metadata-only `(len, mtime)` update on its
    /// immediate non-symlink parent directory (same `(dev, ino)` and `nlink`)
    /// from an atomic replacement save, with zero added, removed, renamed,
    /// symlink, hardlink, or unrelated directory changes.
    /// Returns `Ok(None)` when every non-main local entry is unchanged.
    pub(crate) fn detect_single_changed_regular_child(
        &self,
        main: &Path,
    ) -> Result<Option<AdmittedChildEdit>, ContinuityError> {
        self.validate_root_identities()?;
        let current = LocalBaselineFingerprint::capture(&self.roots, self.caps);
        if !current.edit_available() {
            return Err(ContinuityError::StaleWorld(
                "current local scan overflowed or is unavailable".into(),
            ));
        }
        let expected: Vec<_> = self
            .entries
            .iter()
            .filter(|entry| entry.root.join(&entry.rel_path) != main)
            .collect();
        let actual: Vec<_> = current
            .entries
            .iter()
            .filter(|entry| entry.root.join(&entry.rel_path) != main)
            .collect();
        if expected.len() != actual.len() {
            return Err(ContinuityError::StaleWorld(
                "main-independent local entry count changed".into(),
            ));
        }
        let mut changed_file: Option<(&LocalEntry, &LocalEntry)> = None;
        let mut changed_dir: Option<(&LocalEntry, &LocalEntry)> = None;
        for (exp, act) in expected.iter().zip(actual.iter()) {
            let same = exp.root == act.root
                && exp.rel_path == act.rel_path
                && exp.kind == act.kind
                && exp.len == act.len
                && exp.mtime == act.mtime
                && exp.inode == act.inode
                && exp.nlink == act.nlink
                && exp.symlink == act.symlink
                && exp.sha256 == act.sha256;
            if same {
                continue;
            }
            if exp.kind == LocalKind::Directory && act.kind == LocalKind::Directory {
                if changed_dir.is_some() {
                    return Err(ContinuityError::StaleWorld(
                        "multiple local directories changed".into(),
                    ));
                }
                changed_dir = Some((exp, act));
            } else {
                if changed_file.is_some() {
                    return Err(ContinuityError::StaleWorld(
                        "multiple local entries changed".into(),
                    ));
                }
                changed_file = Some((exp, act));
            }
        }
        let Some((exp, act)) = changed_file else {
            if let Some((exp_dir, _)) = changed_dir {
                return Err(ContinuityError::StaleWorld(format!(
                    "local entry changed: {}",
                    exp_dir.rel_path.display()
                )));
            }
            return Ok(None);
        };
        if exp.root != act.root
            || exp.rel_path != act.rel_path
            || exp.kind != LocalKind::Regular
            || act.kind != LocalKind::Regular
            || exp.symlink.is_some()
            || act.symlink.is_some()
            || exp.nlink != Some(1)
            || act.nlink != Some(1)
        {
            return Err(ContinuityError::StaleWorld(format!(
                "local entry changed: {}",
                exp.rel_path.display()
            )));
        }
        let (
            Some((exp_dev, exp_ino)),
            Some(exp_mtime),
            Some(exp_sha),
            Some((act_dev, act_ino)),
            Some(act_mtime),
            Some(act_sha),
        ) = (
            exp.inode, exp.mtime, exp.sha256, act.inode, act.mtime, act.sha256,
        )
        else {
            return Err(ContinuityError::StaleWorld(format!(
                "local entry lacks verified facts: {}",
                exp.rel_path.display()
            )));
        };
        let canonical = exp.root.join(&exp.rel_path);
        if canonical == main || !self.covers_publication(&canonical, &canonical) {
            return Err(ContinuityError::StaleWorld(format!(
                "local child outside covered non-symlink path: {}",
                exp.rel_path.display()
            )));
        }
        // A rename can leave both the directory size and whole-second mtime
        // unchanged. Pin its parent whenever the child identity changed.
        if changed_dir.is_none()
            && exp.inode != act.inode
            && let Some(rel) = exp.rel_path.parent().filter(|p| !p.as_os_str().is_empty())
        {
            changed_dir = Some(
                expected
                    .iter()
                    .copied()
                    .zip(actual.iter().copied())
                    .find(|(entry, _)| {
                        entry.root == exp.root
                            && entry.rel_path == rel
                            && entry.kind == LocalKind::Directory
                    })
                    .ok_or_else(|| {
                        ContinuityError::StaleWorld("missing child parent directory".into())
                    })?,
            );
        }
        let parent_dir = if let Some((exp_dir, act_dir)) = changed_dir {
            let expected_parent_rel = exp
                .rel_path
                .parent()
                .filter(|parent| !parent.as_os_str().is_empty());
            // An in-place edit cannot account for a directory metadata change.
            if (exp_dev, exp_ino) == (act_dev, act_ino)
                || expected_parent_rel != Some(exp_dir.rel_path.as_path())
                || exp_dir.root != exp.root
                || act_dir.root != exp.root
                || act_dir.rel_path != exp_dir.rel_path
                || exp_dir.symlink.is_some()
                || act_dir.symlink.is_some()
                || exp_dir.sha256.is_some()
                || act_dir.sha256.is_some()
            {
                return Err(ContinuityError::StaleWorld(format!(
                    "unrelated local directory changed: {}",
                    exp_dir.rel_path.display()
                )));
            }
            let (Some((dir_dev, dir_ino)), Some(dir_nlink), Some(before_mtime), Some(after_mtime)) = (
                exp_dir.inode.filter(|inode| act_dir.inode == Some(*inode)),
                exp_dir.nlink.filter(|nlink| act_dir.nlink == Some(*nlink)),
                exp_dir.mtime,
                act_dir.mtime,
            ) else {
                return Err(ContinuityError::StaleWorld(format!(
                    "local directory identity or facts changed: {}",
                    exp_dir.rel_path.display()
                )));
            };
            let parent_canonical = exp_dir.root.join(&exp_dir.rel_path);
            if canonical.parent() != Some(parent_canonical.as_path())
                || !self.covers_publication(&parent_canonical, &parent_canonical)
            {
                return Err(ContinuityError::StaleWorld(format!(
                    "local child parent directory outside covered non-symlink path: {}",
                    exp_dir.rel_path.display()
                )));
            }
            let parent_meta = std::fs::symlink_metadata(&parent_canonical).map_err(|error| {
                ContinuityError::StaleWorld(format!(
                    "local child parent {} stat failed: {error}",
                    parent_canonical.display()
                ))
            })?;
            use std::os::unix::fs::MetadataExt;
            Some(AdmittedParentDirUpdate {
                root: exp_dir.root.clone(),
                rel_path: exp_dir.rel_path.clone(),
                canonical: parent_canonical,
                dev: dir_dev,
                ino: dir_ino,
                nlink: dir_nlink,
                before_len: exp_dir.len,
                before_mtime,
                after_len: act_dir.len,
                after_mtime,
                after_mtime_nsec: parent_meta.mtime_nsec(),
                after_ctime: parent_meta.ctime(),
                after_ctime_nsec: parent_meta.ctime_nsec(),
            })
        } else {
            None
        };
        let candidate = AdmittedChildEdit {
            root: exp.root.clone(),
            rel_path: exp.rel_path.clone(),
            canonical,
            before: KnownFileState::Regular {
                dev: exp_dev,
                ino: exp_ino,
                nlink: 1,
                len: exp.len,
                mtime: exp_mtime,
                sha256: exp_sha,
            },
            after: KnownFileState::Regular {
                dev: act_dev,
                ino: act_ino,
                nlink: 1,
                len: act.len,
                mtime: act_mtime,
                sha256: act_sha,
            },
            parent_dir,
        };
        candidate
            .verify_current()
            .map_err(ContinuityError::StaleWorld)?;
        Ok(Some(candidate))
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
            // Associate the receipt using the already-validated canonical id;
            // the exact entry spelling must normalize to the same captured
            // root/relative path.  No filesystem canonicalization is used to
            // choose which captured entry a receipt means.
            let Some((root, rel)) = self.locate(&write.id) else {
                return Err(ContinuityError::ReceiptRefused(format!(
                    "publication path {} is outside the captured roots",
                    write.entry_path.display()
                )));
            };
            if self.locate(&write.entry_path) != Some((root.clone(), rel.clone())) {
                return Err(ContinuityError::ReceiptRefused(format!(
                    "publication spelling {} does not match its canonical association",
                    write.entry_path.display()
                )));
            }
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

        if let Some(child) = &receipt.child_edit {
            if written_paths.iter().any(|path| path == &child.canonical) {
                return Err(ContinuityError::ReceiptRefused(format!(
                    "admitted child {} was overwritten by publication",
                    child.canonical.display()
                )));
            }
            let Some((root, rel)) = self.locate(&child.canonical) else {
                return Err(ContinuityError::ReceiptRefused(format!(
                    "admitted child {} is outside the captured roots",
                    child.canonical.display()
                )));
            };
            if root != child.root || rel != child.rel_path {
                return Err(ContinuityError::ReceiptRefused(format!(
                    "admitted child {} does not match its root/relative path",
                    child.canonical.display()
                )));
            }
            let Some(index) = self.entry_index(&root, &rel) else {
                return Err(ContinuityError::ReceiptRefused(format!(
                    "admitted child {} has no captured entry",
                    child.canonical.display()
                )));
            };
            if !entry_matches_known(&self.entries[index], &child.before) {
                return Err(ContinuityError::ReceiptRefused(format!(
                    "admitted child {} pre-edit facts do not match the captured world",
                    child.canonical.display()
                )));
            }
            let KnownFileState::Regular {
                nlink: 1,
                dev,
                ino,
                len,
                mtime,
                sha256,
            } = &child.after
            else {
                return Err(ContinuityError::ReceiptRefused(format!(
                    "admitted child {} post-edit state is not a single-link regular file",
                    child.canonical.display()
                )));
            };
            next.entries[index] =
                entry_from_receipt(&root, &rel, (*dev, *ino, *len, *mtime, *sha256));
            if let Some(parent_dir) = &child.parent_dir {
                if child.canonical.parent() != Some(parent_dir.canonical.as_path()) {
                    return Err(ContinuityError::ReceiptRefused(format!(
                        "admitted child parent {} does not match child parent",
                        parent_dir.canonical.display()
                    )));
                }
                let Some((p_root, p_rel)) = self.locate(&parent_dir.canonical) else {
                    return Err(ContinuityError::ReceiptRefused(format!(
                        "admitted child parent {} is outside the captured roots",
                        parent_dir.canonical.display()
                    )));
                };
                if p_root != parent_dir.root || p_rel != parent_dir.rel_path {
                    return Err(ContinuityError::ReceiptRefused(format!(
                        "admitted child parent {} does not match its root/relative path",
                        parent_dir.canonical.display()
                    )));
                }
                let Some(p_index) = self.entry_index(&p_root, &p_rel) else {
                    return Err(ContinuityError::ReceiptRefused(format!(
                        "admitted child parent {} has no captured entry",
                        parent_dir.canonical.display()
                    )));
                };
                if !parent_dir.matches_before(&self.entries[p_index]) {
                    return Err(ContinuityError::ReceiptRefused(format!(
                        "admitted child parent {} pre-edit facts do not match the captured world",
                        parent_dir.canonical.display()
                    )));
                }
                next.entries[p_index].len = parent_dir.after_len;
                next.entries[p_index].mtime = Some(parent_dir.after_mtime);
            }
        }

        self.apply_directory_deltas(receipt, &mut next)?;
        next.entries
            .sort_by(|a, b| a.root.cmp(&b.root).then(a.rel_path.cmp(&b.rel_path)));
        if next.entries.len() > next.caps.max_entries {
            return Err(ContinuityError::ReceiptRefused(
                "receipt would exceed the captured local entry cap".into(),
            ));
        }
        let mut hashed_bytes = 0u64;
        for entry in &next.entries {
            if entry.kind == LocalKind::Regular && entry.sha256.is_some() {
                hashed_bytes = hashed_bytes.checked_add(entry.len).ok_or_else(|| {
                    ContinuityError::ReceiptRefused(
                        "receipt hashed-byte arithmetic overflowed".into(),
                    )
                })?;
                if hashed_bytes > next.caps.max_hashed_bytes {
                    return Err(ContinuityError::ReceiptRefused(
                        "receipt would exceed the captured hashed-byte cap".into(),
                    ));
                }
            }
        }
        next.world_digest = world_digest(&next.roots, &next.root_identities, next.caps, &next.entries);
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
        // Apply deepest directories first so a child-directory metadata update
        // is based on its captured pre-write facts before its parent delta
        // propagates the same own-delta fact.
        let mut deltas: Vec<&DirectoryDelta> = receipt.directories.iter().collect();
        deltas.sort_by_key(|delta| std::cmp::Reverse(delta.before.path.components().count()));
        for delta in deltas {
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
            let writes: Vec<_> = receipt
                .writes
                .iter()
                .filter(|write| {
                    write
                        .entry_path
                        .parent()
                        .is_some_and(|parent| parent == delta.before.path)
                })
                .collect();
            if writes.is_empty() {
                return Err(ContinuityError::ReceiptRefused(format!(
                    "directory delta {} has no publication",
                    delta.before.path.display()
                )));
            }
            let before = self.captured_children(&delta.before.path)?;
            let main_name = receipt
                .main_entry
                .as_ref()
                .filter(|path| path.parent() == Some(delta.before.path.as_path()))
                .and_then(|path| path.file_name().map(|name| name.to_os_string()));
            let mut world_before = before;
            let mut receipt_before = delta.before_entries.clone();
            let mut receipt_after = delta.after_entries.clone();
            if let Some(name) = &main_name {
                world_before.retain(|entry| &entry.name != name);
                receipt_before.retain(|entry| &entry.name != name);
                receipt_after.retain(|entry| &entry.name != name);
            }
            if let Some(child) = &receipt.child_edit {
                if child.canonical.parent() == Some(delta.before.path.as_path()) {
                    let Some(child_name) = child.canonical.file_name() else {
                        return Err(ContinuityError::ReceiptRefused(format!(
                            "admitted child {} has no final name",
                            child.canonical.display()
                        )));
                    };
                    let Some(existing) = world_before
                        .iter_mut()
                        .find(|entry| entry.name == child_name)
                    else {
                        return Err(ContinuityError::ReceiptRefused(format!(
                            "admitted child {} missing from captured directory",
                            child.canonical.display()
                        )));
                    };
                    if !existing.matches_known(&child.before) {
                        return Err(ContinuityError::ReceiptRefused(format!(
                            "admitted child {} directory entry does not match captured world",
                            child.canonical.display()
                        )));
                    }
                    let KnownFileState::Regular {
                        dev,
                        ino,
                        nlink: 1,
                        len,
                        mtime,
                        ..
                    } = &child.after
                    else {
                        return Err(ContinuityError::ReceiptRefused(format!(
                            "admitted child {} post-edit state is not regular",
                            child.canonical.display()
                        )));
                    };
                    *existing = DirectoryEntryFacts {
                        name: child_name.to_os_string(),
                        kind: LocalKind::Regular,
                        symlink: None,
                        dev: *dev,
                        ino: *ino,
                        nlink: 1,
                        len: *len,
                        mtime: *mtime,
                    };
                }
                if let Some(parent_dir) = &child.parent_dir {
                    if parent_dir.canonical.parent() == Some(delta.before.path.as_path()) {
                        let Some(dir_name) = parent_dir.canonical.file_name() else {
                            return Err(ContinuityError::ReceiptRefused(format!(
                                "admitted child parent {} has no final name",
                                parent_dir.canonical.display()
                            )));
                        };
                        let Some(existing) =
                            world_before.iter_mut().find(|entry| entry.name == dir_name)
                        else {
                            return Err(ContinuityError::ReceiptRefused(format!(
                                "admitted child parent {} missing from captured directory",
                                parent_dir.canonical.display()
                            )));
                        };
                        if existing.kind != LocalKind::Directory
                            || existing.symlink.is_some()
                            || existing.dev != parent_dir.dev
                            || existing.ino != parent_dir.ino
                            || existing.nlink != parent_dir.nlink
                            || existing.len != parent_dir.before_len
                            || existing.mtime != parent_dir.before_mtime
                        {
                            return Err(ContinuityError::ReceiptRefused(format!(
                                "admitted child parent {} directory entry does not match captured world",
                                parent_dir.canonical.display()
                            )));
                        }
                        existing.len = parent_dir.after_len;
                        existing.mtime = parent_dir.after_mtime;
                    }
                }
            }
            if world_before != receipt_before {
                return Err(ContinuityError::ReceiptRefused(format!(
                    "captured directory entries for {} do not match the world",
                    delta.before.path.display()
                )));
            }
            let mut expected_after = world_before.clone();
            for write in writes {
                let Some(name) = write.entry_path.file_name() else {
                    return Err(ContinuityError::ReceiptRefused(format!(
                        "publication {} has no final name",
                        write.entry_path.display()
                    )));
                };
                let known_after = match &write.after {
                    KnownFileState::Regular {
                        dev,
                        ino,
                        nlink,
                        len,
                        mtime,
                        ..
                    } => DirectoryEntryFacts {
                        name: name.to_os_string(),
                        kind: LocalKind::Regular,
                        symlink: None,
                        dev: *dev,
                        ino: *ino,
                        nlink: *nlink,
                        len: *len,
                        mtime: *mtime,
                    },
                    _ => {
                        return Err(ContinuityError::ReceiptRefused(format!(
                            "post-write directory entry {} is not regular",
                            write.entry_path.display()
                        )));
                    }
                };
                match write.strategy {
                    WriteStrategy::NewRename => {
                        if expected_after.iter().any(|entry| entry.name == name) {
                            return Err(ContinuityError::ReceiptRefused(format!(
                                "new publication entry {} already exists",
                                write.entry_path.display()
                            )));
                        }
                        expected_after.push(known_after);
                    }
                    WriteStrategy::WriteThrough => {
                        let Some(existing) =
                            expected_after.iter_mut().find(|entry| entry.name == name)
                        else {
                            return Err(ContinuityError::ReceiptRefused(format!(
                                "write-through entry {} is missing",
                                write.entry_path.display()
                            )));
                        };
                        if !existing.matches_known(&write.before) {
                            return Err(ContinuityError::ReceiptRefused(format!(
                                "write-through directory entry {} changed before publication",
                                write.entry_path.display()
                            )));
                        }
                        *existing = known_after;
                    }
                }
            }
            // Metadata of a directory entry can change because our own write
            // created/replaced a file beneath it.  Accept only that exact
            // child-directory metadata change, and only when a receipt write
            // actually lies beneath it.
            for entry in &mut expected_after {
                if entry.kind != LocalKind::Directory {
                    continue;
                }
                let child_path = delta.before.path.join(&entry.name);
                if !receipt
                    .writes
                    .iter()
                    .any(|write| write.entry_path.starts_with(&child_path))
                {
                    continue;
                }
                let Some(actual) = receipt_after
                    .iter()
                    .find(|candidate| candidate.name == entry.name)
                else {
                    return Err(ContinuityError::ReceiptRefused(format!(
                        "published child directory {} disappeared",
                        child_path.display()
                    )));
                };
                if actual.kind != LocalKind::Directory {
                    return Err(ContinuityError::ReceiptRefused(format!(
                        "published child directory {} changed type",
                        child_path.display()
                    )));
                }
                if let Some((root, rel)) = self.locate(&child_path) {
                    if let Some(index) = self.entry_index(&root, &rel) {
                        if next.entries[index].inode != Some((actual.dev, actual.ino)) {
                            return Err(ContinuityError::ReceiptRefused(format!(
                                "published child directory {} changed identity",
                                child_path.display()
                            )));
                        }
                        next.entries[index].len = actual.len;
                        next.entries[index].mtime = Some(actual.mtime);
                    }
                }
                *entry = actual.clone();
            }
            expected_after.sort_by(|a, b| a.name.cmp(&b.name));
            if expected_after != receipt_after {
                return Err(ContinuityError::ReceiptRefused(format!(
                    "directory entry delta for {} contains an unexpected change",
                    delta.before.path.display()
                )));
            }
            if let Some((root, rel)) = self.locate(&delta.before.path) {
                if let Some(index) = self.entry_index(&root, &rel) {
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
            }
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

    /// Reconstruct the captured direct children of one directory from the
    /// world.  This is a lexical association only; it never reads disk.
    fn captured_children(
        &self,
        parent: &Path,
    ) -> Result<Vec<DirectoryEntryFacts>, ContinuityError> {
        let mut children = Vec::new();
        let mut matched = false;
        if self.roots.iter().any(|root| root == parent) {
            matched = true;
            for entry in &self.entries {
                if entry.root == parent && entry.rel_path.components().count() == 1 {
                    children.push(DirectoryEntryFacts::from_local(entry).ok_or_else(|| {
                        ContinuityError::ReceiptRefused(format!(
                            "captured directory entry {} lacks required facts",
                            entry.rel_path.display()
                        ))
                    })?);
                }
            }
        } else if let Some((root, rel)) = self.locate(parent) {
            matched = true;
            for entry in &self.entries {
                if entry.root == root && entry.rel_path.parent() == Some(rel.as_path()) {
                    children.push(DirectoryEntryFacts::from_local(entry).ok_or_else(|| {
                        ContinuityError::ReceiptRefused(format!(
                            "captured directory entry {} lacks required facts",
                            entry.rel_path.display()
                        ))
                    })?);
                }
            }
        }
        if !matched {
            return Err(ContinuityError::ReceiptRefused(format!(
                "directory {} is outside the captured roots",
                parent.display()
            )));
        }
        children.sort_by(|a, b| a.name.cmp(&b.name));
        Ok(children)
    }

    /// Deterministic lexical association against the captured roots.  The
    /// receipt must not consult changing filesystem state to choose which
    /// captured entry it means.  Ambiguous/escaping paths yield `None`.
    fn locate(&self, path: &Path) -> Option<(PathBuf, PathBuf)> {
        let mut found = None;
        for root in &self.roots {
            let Ok(relative) = path.strip_prefix(root) else {
                continue;
            };
            let mut rel = PathBuf::new();
            let mut escaped = false;
            for component in relative.components() {
                match component {
                    std::path::Component::Normal(name) => rel.push(name),
                    std::path::Component::CurDir => {}
                    std::path::Component::ParentDir => {
                        if !rel.pop() {
                            escaped = true;
                            break;
                        }
                    }
                    std::path::Component::RootDir | std::path::Component::Prefix(_) => {
                        escaped = true;
                        break;
                    }
                }
            }
            if escaped || rel.as_os_str().is_empty() {
                continue;
            }
            if found.is_some() {
                // Overlapping roots must never make a receipt ambiguous.
                return None;
            }
            found = Some((root.clone(), rel));
        }
        found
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

fn world_digest(roots: &[PathBuf], root_identities: &[(PathBuf, (u64, u64))], caps: LocalBaselineCaps, entries: &[LocalEntry]) -> [u8; 32] {
    let mut bytes = Vec::new();
    bytes.extend_from_slice(b"lrs-publication-world-v1\0");
    bytes.extend_from_slice(&(roots.len() as u64).to_le_bytes());
    for root in roots {
        push_path(&mut bytes, root);
    }
    for (path, (dev, ino)) in root_identities {
        push_path(&mut bytes, path);
        bytes.extend_from_slice(&dev.to_le_bytes());
        bytes.extend_from_slice(&ino.to_le_bytes());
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
