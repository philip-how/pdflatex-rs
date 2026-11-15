//! Crate-private experimental live checkpoint (PLAN milestone 5 foundation).
//!
//! This is **not** a public incremental-editor feature and not a change to
//! the `.lfmt` format.  One narrow INITEX profile is supported:
//! `inittex-stable-vmode-prefirstshipout`.  Its contract is documented in
//! `docs/trial/live-checkpoint-foundation-2026-11-14/DESIGN.md`.
//!
//! The capsule is a distinct versioned envelope around the existing
//! schema-33 [`FormatState`] representation.  Resume never calls
//! `load_format`: the ordinary format loader deliberately scrubs the live job,
//! input, page and PDF runtime, which is exactly the behavior a checkpoint
//! must not hide.

// Experimental crate-private foundation: the ordinary CLI has no checkpoint
// entry point or per-token hook, so most of this API is currently reached only
// by the private tests.  The annotation documents that state explicitly
// instead of scattering per-item allowances; remove it when a reviewed
// production caller is added.
#![allow(dead_code)]

use crate::cmd::{BATCH_MODE, BOTTOM_LEVEL, VMODE};
use crate::eqtb::{Level, PDF_OUTPUT_CODE};
use crate::host::Host;
use crate::nodes::{PAGE_BOX_THERE, PAGE_EMPTY};
use crate::snapshot::FormatState;
use crate::{InputName, LexState, NORMAL, READ_CLOSED, State, Vm};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};

pub(crate) const CAPSULE_MAGIC: [u8; 8] = *b"LRSCKPT1";
pub(crate) const CAPSULE_VERSION: u32 = 2;
pub(crate) const PROFILE_NAME: &str = "inittex-stable-vmode-prefirstshipout";
pub(crate) const PROFILE_VERSION: u32 = 1;

/// Edit-aware profile: a distinct capsule family, not a relaxation of V2.
/// The V2 `CheckpointCapsule` layout and its full-source resume stay
/// byte-compatible and are never accepted by this profile (or vice versa).
pub(crate) const EDIT_CAPSULE_MAGIC: [u8; 8] = *b"LRSCKPT3";
pub(crate) const EDIT_CAPSULE_VERSION: u32 = 3;
pub(crate) const EDIT_PROFILE_NAME: &str = "inittex-stable-vmode-prefirstshipout-edit-prefix";
pub(crate) const EDIT_PROFILE_VERSION: u32 = 1;
/// Explicit engine/envelope identity for the edit-aware V3 capsule.
pub(crate) const EDIT_ENGINE_IDENTITY: &str = concat!(
    "lrs-vm/",
    env!("CARGO_PKG_VERSION"),
    "/schema-33/checkpoint-v3-edit-prefix"
);
/// Bound into every capsule.  This is an explicit engine/envelope identity,
/// not a claim that a static string covers arbitrary source revisions; any
/// change to the profile or state contract must bump the version.  The
/// `-r1` suffix marks the closed continuation-lookup contract (recorded
/// absences and resolver enforcement) added on top of envelope V2.
pub(crate) const ENGINE_IDENTITY: &str = concat!(
    "lrs-vm/",
    env!("CARGO_PKG_VERSION"),
    "/schema-33/checkpoint-v2-r1"
);

const FORMAT_IDENT_INITEX: &str = " (INITEX)";

/// Provenance of the format bytes actually read by the successful
/// [`Vm::load_format`](crate::Vm::load_format) call.  It is runtime-only (a
/// `.lfmt` does not contain its own path or hash) and is bound into a loaded
/// format checkpoint capsule instead of trusting the caller's name.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct LoadedFormatIdentity {
    /// Canonical path of the format file that was read.
    pub path: String,
    /// Total bytes of the framed `.lfmt` file.
    pub len: u64,
    /// SHA-256 of the exact `.lfmt` bytes.
    pub sha256: [u8; 32],
    /// The `format_ident` restored from those bytes.
    pub format_ident: String,
    /// The interaction mode restored from the format (`loaded_fmt` keeps its
    /// dumped interaction rather than adopting the command-line batch mode).
    pub interaction: u8,
}

/// A typed reason a live boundary or capsule is unsupported.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum CheckpointError {
    UnsupportedBoundary(Vec<BoundaryViolation>),
    InvalidCapsule(String),
    UnsupportedVersion {
        expected: u32,
        found: u32,
    },
    IncompatibleEngine {
        expected: String,
        found: String,
    },
    IncompatibleProfile {
        expected: String,
        found: String,
    },
    SourceMismatch {
        detail: String,
    },
    DependencyUnavailable {
        kind: DependencyKind,
        name: String,
    },
    DependencyMismatch {
        kind: DependencyKind,
        name: String,
    },
    EnvironmentMismatch {
        detail: String,
    },
    LogMismatch {
        detail: String,
    },
    /// A continuation attempted a resolver lookup that the capsule did not
    /// bind.  The profile is a closed lookup contract: a future font, map,
    /// input or other file request is rejected rather than trusted because
    /// the source bytes are unchanged.
    ContinuationLookup {
        format: String,
        name: String,
        detail: String,
    },
    OutputExists {
        path: String,
    },
    /// The loaded format actually read by the fresh process does not match
    /// the exact bytes/provenance bound by the capsule.
    FormatMismatch {
        detail: String,
    },
    /// The one captured auxiliary stream/path/prefix does not match the
    /// durable state at resume.  Its bytes are allowed to grow later only
    /// through the restored append handle.
    AuxMismatch {
        detail: String,
    },
    /// One of the two captured output streams/paths/prefixes does not match
    /// the durable state at resume.
    OutputMismatch {
        detail: String,
    },
    /// The VM was created in ordinary tracking-disabled mode, so it has no
    /// loaded-format provenance or raw-file utility receipt history.  Capture
    /// and resume must refuse rather than certify incomplete history or hash
    /// the current files lazily.
    TrackingDisabled,
    Restore(String),
    Io {
        path: String,
        message: String,
    },
    Serialize(String),
}

impl std::fmt::Display for CheckpointError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CheckpointError::UnsupportedBoundary(reasons) => {
                write!(f, "unsupported checkpoint boundary: ")?;
                for (i, reason) in reasons.iter().enumerate() {
                    if i > 0 {
                        write!(f, "; ")?;
                    }
                    write!(f, "{reason}")?;
                }
                Ok(())
            }
            CheckpointError::InvalidCapsule(detail) => {
                write!(f, "invalid checkpoint capsule: {detail}")
            }
            CheckpointError::UnsupportedVersion { expected, found } => write!(
                f,
                "unsupported checkpoint envelope version {found} (expected {expected})"
            ),
            CheckpointError::IncompatibleEngine { expected, found } => {
                write!(
                    f,
                    "checkpoint engine mismatch: capsule {found}, running {expected}"
                )
            }
            CheckpointError::IncompatibleProfile { expected, found } => {
                write!(
                    f,
                    "checkpoint profile mismatch: capsule {found}, supported {expected}"
                )
            }
            CheckpointError::SourceMismatch { detail } => {
                write!(f, "checkpoint source mismatch: {detail}")
            }
            CheckpointError::DependencyUnavailable { kind, name } => {
                write!(f, "checkpoint dependency unavailable: {kind} `{name}`")
            }
            CheckpointError::DependencyMismatch { kind, name } => {
                write!(f, "checkpoint dependency changed: {kind} `{name}`")
            }
            CheckpointError::EnvironmentMismatch { detail } => {
                write!(f, "checkpoint environment mismatch: {detail}")
            }
            CheckpointError::LogMismatch { detail } => {
                write!(f, "checkpoint log transaction refused: {detail}")
            }
            CheckpointError::ContinuationLookup {
                format,
                name,
                detail,
            } => write!(
                f,
                "checkpoint continuation lookup refused: {format} `{name}`: {detail}"
            ),
            CheckpointError::OutputExists { path } => {
                write!(f, "checkpoint output already exists: {path}")
            }
            CheckpointError::FormatMismatch { detail } => {
                write!(f, "checkpoint format mismatch: {detail}")
            }
            CheckpointError::AuxMismatch { detail } => {
                write!(f, "checkpoint auxiliary mismatch: {detail}")
            }
            CheckpointError::OutputMismatch { detail } => {
                write!(f, "checkpoint owned output mismatch: {detail}")
            }
            CheckpointError::TrackingDisabled => write!(
                f,
                "checkpoint tracking is not enabled for this VM: refusing loaded-checkpoint \
                 capture/resume without complete format provenance and utility receipts"
            ),
            CheckpointError::Restore(detail) => write!(f, "checkpoint restore failed: {detail}"),
            CheckpointError::Io { path, message } => {
                write!(f, "checkpoint I/O error {path}: {message}")
            }
            CheckpointError::Serialize(message) => {
                write!(f, "checkpoint serialization failed: {message}")
            }
        }
    }
}

impl std::error::Error for CheckpointError {}

/// Typed categories for a rejected live boundary.  Each carries a precise
/// detail so evidence can name the failing invariant without parsing prose.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum BoundaryViolation {
    Mode(String),
    Group(String),
    Conditional(String),
    Input(String),
    Scanner(String),
    Page(String),
    Output(String),
    Pdf(String),
    Runtime(String),
    RawFile(String),
    Font(String),
    Host(String),
    Identity(String),
    Environment(String),
}

