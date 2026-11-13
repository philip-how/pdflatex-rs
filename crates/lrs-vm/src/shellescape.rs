//! pdfTeX shell-escape launch policy.
//!
//! `\pdfshellescape` reads the process's `shellenabledp`/`restrictedshell`
//! state (`pdftex.web` `pdf_shell_escape_code`), which web2c initializes from
//! the command line before the format is loaded (`lib/texmfmp.c`,
//! `init_shell_escape`).  It is not part of the dumped format, so a loaded
//! format must keep the launch policy rather than a capability baked at dump
//! time.
//!
//! This engine does not execute shell commands in this slice.  It therefore
//! supports only:
//!
//! - `Disabled` (`\pdfshellescape=0`), explicitly selected by
//!   `-no-shell-escape`/`--no-shell-escape`/`-disable-write18`/
//!   `--disable-write18`;
//! - `Restricted` (`\pdfshellescape=2`), the source-compatible default (TeX
//!   Live's `shell_escape=p`) and the explicit `-shell-restricted` status
//!   request.
//!
//! Unrestricted execution (`\pdfshellescape=1`) is rejected at launch: the
//! engine cannot truthfully advertise it.  A document that actually requests
//! restricted execution (a `\write18` or a pipe `\input`) gets an explicit
//! unsupported diagnostic instead of a silent no-op.

use std::fmt;

/// Effective shell-escape mode.  The numeric values match pdfTeX's
/// `\pdfshellescape` query.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShellEscapeMode {
    /// `shellenabledp=0`: `\pdfshellescape=0`.
    Disabled,
    /// `shellenabledp=1 && restrictedshell=1`: `\pdfshellescape=2`.
    Restricted,
}

impl ShellEscapeMode {
    pub const fn status(self) -> i32 {
        match self {
            Self::Disabled => 0,
            Self::Restricted => 2,
        }
    }
}

/// Where the launch policy came from.  `Default` and `Restricted` have the
/// same status; the distinction documents the source-compatible default
/// versus an explicit CLI request.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShellEscapeRequest {
    Default,
    Disabled,
    Restricted,
    Unrestricted,
}

impl ShellEscapeRequest {
    /// pdfTeX's `getopt_long_only` options (`lib/texmfmp.c:1825-1829`).
    /// `getopt_long_only` accepts one or two leading dashes, and options are
    /// processed left-to-right, so the last request wins.
    pub fn from_cli(arg: &str) -> Option<Self> {
        match arg {
            "-shell-escape" | "--shell-escape" | "-enable-write18" | "--enable-write18" => {
                Some(Self::Unrestricted)
            }
            "-no-shell-escape" | "--no-shell-escape" | "-disable-write18"
            | "--disable-write18" => Some(Self::Disabled),
            "-shell-restricted" | "--shell-restricted" => Some(Self::Restricted),
            _ => None,
        }
    }
}

/// A resolved runtime policy.  Constructed through [`ShellEscapePolicy::new`]
/// so an unsupported unrestricted request cannot be represented.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShellEscapePolicy {
    request: ShellEscapeRequest,
    mode: ShellEscapeMode,
}

/// Returned when unrestricted shell execution is requested.  This slice does
/// not execute shell commands, and reporting `\pdfshellescape=1` without that
/// capability would be false.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UnsupportedShellEscape {
    pub request: ShellEscapeRequest,
}

impl fmt::Display for UnsupportedShellEscape {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.request {
            ShellEscapeRequest::Unrestricted => write!(
                f,
                "unrestricted shell escape is not supported by this engine; \
                 use -no-shell-escape for the supported disabled profile"
            ),
            _ => write!(f, "unsupported shell-escape request"),
        }
    }
}

impl std::error::Error for UnsupportedShellEscape {}

impl Default for ShellEscapePolicy {
    fn default() -> Self {
        Self::default_policy()
    }
}

impl ShellEscapePolicy {
    /// Source-compatible default: TeX Live's `shell_escape=p`, i.e.
    /// `\pdfshellescape=2`.  The engine reports that policy but does not
    /// execute restricted commands.
    pub const fn default_policy() -> Self {
        Self {
            request: ShellEscapeRequest::Default,
            mode: ShellEscapeMode::Restricted,
        }
    }

    /// Explicit `-no-shell-escape`/`--disable-write18` profile.
    pub const fn disabled() -> Self {
        Self {
            request: ShellEscapeRequest::Disabled,
            mode: ShellEscapeMode::Disabled,
        }
    }

    /// Explicit `-shell-restricted` status request.
    pub const fn restricted() -> Self {
        Self {
            request: ShellEscapeRequest::Restricted,
            mode: ShellEscapeMode::Restricted,
        }
    }

    /// Resolve a command-line request.  The last option on the command line
    /// wins, matching web2c's sequential option parsing.
    pub fn new(request: ShellEscapeRequest) -> Result<Self, UnsupportedShellEscape> {
        match request {
            ShellEscapeRequest::Default => Ok(Self::default_policy()),
            ShellEscapeRequest::Disabled => Ok(Self::disabled()),
            ShellEscapeRequest::Restricted => Ok(Self::restricted()),
            ShellEscapeRequest::Unrestricted => {
                Err(UnsupportedShellEscape { request })
            }
        }
    }

    pub const fn request(self) -> ShellEscapeRequest {
        self.request
    }

    pub const fn mode(self) -> ShellEscapeMode {
        self.mode
    }

    /// The value of `\pdfshellescape`.
    pub const fn status(self) -> i32 {
        self.mode.status()
    }

    pub const fn enabled(self) -> bool {
        matches!(self.mode, ShellEscapeMode::Restricted)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cli_aliases_and_last_request_are_source_compatible() {
        assert_eq!(
            ShellEscapeRequest::from_cli("-no-shell-escape"),
            Some(ShellEscapeRequest::Disabled)
        );
        assert_eq!(
            ShellEscapeRequest::from_cli("--disable-write18"),
            Some(ShellEscapeRequest::Disabled)
        );
        assert_eq!(
            ShellEscapeRequest::from_cli("-shell-restricted"),
            Some(ShellEscapeRequest::Restricted)
        );
        assert_eq!(
            ShellEscapeRequest::from_cli("--shell-escape"),
            Some(ShellEscapeRequest::Unrestricted)
        );
        assert_eq!(ShellEscapeRequest::from_cli("-fmt=x"), None);
    }

    #[test]
    fn default_and_explicit_disabled_report_pdftex_status() {
        assert_eq!(ShellEscapePolicy::default().status(), 2);
        assert_eq!(ShellEscapePolicy::default().request(), ShellEscapeRequest::Default);
        assert_eq!(ShellEscapePolicy::disabled().status(), 0);
        assert_eq!(ShellEscapePolicy::restricted().status(), 2);
        assert!(ShellEscapePolicy::default().enabled());
        assert!(!ShellEscapePolicy::disabled().enabled());
    }

    #[test]
    fn unrestricted_cannot_be_constructed() {
        let error = ShellEscapePolicy::new(ShellEscapeRequest::Unrestricted).unwrap_err();
        assert_eq!(error.request, ShellEscapeRequest::Unrestricted);
        assert!(error.to_string().contains("-no-shell-escape"));
    }
}
