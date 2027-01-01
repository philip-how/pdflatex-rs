//! Crate-private persistent compile session.
//!
#![allow(dead_code)] // Private foundation; most surface is exercised by crate tests.
//! A [`Session`] binds one launch identity (working directory, captured
//! environment, resolver configuration and validated format bytes).  Each
//! [`CompileAttempt`] owns a fresh interpreter, host view and transaction.
//! Nothing here is a daemon API, a checkpoint profile or a public product
//! interface; the module exists to make repeated clean compilation and
//! transactional host I/O testable without changing the ordinary CLI.
//!
//! Deliberate first-slice limits:
//!
//! - the format is decoded and restored per attempt; only its bytes,
//!   identity and the resolver configuration are reused;
//! - a format carrying runtime image rows is refused because restoring it
//!   would reopen external files outside the attempt view;
//! - `TZ`/`localtime` is process-global.  A session records the process `TZ`,
//!   rejects a `TZ` override instead of silently ignoring it, and does not
//!   pretend to isolate a later external environment change;
//! - terminal input is closed (`StdinPolicy`), matching nonstop/batch
//!   compilation; interactive stdin is not faked.  As in the ordinary loader,
//!   the restored format's interaction/e-TeX launch state is authoritative
//!   after `load_format`; a non-batch format is outside the supported
//!   clean-compile profile and can still prompt (closed stdin sees EOF);
//! - device/FIFO/socket output targets are refused explicitly;
//! - publication is per-attempt and not crash-atomic across files.

mod cli_preview;
#[cfg(test)]
mod cli_preview_tests;
mod continuity;
#[cfg(test)]
mod continuity_tests;
mod edit;
#[cfg(test)]
mod edit_admission_tests;
mod io;
mod observation;
#[cfg(test)]
mod observation_tests;
#[cfg(test)]
mod page_threshold_tests;
mod preview;
mod preview_raster;
#[cfg(test)]
mod preview_raster_tests;
mod preview_raster_worker;
#[cfg(test)]
mod preview_raster_worker_tests;
#[cfg(test)]
mod preview_tests;
#[cfg(test)]
mod progressive_pause_tests;
mod retention;
#[cfg(test)]
mod retained_preview_tests;
#[cfg(test)]
mod retention_tests;
#[cfg(test)]
mod refresh_tests;
mod snapshot;
#[cfg(test)]
pub(crate) mod snapshot_tests;
#[cfg(test)]
mod tests;

#[allow(unused_imports)]
pub(crate) use cli_preview::run_preview_cli;
#[allow(unused_imports)]
pub(crate) use continuity::{
    AdmittedChildEdit, ContinuityAdmission, ContinuityCommitGuard, ContinuityCommitSeal,
    ContinuityError, ContinuityHandle, ContinuityPolicy, ContinuitySnapshot, ContinuityTicket,
    DeferredPublicationTicket, DocumentJobKey, ExpectedLocalWorld, KnownFileState,
    MainSourceIdentity, OwnWriteDelta, PublicationOwner, PublicationOwnerState,
    PublicationReceipt, PublishedFileReceipt, RequestedSource, SourceRequestToken, WriteStrategy,
};
#[allow(unused_imports)]
pub(crate) use edit::{
    EditAdmissionError, EditGuard, EditMismatch, EditSnapshotBaseline, EditUnavailableReason,
    EditedInput, MainPrefixIdentity, MainSourceBaseline, MainSourceOrigin, SessionEditAdmission,
    capture_edit_baseline, main_prefix_matches,
};
#[allow(unused_imports)]
pub(crate) use io::{
    CommitError, Committed, FileLayer, Journal, JournalEvent, LookupOutcome, LookupVia,
    PublishRole, PublishedFile, ReadMode,
};
#[allow(unused_imports)]
pub(crate) use observation::{
    LocalBaselineFingerprint, Observation, ObservationLedger, ObservationPolicy,
    ObservationUnavailable, OutputEvent, OutputRole, ReadPhase, ResolverBaselineIdentity,
    SourceOrigin, TargetIdentity,
};
#[allow(unused_imports)]
pub(crate) use preview::{
    CachedRetainedPagePreview, PausedPagePreview, PendingRetainedRefresh, PreviewExportError,
    RetainedPagePreview, RetainedPreviewError, RetainedPreviewRefresh,
    RetainedPreviewRefreshError, RetainedPreviewRefreshTimings, RetainedPreviewTimings,
    RetainedRefreshCancelled, RetainedRefreshContinueError, RetainedRefreshDisposition,
    RetainedRefreshFinishTimings, RetainedRefreshPlan, RetainedRefreshPlanError,
    RetainedRefreshStagePoint, check_completed_document_preview_semantics,
    preview_page_from_retention,
    preview_page_from_retention_allowing_exact_target, preview_page_from_retention_cached,
    preview_page_from_retention_cached_allowing_exact_target,
    preview_page_from_retention_with_refresh,
};
#[allow(unused_imports)]
pub(crate) use preview_raster::{
    DEFAULT_PDFTOPPM_PATH, PixelViewport, PopplerPreviewRasterizer, PreviewRasterError,
    PreviewRasterLimits, PreviewRasterRegion, PreviewRasterRequest, PreviewRasterResult,
};
#[allow(unused_imports)]
pub(crate) use preview_raster_worker::{
    CachedPreviewRasterBackend, PreviewRasterBackend, SUPPORTED_POPPLER_VERSION,
    WORKER_PROTO_VERSION, WarmPopplerPreviewRasterizer,
};

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use pdflatex_rs_kpse::Kpse;

use crate::Vm;
use crate::cmd::BATCH_MODE;
use crate::host::{Host, StartupError};
use crate::shellescape::ShellEscapePolicy;

/// Terminal bytes are not transactionally rollbackable.  Exact tests use
/// `Capture`; an interactive caller may forward them live.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TerminalPolicy {
    Forward,
    Capture,
    Closed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum StdinPolicy {
    /// No session stdin: a `\read` from the terminal sees EOF.
    Closed,
}

