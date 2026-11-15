//! Private V8 loaded-format profile: genuine second-pass article with one
//! main auxiliary that is both an input baseline and this run's output.
//!
//! V7 required the one auxiliary output to have been created new by the
//! captured run.  A normal second LaTeX pass instead reads the first pass's
//! `.aux`, then `\openout` truncates that same path and the run owns the new
//! output prefix.  V8 is a distinct capsule family that binds those two
//! identities separately:
//!
//! * `AuxInputBaseline` is the exact bytes, canonical path, read-time
//!   metadata and translated-line digest recorded at the ordinary
//!   `start_input` seam before truncation;
//! * `AuxStreamIdentity` remains the newly owned durable output prefix,
//!   stream id/register and append position.
//!
//! The profile still requires the V7 article/one-auxiliary/pre-first-shipout
//! boundary, identity xord/no TCX, pristine PDF/font runtime, closed other
//! resources and the unread-main-suffix edit contract.  It is not a
//! relaxation of V2/V3/V6/V7, and the ordinary `.lfmt`/CLI path is unchanged.

use super::loaded::{
    capture_loaded_runtime_with_aux, check_fresh_loaded_vm,
    check_fresh_prepared_resume_vm, current_request_target, external_receipt_failure, lines_sha256,
    loaded_output_context,
    open_loaded_aux_append, raw_file_role_failure, reproduce_raw_observation,
    restore_loaded_state, rollback_loaded_resume, validate_aux, AuxInputBaseline,
    AuxStreamIdentity, FileIdentity, LoadedBoundaryReport,
};
use super::loaded_edit::{
    capture_prefix, identity_xord, validate_edit_source, validate_non_main_history,
    validate_profile_host, validate_restored_edit_history,
};
use super::*;
use crate::host::split_lines;
use crate::{RawFileObservation, RawFileObservationPhase, State, Vm};
use serde::{Deserialize, Serialize};
use std::io::BufWriter;
use std::path::{Path, PathBuf};

pub(crate) const LOADED_AUX_CAPSULE_MAGIC: [u8; 8] = *b"LRSCKPT8";
pub(crate) const LOADED_AUX_CAPSULE_VERSION: u32 = 8;
pub(crate) const LOADED_AUX_PROFILE_NAME: &str =
    "loaded-format-stable-vmode-latex-article-mainaux-input-baseline";
pub(crate) const LOADED_AUX_PROFILE_VERSION: u32 = 1;
/// r2 requires phase-preserving receipt deduplication and original-request
/// revalidation; older r1 captures cannot certify the stronger producer rule.
/// The separate read-time auxiliary input baseline is layered on the
/// reviewed V7 exact-format, raw-prefix edit, dependency, environment and
/// one-main-auxiliary output contracts.
pub(crate) const LOADED_AUX_ENGINE_IDENTITY: &str = concat!(
    "lrs-vm/",
    env!("CARGO_PKG_VERSION"),
    "/schema-33/checkpoint-v8-loaded-format-mainaux-input-baseline-r2"
);

const LOADED_AUX_FRAME_MAGIC: &[u8; 8] = b"LRSCKFR8";
const LOADED_AUX_FRAME_HEADER_LEN: usize = 8 + 8 + 32;

/// New V8 envelope.  The unchanged schema-33 DTO is nested; the envelope
/// carries loaded-format, edit-prefix, main-aux input baseline and owned
/// output provenance that the DTO cannot.
#[derive(Serialize, Deserialize)]
pub(crate) struct LoadedAuxCapsule {
    pub magic: [u8; 8],
    pub version: u32,
    pub engine: String,
    pub profile: String,
    pub profile_version: u32,
    pub output_dir: String,
    pub job_name: String,
    pub boundary: LoadedBoundaryReport,
    pub source: SourceIdentity,
    pub prefix: EditPrefixIdentity,
    /// Every `FileData` record at capture.  The bound main-aux record carries
    /// the input-baseline length/digest, not the truncated output disk bytes.
    pub file_history: Vec<FileIdentity>,
    /// Exact main-aux input read before `\openout`.
    pub aux_input: AuxInputBaseline,
    /// Utility receipts plus their event-time role.  `raw_files` keeps the
    /// unchanged receipt layout; `raw_phases` is V8-only metadata.
    pub raw_files: Vec<RawFileObservation>,
    pub raw_phases: Vec<RawFileObservationPhase>,
    pub dependencies: Vec<Dependency>,
    pub format: LoadedFormatIdentity,
    pub host: HostIdentity,
    pub log: LogIdentity,
    /// Newly owned durable output prefix/position for the same canonical aux.
    pub aux: AuxStreamIdentity,
    pub state: FormatState,
}

