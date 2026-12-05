//! Crate-private, opt-in one-page preview export from a live paused
//! [`CompileAttempt`].
//!
//! This exports standalone one-page PDF bytes for the last actually shipped
//! page directly from already-committed PDF page objects and only the PDF
//! finalization state needed by the existing [`PdfDocument`] / [`ObjectStore`]
//! finalizer:
//!
//! - borrows `&self` (the paused owner, `Vm`, `PdfDocument`, `GlyphToUnicode`,
//!   and empty `FontAttrStore` are never mutated or cloned as a whole);
//! - when the selected page has provably closed native-font-only typed
//!   dependencies and no pre-existing font descriptors or custom font
//!   attributes, uses a sparse conventional-xref fast path that retains only
//!   the selected page's objects and finalizes only the selected page's fonts;
//!   unsupported shapes fall back to the exact full-store PDF-only preview path;
//! - never calls `snapshot_staged_replacement`, `deep_clone_vm`, TeX replay,
//!   staging, promotion, file publication, or disk I/O;
//! - preserves pause, liveness, continuity ticket/request currency, output
//!   mode, frozen-page, and fail-closed semantic checks.

use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::eqtb::{
    PDF_COMPRESS_LEVEL_CODE, PDF_DRAFTMODE_CODE, PDF_GEN_TOUNICODE_CODE, PDF_MAJOR_VERSION_CODE,
    PDF_MINOR_VERSION_CODE, PDF_OMIT_CHARSET_CODE, PDF_OUTPUT_CODE, PDF_PAGES_ATTR_LOC,
};
use crate::pdf::PdfObjId;

use super::continuity::ContinuityError;
use super::edit::EditedInput;
use super::preview_raster::{PreviewRasterError, PreviewRasterRequest, PreviewRasterResult};
use super::preview_raster_worker::{CachedPreviewRasterBackend, PreviewRasterBackend};
use super::retention::{RetentionId, SelectionFailure, SelectionOutcome, SnapshotRetention};
use super::snapshot::{
    RunToken, RunUntil, ShippedPageTarget, SnapshotContinueError, SnapshotError,
};
use super::{AttemptPhase, CompileAttempt, Session};

/// In-memory one-page PDF preview returned by
/// [`CompileAttempt::export_last_shipped_page_preview`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PausedPagePreview {
    /// Complete standalone one-page PDF bytes for the last actually shipped page.
    pub(crate) bytes: Vec<u8>,
    /// 1-based physical page number of the exported committed page.
    pub(crate) page_number: usize,
    /// Object id of the exported committed `/Page` dictionary.
    pub(crate) page_object: PdfObjId,
    /// Object id of the exported page's `/Parent` `/Pages` dictionary.
    pub(crate) parent_object: PdfObjId,
    /// Continuity request epoch verified at export time, if continuity is enabled.
    pub(crate) continuity_request_epoch: Option<u64>,
    /// Continuity publication head verified at export time, if continuity is enabled.
    pub(crate) continuity_head: Option<u64>,
    /// Continuity checkpoint generation verified at export time, if continuity is enabled.
    pub(crate) continuity_generation: Option<u64>,
    /// Conservative whole-point extent of the engine-generated MediaBox.
    /// Custom page attributes can change the renderer's coordinate space.
    pub(super) viewport_size_bp: Option<[u32; 2]>,
}

/// Typed fail-closed refusal for paused-owner one-page preview export.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum PreviewExportError {
    /// The attempt is not paused at a safe snapshot boundary.
    NotPaused,
    /// The attempt VM is finished, fatal, or PDF-aborted.
    NotLive(&'static str),
    /// The attempt's continuity ticket, request epoch, head, generation, or
    /// verified world is no longer current.
    Continuity(ContinuityError),
    /// No committed PDF page exists to export.
    NoCommittedPage,
    /// Output mode, draft mode, PDF version, or compression settings are
    /// unsupported or inconsistent with the frozen PDF header.
    UnsupportedOutputMode(String),
    /// Page settings or committed page objects are not frozen and quiescent.
    NonFrozenPage(String),
    /// Document-level inherited `/Pages` attributes, custom `/Catalog`,
    /// `/Names`, `/Trailer`, or conflicting font attributes cannot be safely
    /// established by a one-page preview.
    UnsupportedSemantics(String),
    /// Active loaded-checkpoint tracking guard or other unsupported session state.
    Unsupported(String),
    /// The existing PDF finalizer refused to serialize the preview.
    Finalization(String),
}

