//! Explicit loaded-format LaTeX continuation profile.
//!
//! This is a separate, versioned crate-private capsule family.  It is neither
//! a relaxation of the INITEX V2/V3 profiles nor a general checkpoint API: it
//! accepts one genuine loaded-format `article` run, one unchanged main source,
//! and exactly one open auxiliary output stream.  `load_format` is never
//! called on resume; the fresh process loads the same format ordinarily and
//! the profile validates the bytes that loader actually read.

use super::*;
use crate::cmd::VMODE;
use crate::eqtb::{Level, Payload, END_LINE_CHAR_CODE, PDF_OUTPUT_CODE, TOP_SKIP_CODE};
use crate::nodes::PAGE_BOX_THERE;
use crate::{InputName, LexState, NORMAL, READ_CLOSED, State, Vm};
use serde::{Deserialize, Serialize};
use std::io::{BufWriter, Seek, Write};
use std::path::{Path, PathBuf};

pub(crate) const LOADED_CAPSULE_MAGIC: [u8; 8] = *b"LRSCKPT6";
pub(crate) const LOADED_CAPSULE_VERSION: u32 = 6;
pub(crate) const LOADED_PROFILE_NAME: &str =
    "loaded-format-stable-vmode-latex-article-oneaux";
pub(crate) const LOADED_PROFILE_VERSION: u32 = 4;
/// The `-r4` suffix marks persisted per-receipt raw-file dependency
/// validation and original-observation auxiliary ownership (on top of the r3
/// capture-time revalidation and r2 source/history/auxiliary-acquisition
/// contract).  No V5 frame or payload is accepted.
pub(crate) const LOADED_ENGINE_IDENTITY: &str = concat!(
    "lrs-vm/",
    env!("CARGO_PKG_VERSION"),
    "/schema-33/checkpoint-v6-loaded-format-oneaux-r4"
);

const LOADED_FRAME_MAGIC: &[u8; 8] = b"LRSCKFR6";
const LOADED_FRAME_HEADER_LEN: usize = 8 + 8 + 32;

/// The LaTeX main auxiliary write register.  Binding the open stream id to
/// this register value is what makes a mutated capsule stream id detectable:
/// the restored state would otherwise close/write a different stream.
const MAIN_AUX_REGISTER: &[u8] = b"@mainaux";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct FileIdentity {
    pub index: usize,
    pub path: String,
    pub len: u64,
    pub sha256: [u8; 32],
    /// The first record is the one main source.
    pub main: bool,
    /// SHA-256 of the translated `FileData.lines` the interpreter actually
    /// consumed, length-prefixed per line.  Capture requires the current disk
    /// bytes to translate to exactly these lines; resume requires the
    /// restored `FileData` lines to hash to this value.
    pub lines_sha256: [u8; 32],
    /// The retained `FileData.next` cursor at capture.
    pub next: usize,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct AuxStreamIdentity {
    pub id: u8,
    /// Exact path spelling passed to the successful `\openout`.
    pub name: String,
    /// Canonical identity of that path at capture.
    pub path: String,
    /// Durable prefix length after flushing the live stream.
    pub len: u64,
    pub sha256: [u8; 32],
    /// The exact durable prefix bytes, the only auxiliary input to resume.
    pub prefix: Vec<u8>,
    /// Flushed stream position; must equal `len` (no buffered tail).
    pub position: u64,
    /// Value of LaTeX's `\@mainaux` count register at capture.
    pub register_value: i32,
}

/// V8-only proof that the pre-existing main auxiliary was this run's input
/// before `\openout` truncated it.  The exact bytes, canonical identity and
/// read-time metadata come from the ordinary `start_input` seam, not from a
/// later disk read or from normalized `FileData` lines.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct AuxInputBaseline {
    /// `FileData` record the read produced.
    pub file_index: usize,
    /// Canonical path of the file actually read.
    pub path: String,
    /// Raw bytes actually read.
    pub bytes: Vec<u8>,
    pub len: u64,
    pub sha256: [u8; 32],
    /// Modification time in seconds observed at the read.
    pub modified: Option<i64>,
    /// Digest of the translated lines the read produced.
    pub lines_sha256: [u8; 32],
    /// Runtime order of the input read.
    pub read_seq: u64,
    /// Runtime order of the successful `\openout` that truncated that path.
    pub open_seq: u64,
    /// Stream id of that output open; must equal the captured `@mainaux` id.
    pub open_stream: u8,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct LoadedBoundaryReport {
    pub mode: i32,
    pub input_levels: usize,
    pub file_records: usize,
    pub active_file: usize,
    pub input_index: u32,
    pub input_start: usize,
    pub input_loc: usize,
    pub input_limit: usize,
    pub input_token_len: usize,
    pub input_backed_up: bool,
    /// 1-based current line number of the top file input.
    pub input_line: i32,
    /// The current line-buffer base cursor (`state.first`).
    pub input_first: usize,
    /// SHA-256 of the complete captured input buffer.
    pub buffer_sha256: [u8; 32],
    pub file_next: usize,
    pub page_contents: u8,
    pub page_head: bool,
    pub page_total: i32,
    pub total_pages: i32,
    pub clang: i32,
    pub cond_depth: usize,
    pub save_depth: usize,
    pub group_level: u16,
    pub interaction: u8,
}

impl std::fmt::Display for LoadedBoundaryReport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "mode={} input_levels={} files={} active_file={} file_next={} \
             input_index={} start={} loc={} limit={} token_len={} backed_up={} \
             input_line={} input_first={} buffer_sha256={} \
             page_contents={} page_head={} page_total={} total_pages={} \
             clang={} cond_depth={} save_depth={} group_level={} interaction={}",
            self.mode,
            self.input_levels,
            self.file_records,
            self.active_file,
            self.file_next,
            self.input_index,
            self.input_start,
            self.input_loc,
            self.input_limit,
            self.input_token_len,
            self.input_backed_up,
            self.input_line,
            self.input_first,
            hex(&self.buffer_sha256),
            self.page_contents,
            self.page_head,
            self.page_total,
            self.total_pages,
            self.clang,
            self.cond_depth,
            self.save_depth,
            self.group_level,
            self.interaction,
        )
    }
}

/// New V4 envelope.  The inner `state` is the unchanged schema-33 DTO; the
/// envelope carries loaded-format/aux/file provenance that the DTO cannot.
#[derive(Serialize, Deserialize)]
pub(crate) struct LoadedCheckpointCapsule {
    pub magic: [u8; 8],
    pub version: u32,
    pub engine: String,
    pub profile: String,
    pub profile_version: u32,
    pub output_dir: String,
    pub job_name: String,
    pub boundary: LoadedBoundaryReport,
    pub source: SourceIdentity,
    pub file_history: Vec<FileIdentity>,
    /// Per-request raw-file utility receipts, including their original
    /// target/ownership identity.  Resume re-observes every external receipt
    /// before State is restored.
    pub raw_files: Vec<crate::RawFileObservation>,
    pub dependencies: Vec<Dependency>,
    pub format: LoadedFormatIdentity,
    pub host: HostIdentity,
    pub log: LogIdentity,
    pub aux: AuxStreamIdentity,
    pub state: FormatState,
}

pub(super) fn loaded_aux_register(state: &State) -> Option<i32> {
    let cs = state.eqtb.lookup(MAIN_AUX_REGISTER)?;
    match state.eqtb.payload(cs) {
        Payload::Int(value) | Payload::Char(value) => Some(*value),
        Payload::IntReg(index) => Some(state.eqtb.int_regs.get(*index)),
        _ => None,
    }
}

/// Hash a translated line list with unambiguous per-line framing.  The
/// digest is serialized in the V4 file history and checked on both capture
/// (against the normal input seam's current translation) and resume (against
/// the restored `FileData.lines`).
pub(super) fn lines_sha256(lines: &[Vec<u8>]) -> [u8; 32] {
    let mut data = Vec::new();
    data.extend_from_slice(&(lines.len() as u64).to_le_bytes());
    for line in lines {
        data.extend_from_slice(&(line.len() as u64).to_le_bytes());
        data.extend_from_slice(line);
    }
    sha256(&data)
}

