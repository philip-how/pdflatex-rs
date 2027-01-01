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

use crate::cmd::{
    LEFT_BRACE, LETTER, MATH_SHIFT, OTHER_CHAR, RIGHT_BRACE, SPACER, SUB_MARK, SUP_MARK, TAB_MARK,
};
use crate::eqtb::{
    PDF_COMPRESS_LEVEL_CODE, PDF_DRAFTMODE_CODE, PDF_GEN_TOUNICODE_CODE, PDF_MAJOR_VERSION_CODE,
    PDF_MINOR_VERSION_CODE, PDF_OMIT_CHARSET_CODE, PDF_OUTPUT_CODE, PDF_PAGES_ATTR_LOC,
};
use crate::ids::TokenList;
use crate::pdf::PdfObjId;
use crate::token::TokenKind;

use super::continuity::ContinuityError;
use super::edit::EditedInput;
use super::io::CommitError;
use super::preview_raster::{PreviewRasterError, PreviewRasterRequest, PreviewRasterResult};
use super::preview_raster_worker::{CachedPreviewRasterBackend, PreviewRasterBackend};
use super::retention::{
    PromoteError, RetentionId, SelectionFailure, SelectionOutcome, SnapshotRetention, StageError,
};
use super::snapshot::{
    BranchToken, RunToken, RunUntil, ShippedPageTarget, SnapshotBoundary, SnapshotContinueError,
    SnapshotError,
};
use super::{AttemptError, AttemptPhase, AttemptStatus, CommittedAttempt, CompileAttempt, Session};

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
    /// True only when the exported reachable preview page is provably strictly
    /// DeviceGray/monochrome (no color/image/form/annotation/custom resources,
    /// Type 1 fonts only, and only DeviceGray `g`/`G` literals in `[0, 1]`).
    pub(crate) monochrome_only: bool,
    /// True when the exported preview admitted viewer-only document catalog
    /// metadata (`\pdfcatalog` or `openaction`). Because a later suffix after
    /// the target page can still append drawing-affecting document semantics
    /// (such as `\pdfcatalog{/OCProperties ...}` or `\pdfpagesattr`), even
    /// `--page-only` watch runs must verify the full tail in memory before
    /// publishing this preview.
    pub(crate) requires_tail_verification: bool,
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
    /// Pool retention id of the selected checkpoint (strictly before the
    /// target page on the default route, or verified exact-target / earlier
    /// fallback on [`preview_page_from_retention_allowing_exact_target`]).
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

impl RetainedPagePreview {
    /// True when the selected checkpoint was already captured at the exported
    /// target page, so no pre-preview continuation ran.
    pub(crate) fn used_exact_target_capture(&self) -> bool {
        self.selected_captured_pages == self.preview.page_number as i32
    }
}

/// Result of opt-in retained-checkpoint page preview through a
/// [`CachedPreviewRasterBackend`].
///
/// Shares the immutable [`PreviewRasterResult`] via [`Arc`] so hits and misses
/// avoid cloning the full RGBA bitmap while always returning a fresh paused
/// `owner`, fresh [`PausedPagePreview`] continuity metadata, and fresh
/// [`RetainedPreviewTimings`].
pub(crate) struct CachedRetainedPagePreview {
    /// Pool retention id of the selected checkpoint (strictly before the
    /// target page on [`preview_page_from_retention_cached`], or verified
    /// exact-target / earlier fallback on
    /// [`preview_page_from_retention_cached_allowing_exact_target`]).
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

impl CachedRetainedPagePreview {
    /// True when the selected checkpoint was already captured at the exported
    /// target page, so no pre-preview continuation ran.
    pub(crate) fn used_exact_target_capture(&self) -> bool {
        self.selected_captured_pages == self.preview.page_number as i32
    }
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
    allow_exact_target: bool,
) -> Result<PreparedRetainedPreview, RetainedPreviewError> {
    let t_select = Instant::now();
    let selection = if allow_exact_target {
        pool.select_at_or_before_page(session, expected_run, edited, target_page)
    } else {
        pool.select_before_page(session, expected_run, edited, target_page)
    };
    let selected = match selection {
        SelectionOutcome::Selected(selected) => selected,
        SelectionOutcome::NotSelected(failure) => {
            return Err(RetainedPreviewError::Selection(failure));
        }
    };
    let select = t_select.elapsed();
    let selected_id = selected.id.clone();
    let selected_captured_pages = selected.snapshot.shipped_pages();
    let exact_target_hit =
        allow_exact_target && selected.snapshot.is_exact_target_page(target_page);

    if !exact_target_hit && selected_captured_pages >= target_page.get() {
        return Err(RetainedPreviewError::TargetPageOvershot {
            requested_page: target_page.get(),
            actual_pages: selected_captured_pages,
        });
    }

    let t_instantiate = Instant::now();
    let mut owner = selected
        .instantiate()
        .map_err(RetainedPreviewError::Instantiate)?;
    let instantiate = t_instantiate.elapsed();

    let continue_to_page = if exact_target_hit {
        if owner.phase() != AttemptPhase::Paused {
            return Err(RetainedPreviewError::Continue(
                SnapshotContinueError::NotPaused,
            ));
        }
        let actual_pages = owner.status().pages;
        let exact_owner_boundary = owner.paused_at.is_some_and(|boundary| {
            boundary.matches_exact_shipped_page(actual_pages, target_page)
        });
        if !exact_owner_boundary {
            return Err(RetainedPreviewError::TargetPageOvershot {
                requested_page: target_page.get(),
                actual_pages,
            });
        }
        Duration::ZERO
    } else {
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
        let elapsed = t_continue.elapsed();

        if status.pages != target_page.get() {
            return Err(RetainedPreviewError::TargetPageOvershot {
                requested_page: target_page.get(),
                actual_pages: status.pages,
            });
        }
        elapsed
    };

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

fn finish_retained_page_preview(
    prepared: PreparedRetainedPreview,
    raster_backend: &mut PreviewRasterBackend,
    raster_request: PreviewRasterRequest,
) -> Result<RetainedPagePreview, RetainedPreviewError> {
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
    let prepared = prepare_retained_page_preview(
        pool,
        session,
        expected_run,
        edited,
        target_page,
        false,
    )?;
    finish_retained_page_preview(prepared, raster_backend, raster_request)
}

/// Explicit opt-in fast route for retained-checkpoint page preview that may
/// consider a verified exact-target capture at `target_page` ahead of the
/// existing strictly-earlier checkpoint fallback.
///
/// When an exact-target capture passes all normal session, continuity, world,
/// request-epoch, readset, prefix, and `admit_main_suffix_edit` checks and its
/// actual shipped count and genuine boundary metadata match `target_page`,
/// this derives the same paused edited owner via `SelectedCheckpoint::instantiate`,
/// skips pre-preview continuation (`timings.continue_to_page == Duration::ZERO`),
/// and exports its already-shipped page through `export_last_shipped_page_preview`
/// while preserving the pending control token and final publication checks for
/// subsequent tail continuation and commit. When no verified exact-target
/// capture is admissible (for example, the edit changed the viewed prefix), it
/// falls back safely to the existing strictly-earlier checkpoint route.
pub(crate) fn preview_page_from_retention_allowing_exact_target(
    pool: &SnapshotRetention,
    session: &Session,
    expected_run: &RunToken,
    edited: EditedInput<'_>,
    target_page: ShippedPageTarget,
    raster_backend: &mut PreviewRasterBackend,
    raster_request: PreviewRasterRequest,
) -> Result<RetainedPagePreview, RetainedPreviewError> {
    let prepared = prepare_retained_page_preview(
        pool,
        session,
        expected_run,
        edited,
        target_page,
        true,
    )?;
    finish_retained_page_preview(prepared, raster_backend, raster_request)
}

fn finish_retained_page_preview_cached(
    prepared: PreparedRetainedPreview,
    raster_backend: &mut CachedPreviewRasterBackend,
    raster_request: PreviewRasterRequest,
) -> Result<CachedRetainedPagePreview, RetainedPreviewError> {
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
    let prepared = prepare_retained_page_preview(
        pool,
        session,
        expected_run,
        edited,
        target_page,
        false,
    )?;
    finish_retained_page_preview_cached(prepared, raster_backend, raster_request)
}

/// Opt-in retained-checkpoint page preview combining verified exact-target
/// checkpoint selection with a one-entry [`CachedPreviewRasterBackend`].
///
/// Runs the exact same session, continuity, world, request-epoch, readset,
/// prefix, exact-boundary, and `admit_main_suffix_edit` checks, fresh edited
/// owner instantiation, and paused-owner one-page PDF export as
/// [`preview_page_from_retention_allowing_exact_target`]. Only after all of
/// those succeed does it consult `raster_backend`'s exact-byte/request cache
/// (verifying backend liveness and viewport bounds before any hit), allowing
/// off-page edits to skip both pre-preview replay and renderer dispatch while
/// preserving ordinary earlier-checkpoint fallback and cache miss behavior when
/// displayed content or the raster request changes.
pub(crate) fn preview_page_from_retention_cached_allowing_exact_target(
    pool: &SnapshotRetention,
    session: &Session,
    expected_run: &RunToken,
    edited: EditedInput<'_>,
    target_page: ShippedPageTarget,
    raster_backend: &mut CachedPreviewRasterBackend,
    raster_request: PreviewRasterRequest,
) -> Result<CachedRetainedPagePreview, RetainedPreviewError> {
    let prepared = prepare_retained_page_preview(
        pool,
        session,
        expected_run,
        edited,
        target_page,
        true,
    )?;
    finish_retained_page_preview_cached(prepared, raster_backend, raster_request)
}

/// Caller-requested checkpoint replacement plan for
/// [`preview_page_from_retention_with_refresh`].
///
/// The workflow invents no automatic refresh or pool policy: callers explicitly
/// specify whether to preserve a derived preamble capture (when the selected
/// owner permits it) and the strictly increasing shipped-page targets to
/// capture after preview while finishing the same edited owner.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct RetainedRefreshPlan {
    preserve_preamble: bool,
    capture_pages: Vec<ShippedPageTarget>,
}

/// Typed validation refusal for [`RetainedRefreshPlan::new`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RetainedRefreshPlanError {
    /// Plan requests neither preamble preservation nor any shipped-page capture.
    Empty,
    /// Requested capture pages must be strictly increasing with no duplicates.
    NonIncreasingCapturePages { previous: i32, next: i32 },
}

