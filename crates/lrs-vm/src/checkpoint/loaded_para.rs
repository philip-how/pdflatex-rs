//! Private V9 loaded-format profile: an already-executed open paragraph on
//! top of the reviewed V8 one-main-auxiliary second-pass contract.
//!
//! This is a new capsule family, not a relaxation of V2/V3/V6/V7/V8.  The old
//! stable-vertical profiles still call their unchanged `check_loaded_state`
//! and therefore continue to refuse this horizontal shape.  V9 accepts only
//! the measured memoir pre-first-shipout shape:
//!
//! * the current list is one open positive-horizontal paragraph with a
//!   non-empty head/tail;
//! * exactly one saved positive-vertical parent contribution list exists and
//!   it is empty;
//! * no group/conditional/alignment/math/scanner/parameter/shipout state is
//!   live;
//! * the page builder has no material contribution and no page was shipped;
//! * every per-level `clang` is zero and every `delim_ptr` is absent.  Those
//!   two fields are serde-skipped, so this first slice deliberately refuses
//!   non-default values instead of pretending the DTO proves support.
//!
//! The V8 main-aux input baseline/owned output prefix and the V7 raw-prefix
//! edit contract are reused unchanged.  The capsule's own boundary report
//! includes the per-level semantic context and a digest of the open paragraph
//! graph, so restore revalidates the state that is actually used rather than
//! trusting an envelope boolean.

use super::loaded::{
    capture_loaded_runtime_with_aux, check_fresh_loaded_vm,
    check_fresh_prepared_resume_vm, check_loaded_input_line, check_loaded_runtime,
    loaded_aux_register, loaded_output_context, open_loaded_aux_append,
    rollback_loaded_resume, validate_aux, validate_loaded_format_identity,
    AuxInputBaseline, AuxStreamIdentity, FileIdentity,
};
use super::loaded_aux::{
    capture_main_aux_baseline, validate_aux_baseline, validate_capture_receipts,
    validate_resume_receipts,
};
use super::loaded_edit::{
    capture_prefix, validate_edit_source, validate_non_main_history,
    validate_profile_host, validate_restored_edit_history,
};
use super::*;
use crate::cmd::{HMODE, VMODE};
use crate::eqtb::{Level, TOP_SKIP_CODE};
use crate::ids::NodeId;
use crate::nodes::{Node, PAGE_EMPTY, SemanticNest};
use crate::{InputName, LexState, State, Vm};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::io::BufWriter;
use std::path::Path;

pub(crate) const LOADED_PARA_CAPSULE_MAGIC: [u8; 8] = *b"LRSCKPT9";
pub(crate) const LOADED_PARA_CAPSULE_VERSION: u32 = 9;
pub(crate) const LOADED_PARA_PROFILE_NAME: &str =
    "loaded-format-open-paragraph-pre-first-shipout";
pub(crate) const LOADED_PARA_PROFILE_VERSION: u32 = 1;
/// The new family layers the deliberately narrow open-paragraph contract on
/// the reviewed V8 r2 second-pass main-aux input baseline and V7 edit prefix.
pub(crate) const LOADED_PARA_ENGINE_IDENTITY: &str = concat!(
    "lrs-vm/",
    env!("CARGO_PKG_VERSION"),
    "/schema-33/checkpoint-v9-loaded-format-open-paragraph-r1"
);

const LOADED_PARA_FRAME_MAGIC: &[u8; 8] = b"LRSCKFR9";
const LOADED_PARA_FRAME_HEADER_LEN: usize = 8 + 8 + 32;
const MAX_PARAGRAPH_NODES: usize = 1_000_000;
const MAX_PAGE_LIST_NODES: usize = 100_000;

