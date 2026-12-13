//! Private loaded-format pre-first-shipout PDF-shell checkpoint profile.
//!
//! This is a separate, versioned crate-private capsule family (V10).  It is
//! not a relaxation of V2/V3/V6/V7/V8/V9, a public API, a PDF transaction or a
//! general incremental-editor feature.  It accepts exactly one unchanged
//! loaded-format LaTeX article run, one created-new main auxiliary stream,
//! a stable positive outer-vertical boundary with an unshipped first
//! paragraph, and the measured pre-first-shipout PDF runtime subset:
//!
//! * the configured [`PdfDocument`] shell (no committed pages/fonts) and both
//!   freeze flags;
//! * the runtime `ObjectStore` bodies/flags/membership around one active
//!   object stream, with no named destinations, completed streams or write-log
//!   records;
//! * the expanded catalog token list and its `openaction` target;
//! * `pdf_last_link` and the frozen [`ImageConfig`].
//!
//! Everything else that the measured boundary leaves live is an explicit
//! typed refusal.  The capsule is framed with its own magic/version/SHA-256
//! integrity check; `load_format` is never called on resume.  The ordinary
//! `.lfmt` schema and all older profiles are unchanged.

use super::loaded::{
    AuxStreamIdentity, FileIdentity, LoadedBoundaryReport, capture_loaded_runtime,
    check_fresh_loaded_vm, check_fresh_prepared_resume_vm, check_loaded_environment,
    check_loaded_runtime_common, check_loaded_state, check_raw_file_observations,
    loaded_aux_register, loaded_boundary_report, open_loaded_aux_append, rollback_loaded_resume,
    validate_aux, validate_file_history, validate_loaded_format_identity,
    validate_raw_file_receipts, validate_restored_file_history,
};
use super::*;
use crate::ids::{TokenCapture, TokenList, TokenRef, TokenResolver, TokenTable};
use crate::nodes::{Node, PdfWhatsit, Whatsit};
use crate::pdf::object::{ObjectStore, PdfObjectRuntimeTable};
use crate::pdf::{PdfDocument, PdfDocumentSnapshot, PdfObjId, PdfObjectKind};
use crate::token::TokenKind;
use serde::{Deserialize, Serialize};
use std::io::BufWriter;
use std::path::Path;

pub(crate) const LOADED_PDF_CAPSULE_MAGIC: [u8; 8] = *b"LRSCKPTA";
pub(crate) const LOADED_PDF_CAPSULE_VERSION: u32 = 10;
pub(crate) const LOADED_PDF_PROFILE_NAME: &str =
    "loaded-format-stable-vmode-latex-article-pdf-shell-oneaux";
pub(crate) const LOADED_PDF_PROFILE_VERSION: u32 = 1;
pub(crate) const LOADED_PDF_ENGINE_IDENTITY: &str = concat!(
    "lrs-vm/",
    env!("CARGO_PKG_VERSION"),
    "/schema-33/checkpoint-v10-loaded-format-pdf-shell-r1"
);

const LOADED_PDF_FRAME_MAGIC: &[u8; 8] = b"LRSCKFRA";
const LOADED_PDF_FRAME_HEADER_LEN: usize = 8 + 8 + 32;
const MAX_WHATSIT_DEPTH: usize = 64;
const MAX_WHATSIT_NODES: usize = 1_000_000;

/// Serialized form of `pdf::image::ImageConfig`.  The live struct deliberately
/// has no serde identity of its own; this DTO is private to the checkpoint
/// profile and carries all seven measured fields.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct ImageConfigSnapshot {
    pub major: i32,
    pub minor: i32,
    pub gamma: i32,
    pub image_gamma: i32,
    pub hicolor: bool,
    pub apply_gamma: bool,
    pub copy_fonts: bool,
}

impl ImageConfigSnapshot {
    pub(super) fn capture(config: &crate::pdf::image::ImageConfig) -> Self {
        ImageConfigSnapshot {
            major: config.major,
            minor: config.minor,
            gamma: config.gamma,
            image_gamma: config.image_gamma,
            hicolor: config.hicolor,
            apply_gamma: config.apply_gamma,
            copy_fonts: config.copy_fonts,
        }
    }

    pub(super) fn restore(self) -> crate::pdf::image::ImageConfig {
        crate::pdf::image::ImageConfig {
            major: self.major,
            minor: self.minor,
            gamma: self.gamma,
            image_gamma: self.image_gamma,
            hicolor: self.hicolor,
            apply_gamma: self.apply_gamma,
            copy_fonts: self.copy_fonts,
        }
    }
}

