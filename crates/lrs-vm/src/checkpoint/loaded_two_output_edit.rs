//! Private V12 two-output loaded-format checkpoint profile with an unread
//! main-file suffix edit.
//!
//! This is a *separate* framed crate-private family from V11
//! (`loaded_two_output`).  It nests the exact encoded V11 capsule as an audit
//! record and adds only the reviewed V7 raw-prefix admission: the current
//! source must be byte-identical through the raw prefix and buffered main
//! line, and only translated physical lines after the cursor may change.
//!
//! The nested V11 capsule is never published or serialized as an ordinary V11
//! capsule.  At resume the wrapper validates the outer frame, the exact inner
//! bytes/SHA, the original source/prefix association and the current edited
//! source, derives an *ephemeral* V11 capsule that changes only the main
//! source row and unread main `FileData` lines, and hands it to the unchanged
//! V11 resume entry points.  V11 remains the single owner of both aux/out
//! input baselines, receipts, write registers, PDF/destination/outline
//! ownership, append acquisition, same-VM retry and late-lookup rollback.
//!
//! V12 admits only canonical LF sources: every physical line is LF-terminated
//! and exactly its translated bytes (identity xord, no CR-before-LF, no
//! trailing spaces, no final partial line).  This makes the full original
//! source uniquely reconstructible from the nested V11 lines, so the stored
//! raw prefix can be bound exactly to the original source identity without
//! retaining an original-source backup or adding authentication.  The nested
//! V11 source row is rebound to the same prechecked read after V11 capture, so
//! a concurrent source rewrite cannot create a late typed refusal; remaining
//! post-capture failures are internal serialization/storage errors, not normal
//! admission refusals.
//!
//! No public CLI/API/primitive, ordinary dispatch hook, schema/format change,
//! post-shipout/PDF transaction, image, font-runtime or microtype support is
//! added.  This is not an incremental editor and makes no latency claim.

use super::loaded::{
    check_fresh_prepared_two_output_resume_vm, lines_sha256, LoadedBoundaryReport,
};
use super::loaded_edit::{
    capture_prefix, identity_xord, validate_edit_source, validate_profile_host,
};
use super::loaded_two_output::{
    decode_loaded_two_output, encode_loaded_two_output, resume_loaded_two_output_and_finish,
    resume_loaded_two_output_from_fresh_format, LoadedTwoOutputCapsule,
    LOADED_TWO_OUTPUT_CAPSULE_MAGIC, LOADED_TWO_OUTPUT_CAPSULE_VERSION,
    LOADED_TWO_OUTPUT_ENGINE_IDENTITY, LOADED_TWO_OUTPUT_PROFILE_NAME,
    LOADED_TWO_OUTPUT_PROFILE_VERSION,
};
use super::*;
use crate::eqtb::END_LINE_CHAR_CODE;
use crate::host::split_lines;
use crate::ids::TokenList;
use crate::{InputName, LexState, Vm};
use serde::{Deserialize, Serialize};
use std::path::Path;

pub(crate) const LOADED_TWO_OUTPUT_EDIT_CAPSULE_MAGIC: [u8; 8] = *b"LRSCKPTC";
pub(crate) const LOADED_TWO_OUTPUT_EDIT_CAPSULE_VERSION: u32 = 12;
pub(crate) const LOADED_TWO_OUTPUT_EDIT_PROFILE_NAME: &str =
    "loaded-format-stable-vmode-latex-article-two-output-outline-edit";
pub(crate) const LOADED_TWO_OUTPUT_EDIT_PROFILE_VERSION: u32 = 1;
/// Distinct engine/envelope identity for the V12 suffix-edit family.  It is
/// deliberately different from V11 even though the nested bytes are V11.
pub(crate) const LOADED_TWO_OUTPUT_EDIT_ENGINE_IDENTITY: &str = concat!(
    "lrs-vm/",
    env!("CARGO_PKG_VERSION"),
    "/schema-33/checkpoint-v12-loaded-format-two-output-outline-edit-r1"
);

const LOADED_TWO_OUTPUT_EDIT_FRAME_MAGIC: &[u8; 8] = b"LRSCKFRC";
const LOADED_TWO_OUTPUT_EDIT_FRAME_HEADER_LEN: usize = 8 + 8 + 32;
/// The immutable raw prefix is retained as evidence and to bind the V7 prefix
/// to the exact nested V11 capture (including raw CR/trailing-space bytes that
/// the translated `FileData` lines no longer distinguish).  It is not a
/// full-source backup: the editable suffix is never stored.
const MAX_EDIT_PREFIX_BYTES: usize = crate::MAX_LOADED_AUX_INPUT_BYTES;
/// Hard storage bounds so a hostile/corrupt capsule cannot request an
/// unbounded allocation.  The reviewed fixture's inner capsule is ~10 MB.
const MAX_EDIT_INNER_CAPSULE_BYTES: usize = 512 * 1024 * 1024;
const MAX_EDIT_OUTER_CAPSULE_BYTES: usize =
    MAX_EDIT_INNER_CAPSULE_BYTES + MAX_EDIT_PREFIX_BYTES + 1_048_576;

