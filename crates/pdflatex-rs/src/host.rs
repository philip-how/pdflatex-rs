//! Host services: terminal, log file, other open files, kpathsea lookup and
//! the clock.  None of this belongs in the serializable interpreter state.
//!
//! Output goes through bounded `BufWriter`s and is flushed at the points
//! where tex.web calls `update_terminal` (startup, errors, terminal input),
//! so a huge transcript streams to disk instead of accumulating in memory.

use std::collections::HashMap;
use std::fmt;
use std::fs::File;
use std::io::{BufWriter, Stdout, Write};
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::session::{FileLayer, Journal, ReadMode, SessionEnv, StdinPolicy, TerminalPolicy};

/// A failure detected while capturing process-wide startup state, before the
/// interpreter has an input stream or log.  The source reports these through
/// `FATAL`/`FATAL1`: a single stderr line and exit status 1, with no banner,
/// log or PDF.  Keeping them typed leaves the choice of process exit to the
/// CLI instead of a reusable library call.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StartupError {
    /// `init_start_time` (`texmfmp.c:2441-2463`) rejected
    /// `SOURCE_DATE_EPOCH` with `strtoull(..., 10)`.
    InvalidSourceDateEpoch { value: Vec<u8> },
}

impl StartupError {
    /// The exact bytes `FATAL1` writes.  `%s` stops at the first NUL because
    /// the OS environment cannot contain one; all other bytes are verbatim.
    pub fn diagnostic(&self) -> Vec<u8> {
        let StartupError::InvalidSourceDateEpoch { value } = self;
        let mut out = format!(
            "{}: fatal: invalid epoch-seconds-timezone value for environment variable \
             $SOURCE_DATE_EPOCH: ",
            invocation_name()
        )
        .into_bytes();
        let end = value
            .iter()
            .position(|&byte| byte == 0)
            .unwrap_or(value.len());
        out.extend_from_slice(&value[..end]);
        out.extend_from_slice(b".\n");
        out
    }

    /// Write the source fatal diagnostic to stderr.  Returns the underlying
    /// I/O result; callers that must continue can ignore it.
    pub fn write_stderr(&self) -> std::io::Result<()> {
        std::io::stderr().write_all(&self.diagnostic())
    }
}

impl fmt::Display for StartupError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let diagnostic = self.diagnostic();
        let text = String::from_utf8_lossy(&diagnostic);
        f.write_str(text.trim_end_matches('\n'))
    }
}

impl std::error::Error for StartupError {}

/// Program name used for kpathsea's `$progname` qualifier.  The CLI's
/// `-progname` sets it before anything looks a file up (`texmfmp.c`).
static PROGRAM_NAME: OnceLock<String> = OnceLock::new();

pub fn set_program_name(name: &str) {
    let base = name.rsplit('/').next().unwrap_or(name);
    let _ = PROGRAM_NAME.set(base.to_string());
}

fn program_name() -> &'static str {
    PROGRAM_NAME.get().map(String::as_str).unwrap_or("pdftex")
}

/// The emulated executable's diagnostic identity is pdftex. `-progname`
/// changes the kpathsea resolver qualifier, not this invocation identity.
pub fn invocation_name() -> &'static str {
    "pdftex"
}

#[derive(Clone)]
pub struct ReadStream {
    pub lines: Vec<Vec<u8>>,
    pub next: usize,
}

/// Runtime state that exists only for a session attempt.  It owns the
/// attempt's file view, captured terminal bytes and stdin policy; the native
/// fields on [`Host`] stay untouched (and unused) in session mode.
#[derive(Clone)]
pub(crate) struct AttemptHost {
    pub(crate) layer: FileLayer,
    pub(crate) terminal: Vec<u8>,
    pub(crate) terminal_policy: TerminalPolicy,
    pub(crate) stdin: StdinPolicy,
    /// Session-scoped, content-addressed cache for pure parsed/subsetted PDF
    /// font resources.  Never bypasses file lookups, fresh reads, or
    /// observation/admission checks; `None` on the ordinary CLI path.
    pub(crate) pdf_resources: Option<crate::pdf::font::PdfResourceCacheHandle>,
}

pub struct Host {
    pub term: BufWriter<Stdout>,
    pub log_file: Option<BufWriter<File>>,
    /// Output streams opened with `\openout` (stream numbers 0..=17).
    pub open_out: HashMap<u8, BufWriter<File>>,
    /// Exact names used by the currently open output streams.  A checkpoint
    /// must bind the stream to the path the interpreter actually opened, not
    /// infer `\jobname.aux` from the file on disk.
    pub(crate) open_out_paths: HashMap<u8, String>,
    /// Whether this process created the path (true) or truncated an existing
    /// one (false) when `\openout` ran.
    pub(crate) open_out_created_new: HashMap<u8, bool>,
    /// Names of all `\openout` files created in this process.  Closed
    /// streams leave `open_out`, but their durable side effect remains; the
    /// experimental checkpoint profile rejects any entry here.
    pub(crate) created_out_files: Vec<String>,
    /// Input streams opened with `\openin`.
    pub open_in: HashMap<u8, ReadStream>,
    pub year: i32,
    pub month: i32,
    pub day: i32,
    pub time: i32,
    pub max_print_line: Option<usize>,
    /// Wall-clock time at startup, used by pdfTeX's timer and random seed.
    start_secs: i64,
    start_micros: i64,
    /// `SOURCE_DATE_EPOCH`, which fixes the PDF creation date.
    source_date_epoch: Option<i64>,
    /// `-translate-file`: the resolved `.tcx` path printed in the log, and
    /// its external/internal character mapping (`readtcxfile`).
    pub translate_display: Option<String>,
    pub xord: [u8; 256],
    pub xprn: [bool; 256],
    /// Session attempt view, or `None` for the ordinary/native path.
    pub(crate) attempt: Option<Box<AttemptHost>>,
    /// Captured `FORCE_SOURCE_DATE` bytes.  Native hosts fill this from the
    /// live environment at construction; sessions use their captured value.
    force_source_date_raw: Option<Vec<u8>>,
    /// Whether `\pdffilemoddate` uses UTC (source `FORCE_SOURCE_DATE` with a
    /// present `SOURCE_DATE_EPOCH`).
    file_date_utc: bool,
    /// Captured `log_openout` policy for session attempts.
    log_openout: bool,
    /// A fixed session clock also fixes the elapsed-timer observation; it
    /// must not expose process uptime.
    fixed_clock: bool,
}

