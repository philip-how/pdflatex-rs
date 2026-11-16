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

mod edit;
mod io;
mod observation;
mod snapshot;
#[cfg(test)]
mod edit_admission_tests;
#[cfg(test)]
mod observation_tests;
#[cfg(test)]
mod page_threshold_tests;
#[cfg(test)]
mod progressive_pause_tests;
#[cfg(test)]
pub(crate) mod snapshot_tests;
#[cfg(test)]
mod tests;

#[allow(unused_imports)]
pub(crate) use io::{
    CommitError, Committed, FileLayer, Journal, JournalEvent, LookupOutcome, LookupVia,
    PublishRole, PublishedFile, ReadMode,
};
#[allow(unused_imports)]
pub(crate) use edit::{
    EditAdmissionError, EditGuard, EditMismatch, EditSnapshotBaseline, EditUnavailableReason,
    EditedInput, MainPrefixIdentity, MainSourceBaseline, MainSourceOrigin, SessionEditAdmission,
    capture_edit_baseline, main_prefix_matches,
};
#[allow(unused_imports)]
pub(crate) use observation::{
    LocalBaselineFingerprint, Observation, ObservationLedger, ObservationPolicy,
    ObservationUnavailable, OutputEvent, OutputRole, ReadPhase, ResolverBaselineIdentity,
    SourceOrigin, TargetIdentity,
};

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use lrs_kpse::Kpse;

use crate::cmd::BATCH_MODE;
use crate::host::{Host, StartupError};
use crate::shellescape::ShellEscapePolicy;
use crate::Vm;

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
        vars.get("LRS_LOG_OPENOUT")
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
}

impl std::fmt::Display for SessionError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SessionError::Startup(error) => error.fmt(f),
            SessionError::Resolver(error) => write!(f, "session resolver: {error}"),
            SessionError::Format(error) => write!(f, "session format: {error}"),
            SessionError::Io(error) => write!(f, "session I/O: {error}"),
            SessionError::Unsupported(error) => write!(f, "unsupported session profile: {error}"),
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
            "{} is not an lrs-vm format",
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
}

/// One process-local session identity and reusable baseline.
pub(crate) struct Session {
    /// Opaque process-local identity.  A snapshot binds this handle so it can
    /// only be restored into the exact `Session` that produced it.
    identity: Arc<()>,
    env: SessionEnv,
    profile: SessionProfile,
    resolver: Arc<Kpse>,
    resolver_baseline: Option<ResolverBaselineIdentity>,
    format: FormatBaseline,
    startup: Duration,
}

impl Session {
    pub(crate) fn new(
        format_path: &Path,
        cwd: &Path,
        profile: SessionProfile,
    ) -> Result<Session, SessionError> {
        Self::new_with_env_overrides(format_path, cwd, profile, Vec::new())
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
            ResolverBaselineIdentity::capture(&resolver.source_provenance(), &vars)
        } else {
            None
        };
        let mut max_print_line = resolver
            .var_value("max_print_line")
            .and_then(|value| value.trim().parse::<usize>().ok())
            .filter(|&n| n > 0);
        if let Some(n) = vars
            .get("LRS_MAX_PRINT_LINE")
            .and_then(|value| value.trim().parse::<usize>().ok())
            .filter(|&n| n > 0)
        {
            max_print_line = Some(n);
        }
        let log_openout = SessionEnv::log_openout_from_env(&vars);
        let tz = vars.get("TZ").cloned();
        let format = FormatBaseline::load(format_path)?;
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
        })
    }

    fn selfdir(vars: &HashMap<String, String>) -> PathBuf {
        if let Some(bin) = vars.get("LRS_TINYTEX_BIN").filter(|s| !s.is_empty()) {
            return PathBuf::from(bin);
        }
        if let Some(home) = vars.get("HOME").filter(|s| !s.is_empty()) {
            let candidate = PathBuf::from(home).join(".TinyTeX/bin/x86_64-linux");
            if candidate.is_dir() {
                return candidate;
            }
        }
        lrs_kpse::default_selfdir().unwrap_or_else(|| PathBuf::from("."))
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
        let mut layer = io::FileLayer::with_policy(
            self.env.cwd.clone(),
            self.env.output_root.clone(),
            self.resolver.clone(),
            secs,
            self.profile.observation,
        );
        if let Some(baseline) = &self.resolver_baseline {
            layer.bind_resolver_baseline(baseline.clone());
        }
        let mut host = Host::new_session(
            &self.env,
            secs,
            micros,
            layer,
            self.profile.terminal,
            self.profile.stdin,
            matches!(self.profile.clock, ClockProfile::Fixed { .. }),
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
        let setup = prepared.elapsed();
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
        })
    }

    /// Explicitly drop all attempt-local effects.
    pub(crate) fn discard(self) -> AttemptStatus {
        self.status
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