fn check_loaded_aux_header(capsule: &LoadedAuxCapsule) -> Result<(), CheckpointError> {
    if capsule.magic != LOADED_AUX_CAPSULE_MAGIC {
        return Err(CheckpointError::InvalidCapsule(
            "magic bytes are not LRSCKPT8".to_string(),
        ));
    }
    if capsule.version != LOADED_AUX_CAPSULE_VERSION {
        return Err(CheckpointError::UnsupportedVersion {
            expected: LOADED_AUX_CAPSULE_VERSION,
            found: capsule.version,
        });
    }
    if capsule.engine != LOADED_AUX_ENGINE_IDENTITY {
        return Err(CheckpointError::IncompatibleEngine {
            expected: LOADED_AUX_ENGINE_IDENTITY.to_string(),
            found: capsule.engine.clone(),
        });
    }
    if capsule.profile != LOADED_AUX_PROFILE_NAME
        || capsule.profile_version != LOADED_AUX_PROFILE_VERSION
    {
        return Err(CheckpointError::IncompatibleProfile {
            expected: format!("{LOADED_AUX_PROFILE_NAME} v{LOADED_AUX_PROFILE_VERSION}"),
            found: format!("{} v{}", capsule.profile, capsule.profile_version),
        });
    }
    Ok(())
}

pub(crate) fn encode_loaded_aux(
    capsule: &LoadedAuxCapsule,
) -> Result<Vec<u8>, CheckpointError> {
    let payload = bincode::serialize(capsule)
        .map_err(|error| CheckpointError::Serialize(error.to_string()))?;
    let mut bytes = Vec::with_capacity(LOADED_AUX_FRAME_HEADER_LEN + payload.len());
    bytes.extend_from_slice(LOADED_AUX_FRAME_MAGIC);
    bytes.extend_from_slice(&(payload.len() as u64).to_le_bytes());
    bytes.extend_from_slice(&sha256(&payload));
    bytes.extend_from_slice(&payload);
    Ok(bytes)
}

pub(crate) fn decode_loaded_aux(bytes: &[u8]) -> Result<LoadedAuxCapsule, CheckpointError> {
    if bytes.len() < LOADED_AUX_FRAME_HEADER_LEN || &bytes[..8] != LOADED_AUX_FRAME_MAGIC {
        return Err(CheckpointError::InvalidCapsule(
            "invalid V8 loaded-aux capsule framing".to_string(),
        ));
    }
    let len = u64::from_le_bytes(bytes[8..16].try_into().expect("fixed frame length"));
    let payload = &bytes[LOADED_AUX_FRAME_HEADER_LEN..];
    if len != payload.len() as u64 || bytes[16..48] != sha256(payload) {
        return Err(CheckpointError::InvalidCapsule(
            "loaded-aux capsule integrity check failed".to_string(),
        ));
    }
    bincode::deserialize(payload)
        .map_err(|error| CheckpointError::InvalidCapsule(error.to_string()))
}

pub(crate) fn write_loaded_aux_capsule(
    path: &Path,
    capsule: &LoadedAuxCapsule,
) -> Result<usize, CheckpointError> {
    let bytes = encode_loaded_aux(capsule)?;
    std::fs::write(path, &bytes).map_err(|error| CheckpointError::io(path, error))?;
    Ok(bytes.len())
}

fn capture_refusal(category: fn(String) -> BoundaryViolation, detail: impl Into<String>) -> CheckpointError {
    CheckpointError::UnsupportedBoundary(vec![category(detail.into())])
}

