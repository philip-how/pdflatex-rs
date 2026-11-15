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

use lrs_kpse::{Format, Kpse, SearchOrigin};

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

#[derive(Default)]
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

pub(crate) struct FileEntry {
    pub(crate) target: Target,
    pub(crate) base: BaseState,
    pub(crate) origin: EntryOrigin,
    pub(crate) bytes: Vec<u8>,
    pub(crate) dirty: bool,
    /// Logical mtime used for files this attempt created.
    pub(crate) mtime: i64,
}

#[derive(Clone, Debug)]
pub(crate) struct OutputHandle {
    pub(crate) stream: u8,
    pub(crate) target: PathBuf,
    pub(crate) position: usize,
}

#[derive(Clone, Debug)]
pub(crate) struct PublishedFile {
    pub(crate) path: PathBuf,
    pub(crate) bytes: usize,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Committed {
    pub(crate) log: Option<PublishedFile>,
    pub(crate) outputs: Vec<PublishedFile>,
    pub(crate) pdf: Option<PublishedFile>,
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
    /// Nothing was published.  A preflight condition was known before the
    /// first durable side effect.
    Preflight {
        role: PublishRole,
        path: PathBuf,
        reason: String,
    },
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
}

/// One attempt-local file view.
pub(crate) struct FileLayer {
    pub(crate) cwd: PathBuf,
    pub(crate) output_root: PathBuf,
    resolver: Arc<Kpse>,
    overlay: BTreeMap<PathBuf, FileEntry>,
    journal: Journal,
    /// Logical mtime for files created/truncated by this attempt.
    attempt_secs: i64,
    log: Option<PathBuf>,
    pdf: Option<PathBuf>,
    source_lines: HashMap<usize, (PathBuf, usize)>,
    input_streams: HashMap<u8, (Vec<Vec<u8>>, usize, PathBuf)>,
    handles: HashMap<u8, OutputHandle>,
}

impl FileLayer {
    pub(crate) fn new(
        cwd: PathBuf,
        output_root: PathBuf,
        resolver: Arc<Kpse>,
        attempt_secs: i64,
    ) -> FileLayer {
        FileLayer {
            cwd,
            output_root,
            resolver,
            overlay: BTreeMap::new(),
            journal: Journal::default(),
            attempt_secs,
            log: None,
            pdf: None,
            source_lines: HashMap::new(),
            input_streams: HashMap::new(),
            handles: HashMap::new(),
        }
    }

    pub(crate) fn journal(&self) -> &Journal {
        &self.journal
    }

    fn absolute(&self, path: &Path) -> PathBuf {
        if path.is_absolute() {
            path.to_path_buf()
        } else {
            self.cwd.join(path)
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
        Target {
            path: id.clone(),
            id,
            entry_path,
            symlink,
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
        let mtime = if base.kind == TargetKind::Absent {
            self.attempt_secs
        } else {
            base.mtime
        };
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
            },
        );
    }