/// One semantic-nest level's runtime context.  `clang` and `delim_ptr` are
/// not part of the schema-33 DTO; they are carried explicitly for the current
/// list and every saved level.  The first slice accepts only the all-default
/// shape, but the association/count is still checked on restore.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct ParagraphLevelContext {
    pub mode: i32,
    pub clang: i32,
    pub delim_present: bool,
    pub head_present: bool,
    pub tail_present: bool,
    pub prev_graf: i32,
    pub space_factor: i32,
    pub prev_depth: i32,
}

impl ParagraphLevelContext {
    fn capture(nest: &SemanticNest) -> Self {
        ParagraphLevelContext {
            mode: nest.mode,
            clang: nest.clang,
            delim_present: nest.delim_ptr.is_some(),
            head_present: nest.head.is_some(),
            tail_present: nest.tail.is_some(),
            prev_graf: nest.prev_graf,
            space_factor: nest.space_factor,
            prev_depth: nest.prev_depth,
        }
    }
}

/// V9's own boundary report.  It is not an alias or a widened boolean on the
/// V6/V8 report; the old profiles never construct or accept it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct OpenParagraphBoundaryReport {
    pub mode: i32,
    pub nest_levels: usize,
    pub current: ParagraphLevelContext,
    pub saved: Vec<ParagraphLevelContext>,
    pub input_levels: usize,
    pub file_records: usize,
    pub active_file: usize,
    pub input_index: u32,
    pub input_start: usize,
    pub input_loc: usize,
    pub input_limit: usize,
    pub input_token_len: usize,
    pub input_backed_up: bool,
    pub input_line: i32,
    pub input_first: usize,
    pub buffer_sha256: [u8; 32],
    pub file_next: usize,
    pub paragraph_nodes: usize,
    pub paragraph_digest: [u8; 32],
    pub page_contents: u8,
    pub page_head: bool,
    pub page_total: i32,
    pub total_pages: i32,
    pub cond_depth: usize,
    pub save_depth: usize,
    pub group_level: u16,
    pub interaction: u8,
}

impl std::fmt::Display for OpenParagraphBoundaryReport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "mode={} nest_levels={} paragraph_nodes={} paragraph_digest={} \
             page_contents={} page_head={} page_total={} total_pages={} \
             input_levels={} file_records={} active_file={} input_line={} \
             cond_depth={} save_depth={} group_level={}",
            self.mode,
            self.nest_levels,
            self.paragraph_nodes,
            hex(&self.paragraph_digest),
            self.page_contents,
            self.page_head,
            self.page_total,
            self.total_pages,
            self.input_levels,
            self.file_records,
            self.active_file,
            self.input_line,
            self.cond_depth,
            self.save_depth,
            self.group_level,
        )
    }
}

#[derive(Serialize, Deserialize)]
pub(crate) struct LoadedParaCapsule {
    pub magic: [u8; 8],
    pub version: u32,
    pub engine: String,
    pub profile: String,
    pub profile_version: u32,
    pub output_dir: String,
    pub job_name: String,
    pub boundary: OpenParagraphBoundaryReport,
    pub source: SourceIdentity,
    pub prefix: EditPrefixIdentity,
    pub file_history: Vec<FileIdentity>,
    pub aux_input: AuxInputBaseline,
    pub raw_files: Vec<crate::RawFileObservation>,
    pub raw_phases: Vec<crate::RawFileObservationPhase>,
    pub dependencies: Vec<Dependency>,
    pub format: LoadedFormatIdentity,
    pub host: HostIdentity,
    pub log: LogIdentity,
    pub aux: AuxStreamIdentity,
    pub state: FormatState,
}

