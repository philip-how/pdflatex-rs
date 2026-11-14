//! Explicit loaded-format LaTeX continuation profile with unread-suffix edits.
//!
//! This is a *separate* versioned capsule family from the unchanged-source V6
//! loaded profile.  It accepts the same one-article/one-auxiliary
//! pre-first-shipout boundary, but relaxes exactly one identity: the main
//! source may be edited after the cursor and current buffered physical line.
//! Every consumed and buffered physical byte is still bound by the raw-prefix
//! digest captured from the live `FileData` cursor and the on-disk source;
//! every non-main `FileData` record, dependency, receipt, environment, log and
//! auxiliary identity keeps the complete V6 contract.
//!
//! Capture stores the raw prefix and translated main-line identity in the
//! capsule.  Resume needs only that capsule plus the current source: no
//! original-source backup and no independently supplied edit plan exist.
//! Only the unread translated main lines are replaced; the captured page,
//! macros, registers and PDF runtime are restored unchanged.  Unknown future
//! lookups still refuse, and there is no public CLI/primitive/API.

use super::loaded::{
    check_fresh_loaded_vm, check_fresh_prepared_resume_vm, open_loaded_aux_append,
    restore_loaded_state, rollback_loaded_resume, validate_aux, validate_raw_file_receipts,
    AuxInputBaseline, AuxStreamIdentity, FileIdentity, LoadedBoundaryReport,
};
use super::*;
use crate::eqtb::END_LINE_CHAR_CODE;
use crate::host::split_lines;
use crate::{InputName, LexState, State, Vm};
use serde::{Deserialize, Serialize};
use std::io::BufWriter;
use std::path::Path;

pub(crate) const LOADED_EDIT_CAPSULE_MAGIC: [u8; 8] = *b"LRSCKPT7";
pub(crate) const LOADED_EDIT_CAPSULE_VERSION: u32 = 7;
pub(crate) const LOADED_EDIT_PROFILE_NAME: &str =
    "loaded-format-stable-vmode-latex-article-oneaux-edit-prefix";
pub(crate) const LOADED_EDIT_PROFILE_VERSION: u32 = 1;
/// r1 covers the raw-prefix edit contract layered on the reviewed V6
/// loaded/r4 history, raw-receipt and original-aux ownership checks.
pub(crate) const LOADED_EDIT_ENGINE_IDENTITY: &str = concat!(
    "lrs-vm/",
    env!("CARGO_PKG_VERSION"),
    "/schema-33/checkpoint-v7-loaded-format-oneaux-edit-prefix-r1"
);

const LOADED_EDIT_FRAME_MAGIC: &[u8; 8] = b"LRSCKFR7";
const LOADED_EDIT_FRAME_HEADER_LEN: usize = 8 + 8 + 32;

/// New V7 envelope.  The unchanged schema-33 DTO is nested; the envelope
/// carries the loaded-format, auxiliary, receipt and raw-prefix provenance
/// that the DTO cannot.
#[derive(Serialize, Deserialize)]
pub(crate) struct LoadedEditCapsule {
    pub magic: [u8; 8],
    pub version: u32,
    pub engine: String,
    pub profile: String,
    pub profile_version: u32,
    pub output_dir: String,
    pub job_name: String,
    pub boundary: LoadedBoundaryReport,
    /// Original source path plus original full-file length/digest.  The length
    /// and digest are evidence only under this profile: resume validates the
    /// immutable raw prefix, never the complete main source.
    pub source: SourceIdentity,
    pub prefix: EditPrefixIdentity,
    /// Every `FileData` record at capture.  Record 0 is the main source and is
    /// associated with `prefix`; all later records keep full V6 equality.
    pub file_history: Vec<FileIdentity>,
    pub raw_files: Vec<crate::RawFileObservation>,
    pub dependencies: Vec<Dependency>,
    pub format: LoadedFormatIdentity,
    pub host: HostIdentity,
    pub log: LogIdentity,
    pub aux: AuxStreamIdentity,
    pub state: FormatState,
}

pub(super) fn identity_xord() -> [u8; 256] {
    std::array::from_fn(|index| index as u8)
}