impl std::fmt::Display for RetainedRefreshPlanError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            RetainedRefreshPlanError::Empty => {
                write!(f, "retained refresh plan requests no preamble or page captures")
            }
            RetainedRefreshPlanError::NonIncreasingCapturePages { previous, next } => write!(
                f,
                "retained refresh capture pages must be strictly increasing: {previous} followed by {next}"
            ),
        }
    }
}

impl std::error::Error for RetainedRefreshPlanError {}

impl RetainedRefreshPlan {
    pub(crate) fn new(
        preserve_preamble: bool,
        capture_pages: Vec<ShippedPageTarget>,
    ) -> Result<RetainedRefreshPlan, RetainedRefreshPlanError> {
        if !preserve_preamble && capture_pages.is_empty() {
            return Err(RetainedRefreshPlanError::Empty);
        }
        for pair in capture_pages.windows(2) {
            if pair[1].get() <= pair[0].get() {
                return Err(RetainedRefreshPlanError::NonIncreasingCapturePages {
                    previous: pair[0].get(),
                    next: pair[1].get(),
                });
            }
        }
        Ok(RetainedRefreshPlan {
            preserve_preamble,
            capture_pages,
        })
    }

    pub(crate) fn preserve_preamble(&self) -> bool {
        self.preserve_preamble
    }

    pub(crate) fn capture_pages(&self) -> &[ShippedPageTarget] {
        &self.capture_pages
    }
}

/// Exact staging step where a [`StageError`] occurred.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RetainedRefreshStagePoint {
    BeginStaged,
    PreambleCapture,
    LaterCapture {
        requested_page: i32,
        actual_pages: i32,
    },
}

/// Per-phase wall timings recorded by [`preview_page_from_retention_with_refresh`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct RetainedPreviewRefreshTimings {
    /// Base preview timings (`select`, `instantiate`, `continue_to_page`, `export`, `raster`).
    pub(crate) preview: RetainedPreviewTimings,
    /// `SnapshotRetention::begin_staged` setup time.
    pub(crate) begin_staged: Duration,
    /// Derived preamble `capture_staged` time when `preserve_preamble` was
    /// requested and the selected owner started at `EndPreamble`.
    pub(crate) preamble_capture: Duration,
}

/// Per-phase wall timings recorded by [`PendingRetainedRefresh::finish_and_promote`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct RetainedRefreshFinishTimings {
    /// Continuation from the preview pause across requested capture targets to document end.
    pub(crate) continue_tail: Duration,
    /// Cumulative `SnapshotRetention::capture_staged` time for post-preview captures.
    pub(crate) later_captures: Duration,
    /// Durable `CompileAttempt::commit` time (publication and continuity verification).
    pub(crate) commit: Duration,
    /// `SnapshotRetention::promote_staged` time (offside build and generation advance).
    pub(crate) promote: Duration,
}

/// Typed fail-closed refusal during [`preview_page_from_retention_with_refresh`].
///
/// Any staged replacement begun by this call is cancelled before returning; a
/// pre-existing staged set and the live pool remain untouched, and no durable
/// files are written.
#[derive(Debug)]
pub(crate) enum RetainedPreviewRefreshError {
    /// Selection, instantiation, continuation to target page, export, or rasterization failed.
    Preview(RetainedPreviewError),
    /// `SnapshotRetention::begin_staged` or optional derived preamble capture failed.
    Stage {
        stage: RetainedRefreshStagePoint,
        error: StageError,
    },
}

impl std::fmt::Display for RetainedPreviewRefreshError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            RetainedPreviewRefreshError::Preview(error) => error.fmt(f),
            RetainedPreviewRefreshError::Stage { stage, error } => {
                write!(f, "retained preview refresh staging failed at {stage:?}: {error:?}")
            }
        }
    }
}

impl std::error::Error for RetainedPreviewRefreshError {}

/// Continuation failure during [`PendingRetainedRefresh::finish_and_promote`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum RetainedRefreshContinueError {
    UntilPage {
        requested_page: i32,
        error: SnapshotContinueError,
    },
    Finish(AttemptError),
}

impl std::fmt::Display for RetainedRefreshContinueError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            RetainedRefreshContinueError::UntilPage {
                requested_page,
                error,
            } => write!(
                f,
                "retained refresh continuation to page {requested_page} failed: {error}"
            ),
            RetainedRefreshContinueError::Finish(error) => {
                write!(f, "retained refresh tail completion failed: {error}")
            }
        }
    }
}

impl std::error::Error for RetainedRefreshContinueError {}

/// Outcome of explicitly cancelling a [`PendingRetainedRefresh`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct RetainedRefreshCancelled {
    /// Last recorded status of the discarded paused owner.
    pub(crate) status: AttemptStatus,
    /// Whether this branch's active staged replacement set was cancelled in the pool.
    pub(crate) staged_cancelled: bool,
}

/// Explicit typed disposition returned by
/// [`PendingRetainedRefresh::finish_and_promote`].
///
/// On every non-`Promoted` disposition, this branch's staged set has been
/// cancelled/retired and the old pool remains untouched. When publication
/// already succeeded (`CommittedNotPromoted`), the verified [`CommittedAttempt`]
/// is returned intact and the post-commit continuity head is never rolled back.
#[derive(Debug)]
pub(crate) enum RetainedRefreshDisposition {
    /// Same edited owner published cleanly and `promote_staged` installed the
    /// replacement pool at `promoted_generation`.
    Promoted {
        committed: CommittedAttempt,
        terminal_bytes: Option<Vec<u8>>,
        promoted_generation: u64,
        preamble_captured: bool,
        captured_pages: Vec<i32>,
        skipped_capture_pages: Vec<i32>,
        timings: RetainedRefreshFinishTimings,
    },
    /// Same edited owner published cleanly (head advanced), but `promote_staged`
    /// refused; the staged set was retired and the old pool was left untouched.
    CommittedNotPromoted {
        committed: CommittedAttempt,
        terminal_bytes: Option<Vec<u8>>,
        promote_error: PromoteError,
        staged_cancelled: bool,
        preamble_captured: bool,
        captured_pages: Vec<i32>,
        skipped_capture_pages: Vec<i32>,
        timings: RetainedRefreshFinishTimings,
    },
    /// `CompileAttempt::commit` refused or failed; the staged set was retired
    /// and `promote_staged` was never called.
    CommitFailed {
        error: CommitError,
        status: AttemptStatus,
        staged_cancelled: bool,
        preamble_captured: bool,
        captured_pages: Vec<i32>,
        skipped_capture_pages: Vec<i32>,
        timings: RetainedRefreshFinishTimings,
    },
    /// A post-preview `SnapshotRetention::capture_staged` call failed; the
    /// staged set was retired and the attempt was discarded without publishing.
    StageFailed {
        stage: RetainedRefreshStagePoint,
        error: StageError,
        status: AttemptStatus,
        staged_cancelled: bool,
        preamble_captured: bool,
        captured_pages: Vec<i32>,
        skipped_capture_pages: Vec<i32>,
        timings: RetainedRefreshFinishTimings,
    },
    /// Tail continuation failed; the staged set was retired and the attempt was
    /// discarded without publishing.
    ContinueFailed {
        error: RetainedRefreshContinueError,
        status: AttemptStatus,
        staged_cancelled: bool,
        preamble_captured: bool,
        captured_pages: Vec<i32>,
        skipped_capture_pages: Vec<i32>,
        timings: RetainedRefreshFinishTimings,
    },
}

/// Preview pixels plus the live staged refresh handle returned by
/// [`preview_page_from_retention_with_refresh`].
///
/// Destructuring lets callers use `preview` and `raster` immediately while
/// deciding whether to call [`PendingRetainedRefresh::finish_and_promote`] or
/// [`PendingRetainedRefresh::cancel`] (or simply drop `pending` to retire it).
pub(crate) struct RetainedPreviewRefresh<'pool> {
    /// Pool retention id of the selected checkpoint strictly before the target page.
    pub(crate) selected_id: RetentionId,
    /// Actual shipped physical page count captured in the selected checkpoint.
    pub(crate) selected_captured_pages: i32,
    /// Whether a derived preamble capture was staged at `EndPreamble` from the selected owner.
    pub(crate) preamble_captured: bool,
    /// Standalone one-page PDF preview exported from the paused owner at the target page.
    pub(crate) preview: PausedPagePreview,
    /// Rasterized RGBA8888 frame produced by the caller-chosen raster backend.
    pub(crate) raster: PreviewRasterResult,
    /// Per-phase preview and staging timings.
    pub(crate) timings: RetainedPreviewRefreshTimings,
    /// Live paused edited owner bound to the pool's active staged replacement set.
    pub(crate) pending: PendingRetainedRefresh<'pool>,
}

impl<'pool> RetainedPreviewRefresh<'pool> {
    /// Consume this preview+refresh handle, cancelling its staged replacement
    /// set and discarding the paused owner so the pool borrow ends immediately.
    pub(crate) fn cancel(self) -> RetainedRefreshCancelled {
        self.pending.cancel()
    }

    /// Consume this preview+refresh handle, finishing the paused owner,
    /// collecting later captures, committing, and promoting on verified commit
    /// so the pool borrow ends immediately.
    pub(crate) fn finish_and_promote(self, session: &Session) -> RetainedRefreshDisposition {
        self.pending.finish_and_promote(session)
    }
}

struct ActiveStageGuard<'pool> {
    pool: Option<&'pool mut SnapshotRetention>,
    branch: BranchToken,
}

impl<'pool> ActiveStageGuard<'pool> {
    fn new(pool: &'pool mut SnapshotRetention, branch: BranchToken) -> Self {
        Self {
            pool: Some(pool),
            branch,
        }
    }

    fn pool_mut(&mut self) -> &mut SnapshotRetention {
        self.pool
            .as_mut()
            .map(|pool| &mut **pool)
            .expect("active stage guard")
    }