/// The one live auxiliary output this profile may own.  Unlike the V6/V7
/// helper, `created_new` need not be true; the V8 baseline check below is the
/// only reason a pre-existing path can be accepted.
fn live_main_aux_output(
    vm: &Vm,
    out_dir: &Path,
    job_name: &str,
) -> Result<(u8, PathBuf, bool), CheckpointError> {
    let mut ids: Vec<u8> = vm.host.open_out.keys().copied().collect();
    ids.sort_unstable();
    if ids.len() != 1 {
        return Err(capture_refusal(
            BoundaryViolation::Host,
            format!(
                "{} output streams are open, expected exactly one auxiliary stream",
                ids.len()
            ),
        ));
    }
    let id = ids[0];
    if vm.host.created_out_files.len() != 1 {
        return Err(capture_refusal(
            BoundaryViolation::Output,
            format!(
                "{} output files were opened, expected exactly the auxiliary",
                vm.host.created_out_files.len()
            ),
        ));
    }
    let name = vm
        .host
        .open_out_paths
        .get(&id)
        .cloned()
        .ok_or_else(|| {
            capture_refusal(
                BoundaryViolation::Host,
                "open output stream has no recorded path",
            )
        })?;
    let path = canonical(Path::new(&name)).map_err(|_| {
        capture_refusal(
            BoundaryViolation::Host,
            format!("auxiliary path {name:?} is not resolvable"),
        )
    })?;
    let created_canonical = canonical(Path::new(&vm.host.created_out_files[0])).map_err(|_| {
        capture_refusal(
            BoundaryViolation::Output,
            format!(
                "opened output {:?} is not resolvable",
                vm.host.created_out_files[0]
            ),
        )
    })?;
    if created_canonical != path {
        return Err(capture_refusal(
            BoundaryViolation::Output,
            format!(
                "opened output {} does not match open stream {}",
                created_canonical.display(),
                path.display()
            ),
        ));
    }
    let expected_name = format!("{job_name}.aux");
    if path.parent() != Some(out_dir)
        || path.file_name().and_then(|value| value.to_str()) != Some(expected_name.as_str())
    {
        return Err(capture_refusal(
            BoundaryViolation::Host,
            format!(
                "open output {} is not {}/{expected_name}",
                path.display(),
                out_dir.display()
            ),
        ));
    }
    let created_new = vm
        .host
        .open_out_created_new
        .get(&id)
        .copied()
        .unwrap_or(false);
    Ok((id, path, created_new))
}