impl Host {
    pub fn new() -> Result<Host, StartupError> {
        let (start_secs, start_micros) = Self::now_parts();
        let source_date_epoch = Self::read_source_date_epoch()?;
        let force_source_date_raw = std::env::var_os("FORCE_SOURCE_DATE")
            .map(|value| c_string_bytes(value.as_bytes()).to_vec());
        let mut host = Host {
            term: BufWriter::new(std::io::stdout()),
            log_file: None,
            open_out: HashMap::new(),
            open_out_paths: HashMap::new(),
            open_out_created_new: HashMap::new(),
            created_out_files: Vec::new(),
            open_in: HashMap::new(),
            year: 0,
            month: 0,
            day: 0,
            time: 0,
            max_print_line: None,
            start_secs,
            start_micros,
            source_date_epoch,
            translate_display: None,
            xord: std::array::from_fn(|i| i as u8),
            xprn: std::array::from_fn(|i| (32..=126).contains(&i)),
            attempt: None,
            force_source_date_raw,
            file_date_utc: false,
            log_openout: crate::io::log_openout_enabled(),
            fixed_clock: false,
        };
        // §134: `\year`, `\month`, `\day` and `\time` come from the start
        // time.  `get_date_and_time` (texmfmp.c) uses `gmtime` only when
        // `FORCE_SOURCE_DATE=1` (and then `SOURCE_DATE_EPOCH` fixes the
        // clock); otherwise it uses the current time broken down with
        // `localtime`, so the source epoch alone does not change them.
        let force = host.force_source_date_effective();
        host.file_date_utc = force && source_date_epoch.is_some();
        let clock = if force {
            source_date_epoch.unwrap_or(start_secs)
        } else {
            start_secs
        };
        let tm = broken_down_time(clock, force);
        host.year = tm.tm_year + 1900;
        host.month = tm.tm_mon + 1;
        host.day = tm.tm_mday;
        host.time = tm.tm_hour * 60 + tm.tm_min;

        let mut max_print_line = kpse()
            .and_then(|k| k.var_value("max_print_line"))
            .and_then(|s| s.trim().parse::<usize>().ok())
            .filter(|&n| n > 0);
        if let Some(s) = std::env::var_os("PDFLATEX_RS_MAX_PRINT_LINE")
            .or_else(|| std::env::var_os("LRS_MAX_PRINT_LINE"))
            .and_then(|value| value.into_string().ok())
        {
            if let Ok(n) = s.trim().parse::<usize>() {
                if n > 0 {
                    max_print_line = Some(n);
                }
            }
        }
        host.max_print_line = max_print_line;
        Ok(host)
    }