/// V12 envelope.  `original_source` and `original_prefix` are captured from
/// the same live boundary as the nested V11 capsule; together with the exact
/// inner bytes they bind the prefix to the original source identity rather
/// than only to a recomputable inner-byte digest.
pub(crate) struct LoadedTwoOutputEditCapsule {
    pub magic: [u8; 8],
    pub version: u32,
    pub engine: String,
    pub profile: String,
    pub profile_version: u32,
    /// Original full-source identity from the same capture.  This must equal
    /// the nested V11 `source` row exactly.
    pub original_source: SourceIdentity,
    /// V7 raw-prefix identity (length/SHA/line cursor/endlinechar).
    pub prefix: EditPrefixIdentity,
    /// Exact immutable raw bytes `source[..prefix.len]` observed at capture.
    pub original_prefix: Vec<u8>,
    /// SHA-256 of `inner_capsule` bytes (independent of the outer frame).
    pub inner_capsule_sha256: [u8; 32],
    /// Exact V11 encoded bytes; the audit record, never rewritten in place.
    pub inner_capsule: Vec<u8>,
}

#[derive(Serialize, Deserialize)]
struct LoadedTwoOutputEditCapsuleWire {
    magic: [u8; 8],
    version: u32,
    engine: String,
    profile: String,
    profile_version: u32,
    original_source: SourceIdentity,
    prefix: EditPrefixIdentity,
    original_prefix: Vec<u8>,
    inner_capsule_sha256: [u8; 32],
    inner_capsule: Vec<u8>,
}

fn capture_refusal(
    category: fn(String) -> BoundaryViolation,
    detail: impl Into<String>,
) -> CheckpointError {
    CheckpointError::UnsupportedBoundary(vec![category(detail.into())])
}

fn invalid(detail: impl Into<String>) -> CheckpointError {
    CheckpointError::InvalidCapsule(detail.into())
}

/// V12 admits only a canonical raw source: every translated physical line is
/// LF-terminated and unchanged from its raw bytes (identity xord, no CR before
/// LF, no trailing spaces, no final partial line).  Under that restriction the
/// full original source is uniquely reconstructible from the normalized
/// `FileData` lines, so the stored raw prefix can be bound exactly to the
/// nested V11 source identity without retaining an original-source backup.
fn canonical_source_bytes(lines: &[Vec<u8>]) -> Vec<u8> {
    let mut bytes = Vec::new();
    for line in lines {
        bytes.extend_from_slice(line);
        bytes.push(b'\n');
    }
    bytes
}

fn check_loaded_two_output_edit_header(
    capsule: &LoadedTwoOutputEditCapsule,
) -> Result<(), CheckpointError> {
    if capsule.magic != LOADED_TWO_OUTPUT_EDIT_CAPSULE_MAGIC {
        return Err(invalid("magic bytes are not LRSCKPTC"));
    }
    if capsule.version != LOADED_TWO_OUTPUT_EDIT_CAPSULE_VERSION {
        return Err(CheckpointError::UnsupportedVersion {
            expected: LOADED_TWO_OUTPUT_EDIT_CAPSULE_VERSION,
            found: capsule.version,
        });
    }
    if capsule.engine != LOADED_TWO_OUTPUT_EDIT_ENGINE_IDENTITY {
        return Err(CheckpointError::IncompatibleEngine {
            expected: LOADED_TWO_OUTPUT_EDIT_ENGINE_IDENTITY.to_string(),
            found: capsule.engine.clone(),
        });
    }
    if capsule.profile != LOADED_TWO_OUTPUT_EDIT_PROFILE_NAME
        || capsule.profile_version != LOADED_TWO_OUTPUT_EDIT_PROFILE_VERSION
    {
        return Err(CheckpointError::IncompatibleProfile {
            expected: format!(
                "{LOADED_TWO_OUTPUT_EDIT_PROFILE_NAME} v{LOADED_TWO_OUTPUT_EDIT_PROFILE_VERSION}"
            ),
            found: format!("{} v{}", capsule.profile, capsule.profile_version),
        });
    }
    let prefix_len = usize::try_from(capsule.prefix.len)
        .map_err(|_| invalid("V12 prefix length does not fit usize"))?;
    if prefix_len > MAX_EDIT_PREFIX_BYTES {
        return Err(invalid("V12 raw prefix exceeds the bounded edit storage"));
    }
    if capsule.original_prefix.len() != prefix_len {
        return Err(invalid(
            "V12 raw prefix bytes do not match the recorded prefix length",
        ));
    }
    if capsule.prefix.next_line == 0
        || capsule.prefix.line_count == 0
        || capsule.prefix.next_line > capsule.prefix.line_count
    {
        return Err(invalid(
            "V12 prefix first-unread line/line count is inconsistent",
        ));
    }
    if !(0..=255).contains(&capsule.prefix.end_line_char) {
        return Err(invalid(
            "V12 prefix \\endlinechar is outside the supported edit profile",
        ));
    }
    if capsule.prefix.len > capsule.original_source.len {
        return Err(invalid(
            "V12 prefix length exceeds the captured original source length",
        ));
    }
    if capsule.inner_capsule.len() > MAX_EDIT_INNER_CAPSULE_BYTES {
        return Err(invalid(
            "V12 nested V11 capsule exceeds the bounded edit storage",
        ));
    }
    Ok(())
}