impl std::fmt::Display for PreviewExportError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PreviewExportError::NotPaused => {
                write!(f, "attempt is not paused at a snapshot boundary")
            }
            PreviewExportError::NotLive(reason) => write!(f, "preview attempt not live: {reason}"),
            PreviewExportError::Continuity(error) => {
                write!(f, "preview continuity refused: {error}")
            }
            PreviewExportError::NoCommittedPage => {
                write!(f, "no committed PDF page is available to preview")
            }
            PreviewExportError::UnsupportedOutputMode(reason) => {
                write!(f, "unsupported preview output mode: {reason}")
            }
            PreviewExportError::NonFrozenPage(reason) => {
                write!(f, "preview page state is not frozen: {reason}")
            }
            PreviewExportError::UnsupportedSemantics(reason) => {
                write!(f, "unsupported preview document semantics: {reason}")
            }
            PreviewExportError::Unsupported(reason) => {
                write!(f, "preview export unsupported: {reason}")
            }
            PreviewExportError::Finalization(reason) => {
                write!(f, "preview PDF finalization failed: {reason}")
            }
        }
    }
}

impl std::error::Error for PreviewExportError {}

/// Per-phase wall timings recorded by [`preview_page_from_retention`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct RetainedPreviewTimings {
    /// Read-only pool page filter, candidate ranking, and full edit admission.
    pub(crate) select: Duration,
    /// Snapshot instantiation (`deep_clone_vm` + suffix derivation).
    pub(crate) instantiate: Duration,
    /// Paused-owner continuation to the requested shipped page.
    pub(crate) continue_to_page: Duration,
    /// Paused-owner standalone one-page PDF-only export.
    pub(crate) export: Duration,
    /// Caller-chosen raster backend execution.
    pub(crate) raster: Duration,
}

/// Result of previewing one requested shipped page from a bounded
/// [`SnapshotRetention`] pool. The live paused `owner` is returned for
/// caller-controlled tail continuation, staging, commit, or discard.
pub(crate) struct RetainedPagePreview {
    /// Pool retention id of the selected checkpoint strictly before the target page.
    pub(crate) selected_id: RetentionId,
    /// Actual shipped physical page count captured in the selected checkpoint.
    pub(crate) selected_captured_pages: i32,
    /// Standalone one-page PDF preview exported from the paused owner at the target page.
    pub(crate) preview: PausedPagePreview,
    /// Rasterized RGBA8888 frame produced by the caller-chosen raster backend.
    pub(crate) raster: PreviewRasterResult,
    /// Live paused attempt stopped at the requested shipped page.
    pub(crate) owner: CompileAttempt,
    /// Per-phase wall timings for this preview call.
    pub(crate) timings: RetainedPreviewTimings,
}

/// Result of opt-in retained-checkpoint page preview through a
/// [`CachedPreviewRasterBackend`].
///
/// Shares the immutable [`PreviewRasterResult`] via [`Arc`] so hits and misses
/// avoid cloning the full RGBA bitmap while always returning a fresh paused
/// `owner`, fresh [`PausedPagePreview`] continuity metadata, and fresh
/// [`RetainedPreviewTimings`].
pub(crate) struct CachedRetainedPagePreview {
    /// Pool retention id of the selected checkpoint strictly before the target page.
    pub(crate) selected_id: RetentionId,
    /// Actual shipped physical page count captured in the selected checkpoint.
    pub(crate) selected_captured_pages: i32,
    /// Standalone one-page PDF preview exported from the paused owner at the target page.
    pub(crate) preview: PausedPagePreview,
    /// Shared immutable RGBA8888 frame (freshly rasterized on miss, reused without
    /// cloning full RGBA bytes on hit).
    pub(crate) raster: Arc<PreviewRasterResult>,
    /// Whether `raster` was reused from the one-entry last-frame cache without
    /// running the rasterizer.
    pub(crate) raster_cache_hit: bool,
    /// Live paused attempt stopped at the requested shipped page.
    pub(crate) owner: CompileAttempt,
    /// Per-phase wall timings for this preview call.
    pub(crate) timings: RetainedPreviewTimings,
}