    /// Build the host for one session attempt from the captured session
    /// environment and attempt clock.  This constructor never reads the live
    /// environment or the process-global resolver.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn new_session(
        env: &SessionEnv,
        start_secs: i64,
        start_micros: i64,
        layer: FileLayer,
        terminal: TerminalPolicy,
        stdin: StdinPolicy,
        fixed_clock: bool,
        pdf_resources: Option<crate::pdf::font::PdfResourceCacheHandle>,
    ) -> Host {
        let force = env.force_source_date();
        let clock = if force {
            env.source_date_epoch.unwrap_or(start_secs)
        } else {
            start_secs
        };
        let tm = broken_down_time(clock, force);
        Host {
            term: BufWriter::new(std::io::stdout()),
            log_file: None,
            open_out: HashMap::new(),
            open_out_paths: HashMap::new(),
            open_out_created_new: HashMap::new(),
            created_out_files: Vec::new(),
            open_in: HashMap::new(),
            year: tm.tm_year + 1900,
            month: tm.tm_mon + 1,
            day: tm.tm_mday,
            time: tm.tm_hour * 60 + tm.tm_min,
            max_print_line: env.max_print_line,
            start_secs,
            start_micros,
            source_date_epoch: env.source_date_epoch,
            translate_display: None,
            xord: std::array::from_fn(|i| i as u8),
            xprn: std::array::from_fn(|i| (32..=126).contains(&i)),
            attempt: Some(Box::new(AttemptHost {
                layer,
                terminal: Vec::new(),
                terminal_policy: terminal,
                stdin,
                pdf_resources,
            })),
            force_source_date_raw: env.force_source_date_raw.clone(),
            file_date_utc: env.use_utc_file_dates(),
            log_openout: env.log_openout,
            fixed_clock,
        }
    }

    /// Validate that this host satisfies the fixed private snapshot profile
    /// before freezing or cloning any attempt state.
    pub(crate) fn validate_snapshot_host(&self) -> Result<(), String> {
        let Some(attempt) = self.attempt.as_ref() else {
            return Err("host is not a session attempt host".into());
        };
        if self.log_file.is_some()
            || !self.open_out.is_empty()
            || !self.open_out_paths.is_empty()
            || !self.open_out_created_new.is_empty()
            || !self.created_out_files.is_empty()
            || !self.open_in.is_empty()
        {
            return Err("host owns a native file handle/stream".into());
        }
        if attempt.terminal_policy == TerminalPolicy::Forward {
            return Err("forwarded terminal bytes are process-global and not snapshotable".into());
        }
        if !matches!(attempt.stdin, StdinPolicy::Closed) {
            return Err("snapshot core supports the closed-stdin session profile only".into());
        }
        if !self.fixed_clock {
            return Err("snapshot core supports the fixed-clock profile only".into());
        }
        Ok(())
    }

    /// Crate-private deep-snapshot support for a session attempt host.
    ///
    /// Every attempt effect lives in `attempt` (the `FileLayer` plus captured
    /// terminal policy); the native file fields must be empty.  It deliberately
    /// refuses rather than silently dropping an open native handle, forwarding
    /// process-global terminal bytes, or accepting a live-clock/checkpoint
    /// policy that the snapshot core does not carry.
    pub(crate) fn clone_session_host(&self) -> Result<Host, String> {
        self.validate_snapshot_host()?;
        let attempt = self
            .attempt
            .as_ref()
            .expect("validate_snapshot_host verified session attempt host");
        Ok(Host {
            term: BufWriter::new(std::io::stdout()),
            log_file: None,
            open_out: HashMap::new(),
            open_out_paths: HashMap::new(),
            open_out_created_new: HashMap::new(),
            created_out_files: Vec::new(),
            open_in: HashMap::new(),
            year: self.year,
            month: self.month,
            day: self.day,
            time: self.time,
            max_print_line: self.max_print_line,
            start_secs: self.start_secs,
            start_micros: self.start_micros,
            source_date_epoch: self.source_date_epoch,
            translate_display: self.translate_display.clone(),
            xord: self.xord,
            xprn: self.xprn,
            attempt: Some(Box::new(attempt.as_ref().clone())),
            force_source_date_raw: self.force_source_date_raw.clone(),
            file_date_utc: self.file_date_utc,
            log_openout: self.log_openout,
            fixed_clock: self.fixed_clock,
        })
    }

    pub(crate) fn in_session(&self) -> bool {
        self.attempt.is_some()
    }

    pub(crate) fn journal(&self) -> Option<&Journal> {
        self.attempt.as_ref().map(|attempt| attempt.layer.journal())
    }

    pub(crate) fn observation_ledger(&self) -> Option<&crate::session::ObservationLedger> {
        self.attempt.as_ref().map(|attempt| attempt.layer.ledger())
    }

    /// Capture the bounded local baseline for a snapshot.  Disabled sessions
    /// do nothing; overflow is recorded in the ledger and never fails the
    /// compile.
    pub(crate) fn capture_local_baseline_if_observed(&mut self) {
        if let Some(attempt) = self.attempt.as_mut() {
            attempt.layer.capture_local_baseline_if_enabled();
        }
    }

    /// Freeze the captured observation ledger into shared immutable prefix
    /// storage so snapshots and instantiated branches share prefix entries in
    /// O(1) while branch-local continuation writes stay private.
    pub(crate) fn freeze_observation_ledger_shared(&mut self) {
        if let Some(attempt) = self.attempt.as_mut() {
            attempt.layer.freeze_observation_ledger_shared();
        }
    }

    #[cfg(test)]
    pub(crate) fn unshare_observation_ledger_for_test(&mut self) {
        if let Some(attempt) = self.attempt.as_mut() {
            attempt.layer.unshare_observation_ledger_for_test();
        }
    }

    pub(crate) fn source_overlay_bytes(&self, id: &Path) -> Option<Vec<u8>> {
        self.attempt
            .as_ref()
            .and_then(|attempt| attempt.layer.source_overlay_bytes(id))
    }

    pub(crate) fn output_aliases(&self, id: &Path) -> bool {
        self.attempt
            .as_ref()
            .is_some_and(|attempt| attempt.layer.output_aliases(id))
    }

    pub(crate) fn attempt_layer(&self) -> Option<&FileLayer> {
        self.attempt.as_ref().map(|attempt| &attempt.layer)
    }

    pub(crate) fn attempt_layer_mut(&mut self) -> Option<&mut FileLayer> {
        self.attempt.as_mut().map(|attempt| &mut attempt.layer)
    }

    pub(crate) fn captured_terminal(&self) -> Option<&[u8]> {
        self.attempt
            .as_ref()
            .map(|attempt| attempt.terminal.as_slice())
    }

    pub(crate) fn take_attempt_layer(&mut self) -> Option<FileLayer> {
        self.attempt.take().map(|attempt| attempt.layer)
    }

    pub(crate) fn install_source_overlay(&mut self, path: &Path, bytes: Vec<u8>) {
        if let Some(attempt) = self.attempt.as_mut() {
            attempt.layer.install_source(path, bytes);
        }
    }

    pub(crate) fn force_source_date_effective(&self) -> bool {
        matches!(self.force_source_date_raw.as_deref(), Some(b"1"))
    }

    pub(crate) fn use_utc_file_dates(&self) -> bool {
        self.file_date_utc
    }

    pub(crate) fn log_openout_effective(&self) -> bool {
        self.log_openout
    }

    /// Observation used by `\pdfelapsedtime`/`\pdfresettimer`.  A fixed
    /// controlled clock returns its own instant (zero elapsed) instead of
    /// leaking process uptime into a deterministic attempt.
    pub(crate) fn elapsed_now(&self) -> (i64, i64) {
        if self.fixed_clock {
            (self.start_secs, self.start_micros)
        } else {
            Self::now_parts()
        }
    }

    /// The current wall-clock time as (seconds since the epoch, microseconds).
    pub fn now_parts() -> (i64, i64) {
        match SystemTime::now().duration_since(UNIX_EPOCH) {
            Ok(d) => (d.as_secs() as i64, d.subsec_micros() as i64),
            Err(_) => (0, 0),
        }
    }

    /// Wall-clock time captured at startup (not affected by
    /// `SOURCE_DATE_EPOCH`; pdfTeX's timer uses the real clock).
    pub fn start_clock(&self) -> (i64, i64) {
        (self.start_secs, self.start_micros)
    }

    /// The epoch used for `\pdfcreationdate`: `SOURCE_DATE_EPOCH` when set,
    /// otherwise the real startup time.
    pub fn start_epoch(&self) -> i64 {
        self.source_date_epoch.unwrap_or(self.start_secs)
    }

    /// `SOURCE_DATE_EPOCH` captured at startup (`texmfmp.c`).
    pub fn source_date_epoch(&self) -> Option<i64> {
        self.source_date_epoch
    }

    /// `getenv("SOURCE_DATE_EPOCH")` plus the source `strtoull(..., 10)`
    /// check (`texmfmp.c:2448-2462`).  Presence is meaningful even for the
    /// empty value, which the C routine converts to zero.
    fn read_source_date_epoch() -> Result<Option<i64>, StartupError> {
        let Some(raw) = std::env::var_os("SOURCE_DATE_EPOCH") else {
            return Ok(None);
        };
        let bytes = raw.as_bytes();
        match parse_source_date_epoch(bytes) {
            Ok(epoch) => Ok(Some(epoch)),
            Err(()) => Err(StartupError::InvalidSourceDateEpoch {
                value: c_string_bytes(bytes).to_vec(),
            }),
        }
    }

    /// `FORCE_SOURCE_DATE` from the environment (`texmfmp.c`).
    pub fn force_source_date() -> bool {
        matches!(
            std::env::var("FORCE_SOURCE_DATE").ok().as_deref(),
            Some("1")
        )
    }

    /// The warning belongs to each interpreter date-initialization site,
    /// not boolean queries or scratch hosts used to rebuild format handlers.
    /// Session/native hosts use the value captured at construction.
    pub(crate) fn warn_force_source_date_effective(&self) {
        let Some(value) = self.force_source_date_raw.as_deref() else {
            return;
        };
        let bytes = c_string_bytes(value);
        if bytes.is_empty() || bytes == b"0" || bytes == b"1" {
            return;
        }
        let mut warning = b"warning: invalid value (expected 0 or 1) for environment variable $FORCE_SOURCE_DATE: ".to_vec();
        warning.extend_from_slice(bytes);
        warning.extend_from_slice(b".\n");
        let _ = std::io::stderr().write_all(&warning);
    }

    /// `stat` for the file utilities: size and modification time in seconds.
    /// `None` when the file cannot be read; a missing mtime is `None`.
    pub fn file_metadata(path: &Path) -> Option<(u64, Option<i64>)> {
        let meta = std::fs::metadata(path).ok()?;
        let modified = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_secs() as i64);
        Some((meta.len(), modified))
    }

    /// Read a whole file; `None` on any I/O error.
    pub fn read_file(path: &Path) -> Option<Vec<u8>> {
        std::fs::read(path).ok()
    }

    #[inline]
    pub fn write_term(&mut self, bytes: &[u8]) {
        if self.attempt.is_some() {
            let policy = self.attempt.as_ref().expect("checked").terminal_policy;
            match policy {
                TerminalPolicy::Forward => {
                    let _ = self.term.write_all(bytes);
                }
                TerminalPolicy::Capture => self
                    .attempt
                    .as_mut()
                    .expect("checked")
                    .terminal
                    .extend_from_slice(bytes),
                TerminalPolicy::Closed => {}
            }
            return;
        }
        let _ = self.term.write_all(bytes);
    }

    #[inline]
    pub fn write_log(&mut self, bytes: &[u8]) {
        if let Some(attempt) = self.attempt.as_mut() {
            attempt.layer.write_log(bytes);
            return;
        }
        if let Some(f) = self.log_file.as_mut() {
            let _ = f.write_all(bytes);
        }
    }

    pub fn open_log(&mut self, name: &str) -> std::io::Result<()> {
        if let Some(attempt) = self.attempt.as_mut() {
            return attempt.layer.open_log(name);
        }
        self.log_file = Some(BufWriter::new(File::create(name)?));
        Ok(())
    }

    /// Reopen an existing log for append after the checkpoint transaction
    /// validated its exact committed prefix.  The caller must never use this
    /// before validation: `File::create` would truncate the committed bytes.
    pub(crate) fn open_log_append(&mut self, name: &str) -> std::io::Result<()> {
        self.log_file = Some(BufWriter::new(
            std::fs::OpenOptions::new().append(true).open(name)?,
        ));
        Ok(())
    }

    /// The checkpoint capsule records `SOURCE_DATE_EPOCH` presence/value; the
    /// fresh process must restore that launch configuration, not re-read it.
    pub(crate) fn checkpoint_set_source_date_epoch(&mut self, value: Option<i64>) {
        self.source_date_epoch = value;
    }

    pub fn flush_log(&mut self) {
        if let Some(attempt) = self.attempt.as_mut() {
            attempt.layer.flush_log_buffer();
            return;
        }
        if let Some(f) = self.log_file.as_mut() {
            let _ = f.flush();
        }
    }

    pub fn flush_term(&mut self) {
        if self.attempt.is_some() {
            let policy = self.attempt.as_ref().expect("checked").terminal_policy;
            if policy == TerminalPolicy::Forward {
                let _ = self.term.flush();
            }
            return;
        }
        let _ = self.term.flush();
    }

    /// `\openin` (§1275): read the whole file now and feed it line by line.
    pub fn open_in_file(&mut self, stream: u8, path: &Path) -> bool {
        if self.attempt.is_some() {
            let xord = self.xord;
            let result = self
                .attempt
                .as_mut()
                .expect("checked")
                .layer
                .open_input(stream, path, &xord);
            return result;
        }
        let Ok(data) = std::fs::read(path) else {
            return false;
        };
        let lines = split_lines(&data, false, &self.xord);
        self.open_in.insert(stream, ReadStream { lines, next: 0 });
        true
    }

    /// One line for `\read`, without TeX's synthetic empty line at EOF.
    pub fn next_in_line(&mut self, stream: u8) -> Option<Vec<u8>> {
        if self.attempt.is_some() {
            let xord = self.xord;
            return self
                .attempt
                .as_mut()
                .expect("checked")
                .layer
                .next_input_line(stream, &xord);
        }
        let entry = self.open_in.get_mut(&stream)?;
        if entry.next < entry.lines.len() {
            let line = entry.lines[entry.next].clone();
            entry.next += 1;
            Some(line)
        } else {
            None
        }
    }

    pub fn close_in(&mut self, stream: u8) {
        if let Some(attempt) = self.attempt.as_mut() {
            attempt.layer.close_input(stream);
            return;
        }
        self.open_in.remove(&stream);
    }

    /// `\openout` (§1370-1374): create a text output stream.
    pub fn open_out_file(&mut self, stream: u8, name: &str) -> std::io::Result<()> {
        if let Some(attempt) = self.attempt.as_mut() {
            return attempt.layer.open_output(stream, name);
        }
        // A checkpoint resume is a fail-closed transaction: it may create new
        // paths, but it must not truncate a pre-existing file it cannot
        // restore if an unrecorded continuation lookup later rejects the run.
        if crate::checkpoint::checkpoint_deny_existing_output(name) {
            return Err(std::io::Error::new(
                std::io::ErrorKind::AlreadyExists,
                "output path already exists",
            ));
        }
        let existed = std::fs::symlink_metadata(name).is_ok();
        let file = BufWriter::new(File::create(name)?);
        crate::checkpoint::checkpoint_record_created_output(name);
        self.open_out.insert(stream, file);
        self.open_out_paths.insert(stream, name.to_string());
        self.open_out_created_new.insert(stream, !existed);
        self.created_out_files.push(name.to_string());
        Ok(())
    }

    pub fn write_out(&mut self, stream: u8, bytes: &[u8]) {
        if let Some(attempt) = self.attempt.as_mut() {
            attempt.layer.write_output(stream, bytes);
            return;
        }
        if let Some(f) = self.open_out.get_mut(&stream) {
            let _ = f.write_all(bytes);
        }
    }

    pub fn is_out_open(&self, stream: u8) -> bool {
        if let Some(attempt) = self.attempt.as_ref() {
            return attempt.layer.is_output_open(stream);
        }
        self.open_out.contains_key(&stream)
    }

    pub fn close_out(&mut self, stream: u8) {
        if let Some(attempt) = self.attempt.as_mut() {
            attempt.layer.close_output(stream);
            return;
        }
        if let Some(mut f) = self.open_out.remove(&stream) {
            let _ = f.flush();
        }
        self.open_out_paths.remove(&stream);
        self.open_out_created_new.remove(&stream);
    }

    /// Publish the one auxiliary append handle after the loaded-format resume
    /// has validated its canonical target and acquired every fallible handle.
    pub(crate) fn install_resume_out_append(&mut self, stream: u8, name: &str, file: File) {
        self.open_out.insert(stream, BufWriter::new(file));
        self.open_out_paths.insert(stream, name.to_string());
        self.open_out_created_new.insert(stream, false);
    }

    pub fn flush_out(&mut self) {
        if let Some(attempt) = self.attempt.as_mut() {
            attempt.layer.flush_outputs();
            return;
        }
        for file in self.open_out.values_mut() {
            let _ = file.flush();
        }
    }

    /// Format snapshots are host files too, so `dump.rs` goes through here.
    pub fn write_binary(&self, name: &str, bytes: &[u8]) -> std::io::Result<()> {
        if self.attempt.is_some() {
            return Err(std::io::Error::new(
                std::io::ErrorKind::Unsupported,
                "session attempts cannot write a format file",
            ));
        }
        std::fs::write(name, bytes)
    }

    pub fn read_binary(&self, path: &Path) -> std::io::Result<Vec<u8>> {
        if self.attempt.is_some() {
            return Err(std::io::Error::new(
                std::io::ErrorKind::Unsupported,
                "session format bytes are bound at session start",
            ));
        }
        std::fs::read(path)
    }

    /// Session/native lookup seam.  Native callers keep the static
    /// [`Host::find_file`] behaviour (including the private checkpoint
    /// guard); a session attempt consults its overlay, bound cwd and captured
    /// resolver.
    pub(crate) fn find_file_io(
        &mut self,
        name: &str,
        format: pdflatex_rs_kpse::Format,
    ) -> Option<(PathBuf, String)> {
        if let Some(attempt) = self.attempt.as_mut() {
            return attempt.layer.find_file(name, format);
        }
        Self::find_file(name, format)
    }

    pub(crate) fn find_file_bytes_io(
        &mut self,
        name: &[u8],
        format: pdflatex_rs_kpse::Format,
    ) -> Option<(PathBuf, String)> {
        if let Some(attempt) = self.attempt.as_mut() {
            return attempt.layer.find_file_bytes(name, format);
        }
        Self::find_file_bytes(name, format)
    }

    pub(crate) fn pdf_resource_cache(&self) -> Option<&crate::pdf::font::PdfResourceCacheHandle> {
        self.attempt
            .as_ref()
            .and_then(|attempt| attempt.pdf_resources.as_ref())
    }

    pub(crate) fn read_file_io(&mut self, path: &Path, mode: ReadMode) -> Option<Vec<u8>> {
        if let Some(attempt) = self.attempt.as_mut() {
            return attempt.layer.read_file(path, mode);
        }
        let result = Self::read_file(path);
        let _ = mode;
        result
    }

    pub(crate) fn read_file_io_with_sha256(
        &mut self,
        path: &Path,
        mode: ReadMode,
    ) -> Option<(Vec<u8>, Option<[u8; 32]>)> {
        if let Some(attempt) = self.attempt.as_mut() {
            return attempt.layer.read_file_with_sha256(path, mode);
        }
        let _ = mode;
        Self::read_file(path).map(|data| (data, None))
    }

    pub(crate) fn read_file_range_io(
        &mut self,
        path: &Path,
        offset: usize,
        length: usize,
    ) -> Option<Vec<u8>> {
        if let Some(attempt) = self.attempt.as_mut() {
            return attempt.layer.read_range(path, offset, length);
        }
        let data = Self::read_file(path)?;
        let start = offset.min(data.len());
        let end = start.saturating_add(length).min(data.len());
        Some(data[start..end].to_vec())
    }

    /// Generic V1 metadata route, retained for full-`Stat` consumers.  The
    /// scalar size/date seams use `file_size_io`/`file_mod_date_io`.
    #[allow(dead_code)]
    pub(crate) fn file_metadata_io(&mut self, path: &Path) -> Option<(u64, Option<i64>)> {
        if let Some(attempt) = self.attempt.as_mut() {
            return attempt.layer.file_metadata(path);
        }
        Self::file_metadata(path)
    }

    /// Scalar size seam for `\pdffilesize`.
    pub(crate) fn file_size_io(&mut self, path: &Path) -> Option<u64> {
        if let Some(attempt) = self.attempt.as_mut() {
            return attempt.layer.file_size(path);
        }
        Self::file_metadata(path).map(|(len, _)| len)
    }

    /// Scalar date seam for `\pdffilemoddate`.
    pub(crate) fn file_mod_date_io(&mut self, path: &Path) -> Option<Option<i64>> {
        if let Some(attempt) = self.attempt.as_mut() {
            return attempt.layer.file_mod_date(path);
        }
        Self::file_metadata(path).map(|(_, modified)| modified)
    }

    pub(crate) fn publish_pdf(&mut self, name: &str, bytes: &[u8]) -> std::io::Result<()> {
        if let Some(attempt) = self.attempt.as_mut() {
            return attempt.layer.publish_pdf(name, bytes);
        }
        std::fs::write(name, bytes)
    }

    pub(crate) fn publish_pdf_owned(&mut self, name: &str, bytes: Vec<u8>) -> std::io::Result<()> {
        if let Some(attempt) = self.attempt.as_mut() {
            return attempt.layer.publish_pdf_owned(name, bytes);
        }
        std::fs::write(name, &bytes)
    }

    /// PDF-import source stat through the attempt view.  The source compares
    /// device/inode/mtime/size to decide whether a released document may be
    /// reused; an overlay file gets a stable synthetic inode plus its current
    /// logical length/mtime.
    pub(crate) fn source_file_stat_io(
        &mut self,
        path: &Path,
    ) -> Option<crate::pdf::import::SourceFileStat> {
        if let Some(attempt) = self.attempt.as_mut() {
            let (len, mtime, ino) = attempt.layer.stat_identity(path)?;
            return Some(crate::pdf::import::SourceFileStat::from_overlay(
                len, mtime, ino,
            ));
        }
        crate::pdf::import::source_file_stat(path)
    }

    pub(crate) fn note_source_open(
        &mut self,
        file_index: usize,
        path: &Path,
        raw: &[u8],
        lines: &[Vec<u8>],
    ) {
        if let Some(attempt) = self.attempt.as_mut() {
            let xord = self.xord;
            attempt
                .layer
                .note_source_open(file_index, path, raw, lines, &xord);
        }
    }

    pub(crate) fn note_source_consumed(&mut self, file_index: usize, consumed_lines: usize) {
        if let Some(attempt) = self.attempt.as_mut() {
            attempt
                .layer
                .note_source_consumed(file_index, consumed_lines);
        }
    }

    /// `\read` from the terminal.  A session has no shared process stdin; it
    /// reports EOF exactly as a closed stdin does.  Native interaction keeps
    /// reading the process stream.
    pub(crate) fn read_stdin_line(&mut self) -> Vec<u8> {
        if let Some(attempt) = self.attempt.as_ref() {
            match attempt.stdin {
                StdinPolicy::Closed => return Vec::new(),
            }
        }
        use std::io::BufRead;
        let mut line = String::new();
        let _ = std::io::stdin().lock().read_line(&mut line);
        while line.ends_with('\n') || line.ends_with('\r') {
            line.pop();
        }
        line.into_bytes()
    }

    // §315-320: file lookup.  TeX searches the current directory first,
    // then the kpathsea tree; the latter is resolved in-process, with the
    // format deciding the search path and default suffixes.
    pub fn find_file(name: &str, format: pdflatex_rs_kpse::Format) -> Option<(PathBuf, String)> {
        let p = Path::new(name);
        // `find_input_file` (texmfmp.c) and kpathsea accept any readable
        // non-directory, including device files such as `/dev/null`; the
        // pdf* file primitives must see those too, not only regular files.
        let result = if readable_input(p) {
            let display = local_display(name);
            Some((p.to_path_buf(), display))
        } else {
            // Keep missing lookups on the guarded path: `?` here would
            // return before the closed-contract check.
            kpse()
                .and_then(|kpse| kpse.find(name, format))
                .and_then(|found| {
                    if readable_input(&found) {
                        let display = local_display(&found.to_string_lossy());
                        Some((found, display))
                    } else {
                        None
                    }
                })
        };
        // Experimental checkpoint resume restricts every resolver event to
        // the capsule's recorded lookup closure (including recorded absences).
        if !crate::checkpoint::checkpoint_host_lookup(
            format,
            name.as_bytes(),
            result.as_ref().map(|(path, _)| path.as_path()),
        ) {
            return None;
        }
        result
    }

    /// Byte-name lookup for `\pdfobj file`: the source renders a TeX token
    /// list into a string and passes those exact bytes to the file system.
    /// `\escapechar` and non-UTF-8 filename bytes must not be decoded through
    /// UTF-8 before the lookup.
    pub fn find_file_bytes(
        name: &[u8],
        format: pdflatex_rs_kpse::Format,
    ) -> Option<(PathBuf, String)> {
        #[cfg(unix)]
        {
            use std::os::unix::ffi::OsStrExt;
            // Keep configured search-path precedence for representable names.
            // Local suffix probing is only the byte-name fallback below.
            if let Ok(text) = std::str::from_utf8(name) {
                return Self::find_file(text, format);
            }
            let exact = Path::new(std::ffi::OsStr::from_bytes(name));
            if readable_input(exact) {
                let display = local_display(&exact.to_string_lossy());
                if !crate::checkpoint::checkpoint_host_lookup(format, name, Some(exact)) {
                    return None;
                }
                return Some((exact.to_path_buf(), display));
            }
            // Try the format's suffix spellings without decoding the name.
            // `Kpse::find` takes a lossy `String` view; using it for a
            // non-UTF-8 name can collide two distinct raw names (U+FFFD) and
            // select the wrong existing file.  A byte name that is not found
            // here is outside the current resolver's byte-search profile;
            // fail rather than select another file through lossy decoding.
            for variant in byte_name_variants(name, format) {
                let path = Path::new(std::ffi::OsStr::from_bytes(&variant));
                if readable_input(path) {
                    let display = local_display(&path.to_string_lossy());
                    if !crate::checkpoint::checkpoint_host_lookup(format, name, Some(path)) {
                        return None;
                    }
                    return Some((path.to_path_buf(), display));
                }
            }
            if !crate::checkpoint::checkpoint_host_lookup(format, name, None) {
                return None;
            }
            None
        }
        #[cfg(not(unix))]
        {
            Self::find_file(&String::from_utf8_lossy(name), format)
        }
    }

    /// `-translate-file`: resolve and read a `.tcx` (`readtcxfile`,
    /// `texmfmp.c`).  The file name is printed in the log before the first
    /// input line.  Without one, only `xprn`'s web2c defaults apply.
    pub fn set_translate_file(&mut self, name: &str) {
        let query = if name.rsplit('/').next().unwrap_or(name).contains('.') {
            name.to_string()
        } else {
            format!("{name}.tcx")
        };
        let Some((path, _)) = Host::find_file(&query, pdflatex_rs_kpse::Format::Web2c) else {
            // `readtcxfile` (texmfmp.c): a missing translation file is a
            // warning on the terminal only; TeX continues with identity maps.
            eprintln!("warning: Could not open char translation file `{query}'.");
            return;
        };
        self.translate_display = Some(path.to_string_lossy().into_owned());
        let data = std::fs::read(&path).unwrap_or_default();
        self.apply_translate_bytes(&data);
    }

    /// Session counterpart of [`Host::set_translate_file`]: resolution and
    /// the read go through the attempt view.
    pub(crate) fn set_translate_file_io(&mut self, name: &str) {
        let query = if name.rsplit('/').next().unwrap_or(name).contains('.') {
            name.to_string()
        } else {
            format!("{name}.tcx")
        };
        let Some((path, _)) = self.find_file_io(&query, pdflatex_rs_kpse::Format::Web2c) else {
            eprintln!("warning: Could not open char translation file `{query}'.");
            return;
        };
        self.translate_display = Some(path.to_string_lossy().into_owned());
        let data = self
            .read_file_io(&path, ReadMode::Whole)
            .unwrap_or_default();
        self.apply_translate_bytes(&data);
    }

    fn apply_translate_bytes(&mut self, data: &[u8]) {
        for (lineno, raw) in data.split(|&b| b == b'\n' || b == b'\r').enumerate() {
            let text = String::from_utf8_lossy(raw);
            let text = text.split('%').next().unwrap_or("");
            let mut nums = text.split_whitespace().filter_map(|t| {
                let t = t.trim();
                let v = if let Some(hex) = t.strip_prefix("0x").or_else(|| t.strip_prefix("0X")) {
                    u32::from_str_radix(hex, 16).ok()
                } else {
                    t.parse::<u32>().ok()
                };
                v.filter(|v| *v <= 255)
            });
            let Some(first) = nums.next() else { continue };
            let second = nums.next().unwrap_or(first);
            let printable = nums.next().map(|v| v != 0).unwrap_or(true);
            let _ = lineno;
            self.xord[first as usize] = second as u8;
            self.xprn[second as usize] = printable || (32..=126).contains(&second);
        }
    }

    /// `xord`: external input byte to TeX's internal code.
    pub fn translate_byte(&self, b: u8) -> u8 {
        self.xord[b as usize]
    }

    pub fn printable(&self, b: i32) -> bool {
        if !(0..256).contains(&b) {
            return false;
        }
        self.xprn[b as usize]
    }

    pub fn read_file_lines(&self, path: &Path) -> Vec<Vec<u8>> {
        let data = std::fs::read(path).unwrap_or_default();
        split_lines(&data, true, &self.xord)
    }

    /// Attempt/native source read seam.  It returns the exact rewritten bytes
    /// and the buffered physical lines; the session journal distinguishes the
    /// prefetched whole file from lines the scanner later consumes.
    pub(crate) fn read_file_lines_io(&mut self, path: &Path) -> (Vec<u8>, Vec<Vec<u8>>) {
        if self.attempt.is_some() {
            let xord = self.xord;
            return self
                .attempt
                .as_mut()
                .expect("checked")
                .layer
                .read_source_lines(path, &xord);
        }
        let data = std::fs::read(path).unwrap_or_default();
        let lines = split_lines(&data, true, &self.xord);
        (data, lines)
    }
}

