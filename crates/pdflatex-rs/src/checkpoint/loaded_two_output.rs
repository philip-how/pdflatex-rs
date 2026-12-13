//! Private two-output pre-first-shipout loaded-format checkpoint profile.
//!
//! This distinct, framed crate-private family accepts one unchanged
//! loaded-format LaTeX source with two owned output streams (the main
//! auxiliary and the conventional secondary outline file), a stable positive
//! outer-vertical boundary before the first shipout, and the actual PDF
//! runtime measured there, including named destinations and outline metadata.
//!
//! It is not a relaxation of V6/V8/V10: those families keep their exact
//! strict one-aux/PDF-shell shapes.  No `.lfmt` schema, format file, public
//! API, suffix-edit, post-shipout, image/import, font-runtime or filesystem
//! transaction contract is changed.

use super::loaded::{
    check_fresh_prepared_two_output_resume_vm, check_fresh_two_output_vm,
    check_loaded_environment, check_loaded_runtime_common, check_loaded_state,
    current_request_target, external_receipt_failure, loaded_aux_register, loaded_boundary_report,
    loaded_output_context, open_loaded_aux_append, open_loaded_log_append,
    open_loaded_second_append, raw_file_role_failure, reproduce_raw_observation,
    validate_loaded_format_identity_any, validate_restored_file_history, FileIdentity,
    LoadedBoundaryReport,
};
use super::loaded_pdf::ImageConfigSnapshot;
use super::*;
use crate::ids::{TokenCapture, TokenList, TokenRef, TokenResolver, TokenTable};
use crate::nodes::{Node, PdfWhatsit, Whatsit};
use crate::pdf::meta::OutlineEntry;
use crate::pdf::object::{ObjectStore, PdfObjectRuntimeTable};
use crate::pdf::{PdfDocument, PdfDocumentSnapshot, PdfObjId, PdfObjectKind};
use crate::token::TokenKind;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::io::{BufWriter, Seek, Write};
use std::path::{Path, PathBuf};

pub(crate) const LOADED_TWO_OUTPUT_CAPSULE_MAGIC: [u8; 8] = *b"LRSCKPTB";
pub(crate) const LOADED_TWO_OUTPUT_CAPSULE_VERSION: u32 = 11;
pub(crate) const LOADED_TWO_OUTPUT_PROFILE_NAME: &str =
    "loaded-format-stable-vmode-latex-article-two-output-outline";
pub(crate) const LOADED_TWO_OUTPUT_PROFILE_VERSION: u32 = 1;
pub(crate) const LOADED_TWO_OUTPUT_ENGINE_IDENTITY: &str = concat!(
    "lrs-vm/",
    env!("CARGO_PKG_VERSION"),
    "/schema-33/checkpoint-v11-loaded-format-two-output-outline-r1"
);

const LOADED_TWO_OUTPUT_FRAME_MAGIC: &[u8; 8] = b"LRSCKFRB";
const LOADED_TWO_OUTPUT_FRAME_HEADER_LEN: usize = 8 + 8 + 32;
const MAX_OUTPUT_INPUT_BYTES: usize = crate::MAX_LOADED_AUX_INPUT_BYTES;
const MAX_WHATSIT_DEPTH: usize = 64;
const MAX_WHATSIT_NODES: usize = 1_000_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum OwnedOutputKind {
    MainAux,
    Secondary,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct OutputInputRead {
    pub file_index: usize,
    /// Runtime read sequence from the ordinary `start_input` seam.
    pub read_seq: u64,
    /// Digest of the translated `FileData.lines` the read produced.
    pub lines_sha256: [u8; 32],
}

/// The exact pre-existing bytes this run read from an output path before the
/// later `\openout` truncated it.  It is recorded at the ordinary input seam,
/// never re-read from the current (now output) disk file.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct OutputInputBaseline {
    pub path: String,
    pub bytes: Vec<u8>,
    pub len: u64,
    pub sha256: [u8; 32],
    pub modified: Option<i64>,
    pub reads: Vec<OutputInputRead>,
    pub open_seq: u64,
    pub open_stream: u8,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct OwnedOutput {
    pub kind: OwnedOutputKind,
    pub id: u8,
    /// Exact spelling passed to the successful `\openout`.
    pub name: String,
    /// Canonical identity of that spelling.
    pub path: String,
    pub created_new: bool,
    /// Durable prefix after flushing the live stream.
    pub len: u64,
    pub sha256: [u8; 32],
    pub prefix: Vec<u8>,
    /// Flushed stream position; must equal `len`.
    pub position: u64,
    /// Exact named write-register binding for this output stream.
    pub register_name: String,
    pub register_value: i32,
    pub input: Option<OutputInputBaseline>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct OutlineEntrySnapshot {
    pub object: PdfObjId,
    pub action: PdfObjId,
    pub title: PdfObjId,
    pub count: i32,
    pub parent: Option<PdfObjId>,
    pub prev: Option<PdfObjId>,
    pub next: Option<PdfObjId>,
    pub first: Option<PdfObjId>,
    pub last: Option<PdfObjId>,
    pub attr: Option<TokenRef>,
}

/// Complete accepted PDF runtime beside `FormatState`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct LoadedTwoOutputPdf {
    pub doc: PdfDocumentSnapshot,
    pub objects: PdfObjectRuntimeTable,
    pub catalog: Option<TokenRef>,
    pub openaction: Option<PdfObjId>,
    pub last_link: i32,
    pub image_config: Option<ImageConfigSnapshot>,
    pub outlines: Vec<OutlineEntrySnapshot>,
    pub first_outline: Option<PdfObjId>,
    pub last_outline: Option<PdfObjId>,
    pub parent_outline: Option<PdfObjId>,
    pub digest: [u8; 32],
}

pub(crate) struct LoadedTwoOutputCapsule {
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
    pub raw_files: Vec<crate::RawFileObservation>,
    pub raw_phases: Vec<crate::RawFileObservationPhase>,
    pub dependencies: Vec<Dependency>,
    pub format: LoadedFormatIdentity,
    pub host: HostIdentity,
    pub log: LogIdentity,
    /// Fixed order: main auxiliary, then secondary output.
    pub outputs: Vec<OwnedOutput>,
    pub pdf: LoadedTwoOutputPdf,
    pub pdf_tokens: TokenTable,
    pub state: FormatState,
}

/// Wire split: the large `FormatState` is its own bincode payload instead of
/// being nested inside every outer capsule deserializer frame.  This is a
/// framing detail of the new family only; the State DTO itself is unchanged.
#[derive(Serialize, Deserialize)]
struct LoadedTwoOutputCapsuleWire {
    magic: [u8; 8],
    version: u32,
    engine: String,
    profile: String,
    profile_version: u32,
    output_dir: String,
    job_name: String,
    boundary: LoadedBoundaryReport,
    source: SourceIdentity,
    file_history: Vec<FileIdentity>,
    raw_files: Vec<crate::RawFileObservation>,
    raw_phases: Vec<crate::RawFileObservationPhase>,
    dependencies: Vec<Dependency>,
    format: LoadedFormatIdentity,
    host: HostIdentity,
    log: LogIdentity,
    outputs: Vec<OwnedOutput>,
    pdf: LoadedTwoOutputPdf,
    pdf_tokens: TokenTable,
    state: Vec<u8>,
}

fn two_output_pdf_digest(
    shell: &LoadedTwoOutputPdf,
    tokens: &TokenTable,
) -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update(b"lrs-vm/v11/two-output-pdf\0");
    hasher.update(bincode::serialize(&shell.doc).expect("PDF document snapshot serializes"));
    hasher.update(bincode::serialize(&shell.objects).expect("PDF object runtime serializes"));
    hasher.update(bincode::serialize(tokens).expect("PDF token table serializes"));
    hasher.update(
        shell
            .catalog
            .map(|reference| reference.index() as u64)
            .unwrap_or(u64::MAX)
            .to_le_bytes(),
    );
    hasher.update(shell.openaction.map(|id| id.0).unwrap_or(u32::MAX).to_le_bytes());
    hasher.update(shell.last_link.to_le_bytes());
    match &shell.image_config {
        None => hasher.update([0]),
        Some(config) => {
            hasher.update([1]);
            hasher.update(bincode::serialize(config).expect("image config serializes"));
        }
    }
    hasher.update(bincode::serialize(&shell.outlines).expect("outlines serialize"));
    for id in [shell.first_outline, shell.last_outline, shell.parent_outline] {
        hasher.update(id.map(|id| id.0).unwrap_or(u32::MAX).to_le_bytes());
    }
    hasher.finalize().into()
}

#[cfg(test)]
pub(crate) fn refresh_two_output_pdf_digest(capsule: &mut LoadedTwoOutputCapsule) {
    capsule.pdf.digest = two_output_pdf_digest(&capsule.pdf, &capsule.pdf_tokens);
}

fn output_kind_name(kind: OwnedOutputKind) -> &'static str {
    match kind {
        OwnedOutputKind::MainAux => "main auxiliary",
        OwnedOutputKind::Secondary => "secondary output",
    }
}

fn role_matches(role: &crate::RawFileRole, kind: OwnedOutputKind, expected: &[u8]) -> bool {
    match (kind, role) {
        (OwnedOutputKind::MainAux, crate::RawFileRole::OwnedAux { expected: target }) => {
            target == expected
        }
        (OwnedOutputKind::Secondary, crate::RawFileRole::OwnedOut { expected: target }) => {
            target == expected
        }
        _ => false,
    }
}

fn expected_phase(kind: OwnedOutputKind, input: bool) -> crate::RawFileObservationPhase {
    match (kind, input) {
        (OwnedOutputKind::MainAux, true) => crate::RawFileObservationPhase::AuxInputBaseline,
        (OwnedOutputKind::MainAux, false) => crate::RawFileObservationPhase::AuxOwnedOutput,
        (OwnedOutputKind::Secondary, true) => {
            crate::RawFileObservationPhase::SecondOutputInputBaseline
        }
        (OwnedOutputKind::Secondary, false) => {
            crate::RawFileObservationPhase::SecondOutputOwnedOutput
        }
    }
}

fn capture_refusal(category: fn(String) -> BoundaryViolation, detail: impl Into<String>) -> CheckpointError {
    CheckpointError::UnsupportedBoundary(vec![category(detail.into())])
}

/// Exact host output event for one stream/path pair.  Exactly one successful
/// open must match; ambiguous reopening is refused.
fn matching_open(
    vm: &Vm,
    stream: u8,
    path_bytes: &[u8],
) -> Result<crate::LoadedOutputOpen, CheckpointError> {
    let mut matches = vm
        .loaded_output_opens
        .iter()
        .filter(|open| open.stream == stream && open.canonical == path_bytes);
    let first = matches.next().cloned().ok_or_else(|| {
        capture_refusal(
            BoundaryViolation::Output,
            "no tracked \\openout event matches the captured output stream and path",
        )
    })?;
    if matches.next().is_some() {
        return Err(capture_refusal(
            BoundaryViolation::Output,
            "multiple tracked \\openout events match one captured output stream",
        ));
    }
    Ok(first)
}

