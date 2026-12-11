//! Opt-in typed observation ledger for a future edited-reuse profile.
//!
//! This module is **P0 producers only**.  It records what the live session
//! actually observed through [`FileLayer`](super::io::FileLayer): lookup
//! identity and true absence, source raw bytes/receipts, whole/range/digest
//! read result and content hashes, metadata identity, `\openin` stream
//! targets, event-time read phases and owned-output versions.  It is not an
//! admission API, does not validate a readset, and must never be treated as
//! permission to reuse an edited branch.
//!
//! The existing diagnostic [`Journal`](super::io::Journal) remains bounded
//! diagnostics only.  This ledger is a separate typed owner with its own
//! bounds and a sticky "edit admission unavailable" marker.  An overflow
//! never fails an ordinary compile; it only makes future edit reuse
//! unavailable.
//!
//! Ordinary CLI compiles and sessions that never opt in do not construct a
//! meaningful ledger: `ObservationPolicy::Disabled` makes every producer a
//! no-op, so there is no extra hashing, tree walking or receipt maintenance.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use pdflatex_rs_kpse::{Format, KpseSourceProvenance};
use sha2::{Digest, Sha256};

use super::io::{LookupVia, ReadMode, Target};

/// Bound on typed observations.  Reaching it is a sticky edit-unavailable
/// condition, never a compile error.
pub(crate) const MAX_OBSERVATIONS: usize = 65_536;
/// Bound on bytes hashed by this ledger.  Checked before hashing so an
/// ordinary compile cannot be slowed by an unbounded observer.
pub(crate) const MAX_OBSERVATION_HASHED_BYTES: u64 = 256 * 1024 * 1024;
/// Bound on entries in the captured local document-root baseline.
pub(crate) const MAX_LOCAL_BASELINE_ENTRIES: usize = 10_000;
/// Bound on bytes hashed while capturing the local baseline.
pub(crate) const MAX_LOCAL_BASELINE_HASHED_BYTES: u64 = 256 * 1024 * 1024;

/// Routes that this P0 producer does **not** cover.  Any newly discovered
/// direct read must be added here (or mapped through `FileLayer`) before a
/// future admission profile may claim complete coverage.  This is honest
/// unknown coverage, not a proof of completeness.
pub(crate) const OBSERVATION_COVERAGE_HOLES: &[&str] = &[
    "Host::read_file native helper; live session reads use the FileLayer *_io seams",
    "format image-table restore (pdf/image.rs::from_table) for formats with runtime image rows",
    "Host::read_binary/write_binary format read-back; refused in session attempts",
    "shell-escape command execution; no live session command execution primitive exists",
    "serialized checkpoint/capsule import; not part of the private session profile",
    "TeX distribution files never looked up or read; only resolver config/DB and observed files are bound",
    "native-only hyphenation helper Host::read_file call sites",
    "raw-output write-level bytes; open/close versions are recorded, the per-write journal remains diagnostic",
    "resolver compile-time default search paths/code version; only the actual loaded files, environment and policy are fingerprinted",
];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum ObservationPolicy {
    #[default]
    Disabled,
    Enabled,
    /// Opt-in producer-typed scalar metadata slice.  Size/date primitives
    /// record only the value they actually returned; every other producer is
    /// shared with `Enabled`. Edited reuse validates this profile through
    /// admission, runtime observations and fresh commit replay.
    FieldSensitive,
}

impl ObservationPolicy {
    /// Observation and ordinary snapshot continuation use this gate.  The
    /// field-sensitive profile must satisfy it explicitly.
    pub(crate) fn is_enabled(self) -> bool {
        !matches!(self, ObservationPolicy::Disabled)
    }

    /// Only this profile switches the two pdfutil scalar seams from generic
    /// full `Stat` receipts to typed `MetaProbe` receipts.
    pub(crate) fn records_scalar_metadata(self) -> bool {
        matches!(self, ObservationPolicy::FieldSensitive)
    }

    pub(crate) fn is_field_sensitive(self) -> bool {
        matches!(self, ObservationPolicy::FieldSensitive)
    }
}

/// Why future edit admission is unavailable.  The first reason is sticky for
/// the lifetime of the ledger.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum ObservationUnavailable {
    Disabled,
    LedgerOverflow,
    HashedBytesOverflow,
    LocalBaselineOverflow,
    LocalBaselineIo(String),
}

/// Stable identity of one resolved target, captured at event time.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct TargetIdentity {
    pub(crate) id: PathBuf,
    pub(crate) entry_path: PathBuf,
    pub(crate) symlink: Option<PathBuf>,
    pub(crate) inode: Option<(u64, u64)>,
    pub(crate) nlink: Option<u64>,
}

impl TargetIdentity {
    pub(crate) fn capture(target: &Target) -> TargetIdentity {
        use std::os::unix::fs::MetadataExt;
        let meta = std::fs::metadata(&target.path).ok();
        let (inode, nlink) = match meta {
            Some(meta) if meta.is_file() => (Some((meta.dev(), meta.ino())), Some(meta.nlink())),
            _ => (target.inode, None),
        };
        TargetIdentity {
            id: target.id.clone(),
            entry_path: target.entry_path.clone(),
            symlink: target.symlink.clone(),
            inode,
            nlink,
        }
    }