    fn cancel(mut self) -> bool {
        self.pool
            .take()
            .is_some_and(|pool| pool.cancel_staged_for_branch(&self.branch))
    }

    fn into_parts(mut self) -> (&'pool mut SnapshotRetention, BranchToken) {
        let pool = self.pool.take().expect("active stage guard");
        let branch = self.branch.clone();
        (pool, branch)
    }

    fn disarm(mut self) {
        let _ = self.pool.take();
    }
}

impl Drop for ActiveStageGuard<'_> {
    fn drop(&mut self) {
        if let Some(pool) = self.pool.take() {
            pool.cancel_staged_for_branch(&self.branch);
        }
    }
}

/// Live paused edited attempt paired with its active staged replacement slot on
/// a [`SnapshotRetention`] pool.
///
/// Dropping this handle without calling [`PendingRetainedRefresh::finish_and_promote`]
/// automatically cancels this branch's staged set in the pool and discards all
/// attempt-local effects.
pub(crate) struct PendingRetainedRefresh<'pool> {
    pool: Option<&'pool mut SnapshotRetention>,
    owner: Option<CompileAttempt>,
    branch_token: BranchToken,
    plan: RetainedRefreshPlan,
    preamble_captured: bool,
    pre_captured_pages: Vec<i32>,
}

impl<'pool> PendingRetainedRefresh<'pool> {
    pub(crate) fn pool(&self) -> &SnapshotRetention {
        self.pool
            .as_ref()
            .map(|pool| &**pool)
            .expect("pending refresh active")
    }

    pub(crate) fn owner(&self) -> &CompileAttempt {
        self.owner.as_ref().expect("pending refresh active")
    }

    #[cfg(test)]
    pub(crate) fn owner_mut(&mut self) -> &mut CompileAttempt {
        self.owner.as_mut().expect("pending refresh active")
    }

    pub(crate) fn preamble_captured(&self) -> bool {
        self.preamble_captured
    }

    pub(crate) fn plan(&self) -> &RetainedRefreshPlan {
        &self.plan
    }

    /// Explicitly cancel this branch's staged replacement set and discard the
    /// paused edited owner without modifying the live pool or durable files.
    pub(crate) fn cancel(mut self) -> RetainedRefreshCancelled {
        let staged_cancelled = self
            .pool
            .take()
            .is_some_and(|pool| pool.cancel_staged_for_branch(&self.branch_token));
        let status = self
            .owner
            .take()
            .expect("pending refresh active")
            .discard();
        RetainedRefreshCancelled {
            status,
            staged_cancelled,
        }
    }

    /// Finish the paused edited owner while collecting caller-requested later
    /// staged captures, commit via the verified continuity commit seal, and
    /// promote the replacement pool only after verified publication.
    pub(crate) fn finish_and_promote(self, session: &Session) -> RetainedRefreshDisposition {
        match self.finish_and_promote_inner(session, false, None) {
            CleanTailFinish::Disposition(disposition) => disposition,
            CleanTailFinish::TexError { .. } | CleanTailFinish::PreviewSemanticsUnsafe { .. } => {
                unreachable!("require_clean_exit=false never returns TexError or PreviewSemanticsUnsafe")
            }
        }
    }

    /// Finish the paused edited owner like [`Self::finish_and_promote`], but
    /// refuse to commit or promote when tail continuation ends with a TeX error
    /// (`exit_failure == true`), cancelling the staged set and preserving the
    /// prior durable outputs and live pool.  An optional read-only observer runs
    /// on the finished attempt right before `commit()` consumes (or discards) it.
    pub(crate) fn finish_and_promote_clean(
        self,
        session: &Session,
        before_finalize: Option<&mut dyn FnMut(&CompileAttempt)>,
    ) -> CleanTailFinish {
        self.finish_and_promote_inner(session, true, before_finalize)
    }

    fn finish_and_promote_inner(
        mut self,
        session: &Session,
        require_clean_exit: bool,
        mut before_commit: Option<&mut dyn FnMut(&CompileAttempt)>,
    ) -> CleanTailFinish {
        let mut stage_guard = Some(ActiveStageGuard::new(
            self.pool.take().expect("pending refresh active"),
            self.branch_token.clone(),
        ));
        let mut staged_already_cancelled = false;
        let mut owner = self.owner.take().expect("pending refresh active");
        let plan = self.plan.clone();
        let preamble_captured = self.preamble_captured;
        let mut captured_pages = self.pre_captured_pages.clone();
        let mut skipped_capture_pages = Vec::new();
        let mut timings = RetainedRefreshFinishTimings::default();

        for &requested_target in plan.capture_pages() {
            if stage_guard.is_none() {
                skipped_capture_pages.push(requested_target.get());
                continue;
            }
            if owner.phase() != AttemptPhase::Paused {
                skipped_capture_pages.push(requested_target.get());
                continue;
            }
            let current_pages = owner.status().pages;
            if requested_target.get() < current_pages {
                skipped_capture_pages.push(requested_target.get());
                continue;
            }
            if requested_target.get() == current_pages {
                if owner.paused_at != Some(SnapshotBoundary::AfterShippedPages(requested_target)) {
                    skipped_capture_pages.push(requested_target.get());
                    continue;
                }
                if captured_pages.last() == Some(&current_pages) {
                    continue;
                }
                let t_cap = Instant::now();
                let cap_res = stage_guard
                    .as_mut()
                    .expect("checked stage_guard.is_some()")
                    .pool_mut()
                    .capture_staged(&mut owner);
                if let Err(error) = cap_res {
                    if require_clean_exit {
                        if matches!(
                            error,
                            StageError::Capacity
                                | StageError::Duplicate
                                | StageError::Snapshot(_)
                        ) {
                            skipped_capture_pages.push(requested_target.get());
                            continue;
                        }
                        staged_already_cancelled =
                            stage_guard.take().is_some_and(ActiveStageGuard::cancel);
                        skipped_capture_pages.push(requested_target.get());
                        continue;
                    }
                    let staged_cancelled = stage_guard
                        .take()
                        .map_or(staged_already_cancelled, ActiveStageGuard::cancel);
                    let status = owner.discard();
                    return CleanTailFinish::Disposition(RetainedRefreshDisposition::StageFailed {
                        stage: RetainedRefreshStagePoint::LaterCapture {
                            requested_page: requested_target.get(),
                            actual_pages: current_pages,
                        },
                        error,
                        status,
                        staged_cancelled,
                        preamble_captured,
                        captured_pages,
                        skipped_capture_pages,
                        timings,
                    });
                }
                timings.later_captures += t_cap.elapsed();
                captured_pages.push(current_pages);
                continue;
            }

            let t_cont = Instant::now();
            let run_until = owner.try_continue_until(requested_target);
            timings.continue_tail += t_cont.elapsed();
            match run_until {
                Ok(RunUntil::Paused(status)) => {
                    if status.pages != requested_target.get()
                        || owner.paused_at
                            != Some(SnapshotBoundary::AfterShippedPages(requested_target))
                    {
                        skipped_capture_pages.push(requested_target.get());
                        continue;
                    }
                    let t_cap = Instant::now();
                    let cap_res = stage_guard
                        .as_mut()
                        .expect("checked stage_guard.is_some()")
                        .pool_mut()
                        .capture_staged(&mut owner);
                    if let Err(error) = cap_res {
                        if require_clean_exit {
                            if matches!(
                                error,
                                StageError::Capacity
                                    | StageError::Duplicate
                                    | StageError::Snapshot(_)
                            ) {
                                skipped_capture_pages.push(requested_target.get());
                                continue;
                            }
                            staged_already_cancelled =
                                stage_guard.take().is_some_and(ActiveStageGuard::cancel);
                            skipped_capture_pages.push(requested_target.get());
                            continue;
                        }
                        let staged_cancelled = stage_guard
                            .take()
                            .map_or(staged_already_cancelled, ActiveStageGuard::cancel);
                        let status = owner.discard();
                        return CleanTailFinish::Disposition(
                            RetainedRefreshDisposition::StageFailed {
                                stage: RetainedRefreshStagePoint::LaterCapture {
                                    requested_page: requested_target.get(),
                                    actual_pages: status.pages,
                                },
                                error,
                                status,
                                staged_cancelled,
                                preamble_captured,
                                captured_pages,
                                skipped_capture_pages,
                                timings,
                            },
                        );
                    }
                    timings.later_captures += t_cap.elapsed();
                    captured_pages.push(status.pages);
                }
                Ok(RunUntil::Finished(_)) => {
                    skipped_capture_pages.push(requested_target.get());
                }
                Err(error) => {
                    let staged_cancelled = stage_guard
                        .take()
                        .map_or(staged_already_cancelled, ActiveStageGuard::cancel);
                    let status = owner.discard();
                    return CleanTailFinish::Disposition(
                        RetainedRefreshDisposition::ContinueFailed {
                            error: RetainedRefreshContinueError::UntilPage {
                                requested_page: requested_target.get(),
                                error,
                            },
                            status,
                            staged_cancelled,
                            preamble_captured,
                            captured_pages,
                            skipped_capture_pages,
                            timings,
                        },
                    );
                }
            }
        }

        if owner.phase() == AttemptPhase::Paused {
            let t_cont = Instant::now();
            let finish_res = owner.try_continue();
            timings.continue_tail += t_cont.elapsed();
            if let Err(error) = finish_res {
                let staged_cancelled = stage_guard
                    .take()
                    .map_or(staged_already_cancelled, ActiveStageGuard::cancel);
                let status = owner.discard();
                return CleanTailFinish::Disposition(RetainedRefreshDisposition::ContinueFailed {
                    error: RetainedRefreshContinueError::Finish(error),
                    status,
                    staged_cancelled,
                    preamble_captured,
                    captured_pages,
                    skipped_capture_pages,
                    timings,
                });
            }
        }

        let terminal_bytes = owner.terminal_bytes().map(|bytes| bytes.to_vec());
        let status_before_commit = owner.status();
        if let Some(observer) = before_commit.as_mut() {
            observer(&owner);
        }
        if require_clean_exit
            && (status_before_commit.exit_failure || owner.phase() == AttemptPhase::Fatal)
        {
            let staged_cancelled = stage_guard
                .take()
                .map_or(staged_already_cancelled, ActiveStageGuard::cancel);
            let status = owner.discard();
            return CleanTailFinish::TexError {
                status,
                terminal_bytes,
                staged_cancelled,
                timings,
            };
        }
        if require_clean_exit {
            if let Some(reason) = owner.completed_preview_semantics_error() {
                let reason = reason.to_string();
                let staged_cancelled = stage_guard
                    .take()
                    .map_or(staged_already_cancelled, ActiveStageGuard::cancel);
                let status = owner.discard();
                return CleanTailFinish::PreviewSemanticsUnsafe {
                    reason,
                    status,
                    staged_cancelled,
                    timings,
                };
            }
        }

        let t_commit = Instant::now();
        let committed = match owner.commit() {
            Ok(committed) => committed,
            Err(error) => {
                let staged_cancelled = stage_guard
                    .take()
                    .map_or(staged_already_cancelled, ActiveStageGuard::cancel);
                return CleanTailFinish::Disposition(RetainedRefreshDisposition::CommitFailed {
                    error,
                    status: status_before_commit,
                    staged_cancelled,
                    preamble_captured,
                    captured_pages,
                    skipped_capture_pages,
                    timings,
                });
            }
        };
        timings.commit = t_commit.elapsed();

        if require_clean_exit && (stage_guard.is_none() || captured_pages.is_empty()) {
            let staged_cancelled = stage_guard
                .take()
                .map_or(staged_already_cancelled, ActiveStageGuard::cancel);
            return CleanTailFinish::Disposition(
                RetainedRefreshDisposition::CommittedNotPromoted {
                    committed,
                    terminal_bytes,
                    promote_error: PromoteError::Empty,
                    staged_cancelled,
                    preamble_captured,
                    captured_pages,
                    skipped_capture_pages,
                    timings,
                },
            );
        }

        let t_promote = Instant::now();
        let mut active_guard = stage_guard.take().expect("active stage guard for promote");
        let promoted_generation = match active_guard.pool_mut().promote_staged(session, &committed) {
            Ok(generation) => generation,
            Err(promote_error) => {
                let staged_cancelled = active_guard.cancel();
                return CleanTailFinish::Disposition(
                    RetainedRefreshDisposition::CommittedNotPromoted {
                        committed,
                        terminal_bytes,
                        promote_error,
                        staged_cancelled,
                        preamble_captured,
                        captured_pages,
                        skipped_capture_pages,
                        timings,
                    },
                );
            }
        };
        timings.promote = t_promote.elapsed();
        active_guard.disarm();

        CleanTailFinish::Disposition(RetainedRefreshDisposition::Promoted {
            committed,
            terminal_bytes,
            promoted_generation,
            preamble_captured,
            captured_pages,
            skipped_capture_pages,
            timings,
        })
    }
}

