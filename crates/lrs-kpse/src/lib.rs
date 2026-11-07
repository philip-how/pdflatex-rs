//! A pure-Rust, kpathsea-compatible resolver for TeX files.
//!
//! The resolver reads the `texmf.cnf` chain and `ls-R` databases, applies
//! kpathsea's search-path expansion and per-format lookup rules, and never
//! runs a subprocess.  Behaviour is checked against `kpsewhich` by the
//! committed `tests/oracle.tsv` differential test.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

mod config;
mod db;
mod format;
mod search;

pub use format::Format;
use search::DiskEntry;

#[derive(Debug)]
pub enum Error {
    Io(std::io::Error),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Io(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for Error {}

/// A kpathsea-compatible resolver instance.
pub struct Kpse {
    pub(crate) cfg: config::Config,
    pub(crate) dbs: Vec<db::Db>,
    pub(crate) try_std_extension_first: bool,
    pub(crate) casefold: bool,
    pub(crate) elements_cache: Mutex<HashMap<Format, Arc<Vec<String>>>>,
    pub(crate) db_scan_cache: Mutex<HashMap<(usize, String), Arc<Vec<String>>>>,
    pub(crate) disk_scan_cache: Mutex<HashMap<String, Arc<Vec<PathBuf>>>>,
    pub(crate) listings: Mutex<HashMap<PathBuf, Arc<Vec<DiskEntry>>>>,
}

impl Kpse {
    /// Build a resolver emulating `progname`, with the TeX installation's
    /// binary directory supplied by the caller (for the `SELFAUTO*`
    /// variables and the compile-time `TEXMFCNF` search path).
    pub fn new(progname: &str, selfdir: impl AsRef<Path>) -> Result<Kpse, Error> {
        let env: Vec<(String, String)> = std::env::vars().collect();
        Kpse::with_env(progname, selfdir, env)
    }

    /// Like [`Kpse::new`] but with an explicit environment, used by the
    /// oracle test so external `TEXINPUTS`-style variables cannot change
    /// the answers.
    pub fn with_env(
        progname: &str,
        selfdir: impl AsRef<Path>,
        env: impl IntoIterator<Item = (String, String)>,
    ) -> Result<Kpse, Error> {
        let env: HashMap<String, String> = env.into_iter().collect();
        let engine = progname.rsplit('/').next().unwrap_or(progname).to_string();
        let cfg = config::Config::load(progname, &engine, selfdir.as_ref(), env);

        let try_std_extension_first = cfg
            .var_value("try_std_extension_first")
            .as_deref()
            .and_then(search::parse_bool)
            .unwrap_or(true);
        let casefold = cfg
            .var_value("texmf_casefold_search")
            .as_deref()
            .and_then(search::parse_bool)
            .unwrap_or(true);

        let mut dbs = Vec::new();
        let mut seen = HashSet::new();
        let chain = cfg.var_chain("TEXMFDBS", true);
        if !chain.is_empty() {
            for element in cfg.expand_path_string(&chain[0], &chain[1..]) {
                let dir = element.strip_prefix("!!").unwrap_or(&element);
                if dir.is_empty() || !seen.insert(dir.to_string()) {
                    continue;
                }
                if let Some(db) = db::Db::load(Path::new(dir)) {
                    dbs.push(db);
                }
            }
        }

        Ok(Kpse {
            cfg,
            dbs,
            try_std_extension_first,
            casefold,
            elements_cache: Mutex::new(HashMap::new()),
            db_scan_cache: Mutex::new(HashMap::new()),
            disk_scan_cache: Mutex::new(HashMap::new()),
            listings: Mutex::new(HashMap::new()),
        })
    }

    /// Find `name` as `format`, applying the format's suffix rules.  An
    /// absolute or explicitly relative name bypasses the search path but,
    /// like kpathsea, still gets the format's suffixes tried.
    pub fn find(&self, name: impl AsRef<[u8]>, format: Format) -> Option<PathBuf> {
        let name = String::from_utf8_lossy(name.as_ref());
        if name.is_empty() {
            return None;
        }
        if format == Format::Pk {
            return self.find_glyph(&name);
        }
        let variants = format.variants(&name, self.try_std_extension_first);
        if is_explicit(&name) {
            for variant in &variants {
                let path = Path::new(variant);
                if path.is_file() {
                    return Some(path.to_path_buf());
                }
            }
            if self.casefold {
                for variant in &variants {
                    if let Some(found) = self.casefold_path(Path::new(variant)) {
                        return Some(found);
                    }
                }
            }
            return None;
        }
        if let Some(found) = self.search(&name, format, &variants, false) {
            return Some(found);
        }
        if self.casefold {
            if let Some(found) = self.search(&name, format, &variants, true) {
                return Some(found);
            }
        }
        None
    }

    /// The value of a texmf.cnf/environment variable after variable
    /// expansion, matching `kpsewhich --var-value=NAME`.
    pub fn var_value(&self, name: &str) -> Option<String> {
        self.cfg.var_value(name)
    }

    /// The configuration files actually read, in search order.
    pub fn config_files(&self) -> &[PathBuf] {
        &self.cfg.cnf_files
    }
}

fn is_explicit(name: &str) -> bool {
    name.starts_with('/') || name.starts_with("./") || name.starts_with("../")
}

/// The default TinyTeX binary directory for this machine, falling back to
/// the running executable's directory.
pub fn default_selfdir() -> Option<PathBuf> {
    if let Some(home) = std::env::var_os("HOME") {
        let candidate = PathBuf::from(home).join(".TinyTeX/bin/x86_64-linux");
        if candidate.is_dir() {
            return Some(candidate);
        }
    }
    std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(Path::to_path_buf))
}