/// Typed fail-closed refusal for [`preview_page_from_retention`].
#[derive(Debug)]
pub(crate) enum RetainedPreviewError {
    /// No admissible retained checkpoint strictly before the requested page was selected.
    Selection(SelectionFailure),
    /// Instantiating the selected checkpoint failed.
    Instantiate(SnapshotError),
    /// Continuing the instantiated paused owner toward the requested page failed.
    Continue(SnapshotContinueError),
    /// The document finished before pausing at the requested page; no page was exported or rasterized.
    DocumentEndedBeforeTarget {
        requested_page: i32,
        actual_pages: i32,
        exit_failure: bool,
    },
    /// Continuation shipped past the requested page; exporting the last shipped page
    /// would render the wrong physical page.
    TargetPageOvershot {
        requested_page: i32,
        actual_pages: i32,
    },
    /// Paused-owner one-page PDF export failed closed.
    Export(PreviewExportError),
    /// Caller-chosen raster backend failed closed.
    Raster(PreviewRasterError),
}

impl std::fmt::Display for RetainedPreviewError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            RetainedPreviewError::Selection(failure) => {
                write!(f, "retained preview checkpoint selection failed: {:?}", failure.kind)
            }
            RetainedPreviewError::Instantiate(error) => {
                write!(f, "retained preview instantiation failed: {error}")
            }
            RetainedPreviewError::Continue(error) => {
                write!(f, "retained preview continuation failed: {error}")
            }
            RetainedPreviewError::DocumentEndedBeforeTarget {
                requested_page,
                actual_pages,
                exit_failure,
            } => write!(
                f,
                "document ended before pausing at target page {requested_page} \
                 (actual pages {actual_pages}, exit_failure={exit_failure})"
            ),
            RetainedPreviewError::TargetPageOvershot {
                requested_page,
                actual_pages,
            } => write!(
                f,
                "continuation overshot requested page {requested_page} to actual page {actual_pages}"
            ),
            RetainedPreviewError::Export(error) => {
                write!(f, "retained preview PDF export failed: {error}")
            }
            RetainedPreviewError::Raster(error) => {
                write!(f, "retained preview rasterization failed: {error}")
            }
        }
    }
}

impl std::error::Error for RetainedPreviewError {}

struct PreparedRetainedPreview {
    selected_id: RetentionId,
    selected_captured_pages: i32,
    preview: PausedPagePreview,
    owner: CompileAttempt,
    select: Duration,
    instantiate: Duration,
    continue_to_page: Duration,
    export: Duration,
}

fn prepare_retained_page_preview(
    pool: &SnapshotRetention,
    session: &Session,
    expected_run: &RunToken,
    edited: EditedInput<'_>,
    target_page: ShippedPageTarget,
) -> Result<PreparedRetainedPreview, RetainedPreviewError> {
    let t_select = Instant::now();
    let selected = match pool.select_before_page(session, expected_run, edited, target_page) {
        SelectionOutcome::Selected(selected) => selected,
        SelectionOutcome::NotSelected(failure) => {
            return Err(RetainedPreviewError::Selection(failure));
        }
    };
    let select = t_select.elapsed();
    let selected_id = selected.id.clone();
    let selected_captured_pages = selected.snapshot.shipped_pages();

    let t_instantiate = Instant::now();
    let mut owner = selected
        .instantiate()
        .map_err(RetainedPreviewError::Instantiate)?;
    let instantiate = t_instantiate.elapsed();

    let t_continue = Instant::now();
    let status = match owner
        .try_continue_until(target_page)
        .map_err(RetainedPreviewError::Continue)?
    {
        RunUntil::Paused(status) => status,
        RunUntil::Finished(status) => {
            return Err(RetainedPreviewError::DocumentEndedBeforeTarget {
                requested_page: target_page.get(),
                actual_pages: status.pages,
                exit_failure: status.exit_failure,
            });
        }
    };
    let continue_to_page = t_continue.elapsed();

    if status.pages != target_page.get() {
        return Err(RetainedPreviewError::TargetPageOvershot {
            requested_page: target_page.get(),
            actual_pages: status.pages,
        });
    }

    let t_export = Instant::now();
    let preview = owner
        .export_last_shipped_page_preview()
        .map_err(RetainedPreviewError::Export)?;
    let export = t_export.elapsed();

    if preview.page_number != target_page.get() as usize {
        return Err(RetainedPreviewError::TargetPageOvershot {
            requested_page: target_page.get(),
            actual_pages: preview.page_number as i32,
        });
    }

    Ok(PreparedRetainedPreview {
        selected_id,
        selected_captured_pages,
        preview,
        owner,
        select,
        instantiate,
        continue_to_page,
        export,
    })
}