impl Drop for PendingRetainedRefresh<'_> {
    fn drop(&mut self) {
        if let Some(pool) = self.pool.take() {
            pool.cancel_staged_for_branch(&self.branch_token);
        }
        if let Some(owner) = self.owner.take() {
            owner.discard();
        }
    }
}

/// Opt-in retained-checkpoint page preview joined with an explicit
/// [`SnapshotRetention`] staged replacement plan.
///
/// Reuses the exact existing retention selector, edit admission,
/// `SnapshotRetention::{begin_staged, capture_staged, cancel_staged_for_branch, promote_staged}`,
/// paused-owner one-page preview export, and verified continuity commit seal:
///
/// - refuses immediately with `StageError::AlreadyActive` if `pool` already has
///   an active staged replacement, without disturbing that pre-existing set;
/// - begins staging on the instantiated edited owner and, when
///   `plan.preserve_preamble()` is true and the selected checkpoint is an
///   original or derived `EndPreamble` (0 shipped pages), captures the derived
///   preamble before leaving `EndPreamble` so the refreshed pool retains early
///   fallback;
/// - continues straight to `target_page` (no inline reconstruction of later
///   checkpoints, no full compile, and no commit in the preview wall), exports
///   and rasterizes `target_page`, and returns both the preview pixels and a
///   [`PendingRetainedRefresh`] handle for caller-controlled completion,
///   post-preview capture collection, commit, promotion, or cancellation.
pub(crate) fn preview_page_from_retention_with_refresh<'pool>(
    pool: &'pool mut SnapshotRetention,
    session: &Session,
    expected_run: &RunToken,
    edited: EditedInput<'_>,
    target_page: ShippedPageTarget,
    plan: RetainedRefreshPlan,
    raster_backend: &mut PreviewRasterBackend,
    raster_request: PreviewRasterRequest,
) -> Result<RetainedPreviewRefresh<'pool>, RetainedPreviewRefreshError> {
    if pool.has_staged() {
        return Err(RetainedPreviewRefreshError::Stage {
            stage: RetainedRefreshStagePoint::BeginStaged,
            error: StageError::AlreadyActive,
        });
    }

    let t_select = Instant::now();
    let selected = match pool.select_before_page(session, expected_run, edited, target_page) {
        SelectionOutcome::Selected(selected) => selected,
        SelectionOutcome::NotSelected(failure) => {
            return Err(RetainedPreviewRefreshError::Preview(
                RetainedPreviewError::Selection(failure),
            ));
        }
    };
    let select = t_select.elapsed();
    let selected_id = selected.id.clone();
    let selected_boundary = selected.snapshot.boundary();
    let selected_captured_pages = selected.snapshot.shipped_pages();

    let t_instantiate = Instant::now();
    let mut owner = selected.instantiate().map_err(|error| {
        RetainedPreviewRefreshError::Preview(RetainedPreviewError::Instantiate(error))
    })?;
    let instantiate = t_instantiate.elapsed();

    let t_begin = Instant::now();
    if let Err(error) = pool.begin_staged(session, &owner) {
        owner.discard();
        return Err(RetainedPreviewRefreshError::Stage {
            stage: RetainedRefreshStagePoint::BeginStaged,
            error,
        });
    }
    let begin_staged = t_begin.elapsed();

    let branch_token = owner
        .branch_token()
        .expect("begin_staged verified edited branch token")
        .clone();
    let mut stage_guard = ActiveStageGuard::new(pool, branch_token);

    let mut preamble_captured = false;
    let mut preamble_capture = Duration::ZERO;
    if plan.preserve_preamble()
        && selected_boundary == SnapshotBoundary::EndPreamble
        && selected_captured_pages == 0
    {
        let t_preamble = Instant::now();
        if let Err(error) = stage_guard.pool_mut().capture_staged(&mut owner) {
            let _ = stage_guard.cancel();
            owner.discard();
            return Err(RetainedPreviewRefreshError::Stage {
                stage: RetainedRefreshStagePoint::PreambleCapture,
                error,
            });
        }
        preamble_capture = t_preamble.elapsed();
        preamble_captured = true;
    }

    let t_continue = Instant::now();
    let status = match owner.try_continue_until(target_page) {
        Ok(RunUntil::Paused(status)) => status,
        Ok(RunUntil::Finished(status)) => {
            let _ = stage_guard.cancel();
            owner.discard();
            return Err(RetainedPreviewRefreshError::Preview(
                RetainedPreviewError::DocumentEndedBeforeTarget {
                    requested_page: target_page.get(),
                    actual_pages: status.pages,
                    exit_failure: status.exit_failure,
                },
            ));
        }
        Err(error) => {
            let _ = stage_guard.cancel();
            owner.discard();
            return Err(RetainedPreviewRefreshError::Preview(
                RetainedPreviewError::Continue(error),
            ));
        }
    };
    let continue_to_page = t_continue.elapsed();

    if status.pages != target_page.get() {
        let _ = stage_guard.cancel();
        owner.discard();
        return Err(RetainedPreviewRefreshError::Preview(
            RetainedPreviewError::TargetPageOvershot {
                requested_page: target_page.get(),
                actual_pages: status.pages,
            },
        ));
    }

    let t_export = Instant::now();
    let preview = match owner.export_last_shipped_page_preview() {
        Ok(preview) => preview,
        Err(error) => {
            let _ = stage_guard.cancel();
            owner.discard();
            return Err(RetainedPreviewRefreshError::Preview(
                RetainedPreviewError::Export(error),
            ));
        }
    };
    let export = t_export.elapsed();

    if preview.page_number != target_page.get() as usize {
        let _ = stage_guard.cancel();
        owner.discard();
        return Err(RetainedPreviewRefreshError::Preview(
            RetainedPreviewError::TargetPageOvershot {
                requested_page: target_page.get(),
                actual_pages: preview.page_number as i32,
            },
        ));
    }

    let t_raster = Instant::now();
    let raster = match raster_backend.rasterize_preview(&preview, raster_request) {
        Ok(raster) => raster,
        Err(error) => {
            let _ = stage_guard.cancel();
            owner.discard();
            return Err(RetainedPreviewRefreshError::Preview(
                RetainedPreviewError::Raster(error),
            ));
        }
    };
    let raster_elapsed = t_raster.elapsed();

    let (pool, branch_token) = stage_guard.into_parts();

    Ok(RetainedPreviewRefresh {
        selected_id,
        selected_captured_pages,
        preamble_captured,
        preview,
        raster,
        timings: RetainedPreviewRefreshTimings {
            preview: RetainedPreviewTimings {
                select,
                instantiate,
                continue_to_page,
                export,
                raster: raster_elapsed,
            },
            begin_staged,
            preamble_capture,
        },
        pending: PendingRetainedRefresh {
            pool: Some(pool),
            owner: Some(owner),
            branch_token,
            plan,
            preamble_captured,
            pre_captured_pages: Vec::new(),
        },
    })
}