/// The current top file line must still be exactly the line stored in its
/// `FileData` record, with the configured `\endlinechar` at the buffer end.
/// This associates the live cursor/buffer with the source/history contract
/// instead of authenticating arbitrary State.
pub(super) fn check_loaded_input_line(state: &State) -> Vec<BoundaryViolation> {
    let mut failures = Vec::new();
    let Some(top) = state.input_stack.last() else {
        return failures;
    };
    let InputName::File(index) = &top.name else {
        return failures;
    };
    let Some(file) = state.files.get(*index as usize) else {
        failures.push(BoundaryViolation::Input(format!(
            "current input file index {index} has no FileData record"
        )));
        return failures;
    };
    if top.line < 1 || top.line as usize > file.lines.len() {
        failures.push(BoundaryViolation::Input(format!(
            "current input line {} is outside file record {index} ({} lines)",
            top.line,
            file.lines.len()
        )));
        return failures;
    }
    let line = &file.lines[top.line as usize - 1];
    let endline = state.eqtb.int_par(END_LINE_CHAR_CODE);
    let active = (0..=255).contains(&endline);
    let content_end = if active {
        top.limit
    } else {
        top.limit.saturating_add(1)
    };
    if top.start > content_end || content_end > state.buffer.len() {
        failures.push(BoundaryViolation::Input(format!(
            "current line buffer bounds are inconsistent: start={} limit={} buffer={}",
            top.start,
            top.limit,
            state.buffer.len()
        )));
        return failures;
    }
    if state.buffer.get(top.start..content_end) != Some(line.as_slice()) {
        failures.push(BoundaryViolation::Input(format!(
            "current buffer line {} does not match the retained FileData line",
            top.line
        )));
    }
    if active {
        if state.buffer.get(top.limit) != Some(&(endline as u8)) {
            failures.push(BoundaryViolation::Input(
                "current buffer does not end with the configured \\endlinechar".to_string(),
            ));
        }
    }
    failures
}