/// Session clock policy.  `Fixed` exists for deterministic tests; `Live`
/// starts a fresh attempt clock at attempt creation and never exposes process
/// uptime.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ClockProfile {
    Live,
    Fixed { secs: i64, micros: i64 },
}

#[derive(Clone, Debug)]
pub(crate) struct SessionProfile {
    pub(crate) interaction: u8,
    pub(crate) etex: bool,
    pub(crate) shell_escape: ShellEscapePolicy,
    pub(crate) progname: String,
    pub(crate) clock: ClockProfile,
    pub(crate) terminal: TerminalPolicy,
    pub(crate) stdin: StdinPolicy,
    pub(crate) translate_file: Option<String>,
    /// Opt-in typed external-observation tracking.  It must be chosen before
    /// the session reads resolver configuration or the attempt reads source
    /// or resources.  Disabled is the ordinary path and adds no hashing,
    /// tree walking or receipt maintenance.
    pub(crate) observation: ObservationPolicy,
    /// Opt-in publication continuity.  Disabled is the ordinary path; the
    /// owner is constructed outside the VM only when this is enabled.
    pub(crate) continuity: ContinuityPolicy,
}

impl Default for SessionProfile {
    fn default() -> SessionProfile {
        SessionProfile {
            interaction: BATCH_MODE,
            etex: true,
            shell_escape: ShellEscapePolicy::default(),
            progname: "pdflatex".to_string(),
            clock: ClockProfile::Live,
            terminal: TerminalPolicy::Capture,
            stdin: StdinPolicy::Closed,
            translate_file: None,
            observation: ObservationPolicy::Disabled,
            continuity: ContinuityPolicy::Disabled,
        }
    }
}

/// Immutable launch state captured once by [`Session::new`].
#[derive(Clone)]
pub(crate) struct SessionEnv {
    pub(crate) cwd: PathBuf,
    pub(crate) output_root: PathBuf,
    pub(crate) vars: HashMap<String, String>,
    pub(crate) progname: String,
    pub(crate) max_print_line: Option<usize>,
    pub(crate) source_date_epoch: Option<i64>,
    pub(crate) force_source_date_raw: Option<Vec<u8>>,
    pub(crate) log_openout: bool,
    /// Captured only for the handoff record; process-global `TZ` is not
    /// claimed to be per-session.
    pub(crate) tz: Option<String>,
}

impl SessionEnv {
    pub(crate) fn force_source_date(&self) -> bool {
        matches!(self.force_source_date_raw.as_deref(), Some(b"1"))
    }

    pub(crate) fn use_utc_file_dates(&self) -> bool {
        self.force_source_date() && self.source_date_epoch.is_some()
    }

    fn log_openout_from_env(vars: &HashMap<String, String>) -> bool {
        vars.get("PDFLATEX_RS_LOG_OPENOUT")
            .or_else(|| vars.get("LRS_LOG_OPENOUT"))
            .map(|value| !(value == "0" || value.eq_ignore_ascii_case("false")))
            .unwrap_or(true)
    }
}

#[derive(Debug)]
pub(crate) enum SessionError {
    Startup(StartupError),
    Resolver(String),
    Format(String),
    Io(String),
    Unsupported(String),
    Continuity(ContinuityError),
}

impl std::fmt::Display for SessionError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SessionError::Startup(error) => error.fmt(f),
            SessionError::Resolver(error) => write!(f, "session resolver: {error}"),
            SessionError::Format(error) => write!(f, "session format: {error}"),
            SessionError::Io(error) => write!(f, "session I/O: {error}"),
            SessionError::Unsupported(error) => write!(f, "unsupported session profile: {error}"),
            SessionError::Continuity(error) => write!(f, "session continuity: {error}"),
        }
    }
}

impl std::error::Error for SessionError {}

/// Framing-validated immutable format bytes.  The full bincode/printable
/// decode, restore and validation happen per attempt before side effects;
/// only the canonical file read and SHA-256 identity are paid once.
pub(crate) struct FormatBaseline {
    pub(crate) path: PathBuf,
    pub(crate) display: String,
    pub(crate) bytes: Arc<[u8]>,
    pub(crate) sha256: [u8; 32],
}

impl FormatBaseline {
    pub(crate) fn load(path: &Path) -> Result<FormatBaseline, SessionError> {
        let path = &std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
        let bytes = std::fs::read(path).map_err(|error| {
            SessionError::Format(format!("cannot read {}: {error}", path.display()))
        })?;
        validate_format_framing(&bytes, path)?;
        let sha256 = crate::checkpoint::sha256(&bytes);
        Ok(FormatBaseline {
            path: path.to_path_buf(),
            display: path.display().to_string(),
            bytes: Arc::from(bytes),
            sha256,
        })
    }
}

pub(crate) fn validate_format_framing(bytes: &[u8], path: &Path) -> Result<(), SessionError> {
    if bytes.len() < 12 || &bytes[..8] != crate::dump::FORMAT_MAGIC {
        return Err(SessionError::Format(format!(
            "{} is not a pdflatex-rs format",
            path.display()
        )));
    }
    let version = u32::from_le_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]);
    if version != crate::dump::FORMAT_VERSION {
        return Err(SessionError::Format(format!(
            "{} has format version {version}, expected {}",
            path.display(),
            crate::dump::FORMAT_VERSION
        )));
    }
    Ok(())
}

#[derive(Clone, Debug)]
pub(crate) enum SourceInput {
    /// A source path as TeX would name it, relative to the session cwd or
    /// absolute.  The path is not pre-read by the session.
    Disk { path: String },
    /// Unsaved source bytes installed as a read-only overlay at
    /// `logical_path`.  The disk file is never written by the session, even
    /// at commit.
    Memory {
        logical_path: String,
        bytes: Vec<u8>,
    },
}