/// `a_make_name_string`/`pack_file_name` display convention: a relative
/// path found in the current directory is shown as `./name`.
#[cfg(unix)]
pub(crate) fn byte_name_variants(name: &[u8], format: pdflatex_rs_kpse::Format) -> Vec<Vec<u8>> {
    let suffixes = format.suffixes();
    if suffixes
        .iter()
        .any(|suffix| name.ends_with(suffix.as_bytes()))
    {
        return Vec::new();
    }
    let mut out: Vec<Vec<u8>> = suffixes
        .iter()
        .map(|suffix| {
            let mut variant = name.to_vec();
            variant.extend_from_slice(suffix.as_bytes());
            variant
        })
        .collect();
    if !format.search_only_with_suffix() {
        out.push(name.to_vec());
    }
    out
}

pub(crate) fn local_display(name: &str) -> String {
    if name.starts_with('/') || name.starts_with("../") || name.starts_with("..\\") {
        return name.to_string();
    }
    let trimmed = name.strip_prefix("./").unwrap_or(name);
    format!("./{trimmed}")
}

/// Split a file into lines the way pdfTeX/Web2C `input_ln` (`texmfmp.c`) sees
/// it.  Lines end on `LF`, `CRLF`, or standalone `CR`, trailing ASCII spaces
/// are not part of a line (§31), and every remaining byte is mapped through the
/// translate table (`xord`).  The live checkpoint and session-edit profiles
/// reuse this exact split when deriving or validating a saved raw prefix.
pub(crate) fn split_lines(
    data: &[u8],
    empty_file_is_blank: bool,
    xord: &[u8; 256],
) -> Vec<Vec<u8>> {
    let identity = xord.iter().enumerate().all(|(idx, &b)| b as usize == idx);
    let mut lines = Vec::with_capacity((data.len() / 40).max(16));
    let mut i = 0usize;
    while i < data.len() {
        let rest = &data[i..];
        let (line_end, next_i) = match memchr::memchr2(b'\n', b'\r', rest) {
            Some(pos) => {
                let b = rest[pos];
                let mut advance = pos + 1;
                if b == b'\r' && advance < rest.len() && rest[advance] == b'\n' {
                    advance += 1;
                }
                (i + pos, i + advance)
            }
            None => (data.len(), data.len()),
        };
        let raw_line = &data[i..line_end];
        if identity {
            let mut len = raw_line.len();
            while len > 0 && raw_line[len - 1] == b' ' {
                len -= 1;
            }
            lines.push(raw_line[..len].to_vec());
        } else {
            let mut cur: Vec<u8> = raw_line.iter().map(|&b| xord[b as usize]).collect();
            while cur.last() == Some(&b' ') {
                cur.pop();
            }
            lines.push(cur);
        }
        i = next_i;
    }
    if lines.is_empty() && empty_file_is_blank {
        lines.push(Vec::new());
    }
    lines
}