    /// Attempt lookup.  Local overlay entries shadow the disk only where the
    /// native local-first rule would have selected that local path.
    pub(crate) fn find_file(&mut self, name: &str, format: Format) -> Option<(PathBuf, String)> {
        let local = self.absolute(Path::new(name));
        let display = crate::host::local_display(name);
        let local_target = self.resolve(&local);
        if self.overlay.contains_key(&local_target.id) {
            self.journal.record(JournalEvent::Lookup {
                format,
                name: name.as_bytes().to_vec(),
                outcome: LookupOutcome::Present {
                    path: local.clone(),
                    via: LookupVia::Overlay,
                },
            });
            return Some((PathBuf::from(name), display));
        }
        if crate::host::readable_input(&local) {
            self.journal.record(JournalEvent::Lookup {
                format,
                name: name.as_bytes().to_vec(),
                outcome: LookupOutcome::Present {
                    path: local.clone(),
                    via: LookupVia::Local,
                },
            });
            return Some((PathBuf::from(name), display));
        }
        match self.resolver.find_with_origin(name.as_bytes(), format) {
            Some((found, origin)) => {
                let target = self.resolve(&found);
                let via = if self.overlay.contains_key(&target.id) {
                    LookupVia::Overlay
                } else {
                    match origin {
                        SearchOrigin::Direct => LookupVia::Direct,
                        SearchOrigin::Database => LookupVia::Database,
                        SearchOrigin::Disk => LookupVia::Disk,
                    }
                };
                if via != LookupVia::Overlay && !crate::host::readable_input(&found) {
                    self.journal.record(JournalEvent::Lookup {
                        format,
                        name: name.as_bytes().to_vec(),
                        outcome: LookupOutcome::Absent,
                    });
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
                let display = crate::host::local_display(&found.to_string_lossy());
                Some((found, display))
            }
            None => {
                self.journal.record(JournalEvent::Lookup {
                    format,
                    name: name.as_bytes().to_vec(),
                    outcome: LookupOutcome::Absent,
                });
                None
            }
        }
    }

    pub(crate) fn find_file_bytes(
        &mut self,
        name: &[u8],
        format: Format,
    ) -> Option<(PathBuf, String)> {
        use std::os::unix::ffi::OsStrExt;
        let exact = self.absolute(Path::new(std::ffi::OsStr::from_bytes(name)));
        let exact_target = self.resolve(&exact);
        let exact_name = Path::new(std::ffi::OsStr::from_bytes(name)).to_path_buf();
        if self.overlay.contains_key(&exact_target.id) {
            self.journal.record(JournalEvent::Lookup {
                format,
                name: name.to_vec(),
                outcome: LookupOutcome::Present {
                    path: exact.clone(),
                    via: LookupVia::Overlay,
                },
            });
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
            if self.overlay.contains_key(&target.id) || crate::host::readable_input(&path) {
                let via = if self.overlay.contains_key(&target.id) {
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
                return Some((
                    variant_path.clone(),
                    crate::host::local_display(&variant_path.to_string_lossy()),
                ));
            }
        }
        if let Ok(text) = std::str::from_utf8(name) {
            return self.find_file(text, format);
        }
        self.journal.record(JournalEvent::Lookup {
            format,
            name: name.to_vec(),
            outcome: LookupOutcome::Absent,
        });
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
        let data = match self.overlay.get(&target.id) {
            Some(entry) => entry.bytes.clone(),
            None => std::fs::read(&target.path).unwrap_or_default(),
        };
        let lines = crate::host::split_lines(&data, true, xord);
        self.journal.record(JournalEvent::Read {
            target: target.id,
            mode: ReadMode::Source { lines: lines.len() },
            result_len: data.len(),
        });
        (data, lines)
    }

    pub(crate) fn read_file(&mut self, path: &Path, mode: ReadMode) -> Option<Vec<u8>> {
        let target = self.resolve(path);
        let result = match self.overlay.get(&target.id) {
            Some(entry) => Some(entry.bytes.clone()),
            None => std::fs::read(&target.path).ok(),
        };
        let result_len = result.as_ref().map_or(0, Vec::len);
        self.journal.record(JournalEvent::Read {
            target: target.id,
            mode,
            result_len,
        });
        result
    }

    pub(crate) fn read_range(
        &mut self,
        path: &Path,
        offset: usize,
        length: usize,
    ) -> Option<Vec<u8>> {
        let target = self.resolve(path);
        let data = match self.overlay.get(&target.id) {
            Some(entry) => entry.bytes.clone(),
            None => std::fs::read(&target.path).ok()?,
        };
        let start = offset.min(data.len());
        let end = start.saturating_add(length).min(data.len());
        let result = data[start..end].to_vec();
        self.journal.record(JournalEvent::Read {
            target: target.id,
            mode: ReadMode::Range {
                offset,
                requested: length,
                returned: result.len(),
            },
            result_len: result.len(),
        });
        Some(result)
    }

    pub(crate) fn file_metadata(&mut self, path: &Path) -> Option<(u64, Option<i64>)> {
        let target = self.resolve(path);
        let result = match self.overlay.get(&target.id) {
            Some(entry) => Some((entry.bytes.len() as u64, Some(entry.mtime))),
            None => crate::host::Host::file_metadata(&target.path),
        };
        self.journal.record(JournalEvent::Stat {
            target: target.id,
            len: result.map(|(len, _)| len),
            modified: result.and_then(|(_, modified)| modified),
        });
        result
    }

    /// Stat identity for PDF import reuse.  Overlay entries use their current
    /// logical bytes; other paths use the current filesystem object.  A stable
    /// attempt-local inode plus the current length/mtime makes later writes
    /// visible to a released-document reuse decision.
    pub(crate) fn stat_identity(&mut self, path: &Path) -> Option<(u64, i64, u64)> {
        let target = self.resolve(path);
        let (len, mtime) = match self.overlay.get(&target.id) {
            Some(entry) => (entry.bytes.len() as u64, entry.mtime),
            None => {
                let (len, modified) = crate::host::Host::file_metadata(&target.path)?;
                (len, modified.unwrap_or(self.attempt_secs))
            }
        };
        self.journal.record(JournalEvent::Stat {
            target: target.id.clone(),
            len: Some(len),
            modified: Some(mtime),
        });
        let digest = crate::checkpoint::sha256(&crate::observation_path_bytes(&target.id));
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
        prefetched_bytes: usize,
        lines: usize,
    ) {
        let target = self.resolve(path);
        self.source_lines
            .insert(file_index, (target.id.clone(), lines));
        self.journal.record(JournalEvent::SourceOpen {
            file_index,
            target: target.id,
            prefetched_bytes,
            lines,
        });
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

    fn preflight_output(&self, target: &Target, stream: u8) -> std::io::Result<()> {
        // Preserve native `File::create` errors for a directory while
        // refusing device/FIFO/socket targets as an explicit session profile.
        let meta = std::fs::metadata(&target.path);
        if let Ok(meta) = &meta {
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
        let parent = target
            .entry_path
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."));
        match std::fs::metadata(parent) {
            Ok(meta) if meta.is_dir() => {
                if !writable_path(parent) {
                    return Err(std::io::Error::new(
                        std::io::ErrorKind::PermissionDenied,
                        "output parent is not writable",
                    ));
                }
            }
            Ok(_) => {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::NotADirectory,
                    "output parent is not a directory",
                ));
            }
            Err(error) => return Err(error),
        }
        let _ = stream;
        Ok(())
    }

    pub(crate) fn open_output(&mut self, stream: u8, name: &str) -> std::io::Result<()> {
        let target = self.resolve(Path::new(name));
        self.preflight_output(&target, stream)?;
        let base = self.base_state(&target);
        let created = base.kind == TargetKind::Absent;
        self.journal.record(JournalEvent::OutputOpen {
            stream,
            target: target.id.clone(),
            created,
            preexisting_symlink: target.symlink.is_some(),
        });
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
            },
        );
        self.handles.insert(
            stream,
            OutputHandle {
                stream,
                target: id,
                position: 0,
            },
        );
        Ok(())
    }