fn check_inner_header(inner: &LoadedTwoOutputCapsule) -> Result<(), CheckpointError> {
    if inner.magic != LOADED_TWO_OUTPUT_CAPSULE_MAGIC {
        return Err(invalid("nested capsule magic bytes are not LRSCKPTB"));
    }
    if inner.version != LOADED_TWO_OUTPUT_CAPSULE_VERSION {
        return Err(CheckpointError::UnsupportedVersion {
            expected: LOADED_TWO_OUTPUT_CAPSULE_VERSION,
            found: inner.version,
        });
    }
    if inner.engine != LOADED_TWO_OUTPUT_ENGINE_IDENTITY {
        return Err(CheckpointError::IncompatibleEngine {
            expected: LOADED_TWO_OUTPUT_ENGINE_IDENTITY.to_string(),
            found: inner.engine.clone(),
        });
    }
    if inner.profile != LOADED_TWO_OUTPUT_PROFILE_NAME
        || inner.profile_version != LOADED_TWO_OUTPUT_PROFILE_VERSION
    {
        return Err(CheckpointError::IncompatibleProfile {
            expected: format!(
                "{LOADED_TWO_OUTPUT_PROFILE_NAME} v{LOADED_TWO_OUTPUT_PROFILE_VERSION}"
            ),
            found: format!("{} v{}", inner.profile, inner.profile_version),
        });
    }
    Ok(())
}

pub(crate) fn encode_loaded_two_output_edit(
    capsule: &LoadedTwoOutputEditCapsule,
) -> Result<Vec<u8>, CheckpointError> {
    let wire = LoadedTwoOutputEditCapsuleWire {
        magic: capsule.magic,
        version: capsule.version,
        engine: capsule.engine.clone(),
        profile: capsule.profile.clone(),
        profile_version: capsule.profile_version,
        original_source: capsule.original_source.clone(),
        prefix: capsule.prefix.clone(),
        original_prefix: capsule.original_prefix.clone(),
        inner_capsule_sha256: capsule.inner_capsule_sha256,
        inner_capsule: capsule.inner_capsule.clone(),
    };
    let payload =
        bincode::serialize(&wire).map_err(|error| CheckpointError::Serialize(error.to_string()))?;
    let mut bytes = Vec::with_capacity(LOADED_TWO_OUTPUT_EDIT_FRAME_HEADER_LEN + payload.len());
    bytes.extend_from_slice(LOADED_TWO_OUTPUT_EDIT_FRAME_MAGIC);
    bytes.extend_from_slice(&(payload.len() as u64).to_le_bytes());
    bytes.extend_from_slice(&sha256(&payload));
    bytes.extend_from_slice(&payload);
    Ok(bytes)
}

pub(crate) fn decode_loaded_two_output_edit(
    bytes: &[u8],
) -> Result<LoadedTwoOutputEditCapsule, CheckpointError> {
    if bytes.len() < LOADED_TWO_OUTPUT_EDIT_FRAME_HEADER_LEN {
        return Err(invalid("invalid V12 two-output-edit capsule framing"));
    }
    if bytes.len() > MAX_EDIT_OUTER_CAPSULE_BYTES {
        return Err(invalid(
            "V12 two-output-edit capsule exceeds the bounded edit storage",
        ));
    }
    if &bytes[..8] != LOADED_TWO_OUTPUT_EDIT_FRAME_MAGIC {
        return Err(invalid("invalid V12 two-output-edit capsule framing"));
    }
    let len = u64::from_le_bytes(
        bytes[8..16]
            .try_into()
            .expect("fixed V12 edit frame length"),
    );
    let payload = &bytes[LOADED_TWO_OUTPUT_EDIT_FRAME_HEADER_LEN..];
    if len != payload.len() as u64 || bytes[16..48] != sha256(payload) {
        return Err(invalid(
            "V12 two-output-edit capsule integrity check failed",
        ));
    }
    let wire: LoadedTwoOutputEditCapsuleWire = bincode::deserialize(payload)
        .map_err(|error| CheckpointError::InvalidCapsule(error.to_string()))?;
    Ok(LoadedTwoOutputEditCapsule {
        magic: wire.magic,
        version: wire.version,
        engine: wire.engine,
        profile: wire.profile,
        profile_version: wire.profile_version,
        original_source: wire.original_source,
        prefix: wire.prefix,
        original_prefix: wire.original_prefix,
        inner_capsule_sha256: wire.inner_capsule_sha256,
        inner_capsule: wire.inner_capsule,
    })
}