/// Raw half-open prefix length ending immediately after the line terminator
/// (`LF`, `CRLF`, or standalone `CR`) of the one-based `lines`-th physical
/// line, matching [`split_lines`].  Returns `None` when `lines == 0` or the
/// `lines`-th physical line is unterminated.
pub(crate) fn raw_prefix_len(raw: &[u8], lines: usize) -> Option<usize> {
    if lines == 0 {
        return None;
    }
    let mut seen = 0usize;
    let mut i = 0usize;
    while i < raw.len() {
        let b = raw[i];
        if b == b'\n' {
            i += 1;
            seen += 1;
            if seen == lines {
                return Some(i);
            }
        } else if b == b'\r' {
            i += 1;
            if i < raw.len() && raw[i] == b'\n' {
                i += 1;
            }
            seen += 1;
            if seen == lines {
                return Some(i);
            }
        } else {
            i += 1;
        }
    }
    None
}

/// The C view of an environment value: bytes up to the first NUL.
pub(crate) fn c_string_bytes(bytes: &[u8]) -> &[u8] {
    let end = bytes
        .iter()
        .position(|&byte| byte == 0)
        .unwrap_or(bytes.len());
    &bytes[..end]
}

/// `strtoull(source_date_epoch, &endptr, 10)` followed by
/// `*endptr != '\0' || errno != 0` (`texmfmp.c:2448-2462`).
///
/// This intentionally is not `trim().parse()`.  C accepts leading
/// whitespace and a leading sign, requires every remaining byte to be a
/// digit through the NUL, and treats the empty string as a successful zero.
/// A missing conversion leaves `endptr` at the original pointer, so
/// whitespace-only (and `"+"`/`"-"`) values fail.  Out-of-range magnitudes
/// set `ERANGE` and fail even when the digit run ends at the NUL.  The
/// returned unsigned value is assigned to `time_t`; on the pinned 64-bit
/// target that is a wrapping two's-complement conversion, so `-1` and
/// `18446744073709551615` both denote the epoch one second before 1970.
pub(crate) fn parse_source_date_epoch(bytes: &[u8]) -> Result<i64, ()> {
    let bytes = c_string_bytes(bytes);
    if bytes.is_empty() {
        // `strtoull("")` performs no conversion and leaves `endptr` on the
        // terminating NUL, which the source accepts as zero.
        return Ok(0);
    }
    let mut i = 0;
    while i < bytes.len() && matches!(bytes[i], b' ' | b'\t' | b'\n' | 0x0b | 0x0c | b'\r') {
        i += 1;
    }
    let mut negative = false;
    if i < bytes.len() {
        match bytes[i] {
            b'+' => i += 1,
            b'-' => {
                negative = true;
                i += 1;
            }
            _ => {}
        }
    }
    let digit_start = i;
    let mut value: u64 = 0;
    let mut overflow = false;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        if !overflow {
            match value
                .checked_mul(10)
                .and_then(|v| v.checked_add((bytes[i] - b'0') as u64))
            {
                Some(next) => value = next,
                None => overflow = true,
            }
        }
        i += 1;
    }
    // No conversion: C stores the original pointer, which points at
    // whitespace or a sign, not at the terminating NUL.
    if i == digit_start {
        return Err(());
    }
    // `errno == ERANGE` or a trailing byte before the C terminator.
    if overflow || i != bytes.len() {
        return Err(());
    }
    let value = if negative {
        value.wrapping_neg()
    } else {
        value
    };
    Ok(value as i64)
}