fn capture_one_output(
    vm: &mut Vm,
    id: u8,
    path: PathBuf,
    name: String,
    kind: OwnedOutputKind,
    open: &crate::LoadedOutputOpen,
) -> Result<OwnedOutput, CheckpointError> {
    let created_new = vm
        .host
        .open_out_created_new
        .get(&id)
        .copied()
        .unwrap_or(false);
    let display = display_path(&path);
    let mut file_indices = Vec::new();
    let mut read_indices = Vec::new();
    for (index, file) in vm.state.files.iter().enumerate() {
        if index != 0
            && canonical(Path::new(&file.display))
                .ok()
                .is_some_and(|candidate| candidate == path)
        {
            file_indices.push(index);
        }
    }
    for (position, read) in vm.loaded_input_reads.iter().enumerate() {
        if read.canonical == path {
            read_indices.push(position);
        }
    }
    let input = if created_new {
        if !file_indices.is_empty() || !read_indices.is_empty() {
            return Err(capture_refusal(
                BoundaryViolation::Input,
                format!(
                    "created-new {} {} has surviving input records or reads",
                    output_kind_name(kind),
                    path.display()
                ),
            ));
        }
        None
    } else {
        if file_indices.is_empty() {
            return Err(capture_refusal(
                BoundaryViolation::Input,
                format!(
                    "pre-existing {} {} has no FileData input record",
                    output_kind_name(kind),
                    path.display()
                ),
            ));
        }
        if read_indices.is_empty() {
            return Err(capture_refusal(
                BoundaryViolation::Input,
                format!(
                    "pre-existing {} {} has no read-time input baseline",
                    output_kind_name(kind),
                    path.display()
                ),
            ));
        }
        if file_indices.len() != read_indices.len() {
            return Err(capture_refusal(
                BoundaryViolation::Input,
                format!(
                    "{} {} has {} FileData records but {} tracked reads",
                    output_kind_name(kind),
                    path.display(),
                    file_indices.len(),
                    read_indices.len()
                ),
            ));
        }
        let first_read = &vm.loaded_input_reads[read_indices[0]];
        let bytes = first_read.bytes.clone();
        if bytes.len() > MAX_OUTPUT_INPUT_BYTES {
            return Err(capture_refusal(
                BoundaryViolation::Input,
                format!(
                    "{} input exceeds the bounded two-output storage",
                    output_kind_name(kind)
                ),
            ));
        }
        if first_read.len != bytes.len() as u64
            || crate::checkpoint::sha256(&bytes) != first_read.sha256
        {
            return Err(capture_refusal(
                BoundaryViolation::Input,
                "retained output input bytes do not match their recorded read identity",
            ));
        }
        let translated = crate::host::split_lines(
            &bytes,
            true,
            &super::loaded_edit::identity_xord(),
        );
        let mut reads = Vec::with_capacity(file_indices.len());
        for file_index in &file_indices {
            let file = &vm.state.files[*file_index];
            let position = read_indices
                .iter()
                .copied()
                .find(|position| vm.loaded_input_reads[*position].file_index == *file_index)
                .ok_or_else(|| {
                    capture_refusal(
                        BoundaryViolation::Input,
                        format!(
                            "{} FileData record {file_index} has no matching read",
                            output_kind_name(kind)
                        ),
                    )
                })?;
            let read = &vm.loaded_input_reads[position];
            if read.display != file.display
                || read.len != bytes.len() as u64
                || read.sha256 != first_read.sha256
                || read.modified != first_read.modified
                || translated != file.lines
                || read.seq >= open.seq
            {
                return Err(capture_refusal(
                    BoundaryViolation::Input,
                    format!(
                        "{} FileData record {file_index} is not bound to one matching read \
                         before its output open",
                        output_kind_name(kind)
                    ),
                ));
            }
            reads.push(OutputInputRead {
                file_index: *file_index,
                read_seq: read.seq,
                lines_sha256: super::loaded::lines_sha256(&file.lines),
            });
        }
        reads.sort_by_key(|read| read.file_index);
        Some(OutputInputBaseline {
            path: display.clone(),
            bytes,
            len: first_read.len,
            sha256: first_read.sha256,
            modified: first_read.modified,
            reads,
            open_seq: open.seq,
            open_stream: id,
        })
    };
    let writer = vm
        .host
        .open_out
        .get_mut(&id)
        .expect("open stream listed by capture");
    writer
        .flush()
        .map_err(|error| CheckpointError::io(&path, error))?;
    let position = writer
        .stream_position()
        .map_err(|error| CheckpointError::io(&path, error))?;
    let prefix = std::fs::read(&path).map_err(|error| CheckpointError::io(&path, error))?;
    if position != prefix.len() as u64 {
        return Err(capture_refusal(
            BoundaryViolation::Host,
            format!(
                "{} position {position} differs from durable length {} (buffered tail)",
                output_kind_name(kind),
                prefix.len()
            ),
        ));
    }
    let (register_name, register_value) = match kind {
        OwnedOutputKind::MainAux => {
            let value = loaded_aux_register(&vm.state).ok_or_else(|| {
                capture_refusal(
                    BoundaryViolation::Identity,
                    "LaTeX \\@mainaux write register is not bound",
                )
            })?;
            ("@mainaux".to_string(), value)
        }
        OwnedOutputKind::Secondary => {
            let name = b"@outlinefile";
            let value = vm.state.eqtb.named_numeric_register_value(name).ok_or_else(|| {
                capture_refusal(
                    BoundaryViolation::Identity,
                    "secondary output write register @outlinefile is not bound",
                )
            })?;
            ("@outlinefile".to_string(), value)
        }
    };
    if register_value != id as i32 {
        return Err(capture_refusal(
            BoundaryViolation::Host,
            format!(
                "open stream {id} is not the {register_name} write-register value {register_value}"
            ),
        ));
    }
    Ok(OwnedOutput {
        kind,
        id,
        name,
        path: display,
        created_new,
        len: prefix.len() as u64,
        sha256: sha256(&prefix),
        prefix,
        position,
        register_name,
        register_value,
        input,
    })
}

/// Capture both owned streams in deterministic order after flushing them.
fn capture_outputs(vm: &mut Vm) -> Result<Vec<OwnedOutput>, CheckpointError> {
    if !vm.tracks_second_output() {
        return Err(CheckpointError::TrackingDisabled);
    }
    if vm.loaded_input_read_overflow {
        return Err(capture_refusal(
            BoundaryViolation::Input,
            "tracked input/open event storage overflowed; exact ownership cannot be certified",
        ));
    }
    let (out_dir, job_name) = loaded_output_context(vm)?;
    let mut ids: Vec<u8> = vm.host.open_out.keys().copied().collect();
    ids.sort_unstable();
    if ids.len() != 2 {
        return Err(capture_refusal(
            BoundaryViolation::Host,
            format!("{} output streams are open, expected exactly two", ids.len()),
        ));
    }
    if vm.host.created_out_files.len() != 2 {
        return Err(capture_refusal(
            BoundaryViolation::Output,
            format!(
                "{} output files were opened, expected exactly two",
                vm.host.created_out_files.len()
            ),
        ));
    }
    let expected_aux = out_dir.join(format!("{job_name}.aux"));
    let expected_out = out_dir.join(format!("{job_name}.out"));
    let mut by_kind: [Option<(u8, String, PathBuf, crate::LoadedOutputOpen)>; 2] =
        [None, None];
    for id in ids {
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
                format!("output path {name:?} is not resolvable"),
            )
        })?;
        let kind = if path == expected_aux {
            OwnedOutputKind::MainAux
        } else if path == expected_out {
            OwnedOutputKind::Secondary
        } else {
            return Err(capture_refusal(
                BoundaryViolation::Host,
                format!(
                    "open output {} is neither {}.aux nor {}.out",
                    path.display(),
                    job_name,
                    job_name
                ),
            ));
        };
        let path_bytes = crate::observation_path_bytes(&path);
        let open = matching_open(vm, id, &path_bytes)?;
        let slot = &mut by_kind[match kind {
            OwnedOutputKind::MainAux => 0,
            OwnedOutputKind::Secondary => 1,
        }];
        if slot.is_some() {
            return Err(capture_refusal(
                BoundaryViolation::Host,
                "the same owned output kind is opened on more than one stream",
            ));
        }
        *slot = Some((id, name, path, open));
    }
    let (aux_id, aux_name, aux_path, aux_open) = by_kind[0].take().ok_or_else(|| {
        capture_refusal(BoundaryViolation::Host, "main auxiliary stream is not open")
    })?;
    let (out_id, out_name, out_path, out_open) = by_kind[1].take().ok_or_else(|| {
        capture_refusal(BoundaryViolation::Host, "secondary output stream is not open")
    })?;
    if aux_id == out_id {
        return Err(capture_refusal(
            BoundaryViolation::Host,
            "both owned outputs claim the same stream id",
        ));
    }
    for created in &vm.host.created_out_files {
        let canonical_created = canonical(Path::new(created)).map_err(|_| {
            capture_refusal(
                BoundaryViolation::Output,
                format!("opened output {created:?} is not resolvable"),
            )
        })?;
        if canonical_created != aux_path && canonical_created != out_path {
            return Err(capture_refusal(
                BoundaryViolation::Output,
                format!(
                    "opened output {} is not one of the two owned outputs",
                    canonical_created.display()
                ),
            ));
        }
    }
    let aux = capture_one_output(
        vm,
        aux_id,
        aux_path,
        aux_name,
        OwnedOutputKind::MainAux,
        &aux_open,
    )?;
    let secondary = capture_one_output(
        vm,
        out_id,
        out_path,
        out_name,
        OwnedOutputKind::Secondary,
        &out_open,
    )?;
    Ok(vec![aux, secondary])
}