#[derive(Clone, Debug)]
pub(crate) struct CompileRequest {
    pub(crate) source: SourceInput,
    pub(crate) job_name: Option<String>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct AttemptStatus {
    pub(crate) exit_failure: bool,
    pub(crate) pages: i32,
}

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct AttemptTimings {
    /// Format decode/restore/scrub and handler rebuild.
    pub(crate) setup: Duration,
    /// `Vm::run` wall time (document execution, shipout and PDF serialization).
    pub(crate) compile: Duration,
    /// Durable publication.
    pub(crate) publication: Duration,
}

#[derive(Debug)]
pub(crate) struct CommittedAttempt {
    pub(crate) status: AttemptStatus,
    pub(crate) files: Committed,
    pub(crate) timings: AttemptTimings,
    /// Verified publication head reached by an opt-in continuity commit.
    pub(crate) continuity_head: Option<u64>,
    /// Opaque exact-branch seal for a verified continuity edited commit.
    pub(crate) continuity_seal: Option<ContinuityCommitSeal>,
}

/// One process-local session identity and reusable baseline.
pub(crate) struct Session {
    /// Opaque process-local identity.  A snapshot binds this handle so it can
    /// only be restored into the exact `Session` that produced it.
    identity: Arc<()>,
    env: SessionEnv,
    profile: SessionProfile,
    resolver: Arc<Kpse>,
    resolver_baseline: Option<Arc<ResolverBaselineIdentity>>,
    format: FormatBaseline,
    startup: Duration,
    /// Serial publication-continuity coordinator beside the VM.  `None` on
    /// the ordinary/disabled path; never stored inside `Vm` or `FileLayer`.
    continuity: Option<ContinuityHandle>,
    /// Bounded, content-addressed cache for pure parsed/subsetted PDF font
    /// resources shared across attempts within this session.  Never bypasses
    /// kpathsea lookups, fresh file reads, observation recording, or admission.
    pdf_resources: Option<crate::pdf::font::PdfResourceCacheHandle>,
}

impl Session {
    pub(crate) fn new(
        format_path: &Path,
        cwd: &Path,
        profile: SessionProfile,
    ) -> Result<Session, SessionError> {
        Self::new_with_env_overrides(format_path, cwd, profile, Vec::new())
    }

    /// Create a session with fresh per-session font/map caches backed by a
    /// shared strictly byte-bounded job-local `PdfCompressionCacheHandle`
    /// (owned by one single-document `--watch` `PreviewRunner` across its own
    /// fresh rebuilds).
    pub(crate) fn new_with_compression_cache(
        format_path: &Path,
        cwd: &Path,
        profile: SessionProfile,
        pdf_compression: crate::pdf::font::PdfCompressionCacheHandle,
    ) -> Result<Session, SessionError> {
        let mut session = Self::new_with_env_overrides(format_path, cwd, profile, Vec::new())?;
        session.pdf_resources = Some(
            crate::pdf::font::PdfResourceCache::new_handle_with_compression(pdf_compression),
        );
        Ok(session)
    }