fn check_loaded_para_header(capsule: &LoadedParaCapsule) -> Result<(), CheckpointError> {
    if capsule.magic != LOADED_PARA_CAPSULE_MAGIC {
        return Err(CheckpointError::InvalidCapsule(
            "magic bytes are not LRSCKPT9".to_string(),
        ));
    }
    if capsule.version != LOADED_PARA_CAPSULE_VERSION {
        return Err(CheckpointError::UnsupportedVersion {
            expected: LOADED_PARA_CAPSULE_VERSION,
            found: capsule.version,
        });
    }
    if capsule.engine != LOADED_PARA_ENGINE_IDENTITY {
        return Err(CheckpointError::IncompatibleEngine {
            expected: LOADED_PARA_ENGINE_IDENTITY.to_string(),
            found: capsule.engine.clone(),
        });
    }
    if capsule.profile != LOADED_PARA_PROFILE_NAME
        || capsule.profile_version != LOADED_PARA_PROFILE_VERSION
    {
        return Err(CheckpointError::IncompatibleProfile {
            expected: format!(
                "{LOADED_PARA_PROFILE_NAME} v{LOADED_PARA_PROFILE_VERSION}"
            ),
            found: format!("{} v{}", capsule.profile, capsule.profile_version),
        });
    }
    Ok(())
}

pub(crate) fn encode_loaded_para(
    capsule: &LoadedParaCapsule,
) -> Result<Vec<u8>, CheckpointError> {
    let payload = bincode::serialize(capsule)
        .map_err(|error| CheckpointError::Serialize(error.to_string()))?;
    let mut bytes = Vec::with_capacity(LOADED_PARA_FRAME_HEADER_LEN + payload.len());
    bytes.extend_from_slice(LOADED_PARA_FRAME_MAGIC);
    bytes.extend_from_slice(&(payload.len() as u64).to_le_bytes());
    bytes.extend_from_slice(&sha256(&payload));
    bytes.extend_from_slice(&payload);
    Ok(bytes)
}

pub(crate) fn decode_loaded_para(bytes: &[u8]) -> Result<LoadedParaCapsule, CheckpointError> {
    if bytes.len() < LOADED_PARA_FRAME_HEADER_LEN || &bytes[..8] != LOADED_PARA_FRAME_MAGIC {
        return Err(CheckpointError::InvalidCapsule(
            "invalid V9 loaded-paragraph capsule framing".to_string(),
        ));
    }
    let len = u64::from_le_bytes(bytes[8..16].try_into().expect("fixed frame length"));
    let payload = &bytes[LOADED_PARA_FRAME_HEADER_LEN..];
    if len != payload.len() as u64 || bytes[16..48] != sha256(payload) {
        return Err(CheckpointError::InvalidCapsule(
            "loaded-paragraph capsule integrity check failed".to_string(),
        ));
    }
    bincode::deserialize(payload)
        .map_err(|error| CheckpointError::InvalidCapsule(error.to_string()))
}

pub(crate) fn write_loaded_para_capsule(
    path: &Path,
    capsule: &LoadedParaCapsule,
) -> Result<usize, CheckpointError> {
    let bytes = encode_loaded_para(capsule)?;
    std::fs::write(path, &bytes).map_err(|error| CheckpointError::io(path, error))?;
    Ok(bytes.len())
}

fn capture_refusal(
    category: fn(String) -> BoundaryViolation,
    detail: impl Into<String>,
) -> CheckpointError {
    CheckpointError::UnsupportedBoundary(vec![category(detail.into())])
}