impl std::fmt::Display for BoundaryViolation {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let (category, detail) = match self {
            BoundaryViolation::Mode(detail) => ("mode", detail),
            BoundaryViolation::Group(detail) => ("group", detail),
            BoundaryViolation::Conditional(detail) => ("conditional", detail),
            BoundaryViolation::Input(detail) => ("input", detail),
            BoundaryViolation::Scanner(detail) => ("scanner", detail),
            BoundaryViolation::Page(detail) => ("page", detail),
            BoundaryViolation::Output(detail) => ("output", detail),
            BoundaryViolation::Pdf(detail) => ("pdf", detail),
            BoundaryViolation::Runtime(detail) => ("runtime", detail),
            BoundaryViolation::RawFile(detail) => ("raw-file", detail),
            BoundaryViolation::Font(detail) => ("font", detail),
            BoundaryViolation::Host(detail) => ("host", detail),
            BoundaryViolation::Identity(detail) => ("identity", detail),
            BoundaryViolation::Environment(detail) => ("environment", detail),
        };
        write!(f, "{category}: {detail}")
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub(crate) enum DependencyKind {
    /// The one main input file (handled by [`SourceIdentity`]).
    Source,
    Tfm,
    FontMap,
    Type1Font,
    Encoding,
    /// Negative entries use an empty `Dependency.path` and zero hash/length to
    /// record a lookup that *must stay absent* (the first shipout probes
    /// `<font>.vf` even when the font has no virtual font).
    VirtualFont,
}

impl std::fmt::Display for DependencyKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let text = match self {
            DependencyKind::Source => "source",
            DependencyKind::Tfm => "tfm",
            DependencyKind::FontMap => "font-map",
            DependencyKind::Type1Font => "type1-font",
            DependencyKind::Encoding => "encoding",
            DependencyKind::VirtualFont => "virtual-font",
        };
        f.write_str(text)
    }
}

/// Source bytes/path identity.  Full equality is required in this slice:
/// editing after the checkpoint is not supported.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct SourceIdentity {
    pub path: String,
    pub len: u64,
    pub sha256: [u8; 32],
}

/// Edit-prefix metadata captured at the actual checkpoint boundary.  Bytes
/// `[0, len)` cover every consumed physical line plus the currently buffered
/// line, including raw CR/trailing-space/LF bytes.  They must not change on
/// resume; only translated lines after `next_line` may be edited.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct EditPrefixIdentity {
    /// Raw byte offset of the first unread physical line.
    pub len: u64,
    /// SHA-256 of `source[..len]`.
    pub sha256: [u8; 32],
    /// One-based physical line currently in the input buffer; equals
    /// `FileData.next` and `InputState.line`.
    pub next_line: u64,
    /// Physical line count of the captured source.
    pub line_count: u64,
    /// Active `\endlinechar` used to store the buffered line.
    pub end_line_char: i32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Dependency {
    pub kind: DependencyKind,
    /// The exact lookup key bytes used before resolution.
    pub name: Vec<u8>,
    /// Canonical resolved path at capture time.  Empty only for a recorded
    /// absent [`DependencyKind::VirtualFont`] lookup.
    pub path: String,
    pub len: u64,
    pub sha256: [u8; 32],
}

impl Dependency {
    fn is_recorded_absence(&self) -> bool {
        self.path.is_empty()
    }
}

/// Host launch/printing state that is not part of `State` but affects the
/// continuation's log formatting and PDF dates.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct HostIdentity {
    pub year: i32,
    pub month: i32,
    pub day: i32,
    pub time: i32,
    pub max_print_line: Option<usize>,
    pub translate_display: Option<String>,
    pub xord: Vec<u8>,
    pub xprn: Vec<bool>,
    pub source_date_epoch: Option<i64>,
    pub force_source_date: bool,
    pub log_openout_enabled: bool,
    pub shell_escape_status: i32,
}

/// Committed log prefix.  It exists to reconstruct the log file on resume,
/// not to replay terminal output or tokens.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct LogIdentity {
    pub log_name: String,
    pub path: String,
    pub len: u64,
    pub prefix: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct BoundaryReport {
    pub mode: i32,
    pub nest_levels: usize,
    pub input_levels: usize,
    pub file_records: usize,
    pub page_contents: u8,
    pub page_head: bool,
    pub total_pages: i32,
    pub cur_list_empty: bool,
    pub clang: i32,
    pub cond_depth: usize,
    pub save_depth: usize,
    pub group_level: u16,
}

impl std::fmt::Display for BoundaryReport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "mode={} nest={} input_levels={} files={} page_contents={} page_head={} \
             total_pages={} cur_list_empty={} clang={} cond_depth={} save_depth={} group_level={}",
            self.mode,
            self.nest_levels,
            self.input_levels,
            self.file_records,
            self.page_contents,
            self.page_head,
            self.total_pages,
            self.cur_list_empty,
            self.clang,
            self.cond_depth,
            self.save_depth,
            self.group_level,
        )
    }
}

/// The versioned envelope.  `state` is the existing schema-33 DTO; the
/// envelope is a separate representation and never changes `.lfmt` loading.
#[derive(Serialize, Deserialize)]
pub(crate) struct CheckpointCapsule {
    pub magic: [u8; 8],
    pub version: u32,
    pub engine: String,
    pub profile: String,
    pub profile_version: u32,
    pub output_dir: String,
    pub job_name: String,
    pub boundary: BoundaryReport,
    pub source: SourceIdentity,
    pub dependencies: Vec<Dependency>,
    pub host: HostIdentity,
    pub log: LogIdentity,
    pub state: FormatState,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ResumeOutcome {
    pub job_name: String,
    pub log_path: PathBuf,
    pub pdf_path: PathBuf,
    pub aux_path: PathBuf,
    pub boundary: BoundaryReport,
}

impl CheckpointError {
    fn io(path: &Path, error: std::io::Error) -> Self {
        CheckpointError::Io {
            path: path.display().to_string(),
            message: error.to_string(),
        }
    }

    fn source(detail: impl Into<String>) -> Self {
        CheckpointError::SourceMismatch {
            detail: detail.into(),
        }
    }
}

pub(crate) fn sha256(bytes: &[u8]) -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    hasher.finalize().into()
}

fn hex(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &byte in bytes {
        out.push(DIGITS[(byte >> 4) as usize] as char);
        out.push(DIGITS[(byte & 0x0f) as usize] as char);
    }
    out
}

fn canonical(path: &Path) -> Result<PathBuf, CheckpointError> {
    std::fs::canonicalize(path).map_err(|error| CheckpointError::io(path, error))
}

fn simple_job_name(job: &str) -> bool {
    !job.is_empty()
        && job != "."
        && job != ".."
        && !job.contains('/')
        && !job.contains('\\')
        && !job.contains('\0')
}