    /// Explicit captured-environment extension used by tests and future
    /// callers that already own the launch environment.  Overrides are applied
    /// to the process environment once, then never re-read by the session.
    pub(crate) fn new_with_env_overrides(
        format_path: &Path,
        cwd: &Path,
        profile: SessionProfile,
        overrides: Vec<(String, String)>,
    ) -> Result<Session, SessionError> {
        let startup = Instant::now();
        let cwd = std::fs::canonicalize(cwd)
            .map_err(|error| SessionError::Io(format!("cannot bind cwd: {error}")))?;
        if !cwd.is_dir() {
            return Err(SessionError::Io(format!(
                "session cwd is not a directory: {}",
                cwd.display()
            )));
        }
        if profile.interaction != BATCH_MODE {
            // Terminal input and interactive prompts are process-global.  The
            // first slice supports nonstop/batch-style compilations only.
            return Err(SessionError::Unsupported(
                "interactive interaction modes are not supported by the private session slice"
                    .into(),
            ));
        }
        if profile.continuity.is_enabled() && !profile.observation.is_enabled() {
            return Err(SessionError::Unsupported(
                "publication continuity requires observation policy enabled".into(),
            ));
        }
        // Capture OS bytes first: `vars()` panics on unrepresentable values,
        // including a SOURCE_DATE_EPOCH that needs typed startup validation.
        let raw_env: HashMap<_, _> = std::env::vars_os().collect();
        // Validate the effective (last-wins) override, not an earlier duplicate.
        let overrides_map: HashMap<_, _> = overrides.into_iter().collect();
        if let Some(value) = overrides_map.get("TZ") {
            let current = raw_env
                .get(std::ffi::OsStr::new("TZ"))
                .and_then(|v| v.to_str());
            if current != Some(value.as_str()) {
                return Err(SessionError::Unsupported(
                    "TZ is process-global; a session cannot override it (use a fresh process)"
                        .into(),
                ));
            }
        }
        let raw_source_epoch: Option<Vec<u8>> = match overrides_map.get("SOURCE_DATE_EPOCH") {
            Some(value) if value.is_empty() => None,
            Some(value) => Some(value.as_bytes().to_vec()),
            None => raw_env
                .get(std::ffi::OsStr::new("SOURCE_DATE_EPOCH"))
                .map(|value| {
                    use std::os::unix::ffi::OsStrExt;
                    value.as_bytes().to_vec()
                }),
        };
        let source_date_epoch = match raw_source_epoch {
            None => None,
            Some(raw) => match crate::host::parse_source_date_epoch(&raw) {
                Ok(epoch) => Some(epoch),
                Err(()) => {
                    return Err(SessionError::Startup(
                        StartupError::InvalidSourceDateEpoch {
                            value: crate::host::c_string_bytes(&raw).to_vec(),
                        },
                    ));
                }
            },
        };
        let force_source_date_raw = match overrides_map.get("FORCE_SOURCE_DATE") {
            Some(value) if value.is_empty() => None,
            Some(value) => Some(crate::host::c_string_bytes(value.as_bytes()).to_vec()),
            None => raw_env
                .get(std::ffi::OsStr::new("FORCE_SOURCE_DATE"))
                .map(|value| {
                    use std::os::unix::ffi::OsStrExt;
                    crate::host::c_string_bytes(value.as_bytes()).to_vec()
                }),
        };
        let mut vars = HashMap::new();
        for (key, value) in raw_env {
            let key = key.into_string().map_err(|_| {
                SessionError::Unsupported("environment variable name is not UTF-8".into())
            })?;
            // An explicit override (including removal) supersedes the OS
            // value; it must not be rejected because that old value is bytes.
            if overrides_map.contains_key(&key) {
                continue;
            }
            let value = value.into_string().map_err(|_| {
                SessionError::Unsupported(format!("environment variable {key} is not UTF-8"))
            })?;
            vars.insert(key, value);
        }
        for (key, value) in overrides_map {
            if !value.is_empty() {
                vars.insert(key, value);
            }
        }
        let selfdir = Self::selfdir(&vars);
        let env_pairs = vars.iter().map(|(key, value)| (key.clone(), value.clone()));
        let tracked = profile.observation.is_enabled();
        let resolver = if tracked {
            Kpse::with_env_at_tracked(&profile.progname, &selfdir, env_pairs, &cwd)
        } else {
            Kpse::with_env_at(&profile.progname, &selfdir, env_pairs, &cwd)
        }
        .map_err(|error| SessionError::Resolver(error.to_string()))?;
        // Capture the immutable resolver provenance from the actual bytes that
        // were parsed, before any attempt can read a source or resource.
        let resolver_baseline = if tracked {
            ResolverBaselineIdentity::capture(&resolver.source_provenance(), &vars).map(Arc::new)
        } else {
            None
        };
        let mut max_print_line = resolver
            .var_value("max_print_line")
            .and_then(|value| value.trim().parse::<usize>().ok())
            .filter(|&n| n > 0);
        if let Some(n) = vars
            .get("PDFLATEX_RS_MAX_PRINT_LINE")
            .or_else(|| vars.get("LRS_MAX_PRINT_LINE"))
            .and_then(|value| value.trim().parse::<usize>().ok())
            .filter(|&n| n > 0)
        {
            max_print_line = Some(n);
        }
        let log_openout = SessionEnv::log_openout_from_env(&vars);
        let tz = vars.get("TZ").cloned();
        let format = FormatBaseline::load(format_path)?;
        let continuity = profile
            .continuity
            .is_enabled()
            .then(|| std::rc::Rc::new(std::cell::RefCell::new(PublicationOwner::new())));
        Ok(Session {
            identity: Arc::new(()),
            env: SessionEnv {
                output_root: cwd.clone(),
                cwd,
                vars,
                progname: profile.progname.clone(),
                max_print_line,
                source_date_epoch,
                force_source_date_raw,
                log_openout,
                tz,
            },
            profile,
            resolver: Arc::new(resolver),
            resolver_baseline,
            format,
            startup: startup.elapsed(),
            continuity,
            pdf_resources: Some(crate::pdf::font::PdfResourceCache::new_handle()),
        })
    }

    fn selfdir(vars: &HashMap<String, String>) -> PathBuf {
        if let Some(bin) = vars
            .get("PDFLATEX_RS_TINYTEX_BIN")
            .or_else(|| vars.get("LRS_TINYTEX_BIN"))
            .filter(|s| !s.is_empty())
        {
            return PathBuf::from(bin);
        }
        if let Some(home) = vars.get("HOME").filter(|s| !s.is_empty()) {
            let candidate = PathBuf::from(home).join(".TinyTeX/bin/x86_64-linux");
            if candidate.is_dir() {
                return candidate;
            }
        }
        pdflatex_rs_kpse::default_selfdir().unwrap_or_else(|| PathBuf::from("."))
    }

    #[cfg(test)]
    pub(crate) fn disable_pdf_resource_cache_for_test(&mut self) {
        self.pdf_resources = None;
    }

    #[cfg(test)]
    pub(crate) fn pdf_resource_cache_hits_for_test(&self) -> (usize, usize, usize) {
        self.pdf_resources
            .as_ref()
            .and_then(|h| h.lock().ok().map(|c| c.hit_counts()))
            .unwrap_or((0, 0, 0))
    }

    #[cfg(test)]
    pub(crate) fn compression_cache_stats_for_test(&self) -> (usize, usize, usize, usize) {
        self.pdf_resources
            .as_ref()
            .and_then(|h| h.lock().ok().map(|c| c.compression_cache_stats()))
            .unwrap_or((0, 0, 0, 0))
    }

    pub(crate) fn format(&self) -> &FormatBaseline {
        &self.format
    }

    pub(crate) fn resolver(&self) -> &Arc<Kpse> {
        &self.resolver
    }

    pub(crate) fn env(&self) -> &SessionEnv {
        &self.env
    }

    /// Total session construction time: environment capture, resolver
    /// configuration/`ls-R` setup and the format file read.  Format decode is
    /// deliberately excluded; it happens per attempt.
    pub(crate) fn startup_elapsed(&self) -> Duration {
        self.startup
    }

    /// Explicit source-request event for **every** requested revision.  It is
    /// also the coordinator seam for checkpoint disk/memory edits that never
    /// call [`Session::start`].  Registration advances the checked request
    /// epoch first and mints the returned token with that new epoch; it does
    /// not admit, bind a world or touch the publication head.
    pub(crate) fn request_source_revision(
        &self,
        request: &CompileRequest,
    ) -> Result<SourceRequestToken, ContinuityError> {
        let handle = self.continuity.as_ref().ok_or(ContinuityError::Disabled)?;
        let key = self.request_source_key(request)?;
        let source = match &request.source {
            SourceInput::Disk { .. } => RequestedSource::disk(key.source_path.clone()),
            SourceInput::Memory { bytes, .. } => {
                RequestedSource::memory(key.source_path.clone(), bytes)
            }
        };
        handle.borrow_mut().register_request(key, source)
    }