/// Outcome of [`PendingRetainedRefresh::finish_and_promote_clean`].
#[derive(Debug)]
pub(crate) enum CleanTailFinish {
    Disposition(RetainedRefreshDisposition),
    /// Tail continuation finished with a TeX error (`exit_failure == true`);
    /// commit was skipped, the staged set was cancelled, and durable outputs
    /// plus the live checkpoint pool were preserved.
    TexError {
        status: AttemptStatus,
        terminal_bytes: Option<Vec<u8>>,
        staged_cancelled: bool,
        timings: RetainedRefreshFinishTimings,
    },
    /// Tail continuation introduced document-level PDF semantics (such as late
    /// `\pdfcatalog{/OCProperties ...}` or late `\pdfpagesattr`) that invalidate
    /// the pre-tail one-page preview; commit was skipped, the staged set was
    /// cancelled, and prior durable outputs were preserved.
    PreviewSemanticsUnsafe {
        reason: String,
        status: AttemptStatus,
        staged_cancelled: bool,
        timings: RetainedRefreshFinishTimings,
    },
}

/// Tail continuation handle returned by
/// [`preview_page_from_retention_cached_with_refresh`].
pub(crate) enum CachedRetainedPreviewTail<'pool> {
    /// No refresh staging was started; caller finishes and commits `owner`.
    Owner(CompileAttempt),
    /// Derived `EndPreamble` refresh staging is active; caller finishes,
    /// commits, and promotes via [`PendingRetainedRefresh::finish_and_promote_clean`].
    PendingRefresh(PendingRetainedRefresh<'pool>),
}

/// Result of [`preview_page_from_retention_cached_with_refresh`].
pub(crate) struct CachedRetainedPreviewOutcome<'pool> {
    pub(crate) selected_id: RetentionId,
    pub(crate) selected_captured_pages: i32,
    pub(crate) used_exact_target: bool,
    pub(crate) preamble_captured: bool,
    pub(crate) preview: PausedPagePreview,
    pub(crate) raster: Arc<PreviewRasterResult>,
    pub(crate) raster_cache_hit: bool,
    pub(crate) timings: RetainedPreviewTimings,
    pub(crate) tail: CachedRetainedPreviewTail<'pool>,
}

/// Typed fail-closed refusal for [`preview_page_from_retention_cached_with_refresh`].
#[derive(Debug)]
pub(crate) enum CachedRetainedPreviewError {
    Retained(RetainedPreviewError),
    TexError {
        status: AttemptStatus,
        terminal_bytes: Option<Vec<u8>>,
        observed_inputs: Vec<(std::path::PathBuf, super::cli_preview::ObservedInputFact)>,
    },
    DocumentEndedBeforeTarget {
        requested_page: i32,
        actual_pages: i32,
        exit_failure: bool,
        terminal_bytes: Option<Vec<u8>>,
        observed_inputs: Vec<(std::path::PathBuf, super::cli_preview::ObservedInputFact)>,
    },
    Stage {
        stage: RetainedRefreshStagePoint,
        error: StageError,
    },
}

/// Composable CLI-preview entry point combining exact-target selection,
/// `CachedPreviewRasterBackend`, pre-raster `exit_failure` checking, and
/// automatic staged refresh when an edit falls back to `EndPreamble`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn preview_page_from_retention_cached_with_refresh<'pool>(
    pool: &'pool mut SnapshotRetention,
    session: &Session,
    expected_run: &RunToken,
    edited: EditedInput<'_>,
    target_page: ShippedPageTarget,
    refresh_plan: Option<RetainedRefreshPlan>,
    raster_backend: &mut CachedPreviewRasterBackend,
    raster_request: PreviewRasterRequest,
) -> Result<CachedRetainedPreviewOutcome<'pool>, CachedRetainedPreviewError> {
    let t_select = Instant::now();
    let selected = match pool.select_at_or_before_page_allowing_child_edit(
        session,
        expected_run,
        edited,
        target_page,
    ) {
        SelectionOutcome::Selected(selected) => selected,
        SelectionOutcome::NotSelected(failure) => {
            return Err(CachedRetainedPreviewError::Retained(
                RetainedPreviewError::Selection(failure),
            ));
        }
    };
    let select = t_select.elapsed();
    let selected_id = selected.id.clone();
    let selected_boundary = selected.snapshot.boundary();
    let selected_captured_pages = selected.snapshot.shipped_pages();
    let exact_target_hit = selected.snapshot.is_exact_target_page(target_page);

    if !exact_target_hit && selected_captured_pages >= target_page.get() {
        return Err(CachedRetainedPreviewError::Retained(
            RetainedPreviewError::TargetPageOvershot {
                requested_page: target_page.get(),
                actual_pages: selected_captured_pages,
            },
        ));
    }

    let is_child_edit = selected.admission.admitted_child.is_some();
    let t_instantiate = Instant::now();
    let mut owner = selected.instantiate().map_err(|error| {
        CachedRetainedPreviewError::Retained(RetainedPreviewError::Instantiate(error))
    })?;
    let instantiate = t_instantiate.elapsed();

    let should_stage = !is_child_edit
        && !exact_target_hit
        && selected_boundary == SnapshotBoundary::EndPreamble
        && selected_captured_pages == 0
        && refresh_plan.is_some()
        && !pool.has_staged();

    let mut stage_guard: Option<ActiveStageGuard<'pool>> = None;
    let mut preamble_captured = false;
    let mut pre_captured_pages = Vec::new();
    if should_stage {
        if let Err(error) = pool.begin_staged(session, &owner) {
            owner.discard();
            return Err(CachedRetainedPreviewError::Stage {
                stage: RetainedRefreshStagePoint::BeginStaged,
                error,
            });
        }
        let branch_token = owner
            .branch_token()
            .expect("begin_staged verified edited branch token")
            .clone();
        let mut guard = ActiveStageGuard::new(pool, branch_token);
        if refresh_plan
            .as_ref()
            .is_some_and(RetainedRefreshPlan::preserve_preamble)
        {
            if let Err(error) = guard.pool_mut().capture_staged(&mut owner) {
                let _ = guard.cancel();
                owner.discard();
                return Err(CachedRetainedPreviewError::Stage {
                    stage: RetainedRefreshStagePoint::PreambleCapture,
                    error,
                });
            }
            preamble_captured = true;
        }
        stage_guard = Some(guard);
    }

    let continue_to_page = if exact_target_hit {
        if owner.phase() != AttemptPhase::Paused {
            owner.discard();
            return Err(CachedRetainedPreviewError::Retained(
                RetainedPreviewError::Continue(SnapshotContinueError::NotPaused),
            ));
        }
        let status = owner.status();
        if status.exit_failure {
            let terminal_bytes = owner.terminal_bytes().map(|bytes| bytes.to_vec());
            let observed_inputs =
                super::cli_preview::extract_observed_local_inputs(&owner, &session.env().cwd);
            owner.discard();
            return Err(CachedRetainedPreviewError::TexError {
                status,
                terminal_bytes,
                observed_inputs,
            });
        }
        let exact_owner_boundary = owner.paused_at.is_some_and(|boundary| {
            boundary.matches_exact_shipped_page(status.pages, target_page)
        });
        if !exact_owner_boundary {
            owner.discard();
            return Err(CachedRetainedPreviewError::Retained(
                RetainedPreviewError::TargetPageOvershot {
                    requested_page: target_page.get(),
                    actual_pages: status.pages,
                },
            ));
        }
        Duration::ZERO
    } else {
        let t_continue = Instant::now();
        // When refreshing from EndPreamble for page > 1, capture the page
        // immediately before target_page so subsequent edits on target_page
        // return to 1-page replay.
        if stage_guard.is_some() && target_page.get() > 1 {
            let pre_target = ShippedPageTarget::new(target_page.get() - 1)
                .expect("target_page > 1 implies target_page - 1 >= 1");
            match owner.try_continue_until(pre_target) {
                Ok(RunUntil::Paused(status)) => {
                    if status.exit_failure {
                        if let Some(guard) = stage_guard.take() {
                            let _ = guard.cancel();
                        }
                        let terminal_bytes = owner.terminal_bytes().map(|bytes| bytes.to_vec());
                        let observed_inputs = super::cli_preview::extract_observed_local_inputs(
                            &owner,
                            &session.env().cwd,
                        );
                        owner.discard();
                        return Err(CachedRetainedPreviewError::TexError {
                            status,
                            terminal_bytes,
                            observed_inputs,
                        });
                    }
                    if status.pages == pre_target.get() {
                        if owner.can_seek_clean_main_boundary() {
                            match owner.try_continue_until_clean_main_or_page(target_page) {
                                Ok(RunUntil::Paused(st2)) => {
                                    if st2.exit_failure {
                                        if let Some(guard) = stage_guard.take() {
                                            let _ = guard.cancel();
                                        }
                                        let terminal_bytes =
                                            owner.terminal_bytes().map(|bytes| bytes.to_vec());
                                        let observed_inputs =
                                            super::cli_preview::extract_observed_local_inputs(
                                                &owner,
                                                &session.env().cwd,
                                            );
                                        owner.discard();
                                        return Err(CachedRetainedPreviewError::TexError {
                                            status: st2,
                                            terminal_bytes,
                                            observed_inputs,
                                        });
                                    }
                                    if st2.pages > target_page.get() {
                                        if let Some(guard) = stage_guard.take() {
                                            let _ = guard.cancel();
                                        }
                                        owner.discard();
                                        return Err(CachedRetainedPreviewError::Retained(
                                            RetainedPreviewError::TargetPageOvershot {
                                                requested_page: target_page.get(),
                                                actual_pages: st2.pages,
                                            },
                                        ));
                                    }
                                }
                                Ok(RunUntil::Finished(st2)) => {
                                    if let Some(guard) = stage_guard.take() {
                                        let _ = guard.cancel();
                                    }
                                    let terminal_bytes =
                                        owner.terminal_bytes().map(|bytes| bytes.to_vec());
                                    let observed_inputs =
                                        super::cli_preview::extract_observed_local_inputs(
                                            &owner,
                                            &session.env().cwd,
                                        );
                                    owner.discard();
                                    return Err(
                                        CachedRetainedPreviewError::DocumentEndedBeforeTarget {
                                            requested_page: target_page.get(),
                                            actual_pages: st2.pages,
                                            exit_failure: st2.exit_failure,
                                            terminal_bytes,
                                            observed_inputs,
                                        },
                                    );
                                }
                                Err(error) => {
                                    if let Some(guard) = stage_guard.take() {
                                        let _ = guard.cancel();
                                    }
                                    owner.discard();
                                    return Err(CachedRetainedPreviewError::Retained(
                                        RetainedPreviewError::Continue(error),
                                    ));
                                }
                            }
                        }
                        if owner.status().pages < target_page.get()
                            && owner.is_paused_at_clean_main_boundary()
                        {
                            let cap_res = stage_guard
                                .as_mut()
                                .map(|guard| guard.pool_mut().capture_staged(&mut owner));
                            match cap_res {
                                Some(Ok(())) => {
                                    pre_captured_pages.push(owner.status().pages);
                                }
                                Some(Err(
                                    StageError::Capacity
                                    | StageError::Duplicate
                                    | StageError::Snapshot(_),
                                )) => {
                                    // Best-effort pre-target capture: keep the live paused
                                    // `owner` and continue directly to `target_page`.
                                }
                                Some(Err(_)) => {
                                    if let Some(guard) = stage_guard.take() {
                                        let _ = guard.cancel();
                                    }
                                    preamble_captured = false;
                                    pre_captured_pages.clear();
                                }
                                None => {}
                            }
                        }
                    } else if status.pages > target_page.get() {
                        if let Some(guard) = stage_guard.take() {
                            let _ = guard.cancel();
                        }
                        owner.discard();
                        return Err(CachedRetainedPreviewError::Retained(
                            RetainedPreviewError::TargetPageOvershot {
                                requested_page: target_page.get(),
                                actual_pages: status.pages,
                            },
                        ));
                    }
                }
                Ok(RunUntil::Finished(status)) => {
                    if let Some(guard) = stage_guard.take() {
                        let _ = guard.cancel();
                    }
                    let terminal_bytes = owner.terminal_bytes().map(|bytes| bytes.to_vec());
                    let observed_inputs = super::cli_preview::extract_observed_local_inputs(
                        &owner,
                        &session.env().cwd,
                    );
                    owner.discard();
                    return Err(CachedRetainedPreviewError::DocumentEndedBeforeTarget {
                        requested_page: target_page.get(),
                        actual_pages: status.pages,
                        exit_failure: status.exit_failure,
                        terminal_bytes,
                        observed_inputs,
                    });
                }
                Err(error) => {
                    if let Some(guard) = stage_guard.take() {
                        let _ = guard.cancel();
                    }
                    owner.discard();
                    return Err(CachedRetainedPreviewError::Retained(
                        RetainedPreviewError::Continue(error),
                    ));
                }
            }
        }

        if owner.status().pages < target_page.get() {
            let status = match owner.try_continue_until(target_page) {
                Ok(RunUntil::Paused(status)) => status,
                Ok(RunUntil::Finished(status)) => {
                    if let Some(guard) = stage_guard.take() {
                        let _ = guard.cancel();
                    }
                    let terminal_bytes = owner.terminal_bytes().map(|bytes| bytes.to_vec());
                    let observed_inputs = super::cli_preview::extract_observed_local_inputs(
                        &owner,
                        &session.env().cwd,
                    );
                    owner.discard();
                    return Err(CachedRetainedPreviewError::DocumentEndedBeforeTarget {
                        requested_page: target_page.get(),
                        actual_pages: status.pages,
                        exit_failure: status.exit_failure,
                        terminal_bytes,
                        observed_inputs,
                    });
                }
                Err(error) => {
                    if let Some(guard) = stage_guard.take() {
                        let _ = guard.cancel();
                    }
                    owner.discard();
                    return Err(CachedRetainedPreviewError::Retained(
                        RetainedPreviewError::Continue(error),
                    ));
                }
            };
            if status.exit_failure {
                if let Some(guard) = stage_guard.take() {
                    let _ = guard.cancel();
                }
                let terminal_bytes = owner.terminal_bytes().map(|bytes| bytes.to_vec());
                let observed_inputs =
                    super::cli_preview::extract_observed_local_inputs(&owner, &session.env().cwd);
                owner.discard();
                return Err(CachedRetainedPreviewError::TexError {
                    status,
                    terminal_bytes,
                    observed_inputs,
                });
            }
            if status.pages != target_page.get() {
                if let Some(guard) = stage_guard.take() {
                    let _ = guard.cancel();
                }
                owner.discard();
                return Err(CachedRetainedPreviewError::Retained(
                    RetainedPreviewError::TargetPageOvershot {
                        requested_page: target_page.get(),
                        actual_pages: status.pages,
                    },
                ));
            }
        }
        t_continue.elapsed()
    };

    let t_export = Instant::now();
    let preview = match owner.export_last_shipped_page_preview() {
        Ok(preview) => preview,
        Err(error) => {
            if let Some(guard) = stage_guard.take() {
                let _ = guard.cancel();
            }
            owner.discard();
            return Err(CachedRetainedPreviewError::Retained(
                RetainedPreviewError::Export(error),
            ));
        }
    };
    let export = t_export.elapsed();

    if preview.page_number != target_page.get() as usize {
        if let Some(guard) = stage_guard.take() {
            let _ = guard.cancel();
        }
        owner.discard();
        return Err(CachedRetainedPreviewError::Retained(
            RetainedPreviewError::TargetPageOvershot {
                requested_page: target_page.get(),
                actual_pages: preview.page_number as i32,
            },
        ));
    }

    let t_raster = Instant::now();
    let (raster, raster_cache_hit) = match raster_backend.rasterize_preview(&preview, raster_request)
    {
        Ok(res) => res,
        Err(error) => {
            if let Some(guard) = stage_guard.take() {
                let _ = guard.cancel();
            }
            owner.discard();
            return Err(CachedRetainedPreviewError::Retained(
                RetainedPreviewError::Raster(error),
            ));
        }
    };
    let raster_elapsed = t_raster.elapsed();

    let tail = match stage_guard {
        Some(guard) => {
            let (pool, branch_token) = guard.into_parts();
            CachedRetainedPreviewTail::PendingRefresh(PendingRetainedRefresh {
                pool: Some(pool),
                owner: Some(owner),
                branch_token,
                plan: refresh_plan.expect("stage_guard requires refresh_plan"),
                preamble_captured,
                pre_captured_pages,
            })
        }
        None => CachedRetainedPreviewTail::Owner(owner),
    };

    Ok(CachedRetainedPreviewOutcome {
        selected_id,
        selected_captured_pages,
        used_exact_target: exact_target_hit,
        preamble_captured,
        preview,
        raster,
        raster_cache_hit,
        timings: RetainedPreviewTimings {
            select,
            instantiate,
            continue_to_page,
            export,
            raster: raster_elapsed,
        },
        tail,
    })
}