fn check_state(state: &State) -> Vec<BoundaryViolation> {
    let mut failures = Vec::new();
    if state.mode != VMODE {
        failures.push(BoundaryViolation::Mode(format!(
            "mode {} is not positive vertical",
            state.mode
        )));
    }
    if !state.nest.is_empty() {
        failures.push(BoundaryViolation::Mode(format!(
            "nest has {} saved levels",
            state.nest.len()
        )));
    }
    if state.cur_list.mode != VMODE {
        failures.push(BoundaryViolation::Mode(format!(
            "current list mode {} is not vertical",
            state.cur_list.mode
        )));
    }
    if state.cur_list.head.is_some() || state.cur_list.tail.is_some() {
        failures.push(BoundaryViolation::Mode(
            "current vertical contribution list is mid-append".to_string(),
        ));
    }
    if state.cur_list.delim_ptr.is_some() {
        failures.push(BoundaryViolation::Mode(
            "runtime delim_ptr is live (serde-skipped state)".to_string(),
        ));
    }

    if !state.param_stack.is_empty() {
        failures.push(BoundaryViolation::Group(format!(
            "macro parameter stack has {} entries",
            state.param_stack.len()
        )));
    }
    if !state.pstack.is_empty() {
        failures.push(BoundaryViolation::Group(format!(
            "pstack has {} entries",
            state.pstack.len()
        )));
    }
    if !state.box_specs.is_empty() || !state.box_contexts.is_empty() {
        failures.push(BoundaryViolation::Group(
            "box specification/context stack is live".to_string(),
        ));
    }
    if !state.align_stack.is_empty()
        || state.preamble.is_some()
        || state.cur_align.is_some()
        || state.cur_span.is_some()
        || state.cur_loop.is_some()
        || state.cur_head.is_some()
        || state.cur_tail.is_some()
    {
        failures.push(BoundaryViolation::Group(
            "alignment context is live".to_string(),
        ));
    }

    // The spike's broad boundary heading did not actually check the eqtb save
    // stack.  The V1 profile requires the exact top-level shape: no group, no
    // saved meaning, no old value waiting to be restored.
    if !state.eqtb.save_stack.is_empty() {
        failures.push(BoundaryViolation::Group(format!(
            "eqtb save stack has {} entries (a group is open)",
            state.eqtb.save_stack.len()
        )));
    }
    if state.eqtb.cur_level != Level::ONE {
        failures.push(BoundaryViolation::Group(format!(
            "eqtb current level {} is not top level",
            state.eqtb.cur_level.get()
        )));
    }
    if state.eqtb.cur_group != BOTTOM_LEVEL {
        failures.push(BoundaryViolation::Group(format!(
            "eqtb current group {} is not bottom level",
            state.eqtb.cur_group
        )));
    }
    if state.eqtb.cur_boundary != 0 {
        failures.push(BoundaryViolation::Group(format!(
            "eqtb current boundary {} is not top level",
            state.eqtb.cur_boundary
        )));
    }

    if state.cond.depth() != 0 {
        failures.push(BoundaryViolation::Conditional(format!(
            "conditional nesting is {}",
            state.cond.depth()
        )));
    }
    if state.cond.limit != crate::cond::NORMAL_LIMIT
        || state.cond.grp_stack.get(state.in_open).copied() != Some(0)
        || state.cond.if_stack.get(state.in_open).copied() != Some(0)
    {
        failures.push(BoundaryViolation::Conditional(
            "per-file conditional/group bookkeeping is not at its zero boundary".to_string(),
        ));
    }

    if state.input_stack.len() != 2 {
        failures.push(BoundaryViolation::Input(format!(
            "input stack has {} levels, expected terminal + one file",
            state.input_stack.len()
        )));
    }
    if state
        .input_stack
        .first()
        .is_none_or(|level| !matches!(level.name, InputName::Terminal))
    {
        failures.push(BoundaryViolation::Input(
            "bottom input level is not the terminal".to_string(),
        ));
    }
    match state.input_stack.last() {
        Some(top) => {
            if !matches!(top.name, InputName::File(0)) {
                failures.push(BoundaryViolation::Input(format!(
                    "top input is {:?}, not the one main file",
                    top.name
                )));
            }
            if top.state == LexState::TokenList || top.token_list_len() != 0 {
                failures.push(BoundaryViolation::Input(
                    "top input holds a live token list".to_string(),
                ));
            }
            if top.backed_up_token.is_some() {
                failures.push(BoundaryViolation::Input(
                    "top input has a backed-up token".to_string(),
                ));
            }
            if top.index != state.in_open as u32 {
                failures.push(BoundaryViolation::Input(format!(
                    "top input file index {} does not match in_open {}",
                    top.index, state.in_open
                )));
            }
            if top.start > top.limit.saturating_add(1)
                || top.loc > top.limit.saturating_add(1)
                || top.limit >= state.buffer.len()
            {
                failures.push(BoundaryViolation::Input(format!(
                    "buffer cursor is inconsistent: start={} loc={} limit={} buffer={}",
                    top.start,
                    top.loc,
                    top.limit,
                    state.buffer.len()
                )));
            }
        }
        None => failures.push(BoundaryViolation::Input("input stack is empty".to_string())),
    }
    if state.files.len() != 1 || state.in_open != 1 {
        failures.push(BoundaryViolation::Input(format!(
            "{} file records with in_open {}, expected one and one",
            state.files.len(),
            state.in_open
        )));
    }
    if state.pseudo_files.iter().any(|file| !file.is_empty()) {
        failures.push(BoundaryViolation::Input(
            "pseudo-file input is live".to_string(),
        ));
    }
    if state.read_open.iter().any(|&value| value != READ_CLOSED) {
        failures.push(BoundaryViolation::Input(
            "a \\read stream is open".to_string(),
        ));
    }
    if state.force_eof {
        failures.push(BoundaryViolation::Input(
            "forced end-of-file is live".to_string(),
        ));
    }
    if let Some(file) = state.files.first() {
        if file.next > file.lines.len() {
            failures.push(BoundaryViolation::Input(format!(
                "file cursor {} exceeds {} lines",
                file.next,
                file.lines.len()
            )));
        }
    }

    if state.scanner_status != NORMAL
        || state.align_state != 1_000_000
        || state.after_token.is_some()
        || state.name_in_progress
        || state.is_in_csname
    {
        failures.push(BoundaryViolation::Scanner(
            "a scanner/assignment/csname operation is in progress".to_string(),
        ));
    }

    if state.output_active {
        failures.push(BoundaryViolation::Output(
            "output routine is active".to_string(),
        ));
    }
    if !state.insert_stack.is_empty()
        || state.hold_head.is_some()
        || state.hold_tail.is_some()
        || !state.page_ins.is_empty()
    {
        failures.push(BoundaryViolation::Output(
            "insertions/held insertions are live".to_string(),
        ));
    }
    if state.top_mark.is_some()
        || state.first_mark.is_some()
        || state.bot_mark.is_some()
        || !state.mark_classes.is_empty()
        || state.split_first_mark.is_some()
        || state.split_bot_mark.is_some()
    {
        failures.push(BoundaryViolation::Output("marks are live".to_string()));
    }

    if state.total_pages != 0 {
        failures.push(BoundaryViolation::Page(format!(
            "{} pages already shipped",
            state.total_pages
        )));
    }
    if state.page_contents != PAGE_EMPTY && state.page_contents != PAGE_BOX_THERE {
        failures.push(BoundaryViolation::Page(format!(
            "unknown page contents state {}",
            state.page_contents
        )));
    }
    if (state.page_contents == PAGE_BOX_THERE) != state.page_head.is_some() {
        failures.push(BoundaryViolation::Page(
            "page builder head/contents are inconsistent".to_string(),
        ));
    }

    if !state.job_name.is_empty() {
        if !simple_job_name(&state.job_name) {
            failures.push(BoundaryViolation::Identity(
                "job name contains a path separator".to_string(),
            ));
        }
        if state.log_name != format!("{}.log", state.job_name) {
            failures.push(BoundaryViolation::Identity(format!(
                "log name {:?} is not the job-name log",
                state.log_name
            )));
        }
        if !state.log_opened {
            failures.push(BoundaryViolation::Identity("log is not open".to_string()));
        }
    } else {
        failures.push(BoundaryViolation::Identity("job name is empty".to_string()));
    }

    if state.etex != true || state.interaction != BATCH_MODE {
        failures.push(BoundaryViolation::Environment(
            "profile requires e-TeX and batch interaction".to_string(),
        ));
    }
    if state.eqtb.int_par(PDF_OUTPUT_CODE) != 1 {
        failures.push(BoundaryViolation::Environment(
            "profile requires \\pdfoutput=1".to_string(),
        ));
    }
    if state.done || state.fatal {
        failures.push(BoundaryViolation::Environment(
            "job is already finished or fatal".to_string(),
        ));
    }
    failures
}

fn check_host(vm: &Vm) -> Vec<BoundaryViolation> {
    let mut failures = Vec::new();
    if !vm.host.open_out.is_empty() {
        failures.push(BoundaryViolation::Host(format!(
            "{} output streams are open",
            vm.host.open_out.len()
        )));
    }
    if !vm.host.open_in.is_empty() {
        failures.push(BoundaryViolation::Host(format!(
            "{} input streams are open",
            vm.host.open_in.len()
        )));
    }
    if !vm.host.created_out_files.is_empty() {
        failures.push(BoundaryViolation::Output(format!(
            "output files were already created: {:?}",
            vm.host.created_out_files
        )));
    }
    failures
}

fn check_runtime(vm: &Vm) -> Vec<BoundaryViolation> {
    let mut failures = Vec::new();
    if !vm.ini {
        failures.push(BoundaryViolation::Environment(
            "profile requires INITEX mode".to_string(),
        ));
    }
    if vm.state.format_ident != FORMAT_IDENT_INITEX {
        failures.push(BoundaryViolation::Environment(format!(
            "format identity {:?} is not INITEX",
            vm.state.format_ident
        )));
    }
    if vm.primitive_payload.is_some()
        || vm.reswitch
        || vm.cancel_boundary
        || !vm.disc_stack.is_empty()
        || !vm.eqno.is_empty()
        || !vm.scan_toks_head.is_empty()
        || vm.doing_leaders
        || !vm.set_box_allowed
        || vm.expr_had_error
    {
        failures.push(BoundaryViolation::Runtime(
            "transient Vm scanner/dispatch state is live".to_string(),
        ));
    }
    if !vm.pdf_form_active.is_empty() || !vm.pdf_pending_objects.is_empty() {
        failures.push(BoundaryViolation::Pdf(
            "PDF form/page traversal is active".to_string(),
        ));
    }
    if vm.pdf_doc.is_some() {
        failures.push(BoundaryViolation::Page(
            "PDF document runtime already exists".to_string(),
        ));
    }
    if !vm.state.pdf_objects.runtime_is_empty() {
        failures.push(BoundaryViolation::Pdf(
            "PDF object runtime is not empty".to_string(),
        ));
    }
    if vm.state.pdf_images.len() != 0 {
        failures.push(BoundaryViolation::Pdf(format!(
            "{} PDF images are loaded",
            vm.state.pdf_images.len()
        )));
    }
    if !vm.state.pdf_imports.is_empty() {
        failures.push(BoundaryViolation::Pdf(
            "included PDF source cache is not empty".to_string(),
        ));
    }
    if !vm.pdf_font_cache.is_pristine() {
        failures.push(BoundaryViolation::Font(
            "PDF font/map cache has live entries".to_string(),
        ));
    }
    if !vm.pdf_font_attrs.is_empty() {
        failures.push(BoundaryViolation::Font(
            "pdf_font_attr runtime store is not empty".to_string(),
        ));
    }
    if !vm.font_codes.is_unbound() {
        failures.push(BoundaryViolation::Font(
            "font code bindings are live".to_string(),
        ));
    }
    if !vm.font_expand.is_empty() {
        failures.push(BoundaryViolation::Font(
            "font expansion runtime state is live".to_string(),
        ));
    }
    if !vm.pdf_vf.is_empty() {
        failures.push(BoundaryViolation::Font(
            "virtual-font packet runtime state is live".to_string(),
        ));
    }
    if !vm.pdf_color.is_pristine()
        || !vm.pdf_graphics.is_pristine()
        || !vm.pdf_regex.is_pristine()
        || !vm.pdf_marks.is_pristine()
        || !vm.pdf_meta.is_pristine()
    {
        failures.push(BoundaryViolation::Pdf(
            "PDF color/graphics/regex/mark/metadata runtime is not at its initial value"
                .to_string(),
        ));
    }
    if vm.pdf_last_annot != 0
        || vm.pdf_last_link != 0
        || vm.pdf_last_x_pos != 0
        || vm.pdf_last_y_pos != 0
        || vm.pdf_retval != 0
        || vm.pdf_last_ximage_pages != 0
        || vm.pdf_last_ximage_colordepth != 0
        || !vm.pdf_warn_pagebox
        || vm.pdf_transparent_page_group.is_some()
        || vm.pdf_transparent_page_group_written
        || vm.pdf_page_group_val.is_some()
        || vm.pdf_image_config.is_some()
        || vm.pdf_shipping_page
        || vm.pdf_cur_page_height != 0
        || vm.pdf_aborted
    {
        failures.push(BoundaryViolation::Pdf(
            "a PDF runtime scalar is not at its initial value".to_string(),
        ));
    }
    failures.extend(check_host(vm));
    failures
}