    fn request_source_key(
        &self,
        request: &CompileRequest,
    ) -> Result<DocumentJobKey, ContinuityError> {
        let arg = match &request.source {
            SourceInput::Disk { path } => path,
            SourceInput::Memory { logical_path, .. } => logical_path,
        };
        if arg.is_empty() {
            return Err(ContinuityError::InvalidRequest("empty source name".into()));
        }
        if arg.starts_with('&') {
            return Err(ContinuityError::InvalidRequest(
                "a session source cannot select a second format with '&'".into(),
            ));
        }
        // Keep the caller's exact byte spelling absolute under cwd.  Do not
        // canonicalize or guess a default extension here; admission binds it
        // to the actual main SourceOpen receipt.
        let declared = Path::new(arg);
        let declared = if declared.is_absolute() {
            declared.to_path_buf()
        } else {
            self.env.cwd.join(declared)
        };
        let memory = matches!(request.source, SourceInput::Memory { .. });
        let job = request
            .job_name
            .clone()
            .filter(|job| !job.is_empty())
            .or_else(|| {
                Path::new(arg)
                    .file_stem()
                    .map(|stem| stem.to_string_lossy().into_owned())
            })
            .filter(|job| !job.is_empty())
            .unwrap_or_else(|| "texput".into());
        Ok(DocumentJobKey::new(
            self.env.cwd.clone(),
            self.env.output_root.clone(),
            declared,
            memory,
            job,
        ))
    }

    pub(crate) fn continuity_owner(&self) -> Option<&ContinuityHandle> {
        self.continuity.as_ref()
    }

    pub(crate) fn continuity_request_epoch(&self) -> Option<u64> {
        self.continuity
            .as_ref()
            .map(|owner| owner.borrow().request_epoch())
    }

    pub(crate) fn continuity_head(&self) -> Option<u64> {
        self.continuity.as_ref().map(|owner| owner.borrow().head())
    }

    pub(crate) fn continuity_generation(&self) -> Option<u64> {
        self.continuity
            .as_ref()
            .map(|owner| owner.borrow().generation())
    }

    pub(crate) fn start(&self, request: CompileRequest) -> Result<CompileAttempt, SessionError> {
        let prepared = Instant::now();
        self.resolver.clear_caches();
        let (secs, micros) = match self.profile.clock {
            ClockProfile::Live => Host::now_parts(),
            ClockProfile::Fixed { secs, micros } => (secs, micros),
        };
        let source_arg = match &request.source {
            SourceInput::Disk { path } => path.clone(),
            SourceInput::Memory { logical_path, .. } => logical_path.clone(),
        };
        if source_arg.is_empty() {
            return Err(SessionError::Io("empty source name".into()));
        }
        if source_arg.starts_with('&') {
            return Err(SessionError::Unsupported(
                "a session source cannot select a second format with '&'".into(),
            ));
        }
        // `start` is a convenience caller of the same explicit request event.
        // The request epoch advances before the attempt or ticket exists.
        let continuity_request = if self.continuity.is_some() {
            Some(
                self.request_source_revision(&request)
                    .map_err(SessionError::Continuity)?,
            )
        } else {
            None
        };
        let mut layer = io::FileLayer::with_policy(
            self.env.cwd.clone(),
            self.env.output_root.clone(),
            self.resolver.clone(),
            secs,
            self.profile.observation,
        );
        if let Some(baseline) = &self.resolver_baseline {
            layer.bind_resolver_baseline(Arc::clone(baseline));
        }
        if let Some(handle) = &self.continuity {
            // The initial derived world comes exactly once from pre-run
            // captured facts.  Later starts compare (same digest) or refuse;
            // they never reseed from arbitrary disk state.
            layer.capture_local_baseline_if_enabled();
            let baseline = layer
                .ledger()
                .local_baseline()
                .ok_or_else(|| {
                    SessionError::Continuity(ContinuityError::WorldUnavailable(
                        "continuity session could not capture its initial local baseline",
                    ))
                })?
                .clone();
            let world =
                ExpectedLocalWorld::from_captured(&baseline).map_err(SessionError::Continuity)?;
            handle
                .borrow_mut()
                .initialize_world(world)
                .map_err(SessionError::Continuity)?;
        }
        let mut host = Host::new_session(
            &self.env,
            secs,
            micros,
            layer,
            self.profile.terminal,
            self.profile.stdin,
            matches!(self.profile.clock, ClockProfile::Fixed { .. }),
            self.pdf_resources.clone(),
        );
        if let Some(tcx) = &self.profile.translate_file {
            host.set_translate_file_io(tcx);
        }
        if let SourceInput::Memory {
            logical_path,
            bytes,
        } = &request.source
        {
            let requested = Path::new(logical_path);
            let actual = if requested.extension().is_none() {
                requested.with_extension("tex")
            } else {
                requested.to_path_buf()
            };
            host.install_source_overlay(&actual, bytes.clone());
        }
        let mut vm = Vm::new_with_host(
            host,
            self.profile.interaction,
            self.profile.etex,
            crate::LoadedCheckpointTracking::Disabled,
        )
        .map_err(SessionError::Startup)?;
        vm.set_shell_escape_policy(self.profile.shell_escape);
        vm.ini = false;
        vm.load_format_bytes(&self.format.bytes, &self.format.display)
            .map_err(SessionError::Format)?;
        // The ordinary loader restores the format's interaction/e-TeX launch
        // state; the session preserves that exact behavior.  The profile
        // supplies the pre-load constructor policy and the closed stdin.
        if let Some(job_name) = &request.job_name {
            vm.job_name = job_name.clone();
        }
        // Format restore replaces `State::pdf`; the elapsed timer is
        // runtime-only and must start at this attempt.
        vm.pdf.reset_timer((secs, micros));
        // Sessions own `Vm` privately and never expose raw arena `NodeId`s to
        // external Rust callers, so CoW box sublist sharing is safe throughout.
        vm.state.nodes.set_cow_box_sharing(true);
        let setup = prepared.elapsed();
        let continuity = match continuity_request {
            Some(token) => {
                let handle = self
                    .continuity
                    .as_ref()
                    .expect("request implies continuity handle")
                    .clone();
                Some(
                    DeferredPublicationTicket::mint(handle, token)
                        .map_err(SessionError::Continuity)?,
                )
            }
            None => None,
        };
        // Mint the original-run token only after every fallible start step has
        // succeeded, and only for the opt-in continuity path.  The ordinary
        // path carries `None` and allocates nothing.
        let lineage = self
            .continuity
            .as_ref()
            .map(|_| snapshot::SnapshotLineage::Original {
                run: snapshot::RunToken::new(),
            });
        Ok(CompileAttempt {
            vm,
            source_arg,
            prepared,
            setup,
            run_time: None,
            status: AttemptStatus::default(),
            phase: AttemptPhase::Prepared,
            paused_at: None,
            session_identity: Arc::clone(&self.identity),
            session_cwd: self.env.cwd.clone(),
            session_format_sha256: self.format.sha256,
            continuity,
            lineage,
            branch_token: None,
            parent_revision: None,
            #[cfg(test)]
            continuity_fail_after: None,
            #[cfg(test)]
            continuity_inject_entry_after_publish: None,
        })
    }
}

/// Explicit lifecycle for one compile attempt.  A paused attempt has not
/// finalized, closed or published anything; only a finished attempt may be
/// committed, and no phase may run twice.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum AttemptPhase {
    Prepared,
    Running,
    Paused,
    Finished,
    Fatal,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum AttemptError {
    NotPrepared,
    AlreadyRunning,
    AlreadyFinished,
    NotPaused,
}

impl std::fmt::Display for AttemptError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            AttemptError::NotPrepared => write!(f, "attempt has not been prepared"),
            AttemptError::AlreadyRunning => write!(f, "attempt is already running"),
            AttemptError::AlreadyFinished => write!(f, "attempt already ran to completion"),
            AttemptError::NotPaused => write!(f, "attempt is not paused at a snapshot boundary"),
        }
    }
}