/// Complete accepted PDF runtime beside `FormatState`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct LoadedPdfShell {
    pub doc: PdfDocumentSnapshot,
    pub objects: PdfObjectRuntimeTable,
    /// Expanded catalog token list in the capsule's own `pdf_tokens` table.
    pub catalog: Option<TokenRef>,
    pub openaction: Option<PdfObjId>,
    pub last_link: i32,
    pub image_config: Option<ImageConfigSnapshot>,
    /// Canonical digest of this runtime and its token table.
    pub digest: [u8; 32],
}

/// V10 envelope.  The inner `state` is the unchanged schema-33 DTO; the
/// envelope carries the loaded-format/aux/file/history/raw-receipt provenance
/// and the PDF runtime that the DTO cannot represent.
#[derive(Serialize, Deserialize)]
pub(crate) struct LoadedPdfCapsule {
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
    pub dependencies: Vec<Dependency>,
    pub format: LoadedFormatIdentity,
    pub host: HostIdentity,
    pub log: LogIdentity,
    pub aux: AuxStreamIdentity,
    pub pdf: LoadedPdfShell,
    pub pdf_tokens: TokenTable,
    pub state: FormatState,
}

fn pdf_shell_digest(
    doc: &PdfDocumentSnapshot,
    objects: &PdfObjectRuntimeTable,
    catalog: Option<TokenRef>,
    openaction: Option<PdfObjId>,
    last_link: i32,
    image_config: Option<&ImageConfigSnapshot>,
    tokens: &TokenTable,
) -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update(b"lrs-vm/v10/pdf-shell\0");
    hasher.update(bincode::serialize(doc).expect("PDF document snapshot serializes"));
    hasher.update(bincode::serialize(objects).expect("PDF object runtime serializes"));
    hasher.update(bincode::serialize(tokens).expect("PDF token table serializes"));
    hasher.update(
        catalog
            .map(|reference| reference.index() as u64)
            .unwrap_or(u64::MAX)
            .to_le_bytes(),
    );
    hasher.update(openaction.map(|id| id.0).unwrap_or(u32::MAX).to_le_bytes());
    hasher.update(last_link.to_le_bytes());
    match image_config {
        None => hasher.update([0]),
        Some(config) => {
            hasher.update([1]);
            hasher.update(bincode::serialize(config).expect("image config serializes"));
        }
    }
    hasher.finalize().into()
}