pub(crate) fn validate_boundary(vm: &Vm) -> Result<BoundaryReport, CheckpointError> {
    let mut failures = check_state(&vm.state);
    failures.extend(check_runtime(vm));
    if !failures.is_empty() {
        return Err(CheckpointError::UnsupportedBoundary(failures));
    }
    Ok(BoundaryReport {
        mode: vm.state.mode,
        nest_levels: vm.state.nest.len(),
        input_levels: vm.state.input_stack.len(),
        file_records: vm.state.files.len(),
        page_contents: vm.state.page_contents,
        page_head: vm.state.page_head.is_some(),
        total_pages: vm.state.total_pages,
        cur_list_empty: vm.state.cur_list.head.is_none(),
        clang: vm.state.cur_list.clang,
        cond_depth: vm.state.cond.depth(),
        save_depth: vm.state.eqtb.save_stack.len(),
        group_level: vm.state.eqtb.cur_level.get(),
    })
}

fn output_dir() -> Result<PathBuf, CheckpointError> {
    let path = std::env::current_dir()
        .and_then(|path| std::fs::canonicalize(path))
        .map_err(|error| CheckpointError::io(Path::new("."), error))?;
    if path.to_str().is_none() {
        return Err(CheckpointError::EnvironmentMismatch {
            detail: "output directory is not valid UTF-8".to_string(),
        });
    }
    Ok(path)
}

fn source_snapshot(
    source_path: &Path,
    files: &[crate::FileData],
    host: &Host,
) -> Result<(SourceIdentity, Vec<u8>), CheckpointError> {
    let canonical_path = canonical(source_path)?;
    if canonical_path.to_str().is_none() {
        return Err(CheckpointError::source(
            "source path is not valid UTF-8".to_string(),
        ));
    }
    let file = files
        .first()
        .ok_or_else(|| CheckpointError::source("no open FileData record".to_string()))?;
    let live = canonical(Path::new(&file.display)).map_err(|_| {
        CheckpointError::source(format!(
            "live input display {:?} is not a resolvable path",
            file.display
        ))
    })?;
    if live != canonical_path {
        return Err(CheckpointError::source(format!(
            "explicit source {} does not match live input {}",
            canonical_path.display(),
            live.display()
        )));
    }
    let bytes = std::fs::read(&canonical_path)
        .map_err(|error| CheckpointError::io(&canonical_path, error))?;
    // Bind the identity to the bytes the interpreter actually buffered, not
    // only to whatever is on disk at capture time.  `read_file_lines` is the
    // same split/TCX path used by `start_input`; a mid-run edit that left the
    // old lines in `FileData` must reject instead of checkpointing a hybrid.
    let disk_lines = host.read_file_lines(&canonical_path);
    if disk_lines != file.lines {
        return Err(CheckpointError::source(
            "buffered source lines differ from the current source bytes".to_string(),
        ));
    }
    Ok((
        SourceIdentity {
            path: canonical_path.display().to_string(),
            len: bytes.len() as u64,
            sha256: sha256(&bytes),
        },
        bytes,
    ))
}

fn source_identity(
    source_path: &Path,
    files: &[crate::FileData],
    host: &Host,
) -> Result<SourceIdentity, CheckpointError> {
    source_snapshot(source_path, files, host).map(|(identity, _)| identity)
}

fn resolve_dependency(kind: DependencyKind, name: &[u8], source: &Path) -> Option<PathBuf> {
    match kind {
        DependencyKind::Source => Some(source.to_path_buf()),
        DependencyKind::Tfm => {
            Host::find_file_bytes(name, lrs_kpse::Format::Tfm).map(|(path, _)| path)
        }
        DependencyKind::FontMap => {
            Host::find_file_bytes(name, lrs_kpse::Format::Map).map(|(path, _)| path)
        }
        DependencyKind::Type1Font => {
            Host::find_file_bytes(name, lrs_kpse::Format::Type1).map(|(path, _)| path)
        }
        DependencyKind::Encoding => {
            Host::find_file_bytes(name, lrs_kpse::Format::Enc).map(|(path, _)| path)
        }
        DependencyKind::VirtualFont => {
            Host::find_file_bytes(name, lrs_kpse::Format::Vf).map(|(path, _)| path)
        }
    }
}

fn dependency_for(
    kind: DependencyKind,
    name: Vec<u8>,
    source: &Path,
) -> Result<Dependency, CheckpointError> {
    let resolved = resolve_dependency(kind, &name, source);
    let Some(resolved) = resolved else {
        // A missing VF is a real continuation lookup: record its absence so
        // resume can reject the file appearing later.  Every other looked-up
        // dependency is required for the supported continuation.
        if kind == DependencyKind::VirtualFont {
            return Ok(Dependency {
                kind,
                name,
                path: String::new(),
                len: 0,
                sha256: [0; 32],
            });
        }
        return Err(CheckpointError::DependencyUnavailable {
            kind,
            name: String::from_utf8_lossy(&name).into_owned(),
        });
    };
    let canonical = canonical(&resolved)?;
    if canonical.to_str().is_none() {
        return Err(CheckpointError::DependencyUnavailable {
            kind,
            name: String::from_utf8_lossy(&name).into_owned(),
        });
    }
    let bytes =
        std::fs::read(&canonical).map_err(|error| CheckpointError::io(&canonical, error))?;
    Ok(Dependency {
        kind,
        name,
        path: canonical.display().to_string(),
        len: bytes.len() as u64,
        sha256: sha256(&bytes),
    })
}

fn collect_dependencies(
    source: &Path,
    fonts: &[crate::fonts::FontInfo],
) -> Result<Vec<Dependency>, CheckpointError> {
    let mut dependencies = Vec::new();
    for (kind, name) in crate::pdf::font::checkpoint_font_dependencies(fonts) {
        dependencies.push(dependency_for(kind, name, source)?);
    }
    Ok(dependencies)
}

fn host_identity(vm: &Vm) -> HostIdentity {
    HostIdentity {
        year: vm.host.year,
        month: vm.host.month,
        day: vm.host.day,
        time: vm.host.time,
        max_print_line: vm.host.max_print_line,
        translate_display: vm.host.translate_display.clone(),
        xord: vm.host.xord.to_vec(),
        xprn: vm.host.xprn.to_vec(),
        source_date_epoch: vm.host.source_date_epoch(),
        force_source_date: Host::force_source_date(),
        log_openout_enabled: crate::io::log_openout_enabled(),
        shell_escape_status: vm.shell_escape.status(),
    }
}

fn display_path(path: &Path) -> String {
    path.display().to_string()
}

struct CaptureIdentity {
    boundary: BoundaryReport,
    source: SourceIdentity,
    raw_source: Vec<u8>,
}

fn capture_identity(
    vm: &mut Vm,
    source_path: &Path,
) -> Result<CaptureIdentity, CheckpointError> {
    let boundary = validate_boundary(vm)?;
    let (source, raw_source) = source_snapshot(source_path, &vm.state.files, &vm.host)?;
    Ok(CaptureIdentity {
        boundary,
        source,
        raw_source,
    })
}

struct CaptureRuntime {
    out_dir: PathBuf,
    job_name: String,
    log_name: String,
    log_canonical: PathBuf,
    log_prefix: Vec<u8>,
    dependencies: Vec<Dependency>,
    host: HostIdentity,
}

fn capture_runtime(
    vm: &mut Vm,
    source_path: &Path,
) -> Result<CaptureRuntime, CheckpointError> {
    let out_dir = output_dir()?;
    if !simple_job_name(&vm.state.job_name) {
        return Err(CheckpointError::UnsupportedBoundary(vec![
            BoundaryViolation::Identity("job name is not a simple file stem".to_string()),
        ]));
    }
    let log_name = format!("{}.log", vm.state.job_name);
    let job_name = vm.state.job_name.clone();
    let log_path = out_dir.join(&log_name);
    let log_canonical = canonical(&log_path)?;
    if log_canonical.parent() != Some(out_dir.as_path()) {
        return Err(CheckpointError::UnsupportedBoundary(vec![
            BoundaryViolation::Identity("log escapes the output directory".to_string()),
        ]));
    }
    vm.host.flush_log();
    let log_prefix = std::fs::read(&log_canonical)
        .map_err(|error| CheckpointError::io(&log_canonical, error))?;
    let pdf_path = out_dir.join(format!("{}.pdf", vm.state.job_name));
    let aux_path = out_dir.join(format!("{}.aux", vm.state.job_name));
    if std::fs::symlink_metadata(&pdf_path).is_ok() {
        return Err(CheckpointError::OutputExists {
            path: display_path(&pdf_path),
        });
    }
    if std::fs::symlink_metadata(&aux_path).is_ok() {
        return Err(CheckpointError::OutputExists {
            path: display_path(&aux_path),
        });
    }
    let dependencies = collect_dependencies(source_path, &vm.state.fonts)?;
    let host = host_identity(vm);
    Ok(CaptureRuntime {
        out_dir,
        job_name,
        log_name,
        log_canonical,
        log_prefix,
        dependencies,
        host,
    })
}