impl CompileAttempt {
    /// If the completed document introduced document-level PDF semantics that
    /// invalidate an earlier paused one-page preview (e.g. late `/OCProperties`,
    /// late `\pdfpagesattr`, late `\pdfnames`/`\pdftrailer`, or unsafe
    /// `openaction`), returns the refusal reason.
    pub(crate) fn completed_preview_semantics_error(&self) -> Option<&str> {
        self.vm.completed_preview_semantics_error.as_deref()
    }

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
        let preview_catalog_toks =
            validated_preview_catalog_tokens(self.vm.pdf_meta.catalog_toks.as_ref())?;
        if let Some(action_id) = self.vm.pdf_meta.catalog_openaction {
            validate_preview_openaction(&self.vm.state.pdf_objects, action_id)?;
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
            || live_objects.has_body(selection.parent_object)
        {
            return Err(PreviewExportError::NonFrozenPage(format!(
                "selected page parent Pages object {} is already finalized",
                selection.parent_object.0
            )));
        }

        let content_id = page_indirect_ref(&page_body, b"/Contents").ok_or_else(|| {
            PreviewExportError::NonFrozenPage(
                "selected page /Contents indirect reference is missing".into(),
            )
        })?;
        if !live_objects.object_used(content_id) || !live_objects.has_body(content_id) {
            return Err(PreviewExportError::NonFrozenPage(format!(
                "selected page /Contents object {} is not committed",
                content_id.0
            )));
        }
        let resources_id = page_indirect_ref(&page_body, b"/Resources").ok_or_else(|| {
            PreviewExportError::NonFrozenPage(
                "selected page /Resources indirect reference is missing".into(),
            )
        })?;
        if !live_objects.object_used(resources_id) || !live_objects.has_body(resources_id) {
            return Err(PreviewExportError::NonFrozenPage(format!(
                "selected page /Resources object {} is not committed",
                resources_id.0
            )));
        }
        let parent_refs = all_page_indirect_refs(&page_body, b"/Parent");
        if parent_refs.as_slice() != [selection.parent_object] {
            return Err(PreviewExportError::NonFrozenPage(format!(
                "selected page /Parent references {:?} do not match expected {}",
                parent_refs, selection.parent_object.0
            )));
        }
        if !body_has_key(&page_body, b"/MediaBox") {
            return Err(PreviewExportError::UnsupportedSemantics(
                "selected page dictionary has no explicit /MediaBox (inherited page box unsupported)".into(),
            ));
        }
        let viewport_size_bp = if selection.has_custom_attrs {
            None
        } else {
            generated_media_box_whole_points(&page_body)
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

        let resource_cache = self.vm.host.pdf_resource_cache();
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
                preview_catalog_toks.as_deref(),
                resource_cache,
            )
            .map_err(PreviewExportError::Finalization)?
        } else {
            None
        };

        let (bytes, monochrome_only) = match fast_bytes {
            Some((bytes, monochrome_only)) => (bytes, monochrome_only),
            None => {
                let mut preview_objects = live_objects.clone_for_preview_finalization();
                preview_objects.set_stream_compress_level(live_compress);
                let mut preview_font_cache = self.vm.pdf_font_cache.clone_for_finalization();
                let bytes = doc
                    .finish_one_page_preview(
                        &selection,
                        &mut preview_objects,
                        gentounicode,
                        &self.vm.pdf.glyph_to_unicode,
                        &mut preview_font_cache,
                        font_attrs,
                        omit_charset,
                        preview_catalog_toks.as_deref(),
                        resource_cache,
                    )
                    .map_err(PreviewExportError::Finalization)?;
                (bytes, false)
            }
        };