/// `gmtime`/`localtime` broken-down time (`get_date_and_time`, texmfmp.c).
/// `utc` selects `gmtime`, which is used when `FORCE_SOURCE_DATE=1`.
fn broken_down_time(secs: i64, utc: bool) -> libc::tm {
    let t = secs as libc::time_t;
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    unsafe {
        if utc {
            libc::gmtime_r(&t, &mut tm);
        } else {
            libc::localtime_r(&t, &mut tm);
        }
    }
    tm
}

fn kpse() -> Option<&'static pdflatex_rs_kpse::Kpse> {
    static KPSE: OnceLock<Option<pdflatex_rs_kpse::Kpse>> = OnceLock::new();
    KPSE.get_or_init(|| {
        let selfdir = std::env::var_os("PDFLATEX_RS_TINYTEX_BIN")
            .or_else(|| std::env::var_os("LRS_TINYTEX_BIN"))
            .map(PathBuf::from)
            .or_else(pdflatex_rs_kpse::default_selfdir)?;
        pdflatex_rs_kpse::Kpse::new(program_name(), selfdir).ok()
    })
    .as_ref()
}

#[cfg(test)]
mod tests {
    use super::{Host, StartupError};

    #[test]
    fn startup_diagnostic_preserves_raw_environment_bytes() {
        let error = StartupError::InvalidSourceDateEpoch {
            value: b"1\xff".to_vec(),
        };
        assert_eq!(
            error.diagnostic(),
            b"pdftex: fatal: invalid epoch-seconds-timezone value for environment \
              variable $SOURCE_DATE_EPOCH: 1\xff.\n"
        );
        // `%s` stops at the first NUL, exactly as the C diagnostic does.
        let error = StartupError::InvalidSourceDateEpoch {
            value: b"1\0ignored".to_vec(),
        };
        assert!(error.diagnostic().ends_with(b"$SOURCE_DATE_EPOCH: 1.\n"));
    }