/// Bind the exact auxiliary bytes read by this run to its `FileData` record
/// and to the later output open.  All facts are taken from the read/open
/// event ledgers recorded before the current disk file became output.
pub(super) fn capture_main_aux_baseline(
    vm: &Vm,
    out_dir: &Path,
    job_name: &str,
) -> Result<AuxInputBaseline, CheckpointError> {
    if !vm.tracks_loaded_checkpoints() {
        return Err(CheckpointError::TrackingDisabled);
    }
    if vm.loaded_input_read_overflow {
        return Err(capture_refusal(
            BoundaryViolation::Input,
            "main auxiliary input read tracking overflowed; exact bytes cannot be certified",
        ));
    }
    let (id, aux_path, created_new) = live_main_aux_output(vm, out_dir, job_name)?;
    if created_new {
        return Err(capture_refusal(
            BoundaryViolation::Output,
            "V8 requires a pre-existing main auxiliary input baseline; use the V7 profile \
             for a created-new first pass",
        ));
    }
    let aux_bytes = crate::observation_path_bytes(&aux_path);
    let aux_display = display_path(&aux_path);

    let mut opens = vm
        .loaded_output_opens
        .iter()
        .filter(|open| open.stream == id && open.canonical == aux_bytes);
    let open = opens.next().ok_or_else(|| {
        capture_refusal(
            BoundaryViolation::Output,
            "no tracked \\openout event matches the live auxiliary stream and path",
        )
    })?;
    if opens.next().is_some() {
        return Err(capture_refusal(
            BoundaryViolation::Output,
            "multiple tracked \\openout events match the live auxiliary; refusing an \
             ambiguous input/output ordering",
        ));
    }

    let mut records = vm
        .state
        .files
        .iter()
        .enumerate()
        .filter(|(index, file)| {
            *index != 0
                && canonical(Path::new(&file.display))
                    .ok()
                    .is_some_and(|path| path == aux_path)
        });
    let (file_index, file) = records.next().ok_or_else(|| {
        capture_refusal(
            BoundaryViolation::Input,
            format!(
                "no non-main FileData record corresponds to the captured auxiliary {}",
                aux_path.display()
            ),
        )
    })?;
    if records.next().is_some() {
        return Err(capture_refusal(
            BoundaryViolation::Input,
            "multiple FileData records correspond to the captured auxiliary; refusing an \
             ambiguous input baseline",
        ));
    }

    let mut reads = vm
        .loaded_input_reads
        .iter()
        .filter(|read| read.canonical == aux_path);
    let read = reads.next().ok_or_else(|| {
        capture_refusal(
            BoundaryViolation::Input,
            format!(
                "no read-time input baseline was recorded for the captured auxiliary {}",
                aux_path.display()
            ),
        )
    })?;
    if reads.next().is_some() {
        return Err(capture_refusal(
            BoundaryViolation::Input,
            "multiple read-time input baselines were recorded for the captured auxiliary",
        ));
    }
    if read.file_index != file_index {
        return Err(capture_refusal(
            BoundaryViolation::Input,
            format!(
                "auxiliary input read belongs to FileData record {}, captured record is {}",
                read.file_index, file_index
            ),
        ));
    }
    if read.display != file.display {
        return Err(capture_refusal(
            BoundaryViolation::Input,
            "auxiliary input read display differs from the retained FileData display",
        ));
    }
    if read.seq >= open.seq {
        return Err(capture_refusal(
            BoundaryViolation::Output,
            "auxiliary input read was not ordered before the output open that truncated it",
        ));
    }
    if read.len != read.bytes.len() as u64
        || crate::checkpoint::sha256(&read.bytes) != read.sha256
    {
        return Err(capture_refusal(
            BoundaryViolation::Input,
            "retained auxiliary input bytes do not match their recorded read identity",
        ));
    }
    if read.bytes.len() > crate::MAX_LOADED_AUX_INPUT_BYTES {
        return Err(capture_refusal(
            BoundaryViolation::Input,
            "auxiliary input exceeds the bounded V8 baseline storage",
        ));
    }
    // V8 requires identity xord/no TCX (also enforced by capture_prefix), so
    // the recorded raw bytes must translate exactly to the lines the
    // interpreter retains.
    let translated = split_lines(&read.bytes, true, &identity_xord());
    if translated != file.lines {
        return Err(capture_refusal(
            BoundaryViolation::Input,
            "recorded auxiliary input bytes do not translate to the retained FileData lines",
        ));
    }
    let lines_digest = lines_sha256(&file.lines);
    if file.display.is_empty() {
        return Err(capture_refusal(
            BoundaryViolation::Input,
            "captured auxiliary FileData record has no display path",
        ));
    }
    Ok(AuxInputBaseline {
        file_index,
        path: aux_display,
        bytes: read.bytes.clone(),
        len: read.len,
        sha256: read.sha256,
        modified: read.modified,
        lines_sha256: lines_digest,
        read_seq: read.seq,
        open_seq: open.seq,
        open_stream: id,
    })
}

/// The outcome a saved input-baseline utility result must have if it was
/// produced from the exact bytes/metadata this run read.
fn baseline_receipt_result(
    vm: &Vm,
    observation: &RawFileObservation,
    baseline: &AuxInputBaseline,
) -> Vec<u8> {
    match observation.utility {
        crate::RawFileUtility::Md5File => crate::pdfutil::md5_hex(&baseline.bytes),
        crate::RawFileUtility::FileSize => baseline.len.to_string().into_bytes(),
        crate::RawFileUtility::FileModDate => {
            let epoch = baseline.modified.unwrap_or(vm.pdf.start_epoch);
            let use_utc = crate::host::Host::force_source_date()
                && vm.host.source_date_epoch().is_some();
            crate::pdfutil::pdf_date(epoch, use_utc).into_bytes()
        }
        crate::RawFileUtility::FileDump => {
            if observation.length == 0 {
                Vec::new()
            } else {
                let start = observation.offset.min(baseline.bytes.len());
                let end = start
                    .saturating_add(observation.length)
                    .min(baseline.bytes.len());
                crate::pdfutil::escape_hex(&baseline.bytes[start..end])
            }
        }
    }
}