/// Choose the latest admissible checkpoint strictly before `target_page` from
/// an existing read-only [`SnapshotRetention`] pool, instantiate it, continue
/// to that exact physical page, export a standalone one-page PDF preview, and
/// rasterize it through the caller-chosen [`PreviewRasterBackend`].
///
/// Reuses the full retention selector, edit admission, continuity/world/head/
/// generation checks, and paused-owner preview export without modifying the
/// pool, falling back to a clean compile, or committing. Returns the paused
/// owner at `target_page` so the caller controls any subsequent tail
/// continuation, staging, commit, or discard.
pub(crate) fn preview_page_from_retention(
    pool: &SnapshotRetention,
    session: &Session,
    expected_run: &RunToken,
    edited: EditedInput<'_>,
    target_page: ShippedPageTarget,
    raster_backend: &mut PreviewRasterBackend,
    raster_request: PreviewRasterRequest,
) -> Result<RetainedPagePreview, RetainedPreviewError> {
    let prepared =
        prepare_retained_page_preview(pool, session, expected_run, edited, target_page)?;

    let t_raster = Instant::now();
    let raster = raster_backend
        .rasterize_preview(&prepared.preview, raster_request)
        .map_err(RetainedPreviewError::Raster)?;
    let raster_elapsed = t_raster.elapsed();

    Ok(RetainedPagePreview {
        selected_id: prepared.selected_id,
        selected_captured_pages: prepared.selected_captured_pages,
        preview: prepared.preview,
        raster,
        owner: prepared.owner,
        timings: RetainedPreviewTimings {
            select: prepared.select,
            instantiate: prepared.instantiate,
            continue_to_page: prepared.continue_to_page,
            export: prepared.export,
            raster: raster_elapsed,
        },
    })
}

/// Opt-in retained-checkpoint page preview backed by a one-entry
/// [`CachedPreviewRasterBackend`].
///
/// Runs the exact same latest-request/readset/prefix admission, checkpoint
/// instantiation, exact physical page continuation pause, and paused-owner PDF
/// export as [`preview_page_from_retention`]. Only after all of those succeed
/// does it consult the single-entry last-frame cache owned by `raster_backend`,
/// skipping rasterizer execution when the exported one-page PDF bytes, physical
/// page, page bounds, and raster request match identically and the backend is
/// verified healthy.
pub(crate) fn preview_page_from_retention_cached(
    pool: &SnapshotRetention,
    session: &Session,
    expected_run: &RunToken,
    edited: EditedInput<'_>,
    target_page: ShippedPageTarget,
    raster_backend: &mut CachedPreviewRasterBackend,
    raster_request: PreviewRasterRequest,
) -> Result<CachedRetainedPagePreview, RetainedPreviewError> {
    let prepared =
        prepare_retained_page_preview(pool, session, expected_run, edited, target_page)?;

    let t_raster = Instant::now();
    let (raster, raster_cache_hit) = raster_backend
        .rasterize_preview(&prepared.preview, raster_request)
        .map_err(RetainedPreviewError::Raster)?;
    let raster_elapsed = t_raster.elapsed();

    Ok(CachedRetainedPagePreview {
        selected_id: prepared.selected_id,
        selected_captured_pages: prepared.selected_captured_pages,
        preview: prepared.preview,
        raster,
        raster_cache_hit,
        owner: prepared.owner,
        timings: RetainedPreviewTimings {
            select: prepared.select,
            instantiate: prepared.instantiate,
            continue_to_page: prepared.continue_to_page,
            export: prepared.export,
            raster: raster_elapsed,
        },
    })
}

impl CompileAttempt {
    /// Export standalone one-page PDF bytes for the last actually shipped page
    /// of this paused attempt, without mutating the live owner, cloning the
    /// full VM, staging, promoting, publishing, or writing files.
    pub(crate) fn export_last_shipped_page_preview(
        &self,
    ) -> Result<PausedPagePreview, PreviewExportError> {
        self.export_last_shipped_page_preview_inner(true)
    }