pub(crate) fn write_loaded_two_output_edit_capsule(
    path: &Path,
    capsule: &LoadedTwoOutputEditCapsule,
) -> Result<usize, CheckpointError> {
    let bytes = encode_loaded_two_output_edit(capsule)?;
    std::fs::write(path, &bytes).map_err(|error| CheckpointError::io(path, error))?;
    Ok(bytes.len())
}

/// Capture-time association against the live `State`.  Runs before V11
/// consumes the state.
fn check_live_capture_association(
    vm: &Vm,
    source: &SourceIdentity,
    raw: &[u8],
    prefix: &EditPrefixIdentity,
    original_prefix: &[u8],
) -> Result<(), CheckpointError> {
    let next_line = usize::try_from(prefix.next_line)
        .map_err(|_| invalid("V12 prefix line does not fit usize"))?;
    let main = vm
        .state
        .files
        .first()
        .ok_or_else(|| capture_refusal(BoundaryViolation::Input, "no main FileData record"))?;
    if canonical_source_bytes(&main.lines) != raw {
        return Err(capture_refusal(
            BoundaryViolation::Input,
            "V12 suffix-edit profile requires a canonical LF source with no CR, trailing spaces or final partial line",
        ));
    }
    if main.next != next_line {
        return Err(invalid(
            "V12 prefix cursor does not match the live main FileData cursor",
        ));
    }
    if main.lines.len() as u64 != prefix.line_count {
        return Err(invalid(
            "V12 prefix line count does not match the live main FileData lines",
        ));
    }
    if prefix.len > source.len || original_prefix.len() as u64 != prefix.len {
        return Err(invalid(
            "V12 raw prefix length is inconsistent with the original source",
        ));
    }
    if sha256(original_prefix) != prefix.sha256 {
        return Err(invalid("V12 raw prefix bytes do not hash to the prefix"));
    }
    let prefix_lines = split_lines(original_prefix, true, &identity_xord());
    if prefix_lines.len() != next_line
        || main.lines.get(..next_line) != Some(prefix_lines.as_slice())
    {
        return Err(invalid(
            "V12 raw prefix does not translate to the live consumed/buffered main lines",
        ));
    }
    if next_line >= main.lines.len() {
        return Err(capture_refusal(
            BoundaryViolation::Input,
            "V12 capture has no unread main-file line after the prefix",
        ));
    }
    if vm.state.eqtb.int_par(END_LINE_CHAR_CODE) != prefix.end_line_char {
        return Err(invalid(
            "V12 prefix \\endlinechar does not match the live state",
        ));
    }
    Ok(())
}

/// Post-capture association.  By construction this repeats the invariants
/// already checked against the live state; a failure is an internal
/// inconsistency, not a normal admission refusal.
fn check_inner_capture_association(
    source: &SourceIdentity,
    prefix: &EditPrefixIdentity,
    original_prefix: &[u8],
    inner: &LoadedTwoOutputCapsule,
) -> Result<(), CheckpointError> {
    check_inner_header(inner)?;
    if &inner.source != source {
        return Err(invalid(
            "V12 capture source identity differs from the nested V11 source",
        ));
    }
    let next_line = usize::try_from(prefix.next_line)
        .map_err(|_| invalid("V12 prefix line does not fit usize"))?;
    let Some(main) = inner.state.files.first() else {
        return Err(invalid("nested V11 capsule has no main FileData record"));
    };
    let Some(history) = inner.file_history.first() else {
        return Err(invalid("nested V11 capsule has no main file history row"));
    };
    if !history.main
        || history.index != 0
        || history.path != source.path
        || history.len != source.len
        || history.sha256 != source.sha256
    {
        return Err(invalid(
            "nested V11 main file history does not agree with the original source",
        ));
    }
    if main.next != next_line
        || history.next != next_line
        || main.lines.len() as u64 != prefix.line_count
    {
        return Err(invalid(
            "nested V11 main cursor/line count does not agree with the V12 prefix",
        ));
    }
    if inner.state.eqtb.int_par(END_LINE_CHAR_CODE) != prefix.end_line_char {
        return Err(invalid(
            "nested V11 \\endlinechar does not agree with the V12 prefix",
        ));
    }
    if lines_sha256(&main.lines) != history.lines_sha256 {
        return Err(invalid(
            "nested V11 main translated lines do not match their bound history digest",
        ));
    }
    let reconstructed = canonical_source_bytes(&main.lines);
    if reconstructed.len() as u64 != source.len || sha256(&reconstructed) != source.sha256 {
        return Err(invalid(
            "nested V11 original source is not the canonical LF reconstruction of its translated lines",
        ));
    }
    if original_prefix != &reconstructed[..prefix.len as usize] {
        return Err(invalid(
            "V12 raw prefix is not the exact prefix of the nested V11 original source",
        ));
    }
    if sha256(original_prefix) != prefix.sha256
        || split_lines(original_prefix, true, &identity_xord())
            != main.lines[..next_line]
    {
        return Err(invalid(
            "V12 raw prefix is not associated with the nested V11 main lines",
        ));
    }
    Ok(())
}

