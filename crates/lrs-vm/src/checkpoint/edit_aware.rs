//! Crate-private edit-aware checkpoint profile (V3 capsule).
//!
//! This is the productionised form of the reviewed test-only prefix-reuse
//! proof.  It is deliberately a *separate* capsule family from the unchanged
//! V2 profile: one main input file, INITEX/e-TeX/batch, positive outer
//! vertical mode before the first shipout, the closed no-group/no-conditional/
//! no-live-input boundary, identity character translation, an active supported
//! `\endlinechar`, and at least one unread physical source line.
//!
//! Capture stores the raw byte offset and digest of every consumed physical
//! line plus the currently buffered line, the first unread line/cursor, and
//! the complete ordinary capsule state.  Resume needs only the capsule and
//! the current source: the raw prefix must be byte-identical, while translated
//! unread lines may be inserted, deleted or changed.  Page/macro/register
//! state is retained from capture; only the unread translated lines are
//! installed.  There is no public CLI/primitive/API and no editor or general
//! LaTeX transaction claim.

use super::*;
use crate::host::split_lines;
use crate::END_LINE_CHAR_CODE;

const EDIT_FRAME_MAGIC: &[u8; 8] = b"LRSCKFR3";
const EDIT_FRAME_HEADER_LEN: usize = 8 + 8 + 32;

/// A V3 envelope.  It intentionally repeats the common V2 fields instead of
/// sharing a serialized struct, so the V2 layout and frame bytes stay frozen.
#[derive(Serialize, Deserialize)]
pub(crate) struct EditAwareCapsule {
    pub magic: [u8; 8],
    pub version: u32,
    pub engine: String,
    pub profile: String,
    pub profile_version: u32,
    pub output_dir: String,
    pub job_name: String,
    pub boundary: BoundaryReport,
    pub source: SourceIdentity,
    pub prefix: EditPrefixIdentity,
    pub dependencies: Vec<Dependency>,
    pub host: HostIdentity,
    pub log: LogIdentity,
    pub state: FormatState,
}

fn capture_refusal(
    category: fn(String) -> BoundaryViolation,
    detail: impl Into<String>,
) -> CheckpointError {
    CheckpointError::UnsupportedBoundary(vec![category(detail.into())])
}

fn identity_xord() -> [u8; 256] {
    std::array::from_fn(|index| index as u8)
}

/// V3 header checks.  The V2 `check_header` is not reused because its
/// envelope/profile identity is a different contract.
pub(crate) fn check_header(capsule: &EditAwareCapsule) -> Result<(), CheckpointError> {
    if capsule.magic != EDIT_CAPSULE_MAGIC {
        return Err(CheckpointError::InvalidCapsule(
            "magic bytes are not LRSCKPT3".to_string(),
        ));
    }
    if capsule.version != EDIT_CAPSULE_VERSION {
        return Err(CheckpointError::UnsupportedVersion {
            expected: EDIT_CAPSULE_VERSION,
            found: capsule.version,
        });
    }
    if capsule.engine != EDIT_ENGINE_IDENTITY {
        return Err(CheckpointError::IncompatibleEngine {
            expected: EDIT_ENGINE_IDENTITY.to_string(),
            found: capsule.engine.clone(),
        });
    }
    if capsule.profile != EDIT_PROFILE_NAME || capsule.profile_version != EDIT_PROFILE_VERSION {
        return Err(CheckpointError::IncompatibleProfile {
            expected: format!("{EDIT_PROFILE_NAME} v{EDIT_PROFILE_VERSION}"),
            found: format!("{} v{}", capsule.profile, capsule.profile_version),
        });
    }
    Ok(())
}

pub(crate) fn encode(capsule: &EditAwareCapsule) -> Result<Vec<u8>, CheckpointError> {
    let payload = bincode::serialize(capsule)
        .map_err(|error| CheckpointError::Serialize(error.to_string()))?;
    let mut bytes = Vec::with_capacity(EDIT_FRAME_HEADER_LEN + payload.len());
    bytes.extend_from_slice(EDIT_FRAME_MAGIC);
    bytes.extend_from_slice(&(payload.len() as u64).to_le_bytes());
    bytes.extend_from_slice(&sha256(&payload));
    bytes.extend_from_slice(&payload);
    Ok(bytes)
}

