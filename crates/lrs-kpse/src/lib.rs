//! A pure-Rust, kpathsea-compatible resolver for TeX files.
//!
//! The resolver reads the `texmf.cnf` chain and `ls-R` databases, applies
//! kpathsea's search-path expansion and per-format lookup rules, and never
//! runs a subprocess.  Behaviour is checked against `kpsewhich` by the
//! committed `tests/oracle.tsv` differential test.

use std::collections::HashMap;
use std::path::Path;

mod config;
mod db;
mod format;

pub use format::Format;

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
    cfg: config::Config,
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
        Ok(Kpse { cfg })
    }

    /// The value of a texmf.cnf/environment variable after variable
    /// expansion, matching `kpsewhich --var-value=NAME`.
    pub fn var_value(&self, name: &str) -> Option<String> {
        self.cfg.var_value(name)
    }

    /// The configuration files actually read, in search order.
    pub fn config_files(&self) -> &[std::path::PathBuf] {
        &self.cfg.cnf_files
    }
}