fn check_loaded_edit_header(capsule: &LoadedEditCapsule) -> Result<(), CheckpointError> {
    if capsule.magic != LOADED_EDIT_CAPSULE_MAGIC {
        return Err(CheckpointError::InvalidCapsule(
            "magic bytes are not LRSCKPT7".to_string(),
        ));
    }
    if capsule.version != LOADED_EDIT_CAPSULE_VERSION {
        return Err(CheckpointError::UnsupportedVersion {
            expected: LOADED_EDIT_CAPSULE_VERSION,
            found: capsule.version,
        });
    }
    if capsule.engine != LOADED_EDIT_ENGINE_IDENTITY {
        return Err(CheckpointError::IncompatibleEngine {
            expected: LOADED_EDIT_ENGINE_IDENTITY.to_string(),
            found: capsule.engine.clone(),
        });
    }
    if capsule.profile != LOADED_EDIT_PROFILE_NAME
        || capsule.profile_version != LOADED_EDIT_PROFILE_VERSION
    {
        return Err(CheckpointError::IncompatibleProfile {
            expected: format!(
                "{LOADED_EDIT_PROFILE_NAME} v{LOADED_EDIT_PROFILE_VERSION}"
            ),
            found: format!("{} v{}", capsule.profile, capsule.profile_version),
        });
    }
    Ok(())
}

pub(crate) fn encode_loaded_edit(
    capsule: &LoadedEditCapsule,
) -> Result<Vec<u8>, CheckpointError> {
    let payload = bincode::serialize(capsule)
        .map_err(|error| CheckpointError::Serialize(error.to_string()))?;
    let mut bytes = Vec::with_capacity(LOADED_EDIT_FRAME_HEADER_LEN + payload.len());
    bytes.extend_from_slice(LOADED_EDIT_FRAME_MAGIC);
    bytes.extend_from_slice(&(payload.len() as u64).to_le_bytes());
    bytes.extend_from_slice(&sha256(&payload));
    bytes.extend_from_slice(&payload);
    Ok(bytes)
}

pub(crate) fn decode_loaded_edit(
    bytes: &[u8],
) -> Result<LoadedEditCapsule, CheckpointError> {
    if bytes.len() < LOADED_EDIT_FRAME_HEADER_LEN || &bytes[..8] != LOADED_EDIT_FRAME_MAGIC {
        return Err(CheckpointError::InvalidCapsule(
            "invalid V7 loaded-edit capsule framing".to_string(),
        ));
    }
    let len = u64::from_le_bytes(bytes[8..16].try_into().expect("fixed frame length"));
    let payload = &bytes[LOADED_EDIT_FRAME_HEADER_LEN..];
    if len != payload.len() as u64 || bytes[16..48] != sha256(payload) {
        return Err(CheckpointError::InvalidCapsule(
            "loaded-edit capsule integrity check failed".to_string(),
        ));
    }
    bincode::deserialize(payload)
        .map_err(|error| CheckpointError::InvalidCapsule(error.to_string()))
}

pub(crate) fn write_loaded_edit_capsule(
    path: &Path,
    capsule: &LoadedEditCapsule,
) -> Result<usize, CheckpointError> {
    let bytes = encode_loaded_edit(capsule)?;
    std::fs::write(path, &bytes).map_err(|error| CheckpointError::io(path, error))?;
    Ok(bytes.len())
}

/// Raw half-open prefix ending after the physical line at one-based
/// `next_line`.  The loaded-edit profile always has a following physical line,
/// so a valid prefix ends with LF.
fn raw_prefix_len(bytes: &[u8], next_line: usize) -> Option<usize> {
    let mut seen = 0usize;
    for (index, &byte) in bytes.iter().enumerate() {
        if byte == b'\n' {
            seen += 1;
            if seen == next_line {
                return Some(index + 1);
            }
        }
    }
    None
}