    #[test]
    fn source_date_epoch_uses_c_strtoull_not_trim_parse() {
        // Empty is a present zero; absent is handled by the caller.
        assert_eq!(super::parse_source_date_epoch(b""), Ok(0));
        assert_eq!(super::parse_source_date_epoch(b"0"), Ok(0));
        assert_eq!(super::parse_source_date_epoch(b" 1"), Ok(1));
        assert_eq!(super::parse_source_date_epoch(b"\t\r\n\x0b\x0c1"), Ok(1));
        assert_eq!(super::parse_source_date_epoch(b"+1"), Ok(1));
        assert_eq!(super::parse_source_date_epoch(b"01"), Ok(1));
        // `strtoull` negates an unsigned magnitude modulo 2^64; the
        // subsequent `time_t` assignment on the pinned target is signed.
        assert_eq!(super::parse_source_date_epoch(b"-1"), Ok(-1));
        assert_eq!(super::parse_source_date_epoch(b"-0"), Ok(0));
        assert_eq!(
            super::parse_source_date_epoch(b"18446744073709551615"),
            Ok(-1)
        );
        assert_eq!(
            super::parse_source_date_epoch(b"-18446744073709551615"),
            Ok(1)
        );
        // A C string stops at NUL; the OS cannot create such an environment
        // value, but the conversion itself still follows the source routine.
        assert_eq!(super::parse_source_date_epoch(b"12\0junk"), Ok(12));

        for invalid in [
            b" ".as_slice(),
            b"  ",
            b"\t",
            b"1 ",
            b"1x",
            b"abc",
            b"+",
            b"-",
            b"18446744073709551616",
            b"-18446744073709551616",
            b"999999999999999999999999999999999",
        ] {
            assert_eq!(
                super::parse_source_date_epoch(invalid),
                Err(()),
                "{invalid:?} must be the source ERANGE/trailing-character fatal"
            );
        }
    }

    #[test]
    fn utc_breakdown_matches_get_date_and_time() {
        // 2009-02-13 23:31:30 UTC, the clock FORCE_SOURCE_DATE fixes.
        let tm = super::broken_down_time(1_234_567_890, true);
        assert_eq!(
            (tm.tm_year + 1900, tm.tm_mon + 1, tm.tm_mday),
            (2009, 2, 13)
        );
        assert_eq!((tm.tm_hour, tm.tm_min, tm.tm_sec), (23, 31, 30));
    }

    #[test]
    fn finds_files_through_the_native_resolver() {
        if pdflatex_rs_kpse::default_selfdir().is_none() {
            return;
        }
        let (path, display) = Host::find_file("latex.ltx", pdflatex_rs_kpse::Format::Tex)
            .expect("latex.ltx in the TeX tree");
        assert!(path.ends_with("latex.ltx"));
        assert!(display.ends_with("latex.ltx"));
        let (_, display) =
            Host::find_file("article.cls", pdflatex_rs_kpse::Format::Tex).expect("article.cls");
        assert!(display.ends_with("article.cls"));
        let (path, _) =
            Host::find_file("cmr10.tfm", pdflatex_rs_kpse::Format::Tfm).expect("cmr10.tfm");
        assert!(path.ends_with("cmr10.tfm"));
    }