pub(crate) fn capture(
    vm: &mut Vm,
    source_path: &Path,
) -> Result<(CheckpointCapsule, BoundaryReport), CheckpointError> {
    let identity = capture_identity(vm, source_path)?;
    let runtime = capture_runtime(vm, source_path)?;

    // Validation is complete and no output was touched.  Capture consumes the
    // live State into the format DTO; a successful caller owns the ended
    // session (the test hook exits the OS process).  A rejected call above
    // leaves the Vm fully usable.
    let interaction = vm.state.interaction;
    let etex = vm.state.etex;
    let live = std::mem::replace(&mut vm.state, State::new(interaction, etex));
    let state = FormatState::capture(live);
    let capsule = CheckpointCapsule {
        magic: CAPSULE_MAGIC,
        version: CAPSULE_VERSION,
        engine: ENGINE_IDENTITY.to_string(),
        profile: PROFILE_NAME.to_string(),
        profile_version: PROFILE_VERSION,
        output_dir: display_path(&runtime.out_dir),
        job_name: runtime.job_name,
        boundary: identity.boundary.clone(),
        source: identity.source,
        dependencies: runtime.dependencies,
        host: runtime.host,
        log: LogIdentity {
            log_name: runtime.log_name,
            path: display_path(&runtime.log_canonical),
            len: runtime.log_prefix.len() as u64,
            prefix: runtime.log_prefix,
        },
        state,
    };
    Ok((capsule, identity.boundary))
}

// V2 framing detects accidental corruption before bincode interprets any saved
// state. This is an integrity check, not authentication or a signature.
const FRAME_MAGIC: &[u8; 8] = b"LRSCKFR2";
const FRAME_HEADER_LEN: usize = 8 + 8 + 32;

pub(crate) fn encode(capsule: &CheckpointCapsule) -> Result<Vec<u8>, CheckpointError> {
    let payload = bincode::serialize(capsule)
        .map_err(|error| CheckpointError::Serialize(error.to_string()))?;
    let mut bytes = Vec::with_capacity(FRAME_HEADER_LEN + payload.len());
    bytes.extend_from_slice(FRAME_MAGIC);
    bytes.extend_from_slice(&(payload.len() as u64).to_le_bytes());
    bytes.extend_from_slice(&sha256(&payload));
    bytes.extend_from_slice(&payload);
    Ok(bytes)
}

pub(crate) fn decode(bytes: &[u8]) -> Result<CheckpointCapsule, CheckpointError> {
    if bytes.len() < FRAME_HEADER_LEN || &bytes[..8] != FRAME_MAGIC {
        return Err(CheckpointError::InvalidCapsule(
            "invalid V2 capsule framing".to_string(),
        ));
    }
    let len = u64::from_le_bytes(bytes[8..16].try_into().expect("fixed frame length"));
    let payload = &bytes[FRAME_HEADER_LEN..];
    if len != payload.len() as u64 || bytes[16..48] != sha256(payload) {
        return Err(CheckpointError::InvalidCapsule(
            "capsule integrity check failed".to_string(),
        ));
    }
    bincode::deserialize(payload)
        .map_err(|error| CheckpointError::InvalidCapsule(error.to_string()))
}

pub(crate) fn write_capsule(
    path: &Path,
    capsule: &CheckpointCapsule,
) -> Result<usize, CheckpointError> {
    let bytes = encode(capsule)?;
    std::fs::write(path, &bytes).map_err(|error| CheckpointError::io(path, error))?;
    Ok(bytes.len())
}

fn check_header(capsule: &CheckpointCapsule) -> Result<(), CheckpointError> {
    if capsule.magic != CAPSULE_MAGIC {
        return Err(CheckpointError::InvalidCapsule(
            "magic bytes are not LRSCKPT1".to_string(),
        ));
    }
    if capsule.version != CAPSULE_VERSION {
        return Err(CheckpointError::UnsupportedVersion {
            expected: CAPSULE_VERSION,
            found: capsule.version,
        });
    }
    if capsule.engine != ENGINE_IDENTITY {
        return Err(CheckpointError::IncompatibleEngine {
            expected: ENGINE_IDENTITY.to_string(),
            found: capsule.engine.clone(),
        });
    }
    if capsule.profile != PROFILE_NAME || capsule.profile_version != PROFILE_VERSION {
        return Err(CheckpointError::IncompatibleProfile {
            expected: format!("{PROFILE_NAME} v{PROFILE_VERSION}"),
            found: format!("{} v{}", capsule.profile, capsule.profile_version),
        });
    }
    Ok(())
}

fn validate_source_identity(
    identity: &SourceIdentity,
    source_path: &Path,
) -> Result<(), CheckpointError> {
    let canonical = canonical(source_path)?;
    if canonical.to_str().is_none() {
        return Err(CheckpointError::source(
            "resume source path is not valid UTF-8".to_string(),
        ));
    }
    if display_path(&canonical) != identity.path {
        return Err(CheckpointError::source(format!(
            "resume source {} does not match captured {}",
            canonical.display(),
            identity.path
        )));
    }
    let bytes =
        std::fs::read(&canonical).map_err(|error| CheckpointError::io(&canonical, error))?;
    if bytes.len() as u64 != identity.len || sha256(&bytes) != identity.sha256 {
        return Err(CheckpointError::source(format!(
            "source bytes changed (captured {} B / {}, found {} B / {})",
            identity.len,
            hex(&identity.sha256),
            bytes.len(),
            hex(&sha256(&bytes))
        )));
    }
    Ok(())
}

fn validate_dependencies(
    dependencies: &[Dependency],
    source_path: &Path,
) -> Result<(), CheckpointError> {
    for dependency in dependencies {
        let resolved = resolve_dependency(dependency.kind, &dependency.name, source_path);
        if dependency.is_recorded_absence() {
            if dependency.kind != DependencyKind::VirtualFont {
                return Err(CheckpointError::InvalidCapsule(format!(
                    "only a virtual-font lookup may be recorded absent, found {}",
                    dependency.kind
                )));
            }
            if let Some(resolved) = resolved {
                return Err(CheckpointError::DependencyMismatch {
                    kind: dependency.kind,
                    name: format!(
                        "{} (recorded absent at capture, now resolves to {})",
                        String::from_utf8_lossy(&dependency.name),
                        resolved.display()
                    ),
                });
            }
            continue;
        }
        let resolved = resolved.ok_or_else(|| CheckpointError::DependencyUnavailable {
            kind: dependency.kind,
            name: String::from_utf8_lossy(&dependency.name).into_owned(),
        })?;
        let canonical = canonical(&resolved)?;
        if display_path(&canonical) != dependency.path {
            return Err(CheckpointError::DependencyMismatch {
                kind: dependency.kind,
                name: String::from_utf8_lossy(&dependency.name).into_owned(),
            });
        }
        let bytes =
            std::fs::read(&canonical).map_err(|error| CheckpointError::io(&canonical, error))?;
        if bytes.len() as u64 != dependency.len || sha256(&bytes) != dependency.sha256 {
            return Err(CheckpointError::DependencyMismatch {
                kind: dependency.kind,
                name: String::from_utf8_lossy(&dependency.name).into_owned(),
            });
        }
    }
    Ok(())
}

fn validate_environment(
    vm: &Vm,
    host: &HostIdentity,
    out_dir: &Path,
) -> Result<(), CheckpointError> {
    if vm.host.source_date_epoch() != host.source_date_epoch {
        return Err(CheckpointError::EnvironmentMismatch {
            detail: "SOURCE_DATE_EPOCH differs from capture".to_string(),
        });
    }
    if Host::force_source_date() != host.force_source_date {
        return Err(CheckpointError::EnvironmentMismatch {
            detail: "FORCE_SOURCE_DATE differs from capture".to_string(),
        });
    }
    if crate::io::log_openout_enabled() != host.log_openout_enabled {
        return Err(CheckpointError::EnvironmentMismatch {
            detail: "LRS_LOG_OPENOUT effective policy differs from capture".to_string(),
        });
    }
    if vm.shell_escape.status() != host.shell_escape_status {
        return Err(CheckpointError::EnvironmentMismatch {
            detail: "shell-escape policy status differs from capture".to_string(),
        });
    }
    if host.xord.len() != 256 || host.xprn.len() != 256 {
        return Err(CheckpointError::InvalidCapsule(
            "TCX mapping table lengths are not 256".to_string(),
        ));
    }
    if !out_dir.is_dir() {
        return Err(CheckpointError::EnvironmentMismatch {
            detail: "output directory is not a directory".to_string(),
        });
    }
    Ok(())
}

fn check_fresh_vm(vm: &Vm) -> Result<(), CheckpointError> {
    let mut failures = Vec::new();
    if !vm.ini {
        failures.push(BoundaryViolation::Environment(
            "resume VM must be constructed in INITEX mode".to_string(),
        ));
    }
    if vm.state.interaction != BATCH_MODE {
        failures.push(BoundaryViolation::Environment(
            "resume VM must use batch interaction".to_string(),
        ));
    }
    if !vm.state.etex {
        failures.push(BoundaryViolation::Environment(
            "resume VM must construct the e-TeX interpreter".to_string(),
        ));
    }
    if vm.state.format_ident != FORMAT_IDENT_INITEX {
        failures.push(BoundaryViolation::Environment(
            "resume VM must not have loaded a format".to_string(),
        ));
    }
    if vm.state.input_stack.len() != 1
        || !vm.state.files.is_empty()
        || vm.state.log_opened
        || vm.host.log_file.is_some()
        || vm.state.startup_done
        || vm.state.done
        || vm.state.fatal
    {
        failures.push(BoundaryViolation::Environment(
            "resume VM is not fresh (job/log/input already used)".to_string(),
        ));
    }
    failures.extend(check_runtime(vm));
    if !failures.is_empty() {
        return Err(CheckpointError::UnsupportedBoundary(failures));
    }
    Ok(())
}