/// Cursor/buffer agreement shared by capture and restored-state validation.
/// This is the reviewed V3 formula applied to the main file record of the
/// loaded boundary: the saved current line must still be the exact buffered
/// line with the configured `\endlinechar` at its end.
fn check_cursor(
    state: &State,
    next_line: usize,
    current: &[u8],
    end_line_char: i32,
) -> Result<(), String> {
    if state.input_stack.len() != 2 {
        return Err(format!(
            "input stack has {} levels, expected terminal + main file",
            state.input_stack.len()
        ));
    }
    let top = state
        .input_stack
        .last()
        .ok_or_else(|| "input stack is empty".to_string())?;
    if !matches!(top.name, InputName::File(0)) {
        return Err(format!("top input is {:?}, not the main file", top.name));
    }
    if top.index != state.in_open as u32 {
        return Err(format!(
            "input file index {} does not match in_open {}",
            top.index, state.in_open
        ));
    }
    if top.state == LexState::TokenList
        || top.backed_up_token.is_some()
        || top.token_list_len() != 0
    {
        return Err("top input holds a token list or backed-up token".to_string());
    }
    if top.line != next_line as i32 {
        return Err(format!(
            "input line {} differs from saved buffered/unread line {next_line}",
            top.line
        ));
    }
    if !(0..=255).contains(&end_line_char) {
        return Err("inactive \\endlinechar is outside the supported edit profile".to_string());
    }
    if top.start > top.limit
        || top.start.checked_add(current.len()) != Some(top.limit)
        || top.limit >= state.buffer.len()
    {
        return Err(format!(
            "buffer cursor is inconsistent: start={} loc={} limit={} buffer={} current={}",
            top.start,
            top.loc,
            top.limit,
            state.buffer.len(),
            current.len()
        ));
    }
    if state.buffer.get(top.start..top.limit) != Some(current) {
        return Err("restored buffer does not hold the saved current line".to_string());
    }
    if state.buffer.get(top.limit).copied() != Some(end_line_char as u8) {
        return Err("buffer endline character differs from \\endlinechar".to_string());
    }
    if state.first != top.limit + 1 {
        return Err("buffer first is not past the current line".to_string());
    }
    if top.loc < top.start || top.loc > top.limit + 1 {
        return Err(format!(
            "buffer cursor is inconsistent: loc {} is outside [{}, {}]",
            top.loc,
            top.start,
            top.limit + 1
        ));
    }
    Ok(())
}

fn capture_refusal(
    category: fn(String) -> BoundaryViolation,
    detail: impl Into<String>,
) -> CheckpointError {
    CheckpointError::UnsupportedBoundary(vec![category(detail.into())])
}

/// Capture the raw prefix from the live main `FileData` cursor and the disk
/// bytes, after proving the disk translation is exactly the lines the
/// interpreter retained.  A refused capture consumes nothing.
pub(super) fn capture_prefix(vm: &Vm, raw: &[u8]) -> Result<EditPrefixIdentity, CheckpointError> {
    if vm.host.translate_display.is_some() {
        return Err(capture_refusal(
            BoundaryViolation::Host,
            "TCX character translation is outside the loaded-edit profile",
        ));
    }
    if vm.host.xord.as_slice() != identity_xord().as_slice() {
        return Err(capture_refusal(
            BoundaryViolation::Host,
            "non-identity xord is outside the loaded-edit profile",
        ));
    }
    let state = &vm.state;
    let Some(file) = state.files.first() else {
        return Err(capture_refusal(
            BoundaryViolation::Input,
            "no retained main file record",
        ));
    };
    if state.in_open != 1 || state.files.is_empty() {
        return Err(capture_refusal(
            BoundaryViolation::Input,
            format!(
                "{} file records with in_open {}, expected the one main file",
                state.files.len(),
                state.in_open
            ),
        ));
    }
    let next_line = file.next;
    if next_line == 0 {
        return Err(capture_refusal(
            BoundaryViolation::Input,
            "no buffered main-file line at the capture boundary",
        ));
    }
    if next_line >= file.lines.len() {
        return Err(capture_refusal(
            BoundaryViolation::Input,
            format!(
                "cursor at line {next_line} of {} has no unread main-file line",
                file.lines.len()
            ),
        ));
    }
    let end_line_char = state.eqtb.int_par(END_LINE_CHAR_CODE);
    if !(0..=255).contains(&end_line_char) {
        return Err(capture_refusal(
            BoundaryViolation::Input,
            "inactive \\endlinechar is outside the loaded-edit profile",
        ));
    }
    let identity_lines = split_lines(raw, true, &identity_xord());
    if identity_lines != file.lines {
        return Err(CheckpointError::source(
            "buffered source lines differ from the on-disk source under identity xord"
                .to_string(),
        ));
    }
    let current = file
        .lines
        .get(next_line - 1)
        .ok_or_else(|| CheckpointError::source("missing buffered current line".to_string()))?;
    check_cursor(state, next_line, current, end_line_char)
        .map_err(|detail| capture_refusal(BoundaryViolation::Input, detail))?;
    let prefix_len = raw_prefix_len(raw, next_line).ok_or_else(|| {
        capture_refusal(
            BoundaryViolation::Input,
            format!("could not locate the raw prefix ending at line {next_line}"),
        )
    })?;
    Ok(EditPrefixIdentity {
        len: prefix_len as u64,
        sha256: sha256(&raw[..prefix_len]),
        next_line: next_line as u64,
        line_count: file.lines.len() as u64,
        end_line_char,
    })
}