    #[test]
    fn split_lines_handles_cr_lf_crlf_mixed_and_eof() {
        let id: [u8; 256] = std::array::from_fn(|i| i as u8);
        let split = |raw: &[u8], empty_blank: bool| super::split_lines(raw, empty_blank, &id);

        assert_eq!(split(b"", true), vec![Vec::<u8>::new()]);
        assert_eq!(split(b"", false), Vec::<Vec<u8>>::new());
        assert_eq!(split(b"\r", false), vec![Vec::<u8>::new()]);
        assert_eq!(split(b"\n", false), vec![Vec::<u8>::new()]);
        assert_eq!(split(b"\r\n", false), vec![Vec::<u8>::new()]);
        assert_eq!(split(b"\r\r", false), vec![vec![], vec![]]);
        assert_eq!(split(b"\n\r", false), vec![vec![], vec![]]);
        assert_eq!(split(b"\r\n\r", false), vec![vec![], vec![]]);
        assert_eq!(split(b"a\rb\rc\r", false), vec![b"a".to_vec(), b"b".to_vec(), b"c".to_vec()]);
        assert_eq!(split(b"a\rb\rc", false), vec![b"a".to_vec(), b"b".to_vec(), b"c".to_vec()]);
        assert_eq!(
            split(b"a\rb\r\nc\nd\n\re", false),
            vec![b"a".to_vec(), b"b".to_vec(), b"c".to_vec(), b"d".to_vec(), vec![], b"e".to_vec()]
        );
        assert_eq!(
            split(b"a \rb  \r\nc \nd\t\r", false),
            vec![b"a".to_vec(), b"b".to_vec(), b"c".to_vec(), b"d\t".to_vec()]
        );
        assert_eq!(split(b"a\r\r\n", false), vec![b"a".to_vec(), vec![]]);
        assert_eq!(split(b"a\r \n", false), vec![b"a".to_vec(), vec![]]);
        assert_eq!(split(b"   ", false), vec![Vec::<u8>::new()]);
        assert_eq!(split(b"   \r", false), vec![Vec::<u8>::new()]);
        assert_eq!(split(b"  \r  ", false), vec![vec![], vec![]]);
    }

    #[test]
    fn raw_prefix_len_matches_split_lines_for_cr_lf_crlf_and_mixed() {
        let id: [u8; 256] = std::array::from_fn(|i| i as u8);
        assert_eq!(super::raw_prefix_len(b"a\rb\r", 0), None);
        assert_eq!(super::raw_prefix_len(b"a\rb\r", 1), Some(2));
        assert_eq!(super::raw_prefix_len(b"a\rb\r", 2), Some(4));
        assert_eq!(super::raw_prefix_len(b"a\rb\r", 3), None);
        assert_eq!(super::raw_prefix_len(b"a\rb", 1), Some(2));
        assert_eq!(super::raw_prefix_len(b"a\rb", 2), None);
        assert_eq!(super::raw_prefix_len(b"a\r\nb\nc\r", 1), Some(3));
        assert_eq!(super::raw_prefix_len(b"a\r\nb\nc\r", 2), Some(5));
        assert_eq!(super::raw_prefix_len(b"a\r\nb\nc\r", 3), Some(7));
        assert_eq!(super::raw_prefix_len(b"a\n\rb", 1), Some(2));
        assert_eq!(super::raw_prefix_len(b"a\n\rb", 2), Some(3));
        assert_eq!(super::raw_prefix_len(b"a\r\r\nb", 1), Some(2));
        assert_eq!(super::raw_prefix_len(b"a\r\r\nb", 2), Some(4));

        // A CR-terminated prefix followed by an inserted LF mutates the
        // line terminator from CR to CRLF, shifting the full-file boundary.
        let cr_only = b"line1\rline2\r";
        let prefix_len = super::raw_prefix_len(cr_only, 1).expect("line 1");
        assert_eq!(&cr_only[..prefix_len], b"line1\r");
        let mutated_to_crlf = b"line1\r\nline2\r";
        assert_eq!(&mutated_to_crlf[..prefix_len], b"line1\r");
        assert_eq!(super::raw_prefix_len(&mutated_to_crlf[..prefix_len], 1), Some(prefix_len));
        assert_eq!(super::raw_prefix_len(mutated_to_crlf, 1), Some(prefix_len + 1));
        assert_eq!(super::split_lines(cr_only, true, &id).len(), 2);
        assert_eq!(super::split_lines(mutated_to_crlf, true, &id).len(), 2);
    }

    #[test]
    fn vm_reads_cr_only_and_mixed_input_and_openin_lines() {
        let dir = std::env::temp_dir().join(format!(
            "lrs-cr-line-endings-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).expect("scratch dir");
        let sub = dir.join("sub.tex");
        std::fs::write(
            &sub,
            b"% comment 1\r\\report\r% comment 2\r\n\\report\n\r\\report\r\\report",
        )
        .expect("sub.tex");
        let data = dir.join("data.txt");
        std::fs::write(&data, b"a \rb\r\nc\nd\n\re").expect("data.txt");
        let main = dir.join("main.tex");
        std::fs::write(
            &main,
            format!(
                "\\catcode`\\{{=1\\catcode`\\}}=2\\catcode`\\#=6\\catcode`\\%=14\r\
                 \\def\\report{{\\immediate\\write16{{AT:\\the\\inputlineno}}}}\r\
                 \\input {}\r\
                 \\openin0={}\r\
                 \\def\\rd{{\\ifeof0\\else\\readline0 to\\l\\immediate\\write16{{RD:[\\l]}}\\expandafter\\rd\\fi}}\r\
                 \\rd\\closein0\r\
                 \\end\r",
                sub.display(),
                data.display(),
            )
            .as_bytes(),
        )
        .expect("main.tex");

        let mut vm = crate::Vm::new(crate::cmd::NONSTOP_MODE, true).expect("vm");
        vm.ini = true;
        vm.job_name = dir.join("main").to_string_lossy().into_owned();
        let main_arg = main.to_string_lossy().into_owned();
        vm.run(&main_arg);
        assert!(!vm.exit_failure(), "CR-only main.tex must compile cleanly");
        let log = std::fs::read_to_string(dir.join("main.log")).expect("main.log");
        let ats: Vec<&str> = log.lines().filter(|l| l.starts_with("AT:")).collect();
        assert_eq!(ats, vec!["AT:2", "AT:4", "AT:6", "AT:7"]);
        let rds: Vec<&str> = log.lines().filter(|l| l.starts_with("RD:")).collect();
        assert_eq!(
            rds,
            vec![
                "RD:[a^^M]",
                "RD:[b^^M]",
                "RD:[c^^M]",
                "RD:[d^^M]",
                "RD:[^^M]",
                "RD:[e^^M]",
                "RD:[^^M]",
            ]
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}

// Match kpathsea's readability check without opening a device or FIFO.
pub(crate) fn readable_input(path: &Path) -> bool {
    let Ok(meta) = std::fs::metadata(path) else {
        return false;
    };
    if meta.is_dir() {
        return false;
    }
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt;
        let Ok(name) = std::ffi::CString::new(path.as_os_str().as_bytes()) else {
            return false;
        };
        // SAFETY: name is NUL-terminated and access does not retain its pointer.
        unsafe { libc::access(name.as_ptr(), libc::R_OK) == 0 }
    }
    #[cfg(not(unix))]
    {
        File::open(path).is_ok()
    }
}