    /// Test-only entry point exercising the exact full-store preview path
    /// directly for parity and paired comparisons.
    #[cfg(test)]
    pub(crate) fn export_last_shipped_page_preview_exact(
        &self,
    ) -> Result<PausedPagePreview, PreviewExportError> {
        self.export_last_shipped_page_preview_inner(false)
    }

    fn export_last_shipped_page_preview_inner(
        &self,
        allow_reachable_fast_path: bool,
    ) -> Result<PausedPagePreview, PreviewExportError> {
        if self.phase != AttemptPhase::Paused || self.paused_at.is_none() {
            return Err(PreviewExportError::NotPaused);
        }
        if self.vm.loaded_checkpoint_tracking != crate::LoadedCheckpointTracking::Disabled {
            return Err(PreviewExportError::Unsupported(
                "active loaded-checkpoint tracking guards are not preview-exportable".into(),
            ));
        }
        if self.vm.done {
            return Err(PreviewExportError::NotLive("attempt VM is already done"));
        }
        if self.vm.fatal {
            return Err(PreviewExportError::NotLive("attempt VM is in a fatal state"));
        }
        if self.vm.pdf_aborted {
            return Err(PreviewExportError::NotLive("PDF output has been aborted"));
        }
        if !self.vm.pdf_form_active.is_empty() {
            return Err(PreviewExportError::NonFrozenPage(
                "active Form XObject write is in progress".into(),
            ));
        }
        if !self.vm.pdf_pending_objects.is_empty() {
            return Err(PreviewExportError::NonFrozenPage(
                "pending shipout objects have not been flushed".into(),
            ));
        }
        if !self.vm.pdf_marks.annots.is_empty()
            || !self.vm.pdf_marks.links.is_empty()
            || !self.vm.pdf_marks.dests.is_empty()
        {
            return Err(PreviewExportError::NonFrozenPage(
                "in-flight page marks have not been finalized".into(),
            ));
        }
        if self.vm.state.pdf_imports.has_pending_queue() {
            return Err(PreviewExportError::NonFrozenPage(
                "imported PDF resource queue has not been flushed".into(),
            ));
        }

        // An emitted image can refer to an object the owner will write on a
        // later page. Until preview tracks those dependencies, refuse explicit
        // color spaces, including those registered for an earlier page.
        if self.vm.state.pdf_images.has_explicit_color_space() {
            return Err(PreviewExportError::UnsupportedSemantics(
                "explicit image color-space references are unsupported by one-page preview".into(),
            ));
        }

        let (continuity_request_epoch, continuity_head, continuity_generation) =
            match &self.continuity {
                Some(ticket) => {
                    let owner = ticket.handle().borrow();
                    owner
                        .check_publication(ticket)
                        .map_err(PreviewExportError::Continuity)?;
                    let world = owner.current_world().ok_or_else(|| {
                        PreviewExportError::Continuity(ContinuityError::WorldUnavailable(
                            "continuity owner has no verified current world",
                        ))
                    })?;
                    if owner.latest_source() != Some(ticket.requested_source()) {
                        return Err(PreviewExportError::Continuity(
                            ContinuityError::SourceRequestMismatch(
                                "ticket requested source does not match latest registered source"
                                    .into(),
                            ),
                        ));
                    }
                    if let Some(bound_digest) = ticket.bound_world_digest() {
                        if bound_digest != world.world_digest() {
                            return Err(PreviewExportError::Continuity(
                                ContinuityError::StaleWorld(
                                    "ticket world digest no longer matches current continuity world"
                                        .into(),
                                ),
                            ));
                        }
                    }
                    if let (Some(declared), Some(main)) =
                        (ticket.source_sha256(), ticket.bound_main())
                    {
                        if declared != main.raw_sha256 {
                            return Err(PreviewExportError::Continuity(
                                ContinuityError::SourceRequestMismatch(
                                    "ticket source digest does not match admitted main source"
                                        .into(),
                                ),
                            ));
                        }
                    }
                    if let Some(parent) = &self.parent_revision {
                        parent.validate().map_err(|error| {
                            PreviewExportError::Unsupported(format!(
                                "invalid parent revision witness: {error:?}"
                            ))
                        })?;
                        if parent.generation != owner.generation() {
                            return Err(PreviewExportError::Continuity(
                                ContinuityError::StaleGeneration {
                                    expected: owner.generation(),
                                    actual: parent.generation,
                                },
                            ));
                        }
                    }
                    (
                        Some(owner.request_epoch()),
                        Some(owner.head()),
                        Some(owner.generation()),
                    )
                }
                None => (None, None, None),
            };

        let live_output_mode = self.vm.eqtb.int_par(PDF_OUTPUT_CODE);
        if live_output_mode <= 0 {
            return Err(PreviewExportError::UnsupportedOutputMode(format!(
                "\\pdfoutput is {live_output_mode} (non-PDF output mode)"
            )));
        }
        let live_draftmode = self.vm.eqtb.int_par(PDF_DRAFTMODE_CODE);
        if live_draftmode != 0 {
            return Err(PreviewExportError::UnsupportedOutputMode(format!(
                "\\pdfdraftmode is {live_draftmode} (draft mode unsupported)"
            )));
        }
        let doc = self
            .vm
            .pdf_doc
            .as_ref()
            .ok_or(PreviewExportError::NoCommittedPage)?;
        let fixed = doc.config();
        if fixed.output_mode <= 0 || live_output_mode != fixed.output_mode {
            return Err(PreviewExportError::UnsupportedOutputMode(format!(
                "\\pdfoutput changed from frozen {} to {}",
                fixed.output_mode, live_output_mode
            )));
        }
        let live_major = self.vm.eqtb.int_par(PDF_MAJOR_VERSION_CODE);
        let live_minor = self.vm.eqtb.int_par(PDF_MINOR_VERSION_CODE);
        if live_major != fixed.major_version || live_minor != fixed.minor_version {
            return Err(PreviewExportError::UnsupportedOutputMode(format!(
                "PDF version changed from frozen {}.{} to {}.{}",
                fixed.major_version, fixed.minor_version, live_major, live_minor
            )));
        }
        let live_compress = self.vm.eqtb.int_par(PDF_COMPRESS_LEVEL_CODE);
        if !(0..=9).contains(&live_compress) {
            return Err(PreviewExportError::UnsupportedOutputMode(format!(
                "\\pdfcompresslevel {live_compress} is outside 0..=9"
            )));
        }

        if !doc.digits_frozen() || !doc.page_settings_frozen() {
            return Err(PreviewExportError::NonFrozenPage(
                "PDF document page settings are not frozen".into(),
            ));
        }
        let page_count = doc.page_count();
        if page_count == 0 || self.vm.total_pages <= 0 {
            return Err(PreviewExportError::NoCommittedPage);
        }
        if page_count != self.vm.total_pages as usize {
            return Err(PreviewExportError::NonFrozenPage(format!(
                "committed PDF page count {page_count} disagrees with shipped page count {}",
                self.vm.total_pages
            )));
        }

        if !self.vm.eqtb.toks_par(PDF_PAGES_ATTR_LOC).is_empty() {
            return Err(PreviewExportError::UnsupportedSemantics(
                "non-empty \\pdfpagesattr inherited page attributes cannot be established by one-page preview".into(),
            ));
        }
        if self
            .vm
            .pdf_meta
            .catalog_toks
            .as_ref()
            .is_some_and(|toks| !toks.is_empty())
        {
            return Err(PreviewExportError::UnsupportedSemantics(
                "non-empty \\pdfcatalog tokens may affect page drawing semantics".into(),
            ));
        }
        if self
            .vm
            .pdf_meta
            .names_toks
            .as_ref()
            .is_some_and(|toks| !toks.is_empty())
        {
            return Err(PreviewExportError::UnsupportedSemantics(
                "non-empty \\pdfnames tokens are unsupported by one-page preview".into(),
            ));
        }
        if self
            .vm
            .pdf_meta
            .trailer_toks
            .as_ref()
            .is_some_and(|toks| !toks.is_empty())
        {
            return Err(PreviewExportError::UnsupportedSemantics(
                "non-empty \\pdftrailer tokens are unsupported by one-page preview".into(),
            ));
        }

        let selection = doc
            .last_committed_page()
            .ok_or(PreviewExportError::NoCommittedPage)?;
        if !doc.has_pages_object(selection.parent_object) {
            return Err(PreviewExportError::NonFrozenPage(format!(
                "selected page parent Pages object {} is not registered",
                selection.parent_object.0
            )));
        }

        let live_objects = &self.vm.state.pdf_objects;
        if !live_objects.object_used(selection.page_object) {
            return Err(PreviewExportError::NonFrozenPage(format!(
                "selected page object {} is not marked used",
                selection.page_object.0
            )));
        }
        let page_body = live_objects
            .object_body(selection.page_object)
            .ok_or_else(|| {
                PreviewExportError::NonFrozenPage(format!(
                    "selected page object {} body is missing",
                    selection.page_object.0
                ))
            })?;
        if live_objects.object_used(selection.parent_object)
            || live_objects.object_body(selection.parent_object).is_some()
        {
            return Err(PreviewExportError::NonFrozenPage(format!(
                "selected page parent Pages object {} is already finalized",
                selection.parent_object.0
            )));
        }

        let content_id = page_indirect_ref(page_body, b"/Contents").ok_or_else(|| {
            PreviewExportError::NonFrozenPage(
                "selected page /Contents indirect reference is missing".into(),
            )
        })?;
        if !live_objects.object_used(content_id) || live_objects.object_body(content_id).is_none() {
            return Err(PreviewExportError::NonFrozenPage(format!(
                "selected page /Contents object {} is not committed",
                content_id.0
            )));
        }
        let resources_id = page_indirect_ref(page_body, b"/Resources").ok_or_else(|| {
            PreviewExportError::NonFrozenPage(
                "selected page /Resources indirect reference is missing".into(),
            )
        })?;
        if !live_objects.object_used(resources_id)
            || live_objects.object_body(resources_id).is_none()
        {
            return Err(PreviewExportError::NonFrozenPage(format!(
                "selected page /Resources object {} is not committed",
                resources_id.0
            )));
        }
        let parent_refs = all_page_indirect_refs(page_body, b"/Parent");
        if parent_refs.as_slice() != [selection.parent_object] {
            return Err(PreviewExportError::NonFrozenPage(format!(
                "selected page /Parent references {:?} do not match expected {}",
                parent_refs, selection.parent_object.0
            )));
        }
        if !body_has_key(page_body, b"/MediaBox") {
            return Err(PreviewExportError::UnsupportedSemantics(
                "selected page dictionary has no explicit /MediaBox (inherited page box unsupported)".into(),
            ));
        }
        let viewport_size_bp = if selection.has_custom_attrs {
            None
        } else {
            generated_media_box_whole_points(page_body)
        };

        let merged_font_attrs = self
            .vm
            .merged_pdf_font_attrs_for_preview()
            .map_err(PreviewExportError::UnsupportedSemantics)?;
        let font_attrs = merged_font_attrs
            .as_ref()
            .unwrap_or(&self.vm.pdf_font_attrs);
        live_objects
            .check_no_unfilled_used_objects()
            .map_err(PreviewExportError::Finalization)?;

        let gentounicode = self.vm.eqtb.int_par(PDF_GEN_TOUNICODE_CODE) > 0;
        let omit_charset = self.vm.eqtb.int_par(PDF_OMIT_CHARSET_CODE) != 0;

        let fast_bytes = if allow_reachable_fast_path
            && selection.reachable_fonts_only
            && content_id == selection.stream_object
            && resources_id == selection.resources_object
            && self.vm.pdf_font_cache.has_no_finalization_state()
        {
            doc.finish_one_page_preview_reachable(
                &selection,
                live_objects,
                gentounicode,
                &self.vm.pdf.glyph_to_unicode,
                font_attrs,
                omit_charset,
            )
            .map_err(PreviewExportError::Finalization)?
        } else {
            None
        };

        let bytes = match fast_bytes {
            Some(bytes) => bytes,
            None => {
                let mut preview_objects = live_objects.clone_for_preview_finalization();
                preview_objects.set_stream_compress_level(live_compress);
                let mut preview_font_cache = self.vm.pdf_font_cache.clone_for_finalization();
                doc.finish_one_page_preview(
                    &selection,
                    &mut preview_objects,
                    gentounicode,
                    &self.vm.pdf.glyph_to_unicode,
                    &mut preview_font_cache,
                    font_attrs,
                    omit_charset,
                )
                .map_err(PreviewExportError::Finalization)?
            }
        };

        Ok(PausedPagePreview {
            bytes,
            page_number: selection.page_number,
            page_object: selection.page_object,
            parent_object: selection.parent_object,
            continuity_request_epoch,
            continuity_head,
            continuity_generation,
            viewport_size_bp,
        })
    }
}