fn finish_capture(
    source: SourceIdentity,
    prefix: EditPrefixIdentity,
    original_prefix: Vec<u8>,
    mut inner: LoadedTwoOutputCapsule,
    boundary: LoadedBoundaryReport,
) -> Result<(LoadedTwoOutputEditCapsule, LoadedBoundaryReport), CheckpointError> {
    // Bind the nested V11 source row to the source bytes that were actually
    // prechecked and to the live interpreter lines.  V11 rereads the source
    // during its own capture; a concurrent rewrite after our admission must
    // not create a late typed refusal or a hybrid original identity.  The
    // prefix itself came from the same prechecked read, and the live
    // `FileData` lines are the bytes the interpreter consumed.
    inner.source = source.clone();
    if let Some(history) = inner.file_history.first_mut() {
        history.path = source.path.clone();
        history.len = source.len;
        history.sha256 = source.sha256;
        if let Some(main) = inner.state.files.first() {
            history.lines_sha256 = lines_sha256(&main.lines);
        }
    }
    if let Err(error) = check_inner_capture_association(&source, &prefix, &original_prefix, &inner) {
        // This is an internal invariant failure after V11 consumed State; it
        // is not a normal admission refusal.  All V12 admission checks above
        // ran before consumption.
        return Err(error);
    }
    let inner_capsule = encode_loaded_two_output(&inner)?;
    if inner_capsule.len() > MAX_EDIT_INNER_CAPSULE_BYTES {
        return Err(invalid(
            "nested V11 capsule exceeds the bounded V12 edit storage",
        ));
    }
    let capsule = LoadedTwoOutputEditCapsule {
        magic: LOADED_TWO_OUTPUT_EDIT_CAPSULE_MAGIC,
        version: LOADED_TWO_OUTPUT_EDIT_CAPSULE_VERSION,
        engine: LOADED_TWO_OUTPUT_EDIT_ENGINE_IDENTITY.to_string(),
        profile: LOADED_TWO_OUTPUT_EDIT_PROFILE_NAME.to_string(),
        profile_version: LOADED_TWO_OUTPUT_EDIT_PROFILE_VERSION,
        original_source: source,
        prefix,
        original_prefix,
        inner_capsule_sha256: sha256(&inner_capsule),
        inner_capsule,
    };
    Ok((capsule, boundary))
}

fn capture_loaded_two_output_edit_impl(
    vm: &mut Vm,
    source_path: &Path,
) -> Result<(LoadedTwoOutputEditCapsule, LoadedBoundaryReport), CheckpointError> {
    if !vm.tracks_second_output() {
        return Err(CheckpointError::TrackingDisabled);
    }
    let (source, raw) = source_snapshot(source_path, &vm.state.files, &vm.host)?;
    validate_profile_host(&host_identity(vm))?;
    let prefix = capture_prefix(vm, &raw)?;
    let prefix_len = usize::try_from(prefix.len)
        .map_err(|_| invalid("V12 prefix length does not fit usize"))?;
    if prefix_len > MAX_EDIT_PREFIX_BYTES {
        return Err(capture_refusal(
            BoundaryViolation::Input,
            "raw main-source prefix exceeds the bounded V12 edit storage",
        ));
    }
    let original_prefix = raw[..prefix_len].to_vec();
    check_live_capture_association(vm, &source, &raw, &prefix, &original_prefix)?;

    let (inner, boundary) = loaded_two_output::capture_loaded_two_output(vm, source_path)?;
    finish_capture(source, prefix, original_prefix, inner, boundary)
}