fn restore_state(state: FormatState, boundary: &BoundaryReport) -> Result<State, CheckpointError> {
    let mut restored = state.restore().map_err(CheckpointError::Restore)?;
    // `SemanticNest::clang` and `delim_ptr` are serde-skipped to keep the
    // schema-33 `.lfmt` bytes stable.  A format load discards the nest, but a
    // live checkpoint must not: `recover_clang` infers `prev_graf % 65536`,
    // which is wrong at a vertical boundary after a paragraph.  The profile
    // asserts `delim_ptr` is absent and captures the exact live `clang` in
    // the boundary report, so restore those two runtime fields explicitly.
    restored.cur_list.clang = boundary.clang;
    restored.cur_list.delim_ptr = None;
    let mut failures = check_state(&restored);
    if !failures.is_empty() {
        return Err(CheckpointError::UnsupportedBoundary(failures));
    }
    let found = BoundaryReport {
        mode: restored.mode,
        nest_levels: restored.nest.len(),
        input_levels: restored.input_stack.len(),
        file_records: restored.files.len(),
        page_contents: restored.page_contents,
        page_head: restored.page_head.is_some(),
        total_pages: restored.total_pages,
        cur_list_empty: restored.cur_list.head.is_none(),
        clang: restored.cur_list.clang,
        cond_depth: restored.cond.depth(),
        save_depth: restored.eqtb.save_stack.len(),
        group_level: restored.eqtb.cur_level.get(),
    };
    if &found != boundary {
        failures.push(BoundaryViolation::Identity(
            "restored boundary report differs from the capsule".to_string(),
        ));
    }
    if !failures.is_empty() {
        return Err(CheckpointError::UnsupportedBoundary(failures));
    }
    Ok(restored)
}

fn format_name(format: lrs_kpse::Format) -> &'static str {
    use lrs_kpse::Format;
    match format {
        Format::Tex => "tex",
        Format::Tfm => "tfm",
        Format::Vf => "vf",
        Format::Type1 => "type1",
        Format::Enc => "enc",
        Format::Map => "map",
        Format::Fmt => "fmt",
        Format::Cnf => "cnf",
        Format::Bib => "bib",
        Format::Bst => "bst",
        Format::Pk => "pk",
        Format::OpenType => "opentype",
        Format::TrueType => "truetype",
        Format::Afm => "afm",
        Format::Base => "base",
        Format::Gf => "gf",
        Format::Mf => "mf",
        Format::Mp => "mp",
        Format::Mft => "mft",
        Format::Ofm => "ofm",
        Format::Ovf => "ovf",
        Format::Web2c => "web2c",
    }
}

fn dependency_format(kind: DependencyKind) -> lrs_kpse::Format {
    match kind {
        DependencyKind::Source | DependencyKind::Tfm => lrs_kpse::Format::Tfm,
        DependencyKind::FontMap => lrs_kpse::Format::Map,
        DependencyKind::Type1Font => lrs_kpse::Format::Type1,
        DependencyKind::Encoding => lrs_kpse::Format::Enc,
        DependencyKind::VirtualFont => lrs_kpse::Format::Vf,
    }
}

#[derive(Clone, Debug)]
struct LookupRule {
    format: lrs_kpse::Format,
    name: Vec<u8>,
    /// `None` is a recorded absence; a present entry must resolve to exactly
    /// this canonical path (the bytes were already revalidated by
    /// [`validate_dependencies`] before execution began).
    path: Option<String>,
}

struct LookupGuard {
    rules: Vec<LookupRule>,
    /// Captured owned output files are legitimate dynamic LaTeX inputs at
    /// `\enddocument`.  They are not immutable font dependencies: their bytes
    /// may have been appended by this attempt before the read.  Only a lookup
    /// resolving to exactly one of these canonical paths is allowed.
    owned_inputs: Vec<(Vec<u8>, String)>,
    violation: Option<String>,
    owned_outputs: std::collections::HashSet<PathBuf>,
}

thread_local! {
    static LOOKUP_GUARD: std::cell::RefCell<Option<LookupGuard>> =
        const { std::cell::RefCell::new(None) };
}

/// Install the closed continuation lookup contract.  It is active only while
/// `resume_and_finish` executes restored work; ordinary runs and capture are
/// untouched.
fn install_lookup_guard(dependencies: &[Dependency]) {
    let mut rules: Vec<LookupRule> = dependencies
        .iter()
        .filter(|dependency| dependency.kind != DependencyKind::Source)
        .map(|dependency| LookupRule {
            format: dependency_format(dependency.kind),
            name: dependency.name.clone(),
            path: if dependency.is_recorded_absence() {
                None
            } else {
                Some(dependency.path.clone())
            },
        })
        .collect();
    rules.sort_by(|a, b| {
        format_name(a.format)
            .cmp(format_name(b.format))
            .then_with(|| a.name.cmp(&b.name))
    });
    rules.dedup_by(|a, b| a.format == b.format && a.name == b.name);
    LOOKUP_GUARD.with(|guard| {
        *guard.borrow_mut() = Some(LookupGuard {
            rules,
            owned_inputs: Vec::new(),
            violation: None,
            owned_outputs: std::collections::HashSet::new(),
        })
    });
}

/// Install the loaded-format continuation contract: the recorded font/file
/// dependencies plus the captured dynamic owned output paths.
fn install_loaded_lookup_guard(dependencies: &[Dependency], aux_input: (Vec<u8>, String)) {
    install_loaded_lookup_guard_multi(dependencies, vec![aux_input]);
}

fn install_loaded_lookup_guard_multi(
    dependencies: &[Dependency],
    owned_inputs: Vec<(Vec<u8>, String)>,
) {
    install_lookup_guard(dependencies);
    LOOKUP_GUARD.with(|guard| {
        if let Some(guard) = guard.borrow_mut().as_mut() {
            guard.owned_inputs = owned_inputs;
        }
    });
}

fn clear_lookup_guard() {
    LOOKUP_GUARD.with(|guard| *guard.borrow_mut() = None);
}

fn lookup_violation() -> Option<String> {
    LOOKUP_GUARD.with(|guard| {
        guard
            .borrow()
            .as_ref()
            .and_then(|guard| guard.violation.clone())
    })
}

/// Resolver seam used by [`Host::find_file`] and [`Host::find_file_bytes`].
/// Returns false when the lookup is outside the capsule's recorded contract;
/// the caller then behaves as if the file was missing, and
/// `resume_and_finish` turns the recorded violation into a checkpoint error
/// with the log restored to its committed prefix.
pub(crate) fn checkpoint_host_lookup(
    format: lrs_kpse::Format,
    name: &[u8],
    resolved: Option<&Path>,
) -> bool {
    LOOKUP_GUARD.with(|guard| {
        let mut guard = guard.borrow_mut();
        let Some(guard) = guard.as_mut() else {
            return true;
        };
        if format == lrs_kpse::Format::Tex {
            if let Some((_, owned_path)) = guard
                .owned_inputs
                .iter()
                .find(|(owned_name, _)| name == owned_name.as_slice())
            {
                if resolved.is_some_and(|path| {
                    canonical(path)
                        .map(|canonical| display_path(&canonical) == *owned_path)
                        .unwrap_or(false)
                }) {
                    return true;
                }
                let expected = guard
                    .owned_inputs
                    .iter()
                    .map(|(_, path)| path.as_str())
                    .collect::<Vec<_>>()
                    .join(", ");
                guard.violation = Some(format!(
                    "captured owned input `{}` resolved outside its bound paths ({expected})",
                    String::from_utf8_lossy(name)
                ));
                return false;
            }
            if resolved.is_some_and(|path| {
                canonical(path)
                    .map(|canonical| {
                        let display = display_path(&canonical);
                        guard
                            .owned_inputs
                            .iter()
                            .any(|(_, owned_path)| owned_path == &display)
                    })
                    .unwrap_or(false)
            }) {
                return true;
            }
        }
        let Some(rule) = guard
            .rules
            .iter()
            .find(|rule| rule.format == format && rule.name == name)
        else {
            guard.violation = Some(format!(
                "unrecorded continuation lookup for {} `{}`",
                format_name(format),
                String::from_utf8_lossy(name)
            ));
            return false;
        };
        match (&rule.path, resolved) {
            (None, None) => true,
            (None, Some(path)) => {
                guard.violation = Some(format!(
                    "{} `{}` was absent at capture but now resolves to {}",
                    format_name(format),
                    String::from_utf8_lossy(name),
                    path.display()
                ));
                false
            }
            (Some(expected), Some(path)) => match canonical(path) {
                Ok(canonical) if display_path(&canonical) == *expected => true,
                Ok(canonical) => {
                    guard.violation = Some(format!(
                        "{} `{}` resolves to {}, captured {}",
                        format_name(format),
                        String::from_utf8_lossy(name),
                        canonical.display(),
                        expected
                    ));
                    false
                }
                Err(error) => {
                    guard.violation = Some(format!(
                        "{} `{}` cannot be canonicalized: {error}",
                        format_name(format),
                        String::from_utf8_lossy(name)
                    ));
                    false
                }
            },
            (Some(expected), None) => {
                guard.violation = Some(format!(
                    "{} `{}` no longer resolves (captured {expected})",
                    format_name(format),
                    String::from_utf8_lossy(name)
                ));
                false
            }
        }
    })
}

// Canonicalize the parent, not the final component: a dangling symlink must
// still count as an existing path, and an alias spelling such as ./file must
// retain the ownership of the same attempt-created directory entry.
fn output_identity(name: &str) -> Option<PathBuf> {
    let path = Path::new(name);
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    Some(std::fs::canonicalize(parent).ok()?.join(path.file_name()?))
}

/// Only files created successfully by this continuation can be reopened.
/// Existing user paths (including dangling symlinks) remain protected.
pub(crate) fn checkpoint_deny_existing_output(name: &str) -> bool {
    LOOKUP_GUARD.with(|guard| {
        let mut guard = guard.borrow_mut();
        let Some(guard) = guard.as_mut() else { return false; };
        if let Ok(metadata) = std::fs::symlink_metadata(name) {
            let owned = !metadata.file_type().is_symlink()
                && output_identity(name).is_some_and(|path| guard.owned_outputs.contains(&path));
            if !owned {
                guard.violation = Some(format!(
                    "output path `{name}` already exists and is not owned by this checkpoint attempt"
                ));
                return true;
            }
        }
        false
    })
}