/// The open paragraph graph: every node reachable from the current head is
/// included once (top list plus every child list the node kinds can carry).
/// This is a structural shape digest, not a fixture dimension; restore must
/// reproduce it exactly.
fn paragraph_digest(state: &State) -> Result<(usize, [u8; 32]), String> {
    let Some(head) = state.cur_list.head else {
        return Err("open paragraph has no head".to_string());
    };
    let Some(tail) = state.cur_list.tail else {
        return Err("open paragraph has no tail".to_string());
    };
    let mut hasher = Sha256::new();
    let mut pending = vec![head];
    let mut visited = std::collections::HashSet::new();
    let mut count = 0usize;
    while let Some(start) = pending.pop() {
        let mut cursor = Some(start);
        while let Some(id) = cursor {
            if !visited.insert(id) {
                return Err(format!("node {id:?} is reachable more than once"));
            }
            let Some(node) = state.nodes.get(id) else {
                return Err(format!("node {id:?} is missing"));
            };
            count += 1;
            if count > MAX_PARAGRAPH_NODES {
                return Err("open paragraph graph exceeds the bounded node count".to_string());
            }
            let debug = format!("{node:?}");
            hasher.update((id.0 as u64).to_le_bytes());
            hasher.update((debug.len() as u64).to_le_bytes());
            hasher.update(debug.as_bytes());
            let mut children: Vec<NodeId> = Vec::new();
            match node {
                Node::HList(box_node) | Node::VList(box_node) => {
                    children.extend(box_node.list);
                }
                Node::Ins { list, .. }
                | Node::Adjust(list)
                | Node::Ligature { list, .. }
                | Node::Glue { leader: list, .. } => children.extend(list.iter()),
                Node::Disc {
                    pre_break,
                    post_break,
                    ..
                } => {
                    children.extend(pre_break.iter());
                    children.extend(post_break.iter());
                }
                Node::Choice {
                    display,
                    text,
                    script,
                    script_script,
                } => {
                    children.extend(display.iter());
                    children.extend(text.iter());
                    children.extend(script.iter());
                    children.extend(script_script.iter());
                }
                _ => {}
            }
            pending.extend(children);
            cursor = state.nodes.link(id);
        }
    }
    if !visited.contains(&tail) {
        return Err("open paragraph tail is not reachable from its head".to_string());
    }
    if state.nodes.link(tail).is_some() {
        return Err("open paragraph tail has a successor".to_string());
    }
    Ok((count, hasher.finalize().into()))
}

/// No already-typeset paragraph/box contribution may be waiting in the page
/// builder.  The measured empty page may hold at most top-skip-style
/// glue/kern/penalty bookkeeping; any box, character, rule or ligature is a
/// page contribution and is refused.
fn page_list_has_material(state: &State) -> Result<bool, String> {
    let mut cursor = state.page_head;
    let mut steps = 0usize;
    while let Some(id) = cursor {
        let Some(node) = state.nodes.get(id) else {
            return Err(format!("page node {id:?} is missing"));
        };
        if matches!(
            node,
            Node::HList(_)
                | Node::VList(_)
                | Node::Rule { .. }
                | Node::Char { .. }
                | Node::Ligature { .. }
        ) {
            return Ok(true);
        }
        cursor = state.nodes.link(id);
        steps += 1;
        if steps > MAX_PAGE_LIST_NODES {
            return Err("page list exceeds the bounded node count".to_string());
        }
    }
    Ok(false)
}

fn check_semantic_context(nest: &SemanticNest, kind: &str) -> Vec<BoundaryViolation> {
    let mut failures = Vec::new();
    if nest.clang != 0 {
        failures.push(BoundaryViolation::Mode(format!(
            "{kind} clang {} is non-zero; the V9 first slice refuses nested-language state",
            nest.clang
        )));
    }
    if nest.delim_ptr.is_some() {
        failures.push(BoundaryViolation::Mode(format!(
            "{kind} delim_ptr is live; the V9 first slice refuses open math-group state"
        )));
    }
    if nest.incompleat_noad.is_some() {
        failures.push(BoundaryViolation::Mode(format!(
            "{kind} has an incompleat math noad"
        )));
    }
    if nest.math_target.is_some() {
        failures.push(BoundaryViolation::Mode(format!(
            "{kind} has a live math target"
        )));
    }
    failures
}

