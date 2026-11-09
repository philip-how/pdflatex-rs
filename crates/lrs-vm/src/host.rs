//! Host services: terminal, log file, other open files, kpathsea lookup and
//! the clock.  None of this belongs in the serializable interpreter state.
//!
//! Output goes through bounded `BufWriter`s and is flushed at the points
//! where tex.web calls `update_terminal` (startup, errors, terminal input),
//! so a huge transcript streams to disk instead of accumulating in memory.

use std::collections::HashMap;
use std::fs::File;
use std::io::{BufWriter, Stdout, Write};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::{SystemTime, UNIX_EPOCH};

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
    pub fn new() -> Host {
        let (start_secs, start_micros) = Self::now_parts();
        let source_date_epoch = Self::read_source_date_epoch();
        let mut host = Host {
            term: BufWriter::new(std::io::stdout()),
            log_file: None,
            open_out: HashMap::new(),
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
        host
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

    fn read_source_date_epoch() -> Option<i64> {
        std::env::var("SOURCE_DATE_EPOCH")
            .ok()
            .and_then(|v| v.trim().parse::<i64>().ok())
    }

    /// `FORCE_SOURCE_DATE` from the environment (`texmfmp.c`).
    pub fn force_source_date() -> bool {
        matches!(std::env::var("FORCE_SOURCE_DATE").ok().as_deref(), Some("1"))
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
        let file = BufWriter::new(File::create(name)?);
        self.open_out.insert(stream, file);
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
        if readable_input(p) {
            let display = local_display(name);
            return Some((p.to_path_buf(), display));
        }
        let found = kpse()?.find(name, format)?;
        if !readable_input(&found) {
            return None;
        }
        let display = local_display(&found.to_string_lossy());
        Some((found, display))
    }

    /// Byte-name lookup for `\pdfobj file`: the source renders a TeX token
    /// list into a string and passes those exact bytes to the file system.
    /// `\escapechar` and non-UTF-8 filename bytes must not be decoded through
    /// UTF-8 before the lookup.
    pub fn find_file_bytes(name: &[u8], format: lrs_kpse::Format) -> Option<(PathBuf, String)> {
        #[cfg(unix)]
        {
            use std::os::unix::ffi::OsStrExt;
            let p = Path::new(std::ffi::OsStr::from_bytes(name));
            if readable_input(p) {
                let display = local_display(&p.to_string_lossy());
                return Some((p.to_path_buf(), display));
            }
            let found = kpse()?.find(name, format)?;
            if !readable_input(&found) {
                return None;
            }
            let display = local_display(&found.to_string_lossy());
            Some((found, display))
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
}

/// `a_make_name_string`/`pack_file_name` display convention: a relative
/// path found in the current directory is shown as `./name`.
fn local_display(name: &str) -> String {
    if name.starts_with('/') || name.starts_with("../") || name.starts_with("..\\") {
        return name.to_string();
    }
    let trimmed = name.strip_prefix("./").unwrap_or(name);
    format!("./{trimmed}")
}

/// Split a file into lines the way `input_ln` sees it.  CR before LF is
/// dropped, trailing blanks are not part of a line (§31), and every byte is
/// mapped through the translate table (`xord`).
fn split_lines(data: &[u8], empty_file_is_blank: bool, xord: &[u8; 256]) -> Vec<Vec<u8>> {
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
    use super::Host;

    #[test]
    fn utc_breakdown_matches_get_date_and_time() {
        // 2009-02-13 23:31:30 UTC, the clock FORCE_SOURCE_DATE fixes.
        let tm = super::broken_down_time(1_234_567_890, true);
        assert_eq!((tm.tm_year + 1900, tm.tm_mon + 1, tm.tm_mday), (2009, 2, 13));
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