/// This is only called for the generated, unrotated, zero-origin page
/// dictionary. Truncating the formatted points gives a conservative extent.
fn generated_media_box_whole_points(body: &[u8]) -> Option<[u32; 2]> {
    let line = body
        .split(|byte| *byte == b'\n')
        .find_map(|line| line.strip_prefix(b"/MediaBox [0 0 "))?;
    let line = std::str::from_utf8(line.strip_suffix(b"]")?).ok()?;
    let (width, height) = line.split_once(' ')?;
    let whole_points = |value: &str| -> Option<u32> {
        let (whole, fractional) = value.split_once('.').unwrap_or((value, ""));
        if !whole.bytes().chain(fractional.bytes()).all(|b| b.is_ascii_digit()) {
            return None;
        }
        let points = whole.parse().ok()?;
        (points > 0).then_some(points)
    };
    Some([whole_points(width)?, whole_points(height)?])
}

fn is_pdf_ws(byte: u8) -> bool {
    matches!(byte, b' ' | b'\n' | b'\r' | b'\t' | 0x00 | 0x0c)
}

fn is_pdf_delim(byte: u8) -> bool {
    matches!(
        byte,
        b'(' | b')' | b'<' | b'>' | b'[' | b']' | b'{' | b'}' | b'/' | b'%'
    )
}