    /// Synthetic identity for an attempt-owned overlay, whose bytes exist
    /// only in memory at this event.  The target's durable inode (if any) is
    /// retained as metadata, but the phase marks it as an overlay view.
    pub(crate) fn overlay(target: &Target) -> TargetIdentity {
        TargetIdentity {
            id: target.id.clone(),
            entry_path: target.entry_path.clone(),
            symlink: target.symlink.clone(),
            inode: target.inode,
            nlink: None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SourceOrigin {
    Disk,
    SourceOverlay,
    OutputOverlay,
}

/// Event-time ownership of a read/stat.  Equal bytes at a different phase
/// are different observations and must not be deduplicated.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ReadPhase {
    /// External durable input, including a pass-2 aux/out read before this
    /// attempt's own `\openout` for the same name.
    ExternalInputBaseline,
    /// Served from the attempt's read-only source overlay.
    SourceOverlay,
    /// Served from this attempt's own output overlay after `\openout`.
    OwnedOutput { generation: u64 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum OutputRole {
    Log,
    Output,
    Pdf,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum OutputEvent {
    Opened,
    Closed,
    Published,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MetaProbeKind {
    Size {
        len: u64,
    },
    /// `None` is the actual observable fallback: the primitive found a
    /// positive target but no usable mtime, so it used its captured epoch.
    ModDate {
        mtime: Option<i64>,
    },
    /// The resolved target was supplied but its metadata read failed, so the
    /// primitive returned its original failure/fallback.  This is an explicit
    /// observed failure shape, not a TeX result; edited reuse stays closed.
    Unavailable,
}

impl MetaProbeKind {
    pub(crate) fn same_kind(&self, other: &MetaProbeKind) -> bool {
        matches!(
            (self, other),
            (MetaProbeKind::Size { .. }, MetaProbeKind::Size { .. })
                | (MetaProbeKind::ModDate { .. }, MetaProbeKind::ModDate { .. })
                | (MetaProbeKind::Unavailable, MetaProbeKind::Unavailable)
        )
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Observation {
    Lookup {
        seq: u64,
        request: Vec<u8>,
        format: Format,
        origin: Option<LookupVia>,
        target: Option<TargetIdentity>,
        absence: bool,
    },
    SourceOpen {
        seq: u64,
        file_index: usize,
        target: TargetIdentity,
        origin: SourceOrigin,
        raw_len: u64,
        raw_sha256: [u8; 32],
        xord_sha256: [u8; 32],
        translated_lines_sha256: [u8; 32],
        line_count: usize,
    },
    Read {
        seq: u64,
        target: TargetIdentity,
        mode: ReadMode,
        result_sha256: [u8; 32],
        whole_sha256: [u8; 32],
        phase: ReadPhase,
    },
    Stat {
        seq: u64,
        target: TargetIdentity,
        len: u64,
        mtime: Option<i64>,
        inode: Option<(u64, u64)>,
        nlink: Option<u64>,
        phase: ReadPhase,
    },
    /// Producer-typed scalar metadata from the size/date seams only.  The
    /// recorded value is the actual primitive result: `Size` binds the length
    /// returned, `ModDate` binds the mtime (or `None` when the primitive fell
    /// back to its captured epoch).  Lookup/target/absence stay separate
    /// exact observations.
    MetaProbe {
        seq: u64,
        target: TargetIdentity,
        probe: MetaProbeKind,
        phase: ReadPhase,
    },
    OpenInput {
        seq: u64,
        stream: u8,
        target: TargetIdentity,
        bytes_sha256: [u8; 32],
        lines: usize,
        phase: ReadPhase,
    },
    OutputWrite {
        seq: u64,
        stream: u8,
        target: TargetIdentity,
        generation: u64,
        position: usize,
        written_sha256: [u8; 32],
        written_len: usize,
        total_len: usize,
    },
    OutputVersion {
        seq: u64,
        role: OutputRole,
        event: OutputEvent,
        stream: Option<u8>,
        target: TargetIdentity,
        generation: u64,
        bytes_sha256: Option<[u8; 32]>,
        len: usize,
        created: bool,
        preexisting_symlink: bool,
    },
    LedgerOverflow {
        seq: u64,
    },
}

/// The resolver baseline captured once at session construction.  It binds the
/// actual `texmf.cnf`/`ls-R`/`aliases` bytes parsed at launch, the captured
/// environment digest, cwd, program name and extension/casefold policy.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ResolverBaselineIdentity {
    pub(crate) progname: String,
    pub(crate) engine: String,
    pub(crate) cwd: Option<PathBuf>,
    pub(crate) try_std_extension_first: bool,
    pub(crate) casefold: bool,
    pub(crate) env_sha256: [u8; 32],
    pub(crate) config_files: Vec<ResolverConfigFile>,
    pub(crate) databases: Vec<ResolverDatabase>,
    pub(crate) digest: [u8; 32],
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ResolverConfigFile {
    pub(crate) path: PathBuf,
    pub(crate) sha256: [u8; 32],
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ResolverDatabase {
    pub(crate) root: PathBuf,
    pub(crate) loaded: bool,
    pub(crate) ls_r_sha256: Option<[u8; 32]>,
    pub(crate) aliases_sha256: Option<[u8; 32]>,
}

impl ResolverBaselineIdentity {
    /// Capture from the actual bytes retained by a tracked resolver.  Returns
    /// `None` if a loaded configuration file has no retained bytes, which is
    /// an explicit unsupported provenance rather than a silent path-only
    /// claim.
    pub(crate) fn capture(
        provenance: &KpseSourceProvenance,
        env: &HashMap<String, String>,
    ) -> Option<ResolverBaselineIdentity> {
        let mut config_files = Vec::new();
        for file in &provenance.config_files {
            let bytes = file.bytes.as_ref()?;
            config_files.push(ResolverConfigFile {
                path: file.path.clone(),
                sha256: crate::checkpoint::sha256(bytes),
            });
        }
        let mut databases: Vec<ResolverDatabase> = Vec::new();
        for db in &provenance.databases {
            if db.loaded && (!db.tracked || db.ls_r.is_none()) {
                // A loaded database without its actual parsed bytes is an
                // unsupported provenance, not a path-only claim.
                return None;
            }
            databases.push(ResolverDatabase {
                root: db.root.clone(),
                loaded: db.loaded,
                ls_r_sha256: db
                    .ls_r
                    .as_ref()
                    .map(|bytes| crate::checkpoint::sha256(bytes)),
                aliases_sha256: db
                    .aliases
                    .as_ref()
                    .map(|bytes| crate::checkpoint::sha256(bytes)),
            });
        }
        // Configuration and database order is the resolver's actual search
        // precedence and is part of the baseline, not a sortable set.

        let env_sha256 = env_sha256(env);

        let mut digest = Vec::new();
        digest.extend_from_slice(provenance.progname.as_bytes());
        digest.push(0);
        digest.extend_from_slice(provenance.engine.as_bytes());
        digest.push(0);
        if let Some(cwd) = &provenance.cwd {
            use std::os::unix::ffi::OsStrExt;
            digest.extend_from_slice(cwd.as_os_str().as_bytes());
        }
        digest.push(0);
        digest.push(u8::from(provenance.try_std_extension_first));
        digest.push(u8::from(provenance.casefold));
        digest.extend_from_slice(&env_sha256);
        for file in &config_files {
            use std::os::unix::ffi::OsStrExt;
            digest.extend_from_slice(file.path.as_os_str().as_bytes());
            digest.push(0);
            digest.extend_from_slice(&file.sha256);
        }
        for db in &databases {
            use std::os::unix::ffi::OsStrExt;
            digest.extend_from_slice(db.root.as_os_str().as_bytes());
            digest.push(0);
            digest.push(u8::from(db.loaded));
            digest.extend_from_slice(&db.ls_r_sha256.unwrap_or([0; 32]));
            digest.push(u8::from(db.aliases_sha256.is_some()));
            digest.extend_from_slice(&db.aliases_sha256.unwrap_or([0; 32]));
        }
        let digest = crate::checkpoint::sha256(&digest);

        Some(ResolverBaselineIdentity {
            progname: provenance.progname.clone(),
            engine: provenance.engine.clone(),
            cwd: provenance.cwd.clone(),
            try_std_extension_first: provenance.try_std_extension_first,
            casefold: provenance.casefold,
            env_sha256,
            config_files,
            databases,
            digest,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct LocalBaselineCaps {
    pub(crate) max_entries: usize,
    pub(crate) max_hashed_bytes: u64,
}

impl Default for LocalBaselineCaps {
    fn default() -> LocalBaselineCaps {
        LocalBaselineCaps {
            max_entries: MAX_LOCAL_BASELINE_ENTRIES,
            max_hashed_bytes: MAX_LOCAL_BASELINE_HASHED_BYTES,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum LocalBaselineOverflow {
    Entries,
    HashedBytes,
    Io(String),
    UnsupportedEntry(PathBuf),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LocalKind {
    Directory,
    Regular,
    Symlink,
    Other,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct LocalEntry {
    /// Absolute captured root this entry belongs to.  Two disjoint roots can
    /// contain the same relative spelling; the root keeps them distinct.
    pub(crate) root: PathBuf,
    pub(crate) rel_path: PathBuf,
    pub(crate) kind: LocalKind,
    pub(crate) symlink: Option<PathBuf>,
    pub(crate) len: u64,
    pub(crate) mtime: Option<i64>,
    pub(crate) inode: Option<(u64, u64)>,
    pub(crate) nlink: Option<u64>,
    pub(crate) sha256: Option<[u8; 32]>,
}

/// Bounded snapshot of the local document/output roots.  It exists so a
/// future local read can be checked against the exact entry observed at
/// capture.  Directory symlinks are recorded and never followed; hardlinked
/// names are recorded per directory entry rather than silently skipped.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct LocalBaselineFingerprint {
    pub(crate) roots: Vec<PathBuf>,
    pub(crate) root_identities: Vec<(PathBuf, (u64, u64))>,
    pub(crate) caps: LocalBaselineCaps,
    pub(crate) entries: Vec<LocalEntry>,
    pub(crate) overflow: Option<LocalBaselineOverflow>,
    pub(crate) hashed_bytes: u64,
}

impl LocalBaselineFingerprint {
    pub(crate) fn capture(roots: &[PathBuf], caps: LocalBaselineCaps) -> LocalBaselineFingerprint {
        let mut canonical_roots: Vec<PathBuf> = roots
            .iter()
            .map(|root| std::fs::canonicalize(root).unwrap_or_else(|_| root.clone()))
            .collect();
        canonical_roots.sort();
        canonical_roots.dedup();
        let mut kept: Vec<PathBuf> = Vec::new();
        for root in canonical_roots {
            if !kept.iter().any(|parent| root.starts_with(parent)) {
                kept.push(root);
            }
        }

        let mut entries: Vec<LocalEntry> = Vec::new();
        let mut queue: std::collections::VecDeque<(PathBuf, PathBuf, PathBuf)> = kept
            .iter()
            .map(|root| (root.clone(), root.clone(), PathBuf::new()))
            .collect();
        let mut hashed_bytes = 0u64;
        let mut overflow = None;
        let mut root_identities = Vec::with_capacity(kept.len());
        for root in &kept {
            use std::os::unix::fs::MetadataExt;
            match std::fs::symlink_metadata(root) {
                Ok(meta) if meta.is_dir() && !meta.file_type().is_symlink() => {
                    root_identities.push((root.clone(), (meta.dev(), meta.ino())));
                }
                _ => {
                    overflow = Some(LocalBaselineOverflow::Io(format!(
                        "local root identity unavailable: {}",
                        root.display()
                    )));
                    queue.clear();
                    break;
                }
            }
        }

        'walk: while let Some((root, dir, rel)) = queue.pop_front() {
            let read_dir = match std::fs::read_dir(&dir) {
                Ok(read_dir) => read_dir,
                Err(error) => {
                    overflow = Some(LocalBaselineOverflow::Io(format!(
                        "{}: {error}",
                        dir.display()
                    )));
                    break;
                }
            };
            let mut children: Vec<_> = read_dir.filter_map(Result::ok).collect();
            children.sort_by_key(|entry| entry.file_name());
            for child in children {
                if entries.len() >= caps.max_entries {
                    overflow = Some(LocalBaselineOverflow::Entries);
                    break 'walk;
                }
                let path = child.path();
                let child_rel = if rel.as_os_str().is_empty() {
                    PathBuf::from(child.file_name())
                } else {
                    rel.join(child.file_name())
                };
                let meta = match std::fs::symlink_metadata(&path) {
                    Ok(meta) => meta,
                    Err(error) => {
                        overflow = Some(LocalBaselineOverflow::Io(format!(
                            "{}: {error}",
                            path.display()
                        )));
                        break 'walk;
                    }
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
                let symlink = if file_type.is_symlink() {
                    std::fs::read_link(&path).ok()
                } else {
                    None
                };
                if kind == LocalKind::Other {
                    // Devices, FIFOs and sockets are outside the supported
                    // local-file profile; edit reuse is unavailable, but the
                    // ordinary compile is untouched.
                    overflow = Some(LocalBaselineOverflow::UnsupportedEntry(child_rel));
                    break 'walk;
                }
                let mut sha256 = None;
                if kind == LocalKind::Regular {
                    let size = meta.len();
                    if hashed_bytes.saturating_add(size) > caps.max_hashed_bytes {
                        overflow = Some(LocalBaselineOverflow::HashedBytes);
                        break 'walk;
                    }
                    match std::fs::read(&path) {
                        Ok(bytes) => {
                            hashed_bytes = hashed_bytes.saturating_add(bytes.len() as u64);
                            sha256 = Some(crate::checkpoint::sha256(&bytes));
                        }
                        Err(error) => {
                            overflow = Some(LocalBaselineOverflow::Io(format!(
                                "{}: {error}",
                                path.display()
                            )));
                            break 'walk;
                        }
                    }
                }
                use std::os::unix::fs::MetadataExt;
                entries.push(LocalEntry {
                    root: root.clone(),
                    rel_path: child_rel.clone(),
                    kind,
                    symlink,
                    len: meta.len(),
                    mtime: meta
                        .modified()
                        .ok()
                        .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
                        .map(|duration| duration.as_secs() as i64),
                    inode: Some((meta.dev(), meta.ino())),
                    nlink: Some(meta.nlink()),
                    sha256,
                });
                if kind == LocalKind::Directory {
                    queue.push_back((root.clone(), path, child_rel));
                }
            }
        }

        entries.sort_by(|a, b| a.root.cmp(&b.root).then(a.rel_path.cmp(&b.rel_path)));
        LocalBaselineFingerprint {
            roots: kept,
            root_identities,
            caps,
            entries,
            overflow,
            hashed_bytes,
        }
    }

    pub(crate) fn edit_available(&self) -> bool {
        self.overflow.is_none()
    }

    pub(crate) fn covers_path(&self, path: &Path) -> bool {
        let path = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
        self.roots.iter().any(|root| path.starts_with(root))
    }

    pub(crate) fn entry_for_path(&self, path: &Path) -> Option<&LocalEntry> {
        let path = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
        for root in &self.roots {
            let Ok(rel) = path.strip_prefix(root) else {
                continue;
            };
            if rel.as_os_str().is_empty() {
                continue;
            }
            if let Some(entry) = self
                .entries
                .iter()
                .find(|entry| entry.root == *root && entry.rel_path == rel)
            {
                return Some(entry);
            }
        }
        None
    }

    /// Compare one current local path with the captured entry.  A symlink is
    /// only accepted as an entry; a future read through it is not treated as
    /// exact regular-file content.
    pub(crate) fn entry_matches(&self, path: &Path) -> bool {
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
}

/// Maximum number of immutable shared prefix chunks retained before
/// [`ObservationLedger::freeze_shared`] flattens them into a single slice.
const MAX_SHARED_OBSERVATION_CHUNKS: usize = 8;

/// Immutable captured prefix shared across snapshots and instantiated branches.
/// Ordinary runs and unfrozen attempts keep [`SharedPrefix::Empty`] with zero
/// heap allocation.
#[derive(Clone, Debug, Default)]
enum SharedPrefix {
    #[default]
    Empty,
    Single(Arc<[Observation]>),
    Chunks(Arc<[Arc<[Observation]>]>),
}

/// Borrowed view over an [`ObservationLedger`]'s logical entry sequence
/// (immutable shared prefix followed by branch-private tail).
#[derive(Clone, Copy, Debug)]
pub(crate) struct LedgerEntries<'a> {
    prefix: &'a SharedPrefix,
    shared_len: usize,
    tail: &'a [Observation],
}

impl<'a> LedgerEntries<'a> {
    pub(crate) fn len(&self) -> usize {
        self.shared_len + self.tail.len()
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub(crate) fn iter(&self) -> LedgerEntriesIter<'a> {
        match self.prefix {
            SharedPrefix::Empty => LedgerEntriesIter {
                chunks: &[],
                current: self.tail.iter(),
                tail: None,
                remaining: self.tail.len(),
            },
            SharedPrefix::Single(chunk) => LedgerEntriesIter {
                chunks: &[],
                current: chunk.iter(),
                tail: Some(self.tail.iter()),
                remaining: self.shared_len + self.tail.len(),
            },
            SharedPrefix::Chunks(chunks) => {
                if let Some((first, rest)) = chunks.split_first() {
                    LedgerEntriesIter {
                        chunks: rest,
                        current: first.iter(),
                        tail: Some(self.tail.iter()),
                        remaining: self.shared_len + self.tail.len(),
                    }
                } else {
                    LedgerEntriesIter {
                        chunks: &[],
                        current: self.tail.iter(),
                        tail: None,
                        remaining: self.tail.len(),
                    }
                }
            }
        }
    }

    #[cfg(test)]
    pub(crate) fn to_vec(&self) -> Vec<Observation> {
        let mut out = Vec::with_capacity(self.len());
        out.extend(self.iter().cloned());
        out
    }

    #[cfg(test)]
    pub(crate) fn contains(&self, value: &Observation) -> bool {
        self.iter().any(|item| item == value)
    }
}

pub(crate) struct LedgerEntriesIter<'a> {
    chunks: &'a [Arc<[Observation]>],
    current: std::slice::Iter<'a, Observation>,
    tail: Option<std::slice::Iter<'a, Observation>>,
    remaining: usize,
}

impl<'a> Iterator for LedgerEntriesIter<'a> {
    type Item = &'a Observation;

    fn next(&mut self) -> Option<Self::Item> {
        loop {
            if let Some(item) = self.current.next() {
                self.remaining -= 1;
                return Some(item);
            }
            if let Some((first, rest)) = self.chunks.split_first() {
                self.chunks = rest;
                self.current = first.iter();
                continue;
            }
            if let Some(tail) = self.tail.take() {
                self.current = tail;
                continue;
            }
            return None;
        }
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        (self.remaining, Some(self.remaining))
    }
}

impl ExactSizeIterator for LedgerEntriesIter<'_> {}

impl<'a> IntoIterator for LedgerEntries<'a> {
    type Item = &'a Observation;
    type IntoIter = LedgerEntriesIter<'a>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

impl<'a> IntoIterator for &LedgerEntries<'a> {
    type Item = &'a Observation;
    type IntoIter = LedgerEntriesIter<'a>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

/// Typed observation owner cloned with the attempt/snapshot.
#[derive(Clone, Debug)]
pub(crate) struct ObservationLedger {
    policy: ObservationPolicy,
    shared_prefix: SharedPrefix,
    shared_len: usize,
    tail: Vec<Observation>,
    next_seq: u64,
    overflowed: bool,
    unavailable: Option<ObservationUnavailable>,
    hashed_bytes: u64,
    resolver_baseline: Option<Arc<ResolverBaselineIdentity>>,
    local_baseline: Option<Arc<LocalBaselineFingerprint>>,
}

impl Default for ObservationLedger {
    fn default() -> ObservationLedger {
        ObservationLedger {
            policy: ObservationPolicy::Disabled,
            shared_prefix: SharedPrefix::Empty,
            shared_len: 0,
            tail: Vec::new(),
            next_seq: 0,
            overflowed: false,
            unavailable: Some(ObservationUnavailable::Disabled),
            hashed_bytes: 0,
            resolver_baseline: None,
            local_baseline: None,
        }
    }
}

impl ObservationLedger {
    pub(crate) fn new(policy: ObservationPolicy) -> ObservationLedger {
        ObservationLedger {
            policy,
            unavailable: if policy.is_enabled() {
                None
            } else {
                Some(ObservationUnavailable::Disabled)
            },
            ..ObservationLedger::default()
        }
    }

    pub(crate) fn enabled(&self) -> bool {
        self.policy.is_enabled()
    }

    pub(crate) fn policy(&self) -> ObservationPolicy {
        self.policy
    }

    pub(crate) fn len(&self) -> usize {
        self.shared_len + self.tail.len()
    }

    pub(crate) fn entries(&self) -> LedgerEntries<'_> {
        LedgerEntries {
            prefix: &self.shared_prefix,
            shared_len: self.shared_len,
            tail: &self.tail,
        }
    }

    pub(crate) fn overflowed(&self) -> bool {
        self.overflowed
    }

    pub(crate) fn unavailable(&self) -> Option<&ObservationUnavailable> {
        self.unavailable.as_ref()
    }

    pub(crate) fn hashed_bytes(&self) -> u64 {
        self.hashed_bytes
    }

    pub(crate) fn resolver_baseline(&self) -> Option<&ResolverBaselineIdentity> {
        self.resolver_baseline.as_deref()
    }

    pub(crate) fn resolver_baseline_arc(&self) -> Option<Arc<ResolverBaselineIdentity>> {
        self.resolver_baseline.clone()
    }

    pub(crate) fn local_baseline(&self) -> Option<&LocalBaselineFingerprint> {
        self.local_baseline.as_deref()
    }

    pub(crate) fn local_baseline_arc(&self) -> Option<Arc<LocalBaselineFingerprint>> {
        self.local_baseline.clone()
    }

    /// Freeze owned `tail` entries into immutable shared prefix storage so a
    /// snapshot and every instantiated branch share captured observations in
    /// O(1), while continuation writes append into an empty private `tail`
    /// without copying the shared prefix.
    pub(crate) fn freeze_shared(&mut self) {
        if self.tail.is_empty() {
            return;
        }
        let tail = std::mem::take(&mut self.tail);
        let added = tail.len();
        match std::mem::take(&mut self.shared_prefix) {
            SharedPrefix::Empty => {
                self.shared_prefix = SharedPrefix::Single(Arc::from(tail));
                self.shared_len = added;
            }
            SharedPrefix::Single(first) => {
                let second: Arc<[Observation]> = Arc::from(tail);
                self.shared_prefix = SharedPrefix::Chunks(Arc::from([first, second]));
                self.shared_len += added;
            }
            SharedPrefix::Chunks(chunks) => {
                if chunks.len() >= MAX_SHARED_OBSERVATION_CHUNKS {
                    let mut flat = Vec::with_capacity(self.shared_len + added);
                    for chunk in chunks.iter() {
                        flat.extend(chunk.iter().cloned());
                    }
                    flat.extend(tail);
                    self.shared_len = flat.len();
                    self.shared_prefix = SharedPrefix::Single(Arc::from(flat));
                } else {
                    let mut next = Vec::with_capacity(chunks.len() + 1);
                    next.extend(chunks.iter().cloned());
                    next.push(Arc::from(tail));
                    self.shared_prefix = SharedPrefix::Chunks(Arc::from(next));
                    self.shared_len += added;
                }
            }
        }
    }

    #[cfg(test)]
    pub(crate) fn unshare_for_test(&mut self) {
        if self.shared_len == 0 {
            return;
        }
        let mut flat = Vec::with_capacity(self.len());
        flat.extend(self.entries().iter().cloned());
        self.shared_prefix = SharedPrefix::Empty;
        self.shared_len = 0;
        self.tail = flat;
    }

    #[cfg(test)]
    pub(crate) fn shared_prefix_len_for_test(&self) -> usize {
        self.shared_len
    }

    #[cfg(test)]
    pub(crate) fn tail_len_for_test(&self) -> usize {
        self.tail.len()
    }

    #[cfg(test)]
    pub(crate) fn shares_prefix_with_for_test(&self, other: &ObservationLedger) -> bool {
        match (&self.shared_prefix, &other.shared_prefix) {
            (SharedPrefix::Single(a), SharedPrefix::Single(b)) => Arc::ptr_eq(a, b),
            (SharedPrefix::Chunks(a), SharedPrefix::Chunks(b)) => Arc::ptr_eq(a, b),
            _ => false,
        }
    }

    /// Future edit admission requires an opt-in, non-overflowed ledger.  The
    /// field-sensitive profile is admitted only together with its full
    /// validator set; unknown/mixed receipts still fail closed there.
    pub(crate) fn edit_admission_available(&self) -> bool {
        self.enabled() && self.unavailable.is_none() && !self.overflowed
    }

    pub(crate) fn mark_unavailable(&mut self, reason: ObservationUnavailable) {
        if self.unavailable.is_none() {
            self.unavailable = Some(reason);
        }
    }

    fn mark_overflow(&mut self, reason: ObservationUnavailable) {
        let first = self.overflowed;
        self.overflowed = true;
        if self.unavailable.is_none() {
            self.unavailable = Some(reason);
        }
        if !first {
            let seq = self.next_seq;
            self.next_seq = self.next_seq.saturating_add(1);
            self.tail.push(Observation::LedgerOverflow { seq });
        }
    }

    pub(crate) fn bind_resolver_baseline(
        &mut self,
        baseline: impl Into<Arc<ResolverBaselineIdentity>>,
    ) {
        if self.enabled() {
            self.resolver_baseline = Some(baseline.into());
        }
    }

    pub(crate) fn capture_local_baseline(&mut self, roots: &[PathBuf]) {
        if !self.enabled() || self.local_baseline.is_some() {
            return;
        }
        let baseline = LocalBaselineFingerprint::capture(roots, LocalBaselineCaps::default());
        if let Some(overflow) = baseline.overflow.clone() {
            self.mark_unavailable(match overflow {
                LocalBaselineOverflow::Io(reason) => {
                    ObservationUnavailable::LocalBaselineIo(reason)
                }
                _ => ObservationUnavailable::LocalBaselineOverflow,
            });
        }
        self.local_baseline = Some(Arc::new(baseline));
    }

    /// Reserve hash budget before any bytes are hashed.  Returns false when
    /// the policy is disabled, the ledger already overflowed, or the budget
    /// would be exceeded.  Exceeding the budget is sticky but not fatal.
    pub(crate) fn reserve_hash(&mut self, len: usize) -> bool {
        if !self.enabled() || self.overflowed {
            return false;
        }
        let next = self.hashed_bytes.saturating_add(len as u64);
        if next > MAX_OBSERVATION_HASHED_BYTES {
            self.mark_overflow(ObservationUnavailable::HashedBytesOverflow);
            return false;
        }
        self.hashed_bytes = next;
        true
    }

    /// Append one observation.  The producer supplies the typed fields; the
    /// ledger stamps the event sequence.  Entry overflow drops later events
    /// and leaves a sticky marker instead of failing the compile.
    pub(crate) fn record(&mut self, event: impl FnOnce(u64) -> Observation) {
        if !self.enabled() || self.overflowed {
            return;
        }
        if self.len() >= MAX_OBSERVATIONS {
            self.mark_overflow(ObservationUnavailable::LedgerOverflow);
            return;
        }
        let seq = self.next_seq;
        self.next_seq = self.next_seq.saturating_add(1);
        self.tail.push(event(seq));
    }
}

/// Canonical digest of the captured launch environment map.
pub(crate) fn env_sha256(env: &HashMap<String, String>) -> [u8; 32] {
    let mut env_pairs: Vec<(&String, &String)> = env.iter().collect();
    env_pairs.sort_by(|a, b| a.0.cmp(b.0));
    let mut env_bytes = Vec::new();
    for (key, value) in env_pairs {
        env_bytes.extend_from_slice(key.as_bytes());
        env_bytes.push(0);
        env_bytes.extend_from_slice(value.as_bytes());
        env_bytes.push(0);
    }
    crate::checkpoint::sha256(&env_bytes)
}

/// Canonical digest of translated physical line banks.  Length-prefixed so a
/// line boundary cannot collide with byte content.
pub(crate) fn translated_lines_sha256(lines: &[Vec<u8>]) -> [u8; 32] {
    let mut bytes = Vec::new();
    for line in lines {
        bytes.extend_from_slice(&(line.len() as u64).to_le_bytes());
        bytes.extend_from_slice(line);
    }
    crate::checkpoint::sha256(&bytes)
}

/// Line count and [`translated_lines_sha256`]-compatible digest for one raw
/// source file with the identity translate table, without materialising the
/// per-line bank or the aggregate framing buffer.
///
/// This is the identity specialisation of
/// `host::split_lines(raw, true, &identity)` followed by
/// [`translated_lines_sha256`]: split on raw `LF`, `CRLF`, or standalone `CR`,
/// trim trailing ASCII spaces from every finished line, keep a final partial
/// line, treat an empty file as one blank line, and frame each line as a
/// little-endian `u64` byte length followed by its bytes.  It is only valid for
/// the identity table and is deliberately not a general `xord` splitter.
pub(crate) fn identity_lines_count_and_sha256(raw: &[u8]) -> (usize, [u8; 32]) {
    let mut hasher = Sha256::new();
    let mut count = 0usize;
    let mut start = 0usize;
    let mut i = 0usize;
    while i < raw.len() {
        let b = raw[i];
        if b == b'\n' || b == b'\r' {
            let mut end = i;
            while end > start && raw[end - 1] == b' ' {
                end -= 1;
            }
            count += 1;
            hasher.update(((end - start) as u64).to_le_bytes());
            hasher.update(&raw[start..end]);
            i += 1;
            if b == b'\r' && i < raw.len() && raw[i] == b'\n' {
                i += 1;
            }
            start = i;
        } else {
            i += 1;
        }
    }
    if start < raw.len() {
        let mut end = raw.len();
        while end > start && raw[end - 1] == b' ' {
            end -= 1;
        }
        count += 1;
        hasher.update(((end - start) as u64).to_le_bytes());
        hasher.update(&raw[start..end]);
    } else if count == 0 {
        count = 1;
        hasher.update(0u64.to_le_bytes());
    }
    (count, hasher.finalize().into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coverage_holes_are_explicit() {
        assert!(!OBSERVATION_COVERAGE_HOLES.is_empty());
        assert!(
            OBSERVATION_COVERAGE_HOLES
                .iter()
                .any(|hole| hole.contains("Host::read_file"))
        );
        assert!(
            OBSERVATION_COVERAGE_HOLES
                .iter()
                .any(|hole| hole.contains("distribution"))
        );
    }

    #[test]
    fn disabled_ledger_ignores_events_and_hashes() {
        let mut ledger = ObservationLedger::new(ObservationPolicy::Disabled);
        assert!(!ledger.reserve_hash(10));
        ledger.record(|seq| Observation::LedgerOverflow { seq });
        assert!(ledger.entries().is_empty());
        assert_eq!(ledger.hashed_bytes(), 0);
        assert!(!ledger.edit_admission_available());
        assert_eq!(
            ledger.unavailable(),
            Some(&ObservationUnavailable::Disabled)
        );
    }

    #[test]
    fn enabled_ledger_stamps_sequence_and_sticks_overflow() {
        let dir = std::env::temp_dir().join(format!(
            "lrs-observation-ledger-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let mut ledger = ObservationLedger::new(ObservationPolicy::Enabled);
        assert!(ledger.reserve_hash(0));
        ledger.record(|seq| Observation::Lookup {
            seq,
            request: b"x".to_vec(),
            format: Format::Tex,
            origin: None,
            target: None,
            absence: true,
        });
        assert_eq!(ledger.entries().len(), 1);
        ledger.mark_unavailable(ObservationUnavailable::LedgerOverflow);
        assert!(!ledger.edit_admission_available());
        assert_eq!(ledger.entries().len(), 1);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn local_baseline_is_bounded_and_records_not_followed_symlinks() {
        let root = std::env::temp_dir().join(format!(
            "lrs-observation-local-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let outside = std::env::temp_dir().join(format!(
            "lrs-observation-outside-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&outside).unwrap();
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(outside.join("hidden.tex"), b"hidden").unwrap();
        std::fs::write(root.join("a.tex"), b"alpha").unwrap();
        std::fs::write(root.join("b.tex"), b"alpha").unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink(&outside, root.join("linked-dir")).unwrap();
        let baseline = LocalBaselineFingerprint::capture(
            std::slice::from_ref(&root),
            LocalBaselineCaps {
                max_entries: 10,
                max_hashed_bytes: 100,
            },
        );
        assert!(baseline.edit_available());
        let readme: Vec<_> = baseline
            .entries
            .iter()
            .filter(|entry| entry.kind == LocalKind::Regular)
            .collect();
        assert_eq!(readme.len(), 2);
        assert_eq!(readme[0].sha256, readme[1].sha256);
        assert_ne!(readme[0].inode, readme[1].inode);
        let link = baseline
            .entries
            .iter()
            .find(|entry| entry.rel_path == Path::new("linked-dir"))
            .expect("symlink entry");
        assert_eq!(link.kind, LocalKind::Symlink);
        assert_eq!(link.symlink.as_deref(), Some(outside.as_path()));
        assert!(
            !baseline
                .entries
                .iter()
                .any(|entry| entry.rel_path.to_string_lossy().contains("hidden.tex"))
        );
        std::fs::remove_dir_all(&outside).unwrap();

        let entries_capped = LocalBaselineFingerprint::capture(
            std::slice::from_ref(&root),
            LocalBaselineCaps {
                max_entries: 1,
                max_hashed_bytes: 100,
            },
        );
        assert_eq!(
            entries_capped.overflow,
            Some(LocalBaselineOverflow::Entries)
        );
        assert!(!entries_capped.edit_available());

        let bytes_capped = LocalBaselineFingerprint::capture(
            std::slice::from_ref(&root),
            LocalBaselineCaps {
                max_entries: 10,
                max_hashed_bytes: 1,
            },
        );
        assert_eq!(
            bytes_capped.overflow,
            Some(LocalBaselineOverflow::HashedBytes)
        );
        assert!(!bytes_capped.edit_available());
        std::fs::remove_dir_all(root).unwrap();
    }

    fn dummy_lookup(seq: u64, tag: u8) -> Observation {
        Observation::Lookup {
            seq,
            request: vec![tag],
            format: Format::Tex,
            origin: None,
            target: None,
            absence: true,
        }
    }

    #[test]
    fn shared_prefix_isolates_sibling_writes_and_preserves_multigen_order() {
        let mut base = ObservationLedger::new(ObservationPolicy::FieldSensitive);
        for tag in 0u8..5 {
            base.record(|seq| dummy_lookup(seq, tag));
        }
        assert_eq!(base.shared_prefix_len_for_test(), 0);
        assert_eq!(base.tail_len_for_test(), 5);

        base.freeze_shared();
        assert_eq!(base.shared_prefix_len_for_test(), 5);
        assert_eq!(base.tail_len_for_test(), 0);

        let mut branch_a = base.clone();
        let mut branch_b = base.clone();
        assert!(branch_a.shares_prefix_with_for_test(&base));
        assert!(branch_b.shares_prefix_with_for_test(&base));

        // First continuation writes append only into each branch's private tail;
        // shared prefix pointer identity and sibling state stay untouched.
        branch_a.record(|seq| dummy_lookup(seq, 100));
        branch_b.record(|seq| dummy_lookup(seq, 200));
        branch_b.record(|seq| dummy_lookup(seq, 201));

        assert!(branch_a.shares_prefix_with_for_test(&base));
        assert!(branch_b.shares_prefix_with_for_test(&base));
        assert_eq!(base.entries().len(), 5);
        assert_eq!(branch_a.entries().len(), 6);
        assert_eq!(branch_a.tail_len_for_test(), 1);
        assert_eq!(branch_b.entries().len(), 7);
        assert_eq!(branch_b.tail_len_for_test(), 2);

        let seqs_a: Vec<(u64, u8)> = branch_a
            .entries()
            .iter()
            .map(|e| match e {
                Observation::Lookup { seq, request, .. } => (*seq, request[0]),
                _ => unreachable!(),
            })
            .collect();
        assert_eq!(seqs_a, vec![(0, 0), (1, 1), (2, 2), (3, 3), (4, 4), (5, 100)]);

        // Exercise multi-generation freezing past MAX_SHARED_OBSERVATION_CHUNKS
        // so both Chunks and flattening back to Single preserve exact order.
        let mut chain = branch_b;
        let mut expected_next_seq = 7u64;
        for generation in 0..(MAX_SHARED_OBSERVATION_CHUNKS + 4) {
            chain.freeze_shared();
            assert_eq!(chain.tail_len_for_test(), 0);
            let tag = 10u8 + generation as u8;
            chain.record(|seq| dummy_lookup(seq, tag));
            expected_next_seq += 1;
        }
        assert_eq!(chain.entries().len(), expected_next_seq as usize);
        for (idx, event) in chain.entries().iter().enumerate() {
            match event {
                Observation::Lookup { seq, .. } => assert_eq!(*seq, idx as u64),
                other => panic!("unexpected observation at {idx}: {other:?}"),
            }
        }
    }

    #[test]
    fn shared_prefix_preserves_exact_overflow_boundary_and_marker() {
        let mut base = ObservationLedger::new(ObservationPolicy::Enabled);
        for i in 0..(MAX_OBSERVATIONS - 1) {
            base.record(|seq| dummy_lookup(seq, (i & 0xff) as u8));
        }
        assert!(!base.overflowed());
        assert_eq!(base.entries().len(), MAX_OBSERVATIONS - 1);

        base.freeze_shared();
        let mut branch = base.clone();
        assert!(branch.shares_prefix_with_for_test(&base));

        // Slot MAX_OBSERVATIONS - 1 fits cleanly in private tail.
        branch.record(|seq| dummy_lookup(seq, 77));
        assert!(!branch.overflowed());
        assert!(branch.edit_admission_available());
        assert_eq!(branch.entries().len(), MAX_OBSERVATIONS);
        assert_eq!(branch.tail_len_for_test(), 1);

        // Next record crosses MAX_OBSERVATIONS, records one LedgerOverflow marker
        // with exact next_seq, and drops subsequent records without affecting base.
        branch.record(|seq| dummy_lookup(seq, 88));
        branch.record(|seq| dummy_lookup(seq, 99));
        assert!(branch.overflowed());
        assert!(!branch.edit_admission_available());
        assert_eq!(branch.unavailable(), Some(&ObservationUnavailable::LedgerOverflow));
        assert_eq!(branch.entries().len(), MAX_OBSERVATIONS + 1);
        assert_eq!(
            branch.entries().iter().last(),
            Some(&Observation::LedgerOverflow {
                seq: MAX_OBSERVATIONS as u64,
            })
        );

        // Snapshot base remains clean and unaffected.
        assert!(!base.overflowed());
        assert!(base.edit_admission_available());
        assert_eq!(base.entries().len(), MAX_OBSERVATIONS - 1);
    }
}