/// Capture one V12 suffix-edit capsule at the current live boundary.  All
/// V12-specific admission and association checks run before the nested V11
/// capture consumes `State`; a typed refusal leaves the VM usable.
pub(crate) fn capture_loaded_two_output_edit(
    vm: &mut Vm,
    source_path: &Path,
) -> Result<(LoadedTwoOutputEditCapsule, LoadedBoundaryReport), CheckpointError> {
    capture_loaded_two_output_edit_impl(vm, source_path)
}

/// Mirror of the reviewed V7 `check_cursor` formula over the serialized
/// `FormatState` (the live `State` type is not available before restore).  It
/// binds the restored main cursor to the buffered current line and
/// `\endlinechar` without restoring or recapturing.
fn check_format_cursor(
    state: &FormatState,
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
    let empty_list = state
        .token_lists
        .get(top.list.index())
        .is_some_and(TokenList::is_empty);
    if top.state == LexState::TokenList || !empty_list {
        return Err("top input holds a token list".to_string());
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

/// Validate the V12 prefix against the exact nested V11 capture and return
/// the current edited translated lines.
fn validate_prefix_against_inner(
    prefix: &EditPrefixIdentity,
    original_source: &SourceIdentity,
    original_prefix: &[u8],
    inner: &LoadedTwoOutputCapsule,
    source_path: &Path,
) -> Result<Vec<Vec<u8>>, CheckpointError> {
    check_inner_header(inner)?;
    if &inner.source != original_source {
        return Err(invalid(
            "V12 prefix is not associated with the nested V11 original source identity",
        ));
    }
    let prefix_len = usize::try_from(prefix.len)
        .map_err(|_| invalid("V12 prefix length does not fit usize"))?;
    if original_prefix.len() != prefix_len || sha256(original_prefix) != prefix.sha256 {
        return Err(invalid(
            "V12 raw prefix bytes do not match the recorded prefix identity",
        ));
    }
    let next_line = usize::try_from(prefix.next_line)
        .map_err(|_| invalid("V12 prefix line does not fit usize"))?;
    let Some(history) = inner.file_history.first() else {
        return Err(invalid("nested V11 capsule has no main file history row"));
    };
    if !history.main || history.index != 0 {
        return Err(invalid(
            "nested V11 file history does not start with the main source",
        ));
    }
    if history.path != original_source.path
        || history.len != original_source.len
        || history.sha256 != original_source.sha256
    {
        return Err(invalid(
            "nested V11 main file history does not agree with the original source identity",
        ));
    }
    let Some(main) = inner.state.files.first() else {
        return Err(invalid("nested V11 capsule has no main FileData record"));
    };
    if main.next != next_line
        || history.next != next_line
        || main.lines.len() as u64 != prefix.line_count
    {
        return Err(invalid(
            "V12 prefix cursor/line count does not match the nested V11 main file",
        ));
    }
    if inner.state.eqtb.int_par(END_LINE_CHAR_CODE) != prefix.end_line_char {
        return Err(invalid(
            "V12 prefix \\endlinechar does not match the nested V11 state",
        ));
    }
    if lines_sha256(&main.lines) != history.lines_sha256 {
        return Err(invalid(
            "nested V11 main translated lines do not match their bound history digest",
        ));
    }
    let reconstructed = canonical_source_bytes(&main.lines);
    if reconstructed.len() as u64 != original_source.len
        || sha256(&reconstructed) != original_source.sha256
    {
        return Err(invalid(
            "nested V11 original source is not the canonical LF reconstruction of its translated lines",
        ));
    }
    if original_prefix != &reconstructed[..prefix_len] {
        return Err(invalid(
            "V12 raw prefix is not the exact prefix of the nested V11 original source",
        ));
    }
    if split_lines(original_prefix, true, &identity_xord()) != main.lines[..next_line] {
        return Err(invalid(
            "V12 raw prefix does not translate to the nested V11 consumed/buffered lines",
        ));
    }
    let current = main
        .lines
        .get(next_line - 1)
        .ok_or_else(|| invalid("nested V11 capsule has no buffered current line"))?;
    check_format_cursor(&inner.state, next_line, current, prefix.end_line_char)
        .map_err(|detail| capture_refusal(BoundaryViolation::Input, detail))?;
    if next_line >= main.lines.len() {
        return Err(invalid(
            "nested V11 capsule has no unread main line after the prefix",
        ));
    }

    let current_lines =
        validate_edit_source(original_source, prefix, &inner.file_history, &inner.state, source_path)?;
    if current_lines.len() <= next_line {
        return Err(CheckpointError::source(
            "edited source has no unread physical line after the captured prefix".to_string(),
        ));
    }
    Ok(current_lines)
}

/// Derive the *ephemeral* V11 capsule used for resume.  Only the allowlisted
/// main-source identity and unread main `FileData` lines change; the rest of
/// the nested capsule (including every non-main file, output, receipt, PDF,
/// format, host and log field) is preserved byte-for-byte when re-encoded.
pub(crate) fn derive_edited_inner_in_place(
    inner: &mut LoadedTwoOutputCapsule,
    current_lines: &[Vec<u8>],
    edited_bytes: &[u8],
) {
    inner.source.len = edited_bytes.len() as u64;
    inner.source.sha256 = sha256(edited_bytes);
    if let Some(history) = inner.file_history.first_mut() {
        history.len = inner.source.len;
        history.sha256 = inner.source.sha256;
        history.lines_sha256 = lines_sha256(current_lines);
    }
    if let Some(main) = inner.state.files.first_mut() {
        main.lines = current_lines.to_vec();
    }
}

pub(crate) fn derive_edited_inner(
    mut inner: LoadedTwoOutputCapsule,
    current_lines: &[Vec<u8>],
    edited_bytes: &[u8],
) -> LoadedTwoOutputCapsule {
    derive_edited_inner_in_place(&mut inner, current_lines, edited_bytes);
    inner
}

/// Boxed decode keeps the 22 KB `LoadedTwoOutputCapsule` return slot out of
/// the wrapper frames that are live while bincode deserializes the nested
/// `FormatState`, preserving the reviewed V11 decoder's normal-stack margin.
fn decode_inner_boxed(bytes: &[u8]) -> Result<Box<LoadedTwoOutputCapsule>, CheckpointError> {
    Ok(Box::new(decode_loaded_two_output(bytes)?))
}

fn prepare_edited_inner_boxed(
    capsule: &LoadedTwoOutputEditCapsule,
    source_path: &Path,
) -> Result<Box<LoadedTwoOutputCapsule>, CheckpointError> {
    check_loaded_two_output_edit_header(capsule)?;
    if sha256(&capsule.inner_capsule) != capsule.inner_capsule_sha256 {
        return Err(invalid(
            "V12 nested V11 capsule bytes do not match the bound inner SHA-256",
        ));
    }
    let mut inner = decode_inner_boxed(&capsule.inner_capsule)?;
    let current_lines = validate_prefix_against_inner(
        &capsule.prefix,
        &capsule.original_source,
        &capsule.original_prefix,
        &inner,
        source_path,
    )?;
    // Re-read once after the reviewed V7 source validation so the derivation
    // cannot install bytes that differ from the prefix that was just proved.
    let canonical_source = canonical(source_path)?;
    let edited_bytes = std::fs::read(&canonical_source)
        .map_err(|error| CheckpointError::io(&canonical_source, error))?;
    let prefix_len = usize::try_from(capsule.prefix.len)
        .map_err(|_| invalid("V12 prefix length does not fit usize"))?;
    if edited_bytes.len() < prefix_len
        || sha256(&edited_bytes[..prefix_len]) != capsule.prefix.sha256
        || split_lines(&edited_bytes, true, &identity_xord()) != current_lines
    {
        return Err(CheckpointError::source(
            "edited source changed during V12 prefix validation".to_string(),
        ));
    }
    derive_edited_inner_in_place(&mut inner, &current_lines, &edited_bytes);
    Ok(inner)
}

/// Full-load V12 resume control: validate the V12 envelope/prefix, derive the
/// ephemeral V11 capsule and delegate to the unchanged V11 full-load entry.
pub(crate) fn resume_loaded_two_output_edit_and_finish(
    vm: &mut Vm,
    capsule: LoadedTwoOutputEditCapsule,
    source_path: &Path,
) -> Result<ResumeOutcome, CheckpointError> {
    if !vm.tracks_second_output() {
        return Err(CheckpointError::TrackingDisabled);
    }
    let inner = prepare_edited_inner_boxed(&capsule, source_path)?;
    resume_loaded_two_output_and_finish(vm, *inner, source_path)
}

/// Prepared-format V12 resume: same V12 admission, then the unchanged V11
/// fresh-format entry prepares/publishes the exact format identity.  No V11
/// allow-edit flag or public helper widening exists.
pub(crate) fn resume_loaded_two_output_edit_from_fresh_format(
    vm: &mut Vm,
    capsule: LoadedTwoOutputEditCapsule,
    source_path: &Path,
) -> Result<ResumeOutcome, CheckpointError> {
    if !vm.tracks_second_output() {
        return Err(CheckpointError::TrackingDisabled);
    }
    if vm.loaded_format_loaded || vm.loaded_format.is_some() {
        return Err(CheckpointError::FormatMismatch {
            detail: "fresh-format resume requires a VM that has not loaded a format".to_string(),
        });
    }
    check_fresh_prepared_two_output_resume_vm(vm)?;
    let inner = prepare_edited_inner_boxed(&capsule, source_path)?;
    resume_loaded_two_output_from_fresh_format(vm, *inner, source_path)
}

#[cfg(test)]
mod unit_tests {
    use super::*;

    fn sample_capsule() -> LoadedTwoOutputEditCapsule {
        let inner = vec![1u8, 2, 3, 4];
        LoadedTwoOutputEditCapsule {
            magic: LOADED_TWO_OUTPUT_EDIT_CAPSULE_MAGIC,
            version: LOADED_TWO_OUTPUT_EDIT_CAPSULE_VERSION,
            engine: LOADED_TWO_OUTPUT_EDIT_ENGINE_IDENTITY.to_string(),
            profile: LOADED_TWO_OUTPUT_EDIT_PROFILE_NAME.to_string(),
            profile_version: LOADED_TWO_OUTPUT_EDIT_PROFILE_VERSION,
            original_source: SourceIdentity {
                path: "/tmp/article.tex".to_string(),
                len: 64,
                sha256: [7; 32],
            },
            prefix: EditPrefixIdentity {
                len: 32,
                sha256: [9; 32],
                next_line: 4,
                line_count: 8,
                end_line_char: 13,
            },
            original_prefix: vec![b'x'; 32],
            inner_capsule_sha256: sha256(&inner),
            inner_capsule: inner,
        }
    }

    #[test]
    fn two_output_edit_family_identity_is_distinct_and_header_roundtrips() {
        assert_ne!(
            LOADED_TWO_OUTPUT_EDIT_CAPSULE_MAGIC,
            LOADED_TWO_OUTPUT_CAPSULE_MAGIC
        );
        assert_ne!(
            LOADED_TWO_OUTPUT_EDIT_CAPSULE_VERSION,
            LOADED_TWO_OUTPUT_CAPSULE_VERSION
        );
        assert_ne!(
            LOADED_TWO_OUTPUT_EDIT_ENGINE_IDENTITY,
            LOADED_TWO_OUTPUT_ENGINE_IDENTITY
        );
        assert_ne!(
            LOADED_TWO_OUTPUT_EDIT_PROFILE_NAME,
            LOADED_TWO_OUTPUT_PROFILE_NAME
        );
        let capsule = sample_capsule();
        check_loaded_two_output_edit_header(&capsule).expect("valid V12 header");
        let bytes = encode_loaded_two_output_edit(&capsule).expect("encode V12 capsule");
        assert_eq!(&bytes[..8], LOADED_TWO_OUTPUT_EDIT_FRAME_MAGIC);
        let decoded = decode_loaded_two_output_edit(&bytes).expect("decode V12 capsule");
        assert_eq!(decoded.magic, capsule.magic);
        assert_eq!(decoded.version, capsule.version);
        assert_eq!(decoded.original_source, capsule.original_source);
        assert_eq!(decoded.prefix, capsule.prefix);
        assert_eq!(decoded.original_prefix, capsule.original_prefix);
        assert_eq!(decoded.inner_capsule_sha256, capsule.inner_capsule_sha256);
        assert_eq!(decoded.inner_capsule, capsule.inner_capsule);
    }

    #[test]
    fn canonical_source_reconstruction_is_exact_lf_bytes() {
        let lines = vec![b"alpha".to_vec(), Vec::new(), b"beta".to_vec()];
        assert_eq!(canonical_source_bytes(&lines), b"alpha\n\nbeta\n");
    }

    #[test]
    fn two_output_edit_header_rejects_prefix_and_inner_bound_violations() {
        let mut capsule = sample_capsule();
        capsule.prefix.len = 33;
        assert!(check_loaded_two_output_edit_header(&capsule).is_err());
        let mut capsule = sample_capsule();
        capsule.original_prefix.pop();
        assert!(check_loaded_two_output_edit_header(&capsule).is_err());
        let mut capsule = sample_capsule();
        capsule.prefix.next_line = 0;
        assert!(check_loaded_two_output_edit_header(&capsule).is_err());
        let mut capsule = sample_capsule();
        capsule.prefix.end_line_char = 256;
        assert!(check_loaded_two_output_edit_header(&capsule).is_err());
        let mut capsule = sample_capsule();
        capsule.inner_capsule.push(5);
        assert!(check_loaded_two_output_edit_header(&capsule).is_ok());
        assert_ne!(sha256(&capsule.inner_capsule), capsule.inner_capsule_sha256);
        let mut bytes = encode_loaded_two_output_edit(&capsule).expect("encode");
        bytes[16] ^= 1;
        assert!(decode_loaded_two_output_edit(&bytes).is_err());
        let mut capsule = sample_capsule();
        capsule.version = 11;
        assert!(check_loaded_two_output_edit_header(&capsule).is_err());
        let mut capsule = sample_capsule();
        capsule.engine = LOADED_TWO_OUTPUT_ENGINE_IDENTITY.to_string();
        assert!(check_loaded_two_output_edit_header(&capsule).is_err());
    }
}
