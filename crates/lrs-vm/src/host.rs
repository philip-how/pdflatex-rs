//! Host services: terminal, log file, other open files, kpathsea lookup and
//! the clock.  None of this belongs in the serializable interpreter state.
//!
//! Output is buffered in memory and flushed at shutdown, so the interpreter
//! never interleaves host I/O with state updates.

use std::collections::HashMap;
use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;

pub struct Host {
    pub term: Vec<u8>,
    pub log: Vec<u8>,
    pub log_file: Option<File>,
    /// Output streams opened with `\openout` (stream numbers 0..=17).
    pub open_out: HashMap<u8, File>,
    /// Buffered input streams opened with `\openin`.
    pub open_in: HashMap<u8, Vec<u8>>,
    pub year: i32,
    pub month: i32,
    pub day: i32,
    pub time: i32,
    pub max_print_line: Option<usize>,
}

impl Host {
    pub fn new() -> Host {
        let mut host = Host {
            term: Vec::new(),
            log: Vec::new(),
            log_file: None,
            open_out: HashMap::new(),
            open_in: HashMap::new(),
            year: 0,
            month: 0,
            day: 0,
            time: 0,
            max_print_line: None,
        };
        if let Ok(out) = Command::new("date").arg("+%Y %m %d %H %M").output() {
            if out.status.success() {
                if let Ok(s) = String::from_utf8(out.stdout) {
                    let parts: Vec<i32> = s
                        .split_whitespace()
                        .filter_map(|x| x.parse().ok())
                        .collect();
                    if parts.len() == 5 {
                        host.year = parts[0];
                        host.month = parts[1];
                        host.day = parts[2];
                        host.time = parts[3] * 60 + parts[4];
                    }
                }
            }
        }
        let mut max_print_line = None;
        if let Ok(out) = Command::new("kpsewhich")
            .arg("--var-value=max_print_line")
            .output()
        {
            if out.status.success() {
                if let Ok(s) = String::from_utf8(out.stdout) {
                    if let Ok(n) = s.trim().parse::<usize>() {
                        if n > 0 {
                            max_print_line = Some(n);
                        }
                    }
                }
            }
        }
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

    #[inline]
    pub fn write_term(&mut self, bytes: &[u8]) {
        self.term.extend_from_slice(bytes);
    }

    #[inline]
    pub fn write_log(&mut self, bytes: &[u8]) {
        self.log.extend_from_slice(bytes);
    }

    pub fn open_log(&mut self, name: &str) -> std::io::Result<()> {
        self.log_file = Some(File::create(name)?);
        Ok(())
    }

    pub fn flush_log(&mut self) {
        if let Some(f) = self.log_file.as_mut() {
            let _ = f.write_all(&self.log);
            let _ = f.flush();
        }
    }

    pub fn flush_term(&mut self) {
        let mut out = std::io::stdout();
        let _ = out.write_all(&self.term);
        let _ = out.flush();
    }

    // §315-320: file lookup.  TeX searches the current directory first,
    // then the kpathsea tree; the latter is resolved in-process.
    pub fn find_file(name: &str) -> Option<(PathBuf, String)> {
        let p = Path::new(name);
        if p.is_file() {
            let display = if p.components().count() == 1 {
                format!("./{name}")
            } else {
                name.to_string()
            };
            return Some((p.to_path_buf(), display));
        }
        let found = kpse()?.find(name, lrs_kpse::Format::Tex)?;
        let display = found.to_string_lossy().into_owned();
        Some((found, display))
    }

    pub fn read_file_lines(path: &Path) -> Vec<Vec<u8>> {
        let data = std::fs::read(path).unwrap_or_default();
        let mut lines = Vec::new();
        let mut cur = Vec::new();
        for &b in &data {
            if b == b'\n' {
                if cur.last() == Some(&b'\r') {
                    cur.pop();
                }
                lines.push(std::mem::take(&mut cur));
            } else {
                cur.push(b);
            }
        }
        if !cur.is_empty() {
            lines.push(cur);
        }
        if lines.is_empty() {
            lines.push(Vec::new());
        }
        // §31: trailing blanks are not part of an input line.
        for line in &mut lines {
            while line.last() == Some(&b' ') {
                line.pop();
            }
        }
        lines
    }
}

fn kpse() -> Option<&'static lrs_kpse::Kpse> {
    static KPSE: OnceLock<Option<lrs_kpse::Kpse>> = OnceLock::new();
    KPSE.get_or_init(|| {
        let selfdir = std::env::var_os("LRS_TINYTEX_BIN")
            .map(PathBuf::from)
            .or_else(lrs_kpse::default_selfdir)?;
        lrs_kpse::Kpse::new("pdftex", selfdir).ok()
    })
    .as_ref()
}

#[cfg(test)]
mod tests {
    use super::Host;

    #[test]
    fn finds_files_through_the_native_resolver() {
        if lrs_kpse::default_selfdir().is_none() {
            return;
        }
        let (path, display) = Host::find_file("latex.ltx").expect("latex.ltx in the TeX tree");
        assert!(path.ends_with("latex.ltx"));
        assert!(display.ends_with("latex.ltx"));
        let (_, display) = Host::find_file("article.cls").expect("article.cls");
        assert!(display.ends_with("article.cls"));
    }
}