#[cfg(test)]
pub(crate) fn refresh_pdf_shell_digest(capsule: &mut LoadedPdfCapsule) {
    capsule.pdf.digest = pdf_shell_digest(
        &capsule.pdf.doc,
        &capsule.pdf.objects,
        capsule.pdf.catalog,
        capsule.pdf.openaction,
        capsule.pdf.last_link,
        capsule.pdf.image_config.as_ref(),
        &capsule.pdf_tokens,
    );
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

fn check_token_table(
    tokens: &TokenTable,
    catalog: Option<TokenRef>,
    eqtb: &crate::eqtb::Eqtb,
) -> Vec<BoundaryViolation> {
    let mut failures = Vec::new();
    match catalog {
        Some(reference) => {
            if tokens.len() != 1 || reference.index() != 0 {
                failures.push(BoundaryViolation::Pdf(format!(
                    "catalog token reference {} is not the single owned token list (table has {})",
                    reference.index(),
                    tokens.len()
                )));
            }
        }
        None if !tokens.is_empty() => failures.push(BoundaryViolation::Pdf(format!(
            "capsule carries {} token lists without a catalog owner",
            tokens.len()
        ))),
        None => {}
    }
    for index in 0..tokens.len() {
        let Some(list) = tokens.get(index) else {
            continue;
        };
        for token in list.as_slice() {
            if let TokenKind::Cs(cs) = token.kind() {
                if eqtb.name(cs).is_none() {
                    failures.push(BoundaryViolation::Pdf(format!(
                        "catalog token list {index} names control sequence {} outside the \
                         restored eqtb",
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

/// Audit every PDF-owned token list, including retained boxes and raw object
/// definitions. The catalog has its separate table; State PDF owners must
/// also be associated with names in the actual restored interpreter.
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
                        "State PDF token list {index} names control sequence {} outside the restored eqtb",
                        cs.0
                    )));
                }
            }
        }
    }
    failures
}

fn check_start_link_geometry(
    object: PdfObjId,
    width: i32,
    height: i32,
    depth: i32,
    geometry: &crate::pdf::link::PdfMarkGeometry,
    kind: &str,
) -> Option<BoundaryViolation> {
    if geometry.words != [width, height, depth, 0] {
        return Some(BoundaryViolation::Pdf(format!(
            "{kind} object {} geometry {:?} is not its scan-time dimensions ({width},{height},{depth})",
            object.0, geometry.words
        )));
    }
    None
}

/// Walk the unshipped page list in document order and validate every PDF
/// whatsit against the persistent object kind and runtime state.  Also returns
/// the last `StartLink` object in that order for `pdf_last_link` validation.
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
    // This profile supports pending PDF nodes only in the unshipped page.
    // Box registers and other retained roots are not silently outside its
    // validation boundary. Ordinary non-PDF boxes remain supported.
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
                } => {
                    if let Some(failure) = check_start_link_geometry(
                        *object,
                        *width,
                        *height,
                        *depth,
                        geometry,
                        "StartLink",
                    ) {
                        failures.push(failure);
                    }
                    if objects.persistent_kind(*object) != Some(PdfObjectKind::Other) {
                        failures.push(BoundaryViolation::Pdf(format!(
                            "StartLink node {} points at object {} without a persistent Other slot",
                            id.0, object.0
                        )));
                    } else if objects.object_used(*object) || objects.has_body(*object) {
                        failures.push(BoundaryViolation::Pdf(format!(
                            "StartLink object {} already has a written runtime body",
                            object.0
                        )));
                    }
                    *last_start_link = Some(*object);
                }
                PdfWhatsit::Annot {
                    object,
                    width,
                    height,
                    depth,
                    geometry,
                    ..
                } => {
                    if let Some(failure) = check_start_link_geometry(
                        *object, *width, *height, *depth, geometry, "Annot",
                    ) {
                        failures.push(failure);
                    }
                    if objects.persistent_kind(*object) != Some(PdfObjectKind::Other) {
                        failures.push(BoundaryViolation::Pdf(format!(
                            "Annot node {} points at object {} without a persistent Other slot",
                            id.0, object.0
                        )));
                    } else if objects.object_used(*object) || objects.has_body(*object) {
                        failures.push(BoundaryViolation::Pdf(format!(
                            "Annot object {} already has a written runtime body",
                            object.0
                        )));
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

fn check_runtime_targets(
    state: &State,
    objects: &ObjectStore,
    shell: &LoadedPdfShell,
) -> Vec<BoundaryViolation> {
    let mut failures = check_state_pdf_tokens(state, objects);
    let container = shell.objects.active_stream.as_ref().map(|stream| stream.0);
    let mut writers = std::collections::HashMap::new();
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
    if let Some(openaction) = shell.openaction {
        match objects.persistent_kind(openaction) {
            Some(PdfObjectKind::Other) => {
                if !objects.object_used(openaction) {
                    failures.push(BoundaryViolation::Pdf(format!(
                        "openaction target object {} is not written",
                        openaction.0
                    )));
                }
                if objects
                    .object_body(openaction)
                    .is_none_or(|body| body.is_empty())
                {
                    failures.push(BoundaryViolation::Pdf(format!(
                        "openaction target object {} has no action body",
                        openaction.0
                    )));
                }
            }
            Some(other) => failures.push(BoundaryViolation::Pdf(format!(
                "openaction target object {} has persistent kind {:?}",
                openaction.0, other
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
    failures
}

fn check_pdf_shell_runtime(
    vm: &Vm,
) -> Result<(LoadedPdfShell, TokenTable), Vec<BoundaryViolation>> {
    let mut failures = Vec::new();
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
    if let Err(detail) = vm.state.pdf_objects.validate_runtime_table(&objects) {
        failures.push(BoundaryViolation::Pdf(format!(
            "PDF object runtime: {detail}"
        )));
    }

    let meta = &vm.pdf_meta;
    if meta.info_toks.is_some()
        || meta.names_toks.is_some()
        || meta.trailer_toks.is_some()
        || meta.trailer_id_toks.is_some()
        || !meta.outlines.is_empty()
        || meta.first_outline.is_some()
        || meta.last_outline.is_some()
        || meta.parent_outline.is_some()
    {
        failures.push(BoundaryViolation::Pdf(
            "PdfMetadata: info/names/trailer/trailer_id/outlines/parent runtime is live"
                .to_string(),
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
    let tokens = capture.into_table();
    failures.extend(check_token_table(&tokens, catalog, &vm.state.eqtb));

    if let (Some(doc), true) = (doc.as_ref(), failures.is_empty()) {
        let shell = LoadedPdfShell {
            doc: doc.clone(),
            objects: objects.clone(),
            catalog,
            openaction: meta.catalog_openaction,
            last_link: vm.pdf_last_link,
            image_config,
            digest: [0; 32],
        };
        failures.extend(check_runtime_targets(
            &vm.state,
            &vm.state.pdf_objects,
            &shell,
        ));
    } else if let Some(openaction) = meta.catalog_openaction {
        // Even when another part of the shape failed, keep the target reason
        // visible instead of silently accepting a missing action object.
        match vm.state.pdf_objects.persistent_kind(openaction) {
            Some(PdfObjectKind::Other) => {}
            _ => failures.push(BoundaryViolation::Pdf(format!(
                "openaction target object {} is outside the persistent Other table",
                openaction.0
            ))),
        }
    }

    if !failures.is_empty() {
        return Err(failures);
    }
    let mut shell = LoadedPdfShell {
        doc: doc.expect("checked above"),
        objects,
        catalog,
        openaction: meta.catalog_openaction,
        last_link: vm.pdf_last_link,
        image_config,
        digest: [0; 32],
    };
    shell.digest = pdf_shell_digest(
        &shell.doc,
        &shell.objects,
        shell.catalog,
        shell.openaction,
        shell.last_link,
        shell.image_config.as_ref(),
        &tokens,
    );
    Ok((shell, tokens))
}

fn validate_serialized_pdf_state(state: &FormatState) -> Vec<BoundaryViolation> {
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
    let raw_slots = state
        .pdf_objects
        .slots
        .iter()
        .filter(|slot| slot.kind == PdfObjectKind::Raw)
        .count();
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
    for (index, slot) in state.pdf_objects.slots.iter().enumerate() {
        let id = index + 1;
        if slot.defined || slot.annot {
            failures.push(BoundaryViolation::Pdf(format!(
                "capsule object {id} persistent defined={} annot={} is outside the accepted subset",
                slot.defined, slot.annot
            )));
        }
        if slot.form.is_some() || slot.ximage.is_some() {
            failures.push(BoundaryViolation::Pdf(format!(
                "capsule object {id} carries a form/image definition outside the accepted subset"
            )));
        }
        if slot.raw.is_some() != (slot.kind == PdfObjectKind::Raw) {
            failures.push(BoundaryViolation::Pdf(format!(
                "capsule object {id} raw definition is inconsistent with kind {:?}",
                slot.kind
            )));
        }
        match slot.kind {
            PdfObjectKind::Raw | PdfObjectKind::Other => {
                if slot.ident.is_some() {
                    failures.push(BoundaryViolation::Pdf(format!(
                        "capsule object {id} ({:?}) has an identifier outside the accepted subset",
                        slot.kind
                    )));
                }
            }
            PdfObjectKind::Page => {
                if !matches!(
                    &slot.ident,
                    Some(crate::pdf::object::PdfObjIdentifier::Num(_))
                ) {
                    failures.push(BoundaryViolation::Pdf(format!(
                        "capsule reserved Page object {id} has no numeric identifier"
                    )));
                }
            }
            other => failures.push(BoundaryViolation::Pdf(format!(
                "capsule object {id} kind {:?} is outside the accepted subset",
                other
            ))),
        }
    }
    failures
}

fn restore_loaded_pdf_state(
    state: FormatState,
    boundary: &LoadedBoundaryReport,
    format: &LoadedFormatIdentity,
    aux: &AuxStreamIdentity,
    shell: &LoadedPdfShell,
    tokens: &TokenTable,
) -> Result<State, CheckpointError> {
    let preflight = validate_serialized_pdf_state(&state);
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
    if let Err(detail) = restored.pdf_objects.apply_runtime_table(&shell.objects) {
        failures.push(BoundaryViolation::Pdf(format!(
            "restored PDF object runtime: {detail}"
        )));
    }
    failures.extend(check_token_table(tokens, shell.catalog, &restored.eqtb));
    failures.extend(check_runtime_targets(
        &restored,
        &restored.pdf_objects,
        shell,
    ));
    let digest = pdf_shell_digest(
        &shell.doc,
        &shell.objects,
        shell.catalog,
        shell.openaction,
        shell.last_link,
        shell.image_config.as_ref(),
        tokens,
    );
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
    let register = loaded_aux_register(&restored);
    if register != Some(aux.id as i32) {
        failures.push(BoundaryViolation::Host(format!(
            "restored \\@mainaux register {register:?} does not match captured stream id {}",
            aux.id
        )));
    }
    if !failures.is_empty() {
        return Err(CheckpointError::UnsupportedBoundary(failures));
    }
    Ok(restored)
}

struct PdfShellOwners {
    doc: PdfDocument,
    catalog: Option<TokenList>,
    openaction: Option<PdfObjId>,
    last_link: i32,
    image_config: Option<crate::pdf::image::ImageConfig>,
}

/// Construct the runtime owners locally from the validated capsule.  Nothing
/// is published to the VM until both append handles have been acquired.
fn build_pdf_shell_owners(
    shell: &LoadedPdfShell,
    tokens: &TokenTable,
    job_name: &str,
) -> Result<PdfShellOwners, CheckpointError> {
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
    Ok(PdfShellOwners {
        doc,
        catalog,
        openaction: shell.openaction,
        last_link: shell.last_link,
        image_config: shell.image_config.map(ImageConfigSnapshot::restore),
    })
}

pub(crate) fn capture_loaded_pdf(
    vm: &mut Vm,
    source_path: &Path,
) -> Result<(LoadedPdfCapsule, LoadedBoundaryReport), CheckpointError> {
    if !vm.tracks_loaded_checkpoints() {
        return Err(CheckpointError::TrackingDisabled);
    }
    let format = validate_loaded_format_identity(vm)?;
    let mut failures = check_raw_file_observations(vm);
    failures.extend(check_loaded_state(&vm.state, &format));
    failures.extend(check_loaded_environment(vm, &format));
    failures.extend(check_loaded_runtime_common(vm));
    let shell_result = check_pdf_shell_runtime(vm);
    if let Err(more) = &shell_result {
        failures.extend(more.iter().cloned());
    }
    if !failures.is_empty() {
        return Err(CheckpointError::UnsupportedBoundary(failures));
    }
    let (shell, tokens) = shell_result.expect("checked above");
    let boundary = loaded_boundary_report(&vm.state);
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
    // The PDF runtime was captured from the same live State.  Revalidate it
    // after the runtime helpers flushed the auxiliary, so capture plumbing
    // cannot publish a different owner than the one that was validated.
    let (confirmed, confirmed_tokens) =
        check_pdf_shell_runtime(vm).map_err(CheckpointError::UnsupportedBoundary)?;
    if confirmed != shell || confirmed_tokens.len() != tokens.len() {
        return Err(CheckpointError::InvalidCapsule(
            "live PDF shell runtime changed during capture".to_string(),
        ));
    }
    let raw_files = vm.raw_file_observations.clone();
    let interaction = vm.state.interaction;
    let etex = vm.state.etex;
    let live = std::mem::replace(&mut vm.state, State::new(interaction, etex));
    let state = FormatState::capture(live);
    let capsule = LoadedPdfCapsule {
        magic: LOADED_PDF_CAPSULE_MAGIC,
        version: LOADED_PDF_CAPSULE_VERSION,
        engine: LOADED_PDF_ENGINE_IDENTITY.to_string(),
        profile: LOADED_PDF_PROFILE_NAME.to_string(),
        profile_version: LOADED_PDF_PROFILE_VERSION,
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
        pdf: shell,
        pdf_tokens: tokens,
        state,
    };
    Ok((capsule, boundary))
}

pub(crate) fn encode_loaded_pdf(capsule: &LoadedPdfCapsule) -> Result<Vec<u8>, CheckpointError> {
    let payload = bincode::serialize(capsule)
        .map_err(|error| CheckpointError::Serialize(error.to_string()))?;
    let mut bytes = Vec::with_capacity(LOADED_PDF_FRAME_HEADER_LEN + payload.len());
    bytes.extend_from_slice(LOADED_PDF_FRAME_MAGIC);
    bytes.extend_from_slice(&(payload.len() as u64).to_le_bytes());
    bytes.extend_from_slice(&sha256(&payload));
    bytes.extend_from_slice(&payload);
    Ok(bytes)
}

pub(crate) fn decode_loaded_pdf(bytes: &[u8]) -> Result<LoadedPdfCapsule, CheckpointError> {
    if bytes.len() < LOADED_PDF_FRAME_HEADER_LEN || &bytes[..8] != LOADED_PDF_FRAME_MAGIC {
        return Err(CheckpointError::InvalidCapsule(
            "invalid V10 loaded-format PDF-shell framing".to_string(),
        ));
    }
    let len = u64::from_le_bytes(bytes[8..16].try_into().expect("fixed frame length"));
    let payload = &bytes[LOADED_PDF_FRAME_HEADER_LEN..];
    if len != payload.len() as u64 || bytes[16..48] != sha256(payload) {
        return Err(CheckpointError::InvalidCapsule(
            "loaded-format PDF-shell capsule integrity check failed".to_string(),
        ));
    }
    bincode::deserialize(payload)
        .map_err(|error| CheckpointError::InvalidCapsule(error.to_string()))
}

pub(crate) fn write_loaded_pdf_capsule(
    path: &Path,
    capsule: &LoadedPdfCapsule,
) -> Result<usize, CheckpointError> {
    let bytes = encode_loaded_pdf(capsule)?;
    std::fs::write(path, &bytes).map_err(|error| CheckpointError::io(path, error))?;
    Ok(bytes.len())
}

fn check_loaded_pdf_header(capsule: &LoadedPdfCapsule) -> Result<(), CheckpointError> {
    if capsule.magic != LOADED_PDF_CAPSULE_MAGIC {
        return Err(CheckpointError::InvalidCapsule(
            "magic bytes are not LRSCKPTA".to_string(),
        ));
    }
    if capsule.version != LOADED_PDF_CAPSULE_VERSION {
        return Err(CheckpointError::UnsupportedVersion {
            expected: LOADED_PDF_CAPSULE_VERSION,
            found: capsule.version,
        });
    }
    if capsule.engine != LOADED_PDF_ENGINE_IDENTITY {
        return Err(CheckpointError::IncompatibleEngine {
            expected: LOADED_PDF_ENGINE_IDENTITY.to_string(),
            found: capsule.engine.clone(),
        });
    }
    if capsule.profile != LOADED_PDF_PROFILE_NAME
        || capsule.profile_version != LOADED_PDF_PROFILE_VERSION
    {
        return Err(CheckpointError::IncompatibleProfile {
            expected: format!("{LOADED_PDF_PROFILE_NAME} v{LOADED_PDF_PROFILE_VERSION}"),
            found: format!("{} v{}", capsule.profile, capsule.profile_version),
        });
    }
    Ok(())
}

pub(crate) fn resume_loaded_pdf_and_finish(
    vm: &mut Vm,
    capsule: LoadedPdfCapsule,
    source_path: &Path,
) -> Result<ResumeOutcome, CheckpointError> {
    resume_loaded_pdf_body(vm, capsule, source_path, None)
}

pub(crate) fn resume_loaded_pdf_from_fresh_format(
    vm: &mut Vm,
    capsule: LoadedPdfCapsule,
    source_path: &Path,
) -> Result<ResumeOutcome, CheckpointError> {
    check_loaded_pdf_header(&capsule)?;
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
    resume_loaded_pdf_body(vm, capsule, source_path, Some(prepared))
}

fn resume_loaded_pdf_body(
    vm: &mut Vm,
    capsule: LoadedPdfCapsule,
    source_path: &Path,
    prepared: Option<crate::dump::ResumeFormatPreparation>,
) -> Result<ResumeOutcome, CheckpointError> {
    check_loaded_pdf_header(&capsule)?;
    let LoadedPdfCapsule {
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
        pdf,
        pdf_tokens,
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
    let aux_path = validate_aux(&aux, &out_dir, &job_name)?;
    validate_raw_file_receipts(&raw_files, vm, &aux_path)?;

    let restored = restore_loaded_pdf_state(state, &boundary, &format, &aux, &pdf, &pdf_tokens)?;
    validate_restored_file_history(&restored, &file_history, source_path)?;
    let owners = build_pdf_shell_owners(&pdf, &pdf_tokens, &job_name)?;

    let log_handle = std::fs::OpenOptions::new()
        .append(true)
        .open(&log_canonical)
        .map_err(|error| CheckpointError::io(&log_canonical, error))?;
    let aux_handle =
        open_loaded_aux_append(&aux_path).map_err(|error| CheckpointError::io(&aux_path, error))?;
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
    vm.pdf_doc = Some(owners.doc);
    vm.pdf_meta.catalog_toks = owners.catalog;
    vm.pdf_meta.catalog_openaction = owners.openaction;
    vm.pdf_last_link = owners.last_link;
    vm.pdf_image_config = owners.image_config;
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

#[cfg(test)]
pub(crate) fn corrupt_first_startlink_geometry(vm: &mut Vm) -> bool {
    let mut ids = Vec::new();
    collect_page_nodes(&vm.state, vm.state.page_head, 0, &mut ids);
    for id in ids {
        if let Some(Node::Whatsit(Whatsit::Pdf(PdfWhatsit::StartLink { geometry, .. }))) =
            vm.state.nodes.get_mut(id)
        {
            geometry.words[0] = geometry.words[0].wrapping_add(1);
            return true;
        }
    }
    false
}

#[cfg(test)]
fn collect_page_nodes(
    state: &State,
    head: Option<crate::NodeId>,
    depth: usize,
    out: &mut Vec<crate::NodeId>,
) {
    if depth > MAX_WHATSIT_DEPTH {
        return;
    }
    let mut cursor = head;
    while let Some(id) = cursor {
        out.push(id);
        if let Some(node) = state.nodes.get(id) {
            match node {
                Node::HList(box_node) | Node::VList(box_node) => {
                    collect_page_nodes(state, box_node.list, depth + 1, out);
                }
                Node::Ins { list, .. }
                | Node::Ligature { list, .. }
                | Node::Glue { leader: list, .. }
                | Node::Adjust(list) => {
                    collect_page_nodes(state, *list, depth + 1, out);
                }
                Node::Disc {
                    pre_break,
                    post_break,
                    ..
                } => {
                    collect_page_nodes(state, *pre_break, depth + 1, out);
                    collect_page_nodes(state, *post_break, depth + 1, out);
                }
                Node::Choice {
                    display,
                    text,
                    script,
                    script_script,
                } => {
                    for nested in [display, text, script, script_script] {
                        collect_page_nodes(state, *nested, depth + 1, out);
                    }
                }
                _ => {}
            }
        }
        cursor = state.nodes.link(id);
    }
}

#[cfg(test)]
mod unit_tests {
    use super::*;
    use crate::ids::{CsId, TokenList};
    use crate::pdf::link::PdfMarkGeometry;
    use crate::pdf::object::PdfObjIdentifier;
    use crate::pdf::object::{
        PdfObjectRuntimeSlot, PdfObjectRuntimeTable, PdfObjectTable, PdfPersistentSlot,
    };
    use crate::token::Token;

    fn empty_state() -> State {
        State::new(3, true)
    }

    fn one_other_slot(state: &mut State) -> PdfObjId {
        state.pdf_objects.reserve(PdfObjectKind::Other)
    }

    fn runtime_table(body: Option<Vec<u8>>) -> PdfObjectRuntimeTable {
        PdfObjectRuntimeTable {
            object_stream_level: 2,
            object_streams_enabled: true,
            stream_compress_level: 9,
            dest_names: Vec::new(),
            active_stream: Some((PdfObjId(2), vec![PdfObjId(1)])),
            completed_streams: Vec::new(),
            write_log: Vec::new(),
            slots: vec![
                PdfObjectRuntimeSlot {
                    body,
                    used: true,
                    scheduled: false,
                    rejected: false,
                    os: Some((PdfObjId(2), 0, false)),
                },
                PdfObjectRuntimeSlot {
                    body: None,
                    used: false,
                    scheduled: false,
                    rejected: false,
                    os: None,
                },
            ],
        }
    }

    #[test]
    fn pdf_shell_runtime_table_checks_slot_kind_body_membership_and_action_targets() {
        let mut state = empty_state();
        one_other_slot(&mut state);
        state.pdf_objects.reserve(PdfObjectKind::Other);
        let table = runtime_table(Some(b"<< /S /URI >>".to_vec()));
        state
            .pdf_objects
            .validate_runtime_table(&table)
            .expect("measured two-slot runtime validates");

        let mut missing_body = table.clone();
        missing_body.slots[0].body = None;
        assert!(
            state
                .pdf_objects
                .validate_runtime_table(&missing_body)
                .unwrap_err()
                .contains("used without a complete body")
        );

        let mut stale_index = table.clone();
        stale_index.slots[0].os = Some((PdfObjId(2), 1, false));
        assert!(
            state
                .pdf_objects
                .validate_runtime_table(&stale_index)
                .unwrap_err()
                .contains("membership")
        );

        let mut duplicate = table.clone();
        duplicate.active_stream = Some((PdfObjId(2), vec![PdfObjId(1), PdfObjId(1)]));
        assert!(
            state
                .pdf_objects
                .validate_runtime_table(&duplicate)
                .unwrap_err()
                .contains("twice")
        );

        let mut self_container = table.clone();
        self_container.active_stream = Some((PdfObjId(1), vec![PdfObjId(1)]));
        assert!(
            state
                .pdf_objects
                .validate_runtime_table(&self_container)
                .unwrap_err()
                .contains("container")
        );

        let slot = PdfPersistentSlot {
            kind: PdfObjectKind::Dest,
            raw: None,
            form: None,
            ximage: None,
            ident: Some(PdfObjIdentifier::Num(1)),
            defined: false,
            annot: false,
        };
        let mut forbidden = PdfObjectTable::default();
        forbidden.slots.push(slot);
        assert!(
            validate_serialized_pdf_state(&{
                let mut state = empty_state();
                state.pdf_objects = crate::pdf::object::ObjectStore::from_table(
                    forbidden,
                    &TokenResolver::new(TokenCapture::new().into_table()),
                )
                .expect("empty resolver");
                FormatState::capture(state)
            })
            .iter()
            .any(|failure| format!("{failure}").contains("kind Dest"))
        );

        let mut state = empty_state();
        let action = one_other_slot(&mut state);
        state.pdf_objects.reserve(PdfObjectKind::Other);
        state.pdf_objects.apply_runtime_table(&table).unwrap();
        let shell = LoadedPdfShell {
            doc: PdfDocumentSnapshot {
                output_name: "article.pdf".to_string(),
                output_mode: 1,
                decimal_digits: 3,
                compress_level: 9,
                objcompress_level: 2,
                major_version: 1,
                minor_version: 7,
                mag: 1000,
                digits_frozen: false,
                page_settings_frozen: false,
            },
            objects: table.clone(),
            catalog: None,
            openaction: Some(action),
            last_link: 0,
            image_config: Some(ImageConfigSnapshot {
                major: 1,
                minor: 7,
                gamma: 1000,
                image_gamma: 2200,
                hicolor: true,
                apply_gamma: false,
                copy_fonts: false,
            }),
            digest: [0; 32],
        };
        let failures = check_runtime_targets(&state, &state.pdf_objects, &shell);
        assert!(failures.is_empty(), "{failures:?}");

        let mut unwritten = empty_state();
        let unwritten_action = one_other_slot(&mut unwritten);
        unwritten.pdf_objects.reserve(PdfObjectKind::Other);
        let mut unwritten_shell = shell.clone();
        unwritten_shell.openaction = Some(unwritten_action);
        let failures = check_runtime_targets(&unwritten, &unwritten.pdf_objects, &unwritten_shell);
        assert!(
            failures
                .iter()
                .any(|failure| format!("{failure}").contains("not written"))
                || failures
                    .iter()
                    .any(|failure| format!("{failure}").contains("action body"))
        );

        let mut startlink = empty_state();
        let object = startlink.pdf_objects.reserve(PdfObjectKind::Other);
        let node = startlink
            .nodes
            .alloc(Node::Whatsit(Whatsit::Pdf(PdfWhatsit::StartLink {
                object,
                width: 10,
                height: 20,
                depth: 30,
                attr: None,
                action: crate::pdf::link::PdfAction {
                    file: None,
                    new_window: 0,
                    kind: crate::pdf::link::PdfActionKind::User {
                        tokens: TokenList::default(),
                    },
                },
                geometry: PdfMarkGeometry::from_rect(crate::pdf::link::PdfRect {
                    left: 0,
                    top: 0,
                    right: 0,
                    bottom: 0,
                }),
            })));
        startlink.page_head = Some(node);
        startlink.page_contents = crate::nodes::PAGE_BOX_THERE;
        let (failures, last) = check_page_pdf_whatsits(&startlink, &startlink.pdf_objects);
        assert_eq!(last, Some(object));
        assert!(
            failures
                .iter()
                .any(|failure| format!("{failure}").contains("scan-time dimensions"))
        );
    }

    #[test]
    fn state_pdf_tokens_and_non_page_roots_are_checked() {
        let bad = TokenList::new(vec![Token::cs(CsId(10_000_000))]);
        let mut state = empty_state();
        state
            .nodes
            .alloc(Node::Whatsit(Whatsit::Pdf(PdfWhatsit::Literal {
                late: false,
                mode: crate::nodes::LiteralMode::SetOrigin,
                tokens: bad.clone(),
            })));
        assert!(
            check_state_pdf_tokens(&state, &state.pdf_objects)
                .iter()
                .any(|f| format!("{f}").contains("outside the restored eqtb"))
        );
        assert!(
            check_page_pdf_whatsits(&state, &state.pdf_objects)
                .0
                .iter()
                .any(|f| format!("{f}").contains("outside the unshipped page list"))
        );
        let mut state = empty_state();
        state.pdf_objects.add_raw(crate::pdf::object::RawObjectDef {
            stream: false,
            attr: Some(bad.clone()),
            file: false,
            data: bad,
        });
        assert!(
            check_state_pdf_tokens(&state, &state.pdf_objects)
                .iter()
                .any(|f| format!("{f}").contains("outside the restored eqtb"))
        );
    }

    #[test]
    fn pdf_shell_token_table_rejects_unknown_cs_and_unowned_lists() {
        let state = empty_state();
        let mut capture = TokenCapture::new();
        let list = TokenList::new(vec![Token::cs(CsId(10_000_000))]);
        let reference = capture.intern(&list);
        let tokens = capture.into_table();
        assert!(
            check_token_table(&tokens, Some(reference), &state.eqtb)
                .iter()
                .any(|failure| format!("{failure}").contains("outside the restored eqtb"))
        );
        assert!(check_token_table(&TokenCapture::new().into_table(), None, &state.eqtb).is_empty());
        let mut capture = TokenCapture::new();
        let _ = capture.intern(&TokenList::new(vec![Token::letter(b'x')]));
        let tokens = capture.into_table();
        assert!(!check_token_table(&tokens, None, &state.eqtb).is_empty());
    }
}