fn check_baseline_receipt(
    vm: &Vm,
    observation: &RawFileObservation,
    baseline: &AuxInputBaseline,
) -> Option<String> {
    let expected = crate::observation_path_bytes(Path::new(&baseline.path));
    match &observation.target {
        crate::RawFileTarget::Missing => {
            return Some(format!(
                "{} observation for {:?} was Missing before the bound auxiliary input \
                 baseline existed",
                observation.utility.as_str(),
                observation.request
            ))
        }
        crate::RawFileTarget::Present(target) if target != &expected => {
            return Some(format!(
                "{} observation for {:?} named a present target other than the bound \
                 auxiliary input",
                observation.utility.as_str(),
                observation.request
            ))
        }
        crate::RawFileTarget::Present(_) => {}
    }
    let result = baseline_receipt_result(vm, observation, baseline);
    if result.len() != observation.result_len
        || crate::checkpoint::sha256(&result) != observation.result_sha256
    {
        return Some(format!(
            "pre-openout {} observation for {:?} does not match the exact auxiliary input \
             bytes/metadata actually read; it cannot be exempted by the later output path",
            observation.utility.as_str(),
            observation.request
        ));
    }
    None
}

/// Capture-time strict validation of every receipt against its actual
/// event-time role.  External receipts keep the full V6 re-observation rule;
/// auxiliary input receipts are recomputed from the tracked baseline; any
/// post-openout auxiliary receipt is refused rather than exempted by path.
pub(super) fn validate_capture_receipts(
    vm: &Vm,
    baseline: &AuxInputBaseline,
) -> Result<(), CheckpointError> {
    if vm.raw_file_observation_overflow {
        return Err(capture_refusal(
            BoundaryViolation::RawFile,
            "more than 1024 distinct pre-capture raw-file utility observations cannot be \
             represented by this profile",
        ));
    }
    if vm.raw_file_observation_phases.len() != vm.raw_file_observations.len() {
        return Err(capture_refusal(
            BoundaryViolation::RawFile,
            "raw-file observation phases are not associated with every receipt",
        ));
    }
    let expected = crate::observation_path_bytes(Path::new(&baseline.path));
    let mut failures = Vec::new();
    for (observation, phase) in vm
        .raw_file_observations
        .iter()
        .zip(&vm.raw_file_observation_phases)
    {
        if let Some(detail) = raw_file_role_failure(observation) {
            failures.push(detail);
            continue;
        }
        match (phase, &observation.role) {
            (RawFileObservationPhase::NotAux, crate::RawFileRole::External) => {
                let (path, result) = reproduce_raw_observation(vm, observation);
                if let Some(detail) = external_receipt_failure(observation, path, &result) {
                    failures.push(detail);
                }
            }
            (
                RawFileObservationPhase::AuxInputBaseline,
                crate::RawFileRole::OwnedAux { expected: role_target },
            ) => {
                if role_target != &expected {
                    failures.push(format!(
                        "{} observation for {:?} was stamped for auxiliary {}, but the \
                         read-time input baseline is {}",
                        observation.utility.as_str(),
                        observation.request,
                        Path::new(&crate::observation_path(role_target)).display(),
                        Path::new(&baseline.path).display()
                    ));
                    continue;
                }
                if let Some(detail) = check_baseline_receipt(vm, observation, baseline) {
                    failures.push(detail);
                }
            }
            (RawFileObservationPhase::AuxOwnedOutput, _) => {
                failures.push(format!(
                    "post-\\openout {} observation for {:?} names this run's auxiliary \
                     output; the durable output prefix cannot certify its event-time bytes",
                    observation.utility.as_str(),
                    observation.request
                ));
            }
            (
                RawFileObservationPhase::SecondOutputInputBaseline
                | RawFileObservationPhase::SecondOutputOwnedOutput,
                _,
            )
            | (
                _,
                crate::RawFileRole::OwnedOut { .. },
            ) => {
                failures.push(format!(
                    "{} observation for {:?} names a second owned output, which this \
                     profile does not accept",
                    observation.utility.as_str(),
                    observation.request
                ));
            }
            (phase, role) => {
                failures.push(format!(
                    "{} observation for {:?} has role {role:?} inconsistent with event-time \
                     phase {phase:?}",
                    observation.utility.as_str(),
                    observation.request
                ));
            }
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

/// Resume-time receipt validation.  Input-baseline results are checked against
/// the capsule's already-executed bytes (the frame digest guards accidental
/// corruption), not against the current disk file, which is now output.
pub(super) fn validate_resume_receipts(
    vm: &Vm,
    receipts: &[RawFileObservation],
    phases: &[RawFileObservationPhase],
    baseline: &AuxInputBaseline,
) -> Result<(), CheckpointError> {
    if receipts.len() != phases.len() {
        return Err(CheckpointError::InvalidCapsule(
            "loaded-aux capsule receipt/phase counts differ".to_string(),
        ));
    }
    let expected = crate::observation_path_bytes(Path::new(&baseline.path));
    let mut failures = Vec::new();
    for (observation, phase) in receipts.iter().zip(phases) {
        if let Some(detail) = raw_file_role_failure(observation) {
            failures.push(detail);
            continue;
        }
        match (phase, &observation.role) {
            (RawFileObservationPhase::NotAux, crate::RawFileRole::External) => {
                let (path, result) = reproduce_raw_observation(vm, observation);
                if let Some(detail) = external_receipt_failure(observation, path, &result) {
                    failures.push(detail);
                }
            }
            (
                RawFileObservationPhase::AuxInputBaseline,
                crate::RawFileRole::OwnedAux { expected: role_target },
            ) => {
                if role_target != &expected {
                    failures.push(format!(
                        "{} observation for {:?} was stamped for auxiliary {}, but the \
                         captured input baseline is {}",
                        observation.utility.as_str(),
                        observation.request,
                        Path::new(&crate::observation_path(role_target)).display(),
                        Path::new(&baseline.path).display()
                    ));
                    continue;
                }
                // Historical bytes certify the result, but the original request
                // must still name this owned aux, never an unrelated file.
                if current_request_target(&observation.request).as_ref() != Some(role_target) {
                    failures.push(format!(
                        "{} observation for {:?}: request now resolves elsewhere or is missing; \
                         the owned-aux exemption cannot be transferred to a new external file",
                        observation.utility.as_str(), observation.request
                    ));
                    continue;
                }
                if let Some(detail) = check_baseline_receipt(vm, observation, baseline) {
                    failures.push(detail);
                }
            }
            (RawFileObservationPhase::AuxOwnedOutput, _) => {
                failures.push(format!(
                    "post-\\openout {} observation for {:?} cannot be revalidated from the \
                     durable output prefix",
                    observation.utility.as_str(),
                    observation.request
                ));
            }
            (
                RawFileObservationPhase::SecondOutputInputBaseline
                | RawFileObservationPhase::SecondOutputOwnedOutput,
                _,
            )
            | (
                _,
                crate::RawFileRole::OwnedOut { .. },
            ) => {
                failures.push(format!(
                    "{} observation for {:?} names a second owned output, which this \
                     profile does not accept",
                    observation.utility.as_str(),
                    observation.request
                ));
            }
            (phase, role) => {
                failures.push(format!(
                    "{} observation for {:?} has role {role:?} inconsistent with event-time \
                     phase {phase:?}",
                    observation.utility.as_str(),
                    observation.request
                ));
            }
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

/// Structural association of the capsule input baseline with the owned output
/// auxiliary, file history and restored State.  No disk input comparison is
/// made: the current file is the output prefix validated separately.
pub(super) fn validate_aux_baseline(
    baseline: &AuxInputBaseline,
    aux: &AuxStreamIdentity,
    history: &[FileIdentity],
    files: &[crate::FileData],
) -> Result<(), CheckpointError> {
    if baseline.file_index == 0
        || baseline.file_index >= history.len()
        || baseline.file_index >= files.len()
    {
        return Err(CheckpointError::InvalidCapsule(
            "main auxiliary input baseline does not name a non-main file record".to_string(),
        ));
    }
    if baseline.path != aux.path {
        return Err(CheckpointError::AuxMismatch {
            detail: format!(
                "input baseline {} differs from captured auxiliary output {}",
                baseline.path, aux.path
            ),
        });
    }
    if baseline.open_stream != aux.id {
        return Err(CheckpointError::AuxMismatch {
            detail: format!(
                "input baseline opened stream {} differs from captured \\@mainaux stream {}",
                baseline.open_stream, aux.id
            ),
        });
    }
    if baseline.read_seq >= baseline.open_seq {
        return Err(CheckpointError::InvalidCapsule(
            "main auxiliary input baseline is not ordered before its output open".to_string(),
        ));
    }
    if baseline.len != baseline.bytes.len() as u64
        || crate::checkpoint::sha256(&baseline.bytes) != baseline.sha256
        || lines_sha256(&split_lines(&baseline.bytes, true, &identity_xord()))
            != baseline.lines_sha256
    {
        return Err(CheckpointError::InvalidCapsule(
            "captured main auxiliary input bytes/translation do not match their bound \
             identity"
                .to_string(),
        ));
    }
    if baseline.bytes.len() > crate::MAX_LOADED_AUX_INPUT_BYTES {
        return Err(CheckpointError::InvalidCapsule(
            "captured main auxiliary input exceeds the bounded V8 baseline storage"
                .to_string(),
        ));
    }
    let identity = &history[baseline.file_index];
    if identity.index != baseline.file_index
        || identity.main
        || identity.path != baseline.path
        || identity.len != baseline.len
        || identity.sha256 != baseline.sha256
        || identity.lines_sha256 != baseline.lines_sha256
    {
        return Err(CheckpointError::InvalidCapsule(
            "file history record does not match the captured main auxiliary input baseline"
                .to_string(),
        ));
    }
    let file = &files[baseline.file_index];
    if lines_sha256(&file.lines) != baseline.lines_sha256 || file.next != identity.next {
        return Err(CheckpointError::InvalidCapsule(
            "restored FileData record does not match the captured main auxiliary input \
             baseline"
                .to_string(),
        ));
    }
    if canonical(Path::new(&file.display)).ok() != canonical(Path::new(&baseline.path)).ok() {
        return Err(CheckpointError::InvalidCapsule(
            "restored auxiliary FileData path does not match the input baseline".to_string(),
        ));
    }
    Ok(())
}

/// Capture one V8 capsule at the live boundary.  All validation happens before
/// `State` is consumed; a refused call leaves the VM usable.
pub(crate) fn capture_loaded_aux(
    vm: &mut Vm,
    source_path: &Path,
) -> Result<(LoadedAuxCapsule, LoadedBoundaryReport), CheckpointError> {
    let (format, boundary) = loaded::validate_loaded_capture(vm)?;
    if !vm.tracks_loaded_checkpoints() {
        return Err(CheckpointError::TrackingDisabled);
    }
    let (source, raw) = source_snapshot(source_path, &vm.state.files, &vm.host)?;
    let prefix = capture_prefix(vm, &raw)?;
    let (out_dir, job_name) = loaded_output_context(vm)?;
    let aux_input = capture_main_aux_baseline(vm, &out_dir, &job_name)?;
    validate_capture_receipts(vm, &aux_input)?;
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
    ) = capture_loaded_runtime_with_aux(vm, source_path, Some(&aux_input))?;
    if aux.path != aux_input.path || aux.id != aux_input.open_stream {
        return Err(CheckpointError::InvalidCapsule(
            "captured auxiliary output does not match the bound input baseline".to_string(),
        ));
    }
    if file_history.get(aux_input.file_index).map(|file| file.path.as_str())
        != Some(aux_input.path.as_str())
    {
        return Err(CheckpointError::InvalidCapsule(
            "captured aux history record does not match the input baseline".to_string(),
        ));
    }
    if file_history.first().map(|file| file.next) != Some(prefix.next_line as usize)
        || vm.state.files.len() != file_history.len()
    {
        return Err(CheckpointError::InvalidCapsule(
            "captured main history does not agree with the raw-prefix cursor".to_string(),
        ));
    }
    validate_aux_baseline(&aux_input, &aux, &file_history, &vm.state.files)?;
    if vm.raw_file_observation_phases.len() != vm.raw_file_observations.len() {
        return Err(CheckpointError::InvalidCapsule(
            "raw-file observation phases are not associated with every receipt".to_string(),
        ));
    }
    let raw_files = vm.raw_file_observations.clone();
    let raw_phases = vm.raw_file_observation_phases.clone();
    let interaction = vm.state.interaction;
    let etex = vm.state.etex;
    let live = std::mem::replace(&mut vm.state, State::new(interaction, etex));
    let state = FormatState::capture(live);
    let capsule = LoadedAuxCapsule {
        magic: LOADED_AUX_CAPSULE_MAGIC,
        version: LOADED_AUX_CAPSULE_VERSION,
        engine: LOADED_AUX_ENGINE_IDENTITY.to_string(),
        profile: LOADED_AUX_PROFILE_NAME.to_string(),
        profile_version: LOADED_AUX_PROFILE_VERSION,
        output_dir: display_path(&out_dir),
        job_name,
        boundary: boundary.clone(),
        source,
        prefix,
        file_history,
        aux_input,
        raw_files,
        raw_phases,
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

/// Resume the V8 capsule in a fresh tracked VM whose format was already loaded
/// by the ordinary full-decode route.  Control/fallback entry.
pub(crate) fn resume_loaded_aux_and_finish(
    vm: &mut Vm,
    capsule: LoadedAuxCapsule,
    source_path: &Path,
) -> Result<ResumeOutcome, CheckpointError> {
    resume_loaded_aux_body(vm, capsule, source_path, None)
}

/// Private V8 fresh-resume entry.  Format preparation/handler rebuild is local
/// until both append handles and every pre-publication check succeed, so a
/// failed acquisition leaves the same VM fresh and retryable.
pub(crate) fn resume_loaded_aux_from_fresh_format(
    vm: &mut Vm,
    capsule: LoadedAuxCapsule,
    source_path: &Path,
) -> Result<ResumeOutcome, CheckpointError> {
    check_loaded_aux_header(&capsule)?;
    if !vm.tracks_loaded_checkpoints() {
        return Err(CheckpointError::TrackingDisabled);
    }
    if vm.loaded_format_loaded || vm.loaded_format.is_some() {
        return Err(CheckpointError::FormatMismatch {
            detail: "fresh-format resume requires a VM that has not loaded a format".to_string(),
        });
    }
    check_fresh_prepared_resume_vm(vm)?;
    let etex = capsule.state.etex;
    let prepared = vm
        .prepare_format_resume_identity(&capsule.format, etex)
        .map_err(|detail| CheckpointError::FormatMismatch { detail })?;
    resume_loaded_aux_body(vm, capsule, source_path, Some(prepared))
}

fn resume_loaded_aux_body(
    vm: &mut Vm,
    capsule: LoadedAuxCapsule,
    source_path: &Path,
    prepared: Option<crate::dump::ResumeFormatPreparation>,
) -> Result<ResumeOutcome, CheckpointError> {
    check_loaded_aux_header(&capsule)?;
    let LoadedAuxCapsule {
        output_dir: captured_output_dir,
        job_name,
        boundary,
        source,
        prefix,
        file_history,
        aux_input,
        raw_files,
        raw_phases,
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
    validate_aux_baseline(&aux_input, &aux, &file_history, &state.files)?;
    let current_lines =
        validate_edit_source(&source, &prefix, &file_history, &state, source_path)?;
    validate_non_main_history(
        &source,
        &file_history,
        source_path,
        &vm.host,
        Some(&aux_input),
    )?;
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
    // The current disk auxiliary is the captured NEW output prefix, not the
    // old input baseline.  Validate it exactly as owned output; the input
    // bytes are validated from the capsule above.
    let aux_path = validate_aux(&aux, &out_dir, &job_name)?;
    validate_resume_receipts(vm, &raw_files, &raw_phases, &aux_input)?;

    let mut restored = restore_loaded_state(state, &boundary, &format, &aux)?;
    validate_restored_edit_history(
        &restored,
        &file_history,
        &prefix,
        &current_lines,
        source_path,
    )?;
    {
        let file = &restored.files[aux_input.file_index];
        if canonical(Path::new(&file.display)).ok()
            != canonical(Path::new(&aux_input.path)).ok()
            || lines_sha256(&file.lines) != aux_input.lines_sha256
        {
            return Err(CheckpointError::InvalidCapsule(
                "restored auxiliary FileData record does not match the input baseline"
                    .to_string(),
            ));
        }
    }

    // Only unread translated main lines are replaced; the buffered current
    // line, page, macros, registers and every non-main record are retained.
    let next = prefix.next_line as usize;
    restored.files[0].lines.truncate(next);
    restored.files[0].lines.extend_from_slice(&current_lines[next..]);

    // Acquire both append handles locally before publishing VM/Host state, the
    // thread-local lookup guard, or the log file.  A recoverable acquisition
    // failure leaves the caller/thread and this VM exactly as fresh as they
    // were on entry; a retry can succeed.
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
        // Rollback restores the captured NEW output prefix (possibly empty),
        // never the pass-1 input bytes, and removes only attempt-created
        // outputs.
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