pub(super) fn check_loaded_state(
    state: &State,
    format: &LoadedFormatIdentity,
) -> Vec<BoundaryViolation> {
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

    // The profile requires the main file itself at the call site.  A live
    // macro/token-list frame would need a different cursor contract; it is
    // rejected here rather than applying the file-buffer formula to it.
    if state.input_stack.len() != 2 {
        failures.push(BoundaryViolation::Input(format!(
            "input stack has {} levels, expected terminal + one main file",
            state.input_stack.len()
        )));
    }
    if state
        .input_stack
        .first()
        .is_none_or(|level| !matches!(&level.name, InputName::Terminal))
    {
        failures.push(BoundaryViolation::Input(
            "bottom input level is not the terminal".to_string(),
        ));
    }
    match state.input_stack.last() {
        Some(top) => {
            if !matches!(&top.name, InputName::File(0)) {
                failures.push(BoundaryViolation::Input(format!(
                    "top input is {:?}, not the main file record",
                    top.name
                )));
            }
            if top.state == LexState::TokenList || top.token_list_len() != 0 {
                failures.push(BoundaryViolation::Input(
                    "top input holds a live token list".to_string(),
                ));
            }
            if top.is_backed_up_token() {
                failures.push(BoundaryViolation::Input(
                    "top input has a backed-up token".to_string(),
                ));
            }
            if top.index as usize != state.in_open {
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
    if state.in_open != 1 {
        failures.push(BoundaryViolation::Input(format!(
            "in_open is {}, expected one active main file",
            state.in_open
        )));
    }
    if state.files.is_empty() {
        failures.push(BoundaryViolation::Input(
            "no retained FileData history".to_string(),
        ));
    }
    for (index, file) in state.files.iter().enumerate() {
        if file.next > file.lines.len() {
            failures.push(BoundaryViolation::Input(format!(
                "file record {index} cursor {} exceeds {} lines",
                file.next,
                file.lines.len()
            )));
        }
        if file.display.is_empty() {
            failures.push(BoundaryViolation::Input(format!(
                "file record {index} has no display path"
            )));
        }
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
    if state.page_contents != PAGE_BOX_THERE || state.page_head.is_none() {
        failures.push(BoundaryViolation::Page(
            "the unshipped first paragraph page box is missing".to_string(),
        ));
    }
    let topskip = state.eqtb.glue_par(TOP_SKIP_CODE).width;
    if state.page_total < topskip || !page_has_content(state) {
        failures.push(BoundaryViolation::Page(format!(
            "page_total {} / content does not hold the first paragraph (topskip {topskip})",
            state.page_total
        )));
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

    if !state.etex {
        failures.push(BoundaryViolation::Environment(
            "profile requires the e-TeX interpreter".to_string(),
        ));
    }
    if state.eqtb.int_par(PDF_OUTPUT_CODE) != 1 {
        failures.push(BoundaryViolation::Environment(
            "profile requires \\pdfoutput=1".to_string(),
        ));
    }
    if state.format_ident != format.format_ident
        || state.format_ident == FORMAT_IDENT_INITEX
        || !state.format_ident.contains("preloaded format=")
    {
        failures.push(BoundaryViolation::Environment(format!(
            "state format identity {:?} does not match the loaded format {:?}",
            state.format_ident, format.format_ident
        )));
    }
    if format.interaction != state.interaction {
        failures.push(BoundaryViolation::Environment(format!(
            "loaded format interaction {} differs from captured run interaction {}",
            format.interaction, state.interaction
        )));
    }
    if state.done || state.fatal {
        failures.push(BoundaryViolation::Environment(
            "job is already finished or fatal".to_string(),
        ));
    }
    failures.extend(check_loaded_input_line(state));
    failures
}

/// Canonical byte identity of a present path, matching the stamp made when
/// the primitive executed.
fn canonical_target_bytes(path: &Path) -> Vec<u8> {
    let canonical = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    crate::observation_path_bytes(&canonical)
}

/// Resolve a stored request through the ordinary lookup seam and return its
/// current canonical byte identity.  This is used only to check that an
/// original owned-aux spelling still denotes the same captured output; it is
/// never used to *infer* original ownership.
pub(super) fn current_request_target(request: &str) -> Option<Vec<u8>> {
    crate::pdfutil::find_input(request).map(|path| canonical_target_bytes(&path))
}

/// Re-run one recorded file utility against the current disk.  The result
/// bytes are computed through the same pdfutil path as the primitive, so the
/// comparison covers size, MD5 bytes, modification date and dumped bytes
/// (including the offset/length range).  The returned path is canonicalized
/// so it can be compared with the observation-time stamp.
pub(super) fn reproduce_raw_observation(
    vm: &Vm,
    observation: &crate::RawFileObservation,
) -> (Option<Vec<u8>>, Vec<u8>) {
    let (path, result) = match observation.utility {
        crate::RawFileUtility::Md5File => {
            let (path, digest) = crate::pdfutil::md5_file_observed(&observation.request);
            (path, digest.unwrap_or_default())
        }
        crate::RawFileUtility::FileSize => {
            let (path, size) = crate::pdfutil::file_size_observed(&observation.request);
            (
                path,
                size.map(|n| n.to_string().into_bytes()).unwrap_or_default(),
            )
        }
        crate::RawFileUtility::FileModDate => {
            let path = crate::pdfutil::find_input(&observation.request);
            let result = match &path {
                Some(path) => {
                    crate::pdfutil::file_mod_date(&vm.pdf, &vm.host, path).into_bytes()
                }
                None => Vec::new(),
            };
            (path, result)
        }
        crate::RawFileUtility::FileDump => {
            if observation.length == 0 {
                (None, Vec::new())
            } else {
                let (path, dump) = crate::pdfutil::file_dump_observed(
                    &observation.request,
                    observation.offset,
                    observation.length,
                );
                (path, dump.unwrap_or_default())
            }
        }
    };
    (path.as_deref().map(canonical_target_bytes), result)
}

/// The exact live auxiliary output this capture/validation can own, if any:
/// exactly one created-new output stream whose opened and created canonical
/// paths are `$cwd/<job>.aux`.
fn live_main_aux_target(vm: &Vm) -> Option<Vec<u8>> {
    let mut ids: Vec<u8> = vm.host.open_out.keys().copied().collect();
    ids.sort_unstable();
    if ids.len() != 1 || vm.host.created_out_files.len() != 1 {
        return None;
    }
    let id = ids[0];
    if !vm.host.open_out_created_new.get(&id).copied().unwrap_or(false) {
        return None;
    }
    let name = vm.host.open_out_paths.get(&id)?;
    let opened = canonical(Path::new(name)).ok()?;
    let created = canonical(Path::new(&vm.host.created_out_files[0])).ok()?;
    if opened != created {
        return None;
    }
    let cwd = std::env::current_dir().ok()?;
    let aux_name = format!("{}.aux", vm.state.job_name);
    if opened.parent() != Some(cwd.as_path())
        || opened.file_name().and_then(|name| name.to_str()) != Some(aux_name.as_str())
    {
        return None;
    }
    Some(crate::observation_path_bytes(&opened))
}

pub(super) fn raw_file_role_failure(observation: &crate::RawFileObservation) -> Option<String> {
    match (&observation.target, &observation.role) {
        (crate::RawFileTarget::Present(target), crate::RawFileRole::OwnedAux { expected }) => {
            if target != expected {
                Some(format!(
                    "{} observation for {:?} carries an owned-aux target that disagrees \
                     with its original expected auxiliary identity",
                    observation.utility.as_str(),
                    observation.request
                ))
            } else if !Path::new(&crate::observation_path(expected)).is_absolute() {
                Some(format!(
                    "{} observation for {:?} has a non-absolute original auxiliary identity",
                    observation.utility.as_str(),
                    observation.request
                ))
            } else {
                None
            }
        }
        (crate::RawFileTarget::Missing, crate::RawFileRole::OwnedAux { expected }) => {
            if !Path::new(&crate::observation_path(expected)).is_absolute() {
                Some(format!(
                    "{} observation for {:?} has a non-absolute original auxiliary identity",
                    observation.utility.as_str(),
                    observation.request
                ))
            } else {
                None
            }
        }
        (crate::RawFileTarget::Missing, crate::RawFileRole::External)
        | (crate::RawFileTarget::Present(_), crate::RawFileRole::External) => None,
        (crate::RawFileTarget::Missing, crate::RawFileRole::OwnedOut { expected })
        | (crate::RawFileTarget::Present(_), crate::RawFileRole::OwnedOut { expected }) => {
            if Path::new(&crate::observation_path(expected)).is_absolute() {
                None
            } else {
                Some(format!(
                    "{} observation for {:?} has a non-absolute second-output identity",
                    observation.utility.as_str(),
                    observation.request
                ))
            }
        }
    }
}

pub(super) fn external_receipt_failure(
    observation: &crate::RawFileObservation,
    now_path: Option<Vec<u8>>,
    now_result: &[u8],
) -> Option<String> {
    let expected_path = match &observation.target {
        crate::RawFileTarget::Missing => None,
        crate::RawFileTarget::Present(target) => Some(target.clone()),
    };
    if now_path != expected_path
        || now_result.len() != observation.result_len
        || sha256(now_result) != observation.result_sha256
    {
        return Some(format!(
            "pre-capture {} observation for {:?} no longer matches the current file \
             (path, bytes or metadata changed); the retained result cannot be bound to \
             this disk state",
            observation.utility.as_str(),
            observation.request
        ));
    }
    None
}

/// The one captured auxiliary is an output this run owns.  TeX may probe its
/// size/date/digest/anchor state before later writes; native execution has the
/// same early snapshot in State, and capture validates the opened canonical
/// path and durable prefix.  The exemption is granted only to a receipt whose
/// ORIGINAL observation named that same auxiliary, never by re-resolving an
/// arbitrary old spelling at capture.
pub(crate) fn check_raw_file_observations(vm: &Vm) -> Vec<BoundaryViolation> {
    let mut failures = Vec::new();
    if vm.raw_file_observation_overflow {
        failures.push(BoundaryViolation::RawFile(
            "more than 1024 distinct pre-capture raw-file utility observations cannot be \
             represented by this profile"
                .to_string(),
        ));
        return failures;
    }
    let live_aux = live_main_aux_target(vm);
    for observation in &vm.raw_file_observations {
        if let Some(detail) = raw_file_role_failure(observation) {
            failures.push(BoundaryViolation::RawFile(detail));
            continue;
        }
        match &observation.role {
            crate::RawFileRole::OwnedAux { expected } => {
                // When no single created-new aux output is live, the
                // structural capture boundary (open-stream/aux ownership
                // checks) owns the refusal reason; the post-capture aux
                // agreement below still binds the exemption to the capsule.
                if let Some(live_aux) = &live_aux {
                    if live_aux != expected {
                        failures.push(BoundaryViolation::RawFile(format!(
                            "{} observation for {:?} was stamped for the auxiliary at {}, \
                             but the captured auxiliary is {}",
                            observation.utility.as_str(),
                            observation.request,
                            Path::new(&crate::observation_path(expected)).display(),
                            Path::new(&crate::observation_path(live_aux)).display()
                        )));
                        continue;
                    }
                }
                // An original owned-aux spelling must still denote that same
                // controlled output.  A retargeted alias or replaced path is
                // not allowed to inherit the exemption.
                match current_request_target(&observation.request) {
                    Some(now) if &now == expected => {}
                    _ => failures.push(BoundaryViolation::RawFile(format!(
                        "{} observation for {:?} originally owned the auxiliary at {}, but \
                         the request now resolves elsewhere or is missing; the exemption \
                         cannot be transferred to a new external file",
                        observation.utility.as_str(),
                        observation.request,
                        Path::new(&crate::observation_path(expected)).display()
                    ))),
                }
            }
            crate::RawFileRole::External => {
                let (path, result) = reproduce_raw_observation(vm, observation);
                if let Some(detail) =
                    external_receipt_failure(observation, path, &result)
                {
                    failures.push(BoundaryViolation::RawFile(detail));
                }
            }
            crate::RawFileRole::OwnedOut { .. } => failures.push(BoundaryViolation::RawFile(
                format!(
                    "{} observation for {:?} names a second owned output, which this older \
                     profile does not accept",
                    observation.utility.as_str(),
                    observation.request
                ),
            )),
        }
    }
    failures
}

/// After `capture_aux` has validated the one opened/created/prefix-bound
/// auxiliary, every persisted owned-aux receipt must name exactly that
/// canonical target.  This is the agreement between the exemption's original
/// identity and the capsule's actual auxiliary binding.
fn check_owned_aux_receipts_agree(
    receipts: &[crate::RawFileObservation],
    aux: &AuxStreamIdentity,
) -> Vec<BoundaryViolation> {
    let aux_path = match canonical(Path::new(&aux.path)) {
        Ok(path) => crate::observation_path_bytes(&path),
        Err(_) => {
            return vec![BoundaryViolation::RawFile(format!(
                "captured auxiliary {:?} has no canonical identity for raw-file receipts",
                aux.path
            ))]
        }
    };
    let mut failures = Vec::new();
    for observation in receipts {
        if let crate::RawFileRole::OwnedAux { expected } = &observation.role {
            if expected != &aux_path {
                failures.push(BoundaryViolation::RawFile(format!(
                    "{} observation for {:?} was stamped for auxiliary {}, but capture \
                     bound {}",
                    observation.utility.as_str(),
                    observation.request,
                    Path::new(&crate::observation_path(expected)).display(),
                    Path::new(&crate::observation_path(&aux_path)).display()
                )));
            }
        } else if matches!(&observation.role, crate::RawFileRole::OwnedOut { .. }) {
            failures.push(BoundaryViolation::RawFile(format!(
                "{} observation for {:?} names a second owned output, which this older \
                 profile does not accept",
                observation.utility.as_str(),
                observation.request
            )));
        }
    }
    failures
}

/// Resume-time validation of the persisted receipts.  External receipts are
/// re-observed through the same pdfutil seam before any State is restored or
/// any log/aux append handle is published: missing-to-present,
/// present-to-missing, retarget, byte/digest, modification-date and
/// dump-range changes all refuse.  Owned-aux receipts are exempt from result
/// comparison only after the captured auxiliary path/prefix has been
/// validated, and only while the original spelling still denotes that exact
/// path.
pub(super) fn validate_raw_file_receipts(
    receipts: &[crate::RawFileObservation],
    vm: &Vm,
    aux_path: &Path,
) -> Result<(), CheckpointError> {
    let aux_bytes = crate::observation_path_bytes(aux_path);
    let mut failures = Vec::new();
    for observation in receipts {
        if let Some(detail) = raw_file_role_failure(observation) {
            failures.push(detail);
            continue;
        }
        match &observation.role {
            crate::RawFileRole::OwnedAux { expected } => {
                if expected != &aux_bytes {
                    failures.push(format!(
                        "{} observation for {:?} was stamped for auxiliary {}, but the \
                         capsule's validated auxiliary is {}",
                        observation.utility.as_str(),
                        observation.request,
                        Path::new(&crate::observation_path(expected)).display(),
                        aux_path.display()
                    ));
                    continue;
                }
                match current_request_target(&observation.request) {
                    Some(now) if &now == expected => {}
                    _ => failures.push(format!(
                        "{} observation for {:?} originally owned the auxiliary at {}, but \
                         the request now resolves elsewhere or is missing; the exemption \
                         cannot be transferred to a new external file",
                        observation.utility.as_str(),
                        observation.request,
                        Path::new(&crate::observation_path(expected)).display()
                    )),
                }
            }
            crate::RawFileRole::External => {
                let (path, result) = reproduce_raw_observation(vm, observation);
                if let Some(detail) =
                    external_receipt_failure(observation, path, &result)
                {
                    failures.push(detail);
                }
            }
            crate::RawFileRole::OwnedOut { .. } => failures.push(format!(
                "{} observation for {:?} names a second owned output, which this older \
                 profile does not accept",
                observation.utility.as_str(),
                observation.request
            )),
        }
    }
    if failures.is_empty() {
        return Ok(());
    }
    Err(CheckpointError::UnsupportedBoundary(
        failures
            .into_iter()
            .map(BoundaryViolation::RawFile)
            .collect(),
    ))
}

pub(super) fn check_loaded_runtime(vm: &Vm, format: &LoadedFormatIdentity) -> Vec<BoundaryViolation> {
    let mut failures = Vec::new();
    failures.extend(check_raw_file_observations(vm));
    failures.extend(check_loaded_environment(vm, format));
    failures.extend(check_loaded_runtime_rest(vm));
    failures
}

/// Loaded-format identity and environment checks shared by the default and
/// PDF-shell profiles.  They are independent of which PDF runtime subset the
/// profile accepts.
pub(super) fn check_loaded_environment(
    vm: &Vm,
    format: &LoadedFormatIdentity,
) -> Vec<BoundaryViolation> {
    let mut failures = Vec::new();
    if vm.loaded_format.as_ref() != Some(format) {
        failures.push(BoundaryViolation::Identity(
            "running VM did not load the capsule's exact format bytes".to_string(),
        ));
    }
    if vm.ini {
        failures.push(BoundaryViolation::Environment(
            "loaded-format profile forbids INITEX mode".to_string(),
        ));
    }
    if vm.state.format_ident != format.format_ident {
        failures.push(BoundaryViolation::Environment(
            "running format identity differs from the loaded format".to_string(),
        ));
    }
    failures
}

/// Runtime emptiness shared by the full-load boundary check and the private
/// fresh-resume preparation check.  It deliberately does not inspect the
/// placeholder `State`'s format identity: the private path associates the
/// capsule State with the bound identity when that State is restored.
fn check_loaded_runtime_state(vm: &Vm) -> Vec<BoundaryViolation> {
    let mut failures = check_raw_file_observations(vm);
    failures.extend(check_loaded_runtime_rest(vm));
    failures
}

/// Non-PDF runtime owners that must be empty for every loaded profile.  The
/// split preserves the default profile's complete refusal set and order; the
/// private PDF-shell profile adds its own typed PDF checks after this helper.
pub(super) fn check_loaded_runtime_common(vm: &Vm) -> Vec<BoundaryViolation> {
    let mut failures = Vec::new();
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
    failures
}

fn check_loaded_runtime_rest(vm: &Vm) -> Vec<BoundaryViolation> {
    let mut failures = check_loaded_runtime_common(vm);
    failures.extend(check_loaded_runtime_pdf_default(vm));
    failures
}

/// The default loaded profiles require the per-document PDF runtime to be
/// pristine.  This function is the unchanged refusal set; it is called
/// without modification by V6/V7/V8/V9.
fn check_loaded_runtime_pdf_default(vm: &Vm) -> Vec<BoundaryViolation> {
    let mut failures = Vec::new();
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
    if !vm.state.pdf_images.is_empty() {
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
    failures
}

fn page_has_content(state: &State) -> bool {
    let mut cursor = state.page_head;
    let mut steps = 0usize;
    while let Some(id) = cursor {
        if let Some(node) = state.nodes.get(id) {
            match node {
                crate::nodes::Node::Char { .. }
                | crate::nodes::Node::Rule { .. }
                | crate::nodes::Node::Ligature { .. } => return true,
                crate::nodes::Node::HList(box_node) | crate::nodes::Node::VList(box_node) => {
                    if box_node.list.is_some() {
                        return true;
                    }
                }
                _ => {}
            }
        }
        cursor = state.nodes.link(id);
        steps += 1;
        if steps > 100_000 {
            break;
        }
    }
    false
}

pub(super) fn loaded_boundary_report(state: &State) -> LoadedBoundaryReport {
    let top = state.input_stack.last();
    let (
        active_file,
        input_index,
        input_start,
        input_loc,
        input_limit,
        input_token_len,
        input_backed_up,
        input_line,
    ) = match top {
        Some(top) => (
            match &top.name {
                InputName::File(file) => *file as usize,
                _ => usize::MAX,
            },
            top.index,
            top.start,
            top.loc,
            top.limit,
            top.token_list_len(),
            top.is_backed_up_token(),
            top.line,
        ),
        None => (usize::MAX, 0, 0, 0, 0, 0, false, 0),
    };
    LoadedBoundaryReport {
        mode: state.mode,
        input_levels: state.input_stack.len(),
        file_records: state.files.len(),
        active_file,
        input_index,
        input_start,
        input_loc,
        input_limit,
        input_token_len,
        input_backed_up,
        input_line,
        input_first: state.first,
        buffer_sha256: sha256(&state.buffer),
        file_next: state.files.first().map(|file| file.next).unwrap_or(0),
        page_contents: state.page_contents,
        page_head: state.page_head.is_some(),
        page_total: state.page_total,
        total_pages: state.total_pages,
        clang: state.cur_list.clang,
        cond_depth: state.cond.depth(),
        save_depth: state.eqtb.save_stack.len(),
        group_level: state.eqtb.cur_level.get(),
        interaction: state.interaction,
    }
}

fn validate_loaded_boundary(
    vm: &Vm,
    format: &LoadedFormatIdentity,
) -> Result<LoadedBoundaryReport, CheckpointError> {
    let mut failures = check_loaded_state(&vm.state, format);
    failures.extend(check_loaded_runtime(vm, format));
    if !failures.is_empty() {
        return Err(CheckpointError::UnsupportedBoundary(failures));
    }
    Ok(loaded_boundary_report(&vm.state))
}

fn capture_file_history(
    state: &State,
    source_canonical: &Path,
    host: &Host,
    aux_input: Option<&AuxInputBaseline>,
) -> Result<Vec<FileIdentity>, CheckpointError> {
    let mut history = Vec::with_capacity(state.files.len());
    if let Some(baseline) = aux_input {
        if baseline.file_index == 0 || baseline.file_index >= state.files.len() {
            return Err(CheckpointError::source(
                "main auxiliary input baseline does not name a non-main FileData record"
                    .to_string(),
            ));
        }
    }
    for (index, file) in state.files.iter().enumerate() {
        let path = canonical(Path::new(&file.display)).map_err(|_| {
            CheckpointError::source(format!(
                "file history record {index} display {:?} is not resolvable",
                file.display
            ))
        })?;
        if index == 0 && path != source_canonical {
            return Err(CheckpointError::source(format!(
                "main file history {} does not match source {}",
                path.display(),
                source_canonical.display()
            )));
        }
        if let Some(baseline) = aux_input {
            if index == baseline.file_index {
                if display_path(&path) != baseline.path {
                    return Err(CheckpointError::source(format!(
                        "main auxiliary history record {index} {} does not match the \
                         actually read input {}",
                        path.display(),
                        baseline.path
                    )));
                }
                if lines_sha256(&file.lines) != baseline.lines_sha256 {
                    return Err(CheckpointError::source(format!(
                        "main auxiliary history record {index} differs from the actually \
                         read input lines"
                    )));
                }
                history.push(FileIdentity {
                    index,
                    path: baseline.path.clone(),
                    len: baseline.len,
                    sha256: baseline.sha256,
                    main: false,
                    lines_sha256: baseline.lines_sha256,
                    next: file.next,
                });
                continue;
            }
        }
        let bytes = std::fs::read(&path).map_err(|error| CheckpointError::io(&path, error))?;
        // The retained `FileData.lines` are the translated bytes the
        // interpreter actually consumed.  A package changed between its
        // `\input` and this capture must not be silently certified by hashing
        // only the current disk bytes.  `read_file_lines` is the normal
        // `start_input` seam, including the active TCX translation.
        let disk_lines = host.read_file_lines(&path);
        if disk_lines != file.lines {
            return Err(CheckpointError::source(format!(
                "file history record {index} {:?} no longer translates to the lines actually read",
                path.display()
            )));
        }
        history.push(FileIdentity {
            index,
            path: display_path(&path),
            len: bytes.len() as u64,
            sha256: sha256(&bytes),
            main: index == 0,
            lines_sha256: lines_sha256(&file.lines),
            next: file.next,
        });
    }
    Ok(history)
}

fn capture_aux(
    vm: &mut Vm,
    out_dir: &Path,
    job_name: &str,
    aux_input: Option<&AuxInputBaseline>,
) -> Result<AuxStreamIdentity, CheckpointError> {
    let mut ids: Vec<u8> = vm.host.open_out.keys().copied().collect();
    ids.sort_unstable();
    if ids.len() != 1 {
        return Err(CheckpointError::UnsupportedBoundary(vec![
            BoundaryViolation::Host(format!(
                "{} output streams are open, expected exactly one auxiliary stream",
                ids.len()
            )),
        ]));
    }
    let id = ids[0];
    if vm.host.created_out_files.len() != 1 {
        return Err(CheckpointError::UnsupportedBoundary(vec![
            BoundaryViolation::Output(format!(
                "{} output files were created, expected exactly the auxiliary",
                vm.host.created_out_files.len()
            )),
        ]));
    }
    let name = vm.host.open_out_paths.get(&id).cloned().ok_or_else(|| {
        CheckpointError::UnsupportedBoundary(vec![BoundaryViolation::Host(
            "open output stream has no recorded path".to_string(),
        )])
    })?;
    let created_name = vm.host.created_out_files[0].clone();
    let path = canonical(Path::new(&name)).map_err(|_| {
        CheckpointError::UnsupportedBoundary(vec![BoundaryViolation::Host(format!(
            "auxiliary path {name:?} is not resolvable"
        ))])
    })?;
    let expected_name = format!("{job_name}.aux");
    if path.parent() != Some(out_dir)
        || path.file_name().and_then(|value| value.to_str()) != Some(expected_name.as_str())
    {
        return Err(CheckpointError::UnsupportedBoundary(vec![
            BoundaryViolation::Host(format!(
                "open output {} is not {}/{expected_name}",
                path.display(),
                out_dir.display()
            )),
        ]));
    }
    let created_canonical = canonical(Path::new(&created_name)).map_err(|_| {
        CheckpointError::UnsupportedBoundary(vec![BoundaryViolation::Output(format!(
            "created output {created_name:?} is not resolvable"
        ))])
    })?;
    if created_canonical != path {
        return Err(CheckpointError::UnsupportedBoundary(vec![
            BoundaryViolation::Output(format!(
                "created output {} does not match open stream {}",
                created_canonical.display(),
                path.display()
            )),
        ]));
    }
    if !vm.host.open_out_created_new.get(&id).copied().unwrap_or(false) {
        // V8 may accept exactly one pre-existing main auxiliary, and only
        // when the live input-baseline record proves this run read that same
        // canonical path before the successful open.  Every other
        // pre-existing output collision remains refused.
        let bound = aux_input.is_some_and(|baseline| {
            display_path(&path) == baseline.path
                && baseline.open_stream == id
                && baseline.read_seq < baseline.open_seq
        });
        if !bound {
            return Err(CheckpointError::UnsupportedBoundary(vec![
                BoundaryViolation::Output(format!(
                    "auxiliary {} already existed before \\openout; pre-existing collision \
                     refused without a bound main-aux input baseline",
                    path.display()
                )),
            ]));
        }
    } else if let Some(baseline) = aux_input {
        if display_path(&path) != baseline.path {
            return Err(CheckpointError::UnsupportedBoundary(vec![
                BoundaryViolation::Output(format!(
                    "auxiliary input baseline {} does not match created output {}",
                    baseline.path,
                    path.display()
                )),
            ]));
        }
    }
    if let Some(baseline) = aux_input {
        if baseline.open_stream != id {
            return Err(CheckpointError::UnsupportedBoundary(vec![
                BoundaryViolation::Output(format!(
                    "auxiliary input baseline names open stream {}, captured stream is {id}",
                    baseline.open_stream
                )),
            ]));
        }
    }
    let writer = vm
        .host
        .open_out
        .get_mut(&id)
        .expect("open stream listed above");
    writer
        .flush()
        .map_err(|error| CheckpointError::io(&path, error))?;
    let position = writer
        .stream_position()
        .map_err(|error| CheckpointError::io(&path, error))?;
    let bytes = std::fs::read(&path).map_err(|error| CheckpointError::io(&path, error))?;
    if position != bytes.len() as u64 {
        return Err(CheckpointError::UnsupportedBoundary(vec![
            BoundaryViolation::Host(format!(
                "auxiliary position {position} differs from durable length {} (buffered tail)",
                bytes.len()
            )),
        ]));
    }
    let register_value = loaded_aux_register(&vm.state).ok_or_else(|| {
        CheckpointError::UnsupportedBoundary(vec![BoundaryViolation::Identity(
            "LaTeX \\@mainaux write register is not bound".to_string(),
        )])
    })?;
    if register_value != id as i32 {
        return Err(CheckpointError::UnsupportedBoundary(vec![
            BoundaryViolation::Host(format!(
                "open stream {id} is not LaTeX's \\@mainaux register value {register_value}"
            )),
        ]));
    }
    Ok(AuxStreamIdentity {
        id,
        name,
        path: display_path(&path),
        len: bytes.len() as u64,
        sha256: sha256(&bytes),
        prefix: bytes,
        position,
        register_value,
    })
}

/// Validate and derive the ordinary output context shared by capture paths.
pub(super) fn loaded_output_context(vm: &Vm) -> Result<(PathBuf, String), CheckpointError> {
    let out_dir = output_dir()?;
    if !simple_job_name(&vm.state.job_name) {
        return Err(CheckpointError::UnsupportedBoundary(vec![
            BoundaryViolation::Identity("job name is not a simple file stem".to_string()),
        ]));
    }
    Ok((out_dir, vm.state.job_name.clone()))
}

pub(super) fn capture_loaded_runtime(
    vm: &mut Vm,
    source_path: &Path,
) -> Result<
    (
        PathBuf,
        String,
        String,
        PathBuf,
        Vec<u8>,
        Vec<Dependency>,
        Vec<FileIdentity>,
        HostIdentity,
        AuxStreamIdentity,
    ),
    CheckpointError,
> {
    capture_loaded_runtime_with_aux(vm, source_path, None)
}

pub(super) fn capture_loaded_runtime_with_aux(
    vm: &mut Vm,
    source_path: &Path,
    aux_input: Option<&AuxInputBaseline>,
) -> Result<
    (
        PathBuf,
        String,
        String,
        PathBuf,
        Vec<u8>,
        Vec<Dependency>,
        Vec<FileIdentity>,
        HostIdentity,
        AuxStreamIdentity,
    ),
    CheckpointError,
> {
    let (out_dir, job_name) = loaded_output_context(vm)?;
    let log_name = format!("{job_name}.log");
    let log_path = out_dir.join(&log_name);
    let log_canonical = canonical(&log_path)?;
    if log_canonical.parent() != Some(out_dir.as_path()) {
        return Err(CheckpointError::UnsupportedBoundary(vec![
            BoundaryViolation::Identity("log escapes the output directory".to_string()),
        ]));
    }
    let pdf_path = out_dir.join(format!("{job_name}.pdf"));
    if std::fs::symlink_metadata(&pdf_path).is_ok() {
        return Err(CheckpointError::OutputExists {
            path: display_path(&pdf_path),
        });
    }
    vm.host.flush_log();
    let log_prefix = std::fs::read(&log_canonical)
        .map_err(|error| CheckpointError::io(&log_canonical, error))?;
    let dependencies = collect_dependencies(source_path, &vm.state.fonts)?;
    let source_canonical = canonical(source_path)?;
    let file_history = capture_file_history(&vm.state, &source_canonical, &vm.host, aux_input)?;
    let host = host_identity(vm);
    let aux = capture_aux(vm, &out_dir, &job_name, aux_input)?;
    let receipt_failures = check_owned_aux_receipts_agree(&vm.raw_file_observations, &aux);
    if !receipt_failures.is_empty() {
        return Err(CheckpointError::UnsupportedBoundary(receipt_failures));
    }
    Ok((
        out_dir,
        job_name,
        log_name,
        log_canonical,
        log_prefix,
        dependencies,
        file_history,
        host,
        aux,
    ))
}

/// Bind the successful loaded-format provenance without imposing the stable
/// vertical-mode boundary.  The untouched V6 path uses this too, so the
/// format-identity checks remain byte-for-byte the same for old callers.
pub(super) fn validate_loaded_format_identity(
    vm: &Vm,
) -> Result<LoadedFormatIdentity, CheckpointError> {
    validate_loaded_format_identity_inner(vm, false)
}

/// Two-output family variant: the extra policy is itself an explicit
/// crate-private opt-in, so it can bind the same format provenance.
pub(super) fn validate_loaded_format_identity_any(
    vm: &Vm,
) -> Result<LoadedFormatIdentity, CheckpointError> {
    validate_loaded_format_identity_inner(vm, true)
}

fn validate_loaded_format_identity_inner(
    vm: &Vm,
    any_policy: bool,
) -> Result<LoadedFormatIdentity, CheckpointError> {
    let tracking = if any_policy {
        vm.tracks_loaded_any()
    } else {
        vm.tracks_loaded_checkpoints()
    };
    if !tracking {
        return Err(CheckpointError::TrackingDisabled);
    }
    let format = match vm.loaded_format.clone() {
        Some(format) => format,
        None if vm.loaded_format_loaded => {
            return Err(CheckpointError::UnsupportedBoundary(vec![
                BoundaryViolation::Environment(
                    "the loaded format has no representable UTF-8 canonical identity; \
                     the loaded checkpoint profile cannot bind it"
                        .to_string(),
                ),
            ]));
        }
        None => {
            return Err(CheckpointError::UnsupportedBoundary(vec![
                BoundaryViolation::Environment(
                    "VM has not successfully loaded a format".to_string(),
                ),
            ]));
        }
    };
    if format.format_ident == FORMAT_IDENT_INITEX
        || !format.format_ident.contains("preloaded format=")
    {
        return Err(CheckpointError::UnsupportedBoundary(vec![
            BoundaryViolation::Environment(format!(
                "format identity {:?} is not a loaded format",
                format.format_ident
            )),
        ]));
    }
    Ok(format)
}

/// Validate the live boundary and loaded-format identity without consuming or
/// mutating State.  Capture calls this before it snapshots anything; the test
/// probe uses the same function so a rejected raw-file observation can be
/// followed by ordinary continuation in the same VM.
pub(crate) fn validate_loaded_capture(
    vm: &Vm,
) -> Result<(LoadedFormatIdentity, LoadedBoundaryReport), CheckpointError> {
    let format = validate_loaded_format_identity(vm)?;
    let boundary = validate_loaded_boundary(vm, &format)?;
    Ok((format, boundary))
}

pub(crate) fn capture_loaded(
    vm: &mut Vm,
    source_path: &Path,
) -> Result<(LoadedCheckpointCapsule, LoadedBoundaryReport), CheckpointError> {
    let (format, boundary) = validate_loaded_capture(vm)?;
    let (source, _) = source_snapshot(source_path, &vm.state.files, &vm.host)?;
    let (
        out_dir,
        job_name,
        log_name,
        log_canonical,
        log_prefix,
        dependencies,
        file_history,
        host,
        aux,
    ) = capture_loaded_runtime(vm, source_path)?;

    let raw_files = vm.raw_file_observations.clone();
    let interaction = vm.state.interaction;
    let etex = vm.state.etex;
    let live = std::mem::replace(&mut vm.state, State::new(interaction, etex));
    let state = FormatState::capture(live);
    let capsule = LoadedCheckpointCapsule {
        magic: LOADED_CAPSULE_MAGIC,
        version: LOADED_CAPSULE_VERSION,
        engine: LOADED_ENGINE_IDENTITY.to_string(),
        profile: LOADED_PROFILE_NAME.to_string(),
        profile_version: LOADED_PROFILE_VERSION,
        output_dir: display_path(&out_dir),
        job_name,
        boundary: boundary.clone(),
        source,
        file_history,
        raw_files,
        dependencies,
        format,
        host,
        log: LogIdentity {
            log_name,
            path: display_path(&log_canonical),
            len: log_prefix.len() as u64,
            prefix: log_prefix,
        },
        aux,
        state,
    };
    Ok((capsule, boundary))
}

pub(crate) fn encode_loaded(capsule: &LoadedCheckpointCapsule) -> Result<Vec<u8>, CheckpointError> {
    let payload = bincode::serialize(capsule)
        .map_err(|error| CheckpointError::Serialize(error.to_string()))?;
    let mut bytes = Vec::with_capacity(LOADED_FRAME_HEADER_LEN + payload.len());
    bytes.extend_from_slice(LOADED_FRAME_MAGIC);
    bytes.extend_from_slice(&(payload.len() as u64).to_le_bytes());
    bytes.extend_from_slice(&sha256(&payload));
    bytes.extend_from_slice(&payload);
    Ok(bytes)
}

pub(crate) fn decode_loaded(bytes: &[u8]) -> Result<LoadedCheckpointCapsule, CheckpointError> {
    if bytes.len() < LOADED_FRAME_HEADER_LEN || &bytes[..8] != LOADED_FRAME_MAGIC {
        return Err(CheckpointError::InvalidCapsule(
            "invalid V6 loaded-format capsule framing".to_string(),
        ));
    }
    let len = u64::from_le_bytes(bytes[8..16].try_into().expect("fixed frame length"));
    let payload = &bytes[LOADED_FRAME_HEADER_LEN..];
    if len != payload.len() as u64 || bytes[16..48] != sha256(payload) {
        return Err(CheckpointError::InvalidCapsule(
            "loaded-format capsule integrity check failed".to_string(),
        ));
    }
    bincode::deserialize(payload)
        .map_err(|error| CheckpointError::InvalidCapsule(error.to_string()))
}

pub(crate) fn write_loaded_capsule(
    path: &Path,
    capsule: &LoadedCheckpointCapsule,
) -> Result<usize, CheckpointError> {
    let bytes = encode_loaded(capsule)?;
    std::fs::write(path, &bytes).map_err(|error| CheckpointError::io(path, error))?;
    Ok(bytes.len())
}

fn check_loaded_header(capsule: &LoadedCheckpointCapsule) -> Result<(), CheckpointError> {
    if capsule.magic != LOADED_CAPSULE_MAGIC {
        return Err(CheckpointError::InvalidCapsule(
            "magic bytes are not LRSCKPT6".to_string(),
        ));
    }
    if capsule.version != LOADED_CAPSULE_VERSION {
        return Err(CheckpointError::UnsupportedVersion {
            expected: LOADED_CAPSULE_VERSION,
            found: capsule.version,
        });
    }
    if capsule.engine != LOADED_ENGINE_IDENTITY {
        return Err(CheckpointError::IncompatibleEngine {
            expected: LOADED_ENGINE_IDENTITY.to_string(),
            found: capsule.engine.clone(),
        });
    }
    if capsule.profile != LOADED_PROFILE_NAME || capsule.profile_version != LOADED_PROFILE_VERSION {
        return Err(CheckpointError::IncompatibleProfile {
            expected: format!("{LOADED_PROFILE_NAME} v{LOADED_PROFILE_VERSION}"),
            found: format!("{} v{}", capsule.profile, capsule.profile_version),
        });
    }
    Ok(())
}

pub(super) fn check_fresh_loaded_vm(
    vm: &Vm,
    format: &LoadedFormatIdentity,
    interaction: u8,
) -> Result<(), CheckpointError> {
    if !vm.tracks_loaded_checkpoints() {
        return Err(CheckpointError::TrackingDisabled);
    }
    check_fresh_loaded_vm_inner(vm, format, interaction)
}

/// Fresh full-load check for the explicit two-output policy.
pub(super) fn check_fresh_two_output_vm(
    vm: &Vm,
    format: &LoadedFormatIdentity,
    interaction: u8,
) -> Result<(), CheckpointError> {
    if !vm.tracks_second_output() {
        return Err(CheckpointError::TrackingDisabled);
    }
    check_fresh_loaded_vm_inner(vm, format, interaction)
}

fn check_fresh_loaded_vm_inner(
    vm: &Vm,
    format: &LoadedFormatIdentity,
    interaction: u8,
) -> Result<(), CheckpointError> {
    let mut failures = Vec::new();
    if vm.loaded_format.as_ref() != Some(format) {
        return Err(CheckpointError::FormatMismatch {
            detail: "fresh VM did not load the capsule's exact format bytes".to_string(),
        });
    }
    failures.extend(check_fresh_vm_state(vm));
    if vm.state.format_ident != format.format_ident {
        failures.push(BoundaryViolation::Environment(
            "resume VM format identity differs from the loaded format".to_string(),
        ));
    }
    if vm.state.interaction != interaction {
        failures.push(BoundaryViolation::Environment(format!(
            "resume VM restored interaction {} differs from captured {interaction}",
            vm.state.interaction
        )));
    }
    failures.extend(check_loaded_runtime(vm, format));
    if !failures.is_empty() {
        return Err(CheckpointError::UnsupportedBoundary(failures));
    }
    Ok(())
}

/// Fresh-VM check before private V7 format-identity preparation/publication.
/// The VM has no decoded format `State`; its placeholder `State` is verified
/// fresh but is never used as format evidence.  The restored capsule `State` is
/// associated with the bound format identity later by `check_loaded_state`,
/// before any output/handle/guard publication.
pub(super) fn check_fresh_prepared_resume_vm(vm: &Vm) -> Result<(), CheckpointError> {
    if !vm.tracks_loaded_checkpoints() {
        return Err(CheckpointError::TrackingDisabled);
    }
    check_fresh_prepared_resume_vm_inner(vm)
}

/// Fresh prepared-format check for the explicit two-output policy.
pub(super) fn check_fresh_prepared_two_output_resume_vm(
    vm: &Vm,
) -> Result<(), CheckpointError> {
    if !vm.tracks_second_output() {
        return Err(CheckpointError::TrackingDisabled);
    }
    check_fresh_prepared_resume_vm_inner(vm)
}

fn check_fresh_prepared_resume_vm_inner(vm: &Vm) -> Result<(), CheckpointError> {
    if vm.loaded_format_loaded || vm.loaded_format.is_some() {
        return Err(CheckpointError::FormatMismatch {
            detail: "fresh-format resume requires a VM that has not loaded a format".to_string(),
        });
    }
    let mut failures = check_fresh_vm_state(vm);
    failures.extend(check_loaded_runtime_state(vm));
    if !failures.is_empty() {
        return Err(CheckpointError::UnsupportedBoundary(failures));
    }
    Ok(())
}

fn check_fresh_vm_state(vm: &Vm) -> Vec<BoundaryViolation> {
    let mut failures = Vec::new();
    if vm.ini {
        failures.push(BoundaryViolation::Environment(
            "resume VM must not be INITEX".to_string(),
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
    if !vm.host.open_out.is_empty()
        || !vm.host.open_in.is_empty()
        || !vm.host.created_out_files.is_empty()
    {
        failures.push(BoundaryViolation::Host(
            "resume VM already has output/input stream effects".to_string(),
        ));
    }
    failures
}

pub(super) fn validate_file_history(
    history: &[FileIdentity],
    source_path: &Path,
    host: &Host,
) -> Result<(), CheckpointError> {
    if history.is_empty() || !history[0].main {
        return Err(CheckpointError::InvalidCapsule(
            "file history does not start with the main source".to_string(),
        ));
    }
    let source_canonical = canonical(source_path)?;
    for (position, identity) in history.iter().enumerate() {
        if identity.index != position {
            return Err(CheckpointError::InvalidCapsule(format!(
                "file history record position {position} carries index {}",
                identity.index
            )));
        }
        if identity.main != (position == 0) {
            return Err(CheckpointError::InvalidCapsule(format!(
                "file history record {position} has an inconsistent main flag"
            )));
        }
        if position == 0 && display_path(&source_canonical) != identity.path {
            return Err(CheckpointError::source(
                "main file history path differs from the resume source".to_string(),
            ));
        }
        let path = canonical(Path::new(&identity.path))?;
        if display_path(&path) != identity.path {
            return Err(CheckpointError::DependencyMismatch {
                kind: DependencyKind::Source,
                name: format!("file history {}", identity.index),
            });
        }
        let bytes = std::fs::read(&path).map_err(|error| CheckpointError::io(&path, error))?;
        if bytes.len() as u64 != identity.len || sha256(&bytes) != identity.sha256 {
            return Err(CheckpointError::DependencyMismatch {
                kind: DependencyKind::Source,
                name: format!("file history {}", identity.index),
            });
        }
        // The current bytes must translate to exactly the lines retained in
        // the history, through the same seam the input reader used.
        if lines_sha256(&host.read_file_lines(&path)) != identity.lines_sha256 {
            return Err(CheckpointError::DependencyMismatch {
                kind: DependencyKind::Source,
                name: format!("file history {} translated lines", identity.index),
            });
        }
    }
    Ok(())
}

/// Associate the restored `FileData` records with the validated source and
/// history before any log/auxiliary handle is opened.  This is the exact
/// claimed source contract, not a general authentication of arbitrary State.
pub(super) fn validate_restored_file_history(
    state: &State,
    history: &[FileIdentity],
    source_path: &Path,
) -> Result<(), CheckpointError> {
    if state.files.len() != history.len() {
        return Err(CheckpointError::InvalidCapsule(format!(
            "restored {} FileData records, history has {}",
            state.files.len(),
            history.len()
        )));
    }
    let source_canonical = canonical(source_path)?;
    for (position, (file, identity)) in state.files.iter().zip(history).enumerate() {
        if identity.index != position || identity.main != (position == 0) {
            return Err(CheckpointError::InvalidCapsule(format!(
                "restored file record {position} is not its bound history entry"
            )));
        }
        let path = canonical(Path::new(&file.display)).map_err(|_| {
            CheckpointError::source(format!(
                "restored file history record {position} display {:?} is not resolvable",
                file.display
            ))
        })?;
        if display_path(&path) != identity.path {
            return Err(CheckpointError::source(format!(
                "restored file history record {position} path {} differs from bound {}",
                path.display(),
                identity.path
            )));
        }
        if position == 0 && path != source_canonical {
            return Err(CheckpointError::source(
                "restored main file record differs from the resume source".to_string(),
            ));
        }
        if lines_sha256(&file.lines) != identity.lines_sha256 {
            return Err(CheckpointError::source(format!(
                "restored file history record {position} lines differ from the bound translated source"
            )));
        }
        if file.next != identity.next {
            return Err(CheckpointError::source(format!(
                "restored file history record {position} cursor {} differs from bound {}",
                file.next, identity.next
            )));
        }
    }
    Ok(())
}

pub(super) fn validate_aux(
    aux: &AuxStreamIdentity,
    out_dir: &Path,
    job_name: &str,
) -> Result<PathBuf, CheckpointError> {
    if aux.id > 17 {
        return Err(CheckpointError::AuxMismatch {
            detail: format!("stream id {} is outside 0..=17", aux.id),
        });
    }
    if aux.register_value != aux.id as i32 {
        return Err(CheckpointError::AuxMismatch {
            detail: format!(
                "stream id {} does not match bound register value {}",
                aux.id, aux.register_value
            ),
        });
    }
    if aux.position != aux.len {
        return Err(CheckpointError::AuxMismatch {
            detail: format!(
                "captured position {} differs from durable prefix length {}",
                aux.position, aux.len
            ),
        });
    }
    let path = canonical(Path::new(&aux.path)).map_err(|error| CheckpointError::AuxMismatch {
        detail: format!("captured auxiliary {} is not resolvable: {error}", aux.path),
    })?;
    // The capsule records both the exact spelling passed to `\openout` and
    // the canonical identity validated at capture.  A resume must not open
    // the spelling blindly: an alias retarget can otherwise append to an
    // unrelated existing file even though `aux.path` still validates.
    let opened = canonical(Path::new(&aux.name)).map_err(|error| CheckpointError::AuxMismatch {
        detail: format!(
            "captured auxiliary opened spelling {:?} is not resolvable: {error}",
            aux.name
        ),
    })?;
    if opened != path {
        return Err(CheckpointError::AuxMismatch {
            detail: format!(
                "captured auxiliary opened spelling {:?} resolves to {}, not the validated {}",
                aux.name,
                opened.display(),
                path.display()
            ),
        });
    }
    let expected_name = format!("{job_name}.aux");
    if path.parent() != Some(out_dir) {
        return Err(CheckpointError::AuxMismatch {
            detail: format!(
                "captured auxiliary {} escapes {}",
                path.display(),
                out_dir.display()
            ),
        });
    }
    if path.file_name().and_then(|value| value.to_str()) != Some(expected_name.as_str()) {
        return Err(CheckpointError::AuxMismatch {
            detail: format!(
                "captured auxiliary {} is not {expected_name}",
                path.display()
            ),
        });
    }
    let metadata =
        std::fs::symlink_metadata(&path).map_err(|error| CheckpointError::AuxMismatch {
            detail: format!("captured auxiliary {} is missing: {error}", path.display()),
        })?;
    if metadata.file_type().is_symlink() || !metadata.file_type().is_file() {
        return Err(CheckpointError::AuxMismatch {
            detail: format!(
                "captured auxiliary {} is not a regular file",
                path.display()
            ),
        });
    }
    let bytes = std::fs::read(&path).map_err(|error| CheckpointError::io(&path, error))?;
    if bytes.len() as u64 != aux.len || sha256(&bytes) != aux.sha256 || bytes != aux.prefix {
        return Err(CheckpointError::AuxMismatch {
            detail: format!(
                "captured auxiliary {} has {} B / {}, expected {} B / {}",
                path.display(),
                bytes.len(),
                hex(&sha256(&bytes)),
                aux.len,
                hex(&aux.sha256)
            ),
        });
    }
    Ok(path)
}

pub(super) fn restore_loaded_state(
    state: FormatState,
    boundary: &LoadedBoundaryReport,
    format: &LoadedFormatIdentity,
    aux: &AuxStreamIdentity,
) -> Result<State, CheckpointError> {
    let mut restored = state.restore().map_err(CheckpointError::Restore)?;
    // The private fresh-resume path no longer materialises the format State,
    // so the persistent font parameter tables must be validated on the
    // capsule State that is actually used.  This is the same typed check the
    // ordinary format loader applies.
    crate::dump::validate_font_param_tables(&restored)
        .map_err(|error| CheckpointError::Restore(format!("persistent font tables: {error}")))?;
    restored.cur_list.clang = boundary.clang;
    restored.cur_list.delim_ptr = None;
    let mut failures = check_loaded_state(&restored, format);
    if !failures.is_empty() {
        return Err(CheckpointError::UnsupportedBoundary(failures));
    }
    let found = loaded_boundary_report(&restored);
    if &found != boundary {
        failures.push(BoundaryViolation::Identity(
            "restored loaded boundary report differs from the capsule".to_string(),
        ));
        return Err(CheckpointError::UnsupportedBoundary(failures));
    }
    let register = loaded_aux_register(&restored);
    if register != Some(aux.id as i32) {
        return Err(CheckpointError::AuxMismatch {
            detail: format!(
                "restored \\@mainaux register {register:?} does not match captured stream id {}",
                aux.id
            ),
        });
    }
    Ok(restored)
}

// Deterministic test hook for the second append acquisition.  The
// production path uses the same helper without the injected failure.
#[cfg(test)]
thread_local! {
    static FAIL_NEXT_LOADED_AUX_APPEND: std::cell::Cell<bool> =
        const { std::cell::Cell::new(false) };
    static FAIL_NEXT_LOADED_LOG_APPEND: std::cell::Cell<bool> =
        const { std::cell::Cell::new(false) };
    static FAIL_NEXT_LOADED_SECOND_APPEND: std::cell::Cell<bool> =
        const { std::cell::Cell::new(false) };
}

#[cfg(test)]
pub(crate) fn arm_loaded_aux_append_failure() {
    FAIL_NEXT_LOADED_AUX_APPEND.with(|flag| flag.set(true));
}

#[cfg(test)]
pub(crate) fn arm_loaded_log_append_failure() {
    FAIL_NEXT_LOADED_LOG_APPEND.with(|flag| flag.set(true));
}

#[cfg(test)]
pub(crate) fn arm_loaded_second_append_failure() {
    FAIL_NEXT_LOADED_SECOND_APPEND.with(|flag| flag.set(true));
}

#[cfg(test)]
fn take_loaded_aux_append_failure() -> bool {
    FAIL_NEXT_LOADED_AUX_APPEND.with(|flag| flag.replace(false))
}

#[cfg(test)]
fn take_loaded_log_append_failure() -> bool {
    FAIL_NEXT_LOADED_LOG_APPEND.with(|flag| flag.replace(false))
}

#[cfg(test)]
fn take_loaded_second_append_failure() -> bool {
    FAIL_NEXT_LOADED_SECOND_APPEND.with(|flag| flag.replace(false))
}

pub(super) fn open_loaded_log_append(path: &Path) -> std::io::Result<std::fs::File> {
    #[cfg(test)]
    if take_loaded_log_append_failure() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::PermissionDenied,
            "injected loaded log append-acquisition failure",
        ));
    }
    std::fs::OpenOptions::new().append(true).open(path)
}

pub(super) fn open_loaded_second_append(path: &Path) -> std::io::Result<std::fs::File> {
    #[cfg(test)]
    if take_loaded_second_append_failure() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::PermissionDenied,
            "injected loaded second-output append-acquisition failure",
        ));
    }
    std::fs::OpenOptions::new().append(true).open(path)
}

pub(super) fn open_loaded_aux_append(path: &Path) -> std::io::Result<std::fs::File> {
    #[cfg(test)]
    if take_loaded_aux_append_failure() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::PermissionDenied,
            "injected loaded auxiliary append-acquisition failure",
        ));
    }
    std::fs::OpenOptions::new().append(true).open(path)
}