/// One independent compile.  Dropping it discards every attempt-local effect.
pub(crate) struct CompileAttempt {
    vm: Vm,
    source_arg: String,
    prepared: Instant,
    setup: Duration,
    run_time: Option<Duration>,
    status: AttemptStatus,
    phase: AttemptPhase,
    paused_at: Option<snapshot::SnapshotBoundary>,
    /// Snapshot admission binds one exact session identity and immutable
    /// launch baseline; a restored attempt carries them for nested capture.
    session_identity: Arc<()>,
    session_cwd: std::path::PathBuf,
    session_format_sha256: [u8; 32],
    /// Serial continuity ticket beside the VM.  `None` is the ordinary path.
    continuity: Option<DeferredPublicationTicket>,
    /// Continuity-only original-run lineage.  `None` on the ordinary path.
    lineage: Option<snapshot::SnapshotLineage>,
    /// Opaque branch identity for an edited continuity attempt.  `None` for
    /// ordinary and unedited attempts.
    branch_token: Option<snapshot::BranchToken>,
    /// Checked parent revision witness captured at admission.  Plain data only;
    /// `None` for ordinary and unedited attempts.
    parent_revision: Option<edit::SourceRevisionWitness>,
    #[cfg(test)]
    continuity_fail_after: Option<usize>,
    #[cfg(test)]
    continuity_inject_entry_after_publish: Option<std::path::PathBuf>,
}

impl CompileAttempt {
    pub(crate) fn vm(&self) -> &Vm {
        &self.vm
    }

    pub(crate) fn vm_mut(&mut self) -> &mut Vm {
        &mut self.vm
    }

    pub(crate) fn journal(&self) -> &Journal {
        self.vm.host.journal().expect("session attempt host")
    }

    pub(crate) fn observation_ledger(&self) -> Option<&ObservationLedger> {
        self.vm.host.observation_ledger()
    }

    pub(crate) fn terminal_bytes(&self) -> Option<&[u8]> {
        self.vm.host.captured_terminal()
    }

    pub(crate) fn status(&self) -> AttemptStatus {
        self.status
    }

    pub(crate) fn phase(&self) -> AttemptPhase {
        self.phase
    }

    pub(crate) fn continuity_ticket(&self) -> Option<&DeferredPublicationTicket> {
        self.continuity.as_ref()
    }

    pub(crate) fn lineage(&self) -> Option<&snapshot::SnapshotLineage> {
        self.lineage.as_ref()
    }

    pub(crate) fn run_token(&self) -> Option<&snapshot::RunToken> {
        self.lineage.as_ref().map(snapshot::SnapshotLineage::run)
    }

    pub(crate) fn branch_token(&self) -> Option<&snapshot::BranchToken> {
        self.branch_token.as_ref()
    }

    pub(crate) fn parent_revision(&self) -> Option<&edit::SourceRevisionWitness> {
        self.parent_revision.as_ref()
    }

    /// The branch guard's selected parent source baseline.  Plain data read
    /// only; staging compares its path/origin/raw/line facts to the live pool.
    pub(crate) fn edit_source_baseline(&self) -> Option<&MainSourceBaseline> {
        self.vm
            .host
            .attempt_layer()
            .and_then(FileLayer::edit_guard)
            .map(|guard| &guard.source)
    }