/// Capture one V7 loaded-edit capsule at the current live boundary.  All
/// validation happens before `State` is consumed; a refused call leaves the
/// Vm usable.
pub(crate) fn capture_loaded_edit(
    vm: &mut Vm,
    source_path: &Path,
) -> Result<(LoadedEditCapsule, LoadedBoundaryReport), CheckpointError> {
    let (format, boundary) = loaded::validate_loaded_capture(vm)?;
    let (source, raw) = source_snapshot(source_path, &vm.state.files, &vm.host)?;
    let prefix = capture_prefix(vm, &raw)?;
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
    ) = loaded::capture_loaded_runtime(vm, source_path)?;
    if file_history.first().map(|file| file.next) != Some(prefix.next_line as usize)
        || vm.state.files.len() != file_history.len()
    {
        return Err(CheckpointError::InvalidCapsule(
            "captured main history does not agree with the raw-prefix cursor".to_string(),
        ));
    }
    let raw_files = vm.raw_file_observations.clone();
    let interaction = vm.state.interaction;
    let etex = vm.state.etex;
    let live = std::mem::replace(&mut vm.state, State::new(interaction, etex));
    let state = FormatState::capture(live);
    let capsule = LoadedEditCapsule {
        magic: LOADED_EDIT_CAPSULE_MAGIC,
        version: LOADED_EDIT_CAPSULE_VERSION,
        engine: LOADED_EDIT_ENGINE_IDENTITY.to_string(),
        profile: LOADED_EDIT_PROFILE_NAME.to_string(),
        profile_version: LOADED_EDIT_PROFILE_VERSION,
        output_dir: display_path(&out_dir),
        job_name,
        boundary: boundary.clone(),
        source,
        prefix,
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

pub(super) fn validate_profile_host(host: &HostIdentity) -> Result<(), CheckpointError> {
    if host.translate_display.is_some() || host.xord.as_slice() != identity_xord().as_slice() {
        return Err(CheckpointError::IncompatibleProfile {
            expected: format!(
                "{LOADED_EDIT_PROFILE_NAME} v{LOADED_EDIT_PROFILE_VERSION} with identity xord and no TCX"
            ),
            found: host
                .translate_display
                .clone()
                .map(|path| format!("TCX {path}"))
                .unwrap_or_else(|| "non-identity xord".to_string()),
        });
    }
    Ok(())
}

/// Validate the capsule's internal main-file association and the current
/// source's immutable raw prefix.  Returns the current translated lines; only
/// `[next_line..]` may be installed after restore.
pub(super) fn validate_edit_source(
    source: &SourceIdentity,
    prefix: &EditPrefixIdentity,
    history: &[FileIdentity],
    state: &FormatState,
    source_path: &Path,
) -> Result<Vec<Vec<u8>>, CheckpointError> {
    if history.is_empty() || !history[0].main || history[0].index != 0 {
        return Err(CheckpointError::InvalidCapsule(
            "file history does not start with the main source".to_string(),
        ));
    }
    if state.files.len() != history.len() {
        return Err(CheckpointError::InvalidCapsule(format!(
            "capsule has {} FileData records, history has {}",
            state.files.len(),
            history.len()
        )));
    }
    let next_line = usize::try_from(prefix.next_line).map_err(|_| {
        CheckpointError::InvalidCapsule("prefix line does not fit usize".to_string())
    })?;
    let prefix_len = usize::try_from(prefix.len).map_err(|_| {
        CheckpointError::InvalidCapsule("prefix length does not fit usize".to_string())
    })?;
    if next_line == 0
        || prefix.next_line > prefix.line_count
        || prefix.line_count != state.files[0].lines.len() as u64
    {
        return Err(CheckpointError::InvalidCapsule(
            "prefix first-unread line/line count does not match the captured main file"
                .to_string(),
        ));
    }
    if next_line >= state.files[0].lines.len() {
        return Err(CheckpointError::InvalidCapsule(
            "captured main file has no unread line after the prefix".to_string(),
        ));
    }
    if state.files[0].next != next_line || history[0].next != next_line {
        return Err(CheckpointError::InvalidCapsule(
            "prefix cursor does not match the captured main FileData/history cursor"
                .to_string(),
        ));
    }
    if state.eqtb.int_par(END_LINE_CHAR_CODE) != prefix.end_line_char {
        return Err(CheckpointError::InvalidCapsule(
            "prefix \\endlinechar does not match the captured state".to_string(),
        ));
    }
    if !(0..=255).contains(&prefix.end_line_char) {
        return Err(CheckpointError::InvalidCapsule(
            "inactive \\endlinechar is outside the loaded-edit profile".to_string(),
        ));
    }
    if loaded::lines_sha256(&state.files[0].lines) != history[0].lines_sha256 {
        return Err(CheckpointError::InvalidCapsule(
            "captured main translated lines do not match the bound history digest"
                .to_string(),
        ));
    }
    if prefix.len > source.len {
        return Err(CheckpointError::InvalidCapsule(
            "prefix length exceeds the captured original source length".to_string(),
        ));
    }
    let canonical = canonical(source_path)?;
    if canonical.to_str().is_none() {
        return Err(CheckpointError::source(
            "resume source path is not valid UTF-8".to_string(),
        ));
    }
    if display_path(&canonical) != source.path
        || display_path(&canonical) != history[0].path
    {
        return Err(CheckpointError::source(format!(
            "resume source {} does not match captured {}",
            canonical.display(),
            source.path
        )));
    }
    let bytes =
        std::fs::read(&canonical).map_err(|error| CheckpointError::io(&canonical, error))?;
    if bytes.len() < prefix_len {
        return Err(CheckpointError::source(format!(
            "source is shorter than the captured raw prefix ({} < {} bytes)",
            bytes.len(),
            prefix_len
        )));
    }
    if sha256(&bytes[..prefix_len]) != prefix.sha256 {
        return Err(CheckpointError::source(
            "raw consumed/buffered main source prefix changed".to_string(),
        ));
    }
    if raw_prefix_len(&bytes[..prefix_len], next_line) != Some(prefix_len) {
        return Err(CheckpointError::InvalidCapsule(
            "saved prefix offset is not the end of its buffered line".to_string(),
        ));
    }
    let current_lines = split_lines(&bytes, true, &identity_xord());
    if current_lines.len() < next_line {
        return Err(CheckpointError::source(
            "source no longer contains the buffered current physical line".to_string(),
        ));
    }
    if current_lines[..next_line] != state.files[0].lines[..next_line] {
        return Err(CheckpointError::source(
            "edited source changed translated consumed/buffered main lines".to_string(),
        ));
    }
    Ok(current_lines)
}

/// Full V6 equality for every non-main package/dependency file record, plus
/// the main record's path/flags association.  The main bytes are deliberately
/// not compared here: `validate_edit_source` owns the immutable prefix.
pub(super) fn validate_non_main_history(
    source: &SourceIdentity,
    history: &[FileIdentity],
    source_path: &Path,
    host: &Host,
    aux_input: Option<&AuxInputBaseline>,
) -> Result<(), CheckpointError> {
    let source_canonical = canonical(source_path)?;
    if history[0].path != display_path(&source_canonical)
        || history[0].path != source.path
    {
        return Err(CheckpointError::source(
            "main file history path differs from the resume source".to_string(),
        ));
    }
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
        if position == 0 {
            continue;
        }
        if let Some(baseline) = aux_input {
            if position == baseline.file_index {
                if identity.path != baseline.path
                    || identity.len != baseline.len
                    || identity.sha256 != baseline.sha256
                    || identity.lines_sha256 != baseline.lines_sha256
                {
                    return Err(CheckpointError::InvalidCapsule(
                        "main auxiliary history record disagrees with the bound input baseline"
                            .to_string(),
                    ));
                }
                continue;
            }
        }
        let path = canonical(Path::new(&identity.path))?;
        if display_path(&path) != identity.path {
            return Err(CheckpointError::DependencyMismatch {
                kind: DependencyKind::Source,
                name: format!("file history {}", identity.index),
            });
        }
        let bytes =
            std::fs::read(&path).map_err(|error| CheckpointError::io(&path, error))?;
        if bytes.len() as u64 != identity.len || sha256(&bytes) != identity.sha256 {
            return Err(CheckpointError::DependencyMismatch {
                kind: DependencyKind::Source,
                name: format!("file history {}", identity.index),
            });
        }
        if loaded::lines_sha256(&host.read_file_lines(&path)) != identity.lines_sha256 {
            return Err(CheckpointError::DependencyMismatch {
                kind: DependencyKind::Source,
                name: format!("file history {} translated lines", identity.index),
            });
        }
    }
    Ok(())
}