/// The exact narrow positive-horizontal shape.  The unchanged V6/V7/V8
/// `check_loaded_state` deliberately does not call this.
fn check_open_paragraph_state(
    state: &State,
    format: &LoadedFormatIdentity,
) -> Vec<BoundaryViolation> {
    let mut failures = Vec::new();
    if state.mode != HMODE {
        failures.push(BoundaryViolation::Mode(format!(
            "mode {} is not positive horizontal",
            state.mode
        )));
    }
    if state.nest.len() != 1 {
        failures.push(BoundaryViolation::Mode(format!(
            "nest has {} saved levels, expected exactly one empty vertical parent",
            state.nest.len()
        )));
    }
    for (index, nest) in state.nest.iter().enumerate() {
        if nest.mode != VMODE {
            failures.push(BoundaryViolation::Mode(format!(
                "saved nest level {index} mode {} is not positive vertical",
                nest.mode
            )));
        }
        if nest.head.is_some() || nest.tail.is_some() {
            failures.push(BoundaryViolation::Mode(format!(
                "saved nest level {index} is not an empty contribution list"
            )));
        }
        failures.extend(check_semantic_context(nest, &format!("saved nest level {index}")));
    }
    if state.cur_list.mode != HMODE {
        failures.push(BoundaryViolation::Mode(format!(
            "current list mode {} is not positive horizontal",
            state.cur_list.mode
        )));
    }
    if state.cur_list.head.is_none() || state.cur_list.tail.is_none() {
        failures.push(BoundaryViolation::Mode(
            "open paragraph does not have a non-empty head/tail".to_string(),
        ));
    }
    failures.extend(check_semantic_context(&state.cur_list, "current list"));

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
            if top.backed_up_token.is_some() {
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
    if state.page_contents != PAGE_EMPTY {
        failures.push(BoundaryViolation::Page(format!(
            "page builder is not empty (page_contents={})",
            state.page_contents
        )));
    }
    if state.page_head.is_none() {
        failures.push(BoundaryViolation::Page(
            "the empty page builder has no initialized page head".to_string(),
        ));
    }
    match page_list_has_material(state) {
        Ok(true) => failures.push(BoundaryViolation::Page(
            "the page builder already holds a typeset paragraph/box contribution".to_string(),
        )),
        Ok(false) => {}
        Err(detail) => failures.push(BoundaryViolation::Page(detail)),
    }
    let topskip = state.eqtb.glue_par(TOP_SKIP_CODE).width;
    if state.page_total != 0 && state.page_total != topskip {
        failures.push(BoundaryViolation::Page(format!(
            "empty page total {} is neither zero nor \\topskip {}",
            state.page_total, topskip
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
    if state.eqtb.int_par(crate::eqtb::PDF_OUTPUT_CODE) != 1 {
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

fn check_paragraph_payloads(state: &State) -> Vec<BoundaryViolation> {
    let mut failures = Vec::new();
    // Check the actual State at both capture and restore. A pristine fresh
    // Vm only proves that the destination runtime is unused, not that the
    // capsule's persistent PDF tables are within this profile.
    if !state.pdf_objects.runtime_is_empty() {
        failures.push(BoundaryViolation::Pdf(
            "PDF object runtime is not empty".to_string(),
        ));
    }
    if !state.pdf_images.is_empty()
        || state.pdf_images.count() != 0
        || state.pdf_images.last() != 0
    {
        failures.push(BoundaryViolation::Pdf(
            "PDF image table or counters are not empty".to_string(),
        ));
    }
    if !state.pdf_image_data.is_empty() {
        failures.push(BoundaryViolation::Pdf(
            "decoded PDF image bytes are not empty".to_string(),
        ));
    }
    if !state.pdf_imports.is_empty() {
        failures.push(BoundaryViolation::Pdf(
            "included PDF source cache is not empty".to_string(),
        ));
    }
    let mut pdf_whatsits = 0usize;
    for (_, node) in state.nodes.live_nodes() {
        if matches!(node, Node::Whatsit(crate::nodes::Whatsit::Pdf(_))) {
            pdf_whatsits += 1;
        }
    }
    if pdf_whatsits != 0 {
        failures.push(BoundaryViolation::Pdf(format!(
            "{pdf_whatsits} pending PDF whatsit nodes exist; their annot/link/dest geometry \
             is not part of the schema-33 payload"
        )));
    }
    failures
}

fn open_paragraph_boundary_report(
    state: &State,
    paragraph_nodes: usize,
    paragraph_digest: [u8; 32],
) -> OpenParagraphBoundaryReport {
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
                InputName::File(file) => *file,
                _ => usize::MAX,
            },
            top.index,
            top.start,
            top.loc,
            top.limit,
            top.token_list_len(),
            top.backed_up_token.is_some(),
            top.line,
        ),
        None => (usize::MAX, 0, 0, 0, 0, 0, false, 0),
    };
    OpenParagraphBoundaryReport {
        mode: state.mode,
        nest_levels: state.nest.len(),
        current: ParagraphLevelContext::capture(&state.cur_list),
        saved: state.nest.iter().map(ParagraphLevelContext::capture).collect(),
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
        paragraph_nodes,
        paragraph_digest,
        page_contents: state.page_contents,
        page_head: state.page_head.is_some(),
        page_total: state.page_total,
        total_pages: state.total_pages,
        cond_depth: state.cond.depth(),
        save_depth: state.eqtb.save_stack.len(),
        group_level: state.eqtb.cur_level.get(),
        interaction: state.interaction,
    }
}

fn validate_loaded_para_boundary(
    vm: &Vm,
    format: &LoadedFormatIdentity,
) -> Result<OpenParagraphBoundaryReport, CheckpointError> {
    let mut failures = check_open_paragraph_state(&vm.state, format);
    failures.extend(check_paragraph_payloads(&vm.state));
    failures.extend(check_loaded_runtime(vm, format));
    if !failures.is_empty() {
        return Err(CheckpointError::UnsupportedBoundary(failures));
    }
    let (nodes, digest) = paragraph_digest(&vm.state)
        .map_err(|detail| capture_refusal(BoundaryViolation::Input, detail))?;
    Ok(open_paragraph_boundary_report(&vm.state, nodes, digest))
}

/// Capture one V9 capsule at the live open-paragraph boundary.  State is not
/// consumed until every check, source/prefix identity, main-aux input baseline
/// and V8 runtime capture has succeeded.
pub(crate) fn capture_loaded_para(
    vm: &mut Vm,
    source_path: &Path,
) -> Result<(LoadedParaCapsule, OpenParagraphBoundaryReport), CheckpointError> {
    if !vm.tracks_loaded_checkpoints() {
        return Err(CheckpointError::TrackingDisabled);
    }
    let format = validate_loaded_format_identity(vm)?;
    let boundary = validate_loaded_para_boundary(vm, &format)?;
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
    if file_history
        .get(aux_input.file_index)
        .map(|file| file.path.as_str())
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
    // The boundary report was taken from the same live State that is about to
    // be captured; re-check it once more after the runtime helpers above so a
    // mutation performed by capture plumbing cannot slip into the capsule.
    let found = validate_loaded_para_boundary(vm, &format)?;
    if found != boundary {
        return Err(CheckpointError::InvalidCapsule(
            "live open-paragraph boundary changed during capture".to_string(),
        ));
    }
    let raw_files = vm.raw_file_observations.clone();
    let raw_phases = vm.raw_file_observation_phases.clone();
    let interaction = vm.state.interaction;
    let etex = vm.state.etex;
    let live = std::mem::replace(&mut vm.state, State::new(interaction, etex));
    let state = FormatState::capture(live);
    let capsule = LoadedParaCapsule {
        magic: LOADED_PARA_CAPSULE_MAGIC,
        version: LOADED_PARA_CAPSULE_VERSION,
        engine: LOADED_PARA_ENGINE_IDENTITY.to_string(),
        profile: LOADED_PARA_PROFILE_NAME.to_string(),
        profile_version: LOADED_PARA_PROFILE_VERSION,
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

/// Restore the DTO, install the explicitly captured per-level runtime context,
/// and revalidate the resulting State before any log/aux handle is published.
fn restore_loaded_para_state(
    state: FormatState,
    boundary: &OpenParagraphBoundaryReport,
    format: &LoadedFormatIdentity,
    aux: &AuxStreamIdentity,
) -> Result<State, CheckpointError> {
    if boundary.current.mode != HMODE
        || boundary.current.clang != 0
        || boundary.current.delim_present
        || !boundary.current.head_present
        || !boundary.current.tail_present
    {
        return Err(CheckpointError::InvalidCapsule(
            "captured current semantic context is not the supported open paragraph".to_string(),
        ));
    }
    // Refuse forbidden serialized tables before generic format restore can
    // reopen image paths. Counters alone are also outside the empty profile.
    // Ordinary .lfmt restoration and older checkpoint families are unchanged.
    let mut failures = Vec::new();
    if state.pdf_objects != crate::pdf::object::PdfObjectTable::default() {
        failures.push(BoundaryViolation::Pdf(
            "capsule PDF object table is not empty".to_string(),
        ));
    }
    if state.pdf_images != crate::pdf::image::ImageTable::default() {
        failures.push(BoundaryViolation::Pdf(
            "capsule PDF image table is not empty".to_string(),
        ));
    }
    if !failures.is_empty() {
        return Err(CheckpointError::UnsupportedBoundary(failures));
    }
    let mut restored = state.restore().map_err(CheckpointError::Restore)?;
    crate::dump::validate_font_param_tables(&restored)
        .map_err(|error| CheckpointError::Restore(format!("persistent font tables: {error}")))?;
    if restored.nest.len() + 1 != boundary.saved.len() + 1
        || restored.nest.len() != boundary.nest_levels
    {
        return Err(CheckpointError::InvalidCapsule(format!(
            "captured {} saved semantic levels, restored {}",
            boundary.saved.len(),
            restored.nest.len()
        )));
    }
    if boundary.saved.iter().any(|level| {
        level.mode != VMODE
            || level.clang != 0
            || level.delim_present
            || level.head_present
            || level.tail_present
    }) {
        return Err(CheckpointError::InvalidCapsule(
            "captured saved semantic context is not one empty vertical parent".to_string(),
        ));
    }
    restored.cur_list.clang = boundary.current.clang;
    restored.cur_list.delim_ptr = None;
    for (nest, level) in restored.nest.iter_mut().zip(&boundary.saved) {
        nest.clang = level.clang;
        nest.delim_ptr = None;
    }
    // Explicit association of every saved context with the restored level,
    // including the serialized fields that are not serde-skipped.
    if ParagraphLevelContext::capture(&restored.cur_list) != boundary.current {
        return Err(CheckpointError::InvalidCapsule(
            "restored current semantic context differs from the capsule".to_string(),
        ));
    }
    for (index, (nest, level)) in restored.nest.iter().zip(&boundary.saved).enumerate() {
        if &ParagraphLevelContext::capture(nest) != level {
            return Err(CheckpointError::InvalidCapsule(format!(
                "restored saved semantic context {index} differs from the capsule"
            )));
        }
    }
    let mut failures = check_open_paragraph_state(&restored, format);
    failures.extend(check_paragraph_payloads(&restored));
    if !failures.is_empty() {
        return Err(CheckpointError::UnsupportedBoundary(failures));
    }
    let (nodes, digest) = paragraph_digest(&restored).map_err(|detail| {
        CheckpointError::InvalidCapsule(format!("restored open paragraph graph: {detail}"))
    })?;
    let found = open_paragraph_boundary_report(&restored, nodes, digest);
    if &found != boundary {
        return Err(CheckpointError::InvalidCapsule(
            "restored open-paragraph boundary report differs from the capsule".to_string(),
        ));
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

pub(crate) fn resume_loaded_para_and_finish(
    vm: &mut Vm,
    capsule: LoadedParaCapsule,
    source_path: &Path,
) -> Result<ResumeOutcome, CheckpointError> {
    resume_loaded_para_body(vm, capsule, source_path, None)
}

pub(crate) fn resume_loaded_para_from_fresh_format(
    vm: &mut Vm,
    capsule: LoadedParaCapsule,
    source_path: &Path,
) -> Result<ResumeOutcome, CheckpointError> {
    check_loaded_para_header(&capsule)?;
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
    resume_loaded_para_body(vm, capsule, source_path, Some(prepared))
}

fn resume_loaded_para_body(
    vm: &mut Vm,
    capsule: LoadedParaCapsule,
    source_path: &Path,
    prepared: Option<crate::dump::ResumeFormatPreparation>,
) -> Result<ResumeOutcome, CheckpointError> {
    check_loaded_para_header(&capsule)?;
    let LoadedParaCapsule {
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
    let aux_path = validate_aux(&aux, &out_dir, &job_name)?;
    validate_resume_receipts(vm, &raw_files, &raw_phases, &aux_input)?;

    let mut restored = restore_loaded_para_state(state, &boundary, &format, &aux)?;
    validate_restored_edit_history(
        &restored,
        &file_history,
        &prefix,
        &current_lines,
        source_path,
    )?;
    let next = prefix.next_line as usize;
    restored.files[0].lines.truncate(next);
    restored.files[0].lines.extend_from_slice(&current_lines[next..]);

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
            nest_levels: boundary.nest_levels,
            input_levels: boundary.input_levels,
            file_records: boundary.file_records,
            page_contents: boundary.page_contents,
            page_head: boundary.page_head,
            total_pages: boundary.total_pages,
            cur_list_empty: false,
            clang: boundary.current.clang,
            cond_depth: boundary.cond_depth,
            save_depth: boundary.save_depth,
            group_level: boundary.group_level,
        },
    })
}

/// Narrow shared helper retained for the V9 test/probe path: load the exact
/// format and validate the open-paragraph boundary without consuming State.
pub(crate) fn validate_loaded_para_capture(
    vm: &Vm,
) -> Result<(LoadedFormatIdentity, OpenParagraphBoundaryReport), CheckpointError> {
    let format = validate_loaded_format_identity(vm)?;
    let boundary = validate_loaded_para_boundary(vm, &format)?;
    Ok((format, boundary))
}

#[cfg(test)]
mod payload_tests {
    use super::*;

    // The same State-only validator is called on capture and on the State
    // restored from a capsule; a pristine placeholder VM cannot stand in for it.
    #[test]
    fn paragraph_payloads_reject_pdf_stores_and_caches() {
        let mut state = State::new(3, true);
        assert!(check_paragraph_payloads(&state).is_empty());
        state.pdf_objects.reserve_raw();
        assert!(check_paragraph_payloads(&state).iter().any(|f|
            matches!(f, BoundaryViolation::Pdf(s) if s.contains("object runtime"))));

        let mut state = State::new(3, true);
        state.pdf_images.set_last(1);
        assert!(check_paragraph_payloads(&state).iter().any(|f|
            matches!(f, BoundaryViolation::Pdf(s) if s.contains("image table"))));

        let mut state = State::new(3, true);
        state.pdf_image_data.insert(0, vec![1, 2, 3]);
        assert!(check_paragraph_payloads(&state).iter().any(|f|
            matches!(f, BoundaryViolation::Pdf(s) if s.contains("image bytes"))));

        let mut state = State::new(3, true);
        let source = crate::pdf::import::SourceDocument {
            doc: lopdf::Document::new(), map: Default::default(),
            queue: Vec::new(), written: Default::default(),
        };
        state.pdf_imports = crate::pdf::import::SourceCache::from_loaded(vec![
            (b"test.pdf".to_vec(), None, source),
        ]);
        assert!(check_paragraph_payloads(&state).iter().any(|f|
            matches!(f, BoundaryViolation::Pdf(s) if s.contains("included PDF source"))));
    }
}