/// Called only after File::create succeeds, so a failed open cannot confer
/// ownership of a pre-existing path on the attempt.
pub(crate) fn checkpoint_record_created_output(name: &str) {
    LOOKUP_GUARD.with(|guard| {
        if let Some(guard) = guard.borrow_mut().as_mut() {
            if let Some(path) = output_identity(name) {
                guard.owned_outputs.insert(path);
            }
        }
    });
}

fn rollback_uncommitted_resume(vm: &mut Vm, log_path: &Path, log_prefix: &[u8]) {
    vm.host.open_out.clear();
    vm.host.flush_log();
    vm.host.log_file = None;
    // Every removed path was absent before execution: PDF/aux are prevalidated
    // absent, and `openout` refuses pre-existing names while the guard is
    // active.
    let created = std::mem::take(&mut vm.host.created_out_files);
    for name in created {
        let _ = std::fs::remove_file(&name);
    }
    let _ = std::fs::remove_file(log_path.with_extension("pdf"));
    let _ = std::fs::remove_file(log_path.with_extension("aux"));
    let _ = std::fs::write(log_path, log_prefix);
}

fn apply_host(vm: &mut Vm, host: &HostIdentity) {
    vm.host.year = host.year;
    vm.host.month = host.month;
    vm.host.day = host.day;
    vm.host.time = host.time;
    vm.host.max_print_line = host.max_print_line;
    vm.host.translate_display = host.translate_display.clone();
    vm.host.xord.copy_from_slice(&host.xord);
    vm.host.xprn.copy_from_slice(&host.xprn);
    vm.host
        .checkpoint_set_source_date_epoch(host.source_date_epoch);
}

struct ResumeParts {
    output_dir: String,
    job_name: String,
    boundary: BoundaryReport,
    source: SourceIdentity,
    dependencies: Vec<Dependency>,
    host: HostIdentity,
    log: LogIdentity,
    state: FormatState,
}

enum ResumeSourceMode {
    /// Ordinary V2 contract: the complete source must be byte-identical.
    Full,
    /// V3 edit-prefix contract: raw consumed/buffered bytes are immutable;
    /// translated unread lines come from the current source.
    EditPrefix(EditPrefixIdentity),
}

/// Shared resume engine.  The private `ResumeSourceMode` is the only way to
/// select the edit contract; ordinary callers cannot reach this function with
/// a bypassed `SourceIdentity`.
fn resume_parts(
    vm: &mut Vm,
    parts: ResumeParts,
    source_path: &Path,
    mode: ResumeSourceMode,
) -> Result<ResumeOutcome, CheckpointError> {
    let ResumeParts {
        output_dir: captured_output_dir,
        job_name,
        boundary,
        source,
        dependencies,
        host,
        log,
        state,
    } = parts;
    check_fresh_vm(vm)?;
    let out_dir = output_dir()?;
    if display_path(&out_dir) != captured_output_dir {
        return Err(CheckpointError::EnvironmentMismatch {
            detail: format!(
                "output directory {} does not match captured {}",
                out_dir.display(),
                captured_output_dir
            ),
        });
    }
    if !simple_job_name(&job_name) {
        return Err(CheckpointError::InvalidCapsule(
            "job name is not a simple file stem".to_string(),
        ));
    }
    if state.job_name != job_name || state.log_name != format!("{}.log", job_name) {
        return Err(CheckpointError::InvalidCapsule(
            "capsule job/log identity is inconsistent".to_string(),
        ));
    }

    let edited_lines = match &mode {
        ResumeSourceMode::Full => {
            validate_source_identity(&source, source_path)?;
            None
        }
        ResumeSourceMode::EditPrefix(prefix) => {
            edit_aware::validate_profile_host(&host)?;
            Some(edit_aware::validate_source(
                prefix,
                &source,
                &state,
                source_path,
            )?)
        }
    };

    validate_dependencies(&dependencies, source_path)?;
    validate_environment(vm, &host, &out_dir)?;

    let log_path = out_dir.join(&log.log_name);
    let log_canonical = canonical(&log_path)?;
    if display_path(&log_canonical) != log.path {
        return Err(CheckpointError::LogMismatch {
            detail: format!(
                "log path {} does not match captured {}",
                log_canonical.display(),
                log.path
            ),
        });
    }
    let log_bytes = std::fs::read(&log_canonical)
        .map_err(|error| CheckpointError::io(&log_canonical, error))?;
    if log_bytes != log.prefix || log_bytes.len() as u64 != log.len {
        return Err(CheckpointError::LogMismatch {
            detail: format!(
                "log {} has {} bytes, captured prefix has {}; refusing to truncate or replay",
                log_canonical.display(),
                log_bytes.len(),
                log.prefix.len()
            ),
        });
    }

    let pdf_path = out_dir.join(format!("{}.pdf", job_name));
    let aux_path = out_dir.join(format!("{}.aux", job_name));
    if std::fs::symlink_metadata(&pdf_path).is_ok() {
        return Err(CheckpointError::OutputExists {
            path: display_path(&pdf_path),
        });
    }
    if std::fs::symlink_metadata(&aux_path).is_ok() {
        return Err(CheckpointError::OutputExists {
            path: display_path(&aux_path),
        });
    }

    // No output has been truncated or reopened up to this point.
    let mut restored = restore_state(state, &boundary)?;
    if let ResumeSourceMode::EditPrefix(prefix) = &mode {
        let current = edited_lines
            .as_ref()
            .expect("edit-prefix source validation returned no lines");
        edit_aware::validate_restored(&restored, prefix, current)?;
        // Keep every saved prefix line.  Only unread translated lines come
        // from the newly split current source; page/macro/register state is
        // retained from the capsule.
        let next = prefix.next_line as usize;
        restored.files[0].lines.truncate(next);
        restored.files[0].lines.extend_from_slice(&current[next..]);
    }
    apply_host(vm, &host);
    vm.host
        .open_log_append(&log_canonical.to_string_lossy())
        .map_err(|error| CheckpointError::io(&log_canonical, error))?;
    vm.state = restored;
    vm.log_opened = true;
    vm.log_name = log.log_name.clone();
    install_lookup_guard(&dependencies);
    vm.main_control_resume();
    if let Some(detail) = lookup_violation() {
        rollback_uncommitted_resume(vm, &log_canonical, &log.prefix);
        clear_lookup_guard();
        return Err(CheckpointError::ContinuationLookup {
            format: "continuation".to_string(),
            name: job_name.clone(),
            detail,
        });
    }
    if !vm.fatal {
        vm.final_cleanup();
    }
    if let Some(detail) = lookup_violation() {
        rollback_uncommitted_resume(vm, &log_canonical, &log.prefix);
        clear_lookup_guard();
        return Err(CheckpointError::ContinuationLookup {
            format: "continuation".to_string(),
            name: job_name.clone(),
            detail,
        });
    }
    vm.close_files_and_terminate();
    clear_lookup_guard();
    Ok(ResumeOutcome {
        job_name,
        log_path: log_canonical,
        pdf_path,
        aux_path,
        boundary,
    })
}

/// Validate the V2 capsule and environment, then resume in this fresh VM and
/// run the ordinary dispatcher/finalisation to completion.  The complete
/// source must still match byte-for-byte.
pub(crate) fn resume_and_finish(
    vm: &mut Vm,
    capsule: CheckpointCapsule,
    source_path: &Path,
) -> Result<ResumeOutcome, CheckpointError> {
    check_header(&capsule)?;
    let CheckpointCapsule {
        output_dir,
        job_name,
        boundary,
        source,
        dependencies,
        host,
        log,
        state,
        ..
    } = capsule;
    resume_parts(
        vm,
        ResumeParts {
            output_dir,
            job_name,
            boundary,
            source,
            dependencies,
            host,
            log,
            state,
        },
        source_path,
        ResumeSourceMode::Full,
    )
}

#[cfg(test)]
pub(crate) mod test_hook {
    use super::*;
    use crate::ids::CsId;
    use std::cell::RefCell;

    #[derive(Clone, Debug, Default)]
    pub(crate) struct Outcome {
        pub fired: bool,
        pub captured_bytes: usize,
        pub boundary: String,
        pub rejection: Option<String>,
    }

    enum Mode {
        Capture {
            capsule: PathBuf,
        },
        CaptureEdit {
            capsule: PathBuf,
        },
        CaptureLoaded {
            capsule: PathBuf,
        },
        CaptureLoadedEdit {
            capsule: PathBuf,
        },
        CaptureLoadedAux {
            capsule: PathBuf,
        },
        CaptureLoadedPara {
            capsule: PathBuf,
        },
        CaptureLoadedPdf {
            capsule: PathBuf,
            corrupt_geometry: bool,
        },
        CaptureLoadedTwoOutput {
            capsule: PathBuf,
            corrupt_geometry: bool,
        },
        CaptureLoadedTwoOutputEdit {
            capsule: PathBuf,
            reject_continue: bool,
        },
        /// Test-only validation probe: run the loaded capture validator at the
        /// marker but consume/write nothing, then continue in the same VM.
        ProbeLoaded,
        RejectContinue,
    }

    struct Armed {
        trigger: CsId,
        source: PathBuf,
        mode: Mode,
    }

    thread_local! {
        static ARMED: RefCell<Option<Armed>> = const { RefCell::new(None) };
        static OUTCOME: RefCell<Outcome> = const { RefCell::new(Outcome {
            fired: false,
            captured_bytes: 0,
            boundary: String::new(),
            rejection: None,
        }) };
    }

    fn arm(trigger: CsId, source: PathBuf, mode: Mode) {
        ARMED.with(|armed| {
            *armed.borrow_mut() = Some(Armed {
                trigger,
                source,
                mode,
            })
        });
        OUTCOME.with(|outcome| *outcome.borrow_mut() = Outcome::default());
    }