/// Associate the restored main record with the prefix and current source, and
/// every other record with its bound history.  No log/auxiliary handle has been
/// published when this runs.
pub(super) fn validate_restored_edit_history(
    state: &State,
    history: &[FileIdentity],
    prefix: &EditPrefixIdentity,
    current_lines: &[Vec<u8>],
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
        if loaded::lines_sha256(&file.lines) != identity.lines_sha256 {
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
        if position == 0 {
            if path != source_canonical {
                return Err(CheckpointError::source(
                    "restored main file record differs from the resume source".to_string(),
                ));
            }
            let next_line = prefix.next_line as usize;
            if file.next != next_line || file.lines.len() as u64 != prefix.line_count {
                return Err(CheckpointError::InvalidCapsule(
                    "restored main file cursor/line count differs from the prefix".to_string(),
                ));
            }
            if current_lines.len() < next_line
                || current_lines[..next_line] != file.lines[..next_line]
            {
                return Err(CheckpointError::source(
                    "edited source changed translated consumed/buffered main lines before installation"
                        .to_string(),
                ));
            }
            let current = &file.lines[next_line - 1];
            check_cursor(
                state,
                next_line,
                current,
                state.eqtb.int_par(END_LINE_CHAR_CODE),
            )
            .map_err(|detail| {
                CheckpointError::UnsupportedBoundary(vec![BoundaryViolation::Input(detail)])
            })?;
        }
    }
    Ok(())
}