pub(crate) fn decode(bytes: &[u8]) -> Result<EditAwareCapsule, CheckpointError> {
    if bytes.len() < EDIT_FRAME_HEADER_LEN || &bytes[..8] != EDIT_FRAME_MAGIC {
        return Err(CheckpointError::InvalidCapsule(
            "invalid edit-aware V3 capsule framing".to_string(),
        ));
    }
    let len = u64::from_le_bytes(bytes[8..16].try_into().expect("fixed frame length"));
    let payload = &bytes[EDIT_FRAME_HEADER_LEN..];
    if len != payload.len() as u64 || bytes[16..48] != sha256(payload) {
        return Err(CheckpointError::InvalidCapsule(
            "edit-aware capsule integrity check failed".to_string(),
        ));
    }
    bincode::deserialize(payload)
        .map_err(|error| CheckpointError::InvalidCapsule(error.to_string()))
}

pub(crate) fn write_capsule(
    path: &Path,
    capsule: &EditAwareCapsule,
) -> Result<usize, CheckpointError> {
    let bytes = encode(capsule)?;
    std::fs::write(path, &bytes).map_err(|error| CheckpointError::io(path, error))?;
    Ok(bytes.len())
}

/// Raw half-open prefix ending after the physical line at one-based
/// `next_line`.  A valid edit profile always has such an LF because there is
/// at least one following physical line.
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
/// The returned detail is deliberately specific enough for evidence to name
/// the failing invariant without parsing prose.
fn check_cursor(
    state: &State,
    next_line: usize,
    current: &[u8],
    end_line_char: i32,
) -> Result<(), String> {
    if state.input_stack.len() != 2 {
        return Err(format!(
            "input stack has {} levels, expected terminal + file",
            state.input_stack.len()
        ));
    }
    let top = state
        .input_stack
        .last()
        .ok_or_else(|| "input stack is empty".to_string())?;
    if !matches!(top.name, InputName::File(0)) {
        return Err(format!(
            "top input is {:?}, not the one main file",
            top.name
        ));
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
            "input line {} differs from saved first-unread line {next_line}",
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

fn capture_prefix(
    vm: &Vm,
    identity: &CaptureIdentity,
) -> Result<EditPrefixIdentity, CheckpointError> {
    if vm.host.translate_display.is_some() {
        return Err(capture_refusal(
            BoundaryViolation::Host,
            "TCX character translation is outside the edit-prefix profile",
        ));
    }
    if vm.host.xord.as_slice() != identity_xord().as_slice() {
        return Err(capture_refusal(
            BoundaryViolation::Host,
            "non-identity xord is outside the edit-prefix profile",
        ));
    }
    let state = &vm.state;
    if state.files.len() != 1 || state.in_open != 1 {
        return Err(capture_refusal(
            BoundaryViolation::Input,
            format!(
                "{} file records with in_open {}, expected one main file",
                state.files.len(),
                state.in_open
            ),
        ));
    }
    let file = &state.files[0];
    let lines = &file.lines;
    let next_line = file.next;
    if next_line == 0 {
        return Err(capture_refusal(
            BoundaryViolation::Input,
            "no current buffered physical line",
        ));
    }
    if next_line >= lines.len() {
        return Err(capture_refusal(
            BoundaryViolation::Input,
            format!(
                "cursor at line {next_line} of {} has no unread physical line",
                lines.len()
            ),
        ));
    }
    let end_line_char = state.eqtb.int_par(END_LINE_CHAR_CODE);
    if !(0..=255).contains(&end_line_char) {
        return Err(capture_refusal(
            BoundaryViolation::Input,
            "inactive \\endlinechar is outside the supported edit profile",
        ));
    }
    let identity_lines = split_lines(&identity.raw_source, true, &identity_xord());
    if identity_lines != *lines {
        return Err(CheckpointError::source(
            "buffered source lines differ from the raw source under identity xord".to_string(),
        ));
    }
    let current = lines
        .get(next_line - 1)
        .ok_or_else(|| CheckpointError::source("missing current buffered line".to_string()))?;
    check_cursor(state, next_line, current, end_line_char)
        .map_err(|detail| capture_refusal(BoundaryViolation::Input, detail))?;
    let prefix_len = raw_prefix_len(&identity.raw_source, next_line).ok_or_else(|| {
        capture_refusal(
            BoundaryViolation::Input,
            format!("could not locate the raw prefix ending at line {next_line}"),
        )
    })?;
    Ok(EditPrefixIdentity {
        len: prefix_len as u64,
        sha256: sha256(&identity.raw_source[..prefix_len]),
        next_line: next_line as u64,
        line_count: lines.len() as u64,
        end_line_char,
    })
}

/// Capture a V3 edit-aware capsule at the current live boundary.  Like the V2
/// entry point, this validates everything before consuming `State`; a refused
/// call leaves the Vm usable.
pub(crate) fn capture(
    vm: &mut Vm,
    source_path: &Path,
) -> Result<(EditAwareCapsule, BoundaryReport), CheckpointError> {
    let identity = capture_identity(vm, source_path)?;
    let prefix = capture_prefix(vm, &identity)?;
    let runtime = capture_runtime(vm, source_path)?;

    let interaction = vm.state.interaction;
    let etex = vm.state.etex;
    let live = std::mem::replace(&mut vm.state, State::new(interaction, etex));
    let state = FormatState::capture(live);
    let capsule = EditAwareCapsule {
        magic: EDIT_CAPSULE_MAGIC,
        version: EDIT_CAPSULE_VERSION,
        engine: EDIT_ENGINE_IDENTITY.to_string(),
        profile: EDIT_PROFILE_NAME.to_string(),
        profile_version: EDIT_PROFILE_VERSION,
        output_dir: display_path(&runtime.out_dir),
        job_name: runtime.job_name,
        boundary: identity.boundary.clone(),
        source: identity.source,
        prefix,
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

/// Resume-only profile guard: the saved host must have no TCX display profile
/// and an identity `xord`.  The capsule builder refuses anything else, so a
/// mutation is an incompatible profile rather than a source mismatch.
pub(super) fn validate_profile_host(host: &HostIdentity) -> Result<(), CheckpointError> {
    if host.translate_display.is_some() || host.xord.as_slice() != identity_xord().as_slice() {
        return Err(CheckpointError::IncompatibleProfile {
            expected: format!(
                "{EDIT_PROFILE_NAME} v{EDIT_PROFILE_VERSION} with identity xord and no TCX"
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

/// Validate capsule/source/prefix association and the current raw prefix.
/// Returns the translated lines of the current source; only their unread tail
/// is installed after the restored cursor has been checked.
pub(super) fn validate_source(
    prefix: &EditPrefixIdentity,
    source: &SourceIdentity,
    state: &FormatState,
    source_path: &Path,
) -> Result<Vec<Vec<u8>>, CheckpointError> {
    let canonical = canonical(source_path)?;
    if canonical.to_str().is_none() {
        return Err(CheckpointError::source(
            "resume source path is not valid UTF-8".to_string(),
        ));
    }
    if display_path(&canonical) != source.path {
        return Err(CheckpointError::source(format!(
            "resume source {} does not match captured {}",
            canonical.display(),
            source.path
        )));
    }
    let next_line = usize::try_from(prefix.next_line).map_err(|_| {
        CheckpointError::InvalidCapsule("prefix line does not fit usize".to_string())
    })?;
    let prefix_len = usize::try_from(prefix.len).map_err(|_| {
        CheckpointError::InvalidCapsule("prefix length does not fit usize".to_string())
    })?;
    if next_line == 0 || prefix.next_line > prefix.line_count {
        return Err(CheckpointError::InvalidCapsule(
            "prefix first-unread line is outside the captured line count".to_string(),
        ));
    }
    if prefix.len > source.len {
        return Err(CheckpointError::InvalidCapsule(
            "prefix length exceeds the captured source length".to_string(),
        ));
    }
    if state.files.len() != 1 || state.in_open != 1 {
        return Err(CheckpointError::InvalidCapsule(format!(
            "capsule has {} file records with in_open {}, expected one main file",
            state.files.len(),
            state.in_open
        )));
    }
    let file = &state.files[0];
    if file.next as u64 != prefix.next_line || file.lines.len() as u64 != prefix.line_count {
        return Err(CheckpointError::InvalidCapsule(
            "prefix cursor/line count does not match the captured file state".to_string(),
        ));
    }
    if state.eqtb.int_par(END_LINE_CHAR_CODE) != prefix.end_line_char {
        return Err(CheckpointError::InvalidCapsule(
            "prefix \\endlinechar does not match the captured state".to_string(),
        ));
    }
    if !(0..=255).contains(&prefix.end_line_char) {
        return Err(CheckpointError::InvalidCapsule(
            "inactive \\endlinechar is outside the edit-prefix profile".to_string(),
        ));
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
            "raw consumed/buffered source prefix changed".to_string(),
        ));
    }
    if raw_prefix_len(&bytes[..prefix_len], next_line) != Some(prefix_len) {
        return Err(CheckpointError::InvalidCapsule(
            "saved prefix offset is not the end of its first-unread line".to_string(),
        ));
    }
    let current_lines = split_lines(&bytes, true, &identity_xord());
    if current_lines.len() < next_line {
        return Err(CheckpointError::source(
            "source no longer contains the buffered current physical line".to_string(),
        ));
    }
    if current_lines[..next_line] != file.lines[..next_line] {
        return Err(CheckpointError::source(
            "translated consumed/buffered lines changed".to_string(),
        ));
    }
    Ok(current_lines)
}

/// Validate the restored cursor/buffer and the live `\endlinechar` before the
/// unread suffix is installed or the log is reopened.
pub(super) fn validate_restored(
    state: &State,
    prefix: &EditPrefixIdentity,
    current_lines: &[Vec<u8>],
) -> Result<(), CheckpointError> {
    let next_line = usize::try_from(prefix.next_line).map_err(|_| {
        CheckpointError::InvalidCapsule("prefix line does not fit usize".to_string())
    })?;
    if state.files.len() != 1 || state.in_open != 1 {
        return Err(CheckpointError::UnsupportedBoundary(vec![
            BoundaryViolation::Input(
                "restored state does not have exactly one main file".to_string(),
            ),
        ]));
    }
    let file = &state.files[0];
    if file.next != next_line {
        return Err(CheckpointError::UnsupportedBoundary(vec![
            BoundaryViolation::Input(format!(
                "restored file cursor {} differs from saved line {next_line}",
                file.next
            )),
        ]));
    }
    let end_line_char = state.eqtb.int_par(END_LINE_CHAR_CODE);
    if end_line_char != prefix.end_line_char {
        return Err(CheckpointError::UnsupportedBoundary(vec![
            BoundaryViolation::Input(format!(
                "restored \\endlinechar {end_line_char} differs from captured {}",
                prefix.end_line_char
            )),
        ]));
    }
    if current_lines.len() < next_line || current_lines[..next_line] != file.lines[..next_line] {
        return Err(CheckpointError::source(
            "translated consumed/buffered lines changed before installation".to_string(),
        ));
    }
    let current = &file.lines[next_line - 1];
    check_cursor(state, next_line, current, end_line_char).map_err(|detail| {
        CheckpointError::UnsupportedBoundary(vec![BoundaryViolation::Input(detail)])
    })
}

/// Resume the V3 capsule in a fresh VM.  The only source argument is the
/// current on-disk file; no old-source copy or separate edit plan exists.
pub(crate) fn resume_edit_aware_and_finish(
    vm: &mut Vm,
    capsule: EditAwareCapsule,
    source_path: &Path,
) -> Result<ResumeOutcome, CheckpointError> {
    check_header(&capsule)?;
    let EditAwareCapsule {
        output_dir,
        job_name,
        boundary,
        source,
        prefix,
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
        ResumeSourceMode::EditPrefix(prefix),
    )
}