        let requires_tail_verification =
            preview_catalog_toks.is_some() || self.vm.pdf_meta.catalog_openaction.is_some();

        Ok(PausedPagePreview {
            bytes,
            page_number: selection.page_number,
            page_object: selection.page_object,
            parent_object: selection.parent_object,
            continuity_request_epoch,
            continuity_head,
            continuity_generation,
            viewport_size_bp,
            monochrome_only,
            requires_tail_verification,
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

fn is_safe_catalog_ws(byte: u8) -> bool {
    matches!(byte, b' ' | b'\n' | b'\r' | b'\t' | 0x0c)
}

fn parse_plain_ascii_pdf_name<'a>(bytes: &'a [u8], pos: &mut usize) -> Option<&'a [u8]> {
    if bytes.get(*pos) != Some(&b'/') {
        return None;
    }
    let start = *pos;
    *pos += 1;
    let name_start = *pos;
    while let Some(&b) = bytes.get(*pos) {
        if b.is_ascii_alphabetic() {
            *pos += 1;
        } else {
            break;
        }
    }
    if *pos == name_start {
        return None;
    }
    if let Some(&next) = bytes.get(*pos) {
        if !is_safe_catalog_ws(next) && next != b'/' {
            return None;
        }
    }
    Some(&bytes[start..*pos])
}

/// Validate `\pdfcatalog` tokens for one-page preview export and return their
/// exact raw PDF dictionary bytes to emit verbatim (never stripped).
///
/// Only self-contained, non-drawing viewer-UI catalog entries (`/PageMode` and
/// `/PageLayout` with standard ISO 32000-1 Table 28 name values, at most once
/// each, composed exclusively of plain character tokens without control
/// sequences, macro parameters, `#` hex escapes, comments, or indirect
/// references) are admitted. Every other `\pdfcatalog` payload fails closed.
pub(super) fn validated_preview_catalog_tokens(
    catalog_toks: Option<&TokenList>,
) -> Result<Option<Vec<u8>>, PreviewExportError> {
    let Some(toks) = catalog_toks else {
        return Ok(None);
    };
    if toks.is_empty() {
        return Ok(None);
    }
    let reject = || {
        PreviewExportError::UnsupportedSemantics(
            "non-empty \\pdfcatalog tokens may affect page drawing semantics".into(),
        )
    };
    if toks.len() > 4096 {
        return Err(reject());
    }

    let mut bytes = Vec::with_capacity(toks.len());
    for &tok in toks.as_slice() {
        match tok.kind() {
            TokenKind::Char(
                LEFT_BRACE | RIGHT_BRACE | MATH_SHIFT | TAB_MARK | SUP_MARK | SUB_MARK | SPACER
                | LETTER | OTHER_CHAR,
                byte,
            ) if byte.is_ascii() && byte != 0 => bytes.push(byte),
            _ => return Err(reject()),
        }
    }

    let mut pos = 0usize;
    let mut seen_page_mode = false;
    let mut seen_page_layout = false;
    while pos < bytes.len() && is_safe_catalog_ws(bytes[pos]) {
        pos += 1;
    }
    while pos < bytes.len() {
        let key = parse_plain_ascii_pdf_name(&bytes, &mut pos).ok_or_else(reject)?;
        while pos < bytes.len() && is_safe_catalog_ws(bytes[pos]) {
            pos += 1;
        }
        let val = parse_plain_ascii_pdf_name(&bytes, &mut pos).ok_or_else(reject)?;
        match (key, val) {
            (
                b"/PageMode",
                b"/UseNone" | b"/UseOutlines" | b"/UseThumbs" | b"/FullScreen" | b"/UseAttachments",
            ) => {
                if seen_page_mode {
                    return Err(reject());
                }
                seen_page_mode = true;
            }
            (
                b"/PageLayout",
                b"/SinglePage"
                | b"/OneColumn"
                | b"/TwoColumnLeft"
                | b"/TwoColumnRight"
                | b"/TwoPageLeft"
                | b"/TwoPageRight",
            ) => {
                if seen_page_layout {
                    return Err(reject());
                }
                seen_page_layout = true;
            }
            _ => return Err(reject()),
        }
        while pos < bytes.len() && is_safe_catalog_ws(bytes[pos]) {
            pos += 1;
        }
    }

    Ok(Some(bytes))
}

fn skip_safe_ws(bytes: &[u8], pos: &mut usize) {
    while *pos < bytes.len() && is_safe_catalog_ws(bytes[*pos]) {
        *pos += 1;
    }
}

fn consume_bytes(bytes: &[u8], pos: &mut usize, lit: &[u8]) -> bool {
    if bytes[*pos..].starts_with(lit) {
        *pos += lit.len();
        true
    } else {
        false
    }
}

fn parse_uint(bytes: &[u8], pos: &mut usize) -> Option<u32> {
    let start = *pos;
    while *pos < bytes.len() && bytes[*pos].is_ascii_digit() {
        *pos += 1;
    }
    if *pos == start {
        return None;
    }
    std::str::from_utf8(&bytes[start..*pos]).ok()?.parse().ok()
}

fn parse_pdf_number(bytes: &[u8], pos: &mut usize) -> bool {
    let start = *pos;
    if matches!(bytes.get(*pos), Some(b'+' | b'-')) {
        *pos += 1;
    }
    let mut digits = 0usize;
    while *pos < bytes.len() && bytes[*pos].is_ascii_digit() {
        *pos += 1;
        digits += 1;
    }
    if bytes.get(*pos) == Some(&b'.') {
        *pos += 1;
        while *pos < bytes.len() && bytes[*pos].is_ascii_digit() {
            *pos += 1;
            digits += 1;
        }
    }
    if digits == 0 {
        *pos = start;
        return false;
    }
    if let Some(&next) = bytes.get(*pos) {
        if !is_safe_catalog_ws(next) && !is_pdf_delim(next) {
            *pos = start;
            return false;
        }
    }
    true
}

fn parse_pdf_number_or_null(bytes: &[u8], pos: &mut usize) -> bool {
    if consume_bytes(bytes, pos, b"null") {
        if let Some(&next) = bytes.get(*pos) {
            if !is_safe_catalog_ws(next) && !is_pdf_delim(next) {
                *pos -= 4;
                return false;
            }
        }
        return true;
    }
    parse_pdf_number(bytes, pos)
}

fn parse_pdf_literal_string(bytes: &[u8], pos: &mut usize) -> bool {
    if bytes.get(*pos) != Some(&b'(') {
        return false;
    }
    *pos += 1;
    let mut depth = 1usize;
    while *pos < bytes.len() {
        match bytes[*pos] {
            b'\\' => {
                *pos += 1;
                if *pos >= bytes.len() {
                    return false;
                }
                *pos += 1;
            }
            b'(' => {
                depth += 1;
                *pos += 1;
            }
            b')' => {
                depth -= 1;
                *pos += 1;
                if depth == 0 {
                    return true;
                }
            }
            _ => *pos += 1,
        }
    }
    false
}

fn parse_pdf_hex_string(bytes: &[u8], pos: &mut usize) -> bool {
    if bytes.get(*pos) != Some(&b'<') || bytes.get(*pos + 1) == Some(&b'<') {
        return false;
    }
    *pos += 1;
    while *pos < bytes.len() {
        let b = bytes[*pos];
        if b == b'>' {
            *pos += 1;
            return true;
        }
        if b.is_ascii_hexdigit() || is_safe_catalog_ws(b) {
            *pos += 1;
        } else {
            return false;
        }
    }
    false
}

fn parse_pdf_name_in_dict<'a>(bytes: &'a [u8], pos: &mut usize) -> Option<&'a [u8]> {
    if bytes.get(*pos) != Some(&b'/') {
        return None;
    }
    let start = *pos;
    *pos += 1;
    let name_start = *pos;
    while let Some(&b) = bytes.get(*pos) {
        if b.is_ascii_alphabetic() {
            *pos += 1;
        } else {
            break;
        }
    }
    if *pos == name_start {
        return None;
    }
    if let Some(&next) = bytes.get(*pos) {
        if !is_safe_catalog_ws(next) && !is_pdf_delim(next) {
            return None;
        }
    }
    Some(&bytes[start..*pos])
}

/// Strictly parse an ISO 32000-1 Table 159 self-contained `/PageLabels`
/// number tree (`<< /Nums [ (<int> << (/S /D|/R|/r|/A|/a | /P (...)|<hex> | /St <pos-int>)* >>)* ] >>`)
/// with zero indirect references, comments, or unknown keys.
fn parse_safe_page_labels_dict(bytes: &[u8], pos: &mut usize) -> bool {
    skip_safe_ws(bytes, pos);
    if !consume_bytes(bytes, pos, b"<<") {
        return false;
    }
    skip_safe_ws(bytes, pos);
    if parse_pdf_name_in_dict(bytes, pos) != Some(b"/Nums") {
        return false;
    }
    skip_safe_ws(bytes, pos);
    if !consume_bytes(bytes, pos, b"[") {
        return false;
    }
    loop {
        skip_safe_ws(bytes, pos);
        if consume_bytes(bytes, pos, b"]") {
            break;
        }
        if parse_uint(bytes, pos).is_none() {
            return false;
        }
        skip_safe_ws(bytes, pos);
        if !consume_bytes(bytes, pos, b"<<") {
            return false;
        }
        let mut seen_s = false;
        let mut seen_p = false;
        let mut seen_st = false;
        loop {
            skip_safe_ws(bytes, pos);
            if consume_bytes(bytes, pos, b">>") {
                break;
            }
            let Some(k) = parse_pdf_name_in_dict(bytes, pos) else {
                return false;
            };
            skip_safe_ws(bytes, pos);
            match k {
                b"/S" => {
                    if seen_s {
                        return false;
                    }
                    let Some(style) = parse_pdf_name_in_dict(bytes, pos) else {
                        return false;
                    };
                    if !matches!(style, b"/D" | b"/R" | b"/r" | b"/A" | b"/a") {
                        return false;
                    }
                    seen_s = true;
                }
                b"/P" => {
                    if seen_p {
                        return false;
                    }
                    if !(parse_pdf_literal_string(bytes, pos) || parse_pdf_hex_string(bytes, pos)) {
                        return false;
                    }
                    seen_p = true;
                }
                b"/St" => {
                    if seen_st {
                        return false;
                    }
                    let Some(start_num) = parse_uint(bytes, pos) else {
                        return false;
                    };
                    if start_num == 0 {
                        return false;
                    }
                    seen_st = true;
                }
                _ => return false,
            }
        }
    }
    skip_safe_ws(bytes, pos);
    consume_bytes(bytes, pos, b">>")
}