/// Resume the V7 loaded-edit capsule in a fresh tracked VM whose format was
/// already loaded by the ordinary full-decode route.  This remains the
/// control/fallback entry.
pub(crate) fn resume_loaded_edit_and_finish(
    vm: &mut Vm,
    capsule: LoadedEditCapsule,
    source_path: &Path,
) -> Result<ResumeOutcome, CheckpointError> {
    resume_loaded_edit_body(vm, capsule, source_path, None)
}

/// Private V7 fresh-resume entry.  The VM has deliberately not called
/// `load_format`; this path validates the capsule's exact canonical
/// path/length/full-file SHA-256 and the format framing, rebuilds handlers
/// through the ordinary registry, and never materialises the format `State`.
/// The ordinary full-load control above still exists and is tested alongside.
pub(crate) fn resume_loaded_edit_from_fresh_format(
    vm: &mut Vm,
    capsule: LoadedEditCapsule,
    source_path: &Path,
) -> Result<ResumeOutcome, CheckpointError> {
    check_loaded_edit_header(&capsule)?;
    if !vm.tracks_loaded_checkpoints() {
        return Err(CheckpointError::TrackingDisabled);
    }
    if vm.loaded_format_loaded || vm.loaded_format.is_some() {
        return Err(CheckpointError::FormatMismatch {
            detail: "fresh-format resume requires a VM that has not loaded a format".to_string(),
        });
    }
    // Reject dirty callers before even preparing handlers/format provenance.
    check_fresh_prepared_resume_vm(vm)?;
    let etex = capsule.state.etex;
    let prepared = vm
        .prepare_format_resume_identity(&capsule.format, etex)
        .map_err(|detail| CheckpointError::FormatMismatch { detail })?;
    resume_loaded_edit_body(vm, capsule, source_path, Some(prepared))
}