fn baseline_receipt_result(
    vm: &Vm,
    observation: &crate::RawFileObservation,
    baseline: &OutputInputBaseline,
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
    observation: &crate::RawFileObservation,
    baseline: &OutputInputBaseline,
) -> Option<String> {
    let expected = crate::observation_path_bytes(Path::new(&baseline.path));
    match &observation.target {
        crate::RawFileTarget::Missing => {
            return Some(format!(
                "{} observation for {:?} was Missing before the bound output input baseline existed",
                observation.utility.as_str(),
                observation.request
            ))
        }
        crate::RawFileTarget::Present(target) if target != &expected => {
            return Some(format!(
                "{} observation for {:?} named a present target other than the bound output input",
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
            "pre-\\openout {} observation for {:?} does not match the exact output input \
             bytes/metadata actually read; it cannot be exempted by the later output path",
            observation.utility.as_str(),
            observation.request
        ));
    }
    None
}

/// Capture-time strict validation of every receipt against its event-time
/// role.  Created-new outputs may only carry an original Missing observation;
/// pre-existing outputs use their retained read baseline.
fn validate_capture_receipts(
    vm: &Vm,
    outputs: &[OwnedOutput],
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
        let owned = outputs.iter().find_map(|output| {
            let expected = crate::observation_path_bytes(Path::new(&output.path));
            role_matches(&observation.role, output.kind, &expected).then_some((output, expected))
        });
        match (phase, &observation.role) {
            (crate::RawFileObservationPhase::NotAux, crate::RawFileRole::External) => {
                let (path, result) = reproduce_raw_observation(vm, observation);
                if let Some(detail) = external_receipt_failure(observation, path, &result) {
                    failures.push(detail);
                }
            }
            (
                crate::RawFileObservationPhase::AuxInputBaseline
                | crate::RawFileObservationPhase::SecondOutputInputBaseline,
                _,
            ) => {
                let Some((output, expected)) = owned else {
                    failures.push(format!(
                        "{} observation for {:?} has an input-baseline phase but does not \
                         name either owned output",
                        observation.utility.as_str(),
                        observation.request
                    ));
                    continue;
                };
                if phase != &expected_phase(output.kind, true) {
                    failures.push(format!(
                        "{} observation for {:?} has phase {phase:?} inconsistent with {}",
                        observation.utility.as_str(),
                        observation.request,
                        output_kind_name(output.kind)
                    ));
                    continue;
                }
                if current_request_target(&observation.request).as_ref() != Some(&expected) {
                    failures.push(format!(
                        "{} observation for {:?} originally named {}, but the request now \
                         resolves elsewhere or is missing",
                        observation.utility.as_str(),
                        observation.request,
                        Path::new(&crate::observation_path(&expected)).display()
                    ));
                    continue;
                }
                match &output.input {
                    Some(baseline) => {
                        if let Some(detail) = check_baseline_receipt(vm, observation, baseline) {
                            failures.push(detail);
                        }
                    }
                    None => {
                        if !output.created_new {
                            failures.push(format!(
                                "{} observation for {:?} has no bound input baseline",
                                observation.utility.as_str(),
                                observation.request
                            ));
                        } else if observation.target != crate::RawFileTarget::Missing
                            || observation.result_len != 0
                            || observation.result_sha256 != sha256(&[])
                        {
                            failures.push(format!(
                                "{} observation for {:?} must have been Missing before the \
                                 created-new output",
                                observation.utility.as_str(),
                                observation.request
                            ));
                        }
                    }
                }
            }
            (
                crate::RawFileObservationPhase::AuxOwnedOutput
                | crate::RawFileObservationPhase::SecondOutputOwnedOutput,
                _,
            ) => {
                failures.push(format!(
                    "post-\\openout {} observation for {:?} names an owned output; the durable \
                     output prefix cannot certify its event-time bytes",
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
        Ok(())
    } else {
        Err(CheckpointError::UnsupportedBoundary(
            failures
                .into_iter()
                .map(BoundaryViolation::RawFile)
                .collect(),
        ))
    }
}

/// Resume-time receipt validation.  Input-baseline results are checked against
/// the capsule's already-executed bytes, not the current output file.
fn validate_resume_receipts(
    vm: &Vm,
    receipts: &[crate::RawFileObservation],
    phases: &[crate::RawFileObservationPhase],
    outputs: &[OwnedOutput],
) -> Result<(), CheckpointError> {
    if receipts.len() != phases.len() {
        return Err(CheckpointError::InvalidCapsule(
            "two-output capsule receipt/phase counts differ".to_string(),
        ));
    }
    let mut failures = Vec::new();
    for (observation, phase) in receipts.iter().zip(phases) {
        if let Some(detail) = raw_file_role_failure(observation) {
            failures.push(detail);
            continue;
        }
        let owned = outputs.iter().find_map(|output| {
            let expected = crate::observation_path_bytes(Path::new(&output.path));
            role_matches(&observation.role, output.kind, &expected).then_some((output, expected))
        });
        match (phase, &observation.role) {
            (crate::RawFileObservationPhase::NotAux, crate::RawFileRole::External) => {
                let (path, result) = reproduce_raw_observation(vm, observation);
                if let Some(detail) = external_receipt_failure(observation, path, &result) {
                    failures.push(detail);
                }
            }
            (
                crate::RawFileObservationPhase::AuxInputBaseline
                | crate::RawFileObservationPhase::SecondOutputInputBaseline,
                _,
            ) => {
                let Some((output, expected)) = owned else {
                    failures.push(format!(
                        "{} observation for {:?} has an input-baseline phase but does not \
                         name either owned output",
                        observation.utility.as_str(),
                        observation.request
                    ));
                    continue;
                };
                if phase != &expected_phase(output.kind, true) {
                    failures.push(format!(
                        "{} observation for {:?} has phase {phase:?} inconsistent with {}",
                        observation.utility.as_str(),
                        observation.request,
                        output_kind_name(output.kind)
                    ));
                    continue;
                }
                if current_request_target(&observation.request).as_ref() != Some(&expected) {
                    failures.push(format!(
                        "{} observation for {:?}: request now resolves elsewhere or is missing; \
                         the owned-output exemption cannot be transferred",
                        observation.utility.as_str(),
                        observation.request
                    ));
                    continue;
                }
                match &output.input {
                    Some(baseline) => {
                        if let Some(detail) = check_baseline_receipt(vm, observation, baseline) {
                            failures.push(detail);
                        }
                    }
                    None => {
                        if !output.created_new
                            || observation.target != crate::RawFileTarget::Missing
                            || observation.result_len != 0
                            || observation.result_sha256 != sha256(&[])
                        {
                            failures.push(format!(
                                "{} observation for {:?} is not valid for a created-new output",
                                observation.utility.as_str(),
                                observation.request
                            ));
                        }
                    }
                }
            }
            (
                crate::RawFileObservationPhase::AuxOwnedOutput
                | crate::RawFileObservationPhase::SecondOutputOwnedOutput,
                _,
            ) => {
                failures.push(format!(
                    "post-\\openout {} observation for {:?} cannot be revalidated from the \
                     durable output prefix",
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
        Ok(())
    } else {
        Err(CheckpointError::UnsupportedBoundary(
            failures
                .into_iter()
                .map(BoundaryViolation::RawFile)
                .collect(),
        ))
    }
}

fn output_by_kind<'a>(
    outputs: &'a [OwnedOutput],
    kind: OwnedOutputKind,
) -> Result<&'a OwnedOutput, CheckpointError> {
    let mut matches = outputs.iter().filter(|output| output.kind == kind);
    let first = matches.next().ok_or_else(|| {
        CheckpointError::InvalidCapsule(format!(
            "two-output capsule has no {}",
            output_kind_name(kind)
        ))
    })?;
    if matches.next().is_some() {
        return Err(CheckpointError::InvalidCapsule(format!(
            "two-output capsule has more than one {}",
            output_kind_name(kind)
        )));
    }
    Ok(first)
}

fn check_output_identity(
    output: &OwnedOutput,
    out_dir: &Path,
    expected_name: &str,
) -> Result<PathBuf, CheckpointError> {
    if output.id > 17 {
        return Err(CheckpointError::OutputMismatch {
            detail: format!("stream id {} is outside 0..=17", output.id),
        });
    }
    if output.position != output.len {
        return Err(CheckpointError::OutputMismatch {
            detail: format!(
                "{} captured position {} differs from prefix length {}",
                output_kind_name(output.kind),
                output.position,
                output.len
            ),
        });
    }
    let path = canonical(Path::new(&output.path)).map_err(|error| {
        CheckpointError::OutputMismatch {
            detail: format!(
                "{} path {} is not resolvable: {error}",
                output_kind_name(output.kind),
                output.path
            ),
        }
    })?;
    let opened = canonical(Path::new(&output.name)).map_err(|error| {
        CheckpointError::OutputMismatch {
            detail: format!(
                "{} opened spelling {:?} is not resolvable: {error}",
                output_kind_name(output.kind),
                output.name
            ),
        }
    })?;
    if opened != path {
        return Err(CheckpointError::OutputMismatch {
            detail: format!(
                "{} opened spelling {:?} resolves to {}, not the validated {}",
                output_kind_name(output.kind),
                output.name,
                opened.display(),
                path.display()
            ),
        });
    }
    if path.parent() != Some(out_dir)
        || path.file_name().and_then(|value| value.to_str()) != Some(expected_name)
    {
        return Err(CheckpointError::OutputMismatch {
            detail: format!(
                "{} {} is not {}/{}",
                output_kind_name(output.kind),
                path.display(),
                out_dir.display(),
                expected_name
            ),
        });
    }
    let metadata = std::fs::symlink_metadata(&path).map_err(|error| {
        CheckpointError::OutputMismatch {
            detail: format!(
                "{} {} is missing: {error}",
                output_kind_name(output.kind),
                path.display()
            ),
        }
    })?;
    if metadata.file_type().is_symlink() || !metadata.file_type().is_file() {
        return Err(CheckpointError::OutputMismatch {
            detail: format!(
                "{} {} is not a regular file",
                output_kind_name(output.kind),
                path.display()
            ),
        });
    }
    let bytes = std::fs::read(&path).map_err(|error| CheckpointError::io(&path, error))?;
    if bytes.len() as u64 != output.len
        || sha256(&bytes) != output.sha256
        || bytes != output.prefix
    {
        return Err(CheckpointError::OutputMismatch {
            detail: format!(
                "{} {} has {} B / {}, expected {} B / {}",
                output_kind_name(output.kind),
                path.display(),
                bytes.len(),
                hex(&sha256(&bytes)),
                output.len,
                hex(&output.sha256)
            ),
        });
    }
    Ok(path)
}

fn validate_output_baseline(
    output: &OwnedOutput,
    path: &Path,
    state: &State,
) -> Result<(), CheckpointError> {
    let path_bytes = crate::observation_path_bytes(path);
    let mut file_indices = Vec::new();
    for (index, file) in state.files.iter().enumerate() {
        if index != 0
            && canonical(Path::new(&file.display))
                .ok()
                .is_some_and(|candidate| candidate == path)
        {
            file_indices.push(index);
        }
    }
    match &output.input {
        None => {
            if !output.created_new {
                return Err(CheckpointError::InvalidCapsule(format!(
                    "pre-existing {} has no input baseline",
                    output_kind_name(output.kind)
                )));
            }
            if !file_indices.is_empty() {
                return Err(CheckpointError::InvalidCapsule(format!(
                    "created-new {} still has FileData input records",
                    output_kind_name(output.kind)
                )));
            }
        }
        Some(baseline) => {
            if output.created_new {
                return Err(CheckpointError::InvalidCapsule(format!(
                    "created-new {} carries an input baseline",
                    output_kind_name(output.kind)
                )));
            }
            if baseline.path != output.path
                || baseline.open_stream != output.id
                || baseline.reads.is_empty()
                || baseline.len != baseline.bytes.len() as u64
                || sha256(&baseline.bytes) != baseline.sha256
                || baseline.bytes.len() > MAX_OUTPUT_INPUT_BYTES
            {
                return Err(CheckpointError::InvalidCapsule(format!(
                    "{} input baseline identity is inconsistent",
                    output_kind_name(output.kind)
                )));
            }
            let expected = crate::observation_path_bytes(Path::new(&baseline.path));
            if expected != path_bytes {
                return Err(CheckpointError::InvalidCapsule(format!(
                    "{} input baseline path differs from the output path",
                    output_kind_name(output.kind)
                )));
            }
            let translated = crate::host::split_lines(
                &baseline.bytes,
                true,
                &super::loaded_edit::identity_xord(),
            );
            let mut recorded = BTreeSet::new();
            for read in &baseline.reads {
                if read.file_index == 0
                    || read.read_seq >= baseline.open_seq
                    || !recorded.insert(read.file_index)
                {
                    return Err(CheckpointError::InvalidCapsule(format!(
                        "{} input baseline has an invalid/duplicate FileData index",
                        output_kind_name(output.kind)
                    )));
                }
                let file = state.files.get(read.file_index).ok_or_else(|| {
                    CheckpointError::InvalidCapsule(format!(
                        "{} input baseline names FileData record {} outside the state",
                        output_kind_name(output.kind),
                        read.file_index
                    ))
                })?;
                if canonical(Path::new(&file.display)).ok().as_deref() != Some(path)
                    || super::loaded::lines_sha256(&file.lines) != read.lines_sha256
                    || super::loaded::lines_sha256(&translated) != read.lines_sha256
                {
                    return Err(CheckpointError::InvalidCapsule(format!(
                        "{} FileData record {} does not match the input baseline",
                        output_kind_name(output.kind),
                        read.file_index
                    )));
                }
            }
            if recorded != file_indices.into_iter().collect() {
                return Err(CheckpointError::InvalidCapsule(format!(
                    "{} input baseline does not cover exactly the FileData records",
                    output_kind_name(output.kind)
                )));
            }
        }
    }
    Ok(())
}

fn capture_history(
    vm: &Vm,
    source_canonical: &Path,
    outputs: &[OwnedOutput],
) -> Result<Vec<FileIdentity>, CheckpointError> {
    let mut history = Vec::with_capacity(vm.state.files.len());
    for (index, file) in vm.state.files.iter().enumerate() {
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
        if let Some(output) = outputs.iter().find(|output| {
            canonical(Path::new(&output.path)).ok().as_deref() == Some(path.as_path())
        }) {
            let Some(baseline) = &output.input else {
                return Err(CheckpointError::source(format!(
                    "file history record {index} names a created-new {} with no input baseline",
                    output_kind_name(output.kind)
                )));
            };
            let Some(read) = baseline.reads.iter().find(|read| read.file_index == index) else {
                return Err(CheckpointError::source(format!(
                    "file history record {index} is not bound to the {} input baseline",
                    output_kind_name(output.kind)
                )));
            };
            if display_path(&path) != baseline.path
                || super::loaded::lines_sha256(&file.lines) != read.lines_sha256
            {
                return Err(CheckpointError::source(format!(
                    "file history record {index} differs from the input baseline"
                )));
            }
            history.push(FileIdentity {
                index,
                path: baseline.path.clone(),
                len: baseline.len,
                sha256: baseline.sha256,
                main: false,
                lines_sha256: read.lines_sha256,
                next: file.next,
            });
            continue;
        }
        let bytes = std::fs::read(&path).map_err(|error| CheckpointError::io(&path, error))?;
        let disk_lines = vm.host.read_file_lines(&path);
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
            lines_sha256: super::loaded::lines_sha256(&file.lines),
            next: file.next,
        });
    }
    Ok(history)
}

fn validate_file_history(
    history: &[FileIdentity],
    source_path: &Path,
    host: &Host,
    outputs: &[OwnedOutput],
) -> Result<(), CheckpointError> {
    if history.is_empty() || !history[0].main {
        return Err(CheckpointError::InvalidCapsule(
            "file history does not start with the main source".to_string(),
        ));
    }
    let source_canonical = canonical(source_path)?;
    for (position, identity) in history.iter().enumerate() {
        if identity.index != position || identity.main != (position == 0) {
            return Err(CheckpointError::InvalidCapsule(format!(
                "file history record position {position} is inconsistent"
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
        let owned = outputs.iter().find(|output| {
            canonical(Path::new(&output.path)).ok().as_deref() == Some(path.as_path())
        });
        if let Some(output) = owned {
            let baseline = output.input.as_ref().ok_or_else(|| {
                CheckpointError::InvalidCapsule(format!(
                    "file history record {position} names a created-new output"
                ))
            })?;
            let read = baseline
                .reads
                .iter()
                .find(|read| read.file_index == position)
                .ok_or_else(|| {
                    CheckpointError::InvalidCapsule(format!(
                        "file history record {position} is not covered by its input baseline"
                    ))
                })?;
            if identity.len != baseline.len
                || identity.sha256 != baseline.sha256
                || identity.lines_sha256 != read.lines_sha256
            {
                return Err(CheckpointError::DependencyMismatch {
                    kind: DependencyKind::Source,
                    name: format!("file history {}", identity.index),
                });
            }
            // The current file is the new output prefix, not the old input.
            continue;
        }
        let bytes = std::fs::read(&path).map_err(|error| CheckpointError::io(&path, error))?;
        if bytes.len() as u64 != identity.len || sha256(&bytes) != identity.sha256 {
            return Err(CheckpointError::DependencyMismatch {
                kind: DependencyKind::Source,
                name: format!("file history {}", identity.index),
            });
        }
        if super::loaded::lines_sha256(&host.read_file_lines(&path)) != identity.lines_sha256 {
            return Err(CheckpointError::DependencyMismatch {
                kind: DependencyKind::Source,
                name: format!("file history {} translated lines", identity.index),
            });
        }
    }
    Ok(())
}

fn check_token_table(
    tokens: &TokenTable,
    catalog: Option<TokenRef>,
    outlines: &[OutlineEntrySnapshot],
    eqtb: &crate::eqtb::Eqtb,
) -> Vec<BoundaryViolation> {
    let mut failures = Vec::new();
    let mut referenced = BTreeSet::new();
    if let Some(reference) = catalog {
        referenced.insert(reference.index());
    }
    for entry in outlines {
        if let Some(reference) = entry.attr {
            if catalog == Some(reference) {
                failures.push(BoundaryViolation::Pdf(format!(
                    "outline entry {:?} attr reuses the catalog token list",
                    entry.object
                )));
            }
            referenced.insert(reference.index());
        }
    }
    for index in referenced.iter().copied() {
        if tokens.get(index).is_none() {
            failures.push(BoundaryViolation::Pdf(format!(
                "PDF token reference {index} is outside the capsule table"
            )));
        }
    }
    for index in 0..tokens.len() {
        if !referenced.contains(&index) {
            failures.push(BoundaryViolation::Pdf(format!(
                "PDF token list {index} has no catalog/outline attr owner"
            )));
        }
        let Some(list) = tokens.get(index) else {
            continue;
        };
        for token in list.as_slice() {
            if let TokenKind::Cs(cs) = token.kind() {
                if eqtb.name(cs).is_none() {
                    failures.push(BoundaryViolation::Pdf(format!(
                        "PDF token list {index} names control sequence {} outside the restored \
                         eqtb",
                        cs.0
                    )));
                }
            }
        }
    }
    if let Some(reference) = catalog {
        if tokens
            .get(reference.index())
            .is_none_or(|list| list.is_empty())
        {
            failures.push(BoundaryViolation::Pdf(
                "catalog token list is missing or empty".to_string(),
            ));
        }
    }
    failures
}

fn walk_list(
    state: &State,
    objects: &ObjectStore,
    head: Option<crate::NodeId>,
    depth: usize,
    visited: &mut usize,
    page_nodes: &mut std::collections::HashSet<crate::NodeId>,
    last_start_link: &mut Option<PdfObjId>,
    failures: &mut Vec<BoundaryViolation>,
) {
    if depth > MAX_WHATSIT_DEPTH {
        failures.push(BoundaryViolation::Page(
            "page-list PDF traversal exceeded its depth bound".to_string(),
        ));
        return;
    }
    let mut cursor = head;
    while let Some(id) = cursor {
        *visited += 1;
        if *visited > MAX_WHATSIT_NODES {
            failures.push(BoundaryViolation::Page(
                "page-list PDF traversal exceeded its node bound".to_string(),
            ));
            return;
        }
        let Some(node) = state.nodes.get(id) else {
            failures.push(BoundaryViolation::Page(format!(
                "page-list node {} is missing",
                id.0
            )));
            return;
        };
        page_nodes.insert(id);
        match node {
            Node::Whatsit(Whatsit::Pdf(whatsit)) => match whatsit {
                PdfWhatsit::StartLink {
                    object,
                    width,
                    height,
                    depth,
                    geometry,
                    ..
                }
                | PdfWhatsit::Annot {
                    object,
                    width,
                    height,
                    depth,
                    geometry,
                    ..
                } => {
                    if geometry.words != [*width, *height, *depth, 0] {
                        failures.push(BoundaryViolation::Pdf(format!(
                            "PDF link/annot object {} geometry {:?} is not its scan-time \
                             dimensions ({width},{height},{depth})",
                            object.0, geometry.words
                        )));
                    }
                    if objects.persistent_kind(*object) != Some(PdfObjectKind::Other) {
                        failures.push(BoundaryViolation::Pdf(format!(
                            "pending PDF writer node {} points at object {} without a \
                             persistent Other slot",
                            id.0, object.0
                        )));
                    } else if objects.object_used(*object) || objects.has_body(*object) {
                        failures.push(BoundaryViolation::Pdf(format!(
                            "pending PDF writer object {} already has a written runtime body",
                            object.0
                        )));
                    }
                    if matches!(whatsit, PdfWhatsit::StartLink { .. }) {
                        *last_start_link = Some(*object);
                    }
                }
                PdfWhatsit::EndLink | PdfWhatsit::Dest { .. } => {}
                other => failures.push(BoundaryViolation::Pdf(format!(
                    "PDF whatsit node {} has out-of-subset variant {}",
                    id.0,
                    pdf_whatsit_name(other)
                ))),
            },
            Node::HList(box_node) | Node::VList(box_node) => {
                walk_list(
                    state,
                    objects,
                    box_node.list,
                    depth + 1,
                    visited,
                    page_nodes,
                    last_start_link,
                    failures,
                );
            }
            Node::Ins { list, .. }
            | Node::Ligature { list, .. }
            | Node::Glue { leader: list, .. }
            | Node::Adjust(list) => {
                walk_list(
                    state,
                    objects,
                    *list,
                    depth + 1,
                    visited,
                    page_nodes,
                    last_start_link,
                    failures,
                );
            }
            Node::Disc {
                pre_break,
                post_break,
                                ..
            } => {
                walk_list(
                    state,
                    objects,
                    *pre_break,
                    depth + 1,
                    visited,
                    page_nodes,
                    last_start_link,
                    failures,
                );
                walk_list(
                    state,
                    objects,
                    *post_break,
                    depth + 1,
                    visited,
                    page_nodes,
                    last_start_link,
                    failures,
                );
            }
            Node::Choice {
                display,
                text,
                script,
                script_script,
            } => {
                for nested in [display, text, script, script_script] {
                    walk_list(
                        state,
                        objects,
                        *nested,
                        depth + 1,
                        visited,
                        page_nodes,
                        last_start_link,
                        failures,
                    );
                }
            }
            _ => {}
        }
        cursor = state.nodes.link(id);
    }
}

fn pdf_whatsit_name(whatsit: &PdfWhatsit) -> &'static str {
    match whatsit {
        PdfWhatsit::Literal { .. } => "Literal",
        PdfWhatsit::ColorStack { .. } => "ColorStack",
        PdfWhatsit::SetMatrix { .. } => "SetMatrix",
        PdfWhatsit::Save => "Save",
        PdfWhatsit::Restore => "Restore",
        PdfWhatsit::SavePos => "SavePos",
        PdfWhatsit::RefObj { .. } => "RefObj",
        PdfWhatsit::RefXform { .. } => "RefXform",
        PdfWhatsit::RefXimage { .. } => "RefXimage",
        PdfWhatsit::Annot { .. } => "Annot",
        PdfWhatsit::StartLink { .. } => "StartLink",
        PdfWhatsit::EndLink => "EndLink",
        PdfWhatsit::Dest { .. } => "Dest",
        PdfWhatsit::Other { .. } => "Other",
    }
}

fn check_page_pdf_whatsits(
    state: &State,
    objects: &ObjectStore,
) -> (Vec<BoundaryViolation>, Option<PdfObjId>) {
    let mut failures = Vec::new();
    let mut last_start_link = None;
    let mut visited = 0usize;
    let mut page_nodes = std::collections::HashSet::new();
    walk_list(
        state,
        objects,
        state.page_head,
        0,
        &mut visited,
        &mut page_nodes,
        &mut last_start_link,
        &mut failures,
    );
    for (id, node) in state.nodes.live_nodes() {
        if matches!(node, Node::Whatsit(Whatsit::Pdf(_))) && !page_nodes.contains(&id) {
            failures.push(BoundaryViolation::Pdf(format!(
                "PDF whatsit node {} outside the unshipped page list is unsupported",
                id.0
            )));
        }
    }
    (failures, last_start_link)
}

fn check_state_pdf_tokens(state: &State, objects: &ObjectStore) -> Vec<BoundaryViolation> {
    let mut capture = TokenCapture::new();
    for (_, node) in state.nodes.live_nodes() {
        if matches!(node, Node::Whatsit(Whatsit::Pdf(_))) {
            let _ = node.clone().capture_format(&mut capture);
        }
    }
    let _ = objects.capture_table(&mut capture);
    let tokens = capture.into_table();
    let mut failures = Vec::new();
    for index in 0..tokens.len() {
        for token in tokens.get(index).expect("owned table index").as_slice() {
            if let TokenKind::Cs(cs) = token.kind() {
                if state.eqtb.name(cs).is_none() {
                    failures.push(BoundaryViolation::Pdf(format!(
                        "State PDF token list {index} names control sequence {} outside the \
                         restored eqtb",
                        cs.0
                    )));
                }
            }
        }
    }
    failures
}

fn check_live_persistent_layout(objects: &ObjectStore) -> Vec<BoundaryViolation> {
    let mut failures = Vec::new();
    let (user_count, last_obj, xform_count, last_xform) = objects.raw_object_counters();
    if xform_count != 0 || last_xform != 0 {
        failures.push(BoundaryViolation::Pdf(format!(
            "form-object counters xform_count={xform_count} last_xform={last_xform} are \
             outside the accepted subset"
        )));
    }
    if user_count < 0 || last_obj < 0 {
        failures.push(BoundaryViolation::Pdf(
            "raw-object counters are negative".to_string(),
        ));
    }
    let mut raw_slots = 0usize;
    for index in 0..objects.slot_count() {
        let id = PdfObjId(index as u32 + 1);
        let Some(kind) = objects.persistent_kind(id) else {
            continue;
        };
        let identifier = objects.persistent_identifier(id);
        let Some((defined, annot)) = objects.persistent_flags(id) else {
            continue;
        };
        let Some((raw, form, ximage)) = objects.persistent_definitions(id) else {
            continue;
        };
        if defined || annot {
            failures.push(BoundaryViolation::Pdf(format!(
                "object {id:?} persistent defined={defined} annot={annot} is outside the \
                 accepted subset"
            )));
        }
        if form || ximage {
            failures.push(BoundaryViolation::Pdf(format!(
                "object {id:?} carries a form/image definition outside the accepted subset"
            )));
        }
        match kind {
            PdfObjectKind::Raw => {
                raw_slots += 1;
                if !raw || identifier.is_some() {
                    failures.push(BoundaryViolation::Pdf(format!(
                        "Raw object {id:?} definition/identifier is inconsistent"
                    )));
                }
            }
            PdfObjectKind::Other => {
                if raw || identifier.is_some() {
                    failures.push(BoundaryViolation::Pdf(format!(
                        "Other object {id:?} definition/identifier is outside the accepted subset"
                    )));
                }
            }
            PdfObjectKind::Page => {
                if raw
                    || !matches!(identifier, Some(crate::pdf::object::PdfObjIdentifier::Num(_)))
                {
                    failures.push(BoundaryViolation::Pdf(format!(
                        "reserved Page object {id:?} has no numeric identifier"
                    )));
                }
            }
            PdfObjectKind::Dest => {
                if raw
                    || !matches!(
                        identifier,
                        Some(crate::pdf::object::PdfObjIdentifier::Name(_))
                            | Some(crate::pdf::object::PdfObjIdentifier::Num(_))
                    )
                {
                    failures.push(BoundaryViolation::Pdf(format!(
                        "reserved Dest object {id:?} has no persistent identifier"
                    )));
                }
            }
            PdfObjectKind::Outline => {
                if raw || identifier.is_some() {
                    failures.push(BoundaryViolation::Pdf(format!(
                        "Outline object {id:?} has a definition/identifier outside the subset"
                    )));
                }
            }
            other => failures.push(BoundaryViolation::Pdf(format!(
                "object {id:?} kind {other:?} is outside the accepted subset"
            ))),
        }
    }
    if user_count as usize != raw_slots {
        failures.push(BoundaryViolation::Pdf(format!(
            "raw-object counter {user_count} does not match {raw_slots} persistent Raw slots"
        )));
    }
    if raw_slots == 0 {
        if last_obj != 0 {
            failures.push(BoundaryViolation::Pdf(format!(
                "last raw object {last_obj} exists without a Raw slot"
            )));
        }
    } else {
        let last = last_obj as usize;
        if last == 0
            || last > objects.slot_count()
            || objects.persistent_kind(PdfObjId(last as u32)) != Some(PdfObjectKind::Raw)
        {
            failures.push(BoundaryViolation::Pdf(format!(
                "last raw object {last_obj} does not name a persistent Raw slot"
            )));
        }
    }
    failures
}

fn check_serialized_pdf_state(state: &FormatState) -> Vec<BoundaryViolation> {
    let mut failures = Vec::new();
    if state.pdf_images != crate::pdf::image::ImageTable::default() {
        failures.push(BoundaryViolation::Pdf(
            "capsule PDF image table/counters are not empty".to_string(),
        ));
    }
    if state.pdf_objects.xform_count != 0 || state.pdf_objects.last_xform != 0 {
        failures.push(BoundaryViolation::Pdf(format!(
            "capsule form-object counters xform_count={} last_xform={} are outside the \
             accepted subset",
            state.pdf_objects.xform_count, state.pdf_objects.last_xform
        )));
    }
    if state.pdf_objects.user_count < 0 || state.pdf_objects.last_obj < 0 {
        failures.push(BoundaryViolation::Pdf(
            "capsule raw-object counters are negative".to_string(),
        ));
    }
    let mut raw_slots = 0usize;
    for (index, slot) in state.pdf_objects.slots.iter().enumerate() {
        let id = PdfObjId(index as u32 + 1);
        if slot.defined || slot.annot {
            failures.push(BoundaryViolation::Pdf(format!(
                "capsule object {id:?} persistent defined={} annot={} is outside the accepted \
                 subset",
                slot.defined, slot.annot
            )));
        }
        if slot.form.is_some() || slot.ximage.is_some() {
            failures.push(BoundaryViolation::Pdf(format!(
                "capsule object {id:?} carries a form/image definition outside the accepted subset"
            )));
        }
        match slot.kind {
            PdfObjectKind::Raw => {
                raw_slots += 1;
                if slot.raw.is_none() || slot.ident.is_some() {
                    failures.push(BoundaryViolation::Pdf(format!(
                        "capsule Raw object {id:?} definition/identifier is inconsistent"
                    )));
                }
            }
            PdfObjectKind::Other => {
                if slot.raw.is_some() || slot.ident.is_some() {
                    failures.push(BoundaryViolation::Pdf(format!(
                        "capsule Other object {id:?} definition/identifier is outside the subset"
                    )));
                }
            }
            PdfObjectKind::Page => {
                if slot.raw.is_some()
                    || !matches!(
                        &slot.ident,
                        Some(crate::pdf::object::PdfObjIdentifier::Num(_))
                    )
                {
                    failures.push(BoundaryViolation::Pdf(format!(
                        "capsule reserved Page object {id:?} has no numeric identifier"
                    )));
                }
            }
            PdfObjectKind::Dest => {
                if slot.raw.is_some()
                    || !matches!(
                        &slot.ident,
                        Some(crate::pdf::object::PdfObjIdentifier::Name(_))
                            | Some(crate::pdf::object::PdfObjIdentifier::Num(_))
                    )
                {
                    failures.push(BoundaryViolation::Pdf(format!(
                        "capsule reserved Dest object {id:?} has no persistent identifier"
                    )));
                }
            }
            PdfObjectKind::Outline => {
                if slot.raw.is_some() || slot.ident.is_some() {
                    failures.push(BoundaryViolation::Pdf(format!(
                        "capsule Outline object {id:?} has a definition/identifier"
                    )));
                }
            }
            other => failures.push(BoundaryViolation::Pdf(format!(
                "capsule object {id:?} kind {other:?} is outside the accepted subset"
            ))),
        }
    }
    if state.pdf_objects.user_count as usize != raw_slots {
        failures.push(BoundaryViolation::Pdf(format!(
            "capsule raw-object counter {} does not match {} persistent Raw slots",
            state.pdf_objects.user_count, raw_slots
        )));
    }
    if raw_slots == 0 {
        if state.pdf_objects.last_obj != 0 {
            failures.push(BoundaryViolation::Pdf(format!(
                "capsule last raw object {} exists without a Raw slot",
                state.pdf_objects.last_obj
            )));
        }
    } else {
        let last = state.pdf_objects.last_obj as usize;
        if last == 0
            || last > state.pdf_objects.slots.len()
            || state.pdf_objects.slots[last - 1].kind != PdfObjectKind::Raw
        {
            failures.push(BoundaryViolation::Pdf(format!(
                "capsule last raw object {} does not name a persistent Raw slot",
                state.pdf_objects.last_obj
            )));
        }
    }
    failures
}

fn check_outline_counts(entries: &[OutlineEntrySnapshot]) -> Vec<BoundaryViolation> {
    let mut failures = Vec::new();
    let map: BTreeMap<PdfObjId, &OutlineEntrySnapshot> =
        entries.iter().map(|entry| (entry.object, entry)).collect();
    for entry in entries {
        let mut children = 0usize;
        let mut current = entry.first;
        let mut steps = 0usize;
        while let Some(id) = current {
            steps += 1;
            if steps > entries.len() + 1 {
                failures.push(BoundaryViolation::Pdf(format!(
                    "outline entry {:?} child chain cycles",
                    entry.object
                )));
                break;
            }
            let Some(child) = map.get(&id) else { break };
            if child.parent != Some(entry.object) {
                break;
            }
            children += 1;
            current = child.next;
        }
        if children == 0 {
            if entry.count != 0 {
                failures.push(BoundaryViolation::Pdf(format!(
                    "leaf outline entry {:?} has count {} instead of zero",
                    entry.object, entry.count
                )));
            }
        } else if entry.count >= 0 || entry.count.unsigned_abs() as usize != children {
            failures.push(BoundaryViolation::Pdf(format!(
                "parent outline entry {:?} count {} does not match its {} closed children",
                entry.object, entry.count, children
            )));
        }
    }
    failures
}

fn check_outline_graph(
    objects: &ObjectStore,
    entries: &[OutlineEntrySnapshot],
) -> Vec<BoundaryViolation> {
    let mut failures = Vec::new();
    let map: BTreeMap<PdfObjId, &OutlineEntrySnapshot> =
        entries.iter().map(|entry| (entry.object, entry)).collect();
    if map.len() != entries.len() {
        failures.push(BoundaryViolation::Pdf(
            "outline entries reuse an object id".to_string(),
        ));
        return failures;
    }
    let is_other_written = |id: PdfObjId| {
        objects.persistent_kind(id) == Some(PdfObjectKind::Other)
            && objects.object_used(id)
            && objects.object_body(id).is_some_and(|body| !body.is_empty())
    };
    for entry in entries {
        if objects.persistent_kind(entry.object) != Some(PdfObjectKind::Outline) {
            failures.push(BoundaryViolation::Pdf(format!(
                "outline entry {:?} does not name a persistent Outline object",
                entry.object
            )));
        }
        if entry.action == entry.title || entry.action == entry.object || entry.title == entry.object {
            failures.push(BoundaryViolation::Pdf(format!(
                "outline entry {:?} reuses action/title/object ids",
                entry.object
            )));
        }
        if !is_other_written(entry.action) || !is_other_written(entry.title) {
            failures.push(BoundaryViolation::Pdf(format!(
                "outline entry {:?} action/title is not a written Other object",
                entry.object
            )));
        }
        if entry.count.unsigned_abs() as usize > entries.len() {
            failures.push(BoundaryViolation::Pdf(format!(
                "outline entry {:?} count {} exceeds the entry count",
                entry.object, entry.count
            )));
        }
        for (name, target) in [
            ("parent", entry.parent),
            ("prev", entry.prev),
            ("next", entry.next),
            ("first", entry.first),
            ("last", entry.last),
        ] {
            if let Some(target) = target {
                if !map.contains_key(&target) {
                    failures.push(BoundaryViolation::Pdf(format!(
                        "outline entry {:?} {name} target {:?} is outside the outline",
                        entry.object, target
                    )));
                }
            }
        }
    }
    for entry in entries {
        if let Some(prev) = entry.prev {
            if let Some(prev_entry) = map.get(&prev) {
                if prev_entry.next != Some(entry.object) || prev_entry.parent != entry.parent {
                    failures.push(BoundaryViolation::Pdf(format!(
                        "outline entry {:?} prev link is not reciprocal",
                        entry.object
                    )));
                }
            }
        }
        if let Some(next) = entry.next {
            if let Some(next_entry) = map.get(&next) {
                if next_entry.prev != Some(entry.object) || next_entry.parent != entry.parent {
                    failures.push(BoundaryViolation::Pdf(format!(
                        "outline entry {:?} next link is not reciprocal",
                        entry.object
                    )));
                }
            }
        }
        if let Some(parent) = entry.parent {
            let Some(parent_entry) = map.get(&parent) else {
                continue;
            };
            if !parent_entry
                .first
                .is_some_and(|first| outline_chain_contains(&map, first, entry.object, parent))
            {
                failures.push(BoundaryViolation::Pdf(format!(
                    "outline entry {:?} is not reachable from parent {:?}",
                    entry.object, parent
                )));
            }
        }
        if let Some(first) = entry.first {
            if let Some(first_entry) = map.get(&first) {
                if first_entry.parent != Some(entry.object) || first_entry.prev.is_some() {
                    failures.push(BoundaryViolation::Pdf(format!(
                        "outline entry {:?} first child link is inconsistent",
                        entry.object
                    )));
                }
            }
        }
        if let Some(last) = entry.last {
            if let Some(last_entry) = map.get(&last) {
                if last_entry.parent != Some(entry.object) || last_entry.next.is_some() {
                    failures.push(BoundaryViolation::Pdf(format!(
                        "outline entry {:?} last child link is inconsistent",
                        entry.object
                    )));
                }
            }
        }
        if let Some(first) = entry.first {
            let mut current = Some(first);
            let mut steps = 0usize;
            let mut last_seen = None;
            while let Some(id) = current {
                steps += 1;
                if steps > entries.len() + 1 {
                    failures.push(BoundaryViolation::Pdf(format!(
                        "outline entry {:?} child chain cycles",
                        entry.object
                    )));
                    break;
                }
                let Some(child) = map.get(&id) else {
                    break;
                };
                if child.parent != Some(entry.object) {
                    failures.push(BoundaryViolation::Pdf(format!(
                        "outline entry {:?} child {:?} has the wrong parent",
                        entry.object, id
                    )));
                    break;
                }
                last_seen = Some(id);
                current = child.next;
            }
            if last_seen != entry.last {
                failures.push(BoundaryViolation::Pdf(format!(
                    "outline entry {:?} child chain does not end at its last link",
                    entry.object
                )));
            }
        }
    }
    failures
}

fn outline_chain_contains(
    map: &BTreeMap<PdfObjId, &OutlineEntrySnapshot>,
    first: PdfObjId,
    target: PdfObjId,
    parent: PdfObjId,
) -> bool {
    let mut current = Some(first);
    let mut steps = 0usize;
    while let Some(id) = current {
        steps += 1;
        if steps > map.len() + 1 {
            return false;
        }
        if id == target {
            return true;
        }
        let Some(entry) = map.get(&id) else {
            return false;
        };
        if entry.parent != Some(parent) {
            return false;
        }
        current = entry.next;
    }
    false
}

fn check_meta_outline_links(
    entries: &[OutlineEntrySnapshot],
    first: Option<PdfObjId>,
    last: Option<PdfObjId>,
    parent: Option<PdfObjId>,
) -> Vec<BoundaryViolation> {
    let mut failures = Vec::new();
    let map: BTreeMap<PdfObjId, &OutlineEntrySnapshot> =
        entries.iter().map(|entry| (entry.object, entry)).collect();
    if entries.is_empty() {
        if first.is_some() || last.is_some() || parent.is_some() {
            failures.push(BoundaryViolation::Pdf(
                "empty outline carries first/last/parent metadata".to_string(),
            ));
        }
        return failures;
    }
    if first.is_none() || last.is_none() {
        failures.push(BoundaryViolation::Pdf(
            "nonempty outline has no root chain ends".to_string(),
        ));
    }
    let roots: Vec<PdfObjId> = entries
        .iter()
        .filter(|entry| entry.parent.is_none())
        .map(|entry| entry.object)
        .collect();
    let first_root = roots.iter().copied().find(|id| {
        map.get(id).is_some_and(|entry| entry.prev.is_none())
    });
    let last_root = roots.iter().copied().find(|id| {
        map.get(id).is_some_and(|entry| entry.next.is_none())
    });
    if first != first_root || last != last_root {
        failures.push(BoundaryViolation::Pdf(
            "outline first/last metadata does not name the root chain ends".to_string(),
        ));
    }
    if let (Some(mut current), Some(last)) = (first, last) {
        let mut steps = 0usize;
        let mut seen = BTreeSet::new();
        let mut reached_last = false;
        while steps <= entries.len() {
            steps += 1;
            if !seen.insert(current) {
                failures.push(BoundaryViolation::Pdf(
                    "outline root chain cycles".to_string(),
                ));
                break;
            }
            let Some(entry) = map.get(&current) else {
                failures.push(BoundaryViolation::Pdf(
                    "outline root chain leaves the outline".to_string(),
                ));
                break;
            };
            if entry.parent.is_some() {
                failures.push(BoundaryViolation::Pdf(
                    "outline root chain enters a child".to_string(),
                ));
                break;
            }
            if current == last {
                reached_last = true;
                break;
            }
            match entry.next {
                Some(next) => current = next,
                None => break,
            }
        }
        if !reached_last || seen.len() != roots.len() {
            failures.push(BoundaryViolation::Pdf(
                "outline root chain does not cover every root".to_string(),
            ));
        }
    }
    if let Some(parent) = parent {
        if !map.contains_key(&parent) {
            failures.push(BoundaryViolation::Pdf(
                "outline parent metadata is outside the outline".to_string(),
            ));
        }
    }
    // Local reciprocal links do not rule out a disconnected ancestry cycle.
    // Traverse the complete forest from its first root, with an explicit stack
    // so neither deep trees nor cycles can exhaust the Rust call stack.
    let mut pending = Vec::new();
    if let Some(first) = first {
        pending.push((first, None));
    }
    let mut visited = BTreeSet::new();
    while let Some((id, expected_parent)) = pending.pop() {
        if !visited.insert(id) {
            failures.push(BoundaryViolation::Pdf(
                "outline forest cycles or reaches an entry more than once".to_string(),
            ));
            continue;
        }
        let Some(entry) = map.get(&id) else {
            failures.push(BoundaryViolation::Pdf(
                "outline forest leaves the outline".to_string(),
            ));
            continue;
        };
        if entry.parent != expected_parent {
            failures.push(BoundaryViolation::Pdf(
                "outline forest entry has the wrong parent".to_string(),
            ));
        }
        if let Some(next) = entry.next {
            pending.push((next, expected_parent));
        }
        if let Some(child) = entry.first {
            pending.push((child, Some(id)));
        }
    }
    if visited.len() != entries.len() {
        failures.push(BoundaryViolation::Pdf(
            "outline forest does not reach every entry from its root chain".to_string(),
        ));
    }
    failures
}

fn check_distinct_pdf_roles(
    state: &State,
    shell: &LoadedTwoOutputPdf,
) -> Vec<BoundaryViolation> {
    let mut failures = Vec::new();
    let mut owners: BTreeMap<PdfObjId, String> = BTreeMap::new();
    let mut claim = |id: PdfObjId, role: String, failures: &mut Vec<BoundaryViolation>| {
        if let Some(prior) = owners.insert(id, role.clone()) {
            failures.push(BoundaryViolation::Pdf(format!(
                "PDF object {id:?} is claimed by both {prior} and {role}"
            )));
        }
    };
    if let Some(id) = shell.openaction {
        claim(id, "catalog openaction".to_string(), &mut failures);
    }
    if let Some((container, _)) = &shell.objects.active_stream {
        claim(*container, "active object-stream container".to_string(), &mut failures);
    }
    for (name, target) in &shell.objects.dest_names {
        claim(
            *target,
            format!("named destination {}", String::from_utf8_lossy(name)),
            &mut failures,
        );
    }
    for entry in &shell.outlines {
        claim(entry.object, "outline entry".to_string(), &mut failures);
        claim(entry.action, "outline action".to_string(), &mut failures);
        claim(entry.title, "outline title".to_string(), &mut failures);
    }
    for (_, node) in state.nodes.live_nodes() {
        if let Node::Whatsit(Whatsit::Pdf(
            PdfWhatsit::StartLink { object, .. } | PdfWhatsit::Annot { object, .. },
        )) = node
        {
            claim(*object, "pending PDF writer".to_string(), &mut failures);
        }
    }
    if let Some((_, members)) = &shell.objects.active_stream {
        for member in members {
            let Some(slot) = member
                .0
                .checked_sub(1)
                .and_then(|index| shell.objects.slots.get(index as usize))
            else {
                continue;
            };
            if slot.used && !owners.contains_key(member) {
                failures.push(BoundaryViolation::Pdf(format!(
                    "written object-stream member {member:?} has no accepted object role"
                )));
            }
        }
    }
    failures
}

fn check_runtime_targets(
    state: &State,
    objects: &ObjectStore,
    shell: &LoadedTwoOutputPdf,
) -> Vec<BoundaryViolation> {
    let mut failures = check_state_pdf_tokens(state, objects);
    let container = shell.objects.active_stream.as_ref().map(|stream| stream.0);
    let mut writers = BTreeMap::new();
    for (id, node) in state.nodes.live_nodes() {
        let object = match node {
            Node::Whatsit(Whatsit::Pdf(
                PdfWhatsit::StartLink { object, .. } | PdfWhatsit::Annot { object, .. },
            )) => *object,
            _ => continue,
        };
        if Some(object) == container {
            failures.push(BoundaryViolation::Pdf(format!(
                "pending PDF writer node {} claims active object-stream container {}",
                id.0, object.0
            )));
        }
        if let Some(prior) = writers.insert(object, id) {
            failures.push(BoundaryViolation::Pdf(format!(
                "pending PDF writer nodes {} and {} claim the same object {}",
                prior.0, id.0, object.0
            )));
        }
    }
    if shell.image_config.is_none() {
        failures.push(BoundaryViolation::Pdf(
            "frozen PDF image configuration is missing".to_string(),
        ));
    }
    let (whatsit_failures, last_start_link) = check_page_pdf_whatsits(state, objects);
    failures.extend(whatsit_failures);
    failures.extend(check_distinct_pdf_roles(state, shell));
    if let Some(openaction) = shell.openaction {
        match objects.persistent_kind(openaction) {
            Some(PdfObjectKind::Other) => {
                if !objects.object_used(openaction)
                    || objects.object_body(openaction).is_none_or(|body| body.is_empty())
                {
                    failures.push(BoundaryViolation::Pdf(format!(
                        "openaction target object {} has no written action body",
                        openaction.0
                    )));
                }
            }
            Some(other) => failures.push(BoundaryViolation::Pdf(format!(
                "openaction target object {} has persistent kind {other:?}",
                openaction.0
            ))),
            None => failures.push(BoundaryViolation::Pdf(format!(
                "openaction target object {} is outside the persistent table",
                openaction.0
            ))),
        }
    }
    let expected_last = last_start_link.map(|id| id.0 as i32).unwrap_or(0);
    if shell.last_link != expected_last {
        failures.push(BoundaryViolation::Pdf(format!(
            "pdf_last_link {} does not match the last StartLink object {}",
            shell.last_link, expected_last
        )));
    }
    failures.extend(check_outline_counts(&shell.outlines));
    failures.extend(check_outline_graph(objects, &shell.outlines));
    failures.extend(check_meta_outline_links(
        &shell.outlines,
        shell.first_outline,
        shell.last_outline,
        shell.parent_outline,
    ));
    failures
}

fn capture_pdf_shell(
    vm: &Vm,
) -> Result<(LoadedTwoOutputPdf, TokenTable), Vec<BoundaryViolation>> {
    let mut failures = check_live_persistent_layout(&vm.state.pdf_objects);
    let doc = match vm.pdf_doc.as_ref() {
        None => {
            failures.push(BoundaryViolation::Page(
                "PDF document shell is missing".to_string(),
            ));
            None
        }
        Some(doc) => match doc.capture_shell_snapshot() {
            Ok(snapshot) => Some(snapshot),
            Err(detail) => {
                failures.push(BoundaryViolation::Pdf(format!("PdfDocument: {detail}")));
                None
            }
        },
    };
    if let Some(doc) = &doc {
        let expected = format!("{}.pdf", vm.state.job_name);
        if doc.output_name != expected {
            failures.push(BoundaryViolation::Identity(format!(
                "PDF output name {:?} is not the validated job output {:?}",
                doc.output_name, expected
            )));
        }
    }
    let objects = match vm.state.pdf_objects.capture_runtime_table() {
        Ok(objects) => objects,
        Err(detail) => {
            failures.push(BoundaryViolation::Pdf(format!("PDF object runtime: {detail}")));
            return Err(failures);
        }
    };
    if let Err(detail) = vm
        .state
        .pdf_objects
        .validate_two_output_runtime_table(&objects)
    {
        failures.push(BoundaryViolation::Pdf(format!(
            "PDF object runtime: {detail}"
        )));
    }
    if let Some(doc) = &doc {
        if objects.object_stream_level != doc.objcompress_level
            || objects.stream_compress_level != doc.compress_level
        {
            failures.push(BoundaryViolation::Pdf(format!(
                "object-stream configuration level={} compression={} does not match the                  frozen document level={} compression={}",
                objects.object_stream_level,
                objects.stream_compress_level,
                doc.objcompress_level,
                doc.compress_level
            )));
        }
    }
    let meta = &vm.pdf_meta;
    if meta.info_toks.is_some()
        || meta.names_toks.is_some()
        || meta.trailer_toks.is_some()
        || meta.trailer_id_toks.is_some()
    {
        failures.push(BoundaryViolation::Pdf(
            "PdfMetadata: info/names/trailer/trailer_id runtime is live".to_string(),
        ));
    }
    if vm.pdf_last_annot != 0
        || vm.pdf_last_x_pos != 0
        || vm.pdf_last_y_pos != 0
        || vm.pdf_retval != 0
        || vm.pdf_last_ximage_pages != 0
        || vm.pdf_last_ximage_colordepth != 0
        || !vm.pdf_warn_pagebox
        || vm.pdf_transparent_page_group.is_some()
        || vm.pdf_transparent_page_group_written
        || vm.pdf_page_group_val.is_some()
        || vm.pdf_shipping_page
        || vm.pdf_cur_page_height != 0
        || vm.pdf_aborted
    {
        failures.push(BoundaryViolation::Pdf(
            "a PDF runtime scalar is outside the accepted PDF-shell subset".to_string(),
        ));
    }
    let image_config = match vm.pdf_image_config {
        Some(config) => Some(ImageConfigSnapshot::capture(&config)),
        None => {
            failures.push(BoundaryViolation::Pdf(
                "frozen PDF image configuration is missing".to_string(),
            ));
            None
        }
    };
    if !vm.pdf_color.is_pristine()
        || !vm.pdf_graphics.is_pristine()
        || !vm.pdf_regex.is_pristine()
        || !vm.pdf_marks.is_pristine()
    {
        failures.push(BoundaryViolation::Pdf(
            "PDF color/graphics/regex/mark store is not pristine".to_string(),
        ));
    }
    if !vm.pdf_font_cache.is_pristine()
        || !vm.pdf_font_attrs.is_empty()
        || !vm.font_codes.is_unbound()
        || !vm.font_expand.is_empty()
        || !vm.pdf_vf.is_empty()
    {
        failures.push(BoundaryViolation::Font(
            "PDF font/VF runtime store is live".to_string(),
        ));
    }
    if !vm.state.pdf_images.is_empty()
        || !vm.state.pdf_imports.is_empty()
        || !vm.pdf_form_active.is_empty()
        || !vm.pdf_pending_objects.is_empty()
        || vm.doing_leaders
    {
        failures.push(BoundaryViolation::Pdf(
            "PDF image/import/form/page-traversal runtime is live".to_string(),
        ));
    }

    let mut capture = TokenCapture::new();
    let catalog = meta.catalog_toks.as_ref().map(|list| capture.intern(list));
    let mut outlines = Vec::with_capacity(meta.outlines.len());
    for entry in meta.outlines.values() {
        outlines.push(OutlineEntrySnapshot {
            object: entry.object,
            action: entry.action,
            title: entry.title,
            count: entry.count,
            parent: entry.parent,
            prev: entry.prev,
            next: entry.next,
            first: entry.first,
            last: entry.last,
            attr: entry.attr.as_ref().map(|list| capture.intern(list)),
        });
    }
    let tokens = capture.into_table();
    failures.extend(check_token_table(&tokens, catalog, &outlines, &vm.state.eqtb));

    let shell = LoadedTwoOutputPdf {
        doc: doc.clone().unwrap_or(PdfDocumentSnapshot {
            output_name: String::new(),
            output_mode: 0,
            decimal_digits: 0,
            compress_level: 0,
            objcompress_level: 0,
            major_version: 0,
            minor_version: 0,
            mag: 0,
            digits_frozen: false,
            page_settings_frozen: false,
        }),
        objects: objects.clone(),
        catalog,
        openaction: meta.catalog_openaction,
        last_link: vm.pdf_last_link,
        image_config,
        outlines: outlines.clone(),
        first_outline: meta.first_outline,
        last_outline: meta.last_outline,
        parent_outline: meta.parent_outline,
        digest: [0; 32],
    };
    if doc.is_some() {
        failures.extend(check_runtime_targets(
            &vm.state,
            &vm.state.pdf_objects,
            &shell,
        ));
    }
    if !failures.is_empty() {
        return Err(failures);
    }
    let mut shell = shell;
    shell.digest = two_output_pdf_digest(&shell, &tokens);
    Ok((shell, tokens))
}

fn restore_two_output_state(
    state: FormatState,
    boundary: &LoadedBoundaryReport,
    format: &LoadedFormatIdentity,
    outputs: &[OwnedOutput],
    shell: &LoadedTwoOutputPdf,
    tokens: &TokenTable,
) -> Result<State, CheckpointError> {
    let preflight = check_serialized_pdf_state(&state);
    if !preflight.is_empty() {
        return Err(CheckpointError::UnsupportedBoundary(preflight));
    }
    let mut restored = state.restore().map_err(CheckpointError::Restore)?;
    crate::dump::validate_font_param_tables(&restored)
        .map_err(|error| CheckpointError::Restore(format!("persistent font tables: {error}")))?;
    restored.cur_list.clang = boundary.clang;
    restored.cur_list.delim_ptr = None;
    let mut failures = check_loaded_state(&restored, format);
    if !failures.is_empty() {
        return Err(CheckpointError::UnsupportedBoundary(failures));
    }
    if let Err(detail) = restored.pdf_objects.apply_two_output_runtime_table(&shell.objects) {
        failures.push(BoundaryViolation::Pdf(format!(
            "restored PDF object runtime: {detail}"
        )));
    }
    if let Some(doc) = Some(&shell.doc) {
        let compress = restored.eqtb.int_par(crate::eqtb::PDF_COMPRESS_LEVEL_CODE);
        let objcompress = restored
            .eqtb
            .int_par(crate::eqtb::PDF_OBJCOMPRESSLEVEL_CODE)
            .clamp(0, 3);
        if shell.objects.object_stream_level != doc.objcompress_level
            || shell.objects.stream_compress_level != doc.compress_level
            || shell.objects.object_stream_level != objcompress
            || shell.objects.stream_compress_level != compress
        {
            failures.push(BoundaryViolation::Pdf(
                "restored PDF object-stream configuration does not match the frozen document                  or eqtb parameters"
                    .to_string(),
            ));
        }
    }
    failures.extend(check_token_table(tokens, shell.catalog, &shell.outlines, &restored.eqtb));
    failures.extend(check_runtime_targets(
        &restored,
        &restored.pdf_objects,
        shell,
    ));
    let digest = two_output_pdf_digest(shell, tokens);
    if digest != shell.digest {
        failures.push(BoundaryViolation::Pdf(
            "PDF shell runtime digest does not match its content".to_string(),
        ));
    }
    if &loaded_boundary_report(&restored) != boundary {
        failures.push(BoundaryViolation::Identity(
            "restored loaded boundary report differs from the capsule".to_string(),
        ));
    }
    let aux = output_by_kind(outputs, OwnedOutputKind::MainAux)?;
    let register = loaded_aux_register(&restored);
    if register != Some(aux.register_value) {
        failures.push(BoundaryViolation::Host(format!(
            "restored \\@mainaux register {register:?} does not match captured value {:?}",
            aux.register_value
        )));
    }
    for output in outputs {
        let expected_name = match output.kind {
            OwnedOutputKind::MainAux => "@mainaux",
            OwnedOutputKind::Secondary => "@outlinefile",
        };
        if output.register_name != expected_name {
            failures.push(BoundaryViolation::Host(format!(
                "owned {} stream {} must bind canonical restored write register {expected_name}, not {:?}",
                output_kind_name(output.kind), output.id, output.register_name
            )));
            continue;
        }
        let value = restored
            .eqtb
            .named_numeric_register_value(output.register_name.as_bytes());
        if value != Some(output.id as i32) || output.register_value != output.id as i32 {
            failures.push(BoundaryViolation::Host(format!(
                "owned {} stream {} does not match restored write register {}={value:?}",
                output_kind_name(output.kind),
                output.id,
                output.register_name
            )));
        }
    }
    for output in outputs {
        if let Err(error) = validate_output_baseline(output, Path::new(&output.path), &restored) {
            failures.push(BoundaryViolation::Input(format!("{error:?}")));
        }
    }
    if !failures.is_empty() {
        return Err(CheckpointError::UnsupportedBoundary(failures));
    }
    Ok(restored)
}

struct PdfOwners {
    doc: PdfDocument,
    catalog: Option<TokenList>,
    openaction: Option<PdfObjId>,
    last_link: i32,
    image_config: Option<crate::pdf::image::ImageConfig>,
    outlines: Vec<OutlineEntry>,
    first_outline: Option<PdfObjId>,
    last_outline: Option<PdfObjId>,
    parent_outline: Option<PdfObjId>,
}

fn build_pdf_owners(
    shell: &LoadedTwoOutputPdf,
    tokens: &TokenTable,
    job_name: &str,
) -> Result<PdfOwners, CheckpointError> {
    let expected = format!("{job_name}.pdf");
    if shell.doc.output_name != expected {
        return Err(CheckpointError::InvalidCapsule(format!(
            "PDF output name {:?} is not the validated job output {expected:?}",
            shell.doc.output_name
        )));
    }
    let doc = PdfDocument::from_shell_snapshot(shell.doc.clone())
        .map_err(|detail| CheckpointError::InvalidCapsule(format!("PDF shell: {detail}")))?;
    let resolver = TokenResolver::new(tokens.clone());
    let catalog = match shell.catalog {
        Some(reference) => Some(resolver.resolve(reference).map_err(|detail| {
            CheckpointError::InvalidCapsule(format!("catalog token table: {detail}"))
        })?),
        None => None,
    };
    let mut outlines = Vec::with_capacity(shell.outlines.len());
    for entry in &shell.outlines {
        let attr = match entry.attr {
            Some(reference) => Some(resolver.resolve(reference).map_err(|detail| {
                CheckpointError::InvalidCapsule(format!("outline attr token table: {detail}"))
            })?),
            None => None,
        };
        outlines.push(OutlineEntry {
            object: entry.object,
            action: entry.action,
            title: entry.title,
            count: entry.count,
            parent: entry.parent,
            prev: entry.prev,
            next: entry.next,
            first: entry.first,
            last: entry.last,
            attr,
        });
    }
    Ok(PdfOwners {
        doc,
        catalog,
        openaction: shell.openaction,
        last_link: shell.last_link,
        image_config: shell.image_config.map(ImageConfigSnapshot::restore),
        outlines,
        first_outline: shell.first_outline,
        last_outline: shell.last_outline,
        parent_outline: shell.parent_outline,
    })
}

fn capture_log_and_context(
    vm: &mut Vm,
    source_path: &Path,
    outputs: &[OwnedOutput],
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
    ),
    CheckpointError,
> {
    let (out_dir, job_name) = loaded_output_context(vm)?;
    let log_name = format!("{job_name}.log");
    let log_path = out_dir.join(&log_name);
    let log_canonical = canonical(&log_path)?;
    if log_canonical.parent() != Some(out_dir.as_path()) {
        return Err(capture_refusal(
            BoundaryViolation::Identity,
            "log escapes the output directory",
        ));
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
    let file_history = capture_history(vm, &source_canonical, outputs)?;
    let host = host_identity(vm);
    Ok((
        out_dir,
        job_name,
        log_name,
        log_canonical,
        log_prefix,
        dependencies,
        file_history,
        host,
    ))
}

pub(crate) fn capture_loaded_two_output(
    vm: &mut Vm,
    source_path: &Path,
) -> Result<(LoadedTwoOutputCapsule, LoadedBoundaryReport), CheckpointError> {
    if !vm.tracks_second_output() {
        return Err(CheckpointError::TrackingDisabled);
    }
    if vm.host.translate_display.is_some()
        || vm.host.xord != super::loaded_edit::identity_xord()
    {
        return Err(capture_refusal(
            BoundaryViolation::Environment,
            "TCX character translation is outside the two-output profile's exact input baseline",
        ));
    }
    let format = validate_loaded_format_identity_any(vm)?;
    let mut failures = check_loaded_state(&vm.state, &format);
    failures.extend(check_loaded_environment(vm, &format));
    failures.extend(check_loaded_runtime_common(vm));
    let shell_result = capture_pdf_shell(vm);
    if let Err(more) = &shell_result {
        failures.extend(more.iter().cloned());
    }
    if !failures.is_empty() {
        return Err(CheckpointError::UnsupportedBoundary(failures));
    }
    let (shell, tokens) = shell_result.expect("checked above");
    let boundary = loaded_boundary_report(&vm.state);
    let (source, _) = source_snapshot(source_path, &vm.state.files, &vm.host)?;
    let outputs = capture_outputs(vm)?;
    validate_capture_receipts(vm, &outputs)?;
    let (
        out_dir,
        job_name,
        log_name,
        log_canonical,
        log_prefix,
        dependencies,
        file_history,
        host,
    ) = capture_log_and_context(vm, source_path, &outputs)?;
    let (confirmed, confirmed_tokens) =
        capture_pdf_shell(vm).map_err(CheckpointError::UnsupportedBoundary)?;
    if confirmed != shell || confirmed_tokens != tokens {
        return Err(CheckpointError::InvalidCapsule(
            "live two-output PDF runtime changed during capture".to_string(),
        ));
    }
    let (source_after, _) = source_snapshot(source_path, &vm.state.files, &vm.host)?;
    if source_after != source {
        return Err(CheckpointError::InvalidCapsule(
            "source identity changed during capture".to_string(),
        ));
    }
    for output in &outputs {
        if output.register_value != output.id as i32
        {
            return Err(CheckpointError::InvalidCapsule(
                "captured main auxiliary register binding is inconsistent".to_string(),
            ));
        }
    }
    let raw_files = vm.raw_file_observations.clone();
    let raw_phases = vm.raw_file_observation_phases.clone();
    let interaction = vm.state.interaction;
    let etex = vm.state.etex;
    let live = std::mem::replace(&mut vm.state, State::new(interaction, etex));
    let state = FormatState::capture(live);
    let capsule = LoadedTwoOutputCapsule {
        magic: LOADED_TWO_OUTPUT_CAPSULE_MAGIC,
        version: LOADED_TWO_OUTPUT_CAPSULE_VERSION,
        engine: LOADED_TWO_OUTPUT_ENGINE_IDENTITY.to_string(),
        profile: LOADED_TWO_OUTPUT_PROFILE_NAME.to_string(),
        profile_version: LOADED_TWO_OUTPUT_PROFILE_VERSION,
        output_dir: display_path(&out_dir),
        job_name,
        boundary: boundary.clone(),
        source,
        file_history,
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
        outputs,
        pdf: shell,
        pdf_tokens: tokens,
        state,
    };
    Ok((capsule, boundary))
}

pub(crate) fn encode_loaded_two_output(
    capsule: &LoadedTwoOutputCapsule,
) -> Result<Vec<u8>, CheckpointError> {
    let state = bincode::serialize(&capsule.state)
        .map_err(|error| CheckpointError::Serialize(error.to_string()))?;
    let wire = LoadedTwoOutputCapsuleWire {
        magic: capsule.magic,
        version: capsule.version,
        engine: capsule.engine.clone(),
        profile: capsule.profile.clone(),
        profile_version: capsule.profile_version,
        output_dir: capsule.output_dir.clone(),
        job_name: capsule.job_name.clone(),
        boundary: capsule.boundary.clone(),
        source: capsule.source.clone(),
        file_history: capsule.file_history.clone(),
        raw_files: capsule.raw_files.clone(),
        raw_phases: capsule.raw_phases.clone(),
        dependencies: capsule.dependencies.clone(),
        format: capsule.format.clone(),
        host: capsule.host.clone(),
        log: capsule.log.clone(),
        outputs: capsule.outputs.clone(),
        pdf: capsule.pdf.clone(),
        pdf_tokens: capsule.pdf_tokens.clone(),
        state,
    };
    let payload = bincode::serialize(&wire)
        .map_err(|error| CheckpointError::Serialize(error.to_string()))?;
    let mut bytes = Vec::with_capacity(LOADED_TWO_OUTPUT_FRAME_HEADER_LEN + payload.len());
    bytes.extend_from_slice(LOADED_TWO_OUTPUT_FRAME_MAGIC);
    bytes.extend_from_slice(&(payload.len() as u64).to_le_bytes());
    bytes.extend_from_slice(&sha256(&payload));
    bytes.extend_from_slice(&payload);
    Ok(bytes)
}

pub(crate) fn decode_loaded_two_output(
    bytes: &[u8],
) -> Result<LoadedTwoOutputCapsule, CheckpointError> {
    if bytes.len() < LOADED_TWO_OUTPUT_FRAME_HEADER_LEN
        || &bytes[..8] != LOADED_TWO_OUTPUT_FRAME_MAGIC
    {
        return Err(CheckpointError::InvalidCapsule(
            "invalid V11 two-output capsule framing".to_string(),
        ));
    }
    let len = u64::from_le_bytes(bytes[8..16].try_into().expect("fixed frame length"));
    let payload = &bytes[LOADED_TWO_OUTPUT_FRAME_HEADER_LEN..];
    if len != payload.len() as u64 || bytes[16..48] != sha256(payload) {
        return Err(CheckpointError::InvalidCapsule(
            "two-output capsule integrity check failed".to_string(),
        ));
    }
    let wire: LoadedTwoOutputCapsuleWire = bincode::deserialize(payload)
        .map_err(|error| CheckpointError::InvalidCapsule(error.to_string()))?;
    let state = bincode::deserialize(&wire.state)
        .map_err(|error| CheckpointError::InvalidCapsule(error.to_string()))?;
    Ok(LoadedTwoOutputCapsule {
        magic: wire.magic,
        version: wire.version,
        engine: wire.engine,
        profile: wire.profile,
        profile_version: wire.profile_version,
        output_dir: wire.output_dir,
        job_name: wire.job_name,
        boundary: wire.boundary,
        source: wire.source,
        file_history: wire.file_history,
        raw_files: wire.raw_files,
        raw_phases: wire.raw_phases,
        dependencies: wire.dependencies,
        format: wire.format,
        host: wire.host,
        log: wire.log,
        outputs: wire.outputs,
        pdf: wire.pdf,
        pdf_tokens: wire.pdf_tokens,
        state,
    })
}

pub(crate) fn write_loaded_two_output_capsule(
    path: &Path,
    capsule: &LoadedTwoOutputCapsule,
) -> Result<usize, CheckpointError> {
    let bytes = encode_loaded_two_output(capsule)?;
    std::fs::write(path, &bytes).map_err(|error| CheckpointError::io(path, error))?;
    Ok(bytes.len())
}

fn check_loaded_two_output_header(capsule: &LoadedTwoOutputCapsule) -> Result<(), CheckpointError> {
    if capsule.magic != LOADED_TWO_OUTPUT_CAPSULE_MAGIC {
        return Err(CheckpointError::InvalidCapsule(
            "magic bytes are not LRSCKPTB".to_string(),
        ));
    }
    if capsule.version != LOADED_TWO_OUTPUT_CAPSULE_VERSION {
        return Err(CheckpointError::UnsupportedVersion {
            expected: LOADED_TWO_OUTPUT_CAPSULE_VERSION,
            found: capsule.version,
        });
    }
    if capsule.engine != LOADED_TWO_OUTPUT_ENGINE_IDENTITY {
        return Err(CheckpointError::IncompatibleEngine {
            expected: LOADED_TWO_OUTPUT_ENGINE_IDENTITY.to_string(),
            found: capsule.engine.clone(),
        });
    }
    if capsule.profile != LOADED_TWO_OUTPUT_PROFILE_NAME
        || capsule.profile_version != LOADED_TWO_OUTPUT_PROFILE_VERSION
    {
        return Err(CheckpointError::IncompatibleProfile {
            expected: format!(
                "{LOADED_TWO_OUTPUT_PROFILE_NAME} v{LOADED_TWO_OUTPUT_PROFILE_VERSION}"
            ),
            found: format!("{} v{}", capsule.profile, capsule.profile_version),
        });
    }
    Ok(())
}

pub(crate) fn resume_loaded_two_output_and_finish(
    vm: &mut Vm,
    capsule: LoadedTwoOutputCapsule,
    source_path: &Path,
) -> Result<ResumeOutcome, CheckpointError> {
    resume_loaded_two_output_body(vm, capsule, source_path, None)
}

pub(crate) fn resume_loaded_two_output_from_fresh_format(
    vm: &mut Vm,
    capsule: LoadedTwoOutputCapsule,
    source_path: &Path,
) -> Result<ResumeOutcome, CheckpointError> {
    check_loaded_two_output_header(&capsule)?;
    if !vm.tracks_second_output() {
        return Err(CheckpointError::TrackingDisabled);
    }
    if vm.loaded_format_loaded || vm.loaded_format.is_some() {
        return Err(CheckpointError::FormatMismatch {
            detail: "fresh-format resume requires a VM that has not loaded a format".to_string(),
        });
    }
    check_fresh_prepared_two_output_resume_vm(vm)?;
    let etex = capsule.state.etex;
    let prepared = vm
        .prepare_format_resume_identity(&capsule.format, etex)
        .map_err(|detail| CheckpointError::FormatMismatch { detail })?;
    resume_loaded_two_output_body(vm, capsule, source_path, Some(prepared))
}

fn rollback_two_output_resume(
    vm: &mut Vm,
    log_path: &Path,
    log_prefix: &[u8],
    outputs: &[OwnedOutput],
) {
    vm.host.open_out.clear();
    vm.host.open_out_paths.clear();
    vm.host.open_out_created_new.clear();
    vm.host.flush_log();
    vm.host.log_file = None;
    let owned: std::collections::HashSet<PathBuf> = outputs
        .iter()
        .filter_map(|output| canonical(Path::new(&output.path)).ok())
        .collect();
    let created = std::mem::take(&mut vm.host.created_out_files);
    for name in created {
        if let Ok(canonical_name) = canonical(Path::new(&name)) {
            if !owned.contains(&canonical_name) {
                let _ = std::fs::remove_file(&name);
            }
        }
    }
    let _ = std::fs::remove_file(log_path.with_extension("pdf"));
    for output in outputs {
        let _ = std::fs::write(&output.path, &output.prefix);
    }
    let _ = std::fs::write(log_path, log_prefix);
}

fn resume_loaded_two_output_body(
    vm: &mut Vm,
    capsule: LoadedTwoOutputCapsule,
    source_path: &Path,
    prepared: Option<crate::dump::ResumeFormatPreparation>,
) -> Result<ResumeOutcome, CheckpointError> {
    check_loaded_two_output_header(&capsule)?;
    let LoadedTwoOutputCapsule {
        output_dir: captured_output_dir,
        job_name,
        boundary,
        source,
        file_history,
        raw_files,
        raw_phases,
        dependencies,
        format,
        host,
        log,
        outputs,
        pdf,
        pdf_tokens,
        state,
        ..
    } = capsule;
    if !vm.tracks_second_output() {
        return Err(CheckpointError::TrackingDisabled);
    }
    if prepared.is_some() {
        check_fresh_prepared_two_output_resume_vm(vm)?;
    } else {
        check_fresh_two_output_vm(vm, &format, state.interaction)?;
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
    if outputs.len() != 2 {
        return Err(CheckpointError::InvalidCapsule(format!(
            "two-output capsule carries {} outputs",
            outputs.len()
        )));
    }
    let aux = output_by_kind(&outputs, OwnedOutputKind::MainAux)?;
    let secondary = output_by_kind(&outputs, OwnedOutputKind::Secondary)?;
    if aux.id == secondary.id {
        return Err(CheckpointError::InvalidCapsule(
            "both owned outputs claim the same stream id".to_string(),
        ));
    }

    validate_source_identity(&source, source_path)?;
    validate_file_history(&file_history, source_path, &vm.host, &outputs)?;
    validate_dependencies(&dependencies, source_path)?;
    validate_environment(vm, &host, &out_dir)?;
    if vm.host.translate_display != host.translate_display
        || host.xord != super::loaded_edit::identity_xord()
        || vm.host.xord != super::loaded_edit::identity_xord()
    {
        return Err(CheckpointError::EnvironmentMismatch {
            detail: "TCX character translation differs from capture".to_string(),
        });
    }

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
    let aux_path = check_output_identity(aux, &out_dir, &format!("{job_name}.aux"))?;
    let secondary_path = check_output_identity(secondary, &out_dir, &format!("{job_name}.out"))?;
    validate_resume_receipts(vm, &raw_files, &raw_phases, &outputs)?;

    let restored = restore_two_output_state(
        state,
        &boundary,
        &format,
        &outputs,
        &pdf,
        &pdf_tokens,
    )?;
    validate_restored_file_history(&restored, &file_history, source_path)?;
    let owners = build_pdf_owners(&pdf, &pdf_tokens, &job_name)?;

    let log_handle = open_loaded_log_append(&log_canonical)
        .map_err(|error| CheckpointError::io(&log_canonical, error))?;
    let aux_handle = open_loaded_aux_append(&aux_path)
        .map_err(|error| CheckpointError::io(&aux_path, error))?;
    let secondary_handle = open_loaded_second_append(&secondary_path)
        .map_err(|error| CheckpointError::io(&secondary_path, error))?;
    let aux_input_name = aux_path
        .file_name()
        .and_then(|value| value.to_str())
        .map(|value| value.as_bytes().to_vec())
        .ok_or_else(|| CheckpointError::InvalidCapsule("aux path has no file name".to_string()))?;
    let secondary_input_name = secondary_path
        .file_name()
        .and_then(|value| value.to_str())
        .map(|value| value.as_bytes().to_vec())
        .ok_or_else(|| {
            CheckpointError::InvalidCapsule("secondary output path has no file name".to_string())
        })?;

    if let Some(prepared) = prepared {
        prepared.publish(vm);
    }
    apply_host(vm, &host);
    vm.host.log_file = Some(BufWriter::new(log_handle));
    vm.state = restored;
    vm.pdf_doc = Some(owners.doc);
    vm.pdf_meta.catalog_toks = owners.catalog;
    vm.pdf_meta.catalog_openaction = owners.openaction;
    vm.pdf_meta.outlines = owners
        .outlines
        .into_iter()
        .map(|entry| (entry.object, entry))
        .collect();
    vm.pdf_meta.first_outline = owners.first_outline;
    vm.pdf_meta.last_outline = owners.last_outline;
    vm.pdf_meta.parent_outline = owners.parent_outline;
    vm.pdf_last_link = owners.last_link;
    vm.pdf_image_config = owners.image_config;
    vm.log_opened = true;
    vm.log_name = log.log_name.clone();
    install_loaded_lookup_guard_multi(
        &dependencies,
        vec![
            (aux_input_name, display_path(&aux_path)),
            (secondary_input_name, display_path(&secondary_path)),
        ],
    );
    let aux_open_name = display_path(&aux_path);
    let secondary_open_name = display_path(&secondary_path);
    vm.host
        .install_resume_out_append(aux.id, &aux_open_name, aux_handle);
    vm.host.install_resume_out_append(
        secondary.id,
        &secondary_open_name,
        secondary_handle,
    );
    vm.main_control_resume();
    if let Some(detail) = lookup_violation() {
        rollback_two_output_resume(vm, &log_canonical, &log.prefix, &outputs);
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
        rollback_two_output_resume(vm, &log_canonical, &log.prefix, &outputs);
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

#[cfg(test)]
mod unit_tests {
    use super::*;
    use crate::ids::CsId;
    use crate::token::Token;

    #[test]
    fn two_output_token_table_requires_owned_referenced_lists_and_valid_cs() {
        let state = State::new(3, true);
        let mut capture = TokenCapture::new();
        let catalog = capture.intern(&TokenList::new(vec![Token::letter(b'x')]));
        let attr = capture.intern(&TokenList::new(vec![Token::letter(b'y')]));
        let tokens = capture.into_table();
        let outlines = vec![OutlineEntrySnapshot {
            object: PdfObjId(1),
            action: PdfObjId(2),
            title: PdfObjId(3),
            count: 0,
            parent: None,
            prev: None,
            next: None,
            first: None,
            last: None,
            attr: Some(attr),
        }];
        assert!(
            check_token_table(&tokens, Some(catalog), &outlines, &state.eqtb).is_empty()
        );
        let mut unreferenced = TokenCapture::new();
        let catalog = unreferenced.intern(&TokenList::new(vec![Token::letter(b'x')]));
        let _ = unreferenced.intern(&TokenList::new(vec![Token::letter(b'y')]));
        let tokens = unreferenced.into_table();
        assert!(
            check_token_table(&tokens, Some(catalog), &[], &state.eqtb)
                .iter()
                .any(|failure| format!("{failure}").contains("no catalog/outline"))
        );
        let mut unknown = TokenCapture::new();
        let catalog = unknown.intern(&TokenList::new(vec![Token::cs(CsId(10_000_000))]));
        let tokens = unknown.into_table();
        assert!(
            check_token_table(&tokens, Some(catalog), &[], &state.eqtb)
                .iter()
                .any(|failure| format!("{failure}").contains("outside the restored eqtb"))
        );
    }

    #[test]
    fn outline_metadata_requires_consistent_root_ends() {
        let root = OutlineEntrySnapshot {
            object: PdfObjId(4),
            action: PdfObjId(1),
            title: PdfObjId(5),
            count: 1,
            parent: None,
            prev: None,
            next: None,
            first: Some(PdfObjId(8)),
            last: Some(PdfObjId(8)),
            attr: None,
        };
        let child = OutlineEntrySnapshot {
            object: PdfObjId(8),
            action: PdfObjId(6),
            title: PdfObjId(9),
            count: 0,
            parent: Some(PdfObjId(4)),
            prev: None,
            next: None,
            first: None,
            last: None,
            attr: None,
        };
        let entries = vec![root.clone(), child.clone()];
        assert!(check_meta_outline_links(
            &entries,
            Some(PdfObjId(4)),
            Some(PdfObjId(4)),
            None
        )
        .is_empty());
        assert!(check_meta_outline_links(
            &entries,
            Some(PdfObjId(8)),
            Some(PdfObjId(4)),
            None
        )
        .iter()
        .any(|failure| format!("{failure}").contains("root chain")));
        assert!(check_meta_outline_links(
            &[root, child],
            Some(PdfObjId(4)),
            Some(PdfObjId(4)),
            Some(PdfObjId(99))
        )
        .iter()
        .any(|failure| format!("{failure}").contains("outside the outline")));
    }

    #[test]
    fn outline_forest_requires_all_entries_to_reach_a_root() {
        let leaf = |id| OutlineEntrySnapshot {
            object: PdfObjId(id), action: PdfObjId(100 + id),
            title: PdfObjId(200 + id), count: 0, parent: None,
            prev: None, next: None, first: None, last: None, attr: None,
        };
        let root = leaf(1);
        let mut left = leaf(2);
        let mut right = leaf(3);
        left.parent = Some(right.object);
        left.first = Some(right.object);
        left.last = Some(right.object);
        left.count = -1;
        right.parent = Some(left.object);
        right.first = Some(left.object);
        right.last = Some(left.object);
        right.count = -1;
        assert!(!check_meta_outline_links(
            &[left.clone(), right.clone()], None, None, None).is_empty());
        // A valid root must not conceal a disconnected reciprocal cycle.
        assert!(check_meta_outline_links(
            &[root.clone(), left, right], Some(root.object), Some(root.object), None)
            .iter().any(|failure| format!("{failure}").contains("reach every entry")));
        // A second root and a nested child form a valid complete forest.
        let mut root2 = leaf(4);
        let mut child = leaf(5);
        let mut root = root;
        root.next = Some(root2.object);
        root2.prev = Some(root.object);
        root2.first = Some(child.object);
        root2.last = Some(child.object);
        root2.count = -1;
        child.parent = Some(root2.object);
        assert!(check_meta_outline_links(
            &[root.clone(), root2.clone(), child.clone()],
            Some(root.object), Some(root2.object), None).is_empty());
        // Sibling or ancestry loops and duplicate traversal must terminate.
        root2.next = Some(root.object);
        assert!(!check_meta_outline_links(
            &[root.clone(), root2.clone(), child.clone()],
            Some(root.object), Some(root2.object), None).is_empty());
        root2.next = None;
        child.first = Some(root2.object);
        child.last = Some(root2.object);
        assert!(check_meta_outline_links(
            &[root.clone(), root2.clone(), child],
            Some(root.object), Some(root2.object), None)
            .iter().any(|failure| format!("{failure}").contains("cycles")));
    }

}