    pub(crate) fn arm_capture(trigger: CsId, source: PathBuf, capsule: PathBuf) {
        arm(trigger, source, Mode::Capture { capsule });
    }

    pub(crate) fn arm_capture_edit(trigger: CsId, source: PathBuf, capsule: PathBuf) {
        arm(trigger, source, Mode::CaptureEdit { capsule });
    }

    pub(crate) fn arm_capture_loaded(trigger: CsId, source: PathBuf, capsule: PathBuf) {
        arm(trigger, source, Mode::CaptureLoaded { capsule });
    }

    pub(crate) fn arm_capture_loaded_edit(trigger: CsId, source: PathBuf, capsule: PathBuf) {
        arm(trigger, source, Mode::CaptureLoadedEdit { capsule });
    }

    pub(crate) fn arm_capture_loaded_aux(trigger: CsId, source: PathBuf, capsule: PathBuf) {
        arm(trigger, source, Mode::CaptureLoadedAux { capsule });
    }

    pub(crate) fn arm_capture_loaded_para(trigger: CsId, source: PathBuf, capsule: PathBuf) {
        arm(trigger, source, Mode::CaptureLoadedPara { capsule });
    }

    pub(crate) fn arm_capture_loaded_pdf(
        trigger: CsId,
        source: PathBuf,
        capsule: PathBuf,
        corrupt_geometry: bool,
    ) {
        arm(
            trigger,
            source,
            Mode::CaptureLoadedPdf {
                capsule,
                corrupt_geometry,
            },
        );
    }

    pub(crate) fn arm_probe_loaded(trigger: CsId, source: PathBuf) {
        arm(trigger, source, Mode::ProbeLoaded);
    }

    pub(crate) fn arm_capture_loaded_two_output(
        trigger: CsId,
        source: PathBuf,
        capsule: PathBuf,
        corrupt_geometry: bool,
    ) {
        arm(
            trigger,
            source,
            Mode::CaptureLoadedTwoOutput {
                capsule,
                corrupt_geometry,
            },
        );
    }

    pub(crate) fn arm_capture_loaded_two_output_edit(
        trigger: CsId,
        source: PathBuf,
        capsule: PathBuf,
        reject_continue: bool,
    ) {
        arm(
            trigger,
            source,
            Mode::CaptureLoadedTwoOutputEdit {
                capsule,
                reject_continue,
            },
        );
    }

    pub(crate) fn arm_reject_continue(trigger: CsId, source: PathBuf) {
        arm(trigger, source, Mode::RejectContinue);
    }

    pub(crate) fn outcome() -> Outcome {
        OUTCOME.with(|outcome| outcome.borrow().clone())
    }

    /// Called at the top of the main loop before the next token is fetched.
    /// The trigger only chooses this call site; `capture` revalidates the
    /// complete profile from live state.
    pub(crate) fn step(vm: &mut Vm) {
        let matches = ARMED.with(|armed| {
            armed
                .borrow()
                .as_ref()
                .is_some_and(|armed| armed.trigger == vm.cur_cs && vm.cur_cmd == crate::cmd::RELAX)
        });
        if !matches {
            return;
        }
        let Some(armed) = ARMED.with(|armed| armed.borrow_mut().take()) else {
            return;
        };
        let result: Result<(usize, String), CheckpointError> = match &armed.mode {
            Mode::Capture { capsule: path } => {
                capture(vm, &armed.source).and_then(|(capsule, boundary)| {
                    write_capsule(path, &capsule).map(|bytes| (bytes, boundary.to_string()))
                })
            }
            Mode::CaptureEdit { capsule: path } => {
                edit_aware::capture(vm, &armed.source).and_then(|(capsule, boundary)| {
                    edit_aware::write_capsule(path, &capsule)
                        .map(|bytes| (bytes, boundary.to_string()))
                })
            }
            Mode::CaptureLoaded { capsule: path } => loaded::capture_loaded(vm, &armed.source)
                .and_then(|(capsule, boundary)| {
                    loaded::write_loaded_capsule(path, &capsule)
                        .map(|bytes| (bytes, boundary.to_string()))
                }),
            Mode::CaptureLoadedEdit { capsule: path } => {
                loaded_edit::capture_loaded_edit(vm, &armed.source).and_then(
                    |(capsule, boundary)| {
                        loaded_edit::write_loaded_edit_capsule(path, &capsule)
                            .map(|bytes| (bytes, boundary.to_string()))
                    },
                )
            }
            Mode::CaptureLoadedAux { capsule: path } => {
                loaded_aux::capture_loaded_aux(vm, &armed.source).and_then(|(capsule, boundary)| {
                    loaded_aux::write_loaded_aux_capsule(path, &capsule)
                        .map(|bytes| (bytes, boundary.to_string()))
                })
            }
            Mode::CaptureLoadedPara { capsule: path } => {
                loaded_para::capture_loaded_para(vm, &armed.source).and_then(
                    |(capsule, boundary)| {
                        loaded_para::write_loaded_para_capsule(path, &capsule)
                            .map(|bytes| (bytes, boundary.to_string()))
                    },
                )
            }
            Mode::CaptureLoadedPdf {
                capsule: path,
                corrupt_geometry,
            } => {
                if *corrupt_geometry && !loaded_pdf::corrupt_first_startlink_geometry(vm) {
                    Err(CheckpointError::InvalidCapsule(
                        "test hook found no StartLink geometry to corrupt".to_string(),
                    ))
                } else {
                    loaded_pdf::capture_loaded_pdf(vm, &armed.source).and_then(
                        |(capsule, boundary)| {
                            loaded_pdf::write_loaded_pdf_capsule(path, &capsule)
                                .map(|bytes| (bytes, boundary.to_string()))
                        },
                    )
                }
            }
            Mode::CaptureLoadedTwoOutput {
                capsule: path,
                corrupt_geometry,
            } => {
                if *corrupt_geometry {
                    let ids: Vec<_> = vm.state.nodes.live_nodes().map(|(id, _)| id).collect();
                    let mut corrupted = false;
                    for id in ids {
                        if let Some(crate::nodes::Node::Whatsit(
                            crate::nodes::Whatsit::Pdf(
                                crate::nodes::PdfWhatsit::StartLink { geometry, .. },
                            ),
                        )) = vm.state.nodes.get_mut(id)
                        {
                            geometry.words[0] = geometry.words[0].wrapping_add(1);
                            corrupted = true;
                            break;
                        }
                    }
                    if !corrupted {
                        return;
                    }
                }
                loaded_two_output::capture_loaded_two_output(vm, &armed.source).and_then(
                    |(capsule, boundary)| {
                        loaded_two_output::write_loaded_two_output_capsule(path, &capsule)
                            .map(|bytes| (bytes, boundary.to_string()))
                    },
                )
            }
            Mode::CaptureLoadedTwoOutputEdit { capsule: path, .. } => {
                loaded_two_output_edit::capture_loaded_two_output_edit(vm, &armed.source)
                    .and_then(|(capsule, boundary)| {
                        loaded_two_output_edit::write_loaded_two_output_edit_capsule(
                            path, &capsule,
                        )
                        .map(|bytes| (bytes, boundary.to_string()))
                    })
            }
            Mode::ProbeLoaded => {
                loaded::validate_loaded_capture(vm).map(|(_, boundary)| (0, boundary.to_string()))
            }
            Mode::RejectContinue => {
                capture(vm, &armed.source).map(|(_, boundary)| (0, boundary.to_string()))
            }
        };
        match result {
            Ok((bytes, boundary)) => {
                OUTCOME.with(|outcome| {
                    let mut outcome = outcome.borrow_mut();
                    outcome.fired = true;
                    outcome.captured_bytes = bytes;
                    outcome.boundary = boundary.clone();
                });
                eprintln!("checkpoint-test: captured {bytes} bytes at {boundary}");
                if matches!(
                    &armed.mode,
                    Mode::Capture { .. }
                        | Mode::CaptureEdit { .. }
                        | Mode::CaptureLoaded { .. }
                        | Mode::CaptureLoadedEdit { .. }
                        | Mode::CaptureLoadedAux { .. }
                        | Mode::CaptureLoadedPara { .. }
                        | Mode::CaptureLoadedPdf { .. }
                        | Mode::CaptureLoadedTwoOutput { .. }
                        | Mode::CaptureLoadedTwoOutputEdit { .. }
                ) {
                    // The capture session ends exactly at the boundary;
                    // no finalisation may append to the committed log
                    // prefix or create output files.
                    std::process::exit(0);
                }
            }
            Err(error) => {
                let text = format!("{error:?}");
                OUTCOME.with(|outcome| {
                    let mut outcome = outcome.borrow_mut();
                    outcome.fired = true;
                    outcome.rejection = Some(text.clone());
                });
                eprintln!("checkpoint-test: boundary rejected: {error}");
                let reject_continue = matches!(
                    &armed.mode,
                    Mode::CaptureLoadedTwoOutputEdit {
                        reject_continue: true,
                        ..
                    }
                );
                if !reject_continue
                    && matches!(
                        &armed.mode,
                        Mode::Capture { .. }
                            | Mode::CaptureEdit { .. }
                            | Mode::CaptureLoaded { .. }
                            | Mode::CaptureLoadedEdit { .. }
                            | Mode::CaptureLoadedAux { .. }
                            | Mode::CaptureLoadedPara { .. }
                            | Mode::CaptureLoadedPdf { .. }
                            | Mode::CaptureLoadedTwoOutput { .. }
                            | Mode::CaptureLoadedTwoOutputEdit { .. }
                    )
                {
                    std::process::exit(20);
                }
            }
        }
    }
}

mod edit_aware;
mod loaded;
mod loaded_aux;
mod loaded_edit;
mod loaded_para;
mod loaded_pdf;
mod loaded_two_output;
mod loaded_two_output_edit;

#[cfg(test)]
mod tests;