fn resume_loaded_edit_body(
    vm: &mut Vm,
    capsule: LoadedEditCapsule,
    source_path: &Path,
    prepared: Option<crate::dump::ResumeFormatPreparation>,
) -> Result<ResumeOutcome, CheckpointError> {
    check_loaded_edit_header(&capsule)?;
    let LoadedEditCapsule {
        output_dir: captured_output_dir,
        job_name,
        boundary,
        source,
        prefix,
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
    if prepared.is_some() {
        check_fresh_prepared_resume_vm(vm)?;
    } else {
        check_fresh_loaded_vm(vm, &format, state.interaction)?;
    }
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

    validate_profile_host(&host)?;
    let current_lines = validate_edit_source(&source, &prefix, &file_history, &state, source_path)?;
    validate_non_main_history(&source, &file_history, source_path, &vm.host, None)?;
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
    let aux_path = validate_aux(&aux, &out_dir, &job_name)?;
    // Preserve V6's persisted raw-observation contract.  A suffix edit may
    // change a saved main-file size/MD5/date/dump observation even though the
    // raw prefix is intact; the semantic receipt revalidation must therefore
    // refuse instead of exempting main-file requests.
    validate_raw_file_receipts(&raw_files, vm, &aux_path)?;

    let mut restored = restore_loaded_state(state, &boundary, &format, &aux)?;
    validate_restored_edit_history(
        &restored,
        &file_history,
        &prefix,
        /* current_lines */ &current_lines,
        source_path,
    )?;

    // Replacing only unread translated main lines is the whole edit contract.
    // The current buffered line is retained exactly; every non-main FileData
    // record is untouched.
    let next = prefix.next_line as usize;
    restored.files[0].lines.truncate(next);
    restored.files[0].lines.extend_from_slice(&current_lines[next..]);

    // Acquire both append handles locally before publishing VM/Host state, the
    // thread-local lookup guard, or the log file.  Acquisition failure leaves
    // the caller and VM as fresh as on entry.
    let log_handle = std::fs::OpenOptions::new()
        .append(true)
        .open(&log_canonical)
        .map_err(|error| CheckpointError::io(&log_canonical, error))?;
    let aux_handle = open_loaded_aux_append(&aux_path)
        .map_err(|error| CheckpointError::io(&aux_path, error))?;

    let aux_input_name = aux_path
        .file_name()
        .and_then(|value| value.to_str())
        .map(|value| value.as_bytes().to_vec())
        .ok_or_else(|| CheckpointError::InvalidCapsule("aux path has no file name".to_string()))?;
    // All fallible pre-publication work is complete. In particular, failed
    // append acquisition leaves format identity, handlers and Host unchanged.
    if let Some(prepared) = prepared {
        prepared.publish(vm);
    }
    apply_host(vm, &host);
    vm.host.log_file = Some(BufWriter::new(log_handle));
    vm.state = restored;
    vm.log_opened = true;
    vm.log_name = log.log_name.clone();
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