    pub(crate) fn open_log(&mut self, name: &str) -> std::io::Result<()> {
        let target = self.resolve(Path::new(name));
        self.preflight_output(&target, u16::MAX as u8)?;
        let base = self.base_state(&target);
        self.journal.record(JournalEvent::LogOpen {
            target: target.id.clone(),
        });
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
            },
        );
        self.log = Some(id);
        Ok(())
    }

    pub(crate) fn write_log(&mut self, bytes: &[u8]) {
        if let Some(id) = &self.log {
            if let Some(entry) = self.overlay.get_mut(id) {
                entry.bytes.extend_from_slice(bytes);
                entry.dirty = true;
            }
        }
    }

    pub(crate) fn write_output(&mut self, stream: u8, bytes: &[u8]) {
        let Some(handle) = self.handles.get_mut(&stream) else {
            return;
        };
        let id = handle.target.clone();
        let position = handle.position;
        let Some(entry) = self.overlay.get_mut(&id) else {
            return;
        };
        if entry.bytes.len() < position {
            entry.bytes.resize(position, 0);
        }
        let end = position.saturating_add(bytes.len());
        if entry.bytes.len() < end {
            entry.bytes.resize(end, 0);
        }
        entry.bytes[position..end].copy_from_slice(bytes);
        entry.dirty = true;
        handle.position = end;
        self.journal.record(JournalEvent::OutputWrite {
            stream,
            position,
            len: bytes.len(),
            total: entry.bytes.len(),
        });
    }

    pub(crate) fn is_output_open(&self, stream: u8) -> bool {
        self.handles.contains_key(&stream)
    }

    pub(crate) fn close_output(&mut self, stream: u8) {
        if self.handles.remove(&stream).is_some() {
            self.journal.record(JournalEvent::OutputClose { stream });
        }
    }

    pub(crate) fn flush_outputs(&mut self) {}

    pub(crate) fn publish_pdf(&mut self, name: &str, bytes: &[u8]) -> std::io::Result<()> {
        let target = self.resolve(Path::new(name));
        self.preflight_output(&target, u16::MAX as u8)?;
        let id = target.id.clone();
        let base = match self.overlay.get(&id) {
            Some(entry) => entry.base,
            None => self.base_state(&target),
        };
        self.journal.record(JournalEvent::PdfWrite {
            target: id.clone(),
            len: bytes.len(),
        });
        self.overlay.insert(
            id.clone(),
            FileEntry {
                target,
                base,
                origin: EntryOrigin::Output,
                bytes: bytes.to_vec(),
                dirty: true,
                mtime: self.attempt_secs,
            },
        );
        self.pdf = Some(id);
        Ok(())
    }

    /// Verify every dirty target against the state observed at open.  This
    /// runs before the first publication side effect.
    fn preflight_commit(&self, roles: &[(PublishRole, PathBuf)]) -> Result<(), CommitError> {
        for (role, id) in roles {
            let entry = self.overlay.get(id).expect("dirty entry");
            let current = self.resolve(&entry.target.entry_path);
            if current.symlink != entry.target.symlink {
                return Err(CommitError::Preflight {
                    role: *role,
                    path: entry.target.entry_path.clone(),
                    reason: "directory entry changed (symlink retargeted) during the attempt"
                        .into(),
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
            let parent = entry
                .target
                .entry_path
                .parent()
                .filter(|parent| !parent.as_os_str().is_empty())
                .unwrap_or_else(|| Path::new("."));
            if !parent.is_dir() {
                return Err(CommitError::Preflight {
                    role: *role,
                    path: entry.target.entry_path.clone(),
                    reason: "output parent disappeared during the attempt".into(),
                });
            }
            if !writable_path(parent) {
                return Err(CommitError::Preflight {
                    role: *role,
                    path: entry.target.entry_path.clone(),
                    reason: "output parent is not writable".into(),
                });
            }
            if matches!(entry.base.kind, TargetKind::Regular { .. })
                && !writable_path(&entry.target.path)
            {
                return Err(CommitError::Preflight {
                    role: *role,
                    path: entry.target.entry_path.clone(),
                    reason: "output target is not writable".into(),
                });
            }
        }
        Ok(())
    }

    fn write_direct(target: &Target, bytes: &[u8]) -> std::io::Result<()> {
        std::fs::write(&target.path, bytes)
    }

    fn write_new(target: &Target, bytes: &[u8], serial: u64) -> std::io::Result<()> {
        static NEXT_TEMP: AtomicU64 = AtomicU64::new(0);
        let n = NEXT_TEMP.fetch_add(1, Ordering::Relaxed) ^ serial;
        let parent = target
            .entry_path
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."));
        let file_name = target
            .entry_path
            .file_name()
            .map(OsString::from)
            .unwrap_or_else(|| OsString::from("output"));
        let mut temp_name = OsString::from(".");
        temp_name.push(&file_name);
        temp_name.push(format!(".lrs-session-{}-{}.tmp", std::process::id(), n));
        let temp = parent.join(temp_name);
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

        let mut committed = Committed::default();
        let mut published = Vec::new();
        for (index, (role, id)) in roles.iter().enumerate() {
            let entry = self.overlay.get(id).expect("dirty entry");
            let path = entry.target.entry_path.clone();
            let bytes = &entry.bytes;
            let result = match entry.base.kind {
                TargetKind::Absent => Self::write_new(&entry.target, bytes, index as u64),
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
                    return Err(CommitError::Partial {
                        published,
                        role: *role,
                        path,
                        reason,
                        target_may_be_partial: entry.base.kind != TargetKind::Absent,
                    });
                }
            }
        }
        Ok(committed)
    }
}

/// Canonicalize an existing path, or canonicalize its parent and append the
/// final component for a missing path.  The result is a stable attempt-local
/// identity; it is not promised to survive external directory renames.
fn canonical_or_parent(path: &Path) -> PathBuf {
    if let Ok(canonical) = std::fs::canonicalize(path) {
        return canonical;
    }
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