/// Validate `\pdfcatalog` tokens on a *completed* document before committed
/// preview publication. In addition to pause-time `/PageMode` and `/PageLayout`,
/// allows self-contained `/PageLabels` number trees (which `hyperref` appends
/// in `\AddToHook{enddocument/afteraux}` and which never affect page drawing).
/// Rejects `/OCProperties`, `/OutputIntents`, `/AcroForm`, `/NeedsRendering`,
/// `/ViewerPreferences`, indirect references, duplicate keys, comments, etc.
pub(super) fn validated_completed_catalog_tokens(
    catalog_toks: Option<&TokenList>,
) -> Result<(), PreviewExportError> {
    let Some(toks) = catalog_toks else {
        return Ok(());
    };
    if toks.is_empty() {
        return Ok(());
    }
    let reject = || {
        PreviewExportError::UnsupportedSemantics(
            "non-empty \\pdfcatalog tokens may affect page drawing semantics".into(),
        )
    };
    if toks.len() > 65536 {
        return Err(reject());
    }

    let mut bytes = Vec::with_capacity(toks.len());
    for &tok in toks.as_slice() {
        match tok.kind() {
            TokenKind::Char(
                LEFT_BRACE | RIGHT_BRACE | MATH_SHIFT | TAB_MARK | SUP_MARK | SUB_MARK | SPACER
                | LETTER | OTHER_CHAR,
                byte,
            ) if byte.is_ascii() && byte != 0 => bytes.push(byte),
            _ => return Err(reject()),
        }
    }

    let mut pos = 0usize;
    let mut seen_page_mode = false;
    let mut seen_page_layout = false;
    let mut seen_page_labels = false;
    skip_safe_ws(&bytes, &mut pos);
    while pos < bytes.len() {
        let key = parse_pdf_name_in_dict(&bytes, &mut pos).ok_or_else(reject)?;
        skip_safe_ws(&bytes, &mut pos);
        match key {
            b"/PageMode" => {
                if seen_page_mode {
                    return Err(reject());
                }
                let val = parse_pdf_name_in_dict(&bytes, &mut pos).ok_or_else(reject)?;
                if !matches!(
                    val,
                    b"/UseNone"
                        | b"/UseOutlines"
                        | b"/UseThumbs"
                        | b"/FullScreen"
                        | b"/UseAttachments"
                ) {
                    return Err(reject());
                }
                seen_page_mode = true;
            }
            b"/PageLayout" => {
                if seen_page_layout {
                    return Err(reject());
                }
                let val = parse_pdf_name_in_dict(&bytes, &mut pos).ok_or_else(reject)?;
                if !matches!(
                    val,
                    b"/SinglePage"
                        | b"/OneColumn"
                        | b"/TwoColumnLeft"
                        | b"/TwoColumnRight"
                        | b"/TwoPageLeft"
                        | b"/TwoPageRight"
                ) {
                    return Err(reject());
                }
                seen_page_layout = true;
            }
            b"/PageLabels" => {
                if seen_page_labels || !parse_safe_page_labels_dict(&bytes, &mut pos) {
                    return Err(reject());
                }
                seen_page_labels = true;
            }
            _ => return Err(reject()),
        }
        skip_safe_ws(&bytes, &mut pos);
    }
    Ok(())
}

/// Audit a `\pdfcatalog ... openaction ...` action object.
///
/// One-page visual preview suppresses `/OpenAction` navigation (as documented
/// for the visual-only preview seam), so only pure internal `/S /GoTo`
/// navigation destinations (`<< /S /GoTo /D ... >>` with no `/Next`, `/F`,
/// `/JavaScript`, `/SetOCGState`, `/Launch`, `/URI`, `/Hide`, or other keys)
/// are admitted. Arbitrary `openaction user {...}` or side-effecting actions
/// fail closed.
pub(super) fn validate_preview_openaction(
    objects: &crate::pdf::object::ObjectStore,
    action_id: PdfObjId,
) -> Result<(), PreviewExportError> {
    let reject = || {
        PreviewExportError::UnsupportedSemantics(
            "unsupported \\pdfcatalog openaction (only internal /GoTo navigation is admitted by one-page preview)".into(),
        )
    };
    if !objects.object_used(action_id) {
        return Err(reject());
    }
    let body = objects.object_body(action_id).ok_or_else(reject)?;
    if !validate_safe_goto_action_bytes(&body) {
        return Err(reject());
    }
    Ok(())
}

fn validate_safe_goto_action_bytes(bytes: &[u8]) -> bool {
    let mut pos = 0usize;
    skip_safe_ws(bytes, &mut pos);
    if !consume_bytes(bytes, &mut pos, b"<<") {
        return false;
    }
    let mut seen_s = false;
    let mut seen_d = false;
    loop {
        skip_safe_ws(bytes, &mut pos);
        if consume_bytes(bytes, &mut pos, b">>") {
            break;
        }
        let Some(key) = parse_pdf_name_in_dict(bytes, &mut pos) else {
            return false;
        };
        skip_safe_ws(bytes, &mut pos);
        match key {
            b"/S" => {
                if seen_s || parse_pdf_name_in_dict(bytes, &mut pos) != Some(b"/GoTo") {
                    return false;
                }
                seen_s = true;
            }
            b"/D" => {
                if seen_d {
                    return false;
                }
                if consume_bytes(bytes, &mut pos, b"[") {
                    skip_safe_ws(bytes, &mut pos);
                    if parse_uint(bytes, &mut pos).is_none() {
                        return false;
                    }
                    skip_safe_ws(bytes, &mut pos);
                    if parse_uint(bytes, &mut pos) != Some(0) {
                        return false;
                    }
                    skip_safe_ws(bytes, &mut pos);
                    if !consume_bytes(bytes, &mut pos, b"R") {
                        return false;
                    }
                    skip_safe_ws(bytes, &mut pos);
                    let Some(fit) = parse_pdf_name_in_dict(bytes, &mut pos) else {
                        return false;
                    };
                    match fit {
                        b"/Fit" | b"/FitB" => {}
                        b"/FitH" | b"/FitV" | b"/FitBH" | b"/FitBV" => {
                            skip_safe_ws(bytes, &mut pos);
                            if bytes.get(pos) != Some(&b']')
                                && !parse_pdf_number_or_null(bytes, &mut pos)
                            {
                                return false;
                            }
                        }
                        b"/XYZ" => {
                            for _ in 0..3 {
                                skip_safe_ws(bytes, &mut pos);
                                if !parse_pdf_number_or_null(bytes, &mut pos) {
                                    return false;
                                }
                            }
                        }
                        b"/FitR" => {
                            for _ in 0..4 {
                                skip_safe_ws(bytes, &mut pos);
                                if !parse_pdf_number(bytes, &mut pos) {
                                    return false;
                                }
                            }
                        }
                        _ => return false,
                    }
                    skip_safe_ws(bytes, &mut pos);
                    if !consume_bytes(bytes, &mut pos, b"]") {
                        return false;
                    }
                } else if bytes.get(pos) == Some(&b'(') {
                    if !parse_pdf_literal_string(bytes, &mut pos) {
                        return false;
                    }
                } else if parse_uint(bytes, &mut pos).is_some() {
                    skip_safe_ws(bytes, &mut pos);
                    if parse_uint(bytes, &mut pos) != Some(0) {
                        return false;
                    }
                    skip_safe_ws(bytes, &mut pos);
                    if !consume_bytes(bytes, &mut pos, b"R") {
                        return false;
                    }
                } else {
                    return false;
                }
                seen_d = true;
            }
            _ => return false,
        }
    }
    skip_safe_ws(bytes, &mut pos);
    pos == bytes.len() && seen_s && seen_d
}

/// Evaluate document-level preview semantics right before `finish_pdf_output`
/// consumes `vm.pdf_meta`, so committed preview publication can fail closed if
/// tail execution after the preview pause added unsafe document semantics (e.g.
/// late `\pdfcatalog{/OCProperties ...}`, late `\pdfpagesattr`, late `\pdfnames`,
/// late `\pdftrailer`, or unsafe `openaction`).
pub(crate) fn check_completed_document_preview_semantics(vm: &crate::Vm) -> Result<(), String> {
    if !vm.eqtb.toks_par(PDF_PAGES_ATTR_LOC).is_empty() {
        return Err(
            "non-empty \\pdfpagesattr inherited page attributes cannot be established by one-page preview".into(),
        );
    }
    let unwrap_reason = |err: PreviewExportError| match err {
        PreviewExportError::UnsupportedSemantics(reason) => reason,
        other => other.to_string(),
    };
    validated_completed_catalog_tokens(vm.pdf_meta.catalog_toks.as_ref())
        .map_err(unwrap_reason)?;
    if let Some(action_id) = vm.pdf_meta.catalog_openaction {
        validate_preview_openaction(&vm.state.pdf_objects, action_id).map_err(unwrap_reason)?;
    }
    if vm
        .pdf_meta
        .names_toks
        .as_ref()
        .is_some_and(|toks| !toks.is_empty())
    {
        return Err("non-empty \\pdfnames tokens are unsupported by one-page preview".into());
    }
    if vm
        .pdf_meta
        .trailer_toks
        .as_ref()
        .is_some_and(|toks| !toks.is_empty())
    {
        return Err("non-empty \\pdftrailer tokens are unsupported by one-page preview".into());
    }
    // Image color spaces are checked at the pause. Images registered
    // only afterward do not affect the already shipped page.
    Ok(())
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