fn is_key_boundary(body: &[u8], start: usize, len: usize) -> bool {
    let before_ok = start == 0 || is_pdf_ws(body[start - 1]) || is_pdf_delim(body[start - 1]);
    let after = start + len;
    let after_ok = after == body.len() || is_pdf_ws(body[after]) || is_pdf_delim(body[after]);
    before_ok && after_ok
}

fn body_has_key(body: &[u8], key: &[u8]) -> bool {
    if key.is_empty() || body.len() < key.len() {
        return false;
    }
    for start in 0..=(body.len() - key.len()) {
        if &body[start..start + key.len()] == key && is_key_boundary(body, start, key.len()) {
            return true;
        }
    }
    false
}

fn parse_indirect_ref_after(rest: &[u8]) -> Option<PdfObjId> {
    let mut i = 0;
    while i < rest.len() && is_pdf_ws(rest[i]) {
        i += 1;
    }
    let mut number = 0u32;
    let mut digits = 0usize;
    while i < rest.len() && rest[i].is_ascii_digit() {
        number = number
            .checked_mul(10)?
            .checked_add((rest[i] - b'0') as u32)?;
        digits += 1;
        i += 1;
    }
    if digits == 0 || number == 0 {
        return None;
    }
    let ws1_start = i;
    while i < rest.len() && is_pdf_ws(rest[i]) {
        i += 1;
    }
    if i == ws1_start || rest.get(i) != Some(&b'0') {
        return None;
    }
    i += 1;
    let ws2_start = i;
    while i < rest.len() && is_pdf_ws(rest[i]) {
        i += 1;
    }
    if i == ws2_start || rest.get(i) != Some(&b'R') {
        return None;
    }
    i += 1;
    if i < rest.len() && !is_pdf_ws(rest[i]) && !is_pdf_delim(rest[i]) {
        return None;
    }
    Some(PdfObjId(number))
}

fn page_indirect_ref(body: &[u8], key: &[u8]) -> Option<PdfObjId> {
    if key.is_empty() || body.len() < key.len() {
        return None;
    }
    for start in 0..=(body.len() - key.len()) {
        if &body[start..start + key.len()] == key && is_key_boundary(body, start, key.len()) {
            if let Some(id) = parse_indirect_ref_after(&body[start + key.len()..]) {
                return Some(id);
            }
        }
    }
    None
}

fn all_page_indirect_refs(body: &[u8], key: &[u8]) -> Vec<PdfObjId> {
    let mut out = Vec::new();
    if key.is_empty() || body.len() < key.len() {
        return out;
    }
    for start in 0..=(body.len() - key.len()) {
        if &body[start..start + key.len()] == key && is_key_boundary(body, start, key.len()) {
            if let Some(id) = parse_indirect_ref_after(&body[start + key.len()..]) {
                out.push(id);
            }
        }
    }
    out
}