    #[cfg(test)]
    pub(crate) fn set_parent_revision_for_test(
        &mut self,
        parent: Option<edit::SourceRevisionWitness>,
    ) {
        self.parent_revision = parent;
    }

    #[cfg(test)]
    pub(crate) fn inject_continuity_failure_after(&mut self, count: usize) {
        self.continuity_fail_after = Some(count);
    }

    #[cfg(test)]
    pub(crate) fn inject_continuity_entry_after_publish(&mut self, path: std::path::PathBuf) {
        self.continuity_inject_entry_after_publish = Some(path);
    }

    /// Execute the compile.  A recovered TeX error stays in the VM history;
    /// the caller decides whether to publish or discard.  Misuse is rejected
    /// by [`CompileAttempt::try_run`]; this convenience wrapper keeps the
    /// ordinary one-shot call sites unchanged.
    pub(crate) fn run(&mut self) -> AttemptStatus {
        self.try_run()
            .expect("CompileAttempt::run requires a freshly prepared attempt")
    }

    pub(crate) fn try_run(&mut self) -> Result<AttemptStatus, AttemptError> {
        match self.phase {
            AttemptPhase::Prepared => {}
            AttemptPhase::Running => return Err(AttemptError::AlreadyRunning),
            _ => return Err(AttemptError::AlreadyFinished),
        }
        self.phase = AttemptPhase::Running;
        let start = Instant::now();
        self.vm.run(&self.source_arg);
        let elapsed = start.elapsed();
        self.run_time = Some(elapsed);
        self.finish_phase();
        Ok(self.status)
    }

    fn finish_phase(&mut self) {
        self.status = AttemptStatus {
            exit_failure: self.vm.exit_failure(),
            pages: self.vm.total_pages,
        };
        self.phase = if self.vm.fatal || self.vm.pdf_aborted {
            AttemptPhase::Fatal
        } else {
            AttemptPhase::Finished
        };
    }

    /// Publish this attempt's log, named outputs and PDF.  Prior durable
    /// artifacts are unchanged if this is never called.
    pub(crate) fn commit(self) -> Result<CommittedAttempt, CommitError> {
        match self.phase {
            AttemptPhase::Finished => {}
            AttemptPhase::Fatal => return Err(CommitError::FatalAttempt),
            _ => return Err(CommitError::NotFinished),
        }
        if self.vm.fatal || self.vm.pdf_aborted {
            return Err(CommitError::FatalAttempt);
        }
        let continuity_ticket = self.continuity.clone();
        #[cfg(test)]
        let continuity_fail_after = self.continuity_fail_after;
        #[cfg(test)]
        let continuity_inject_entry = self.continuity_inject_entry_after_publish.clone();
        let continuity_guard = match &continuity_ticket {
            Some(ticket) => Some(self.continuity_guard_for_commit(ticket)?),
            None => None,
        };
        let CompileAttempt {
            mut vm,
            setup,
            run_time,
            status,
            ..
        } = self;
        let layer = vm
            .host
            .take_attempt_layer()
            .expect("session attempt host layer");
        let start = Instant::now();
        let mut layer = layer;
        #[cfg(test)]
        if let Some(after) = continuity_fail_after {
            layer.fail_after_publications(after);
        }
        #[cfg(test)]
        if let Some(path) = continuity_inject_entry {
            layer.inject_directory_entry_after_publish(path);
        }
        if let Some(guard) = continuity_guard {
            layer.bind_continuity_guard(guard);
        }
        let result = layer.commit();
        if let Err(error) = &result {
            if matches!(
                error,
                CommitError::Partial { .. } | CommitError::ContinuityUnknown { .. }
            ) {
                if let Some(ticket) = &continuity_ticket {
                    ticket
                        .handle()
                        .borrow_mut()
                        .mark_unknown(format!("{error:?}"));
                }
            }
        }
        let files = result?;
        let continuity_head = files.continuity_head;
        let continuity_seal = files.continuity_seal.clone();
        let publication = start.elapsed();
        Ok(CommittedAttempt {
            status,
            files,
            timings: AttemptTimings {
                setup,
                compile: run_time.unwrap_or_default(),
                publication,
            },
            continuity_head,
            continuity_seal,
        })
    }

    /// Build a complete commit guard.  Missing world/source/main binding is
    /// still `ContinuityNotReady`; no durable write occurs.
    fn continuity_guard_for_commit(
        &self,
        ticket: &ContinuityTicket,
    ) -> Result<ContinuityCommitGuard, CommitError> {
        let not_ready = |reason: String| CommitError::ContinuityNotReady { reason };
        let (world, request_epoch, expected_head) = {
            let owner = ticket.handle().borrow();
            owner
                .check_publication(ticket)
                .map_err(|error| not_ready(error.to_string()))?;
            let world = owner.current_world().cloned().ok_or_else(|| {
                not_ready("continuity owner has no verified current world".into())
            })?;
            (world, owner.request_epoch(), owner.head())
        };
        let (main, actual_source_sha256) = if let Some(main) = ticket.bound_main() {
            (main.clone(), main.raw_sha256)
        } else {
            let baseline = edit::capture_main_source_baseline(&self.vm).map_err(|reason| {
                not_ready(format!(
                    "continuity commit needs a main source baseline: {reason:?}"
                ))
            })?;
            continuity::verify_source_request(
                ticket.key(),
                ticket.requested_source(),
                &baseline,
                &self.vm.job_name,
                baseline.raw_sha256,
            )
            .map_err(|error| not_ready(error.to_string()))?;
            let current_inode = if baseline.origin == MainSourceOrigin::Disk {
                use std::os::unix::fs::MetadataExt;
                std::fs::metadata(&baseline.canonical)
                    .ok()
                    .filter(|meta| meta.is_file())
                    .map(|meta| (meta.dev(), meta.ino()))
            } else {
                None
            };
            let main =
                MainSourceIdentity::from_baseline(&baseline, current_inode, &self.vm.job_name);
            let digest = main.raw_sha256;
            (main, digest)
        };
        if let Some(declared) = ticket.source_sha256() {
            if declared != actual_source_sha256 {
                return Err(not_ready(
                    "ticket source digest does not match the actual source revision".into(),
                ));
            }
        }
        let bound =
            ticket.bind_for_commit(actual_source_sha256, main.clone(), world.world_digest());
        if bound.request_epoch() != request_epoch || bound.expected_head() != expected_head {
            return Err(not_ready(
                "continuity ticket counters changed while preparing commit".into(),
            ));
        }
        let child_edit = self
            .vm
            .host
            .attempt_layer()
            .and_then(FileLayer::edit_guard)
            .and_then(|guard| guard.admitted_child.clone());
        Ok(ContinuityCommitGuard {
            ticket: bound,
            world,
            main,
            branch_token: self.branch_token.clone(),
            child_edit,
        })
    }

