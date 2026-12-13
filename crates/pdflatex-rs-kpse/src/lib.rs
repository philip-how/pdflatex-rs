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
use search::{DiskListing, DiskTree, DiskTreeKey, ParsedElement};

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

/// Where a successful lookup was found.  The distinction is evidence for the
/// session journal; ordinary callers use [`Kpse::find`] and do not care.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SearchOrigin {
    /// An explicitly named path (absolute, `./` or `../`).
    Direct,
    /// A loaded `ls-R` database.
    Database,
    /// A directory walk.
    Disk,
}

/// A kpathsea-compatible resolver instance.
pub struct Kpse {
    pub(crate) cfg: Arc<config::Config>,
    pub(crate) dbs: Arc<Vec<db::Db>>,
    pub(crate) try_std_extension_first: bool,
    pub(crate) casefold: bool,
    /// Bound directory for relative search elements and explicit relative
    /// names.  `None` keeps the historical process-cwd behaviour.
    pub(crate) cwd: Option<PathBuf>,
    pub(crate) elements_cache: Arc<Mutex<HashMap<Format, Arc<Vec<String>>>>>,
    pub(crate) parsed_elements_cache: Arc<Mutex<HashMap<Format, Arc<Vec<ParsedElement>>>>>,
    pub(crate) disk_scan_cache: Mutex<HashMap<DiskTreeKey, Arc<DiskTree>>>,
    pub(crate) listings: Mutex<HashMap<PathBuf, Arc<DiskListing>>>,
    /// Only true on single-pass read-only validation views created by
    /// [`Kpse::fresh_readonly_validation_view`], where directory contents are
    /// snapshotted once per validation pass.
    pub(crate) snapshot_disk_listings: bool,
    /// Whether immutable source bytes were retained at load time.
    pub(crate) tracked_sources: bool,
    /// Every database root that was considered, and whether `ls-R` loaded.
    pub(crate) db_candidates: Vec<(PathBuf, bool)>,
}

/// One configuration file and the exact bytes that were parsed.
#[derive(Clone, Debug)]
pub struct KpseSourceFile {
    pub path: PathBuf,
    pub bytes: Option<Arc<[u8]>>,
}

/// One `ls-R` database root and the exact files that were parsed.  `loaded`
/// is false when the root was searched but had no readable `ls-R`.
#[derive(Clone, Debug)]
pub struct KpseDatabaseSource {
    pub root: PathBuf,
    pub loaded: bool,
    /// Whether the exact bytes were retained by a tracked resolver.
    pub tracked: bool,
    pub ls_r: Option<Arc<[u8]>>,
    pub aliases: Option<Arc<[u8]>>,
}

