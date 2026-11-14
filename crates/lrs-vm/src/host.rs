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

pub struct ReadStream {
    pub lines: Vec<Vec<u8>>,
    pub next: usize,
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
}

impl Host {
    pub fn new() -> Result<Host, StartupError> {
        let (start_secs, start_micros) = Self::now_parts();
        let source_date_epoch = Self::read_source_date_epoch()?;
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
        };
        // §134: `\year`, `\month`, `\day` and `\time` come from the start
        // time.  `get_date_and_time` (texmfmp.c) uses `gmtime` only when
        // `FORCE_SOURCE_DATE=1` (and then `SOURCE_DATE_EPOCH` fixes the
        // clock); otherwise it uses the current time broken down with
        // `localtime`, so the source epoch alone does not change them.
        let force = Self::force_source_date();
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
        if let Ok(s) = std::env::var("LRS_MAX_PRINT_LINE") {
            if let Ok(n) = s.trim().parse::<usize>() {
                if n > 0 {
                    max_print_line = Some(n);
                }
            }
        }
        host.max_print_line = max_print_line;
        Ok(host)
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
        matches!(std::env::var("FORCE_SOURCE_DATE").ok().as_deref(), Some("1"))
    }

    /// The warning belongs to each interpreter date-initialization site,
    /// not boolean queries or scratch hosts used to rebuild format handlers.
    pub(crate) fn warn_force_source_date() {
        let Some(value) = std::env::var_os("FORCE_SOURCE_DATE") else {
            return;
        };
        let bytes = c_string_bytes(value.as_bytes());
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
        let _ = self.term.write_all(bytes);
    }

    #[inline]
    pub fn write_log(&mut self, bytes: &[u8]) {
        if let Some(f) = self.log_file.as_mut() {
            let _ = f.write_all(bytes);
        }
    }

    pub fn open_log(&mut self, name: &str) -> std::io::Result<()> {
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
        if let Some(f) = self.log_file.as_mut() {
            let _ = f.flush();
        }
    }

    pub fn flush_term(&mut self) {
        let _ = self.term.flush();
    }

    /// `\openin` (§1275): read the whole file now and feed it line by line.
    pub fn open_in_file(&mut self, stream: u8, path: &Path) -> bool {
        let Ok(data) = std::fs::read(path) else {
            return false;
        };
        let lines = split_lines(&data, false, &self.xord);
        self.open_in.insert(stream, ReadStream { lines, next: 0 });
        true
    }

    /// One line for `\read`, without TeX's synthetic empty line at EOF.
    pub fn next_in_line(&mut self, stream: u8) -> Option<Vec<u8>> {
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
        self.open_in.remove(&stream);
    }

    /// `\openout` (§1370-1374): create a text output stream.
    pub fn open_out_file(&mut self, stream: u8, name: &str) -> std::io::Result<()> {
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
        if let Some(f) = self.open_out.get_mut(&stream) {
            let _ = f.write_all(bytes);
        }
    }

    pub fn is_out_open(&self, stream: u8) -> bool {
        self.open_out.contains_key(&stream)
    }

    pub fn close_out(&mut self, stream: u8) {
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
        for file in self.open_out.values_mut() {
            let _ = file.flush();
        }
    }

    /// Format snapshots are host files too, so `dump.rs` goes through here.
    pub fn write_binary(&self, name: &str, bytes: &[u8]) -> std::io::Result<()> {
        std::fs::write(name, bytes)
    }

    pub fn read_binary(&self, path: &Path) -> std::io::Result<Vec<u8>> {
        std::fs::read(path)
    }

    // §315-320: file lookup.  TeX searches the current directory first,
    // then the kpathsea tree; the latter is resolved in-process, with the
    // format deciding the search path and default suffixes.
    pub fn find_file(name: &str, format: lrs_kpse::Format) -> Option<(PathBuf, String)> {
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
    pub fn find_file_bytes(name: &[u8], format: lrs_kpse::Format) -> Option<(PathBuf, String)> {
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
        let Some((path, _)) = Host::find_file(&query, lrs_kpse::Format::Web2c) else {
            // `readtcxfile` (texmfmp.c): a missing translation file is a
            // warning on the terminal only; TeX continues with identity maps.
            eprintln!("warning: Could not open char translation file `{query}'.");
            return;
        };
        self.translate_display = Some(path.to_string_lossy().into_owned());
        let data = std::fs::read(&path).unwrap_or_default();
        for (lineno, raw) in data.split(|&b| b == b'\n').enumerate() {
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

    /// Same read/translation seam as [`read_file_lines`], also returning the
    /// exact raw bytes that were read.  Used only by the crate-private V8
    /// main-aux input-baseline tracking; ordinary input never calls it.
    pub(crate) fn read_file_lines_with_bytes(&self, path: &Path) -> (Vec<u8>, Vec<Vec<u8>>) {
        let data = std::fs::read(path).unwrap_or_default();
        let lines = split_lines(&data, true, &self.xord);
        (data, lines)
    }
}

/// `a_make_name_string`/`pack_file_name` display convention: a relative
/// path found in the current directory is shown as `./name`.
#[cfg(unix)]
fn byte_name_variants(name: &[u8], format: lrs_kpse::Format) -> Vec<Vec<u8>> {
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

fn local_display(name: &str) -> String {
    if name.starts_with('/') || name.starts_with("../") || name.starts_with("..\\") {
        return name.to_string();
    }
    let trimmed = name.strip_prefix("./").unwrap_or(name);
    format!("./{trimmed}")
}

/// Split a file into lines the way `input_ln` sees it.  CR before LF is
/// dropped, trailing blanks are not part of a line (§31), and every byte is
/// mapped through the translate table (`xord`).  The live checkpoint profile
/// reuses this exact split when it derives or validates a saved raw prefix.
pub(crate) fn split_lines(data: &[u8], empty_file_is_blank: bool, xord: &[u8; 256]) -> Vec<Vec<u8>> {
    let mut lines = Vec::new();
    let mut cur = Vec::new();
    for &b in data {
        if b == b'\n' {
            if cur.last() == Some(&b'\r') {
                cur.pop();
            }
            lines.push(std::mem::take(&mut cur));
        } else {
            cur.push(xord[b as usize]);
        }
    }
    if !cur.is_empty() {
        lines.push(cur);
    }
    if lines.is_empty() && empty_file_is_blank {
        lines.push(Vec::new());
    }
    for line in &mut lines {
        while line.last() == Some(&b' ') {
            line.pop();
        }
    }
    lines
}

/// The C view of an environment value: bytes up to the first NUL.
fn c_string_bytes(bytes: &[u8]) -> &[u8] {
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
fn parse_source_date_epoch(bytes: &[u8]) -> Result<i64, ()> {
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

fn kpse() -> Option<&'static lrs_kpse::Kpse> {
    static KPSE: OnceLock<Option<lrs_kpse::Kpse>> = OnceLock::new();
    KPSE.get_or_init(|| {
        let selfdir = std::env::var_os("LRS_TINYTEX_BIN")
            .map(PathBuf::from)
            .or_else(lrs_kpse::default_selfdir)?;
        lrs_kpse::Kpse::new(program_name(), selfdir).ok()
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
        assert!(error
            .diagnostic()
            .ends_with(b"$SOURCE_DATE_EPOCH: 1.\n"));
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
        if lrs_kpse::default_selfdir().is_none() {
            return;
        }
        let (path, display) =
            Host::find_file("latex.ltx", lrs_kpse::Format::Tex).expect("latex.ltx in the TeX tree");
        assert!(path.ends_with("latex.ltx"));
        assert!(display.ends_with("latex.ltx"));
        let (_, display) =
            Host::find_file("article.cls", lrs_kpse::Format::Tex).expect("article.cls");
        assert!(display.ends_with("article.cls"));
        let (path, _) = Host::find_file("cmr10.tfm", lrs_kpse::Format::Tfm).expect("cmr10.tfm");
        assert!(path.ends_with("cmr10.tfm"));
    }
}

// Match kpathsea's readability check without opening a device or FIFO.
fn readable_input(path: &Path) -> bool {
    if path.is_dir() {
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