pub(super) fn rollback_loaded_resume(
    vm: &mut Vm,
    log_path: &Path,
    log_prefix: &[u8],
    aux_path: &Path,
    aux_prefix: &[u8],
) {
    vm.host.open_out.clear();
    vm.host.open_out_paths.clear();
    vm.host.open_out_created_new.clear();
    vm.host.flush_log();
    vm.host.log_file = None;
    let aux_identity = output_identity(&aux_path.display().to_string());
    let created = std::mem::take(&mut vm.host.created_out_files);
    for name in created {
        if output_identity(&name) != aux_identity {
            let _ = std::fs::remove_file(&name);
        }
    }
    let _ = std::fs::remove_file(log_path.with_extension("pdf"));
    // The captured auxiliary is not an attempt-created output: restore its
    // exact durable prefix instead of deleting it.
    let _ = std::fs::write(aux_path, aux_prefix);
    let _ = std::fs::write(log_path, log_prefix);
}

pub(crate) fn resume_loaded_and_finish(
    vm: &mut Vm,
    capsule: LoadedCheckpointCapsule,
    source_path: &Path,
) -> Result<ResumeOutcome, CheckpointError> {
    check_loaded_header(&capsule)?;
    let LoadedCheckpointCapsule {
        output_dir: captured_output_dir,
        job_name,
        boundary,
        source,
        file_history,
        raw_files,
        dependencies,
        format,
        host,
        log,
        aux,
        state,
        ..
    } = capsule;
    check_fresh_loaded_vm(vm, &format, state.interaction)?;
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
    if state.job_name != job_name || state.log_name != format!("{job_name}.log") {
        return Err(CheckpointError::InvalidCapsule(
            "capsule job/log identity is inconsistent".to_string(),
        ));
    }
    if state.format_ident != format.format_ident {
        return Err(CheckpointError::FormatMismatch {
            detail: "capsule state and format identity disagree".to_string(),
        });
    }

    validate_source_identity(&source, source_path)?;
    validate_file_history(&file_history, source_path, &vm.host)?;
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

    let pdf_path = out_dir.join(format!("{job_name}.pdf"));
    if std::fs::symlink_metadata(&pdf_path).is_ok() {
        return Err(CheckpointError::OutputExists {
            path: display_path(&pdf_path),
        });
    }
    // The captured auxiliary is expected to exist; its exact opened spelling,
    // canonical identity and durable prefix are validated before any append
    // handle is opened.
    let aux_path = validate_aux(&aux, &out_dir, &job_name)?;
    // Re-observe every persisted raw-file receipt before any State is
    // restored, any append handle is opened, or the lookup guard is
    // published.  The captured aux path/prefix has just been validated, so
    // the narrow owned-output exemption is bound to the original observation
    // identity rather than to a later spelling resolution.
    validate_raw_file_receipts(&raw_files, vm, &aux_path)?;

    let restored = restore_loaded_state(state, &boundary, &format, &aux)?;
    validate_restored_file_history(&restored, &file_history, source_path)?;

    // Acquire both append handles locally before publishing any VM/Host state,
    // the thread-local lookup guard, or the log file.  A recoverable
    // acquisition failure therefore leaves the caller/thread and this VM
    // exactly as fresh as they were on entry; a retry can succeed.
    let log_handle = std::fs::OpenOptions::new()
        .append(true)
        .open(&log_canonical)
        .map_err(|error| CheckpointError::io(&log_canonical, error))?;
    let aux_handle =
        open_loaded_aux_append(&aux_path).map_err(|error| CheckpointError::io(&aux_path, error))?;

    // Everything below is infallible publication.
    apply_host(vm, &host);
    vm.host.log_file = Some(BufWriter::new(log_handle));
    vm.state = restored;
    vm.log_opened = true;
    vm.log_name = log.log_name.clone();
    let aux_input_name = aux_path
        .file_name()
        .and_then(|value| value.to_str())
        .map(|value| value.as_bytes().to_vec())
        .ok_or_else(|| CheckpointError::InvalidCapsule("aux path has no file name".to_string()))?;
    install_loaded_lookup_guard(&dependencies, (aux_input_name, display_path(&aux_path)));
    let aux_open_name = display_path(&aux_path);
    vm.host
        .install_resume_out_append(aux.id, &aux_open_name, aux_handle);
    vm.main_control_resume();
    if let Some(detail) = lookup_violation() {
        rollback_loaded_resume(vm, &log_canonical, &log.prefix, &aux_path, &aux.prefix);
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
        rollback_loaded_resume(vm, &log_canonical, &log.prefix, &aux_path, &aux.prefix);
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
        boundary: BoundaryReport {
            mode: boundary.mode,
            nest_levels: 0,
            input_levels: boundary.input_levels,
            file_records: boundary.file_records,
            page_contents: boundary.page_contents,
            page_head: boundary.page_head,
            total_pages: boundary.total_pages,
            cur_list_empty: true,
            clang: boundary.clang,
            cond_depth: boundary.cond_depth,
            save_depth: boundary.save_depth,
            group_level: boundary.group_level,
        },
    })
}