/// Immutable, byte-backed description of the launch configuration and
/// database state.  It is produced only by a resolver built for tracking; an
/// ordinary resolver reports the same paths without retained bytes.
#[derive(Clone, Debug)]
pub struct KpseSourceProvenance {
    pub progname: String,
    pub engine: String,
    pub cwd: Option<PathBuf>,
    pub try_std_extension_first: bool,
    pub casefold: bool,
    pub env: Vec<(String, String)>,
    pub config_files: Vec<KpseSourceFile>,
    pub databases: Vec<KpseDatabaseSource>,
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
        Self::build(progname, selfdir.as_ref(), env, None, false)
    }

    /// Build a resolver whose relative search elements and explicit relative
    /// names are interpreted under `cwd` instead of the process working
    /// directory.  The configuration and `ls-R` database are captured once;
    /// [`Kpse::clear_caches`] drops only the volatile scan/listing state.
    pub fn with_env_at(
        progname: &str,
        selfdir: impl AsRef<Path>,
        env: impl IntoIterator<Item = (String, String)>,
        cwd: impl AsRef<Path>,
    ) -> Result<Kpse, Error> {
        Self::build(
            progname,
            selfdir.as_ref(),
            env,
            Some(cwd.as_ref().to_path_buf()),
            false,
        )
    }

    /// Same as [`Kpse::with_env_at`] but retains the exact `texmf.cnf`,
    /// `ls-R` and `aliases` bytes that were parsed, for an opt-in
    /// observation baseline.  Ordinary callers must use the non-tracked
    /// constructor so they pay no extra memory or hashing cost.
    pub fn with_env_at_tracked(
        progname: &str,
        selfdir: impl AsRef<Path>,
        env: impl IntoIterator<Item = (String, String)>,
        cwd: impl AsRef<Path>,
    ) -> Result<Kpse, Error> {
        Self::build(
            progname,
            selfdir.as_ref(),
            env,
            Some(cwd.as_ref().to_path_buf()),
            true,
        )
    }

    fn build(
        progname: &str,
        selfdir: &Path,
        env: impl IntoIterator<Item = (String, String)>,
        cwd: Option<PathBuf>,
        track_sources: bool,
    ) -> Result<Kpse, Error> {
        let env: HashMap<String, String> = env.into_iter().collect();
        let engine = progname.rsplit('/').next().unwrap_or(progname).to_string();
        let cfg = config::Config::load_in(
            progname,
            &engine,
            selfdir,
            env,
            cwd.as_deref(),
            track_sources,
        );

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
        let mut db_candidates = Vec::new();
        let mut seen = HashSet::new();
        let chain = cfg.var_chain("TEXMFDBS", true);
        if !chain.is_empty() {
            for element in cfg.expand_path_string(&chain[0], &chain[1..]) {
                let dir = element.strip_prefix("!!").unwrap_or(&element);
                if dir.is_empty() || !seen.insert(dir.to_string()) {
                    continue;
                }
                let root = self_absolute(cwd.as_deref(), Path::new(dir));
                let loaded = db::Db::load_with(&root, track_sources);
                db_candidates.push((root, loaded.is_some()));
                if let Some(db) = loaded {
                    dbs.push(db);
                }
            }
        }

        Ok(Kpse {
            cfg: Arc::new(cfg),
            dbs: Arc::new(dbs),
            try_std_extension_first,
            casefold,
            cwd,
            elements_cache: Arc::new(Mutex::new(HashMap::new())),
            parsed_elements_cache: Arc::new(Mutex::new(HashMap::new())),
            disk_scan_cache: Mutex::new(HashMap::new()),
            listings: Mutex::new(HashMap::new()),
            snapshot_disk_listings: false,
            tracked_sources: track_sources,
            db_candidates,
        })
    }

    /// A private resolver view with empty volatile memo caches that shares
    /// only the immutable configuration/database baseline.  A branch must use
    /// this instead of inheriting another branch's negative listings or
    /// directory scans.
    pub fn fresh_memo_view(&self) -> Kpse {
        Kpse {
            cfg: Arc::clone(&self.cfg),
            dbs: Arc::clone(&self.dbs),
            try_std_extension_first: self.try_std_extension_first,
            casefold: self.casefold,
            cwd: self.cwd.clone(),
            elements_cache: Arc::clone(&self.elements_cache),
            parsed_elements_cache: Arc::clone(&self.parsed_elements_cache),
            disk_scan_cache: Mutex::new(HashMap::new()),
            listings: Mutex::new(HashMap::new()),
            snapshot_disk_listings: false,
            tracked_sources: self.tracked_sources,
            db_candidates: self.db_candidates.clone(),
        }
    }

    /// A private single-pass read-only validation view with empty volatile
    /// directory caches that may reuse a fresh directory listing across exact
    /// disk probes within that single validation pass.
    #[doc(hidden)]
    pub fn fresh_readonly_validation_view(&self) -> Kpse {
        let mut view = self.fresh_memo_view();
        view.snapshot_disk_listings = true;
        view
    }

    /// True when both views share the exact immutable config/database
    /// baseline (and therefore may differ only in volatile memo state).
    pub fn shares_immutable_baseline(&self, other: &Kpse) -> bool {
        Arc::ptr_eq(&self.cfg, &other.cfg) && Arc::ptr_eq(&self.dbs, &other.dbs)
    }

    /// Immutable launch provenance.  Byte fields are populated only when the
    /// resolver was built with [`Kpse::with_env_at_tracked`].
    pub fn source_provenance(&self) -> KpseSourceProvenance {
        let mut env: Vec<(String, String)> = self
            .cfg
            .env
            .iter()
            .map(|(key, value)| (key.clone(), value.clone()))
            .collect();
        env.sort();
        let config_files = self
            .cfg
            .sources
            .iter()
            .map(|source| KpseSourceFile {
                path: source.path.clone(),
                bytes: source.bytes.clone(),
            })
            .collect();
        // Keep the actual TEXMFDBS search order; two roots with the same
        // files but a different precedence are different provenance.
        let databases: Vec<KpseDatabaseSource> = self
            .db_candidates
            .iter()
            .map(|(root, loaded)| {
                let source = self
                    .dbs
                    .iter()
                    .find(|db| db.root() == root)
                    .map(|db| db.source());
                KpseDatabaseSource {
                    root: root.clone(),
                    loaded: *loaded,
                    tracked: source.is_some_and(|source| source.tracked),
                    ls_r: source.and_then(|source| source.ls_r.clone()),
                    aliases: source.and_then(|source| source.aliases.clone()),
                }
            })
            .collect();
        KpseSourceProvenance {
            progname: self.cfg.progname.clone(),
            engine: self.cfg.engine.clone(),
            cwd: self.cwd.clone(),
            try_std_extension_first: self.try_std_extension_first,
            casefold: self.casefold,
            env,
            config_files,
            databases,
        }
    }

    /// Drop the volatile search caches.  The configuration and `ls-R`
    /// databases stay; a new attempt must not answer from a directory scan or
    /// negative listing observed by an earlier attempt.
    pub fn clear_caches(&self) {
        self.elements_cache.lock().unwrap().clear();
        self.parsed_elements_cache.lock().unwrap().clear();
        self.disk_scan_cache.lock().unwrap().clear();
        self.listings.lock().unwrap().clear();
    }

    /// Find `name` as `format`, applying the format's suffix rules.  An
    /// absolute or explicitly relative name bypasses the search path but,
    /// like kpathsea, still gets the format's suffixes tried.
    pub fn find(&self, name: impl AsRef<[u8]>, format: Format) -> Option<PathBuf> {
        self.find_with_origin(name, format).map(|(path, _)| path)
    }

    /// Same lookup as [`Kpse::find`], also reporting which search layer
    /// produced the answer.  The session journal records this distinction.
    pub fn find_with_origin(
        &self,
        name: impl AsRef<[u8]>,
        format: Format,
    ) -> Option<(PathBuf, SearchOrigin)> {
        self.find_core(name, format, None, None)
    }

    /// Session-aware lookup: `overlay` may claim a candidate path that does
    /// not exist on disk (an attempt-created file).  Database/`ls-R` search is
    /// not synthesized from the overlay; disk search and explicit relative
    /// paths are.  The returned path keeps the caller-facing spelling so
    /// diagnostics match a clean process using the same bound cwd.
    pub fn find_with_overlay(
        &self,
        name: impl AsRef<[u8]>,
        format: Format,
        overlay: &dyn Fn(&Path) -> bool,
        overlay_paths: &dyn Fn() -> Vec<PathBuf>,
    ) -> Option<(PathBuf, SearchOrigin)> {
        self.find_core(name, format, Some(overlay), Some(overlay_paths))
    }

    fn find_core(
        &self,
        name: impl AsRef<[u8]>,
        format: Format,
        overlay: Option<&dyn Fn(&Path) -> bool>,
        overlay_paths: Option<&dyn Fn() -> Vec<PathBuf>>,
    ) -> Option<(PathBuf, SearchOrigin)> {
        let name = String::from_utf8_lossy(name.as_ref());
        if name.is_empty() {
            return None;
        }
        if format == Format::Pk {
            return self.find_glyph(name.as_ref(), overlay, overlay_paths);
        }
        let variants = format.variants(&name, self.try_std_extension_first);
        if is_explicit(&name) {
            for variant in &variants {
                let path = self_absolute(self.cwd.as_deref(), Path::new(variant));
                let claimed = overlay.is_some_and(|overlay| overlay(&path));
                if path.is_file() || claimed {
                    return Some((Path::new(variant).to_path_buf(), SearchOrigin::Direct));
                }
            }
            if self.casefold {
                for variant in &variants {
                    let path = self_absolute(self.cwd.as_deref(), Path::new(variant));
                    if let Some(found) = self
                        .casefold_path(&path)
                        .or_else(|| search::overlay_casefold(overlay, overlay_paths, &path))
                    {
                        let display = if Path::new(variant).is_absolute() {
                            found
                        } else {
                            Path::new(variant).with_file_name(found.file_name().unwrap_or_default())
                        };
                        return Some((display, SearchOrigin::Direct));
                    }
                }
            }
            return None;
        }
        if let Some(found) = self.search(&name, format, &variants, false, overlay, overlay_paths) {
            return Some(found);
        }
        if self.casefold {
            if let Some(found) = self.search(&name, format, &variants, true, overlay, overlay_paths)
            {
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

/// Resolve a relative path against an optional bound directory.  `None`
/// preserves the historical process-cwd interpretation.
pub(crate) fn self_absolute(cwd: Option<&Path>, path: &Path) -> PathBuf {
    match cwd {
        Some(cwd) if path.is_relative() => cwd.join(path),
        _ => path.to_path_buf(),
    }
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

/// Keep a relative search element's spelling in the returned path while the
/// filesystem was probed under the bound cwd.
fn display_candidate(display_base: &str, resolved_base: &Path, found: &Path) -> PathBuf {
    let relative = found.strip_prefix(resolved_base).unwrap_or(found);
    if Path::new(display_base).is_absolute() {
        found.to_path_buf()
    } else if display_base == "." {
        Path::new(".").join(relative)
    } else {
        Path::new(display_base).join(relative)
    }
}