    /// Explicitly drop all attempt-local effects.
    pub(crate) fn discard(self) -> AttemptStatus {
        self.status
    }

    /// Verify that a paused attempt's admitted edit epoch, readset, late
    /// observations, continuity ticket, and verified local world are still
    /// current right now, without finishing the document or writing any durable
    /// outputs. Used by opt-in `--page-only` warm preview before discarding the
    /// paused attempt and publishing the target page PNG.
    pub(crate) fn verify_paused_preview_current(&mut self) -> Result<(), CommitError> {
        if self.phase != AttemptPhase::Paused || self.paused_at.is_none() {
            return Err(CommitError::ContinuityNotReady {
                reason: "page-only preview attempt is not paused at a safe boundary".into(),
            });
        }
        if self.vm.done || self.vm.fatal || self.vm.pdf_aborted || self.status.exit_failure {
            return Err(CommitError::FatalAttempt);
        }
        self.verify_preview_current_inner()
    }

    /// Verify that a tail-finished (uncommitted) attempt's admitted edit epoch,
    /// readset, late observations, continuity ticket, and verified local world
    /// are still current right now, without writing any durable outputs. Used
    /// by `--page-only` verified-tail preview before discarding the finished
    /// attempt and publishing the target page PNG.
    pub(crate) fn verify_finished_preview_current(&mut self) -> Result<(), CommitError> {
        if self.phase != AttemptPhase::Finished {
            return Err(CommitError::ContinuityNotReady {
                reason: "page-only verified preview attempt did not finish cleanly".into(),
            });
        }
        if self.vm.fatal || self.vm.pdf_aborted || self.status.exit_failure {
            return Err(CommitError::FatalAttempt);
        }
        self.verify_preview_current_inner()
    }

    fn verify_preview_current_inner(&mut self) -> Result<(), CommitError> {
        if let Some(layer) = self.vm.host.attempt_layer_mut() {
            layer.revalidate_edit_guard()?;
        }
        if let Some(ticket) = self.continuity.clone() {
            let guard = self.continuity_guard_for_commit(&ticket)?;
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
            let overlay = self
                .vm
                .host
                .attempt_layer()
                .and_then(|layer| layer.source_overlay_bytes(&guard.main.canonical));
            guard
                .main
                .verify_current(overlay.as_deref())
                .map_err(|error| CommitError::ContinuityRefused {
                    role: PublishRole::Output,
                    path: guard.main.canonical.clone(),
                    reason: error.to_string(),
                })?;
        }
        Ok(())
    }

    /// Test-only receipt-producer path.  It exercises the exact real commit
    /// write order with the opt-in capture armed, without exposing a
    /// production positive-continuity publication API in P0.
    #[cfg(test)]
    pub(crate) fn commit_capturing_own_writes(self) -> Result<CommittedAttempt, CommitError> {
        self.commit_capturing_own_writes_with(None, None)
    }

    #[cfg(test)]
    pub(crate) fn commit_capturing_own_writes_failing_verification(
        self,
        after: usize,
    ) -> Result<CommittedAttempt, CommitError> {
        self.commit_capturing_own_writes_with(Some(after), None)
    }

    #[cfg(test)]
    pub(crate) fn commit_capturing_own_writes_with_unexpected_entry(
        self,
        path: PathBuf,
    ) -> Result<CommittedAttempt, CommitError> {
        self.commit_capturing_own_writes_with(None, Some(path))
    }

    #[cfg(test)]
    fn commit_capturing_own_writes_with(
        self,
        fail_after: Option<usize>,
        inject_entry: Option<PathBuf>,
    ) -> Result<CommittedAttempt, CommitError> {
        match self.phase {
            AttemptPhase::Finished => {}
            AttemptPhase::Fatal => return Err(CommitError::FatalAttempt),
            _ => return Err(CommitError::NotFinished),
        }
        if self.vm.fatal || self.vm.pdf_aborted {
            return Err(CommitError::FatalAttempt);
        }
        let CompileAttempt {
            mut vm,
            setup,
            run_time,
            status,
            ..
        } = self;
        let layer = vm
            .host
            .take_attempt_layer()
            .expect("session attempt host layer");
        let start = Instant::now();
        let mut layer = layer;
        if let Some(after) = fail_after {
            layer.fail_own_write_verification_after(after);
        }
        if let Some(path) = inject_entry {
            layer.inject_directory_entry_after_publish(path);
        }
        layer.arm_own_write_capture();
        let files = layer.commit()?;
        let publication = start.elapsed();
        Ok(CommittedAttempt {
            status,
            files,
            timings: AttemptTimings {
                setup,
                compile: run_time.unwrap_or_default(),
                publication,
            },
            continuity_head: None,
            continuity_seal: None,
        })
    }

    /// Wall time since `start` began preparing this attempt (format restore,
    /// VM/host construction, compile and any caller work between them).
    pub(crate) fn elapsed(&self) -> Duration {
        self.prepared.elapsed()
    }

    pub(crate) fn setup_time(&self) -> Duration {
        self.setup
    }
}
