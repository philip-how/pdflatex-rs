//! Focused correctness, fail-closed refusal, and paired release timing tests
//! for crate-private retained-checkpoint page preview (`preview_page_from_retention`).

use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::time::Instant;

use super::preview_tests::{
    assert_committed_matches_oracle, build_article_template, disk_request, median_u128,
    require_format, run_clean_oracle, ARTICLE_SOURCE, EDITED_MARKERS, ORIGINAL_MARKER, PDFTOPPM,
};
use super::retention::{
    CandidateRejection, PromoteError, RetainOutcome, RetentionId, SelectionFailureKind,
    SelectionOutcome, SnapshotRetention, StageError,
};
use super::snapshot::{RunToken, RunUntil, ShippedPageTarget, SnapshotBoundary};
use super::snapshot_tests::{copy_tree_preserving, record_files, scratch, terminal};
use super::*;

const PROTOTYPE_WORKER_PATH: &str = "/var/tmp/lrs-warm-poppler-worker-2026-12-05/lrs-poppler-worker";
const FIXTURE_02010_DIR: &str =
    "/home/philip/.cache/latex-rs-perf-fontfor-2026-11-14/verification/runs/arxiv-2401.02010/candidate";

fn continuity_profile() -> SessionProfile {
    SessionProfile {
        clock: ClockProfile::Fixed {
            secs: 946_684_800,
            micros: 0,
        },
        observation: ObservationPolicy::FieldSensitive,
        continuity: ContinuityPolicy::Enabled,
        ..SessionProfile::default()
    }
}

fn resolve_worker_binary() -> Option<PathBuf> {
    if let Some(path) = std::env::var_os("LRS_POPPLER_WORKER") {
        let path = PathBuf::from(path);
        assert!(
            path.is_file(),
            "LRS_POPPLER_WORKER points to missing file: {}",
            path.display()
        );
        return Some(path);
    }
    let proto = PathBuf::from(PROTOTYPE_WORKER_PATH);
    proto.is_file().then_some(proto)
}

fn rasterize_oracle_page(
    pdf_bytes: &[u8],
    page: usize,
    request: PreviewRasterRequest,
    tmp_pdf: &Path,
) -> PreviewRasterResult {
    std::fs::write(tmp_pdf, pdf_bytes).expect("write oracle pdf");
    let page_str = page.to_string();
    let dpi_str = request.dpi.to_string();
    let mut cmd = Command::new(PDFTOPPM);
    cmd.args(["-r", &dpi_str, "-f", &page_str, "-l", &page_str, "-singlefile"]);
    if let PreviewRasterRegion::Viewport(vp) = request.region {
        cmd.args([
            "-x",
            &vp.x.to_string(),
            "-y",
            &vp.y.to_string(),
            "-W",
            &vp.width.to_string(),
            "-H",
            &vp.height.to_string(),
        ]);
    }
    cmd.arg(tmp_pdf);
    let output = cmd.output().expect("pdftoppm oracle");
    assert!(
        output.status.success(),
        "pdftoppm oracle page {page} failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    super::preview_raster::parse_p6_to_rgba(
        &output.stdout,
        request,
        PreviewRasterLimits::default(),
    )
    .expect("decode oracle P6")
}

fn retain_paused(
    pool: &mut SnapshotRetention,
    session: &Session,
    owner: &mut CompileAttempt,
) -> RetentionId {
    let snap = Arc::new(owner.snapshot().expect("capture snapshot"));
    match pool.retain(session, snap).expect("retain snapshot") {
        RetainOutcome::Retained { id, .. } | RetainOutcome::AlreadyRetained(id) => id,
    }
}

struct ArticlePoolChain {
    run_dir: PathBuf,
    session: Session,
    run_token: RunToken,
    pool: SnapshotRetention,
    id_p0: RetentionId,
    id_p1: RetentionId,
    id_p2: RetentionId,
}

fn start_article_pool_chain(
    format: &Path,
    template: &Path,
    root: &Path,
    name: &str,
) -> ArticlePoolChain {
    let run_dir = root.join(name);
    copy_tree_preserving(template, &run_dir);
    let session = Session::new(format, &run_dir, continuity_profile()).expect("continuity session");
    let mut p0 = session.start(disk_request()).expect("p0 start");
    let run_token = p0.run_token().expect("run token").clone();
    let mut pool = SnapshotRetention::new(NonZeroUsize::new(4).unwrap());

    match p0
        .try_run_until(SnapshotBoundary::EndPreamble)
        .expect("pause EndPreamble")
    {
        RunUntil::Paused(status) => assert_eq!(status.pages, 0),
        RunUntil::Finished(status) => panic!("finished before EndPreamble: {status:?}"),
    }
    let id_p0 = retain_paused(&mut pool, &session, &mut p0);

    match p0
        .try_continue_until(ShippedPageTarget::new(1).unwrap())
        .expect("pause page 1")
    {
        RunUntil::Paused(status) => assert_eq!(status.pages, 1),
        RunUntil::Finished(status) => panic!("finished before page 1: {status:?}"),
    }
    let id_p1 = retain_paused(&mut pool, &session, &mut p0);

    match p0
        .try_continue_until(ShippedPageTarget::new(2).unwrap())
        .expect("pause page 2")
    {
        RunUntil::Paused(status) => assert_eq!(status.pages, 2),
        RunUntil::Finished(status) => panic!("finished before page 2: {status:?}"),
    }
    let id_p2 = retain_paused(&mut pool, &session, &mut p0);

    let final_status = p0.try_continue().expect("p0 finish");
    assert!(!final_status.exit_failure && final_status.pages == 3);
    let committed = p0.commit().expect("p0 commit");
    assert_eq!(committed.continuity_head, Some(1));
    assert_eq!(pool.len(), 3);

    ArticlePoolChain {
        run_dir,
        session,
        run_token,
        pool,
        id_p0,
        id_p1,
        id_p2,
    }
}

#[cfg(target_os = "linux")]
#[test]
fn retained_preview_late_edit_and_prefix_fallback_match_oracle() {
    let Some(format) = require_format() else {
        return;
    };
    assert!(Path::new(PDFTOPPM).is_file(), "pdftoppm missing at {PDFTOPPM}");

    let root = scratch("retained-preview-correctness");
    let template = build_article_template(&format, &root);
    let chain = start_article_pool_chain(&format, &template, &root, "live");

    let vp = PixelViewport {
        x: 180,
        y: 260,
        width: 900,
        height: 600,
    };
    let req = PreviewRasterRequest::viewport(150, vp);
    let mut backend = PreviewRasterBackend::SingleShot(PopplerPreviewRasterizer::new());
    let target_1 = ShippedPageTarget::new(1).unwrap();
    let target_2 = ShippedPageTarget::new(2).unwrap();

    // 1. Late edit on page 2 -> selects page-1 checkpoint (never page 2), matches clean oracle
    //    pixels and same-owner final committed publication.
    let edited_p2 = ARTICLE_SOURCE.replace(ORIGINAL_MARKER, EDITED_MARKERS[0]);
    std::fs::write(chain.run_dir.join("main.tex"), &edited_p2).expect("write page-2 edit");
    let oracle_p2 = run_clean_oracle(&format, &chain.run_dir, &root, "oracle-p2");
    let oracle_p2_rgba = rasterize_oracle_page(
        &oracle_p2.pdf_bytes,
        2,
        req,
        &root.join("oracle-p2.pdf"),
    );

    let files_before_preview = record_files(&chain.run_dir);
    chain
        .session
        .request_source_revision(&disk_request())
        .expect("request page-2 edit");
    let mut result_p2 = preview_page_from_retention(
        &chain.pool,
        &chain.session,
        &chain.run_token,
        EditedInput::Disk,
        target_2,
        &mut backend,
        req,
    )
    .expect("preview page 2");

    assert_eq!(result_p2.selected_id, chain.id_p1);
    assert_eq!(result_p2.selected_captured_pages, 1);
    assert_eq!(result_p2.preview.page_number, 2);
    assert_eq!(result_p2.owner.phase(), AttemptPhase::Paused);
    assert_eq!(result_p2.owner.status().pages, 2);
    assert_eq!(chain.pool.len(), 3);
    assert_eq!(chain.pool.generation(), 0);
    assert!(!chain.pool.has_staged());
    assert_eq!(chain.session.continuity_head(), Some(1));
    assert_eq!(
        files_before_preview,
        record_files(&chain.run_dir),
        "preview must not publish or touch durable files"
    );
    assert_eq!(
        result_p2.raster.rgba, oracle_p2_rgba.rgba,
        "page-2 late edit preview pixels must match clean oracle bit-for-bit"
    );

    // Caller finishes and commits the returned paused owner.
    let status_p2 = result_p2.owner.try_continue().expect("continue page-2 edit");
    assert!(!status_p2.exit_failure && status_p2.pages == 3);
    let term_p2 = terminal(&result_p2.owner);
    let committed_p2 = result_p2.owner.commit().expect("commit page-2 edit");
    assert_eq!(committed_p2.continuity_head, Some(2));
    assert_committed_matches_oracle(&committed_p2, &term_p2, &oracle_p2, "late edit page 2");

    // 2. Late edit on page 3 -> unbounded select() would pick page 2, but previewing page 2
    //    must filter out the at-target page-2 snapshot before ranking and pick page 1; previewing
    //    page 1 must filter out both page 2 and page 1 and pick EndPreamble (page 0).
    let edited_p3 = ARTICLE_SOURCE.replace(
        "Page three text. No preview.",
        "Page three EDITED text. No preview.",
    );
    std::fs::write(chain.run_dir.join("main.tex"), &edited_p3).expect("write page-3 edit");
    let oracle_p3 = run_clean_oracle(&format, &chain.run_dir, &root, "oracle-p3");
    let oracle_p3_page2 = rasterize_oracle_page(
        &oracle_p3.pdf_bytes,
        2,
        req,
        &root.join("oracle-p3-page2.pdf"),
    );
    let oracle_p3_page1 = rasterize_oracle_page(
        &oracle_p3.pdf_bytes,
        1,
        req,
        &root.join("oracle-p3-page1.pdf"),
    );
    chain
        .session
        .request_source_revision(&disk_request())
        .expect("request page-3 edit");

    // Confirm unbounded select chooses page 2 (so page-2 prefix truly matches).
    match chain
        .pool
        .select(&chain.session, &chain.run_token, EditedInput::Disk)
    {
        SelectionOutcome::Selected(sel) => {
            assert_eq!(sel.id, chain.id_p2);
            assert_eq!(sel.snapshot.shipped_pages(), 2);
        }
        SelectionOutcome::NotSelected(failure) => {
            panic!("expected unbounded select to pick page 2, got {failure:?}")
        }
    }

    // Previewing page 2 must NEVER choose at-target page 2; must pick page 1.
    let files_before_p3_discard = record_files(&chain.run_dir);
    let result_p3_page2 = preview_page_from_retention(
        &chain.pool,
        &chain.session,
        &chain.run_token,
        EditedInput::Disk,
        target_2,
        &mut backend,
        req,
    )
    .expect("preview page 2 on page-3 edit");
    assert_eq!(result_p3_page2.selected_id, chain.id_p1);
    assert_eq!(result_p3_page2.selected_captured_pages, 1);
    assert_eq!(result_p3_page2.preview.page_number, 2);
    assert_eq!(result_p3_page2.raster.rgba, oracle_p3_page2.rgba);
    result_p3_page2.owner.discard();
    assert_eq!(chain.session.continuity_head(), Some(2));
    assert_eq!(files_before_p3_discard, record_files(&chain.run_dir));

    // Previewing page 1 must filter out both page 2 and page 1, picking EndPreamble (page 0).
    // Also exercise WarmWorker backend when available.
    let mut page1_backend = match resolve_worker_binary() {
        Some(worker) => PreviewRasterBackend::WarmWorker(
            WarmPopplerPreviewRasterizer::start(&worker, PreviewRasterLimits::default())
                .expect("start warm worker"),
        ),
        None => PreviewRasterBackend::SingleShot(PopplerPreviewRasterizer::new()),
    };
    let mut result_p3_page1 = preview_page_from_retention(
        &chain.pool,
        &chain.session,
        &chain.run_token,
        EditedInput::Disk,
        target_1,
        &mut page1_backend,
        req,
    )
    .expect("preview page 1 on page-3 edit");
    assert_eq!(result_p3_page1.selected_id, chain.id_p0);
    assert_eq!(result_p3_page1.selected_captured_pages, 0);
    assert_eq!(result_p3_page1.preview.page_number, 1);
    assert_eq!(result_p3_page1.raster.rgba, oracle_p3_page1.rgba);
    if let PreviewRasterBackend::WarmWorker(mut warm) = page1_backend {
        warm.shutdown().expect("shutdown warm worker");
    }

    let status_p3 = result_p3_page1.owner.try_continue().expect("continue page-3 edit");
    assert!(!status_p3.exit_failure && status_p3.pages == 3);
    let term_p3 = terminal(&result_p3_page1.owner);
    let committed_p3 = result_p3_page1.owner.commit().expect("commit page-3 edit");
    assert_eq!(committed_p3.continuity_head, Some(3));
    assert_committed_matches_oracle(&committed_p3, &term_p3, &oracle_p3, "page-3 edit from p0");

    // 3. Prefix edit on page 1 (after preamble, before page-1 checkpoint) -> page 2 excluded by
    //    page filter, page 1 rejected by prefix hash, falls back ONLY via valid EndPreamble
    //    admission and matches clean oracle pixels + full publication.
    let edited_p1 = ARTICLE_SOURCE.replace(
        "Page one text A B a.",
        "Page one EDITED text A B a.",
    );
    std::fs::write(chain.run_dir.join("main.tex"), &edited_p1).expect("write page-1 edit");
    let oracle_p1 = run_clean_oracle(&format, &chain.run_dir, &root, "oracle-p1");
    let oracle_p1_page2 = rasterize_oracle_page(
        &oracle_p1.pdf_bytes,
        2,
        req,
        &root.join("oracle-p1-page2.pdf"),
    );
    chain
        .session
        .request_source_revision(&disk_request())
        .expect("request page-1 edit");

    let mut result_p1 = preview_page_from_retention(
        &chain.pool,
        &chain.session,
        &chain.run_token,
        EditedInput::Disk,
        target_2,
        &mut backend,
        req,
    )
    .expect("preview page 2 after page-1 prefix edit");
    assert_eq!(result_p1.selected_id, chain.id_p0);
    assert_eq!(result_p1.selected_captured_pages, 0);
    assert_eq!(result_p1.preview.page_number, 2);
    assert_eq!(
        result_p1.raster.rgba, oracle_p1_page2.rgba,
        "prefix-fallback preview pixels must match clean oracle bit-for-bit"
    );
    let status_p1 = result_p1.owner.try_continue().expect("continue page-1 edit");
    assert!(!status_p1.exit_failure && status_p1.pages == 3);
    let term_p1 = terminal(&result_p1.owner);
    let committed_p1 = result_p1.owner.commit().expect("commit page-1 edit");
    assert_eq!(committed_p1.continuity_head, Some(4));
    assert_committed_matches_oracle(&committed_p1, &term_p1, &oracle_p1, "prefix edit fallback");

    // 4. Preamble edit before earliest checkpoint -> fails closed with NoPrefixCompatible;
    //    no automatic clean compile fallback, no durable writes, pool unchanged.
    let edited_preamble = ARTICLE_SOURCE.replace(
        "\\pdfglyphtounicode{a}{0061}",
        "\\pdfglyphtounicode{a}{0062}",
    );
    std::fs::write(chain.run_dir.join("main.tex"), &edited_preamble)
        .expect("write preamble edit");
    chain
        .session
        .request_source_revision(&disk_request())
        .expect("request preamble edit");
    let files_before_preamble_refusal = record_files(&chain.run_dir);
    match preview_page_from_retention(
        &chain.pool,
        &chain.session,
        &chain.run_token,
        EditedInput::Disk,
        target_2,
        &mut backend,
        req,
    ) {
        Err(RetainedPreviewError::Selection(failure)) => {
            assert!(
                matches!(failure.kind, SelectionFailureKind::NoPrefixCompatible { .. }),
                "expected NoPrefixCompatible, got {:?}",
                failure.kind
            );
            assert!(
                failure.candidates.iter().any(|c| {
                    c.id == chain.id_p2
                        && matches!(
                            c.rejection,
                            CandidateRejection::CapturedAtOrAfterTargetPage {
                                captured_pages: 2,
                                target_page: 2
                            }
                        )
                }),
                "page-2 snapshot must be excluded before prefix check: {:?}",
                failure.candidates
            );
            assert!(
                failure.candidates.iter().any(|c| {
                    c.id == chain.id_p1 && matches!(c.rejection, CandidateRejection::PrefixHash { .. })
                }),
                "page-1 snapshot must fail prefix hash: {:?}",
                failure.candidates
            );
            assert!(
                failure.candidates.iter().any(|c| {
                    c.id == chain.id_p0 && matches!(c.rejection, CandidateRejection::PrefixHash { .. })
                }),
                "preamble snapshot must fail prefix hash: {:?}",
                failure.candidates
            );
        }
        Ok(_) => panic!("preamble edit before earliest checkpoint must fail closed"),
        Err(other) => panic!("unexpected preamble edit error: {other}"),
    }
    assert_eq!(chain.session.continuity_head(), Some(4));
    assert_eq!(chain.pool.len(), 3);
    assert_eq!(files_before_preamble_refusal, record_files(&chain.run_dir));

    let _ = std::fs::remove_dir_all(&root);
}

#[cfg(target_os = "linux")]
#[test]
fn retained_preview_refuses_no_earlier_checkpoint_stale_request_end_and_overshoot() {
    let Some(format) = require_format() else {
        return;
    };
    assert!(Path::new(PDFTOPPM).is_file(), "pdftoppm missing at {PDFTOPPM}");

    let root = scratch("retained-preview-refusals");
    let template = build_article_template(&format, &root);
    let mut chain = start_article_pool_chain(&format, &template, &root, "article");
    let mut backend = PreviewRasterBackend::SingleShot(PopplerPreviewRasterizer::new());
    let req = PreviewRasterRequest::full_page(72);

    // (a) Stale request epoch (disk edited without request_source_revision) must refuse.
    let edited_p3 = ARTICLE_SOURCE.replace(
        "Page three text. No preview.",
        "Page three UNREQUESTED text.",
    );
    std::fs::write(chain.run_dir.join("main.tex"), &edited_p3).expect("write unrequested edit");
    let files_before = record_files(&chain.run_dir);
    match preview_page_from_retention(
        &chain.pool,
        &chain.session,
        &chain.run_token,
        EditedInput::Disk,
        ShippedPageTarget::new(2).unwrap(),
        &mut backend,
        req,
    ) {
        Err(RetainedPreviewError::Selection(failure)) => {
            assert!(
                matches!(failure.kind, SelectionFailureKind::RequestNotAdvanced { .. }),
                "expected RequestNotAdvanced, got {:?}",
                failure.kind
            );
        }
        Ok(_) => panic!("unrequested edit must not be admitted"),
        Err(other) => panic!("unexpected unrequested edit error: {other}"),
    }
    assert_eq!(files_before, record_files(&chain.run_dir));

    // Register request so subsequent checks hit target/end checks cleanly.
    chain
        .session
        .request_source_revision(&disk_request())
        .expect("register request");

    // (b) Document ended before requested page 4 on 3-page article -> refuses without rendering.
    match preview_page_from_retention(
        &chain.pool,
        &chain.session,
        &chain.run_token,
        EditedInput::Disk,
        ShippedPageTarget::new(4).unwrap(),
        &mut backend,
        req,
    ) {
        Err(RetainedPreviewError::DocumentEndedBeforeTarget {
            requested_page: 4,
            actual_pages: 3,
            exit_failure: false,
        }) => {}
        Ok(_) => panic!("page 4 on 3-page article must refuse"),
        Err(other) => panic!("unexpected end-before-target error: {other}"),
    }
    assert_eq!(chain.session.continuity_head(), Some(1));
    assert_eq!(files_before, record_files(&chain.run_dir));

    // (c) Pool with only at/after-target checkpoints -> NoCheckpointBeforePage.
    chain
        .pool
        .remove(&chain.id_p0)
        .expect("remove preamble checkpoint");
    match preview_page_from_retention(
        &chain.pool,
        &chain.session,
        &chain.run_token,
        EditedInput::Disk,
        ShippedPageTarget::new(1).unwrap(),
        &mut backend,
        req,
    ) {
        Err(RetainedPreviewError::Selection(failure)) => {
            assert_eq!(
                failure.kind,
                SelectionFailureKind::NoCheckpointBeforePage {
                    target_page: 1,
                    earliest_captured_pages: 1,
                }
            );
            assert_eq!(failure.candidates.len(), 2);
            assert!(failure.candidates.iter().all(|c| matches!(
                c.rejection,
                CandidateRejection::CapturedAtOrAfterTargetPage { target_page: 1, .. }
            )));
        }
        Ok(_) => panic!("pool without checkpoint strictly before page 1 must refuse"),
        Err(other) => panic!("unexpected no-checkpoint-before-page error: {other}"),
    }

    // (d) Real TeX multi-page shipout overshoot via empty \output={} default_output loop:
    //     a single \unvbox0 ships pages 2 and 3 before returning to main_control top.
    //     Verify:
    //       1. Requesting target_page=2 from page-1 snapshot refuses with TargetPageOvershot
    //          (requested_page=2, actual_pages=3) and never exports/renders page 3.
    //       2. A snapshot captured at boundary AfterShippedPages(2) whose actual shipped_pages
    //          is 3 is filtered out BEFORE ranking when requesting target_page=3.
    let overshoot_source = "\\documentclass{article}\n\
\\nofiles\n\
\\begin{document}\n\
Page one.\n\
\\newpage\n\
\\output={}\n\
\\setbox0=\\vbox{\\hbox{Page two line.}\\penalty-10000\\hbox{Page three line.}\\penalty-10000\\hbox{Page four line.}}\n\
\\unvbox0\n\
\\par\n\
TAIL-MARKER\n\
\\end{document}\n";
    let over_dir = root.join("overshoot");
    std::fs::create_dir_all(&over_dir).expect("overshoot dir");
    std::fs::write(over_dir.join("main.tex"), overshoot_source).expect("write overshoot tex");
    let over_session =
        Session::new(&format, &over_dir, continuity_profile()).expect("overshoot session");
    let mut over_p0 = over_session.start(disk_request()).expect("overshoot start");
    let over_run = over_p0.run_token().expect("overshoot run token").clone();
    let mut over_pool = SnapshotRetention::new(NonZeroUsize::new(4).unwrap());

    match over_p0
        .try_run_until(SnapshotBoundary::after_shipped_pages(1).unwrap())
        .expect("pause overshoot p1")
    {
        RunUntil::Paused(status) => assert_eq!(status.pages, 1),
        RunUntil::Finished(status) => panic!("overshoot finished before p1: {status:?}"),
    }
    let over_id_p1 = retain_paused(&mut over_pool, &over_session, &mut over_p0);

    // Continue with target=2; single \unvbox0 ships pages 2 and 3 (actual_pages >= 3).
    let actual_overshoot_pages = match over_p0
        .try_continue_until(ShippedPageTarget::new(2).unwrap())
        .expect("continue overshoot target 2")
    {
        RunUntil::Paused(status) => {
            assert!(
                status.pages >= 3,
                "expected multi-page default_output overshoot (>= 3), got {}",
                status.pages
            );
            status.pages
        }
        RunUntil::Finished(status) => panic!("overshoot finished early: {status:?}"),
    };
    let over_id_overshot = retain_paused(&mut over_pool, &over_session, &mut over_p0);

    let over_done = over_p0.try_continue().expect("finish overshoot p0");
    assert!(!over_done.exit_failure);
    let over_commit = over_p0.commit().expect("commit overshoot p0");
    assert_eq!(over_commit.continuity_head, Some(1));

    // Edit tail marker after the overshot capture.
    let edited_over = overshoot_source.replace("TAIL-MARKER", "TAIL-EDITED");
    std::fs::write(over_dir.join("main.tex"), &edited_over).expect("write overshoot edit");
    over_session
        .request_source_revision(&disk_request())
        .expect("request overshoot edit");
    let over_files_before = record_files(&over_dir);

    // 1. Target page 2 selects over_id_p1 (actual 1 < 2), runs to actual_overshoot_pages (>= 3),
    //    and MUST refuse with TargetPageOvershot instead of rendering the wrong physical page.
    match preview_page_from_retention(
        &over_pool,
        &over_session,
        &over_run,
        EditedInput::Disk,
        ShippedPageTarget::new(2).unwrap(),
        &mut backend,
        req,
    ) {
        Err(RetainedPreviewError::TargetPageOvershot {
            requested_page: 2,
            actual_pages,
        }) => assert_eq!(actual_pages, actual_overshoot_pages),
        Ok(ok) => panic!(
            "overshoot must refuse instead of rendering wrong page {}",
            ok.preview.page_number
        ),
        Err(other) => panic!("expected TargetPageOvershot, got: {other}"),
    }
    assert_eq!(over_session.continuity_head(), Some(1));
    assert_eq!(over_files_before, record_files(&over_dir));

    // 2. Actual-capture-page filter check: over_id_overshot had requested boundary
    //    AfterShippedPages(2) but ACTUAL shipped_pages == actual_overshoot_pages (>= 3).
    //    Requesting target_page == actual_overshoot_pages must filter out over_id_overshot
    //    before ranking and select over_id_p1 instead!
    let target_actual = ShippedPageTarget::new(actual_overshoot_pages).unwrap();
    let result_actual = preview_page_from_retention(
        &over_pool,
        &over_session,
        &over_run,
        EditedInput::Disk,
        target_actual,
        &mut backend,
        req,
    )
    .expect("actual-page filter must select earlier page-1 snapshot");
    assert_eq!(result_actual.selected_id, over_id_p1);
    assert_ne!(result_actual.selected_id, over_id_overshot);
    assert_eq!(result_actual.selected_captured_pages, 1);
    assert_eq!(result_actual.preview.page_number, actual_overshoot_pages as usize);
    result_actual.owner.discard();

    let _ = std::fs::remove_dir_all(&root);
}

#[cfg(target_os = "linux")]
#[test]
fn shared_capture_readset_filters_outputs_preserves_ledger_and_catches_fresh_changes() {
    let Some(format) = require_format() else {
        return;
    };
    let root = scratch("shared-capture-readset");
    let template = build_article_template(&format, &root);
    let run_dir = root.join("run");
    copy_tree_preserving(&template, &run_dir);
    let session = Session::new(&format, &run_dir, continuity_profile()).expect("session");
    let mut p0 = session.start(disk_request()).expect("p0 start");
    match p0
        .try_run_until(SnapshotBoundary::after_shipped_pages(1).unwrap())
        .expect("pause page 1")
    {
        RunUntil::Paused(st) => assert_eq!(st.pages, 1),
        RunUntil::Finished(st) => panic!("finished early: {st:?}"),
    }

    let snapshot = p0.snapshot().expect("capture snapshot");
    let snap_ledger = snapshot.observation_ledger().expect("snapshot ledger");
    assert!(snap_ledger.shared_prefix_len_for_test() > 0);
    assert_eq!(snap_ledger.tail_len_for_test(), 0);
    let output_count = snap_ledger
        .entries()
        .iter()
        .filter(|e| matches!(e, Observation::OutputVersion { .. } | Observation::OutputWrite { .. }))
        .count();
    assert!(
        output_count > 0,
        "article page-1 capture must record output events in the full ledger"
    );
    let captured = snapshot
        .captured_readset
        .as_ref()
        .expect("snapshot must pre-capture readset evidence");
    let expected_non_output: Vec<Observation> = snap_ledger
        .entries()
        .iter()
        .filter(|e| super::edit::is_readset_observation(e))
        .cloned()
        .collect();
    assert_eq!(*captured.observations, expected_non_output);
    assert_eq!(
        captured.observations.len() + output_count,
        snap_ledger.entries().len()
    );

    // Finish and commit p0 so continuity head advances cleanly.
    let done = p0.try_continue().expect("finish p0");
    assert!(!done.exit_failure);
    p0.commit().expect("commit p0");

    // Two successive admissions reuse the exact same Arc-shared immutable
    // readset observations, local baseline, and resolver baseline without
    // deep-copying, and share the session's immutable resolver baseline.
    let edit1 = ARTICLE_SOURCE.replace(ORIGINAL_MARKER, EDITED_MARKERS[0]);
    std::fs::write(run_dir.join("main.tex"), &edit1).expect("write edit 1");
    session
        .request_source_revision(&disk_request())
        .expect("request edit 1");
    let adm1 = snapshot
        .admit_main_suffix_edit(&session, EditedInput::Disk)
        .expect("admit edit 1");
    let adm2 = snapshot
        .admit_main_suffix_edit(&session, EditedInput::Disk)
        .expect("admit edit 1 second time");
    assert!(Arc::ptr_eq(&adm1.readset.observations, &captured.observations));
    assert!(Arc::ptr_eq(&adm2.readset.observations, &captured.observations));
    assert!(Arc::ptr_eq(&adm1.readset.local_baseline, &captured.local_baseline));
    assert!(Arc::ptr_eq(&adm1.readset.resolver_baseline, &captured.resolver_baseline));
    assert!(adm1.readset.resolver.shares_immutable_baseline(session.resolver()));

    // Instantiating branches shares the frozen observation-ledger prefix, and
    // continuing appends only into the branch's private tail without copying
    // the shared prefix or disturbing the snapshot or sibling branch.
    let mut b1 = snapshot.instantiate_edited(adm1).expect("instantiate b1");
    let b2 = snapshot.instantiate_edited(adm2).expect("instantiate b2");
    assert!(
        b1.observation_ledger()
            .expect("b1 ledger")
            .shares_prefix_with_for_test(snap_ledger)
    );
    assert!(
        b2.observation_ledger()
            .expect("b2 ledger")
            .shares_prefix_with_for_test(snap_ledger)
    );
    assert_eq!(b1.observation_ledger().unwrap().tail_len_for_test(), 0);
    assert_eq!(b2.observation_ledger().unwrap().tail_len_for_test(), 0);

    let b1_status = b1.try_continue().expect("continue b1");
    assert!(!b1_status.exit_failure);
    let b1_ledger = b1.observation_ledger().expect("b1 ledger after continue");
    assert!(b1_ledger.shares_prefix_with_for_test(snap_ledger));
    assert!(
        b1_ledger.tail_len_for_test() > 0,
        "continuation must append new events to private tail"
    );
    assert_eq!(snap_ledger.tail_len_for_test(), 0);
    assert_eq!(b2.observation_ledger().unwrap().tail_len_for_test(), 0);

    // Mutating the local directory after a valid admission must STILL be caught
    // freshly by both a new admission (no cross-validation caching) and b1's
    // commit revalidation.
    std::fs::write(run_dir.join("unexpected-new-file.tex"), b"fresh change\n")
        .expect("write local mutation");
    let err = snapshot
        .admit_main_suffix_edit(&session, EditedInput::Disk)
        .err()
        .expect("fresh local mutation must refuse admission");
    assert!(
        matches!(
            err,
            super::edit::EditAdmissionError::ReadsetChanged(ref m)
                if m.category == "LocalBaselineChanged"
        ),
        "expected LocalBaselineChanged, got {err:?}"
    );
    let commit_err = b1.commit().expect_err("fresh local mutation must refuse commit");
    let commit_msg = format!("{commit_err:?}");
    assert!(
        commit_msg.contains("LocalBaselineChanged")
            || commit_msg.contains("world")
            || commit_msg.contains("Stale"),
        "expected fresh commit refusal, got {commit_msg}"
    );
    b2.discard();

    let _ = std::fs::remove_dir_all(&root);
}

/// Short paired release timing comparison in the exact same `preview_page_from_retention`
/// workflow (2 warmup + 7 measured, alternating order):
/// - Arm A (forced preamble): bounded pool containing only `EndPreamble` (page 0)
/// - Arm B (latest admissible): bounded pool containing `[EndPreamble (0), 10, 20, 25]`
///   on the retained real 27-page `arxiv-2401.02010` paper (falling back to 3-page article
///   with `[0, 1, 2]` targeting page 2 only if `02010` is absent).
///
/// Accounts for one-time capture setup, per-edit selection, instantiation, continuation,
/// PDF export, raster, end-to-end edit-to-viewport, and caller-controlled tail+commit
/// separately, and verifies exact pixel and publication parity against a clean oracle.
#[cfg(target_os = "linux")]
#[test]
#[ignore]
fn paired_release_retained_checkpoint_preview_perf() {
    let Some(format) = require_format() else {
        return;
    };
    assert!(Path::new(PDFTOPPM).is_file(), "pdftoppm missing at {PDFTOPPM}");

    let fixture_02010 = Path::new(FIXTURE_02010_DIR);
    let use_02010 = fixture_02010.join("main.tex").is_file()
        && fixture_02010.join("main.aux").is_file();
    let root = scratch("retained-preview-paired-perf");

    let (template_dir, original_source, target_page, expected_total_pages, arm_b_pages, vp) =
        if use_02010 {
            let tpl = root.join("template-02010");
            std::fs::create_dir_all(&tpl).expect("tpl dir");
            for name in ["main.tex", "main.aux"] {
                std::fs::copy(fixture_02010.join(name), tpl.join(name))
                    .expect("copy 02010 template");
            }
            let src = std::fs::read_to_string(tpl.join("main.tex")).expect("read 02010");
            (
                tpl,
                src,
                ShippedPageTarget::new(27).unwrap(),
                27i32,
                vec![10i32, 20, 25],
                PixelViewport {
                    x: 150,
                    y: 700,
                    width: 900,
                    height: 600,
                },
            )
        } else {
            let tpl = build_article_template(&format, &root);
            (
                tpl,
                ARTICLE_SOURCE.to_string(),
                ShippedPageTarget::new(2).unwrap(),
                3i32,
                vec![1i32, 2],
                PixelViewport {
                    x: 180,
                    y: 260,
                    width: 900,
                    height: 600,
                },
            )
        };

    struct PerfArm {
        run_dir: PathBuf,
        session: Session,
        run_token: RunToken,
        pool: SnapshotRetention,
        capture_setup_ns: u128,
        total_initial_run_ns: u128,
    }

    let build_arm = |name: &str, extra_pages: &[i32], unshare_capture: bool| -> PerfArm {
        let run_dir = root.join(name);
        copy_tree_preserving(&template_dir, &run_dir);
        let session = Session::new(&format, &run_dir, continuity_profile()).expect("session");
        let t_total = Instant::now();
        let mut p0 = session.start(disk_request()).expect("p0 start");
        let run_token = p0.run_token().expect("run token").clone();
        let mut pool = SnapshotRetention::new(NonZeroUsize::new(1 + extra_pages.len()).unwrap());

        let retain_one = |pool: &mut SnapshotRetention, owner: &mut CompileAttempt| {
            let mut snap = owner.snapshot().expect("capture snapshot");
            if unshare_capture {
                snap.unshare_readset_capture_for_test();
            }
            let snap = Arc::new(snap);
            pool.retain(&session, snap).expect("retain snapshot");
        };

        let mut capture_setup_ns = 0u128;
        match p0
            .try_run_until(SnapshotBoundary::EndPreamble)
            .expect("pause EndPreamble")
        {
            RunUntil::Paused(st) => assert_eq!(st.pages, 0),
            RunUntil::Finished(st) => panic!("finished before EndPreamble: {st:?}"),
        }
        let t_cap = Instant::now();
        retain_one(&mut pool, &mut p0);
        capture_setup_ns += t_cap.elapsed().as_nanos();

        for &page in extra_pages {
            match p0
                .try_continue_until(ShippedPageTarget::new(page).unwrap())
                .expect("continue to capture page")
            {
                RunUntil::Paused(st) => assert_eq!(st.pages, page),
                RunUntil::Finished(st) => panic!("finished before page {page}: {st:?}"),
            }
            let t_cap = Instant::now();
            retain_one(&mut pool, &mut p0);
            capture_setup_ns += t_cap.elapsed().as_nanos();
        }

        let st = p0.try_continue().expect("finish initial run");
        assert!(!st.exit_failure && st.pages == expected_total_pages);
        let committed = p0.commit().expect("commit initial run");
        assert_eq!(committed.continuity_head, Some(1));
        let total_initial_run_ns = t_total.elapsed().as_nanos();

        PerfArm {
            run_dir,
            session,
            run_token,
            pool,
            capture_setup_ns,
            total_initial_run_ns,
        }
    };

    let capture_pair_check = std::env::var_os("LRS_CAPTURE_PAIR_CHECK").is_some();
    let arm_a = if capture_pair_check {
        build_arm("arm-a-unshared", &arm_b_pages, true)
    } else {
        build_arm("arm-a-preamble", &[], false)
    };
    let arm_b = build_arm("arm-b-retained", &arm_b_pages, false);

    let req = PreviewRasterRequest::viewport(150, vp);
    let (mut backend, backend_label) = match resolve_worker_binary() {
        Some(worker) => (
            PreviewRasterBackend::WarmWorker(
                WarmPopplerPreviewRasterizer::start(&worker, PreviewRasterLimits::default())
                    .expect("start warm Poppler worker"),
            ),
            "warm_worker",
        ),
        None => (
            PreviewRasterBackend::SingleShot(PopplerPreviewRasterizer::new()),
            "single_shot",
        ),
    };

    let make_edited_source = |pair: usize| -> String {
        if use_02010 {
            let marker = "\\end{document}";
            let offset = original_source
                .rfind(marker)
                .expect("02010 \\end{document}");
            let insertion = format!(
                "\\par Edited page-27 suffix revision {pair} after retained checkpoint.\\par\n"
            );
            let mut out = original_source.clone();
            out.insert_str(offset, &insertion);
            out
        } else {
            ARTICLE_SOURCE.replace(ORIGINAL_MARKER, EDITED_MARKERS[pair - 1])
        }
    };

    if std::env::var_os("LRS_EXPORT_PAIR_CHECK").is_some() {
        let ms = |ns: u128| ns as f64 / 1_000_000.0;
        let msi = |ns: i128| ns as f64 / 1_000_000.0;
        let median_i128 = |values: &[i128]| -> i128 {
            let mut s = values.to_vec();
            s.sort_unstable();
            s[s.len() / 2]
        };
        let mut exact_exp = Vec::new();
        let mut fast_exp = Vec::new();
        let mut save_exp = Vec::new();
        let mut exact_rast = Vec::new();
        let mut fast_rast = Vec::new();
        let mut save_rast = Vec::new();
        let mut exact_er = Vec::new();
        let mut fast_er = Vec::new();
        let mut save_er = Vec::new();
        let mut exact_len = 0usize;
        let mut fast_len = 0usize;

        println!(
            "SCOPE=PAIRED_EXPORT_EXACT_VS_REACHABLE_{} BACKEND={} TARGET_PAGE={}\n\
             pair\trole\torder\texact_exp_ms\tfast_exp_ms\texp_save_ms\texact_rast_ms\tfast_rast_ms\trast_save_ms\texact_er_ms\tfast_er_ms\ter_save_ms\texact_bytes\tfast_bytes",
            if use_02010 { "02010_P27" } else { "ARTICLE_P2" },
            backend_label,
            target_page.get(),
        );

        for pair in 1..=9 {
            let measured = pair >= 3;
            let role = if measured { "measured" } else { "warmup" };
            let exact_first = pair % 2 == 1;
            let order = if exact_first { "E_then_F" } else { "F_then_E" };
            let edited_source = make_edited_source(pair);
            std::fs::write(arm_b.run_dir.join("main.tex"), &edited_source).expect("write edit");
            arm_b
                .session
                .request_source_revision(&disk_request())
                .expect("request edit");
            let selected = match arm_b.pool.select_before_page(
                &arm_b.session,
                &arm_b.run_token,
                EditedInput::Disk,
                target_page,
            ) {
                SelectionOutcome::Selected(s) => s,
                SelectionOutcome::NotSelected(f) => panic!("select failed: {f:?}"),
            };
            let mut owner = selected.instantiate().expect("instantiate");
            match owner.try_continue_until(target_page).expect("continue") {
                RunUntil::Paused(st) => assert_eq!(st.pages, target_page.get()),
                RunUntil::Finished(st) => panic!("finished early: {st:?}"),
            }

            let run_arm = |use_fast: bool, backend: &mut PreviewRasterBackend| {
                let t0 = Instant::now();
                let preview = if use_fast {
                    owner.export_last_shipped_page_preview()
                } else {
                    owner.export_last_shipped_page_preview_exact()
                }
                .expect("export preview");
                let exp_ns = t0.elapsed().as_nanos();
                let t1 = Instant::now();
                let raster = backend
                    .rasterize_preview(&preview, req)
                    .expect("raster preview");
                let rast_ns = t1.elapsed().as_nanos();
                (exp_ns, rast_ns, preview.bytes.len(), raster.rgba)
            };

            let ((e_exp, e_rast, e_len, e_rgba), (f_exp, f_rast, f_len, f_rgba)) = if exact_first {
                let e = run_arm(false, &mut backend);
                let f = run_arm(true, &mut backend);
                (e, f)
            } else {
                let f = run_arm(true, &mut backend);
                let e = run_arm(false, &mut backend);
                (e, f)
            };
            assert_eq!(e_rgba, f_rgba, "pair {pair}: exact vs reachable RGBA mismatch");
            exact_len = e_len;
            fast_len = f_len;

            let final_status = owner.try_continue().expect("continue tail");
            assert!(!final_status.exit_failure && final_status.pages == expected_total_pages);
            let term = terminal(&owner);
            let committed = owner.commit().expect("commit tail");
            assert_eq!(committed.continuity_head, Some((pair + 1) as u64));

            if pair == 3 || pair == 9 {
                let oracle = run_clean_oracle(&format, &arm_b.run_dir, &root, &format!("ep{pair}"));
                let oracle_rgba = rasterize_oracle_page(
                    &oracle.pdf_bytes,
                    target_page.get() as usize,
                    req,
                    &root.join(format!("oracle-ep{pair}.pdf")),
                );
                assert_eq!(f_rgba, oracle_rgba.rgba, "pair {pair}: oracle RGBA mismatch");
                assert_committed_matches_oracle(&committed, &term, &oracle, &format!("ep{pair}"));
            }

            let e_er = e_exp + e_rast;
            let f_er = f_exp + f_rast;
            let se = e_exp as i128 - f_exp as i128;
            let sr = e_rast as i128 - f_rast as i128;
            let ser = e_er as i128 - f_er as i128;
            println!(
                "{pair}\t{role}\t{order}\t{:.3}\t{:.3}\t{:+.3}\t{:.3}\t{:.3}\t{:+.3}\t{:.3}\t{:.3}\t{:+.3}\t{e_len}\t{f_len}",
                ms(e_exp),
                ms(f_exp),
                msi(se),
                ms(e_rast),
                ms(f_rast),
                msi(sr),
                ms(e_er),
                ms(f_er),
                msi(ser),
            );
            if measured {
                exact_exp.push(e_exp);
                fast_exp.push(f_exp);
                save_exp.push(se);
                exact_rast.push(e_rast);
                fast_rast.push(f_rast);
                save_rast.push(sr);
                exact_er.push(e_er);
                fast_er.push(f_er);
                save_er.push(ser);
            }
        }
        if let PreviewRasterBackend::WarmWorker(mut warm) = backend {
            warm.shutdown().expect("shutdown warm worker");
        }
        println!(
            "SUMMARY (n=7): export exact={:.3}ms fast={:.3}ms paired_save={:+.3}ms ({:.2}x) | \
             raster exact={:.3}ms fast={:.3}ms paired_save={:+.3}ms | \
             export+raster exact={:.3}ms fast={:.3}ms paired_save={:+.3}ms ({:.2}x) | \
             preview_bytes exact={} fast={} ({:.2}x smaller)",
            ms(median_u128(&exact_exp)),
            ms(median_u128(&fast_exp)),
            msi(median_i128(&save_exp)),
            median_u128(&exact_exp) as f64 / median_u128(&fast_exp).max(1) as f64,
            ms(median_u128(&exact_rast)),
            ms(median_u128(&fast_rast)),
            msi(median_i128(&save_rast)),
            ms(median_u128(&exact_er)),
            ms(median_u128(&fast_er)),
            msi(median_i128(&save_er)),
            median_u128(&exact_er) as f64 / median_u128(&fast_er).max(1) as f64,
            exact_len,
            fast_len,
            exact_len as f64 / fast_len.max(1) as f64,
        );
        let _ = std::fs::remove_dir_all(&root);
        return;
    }

    struct EditMeasure {
        captured_pages: i32,
        select_ns: u128,
        inst_ns: u128,
        cont_ns: u128,
        export_ns: u128,
        raster_ns: u128,
        edit_to_pdf_ns: u128,
        edit_to_vp_ns: u128,
        tail_commit_ns: u128,
        preview_bytes: Vec<u8>,
        rgba: Vec<u8>,
        committed: CommittedAttempt,
        term: Vec<u8>,
    }

    let run_edit = |arm: &PerfArm,
                    edited_source: &str,
                    backend: &mut PreviewRasterBackend,
                    expected_head: u64|
     -> EditMeasure {
        let t_all = Instant::now();
        std::fs::write(arm.run_dir.join("main.tex"), edited_source).expect("write edit");
        arm.session
            .request_source_revision(&disk_request())
            .expect("request edit");
        let mut res = preview_page_from_retention(
            &arm.pool,
            &arm.session,
            &arm.run_token,
            EditedInput::Disk,
            target_page,
            backend,
            req,
        )
        .expect("preview from retention");
        let edit_to_vp_ns = t_all.elapsed().as_nanos();
        let raster_ns = res.timings.raster.as_nanos();
        let edit_to_pdf_ns = edit_to_vp_ns.saturating_sub(raster_ns);
        assert_eq!(res.preview.page_number, target_page.get() as usize);

        let t_tail = Instant::now();
        let final_status = res.owner.try_continue().expect("continue tail");
        assert!(!final_status.exit_failure && final_status.pages == expected_total_pages);
        let term = terminal(&res.owner);
        let committed = res.owner.commit().expect("commit tail");
        let tail_commit_ns = t_tail.elapsed().as_nanos();
        assert_eq!(committed.continuity_head, Some(expected_head));

        EditMeasure {
            captured_pages: res.selected_captured_pages,
            select_ns: res.timings.select.as_nanos(),
            inst_ns: res.timings.instantiate.as_nanos(),
            cont_ns: res.timings.continue_to_page.as_nanos(),
            export_ns: res.timings.export.as_nanos(),
            raster_ns,
            edit_to_pdf_ns,
            edit_to_vp_ns,
            tail_commit_ns,
            preview_bytes: res.preview.bytes,
            rgba: res.raster.rgba,
            committed,
            term,
        }
    };

    let ms = |ns: u128| ns as f64 / 1_000_000.0;
    let msi = |ns: i128| ns as f64 / 1_000_000.0;
    let median_i128 = |values: &[i128]| -> i128 {
        let mut s = values.to_vec();
        s.sort_unstable();
        s[s.len() / 2]
    };

    println!(
        "SCOPE={} BACKEND={} TARGET_PAGE={}\n\
         CAPTURE_SETUP: A_preamble(1_snap) capture_only={:.3}ms initial_run_total={:.3}ms | \
         B_retained({}_snaps {:?}) capture_only={:.3}ms initial_run_total={:.3}ms (extra_capture={:+.3}ms)\n\
         pair\trole\torder\ta_sel_ms\tb_sel_ms\ta_inst_ms\tb_inst_ms\ta_cont_ms\tb_cont_ms\ta_exp_ms\tb_exp_ms\ta_rast_ms\tb_rast_ms\ta_pdf_ms\tb_pdf_ms\ta_vp_ms\tb_vp_ms\tvp_save_ms\ta_tail_ms\tb_tail_ms",
        if capture_pair_check {
            if use_02010 { "PAIRED_CAPTURE_UNSHARED_VS_SHARED_02010_P27" } else { "PAIRED_CAPTURE_UNSHARED_VS_SHARED_ARTICLE_P2" }
        } else if use_02010 {
            "PAIRED_RETAINED_PREVIEW_02010_P27"
        } else {
            "PAIRED_RETAINED_PREVIEW_ARTICLE_P2"
        },
        backend_label,
        target_page.get(),
        ms(arm_a.capture_setup_ns),
        ms(arm_a.total_initial_run_ns),
        1 + arm_b_pages.len(),
        arm_b_pages,
        ms(arm_b.capture_setup_ns),
        ms(arm_b.total_initial_run_ns),
        msi(arm_b.capture_setup_ns as i128 - arm_a.capture_setup_ns as i128),
    );

    let (mut a_sel, mut b_sel, mut s_sel) = (vec![], vec![], vec![]);
    let (mut a_inst, mut b_inst, mut s_inst) = (vec![], vec![], vec![]);
    let (mut a_cont, mut b_cont) = (vec![], vec![]);
    let (mut a_exp, mut b_exp) = (vec![], vec![]);
    let (mut a_rast, mut b_rast) = (vec![], vec![]);
    let (mut a_pdf, mut b_pdf, mut s_pdf) = (vec![], vec![], vec![]);
    let (mut a_vp, mut b_vp, mut s_vp) = (vec![], vec![], vec![]);
    let (mut a_tail, mut b_tail, mut s_tail) = (vec![], vec![], vec![]);
    let (mut a_whole, mut b_whole, mut s_whole) = (vec![], vec![], vec![]);
    let mut first_rgba: Option<Vec<u8>> = None;

    for pair in 1..=9 {
        let measured = pair >= 3;
        let role = if measured { "measured" } else { "warmup" };
        let a_first = pair % 2 == 1;
        let order = if a_first { "A_then_B" } else { "B_then_A" };
        let edited_source = make_edited_source(pair);
        let expected_head = (pair + 1) as u64;

        let (ra, rb) = if a_first {
            let ra = run_edit(&arm_a, &edited_source, &mut backend, expected_head);
            let rb = run_edit(&arm_b, &edited_source, &mut backend, expected_head);
            (ra, rb)
        } else {
            let rb = run_edit(&arm_b, &edited_source, &mut backend, expected_head);
            let ra = run_edit(&arm_a, &edited_source, &mut backend, expected_head);
            (ra, rb)
        };

        if capture_pair_check {
            assert_eq!(
                ra.captured_pages,
                if use_02010 { 25 } else { 1 },
                "Arm A (unshared) must select same latest admissible checkpoint as Arm B"
            );
        } else {
            assert_eq!(ra.captured_pages, 0, "Arm A must start from EndPreamble");
        }
        assert_eq!(
            rb.captured_pages,
            if use_02010 { 25 } else { 1 },
            "Arm B must select latest admissible checkpoint strictly before target page"
        );
        assert_eq!(
            ra.preview_bytes, rb.preview_bytes,
            "pair {pair}: preview PDF diverged between Arm A and Arm B"
        );
        assert_eq!(
            ra.rgba, rb.rgba,
            "pair {pair}: preview viewport RGBA diverged between Arm A and Arm B"
        );
        if let Some(prev) = &first_rgba {
            if pair == 2 {
                assert!(
                    prev != &rb.rgba,
                    "edits must actually change rendered preview pixels on target page"
                );
            }
        } else {
            first_rgba = Some(rb.rgba.clone());
        }

        // Verify clean oracle on pair 3 (first measured) and pair 9 (last measured).
        if pair == 3 || pair == 9 {
            let oracle = run_clean_oracle(&format, &arm_b.run_dir, &root, &format!("p{pair}"));
            let oracle_rgba = rasterize_oracle_page(
                &oracle.pdf_bytes,
                target_page.get() as usize,
                req,
                &root.join(format!("oracle-p{pair}.pdf")),
            );
            assert_eq!(
                rb.rgba, oracle_rgba.rgba,
                "pair {pair}: preview RGBA must match clean oracle bit-for-bit"
            );
            assert_committed_matches_oracle(
                &ra.committed,
                &ra.term,
                &oracle,
                &format!("pair {pair} Arm A"),
            );
            assert_committed_matches_oracle(
                &rb.committed,
                &rb.term,
                &oracle,
                &format!("pair {pair} Arm B"),
            );
        }

        let sp = ra.edit_to_pdf_ns as i128 - rb.edit_to_pdf_ns as i128;
        let sv = ra.edit_to_vp_ns as i128 - rb.edit_to_vp_ns as i128;
        println!(
            "{pair}\t{role}\t{order}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{:+.3}\t{:.3}\t{:.3}",
            ms(ra.select_ns),
            ms(rb.select_ns),
            ms(ra.inst_ns),
            ms(rb.inst_ns),
            ms(ra.cont_ns),
            ms(rb.cont_ns),
            ms(ra.export_ns),
            ms(rb.export_ns),
            ms(ra.raster_ns),
            ms(rb.raster_ns),
            ms(ra.edit_to_pdf_ns),
            ms(rb.edit_to_pdf_ns),
            ms(ra.edit_to_vp_ns),
            ms(rb.edit_to_vp_ns),
            msi(sv),
            ms(ra.tail_commit_ns),
            ms(rb.tail_commit_ns),
        );

        if measured {
            a_sel.push(ra.select_ns);
            b_sel.push(rb.select_ns);
            s_sel.push(ra.select_ns as i128 - rb.select_ns as i128);
            a_inst.push(ra.inst_ns);
            b_inst.push(rb.inst_ns);
            s_inst.push(ra.inst_ns as i128 - rb.inst_ns as i128);
            a_cont.push(ra.cont_ns);
            b_cont.push(rb.cont_ns);
            a_exp.push(ra.export_ns);
            b_exp.push(rb.export_ns);
            a_rast.push(ra.raster_ns);
            b_rast.push(rb.raster_ns);
            a_pdf.push(ra.edit_to_pdf_ns);
            b_pdf.push(rb.edit_to_pdf_ns);
            s_pdf.push(sp);
            a_vp.push(ra.edit_to_vp_ns);
            b_vp.push(rb.edit_to_vp_ns);
            s_vp.push(sv);
            a_tail.push(ra.tail_commit_ns);
            b_tail.push(rb.tail_commit_ns);
            s_tail.push(ra.tail_commit_ns as i128 - rb.tail_commit_ns as i128);
            let wa = ra.edit_to_vp_ns + ra.tail_commit_ns;
            let wb = rb.edit_to_vp_ns + rb.tail_commit_ns;
            a_whole.push(wa);
            b_whole.push(wb);
            s_whole.push(wa as i128 - wb as i128);
        }
    }

    if let PreviewRasterBackend::WarmWorker(mut warm) = backend {
        warm.shutdown().expect("shutdown warm worker");
    }

    println!(
        "SUMMARY (n=7): \
         select A={:.3}ms B={:.3}ms paired_save={:+.3}ms | \
         instantiate A={:.3}ms B={:.3}ms paired_save={:+.3}ms | \
         continue A={:.3}ms B={:.3}ms ({:.2}x) | \
         export A={:.3}ms B={:.3}ms | \
         raster A={:.3}ms B={:.3}ms | \
         edit_to_pdf A={:.3}ms B={:.3}ms paired_save={:+.3}ms ({:.2}x) | \
         edit_to_viewport A={:.3}ms B={:.3}ms paired_save={:+.3}ms ({:.2}x) | \
         tail_commit A={:.3}ms B={:.3}ms paired_save={:+.3}ms | \
         whole_edit_commit A={:.3}ms B={:.3}ms paired_save={:+.3}ms ({:.2}x)",
        ms(median_u128(&a_sel)),
        ms(median_u128(&b_sel)),
        msi(median_i128(&s_sel)),
        ms(median_u128(&a_inst)),
        ms(median_u128(&b_inst)),
        msi(median_i128(&s_inst)),
        ms(median_u128(&a_cont)),
        ms(median_u128(&b_cont)),
        median_u128(&a_cont) as f64 / median_u128(&b_cont).max(1) as f64,
        ms(median_u128(&a_exp)),
        ms(median_u128(&b_exp)),
        ms(median_u128(&a_rast)),
        ms(median_u128(&b_rast)),
        ms(median_u128(&a_pdf)),
        ms(median_u128(&b_pdf)),
        msi(median_i128(&s_pdf)),
        median_u128(&a_pdf) as f64 / median_u128(&b_pdf).max(1) as f64,
        ms(median_u128(&a_vp)),
        ms(median_u128(&b_vp)),
        msi(median_i128(&s_vp)),
        median_u128(&a_vp) as f64 / median_u128(&b_vp).max(1) as f64,
        ms(median_u128(&a_tail)),
        ms(median_u128(&b_tail)),
        msi(median_i128(&s_tail)),
        ms(median_u128(&a_whole)),
        ms(median_u128(&b_whole)),
        msi(median_i128(&s_whole)),
        median_u128(&a_whole) as f64 / median_u128(&b_whole).max(1) as f64,
    );

    let _ = std::fs::remove_dir_all(&root);
}

fn worker_requests_sent(backend: &PreviewRasterBackend) -> Option<u64> {
    match backend {
        PreviewRasterBackend::SingleShot(_) => None,
        PreviewRasterBackend::WarmWorker(worker) => Some(worker.requests_sent()),
    }
}

#[cfg(target_os = "linux")]
#[test]
fn retained_preview_last_frame_cache_hits_off_page_invalidates_and_matches_oracle() {
    let Some(format) = require_format() else {
        return;
    };
    assert!(Path::new(PDFTOPPM).is_file(), "pdftoppm missing at {PDFTOPPM}");

    let root = scratch("retained-preview-last-frame-cache");
    let template = build_article_template(&format, &root);
    let chain = start_article_pool_chain(&format, &template, &root, "live");

    let vp = PixelViewport {
        x: 180,
        y: 260,
        width: 900,
        height: 600,
    };
    let req = PreviewRasterRequest::viewport(150, vp);
    let target_1 = ShippedPageTarget::new(1).unwrap();
    let target_2 = ShippedPageTarget::new(2).unwrap();

    let worker_bin = resolve_worker_binary();
    let raw_backend = match &worker_bin {
        Some(worker) => PreviewRasterBackend::WarmWorker(
            WarmPopplerPreviewRasterizer::start(worker, PreviewRasterLimits::default())
                .expect("start warm worker"),
        ),
        None => PreviewRasterBackend::SingleShot(PopplerPreviewRasterizer::new()),
    };
    let mut cached_backend = CachedPreviewRasterBackend::new(raw_backend);
    assert!(!cached_backend.has_cached_frame());

    // 0. Before advancing request_epoch past capture, admission refuses with RequestNotAdvanced.
    match preview_page_from_retention_cached(
        &chain.pool,
        &chain.session,
        &chain.run_token,
        EditedInput::Disk,
        target_2,
        &mut cached_backend,
        req,
    ) {
        Err(RetainedPreviewError::Selection(failure)) => {
            assert!(
                matches!(failure.kind, SelectionFailureKind::RequestNotAdvanced { .. }),
                "expected RequestNotAdvanced, got {:?}",
                failure.kind
            );
        }
        Ok(_) => panic!("unadvanced request_epoch must refuse"),
        Err(other) => panic!("unexpected unadvanced request error: {other}"),
    }
    if let Some(sent) = worker_requests_sent(cached_backend.backend()) {
        assert_eq!(sent, 0, "refused request must not dispatch a worker request");
    }

    // 1. Off-page edit #1 on page 3 while requesting page 2: cold cache -> miss.
    let edited_p3_v1 = ARTICLE_SOURCE.replace(
        "Page three text. No preview.",
        "Page three EDITED1 text. No preview.",
    );
    std::fs::write(chain.run_dir.join("main.tex"), &edited_p3_v1).expect("write p3 edit 1");
    let oracle_e1 = run_clean_oracle(&format, &chain.run_dir, &root, "oracle-e1");
    let oracle_e1_p2 = rasterize_oracle_page(&oracle_e1.pdf_bytes, 2, req, &root.join("o-e1.pdf"));

    chain
        .session
        .request_source_revision(&disk_request())
        .expect("request p3 edit 1");
    let mut res1 = preview_page_from_retention_cached(
        &chain.pool,
        &chain.session,
        &chain.run_token,
        EditedInput::Disk,
        target_2,
        &mut cached_backend,
        req,
    )
    .expect("preview page 2 on p3 edit 1");
    assert!(!res1.raster_cache_hit, "cold cache must miss");
    assert!(cached_backend.has_cached_frame());
    if let Some(sent) = worker_requests_sent(cached_backend.backend()) {
        assert_eq!(sent, 1, "cold miss must dispatch exactly one worker request");
    }
    assert_eq!(res1.selected_id, chain.id_p1);
    assert_eq!(res1.preview.page_number, 2);
    assert_eq!(res1.preview.continuity_request_epoch, Some(2));
    assert_eq!(res1.preview.continuity_head, Some(1));
    assert_eq!(res1.raster.rgba, oracle_e1_p2.rgba);

    let st1 = res1.owner.try_continue().expect("continue e1");
    assert!(!st1.exit_failure && st1.pages == 3);
    let term1 = terminal(&res1.owner);
    let committed1 = res1.owner.commit().expect("commit e1");
    assert_eq!(committed1.continuity_head, Some(2));
    assert_committed_matches_oracle(&committed1, &term1, &oracle_e1, "cached p3 edit 1");

    // 2. Off-page edit #2 on page 3 while still requesting page 2 -> identical exported PDF bytes:
    //    must HIT cache, eliminate worker request, share Arc without RGBA clone, preserve fresh
    //    continuity counters, and publish exact edited page 3 via the same returned owner.
    let edited_p3_v2 = ARTICLE_SOURCE.replace(
        "Page three text. No preview.",
        "Page three EDITED2 text. No preview.",
    );
    std::fs::write(chain.run_dir.join("main.tex"), &edited_p3_v2).expect("write p3 edit 2");
    let oracle_e2 = run_clean_oracle(&format, &chain.run_dir, &root, "oracle-e2");
    let oracle_e2_p2 = rasterize_oracle_page(&oracle_e2.pdf_bytes, 2, req, &root.join("o-e2.pdf"));

    let files_before_hit = record_files(&chain.run_dir);
    chain
        .session
        .request_source_revision(&disk_request())
        .expect("request p3 edit 2");
    let mut res2 = preview_page_from_retention_cached(
        &chain.pool,
        &chain.session,
        &chain.run_token,
        EditedInput::Disk,
        target_2,
        &mut cached_backend,
        req,
    )
    .expect("preview page 2 on p3 edit 2");
    assert!(res2.raster_cache_hit, "off-page edit with identical page-2 PDF must hit cache");
    if let Some(sent) = worker_requests_sent(cached_backend.backend()) {
        assert_eq!(sent, 1, "cache hit must NOT dispatch a worker request");
    }
    assert!(
        Arc::ptr_eq(&res1.raster, &res2.raster),
        "cache hit must reuse shared Arc<PreviewRasterResult> without cloning RGBA bytes"
    );
    assert_eq!(res2.preview.bytes, res1.preview.bytes);
    assert_eq!(res2.preview.page_number, 2);
    assert_eq!(res2.preview.continuity_request_epoch, Some(3));
    assert_eq!(res2.preview.continuity_head, Some(2));
    assert_eq!(files_before_hit, record_files(&chain.run_dir));
    assert_eq!(res2.raster.rgba, oracle_e2_p2.rgba);

    let st2 = res2.owner.try_continue().expect("continue e2");
    assert!(!st2.exit_failure && st2.pages == 3);
    let term2 = terminal(&res2.owner);
    let committed2 = res2.owner.commit().expect("commit e2");
    assert_eq!(committed2.continuity_head, Some(3));
    assert_committed_matches_oracle(&committed2, &term2, &oracle_e2, "cached p3 edit 2");

    // 3. Input/request mismatch and end-before-target must fail closed BEFORE consulting the
    //    populated cache (neither weakens currentness nor dispatches a worker request).
    let edited_p3_stale = ARTICLE_SOURCE.replace(
        "Page three text. No preview.",
        "Page three STALE text. No preview.",
    );
    match preview_page_from_retention_cached(
        &chain.pool,
        &chain.session,
        &chain.run_token,
        EditedInput::Memory(edited_p3_stale.as_bytes()),
        target_2,
        &mut cached_backend,
        req,
    ) {
        Err(RetainedPreviewError::Selection(failure)) => {
            assert!(
                matches!(failure.kind, SelectionFailureKind::InputMismatch { .. }),
                "expected InputMismatch, got {:?}",
                failure.kind
            );
        }
        Ok(_) => panic!("mismatched input must refuse before consulting last-frame cache"),
        Err(other) => panic!("unexpected mismatched input error: {other}"),
    }
    match preview_page_from_retention_cached(
        &chain.pool,
        &chain.session,
        &chain.run_token,
        EditedInput::Disk,
        ShippedPageTarget::new(4).unwrap(),
        &mut cached_backend,
        req,
    ) {
        Err(RetainedPreviewError::DocumentEndedBeforeTarget {
            requested_page: 4,
            actual_pages: 3,
            exit_failure: false,
        }) => {}
        Ok(_) => panic!("out-of-range target page must refuse before consulting last-frame cache"),
        Err(other) => panic!("unexpected end-before-target error: {other}"),
    }
    if let Some(sent) = worker_requests_sent(cached_backend.backend()) {
        assert_eq!(sent, 1, "refused requests must not dispatch a worker request");
    }

    // 4. Changed-page invalidation: editing page 2 changes preview PDF bytes -> miss.
    let edited_p2 = ARTICLE_SOURCE.replace(ORIGINAL_MARKER, EDITED_MARKERS[0]);
    std::fs::write(chain.run_dir.join("main.tex"), &edited_p2).expect("write p2 edit");
    let oracle_p2 = run_clean_oracle(&format, &chain.run_dir, &root, "oracle-p2");
    let oracle_p2_rgba =
        rasterize_oracle_page(&oracle_p2.pdf_bytes, 2, req, &root.join("o-p2.pdf"));
    chain
        .session
        .request_source_revision(&disk_request())
        .expect("request p2 edit");

    let mut res3 = preview_page_from_retention_cached(
        &chain.pool,
        &chain.session,
        &chain.run_token,
        EditedInput::Disk,
        target_2,
        &mut cached_backend,
        req,
    )
    .expect("preview edited page 2");
    assert!(!res3.raster_cache_hit, "edited target page must invalidate cache");
    if let Some(sent) = worker_requests_sent(cached_backend.backend()) {
        assert_eq!(sent, 2, "changed-page miss must dispatch worker request #2");
    }
    assert!(!Arc::ptr_eq(&res2.raster, &res3.raster));
    assert_ne!(res3.raster.rgba, res2.raster.rgba);
    assert_eq!(res3.raster.rgba, oracle_p2_rgba.rgba);
    let st3 = res3.owner.try_continue().expect("continue p2 edit");
    assert!(!st3.exit_failure && st3.pages == 3);
    let term3 = terminal(&res3.owner);
    let committed3 = res3.owner.commit().expect("commit p2 edit");
    assert_eq!(committed3.continuity_head, Some(4));
    assert_committed_matches_oracle(&committed3, &term3, &oracle_p2, "cached p2 edit");

    // 5. Request-geometry & physical-page invalidations on unchanged page 2 / page 1.
    let shifted_req = PreviewRasterRequest::viewport(
        150,
        PixelViewport {
            x: 200,
            y: 260,
            width: 900,
            height: 600,
        },
    );
    let oracle_p2_shifted =
        rasterize_oracle_page(&oracle_p2.pdf_bytes, 2, shifted_req, &root.join("o-p2-s.pdf"));
    let res_shifted = preview_page_from_retention_cached(
        &chain.pool,
        &chain.session,
        &chain.run_token,
        EditedInput::Disk,
        target_2,
        &mut cached_backend,
        shifted_req,
    )
    .expect("preview shifted viewport");
    assert!(!res_shifted.raster_cache_hit, "changed viewport must miss");
    if let Some(sent) = worker_requests_sent(cached_backend.backend()) {
        assert_eq!(sent, 3);
    }
    assert_eq!(res_shifted.raster.rgba, oracle_p2_shifted.rgba);
    res_shifted.owner.discard();

    let dpi_req = PreviewRasterRequest::viewport(
        100,
        PixelViewport {
            x: 100,
            y: 150,
            width: 600,
            height: 400,
        },
    );
    let oracle_p2_dpi =
        rasterize_oracle_page(&oracle_p2.pdf_bytes, 2, dpi_req, &root.join("o-p2-d.pdf"));
    let res_dpi = preview_page_from_retention_cached(
        &chain.pool,
        &chain.session,
        &chain.run_token,
        EditedInput::Disk,
        target_2,
        &mut cached_backend,
        dpi_req,
    )
    .expect("preview changed DPI");
    assert!(!res_dpi.raster_cache_hit, "changed DPI must miss");
    if let Some(sent) = worker_requests_sent(cached_backend.backend()) {
        assert_eq!(sent, 4);
    }
    assert_eq!(res_dpi.raster.rgba, oracle_p2_dpi.rgba);
    res_dpi.owner.discard();

    let oracle_p1_dpi =
        rasterize_oracle_page(&oracle_p2.pdf_bytes, 1, dpi_req, &root.join("o-p1-d.pdf"));
    let res_p1 = preview_page_from_retention_cached(
        &chain.pool,
        &chain.session,
        &chain.run_token,
        EditedInput::Disk,
        target_1,
        &mut cached_backend,
        dpi_req,
    )
    .expect("preview page 1");
    assert!(!res_p1.raster_cache_hit, "different physical page must miss");
    if let Some(sent) = worker_requests_sent(cached_backend.backend()) {
        assert_eq!(sent, 5);
    }
    assert_eq!(res_p1.preview.page_number, 1);
    assert_eq!(res_p1.raster.rgba, oracle_p1_dpi.rgba);
    res_p1.owner.discard();

    // 6. Replacing backend requires a new CachedPreviewRasterBackend and cannot leak old pixels.
    cached_backend
        .shutdown_worker()
        .expect("shutdown first cached backend");
    let mut replacement = CachedPreviewRasterBackend::new(PreviewRasterBackend::SingleShot(
        PopplerPreviewRasterizer::new(),
    ));
    let res_rep = preview_page_from_retention_cached(
        &chain.pool,
        &chain.session,
        &chain.run_token,
        EditedInput::Disk,
        target_1,
        &mut replacement,
        dpi_req,
    )
    .expect("preview on replacement backend");
    assert!(!res_rep.raster_cache_hit, "replacement backend starts empty");
    assert!(!Arc::ptr_eq(&res_p1.raster, &res_rep.raster));
    assert_eq!(res_rep.raster.rgba, oracle_p1_dpi.rgba);
    res_rep.owner.discard();

    let _ = std::fs::remove_dir_all(&root);
}

#[cfg(target_os = "linux")]
#[test]
fn retained_preview_last_frame_cache_never_hides_poisoned_or_closed_worker() {
    use std::os::unix::fs::PermissionsExt;

    let Some(format) = require_format() else {
        return;
    };
    let root = scratch("retained-preview-cache-poison");
    let template = build_article_template(&format, &root);
    let chain = start_article_pool_chain(&format, &template, &root, "live");

    let req = PreviewRasterRequest::viewport(
        150,
        PixelViewport {
            x: 180,
            y: 260,
            width: 900,
            height: 600,
        },
    );
    let target_2 = ShippedPageTarget::new(2).unwrap();

    // Prime an off-page edit so page-2 PDF bytes stay identical across repeated calls.
    let edited_p3_v1 = ARTICLE_SOURCE.replace(
        "Page three text. No preview.",
        "Page three POISON1 text. No preview.",
    );
    std::fs::write(chain.run_dir.join("main.tex"), &edited_p3_v1).expect("write p3 poison 1");
    chain
        .session
        .request_source_revision(&disk_request())
        .expect("request p3 poison 1");

    // (a) Probe worker that succeeds on request #1 (populates cache) and corrupts framing on
    //     request #2 (miss -> poisons worker). Subsequent exact match for request #1 MUST fail
    //     closed with WorkerUnavailable instead of returning cached pixels.
    let probe_path = root.join("poison_probe.py");
    let probe_src = r#"#!/usr/bin/python3
import struct, sys

stdin = sys.stdin.buffer
stdout = sys.stdout.buffer

def read_exact(n):
    buf = bytearray()
    while len(buf) < n:
        chunk = stdin.read(n - len(buf))
        if not chunk:
            return None
        buf.extend(chunk)
    return bytes(buf)

stdout.write(b"LRSH" + struct.pack("<HHHHI", 1, 25, 3, 0, 1))
stdout.flush()

count = 0
while True:
    hdr = read_exact(36)
    if hdr is None:
        sys.exit(0)
    magic, ver, flags, req_id, dpi, x, y, w, h, pdf_len = struct.unpack("<4sHHIIIIIII", hdr)
    if read_exact(pdf_len) is None:
        sys.exit(1)
    count += 1
    if count == 1:
        payload = bytes([17, 34, 51, 255]) * (w * h)
        stdout.write(b"LRSR" + struct.pack("<HHIIII", 1, 0, req_id, w, h, len(payload)))
        stdout.write(payload)
        stdout.flush()
    else:
        stdout.write(b"NOPE" + struct.pack("<HHIIII", 1, 0, req_id, 0, 0, 0))
        stdout.flush()
        sys.exit(0)
"#;
    std::fs::write(&probe_path, probe_src).expect("write probe");
    let mut perms = std::fs::metadata(&probe_path).expect("stat probe").permissions();
    perms.set_mode(0o755);
    std::fs::set_permissions(&probe_path, perms).expect("chmod probe");

    let mut probe_cached = CachedPreviewRasterBackend::new(PreviewRasterBackend::WarmWorker(
        WarmPopplerPreviewRasterizer::start(&probe_path, PreviewRasterLimits::default())
            .expect("start probe worker"),
    ));
    let first = preview_page_from_retention_cached(
        &chain.pool,
        &chain.session,
        &chain.run_token,
        EditedInput::Disk,
        target_2,
        &mut probe_cached,
        req,
    )
    .expect("probe request 1 fills cache");
    assert!(!first.raster_cache_hit);
    assert!(probe_cached.has_cached_frame());
    assert_eq!(worker_requests_sent(probe_cached.backend()), Some(1));
    first.owner.discard();

    // Miss on a different viewport poisons the probe worker.
    let bad_miss_req = PreviewRasterRequest::viewport(
        150,
        PixelViewport {
            x: 184,
            y: 260,
            width: 900,
            height: 600,
        },
    );
    match preview_page_from_retention_cached(
        &chain.pool,
        &chain.session,
        &chain.run_token,
        EditedInput::Disk,
        target_2,
        &mut probe_cached,
        bad_miss_req,
    ) {
        Err(RetainedPreviewError::Raster(PreviewRasterError::WorkerProtocol(_))) => {}
        Ok(_) => panic!("probe request 2 must fail with WorkerProtocol"),
        Err(other) => panic!("expected WorkerProtocol, got {other}"),
    }
    assert!(!probe_cached.has_cached_frame());
    assert!(!probe_cached.backend().is_usable());

    // Exact repeat of request #1 must fail closed with WorkerUnavailable (never serve cached pixels).
    match preview_page_from_retention_cached(
        &chain.pool,
        &chain.session,
        &chain.run_token,
        EditedInput::Disk,
        target_2,
        &mut probe_cached,
        req,
    ) {
        Err(RetainedPreviewError::Raster(PreviewRasterError::WorkerUnavailable(_))) => {}
        Ok(_) => panic!("poisoned worker must not serve cached pixels"),
        Err(other) => panic!("expected WorkerUnavailable, got {other}"),
    }

    // (b) Real warm worker killed externally while cache entry is live, plus shut-down worker.
    if let Some(worker_bin) = resolve_worker_binary() {
        let mut live_cached = CachedPreviewRasterBackend::new(PreviewRasterBackend::WarmWorker(
            WarmPopplerPreviewRasterizer::start(&worker_bin, PreviewRasterLimits::default())
                .expect("start real warm worker"),
        ));
        let warm_fill = preview_page_from_retention_cached(
            &chain.pool,
            &chain.session,
            &chain.run_token,
            EditedInput::Disk,
            target_2,
            &mut live_cached,
            req,
        )
        .expect("real worker fills cache");
        assert!(!warm_fill.raster_cache_hit);
        assert!(live_cached.has_cached_frame());
        assert_eq!(worker_requests_sent(live_cached.backend()), Some(1));
        warm_fill.owner.discard();

        let pid = match live_cached.backend() {
            PreviewRasterBackend::WarmWorker(w) => w.worker_pid().expect("worker pid"),
            PreviewRasterBackend::SingleShot(_) => unreachable!(),
        };
        assert_eq!(unsafe { libc::kill(pid as libc::pid_t, libc::SIGKILL) }, 0);
        // Wait briefly for kernel to mark killed child zombie before testing cache-hit detection.
        let stat_path = format!("/proc/{pid}/stat");
        let wait_deadline = Instant::now() + std::time::Duration::from_millis(500);
        while Instant::now() < wait_deadline {
            match std::fs::read_to_string(&stat_path) {
                Ok(stat) if stat.contains(") Z ") => break,
                Err(_) => break,
                _ => std::thread::sleep(std::time::Duration::from_millis(5)),
            }
        }

        // Identical page-2 request would otherwise hit cache; must detect dead worker and fail closed.
        match preview_page_from_retention_cached(
            &chain.pool,
            &chain.session,
            &chain.run_token,
            EditedInput::Disk,
            target_2,
            &mut live_cached,
            req,
        ) {
            Err(RetainedPreviewError::Raster(
                PreviewRasterError::ProcessFailed { .. } | PreviewRasterError::WorkerProtocol(_),
            )) => {}
            Ok(_) => panic!("externally killed worker must not serve cached pixels"),
            Err(other) => panic!("expected ProcessFailed or WorkerProtocol, got {other}"),
        }
        assert!(!live_cached.has_cached_frame());
        assert!(!live_cached.backend().is_usable());
        assert_eq!(worker_requests_sent(live_cached.backend()), Some(1));

        match preview_page_from_retention_cached(
            &chain.pool,
            &chain.session,
            &chain.run_token,
            EditedInput::Disk,
            target_2,
            &mut live_cached,
            req,
        ) {
            Err(RetainedPreviewError::Raster(PreviewRasterError::WorkerUnavailable(_))) => {}
            Ok(_) => panic!("subsequent call on poisoned worker must fail closed"),
            Err(other) => panic!("expected WorkerUnavailable, got {other}"),
        }

        // Shut-down worker must also never serve cached pixels.
        let mut closed_cached = CachedPreviewRasterBackend::new(PreviewRasterBackend::WarmWorker(
            WarmPopplerPreviewRasterizer::start(&worker_bin, PreviewRasterLimits::default())
                .expect("start warm worker for shutdown check"),
        ));
        let fill2 = preview_page_from_retention_cached(
            &chain.pool,
            &chain.session,
            &chain.run_token,
            EditedInput::Disk,
            target_2,
            &mut closed_cached,
            req,
        )
        .expect("fill before shutdown");
        fill2.owner.discard();
        assert!(closed_cached.has_cached_frame());
        closed_cached.shutdown_worker().expect("clean shutdown");
        assert!(!closed_cached.has_cached_frame());

        match preview_page_from_retention_cached(
            &chain.pool,
            &chain.session,
            &chain.run_token,
            EditedInput::Disk,
            target_2,
            &mut closed_cached,
            req,
        ) {
            Err(RetainedPreviewError::Raster(PreviewRasterError::WorkerUnavailable(_))) => {}
            Ok(_) => panic!("shut-down worker must not serve cached pixels"),
            Err(other) => panic!("expected WorkerUnavailable after shutdown, got {other}"),
        }
    }

    let _ = std::fs::remove_dir_all(&root);
}

/// Short paired release timing comparison for the opt-in one-entry last-frame cache
/// on the 3-page article at 150 DPI viewport:
/// - Hit comparison (2 warmup + 7 measured, alternating order): edits on page 3 while
///   requesting page 2 (uncached warm worker vs cached warm worker).
/// - Miss cost check (1 warmup + 5 measured, alternating order): edits on page 2 while
///   requesting page 2 (forced cache misses on every call).
#[cfg(target_os = "linux")]
#[test]
#[ignore]
fn paired_release_retained_preview_last_frame_cache_perf() {
    let Some(format) = require_format() else {
        return;
    };
    assert!(Path::new(PDFTOPPM).is_file(), "pdftoppm missing at {PDFTOPPM}");

    let root = scratch("retained-preview-last-frame-cache-perf");
    let template = build_article_template(&format, &root);
    let arm_u = start_article_pool_chain(&format, &template, &root, "arm-uncached");
    let arm_c = start_article_pool_chain(&format, &template, &root, "arm-cached");

    let target_2 = ShippedPageTarget::new(2).unwrap();
    let req = PreviewRasterRequest::viewport(
        150,
        PixelViewport {
            x: 180,
            y: 260,
            width: 900,
            height: 600,
        },
    );

    let worker_bin = resolve_worker_binary();
    let make_backend = || match &worker_bin {
        Some(worker) => (
            PreviewRasterBackend::WarmWorker(
                WarmPopplerPreviewRasterizer::start(worker, PreviewRasterLimits::default())
                    .expect("start warm worker"),
            ),
            "warm_worker",
        ),
        None => (
            PreviewRasterBackend::SingleShot(PopplerPreviewRasterizer::new()),
            "single_shot",
        ),
    };
    let (mut uncached_backend, backend_label) = make_backend();
    let (raw_cached_backend, _) = make_backend();
    let mut cached_backend = CachedPreviewRasterBackend::new(raw_cached_backend);

    let ms = |ns: u128| ns as f64 / 1_000_000.0;
    let msi = |ns: i128| ns as f64 / 1_000_000.0;
    let median_i128 = |values: &[i128]| -> i128 {
        let mut s = values.to_vec();
        s.sort_unstable();
        s[s.len() / 2]
    };

    println!(
        "SCOPE=PAIRED_LAST_FRAME_CACHE_ARTICLE_P2_ON_P3_EDIT BACKEND={backend_label} TARGET_PAGE=2\n\
         pair\trole\torder\tu_rast_ms\tc_rast_ms\trast_save_ms\tu_vp_ms\tc_vp_ms\tvp_save_ms\tu_whole_ms\tc_whole_ms\tc_hit\tu_reqs\tc_reqs\tpdf_bytes"
    );

    let mut u_rast = Vec::new();
    let mut c_rast = Vec::new();
    let mut s_rast = Vec::new();
    let mut u_vp = Vec::new();
    let mut c_vp = Vec::new();
    let mut s_vp = Vec::new();
    let mut u_whole = Vec::new();
    let mut c_whole = Vec::new();
    let mut s_whole = Vec::new();
    let mut pdf_bytes_len = 0usize;

    for pair in 1..=9usize {
        let measured = pair >= 3;
        let role = if measured { "measured" } else { "warmup" };
        let u_first = pair % 2 == 1;
        let order = if u_first { "U_then_C" } else { "C_then_U" };
        let edited_source = ARTICLE_SOURCE.replace(
            "Page three text. No preview.",
            &format!("Page three EDITED{pair} text. No preview."),
        );
        let expected_head = (pair + 1) as u64;

        let run_u = |backend: &mut PreviewRasterBackend| {
            let t_all = Instant::now();
            std::fs::write(arm_u.run_dir.join("main.tex"), &edited_source).expect("write u");
            arm_u
                .session
                .request_source_revision(&disk_request())
                .expect("req u");
            let mut res = preview_page_from_retention(
                &arm_u.pool,
                &arm_u.session,
                &arm_u.run_token,
                EditedInput::Disk,
                target_2,
                backend,
                req,
            )
            .expect("uncached preview");
            let vp_ns = t_all.elapsed().as_nanos();
            let rast_ns = res.timings.raster.as_nanos();
            let st = res.owner.try_continue().expect("continue u");
            assert!(!st.exit_failure && st.pages == 3);
            let term = terminal(&res.owner);
            let committed = res.owner.commit().expect("commit u");
            assert_eq!(committed.continuity_head, Some(expected_head));
            let whole_ns = t_all.elapsed().as_nanos();
            (rast_ns, vp_ns, whole_ns, res.preview.bytes, res.raster.rgba, committed, term)
        };

        let run_c = |backend: &mut CachedPreviewRasterBackend| {
            let t_all = Instant::now();
            std::fs::write(arm_c.run_dir.join("main.tex"), &edited_source).expect("write c");
            arm_c
                .session
                .request_source_revision(&disk_request())
                .expect("req c");
            let mut res = preview_page_from_retention_cached(
                &arm_c.pool,
                &arm_c.session,
                &arm_c.run_token,
                EditedInput::Disk,
                target_2,
                backend,
                req,
            )
            .expect("cached preview");
            let vp_ns = t_all.elapsed().as_nanos();
            let rast_ns = res.timings.raster.as_nanos();
            let st = res.owner.try_continue().expect("continue c");
            assert!(!st.exit_failure && st.pages == 3);
            let term = terminal(&res.owner);
            let committed = res.owner.commit().expect("commit c");
            assert_eq!(committed.continuity_head, Some(expected_head));
            let whole_ns = t_all.elapsed().as_nanos();
            (
                rast_ns,
                vp_ns,
                whole_ns,
                res.preview.bytes,
                res.raster,
                res.raster_cache_hit,
                committed,
                term,
            )
        };

        let (ru, rc) = if u_first {
            let ru = run_u(&mut uncached_backend);
            let rc = run_c(&mut cached_backend);
            (ru, rc)
        } else {
            let rc = run_c(&mut cached_backend);
            let ru = run_u(&mut uncached_backend);
            (ru, rc)
        };

        assert_eq!(ru.3, rc.3, "pair {pair}: preview PDF diverged");
        assert_eq!(ru.4, rc.4.rgba, "pair {pair}: preview RGBA diverged");
        if pair == 1 {
            assert!(!rc.5, "pair 1 must be cold miss");
        } else {
            assert!(rc.5, "pair {pair} off-page edit must hit last-frame cache");
        }
        let u_reqs = worker_requests_sent(&uncached_backend).unwrap_or(0);
        let c_reqs = worker_requests_sent(cached_backend.backend()).unwrap_or(0);
        if worker_bin.is_some() {
            assert_eq!(u_reqs, pair as u64);
            assert_eq!(c_reqs, 1, "cached warm worker must stay at 1 total request");
        }

        if pair == 3 || pair == 9 {
            let oracle = run_clean_oracle(&format, &arm_c.run_dir, &root, &format!("hit-p{pair}"));
            let oracle_rgba = rasterize_oracle_page(
                &oracle.pdf_bytes,
                2,
                req,
                &root.join(format!("oracle-hit-p{pair}.pdf")),
            );
            assert_eq!(rc.4.rgba, oracle_rgba.rgba, "pair {pair}: oracle RGBA mismatch");
            assert_committed_matches_oracle(&ru.5, &ru.6, &oracle, &format!("hit p{pair} U"));
            assert_committed_matches_oracle(&rc.6, &rc.7, &oracle, &format!("hit p{pair} C"));
        }

        pdf_bytes_len = rc.3.len();
        let sr = ru.0 as i128 - rc.0 as i128;
        let sv = ru.1 as i128 - rc.1 as i128;
        let sw = ru.2 as i128 - rc.2 as i128;
        println!(
            "{pair}\t{role}\t{order}\t{:.3}\t{:.3}\t{:+.3}\t{:.3}\t{:.3}\t{:+.3}\t{:.3}\t{:.3}\t{}\t{u_reqs}\t{c_reqs}\t{pdf_bytes_len}",
            ms(ru.0),
            ms(rc.0),
            msi(sr),
            ms(ru.1),
            ms(rc.1),
            msi(sv),
            ms(ru.2),
            ms(rc.2),
            rc.5,
        );
        if measured {
            u_rast.push(ru.0);
            c_rast.push(rc.0);
            s_rast.push(sr);
            u_vp.push(ru.1);
            c_vp.push(rc.1);
            s_vp.push(sv);
            u_whole.push(ru.2);
            c_whole.push(rc.2);
            s_whole.push(sw);
        }
    }

    println!(
        "HIT_SUMMARY (n=7, pdf_bytes={pdf_bytes_len}): \
         raster U={:.3}ms C={:.3}ms paired_save={:+.3}ms ({:.1}x) | \
         edit_to_viewport U={:.3}ms C={:.3}ms paired_save={:+.3}ms ({:.2}x) | \
         whole_edit_commit U={:.3}ms C={:.3}ms paired_save={:+.3}ms ({:.2}x)",
        ms(median_u128(&u_rast)),
        ms(median_u128(&c_rast)),
        msi(median_i128(&s_rast)),
        median_u128(&u_rast) as f64 / median_u128(&c_rast).max(1) as f64,
        ms(median_u128(&u_vp)),
        ms(median_u128(&c_vp)),
        msi(median_i128(&s_vp)),
        median_u128(&u_vp) as f64 / median_u128(&c_vp).max(1) as f64,
        ms(median_u128(&u_whole)),
        ms(median_u128(&c_whole)),
        msi(median_i128(&s_whole)),
        median_u128(&u_whole) as f64 / median_u128(&c_whole).max(1) as f64,
    );

    // Forced-miss overhead check (1 warmup + 5 measured): edit page 2 on every pair.
    let mut mu_rast = Vec::new();
    let mut mc_rast = Vec::new();
    let mut ms_rast = Vec::new();
    let mut mu_vp = Vec::new();
    let mut mc_vp = Vec::new();
    for idx in 0..6usize {
        let measured = idx >= 1;
        let u_first = idx % 2 == 0;
        let edited_source = ARTICLE_SOURCE.replace(ORIGINAL_MARKER, EDITED_MARKERS[idx]);
        let expected_head = (10 + idx + 1) as u64;

        let run_u = |backend: &mut PreviewRasterBackend| {
            let t_all = Instant::now();
            std::fs::write(arm_u.run_dir.join("main.tex"), &edited_source).expect("write mu");
            arm_u
                .session
                .request_source_revision(&disk_request())
                .expect("req mu");
            let mut res = preview_page_from_retention(
                &arm_u.pool,
                &arm_u.session,
                &arm_u.run_token,
                EditedInput::Disk,
                target_2,
                backend,
                req,
            )
            .expect("uncached miss preview");
            let vp_ns = t_all.elapsed().as_nanos();
            let rast_ns = res.timings.raster.as_nanos();
            let st = res.owner.try_continue().expect("continue mu");
            assert!(!st.exit_failure && st.pages == 3);
            let committed = res.owner.commit().expect("commit mu");
            assert_eq!(committed.continuity_head, Some(expected_head));
            (rast_ns, vp_ns, res.raster.rgba)
        };

        let run_c = |backend: &mut CachedPreviewRasterBackend| {
            let t_all = Instant::now();
            std::fs::write(arm_c.run_dir.join("main.tex"), &edited_source).expect("write mc");
            arm_c
                .session
                .request_source_revision(&disk_request())
                .expect("req mc");
            let mut res = preview_page_from_retention_cached(
                &arm_c.pool,
                &arm_c.session,
                &arm_c.run_token,
                EditedInput::Disk,
                target_2,
                backend,
                req,
            )
            .expect("cached miss preview");
            let vp_ns = t_all.elapsed().as_nanos();
            let rast_ns = res.timings.raster.as_nanos();
            assert!(!res.raster_cache_hit, "page-2 edit must miss cache");
            let st = res.owner.try_continue().expect("continue mc");
            assert!(!st.exit_failure && st.pages == 3);
            let committed = res.owner.commit().expect("commit mc");
            assert_eq!(committed.continuity_head, Some(expected_head));
            (rast_ns, vp_ns, res.raster)
        };

        let (ru, rc) = if u_first {
            let ru = run_u(&mut uncached_backend);
            let rc = run_c(&mut cached_backend);
            (ru, rc)
        } else {
            let rc = run_c(&mut cached_backend);
            let ru = run_u(&mut uncached_backend);
            (ru, rc)
        };
        assert_eq!(ru.2, rc.2.rgba, "miss idx {idx}: RGBA diverged");
        if measured {
            mu_rast.push(ru.0);
            mc_rast.push(rc.0);
            ms_rast.push(rc.0 as i128 - ru.0 as i128);
            mu_vp.push(ru.1);
            mc_vp.push(rc.1);
        }
    }
    println!(
        "MISS_SUMMARY (n=5, forced page-2 edits): \
         raster U={:.3}ms C_miss={:.3}ms paired_delta(C-U)={:+.3}ms | \
         edit_to_viewport U={:.3}ms C_miss={:.3}ms | \
         worker_reqs U={:?} C={:?}",
        ms(median_u128(&mu_rast)),
        ms(median_u128(&mc_rast)),
        msi(median_i128(&ms_rast)),
        ms(median_u128(&mu_vp)),
        ms(median_u128(&mc_vp)),
        worker_requests_sent(&uncached_backend),
        worker_requests_sent(cached_backend.backend()),
    );

    if let PreviewRasterBackend::WarmWorker(mut warm) = uncached_backend {
        warm.shutdown().expect("shutdown uncached warm worker");
    }
    cached_backend
        .shutdown_worker()
        .expect("shutdown cached warm worker");
    let _ = std::fs::remove_dir_all(&root);
}

fn edit_source_line(source: &str, line: usize, from: &str, to: &str) -> String {
    let mut lines: Vec<String> = source.lines().map(str::to_string).collect();
    let target = lines.get_mut(line - 1).expect("source line");
    let replaced = target.replacen(from, to, 1);
    assert_ne!(replaced, *target, "line {line} marker `{from}` must apply");
    *target = replaced;
    let mut out = lines.join("\n");
    if source.ends_with('\n') {
        out.push('\n');
    }
    out
}

#[cfg(target_os = "linux")]
#[test]
fn retained_preview_refresh_early_then_late_matches_oracle_and_preserves_preamble() {
    let Some(format) = require_format() else {
        return;
    };
    assert!(Path::new(PDFTOPPM).is_file(), "pdftoppm missing at {PDFTOPPM}");

    let fixture_02010 = Path::new(FIXTURE_02010_DIR);
    let use_02010 = fixture_02010.join("main.tex").is_file()
        && fixture_02010.join("main.aux").is_file();
    let root = scratch("retained-preview-refresh-early-late");

    let (
        fixture_label,
        template_dir,
        original_source,
        expected_total_pages,
        capture_pages,
        early_target,
        late_target,
        expected_late_selected_pages,
        vp,
    ) = if use_02010 {
        let tpl = root.join("template-02010");
        std::fs::create_dir_all(&tpl).expect("tpl dir");
        for name in ["main.tex", "main.aux"] {
            std::fs::copy(fixture_02010.join(name), tpl.join(name)).expect("copy 02010 template");
        }
        let src = std::fs::read_to_string(tpl.join("main.tex")).expect("read 02010");
        (
            "02010",
            tpl,
            src,
            27i32,
            vec![10i32, 20, 25],
            ShippedPageTarget::new(2).unwrap(),
            ShippedPageTarget::new(26).unwrap(),
            25i32,
            PixelViewport {
                x: 150,
                y: 700,
                width: 900,
                height: 600,
            },
        )
    } else {
        let tpl = build_article_template(&format, &root);
        (
            "article",
            tpl,
            ARTICLE_SOURCE.to_string(),
            3i32,
            vec![1i32, 2],
            ShippedPageTarget::new(1).unwrap(),
            ShippedPageTarget::new(3).unwrap(),
            2i32,
            PixelViewport {
                x: 180,
                y: 260,
                width: 900,
                height: 600,
            },
        )
    };

    let run_dir = root.join("live");
    copy_tree_preserving(&template_dir, &run_dir);
    let session = Session::new(&format, &run_dir, continuity_profile()).expect("continuity session");
    let mut p0 = session.start(disk_request()).expect("p0 start");
    let run_token = p0.run_token().expect("run token").clone();
    let mut pool = SnapshotRetention::new(NonZeroUsize::new(1 + capture_pages.len()).unwrap());

    match p0
        .try_run_until(SnapshotBoundary::EndPreamble)
        .expect("pause EndPreamble")
    {
        RunUntil::Paused(st) => assert_eq!(st.pages, 0),
        RunUntil::Finished(st) => panic!("finished before EndPreamble: {st:?}"),
    }
    let id_p0 = retain_paused(&mut pool, &session, &mut p0);
    for &page in &capture_pages {
        match p0
            .try_continue_until(ShippedPageTarget::new(page).unwrap())
            .expect("pause capture page")
        {
            RunUntil::Paused(st) => assert_eq!(st.pages, page),
            RunUntil::Finished(st) => panic!("finished before page {page}: {st:?}"),
        }
        let _ = retain_paused(&mut pool, &session, &mut p0);
    }
    let p0_status = p0.try_continue().expect("finish p0");
    assert!(!p0_status.exit_failure && p0_status.pages == expected_total_pages);
    let p0_committed = p0.commit().expect("commit p0");
    assert_eq!(p0_committed.continuity_head, Some(1));
    assert_eq!(pool.len(), 1 + capture_pages.len());
    assert_eq!(pool.generation(), 0);

    let capture_targets: Vec<ShippedPageTarget> = capture_pages
        .iter()
        .map(|&page| ShippedPageTarget::new(page).unwrap())
        .collect();
    let req = PreviewRasterRequest::viewport(150, vp);
    let mut backend = match resolve_worker_binary() {
        Some(worker) => PreviewRasterBackend::WarmWorker(
            WarmPopplerPreviewRasterizer::start(&worker, PreviewRasterLimits::default())
                .expect("start warm worker"),
        ),
        None => PreviewRasterBackend::SingleShot(PopplerPreviewRasterizer::new()),
    };

    // 1. Early prefix edit #1 (invalidates all later checkpoints):
    //    explicitly request preview + replacement plan preserving preamble + later captures.
    let early1_source = if use_02010 {
        edit_source_line(&original_source, 178, "classical", "classic01")
    } else {
        original_source.replace("Page one text A B a.", "Page one t01t A B a.")
    };
    std::fs::write(run_dir.join("main.tex"), &early1_source).expect("write early1");
    let oracle_early1 = run_clean_oracle(&format, &run_dir, &root, "early1");
    let oracle_early1_rgba = rasterize_oracle_page(
        &oracle_early1.pdf_bytes,
        early_target.get() as usize,
        req,
        &root.join("oracle-early1.pdf"),
    );

    let files_before_early1 = record_files(&run_dir);
    session
        .request_source_revision(&disk_request())
        .expect("request early1");
    let early1_plan =
        RetainedRefreshPlan::new(true, capture_targets.clone()).expect("early1 refresh plan");
    let early1_preview = preview_page_from_retention_with_refresh(
        &mut pool,
        &session,
        &run_token,
        EditedInput::Disk,
        early_target,
        early1_plan,
        &mut backend,
        req,
    )
    .expect("preview early1 with refresh");

    assert_eq!(early1_preview.selected_id, id_p0);
    assert_eq!(early1_preview.selected_captured_pages, 0);
    assert!(early1_preview.preamble_captured);
    assert_eq!(early1_preview.preview.page_number, early_target.get() as usize);
    assert_eq!(
        early1_preview.raster.rgba, oracle_early1_rgba.rgba,
        "{fixture_label} early1 preview pixels must match clean oracle bit-for-bit"
    );
    assert_eq!(early1_preview.pending.owner().phase(), AttemptPhase::Paused);
    assert_eq!(
        early1_preview.pending.owner().status().pages,
        early_target.get()
    );
    assert_eq!(early1_preview.pending.pool().generation(), 0);
    assert_eq!(early1_preview.pending.pool().len(), 1 + capture_pages.len());
    assert!(early1_preview.pending.pool().has_staged());
    assert_eq!(early1_preview.pending.pool().staged_len(), 1);
    assert_eq!(session.continuity_head(), Some(1));
    assert_eq!(
        files_before_early1,
        record_files(&run_dir),
        "preview with refresh must not publish or touch durable files before finish"
    );

    let early1_preview_timings = early1_preview.timings;
    let early1_finish_timings = match early1_preview.finish_and_promote(&session) {
        RetainedRefreshDisposition::Promoted {
            committed,
            terminal_bytes,
            promoted_generation,
            preamble_captured,
            captured_pages,
            skipped_capture_pages,
            timings,
        } => {
            assert_eq!(promoted_generation, 1);
            assert!(preamble_captured);
            assert_eq!(captured_pages, capture_pages);
            assert!(skipped_capture_pages.is_empty());
            assert_eq!(committed.continuity_head, Some(2));
            assert!(committed.continuity_seal.is_some());
            assert_committed_matches_oracle(
                &committed,
                terminal_bytes.as_deref().expect("early1 terminal"),
                &oracle_early1,
                "early1 refresh commit",
            );
            timings
        }
        other => panic!("expected Promoted for early1, got {other:?}"),
    };
    assert_eq!(pool.generation(), 1);
    assert_eq!(pool.len(), 1 + capture_pages.len());
    assert!(!pool.has_staged());
    assert_eq!(session.continuity_generation(), Some(1));

    // 2. Late edit #1 after promoted g1:
    //    existing preview-only path selects the refreshed late checkpoint (page 25 on 02010 / page 2 on article).
    let late1_source = if use_02010 {
        edit_source_line(&early1_source, 1520, "variety", "varie01")
    } else {
        early1_source.replace(
            "Page three text. No preview.",
            "Page three t01t. No preview.",
        )
    };
    std::fs::write(run_dir.join("main.tex"), &late1_source).expect("write late1");
    let oracle_late1 = run_clean_oracle(&format, &run_dir, &root, "late1");
    let oracle_late1_rgba = rasterize_oracle_page(
        &oracle_late1.pdf_bytes,
        late_target.get() as usize,
        req,
        &root.join("oracle-late1.pdf"),
    );
    let files_before_late1 = record_files(&run_dir);
    session
        .request_source_revision(&disk_request())
        .expect("request late1");
    let mut late1_preview = preview_page_from_retention(
        &pool,
        &session,
        &run_token,
        EditedInput::Disk,
        late_target,
        &mut backend,
        req,
    )
    .expect("preview late1 from refreshed g1 pool");
    assert_eq!(
        late1_preview.selected_captured_pages, expected_late_selected_pages,
        "{fixture_label} late1 must select refreshed g1 checkpoint"
    );
    assert_eq!(late1_preview.preview.page_number, late_target.get() as usize);
    assert_eq!(
        late1_preview.raster.rgba, oracle_late1_rgba.rgba,
        "{fixture_label} late1 preview pixels must match clean oracle bit-for-bit"
    );
    assert_eq!(pool.generation(), 1);
    assert!(!pool.has_staged());
    assert_eq!(files_before_late1, record_files(&run_dir));

    let late1_status = late1_preview.owner.try_continue().expect("finish late1");
    assert!(!late1_status.exit_failure && late1_status.pages == expected_total_pages);
    let late1_term = terminal(&late1_preview.owner);
    let late1_committed = late1_preview.owner.commit().expect("commit late1");
    assert_eq!(late1_committed.continuity_head, Some(3));
    assert_committed_matches_oracle(&late1_committed, &late1_term, &oracle_late1, "late1 commit");

    // 3. Second early edit #2: proves the derived preamble captured in g1 survived promotion
    //    and enables g1 -> g2 preview + refresh without losing early fallback.
    let early2_source = if use_02010 {
        edit_source_line(&late1_source, 178, "classic01", "classic02")
    } else {
        late1_source.replace("Page one t01t A B a.", "Page one t02t A B a.")
    };
    std::fs::write(run_dir.join("main.tex"), &early2_source).expect("write early2");
    let oracle_early2 = run_clean_oracle(&format, &run_dir, &root, "early2");
    let oracle_early2_rgba = rasterize_oracle_page(
        &oracle_early2.pdf_bytes,
        early_target.get() as usize,
        req,
        &root.join("oracle-early2.pdf"),
    );
    session
        .request_source_revision(&disk_request())
        .expect("request early2");
    let early2_plan =
        RetainedRefreshPlan::new(true, capture_targets).expect("early2 refresh plan");
    let early2_preview = preview_page_from_retention_with_refresh(
        &mut pool,
        &session,
        &run_token,
        EditedInput::Disk,
        early_target,
        early2_plan,
        &mut backend,
        req,
    )
    .expect("preview early2 from g1 derived preamble");
    assert_eq!(
        early2_preview.selected_captured_pages, 0,
        "early2 must select g1 derived preamble checkpoint"
    );
    assert!(early2_preview.preamble_captured);
    assert_eq!(early2_preview.raster.rgba, oracle_early2_rgba.rgba);
    match early2_preview.finish_and_promote(&session) {
        RetainedRefreshDisposition::Promoted {
            committed,
            terminal_bytes,
            promoted_generation,
            preamble_captured,
            captured_pages,
            skipped_capture_pages,
            ..
        } => {
            assert_eq!(promoted_generation, 2);
            assert!(preamble_captured);
            assert_eq!(captured_pages, capture_pages);
            assert!(skipped_capture_pages.is_empty());
            assert_eq!(committed.continuity_head, Some(4));
            assert_committed_matches_oracle(
                &committed,
                terminal_bytes.as_deref().expect("early2 terminal"),
                &oracle_early2,
                "early2 refresh g2 commit",
            );
        }
        other => panic!("expected Promoted for early2, got {other:?}"),
    }
    assert_eq!(pool.generation(), 2);
    assert_eq!(pool.len(), 1 + capture_pages.len());
    assert!(!pool.has_staged());
    assert_eq!(session.continuity_generation(), Some(2));

    let ms = |d: std::time::Duration| d.as_secs_f64() * 1000.0;
    let early1_preview_wall = early1_preview_timings.preview.select
        + early1_preview_timings.preview.instantiate
        + early1_preview_timings.preview.continue_to_page
        + early1_preview_timings.preview.export
        + early1_preview_timings.preview.raster;
    let late1_preview_wall = late1_preview.timings.select
        + late1_preview.timings.instantiate
        + late1_preview.timings.continue_to_page
        + late1_preview.timings.export
        + late1_preview.timings.raster;
    eprintln!(
        "RETAINED_PREVIEW_REFRESH fixture={fixture_label} \
         early1(sel=p0->g1): preview={:.3}ms begin={:.3}ms preamble_cap={:.3}ms \
         tail_cont={:.3}ms later_caps={:.3}ms commit={:.3}ms promote={:.3}ms | \
         late1(sel=p{}@g1): preview={:.3}ms commit={:.3}ms | g2_promoted=true",
        ms(early1_preview_wall),
        ms(early1_preview_timings.begin_staged),
        ms(early1_preview_timings.preamble_capture),
        ms(early1_finish_timings.continue_tail),
        ms(early1_finish_timings.later_captures),
        ms(early1_finish_timings.commit),
        ms(early1_finish_timings.promote),
        late1_preview.selected_captured_pages,
        ms(late1_preview_wall),
        ms(late1_committed.timings.publication),
    );

    if let PreviewRasterBackend::WarmWorker(mut warm) = backend {
        warm.shutdown().expect("shutdown warm worker");
    }
    let _ = std::fs::remove_dir_all(&root);
}

#[cfg(target_os = "linux")]
#[test]
fn retained_preview_refresh_dispositions_cancel_and_preserve_pool_on_failure() {
    let Some(format) = require_format() else {
        return;
    };
    assert!(Path::new(PDFTOPPM).is_file(), "pdftoppm missing at {PDFTOPPM}");

    let target_1 = ShippedPageTarget::new(1).unwrap();
    let target_2 = ShippedPageTarget::new(2).unwrap();
    let target_99 = ShippedPageTarget::new(99).unwrap();

    // 1. Plan validation refuses empty and non-increasing capture lists.
    assert_eq!(
        RetainedRefreshPlan::new(false, Vec::new()),
        Err(RetainedRefreshPlanError::Empty)
    );
    assert_eq!(
        RetainedRefreshPlan::new(true, vec![target_2, target_1]),
        Err(RetainedRefreshPlanError::NonIncreasingCapturePages {
            previous: 2,
            next: 1,
        })
    );
    assert_eq!(
        RetainedRefreshPlan::new(true, vec![target_1, target_1]),
        Err(RetainedRefreshPlanError::NonIncreasingCapturePages {
            previous: 1,
            next: 1,
        })
    );

    let root = scratch("retained-preview-refresh-dispositions");
    let template = build_article_template(&format, &root);
    let mut chain = start_article_pool_chain(&format, &template, &root, "live");

    let req = PreviewRasterRequest::viewport(
        150,
        PixelViewport {
            x: 180,
            y: 260,
            width: 900,
            height: 600,
        },
    );
    let mut backend = PreviewRasterBackend::SingleShot(PopplerPreviewRasterizer::new());

    // 2. Explicit cancel() and implicit Drop both retire staged set without modifying pool or disk.
    let early_edit = ARTICLE_SOURCE.replace("Page one text A B a.", "Page one t01t A B a.");
    std::fs::write(chain.run_dir.join("main.tex"), &early_edit).expect("write early");
    let oracle_early = run_clean_oracle(&format, &chain.run_dir, &root, "early-cancel");
    let oracle_early_p1 = rasterize_oracle_page(
        &oracle_early.pdf_bytes,
        1,
        req,
        &root.join("oracle-early-p1.pdf"),
    );
    let files_before = record_files(&chain.run_dir);
    chain
        .session
        .request_source_revision(&disk_request())
        .expect("req cancel");
    let res_cancel = preview_page_from_retention_with_refresh(
        &mut chain.pool,
        &chain.session,
        &chain.run_token,
        EditedInput::Disk,
        target_1,
        RetainedRefreshPlan::new(true, vec![target_1, target_2]).unwrap(),
        &mut backend,
        req,
    )
    .expect("preview for cancel");
    assert_eq!(res_cancel.selected_id, chain.id_p0);
    assert!(res_cancel.preamble_captured);
    assert_eq!(res_cancel.raster.rgba, oracle_early_p1.rgba);
    assert!(res_cancel.pending.pool().has_staged());
    assert_eq!(res_cancel.pending.pool().staged_len(), 1);
    let cancelled = res_cancel.cancel();
    assert!(cancelled.staged_cancelled);
    assert_eq!(cancelled.status.pages, 1);
    assert!(!chain.pool.has_staged());
    assert_eq!(chain.pool.generation(), 0);
    assert_eq!(chain.pool.len(), 3);
    assert_eq!(chain.session.continuity_head(), Some(1));
    assert_eq!(files_before, record_files(&chain.run_dir));

    // Implicit Drop retirement.
    chain
        .session
        .request_source_revision(&disk_request())
        .expect("req drop");
    {
        let res_drop = preview_page_from_retention_with_refresh(
            &mut chain.pool,
            &chain.session,
            &chain.run_token,
            EditedInput::Disk,
            target_1,
            RetainedRefreshPlan::new(true, vec![target_1, target_2]).unwrap(),
            &mut backend,
            req,
        )
        .expect("preview for drop");
        assert!(res_drop.pending.pool().has_staged());
    }
    assert!(!chain.pool.has_staged());
    assert_eq!(chain.pool.generation(), 0);
    assert_eq!(chain.pool.len(), 3);
    assert_eq!(chain.session.continuity_head(), Some(1));
    assert_eq!(files_before, record_files(&chain.run_dir));

    // 3. AlreadyActive refuses before selection/instantiation and preserves pre-existing staged set.
    chain
        .session
        .request_source_revision(&disk_request())
        .expect("req already active");
    let pre_existing_branch = match chain
        .pool
        .select_before_page(&chain.session, &chain.run_token, EditedInput::Disk, target_1)
    {
        SelectionOutcome::Selected(sel) => sel.instantiate().expect("instantiate pre-existing"),
        SelectionOutcome::NotSelected(f) => panic!("select pre-existing failed: {f:?}"),
    };
    chain
        .pool
        .begin_staged(&chain.session, &pre_existing_branch)
        .expect("begin pre-existing staged");
    assert!(chain.pool.has_staged());
    match preview_page_from_retention_with_refresh(
        &mut chain.pool,
        &chain.session,
        &chain.run_token,
        EditedInput::Disk,
        target_1,
        RetainedRefreshPlan::new(true, vec![target_1]).unwrap(),
        &mut backend,
        req,
    ) {
        Err(RetainedPreviewRefreshError::Stage {
            stage: RetainedRefreshStagePoint::BeginStaged,
            error: StageError::AlreadyActive,
        }) => {}
        Ok(_) => panic!("expected AlreadyActive refusal"),
        Err(other) => panic!("unexpected error for AlreadyActive: {other}"),
    }
    assert!(
        chain.pool.has_staged(),
        "AlreadyActive refusal must never cancel or disturb the pre-existing staged set"
    );
    assert!(chain.pool.cancel_staged());
    pre_existing_branch.discard();

    // 4. Preview-phase error (DocumentEndedBeforeTarget) cancels its own staged set cleanly.
    chain
        .session
        .request_source_revision(&disk_request())
        .expect("req end-before-target");
    match preview_page_from_retention_with_refresh(
        &mut chain.pool,
        &chain.session,
        &chain.run_token,
        EditedInput::Disk,
        target_99,
        RetainedRefreshPlan::new(true, vec![target_1, target_2]).unwrap(),
        &mut backend,
        req,
    ) {
        Err(RetainedPreviewRefreshError::Preview(
            RetainedPreviewError::DocumentEndedBeforeTarget {
                requested_page: 99,
                actual_pages: 3,
                ..
            },
        )) => {}
        Ok(_) => panic!("expected DocumentEndedBeforeTarget"),
        Err(other) => panic!("unexpected error for target 99: {other}"),
    }
    assert!(!chain.pool.has_staged());
    assert_eq!(chain.pool.generation(), 0);
    assert_eq!(chain.session.continuity_head(), Some(1));
    assert_eq!(files_before, record_files(&chain.run_dir));

    // 5. StageFailed(Capacity) during post-preview capture cancels staged set and preserves pool.
    {
        let cap_dir = root.join("cap2");
        copy_tree_preserving(&template, &cap_dir);
        let cap_session =
            Session::new(&format, &cap_dir, continuity_profile()).expect("cap2 session");
        let mut cap_p0 = cap_session.start(disk_request()).expect("cap2 start");
        let cap_run_token = cap_p0.run_token().expect("cap2 run").clone();
        let mut cap_pool = SnapshotRetention::new(NonZeroUsize::new(2).unwrap());
        match cap_p0
            .try_run_until(SnapshotBoundary::EndPreamble)
            .expect("cap2 EndPreamble")
        {
            RunUntil::Paused(st) => assert_eq!(st.pages, 0),
            RunUntil::Finished(st) => panic!("finished early: {st:?}"),
        }
        let _ = retain_paused(&mut cap_pool, &cap_session, &mut cap_p0);
        match cap_p0.try_continue_until(target_1).expect("cap2 p1") {
            RunUntil::Paused(st) => assert_eq!(st.pages, 1),
            RunUntil::Finished(st) => panic!("finished early: {st:?}"),
        }
        let _ = retain_paused(&mut cap_pool, &cap_session, &mut cap_p0);
        let st = cap_p0.try_continue().expect("cap2 finish");
        assert!(!st.exit_failure && st.pages == 3);
        assert_eq!(cap_p0.commit().expect("cap2 commit").continuity_head, Some(1));

        std::fs::write(cap_dir.join("main.tex"), &early_edit).expect("cap2 write");
        let cap_files_before = record_files(&cap_dir);
        cap_session
            .request_source_revision(&disk_request())
            .expect("cap2 req");
        let cap_preview = preview_page_from_retention_with_refresh(
            &mut cap_pool,
            &cap_session,
            &cap_run_token,
            EditedInput::Disk,
            target_1,
            RetainedRefreshPlan::new(true, vec![target_1, target_2]).unwrap(),
            &mut backend,
            req,
        )
        .expect("cap2 preview");
        assert!(cap_preview.preamble_captured);
        match cap_preview.finish_and_promote(&cap_session) {
            RetainedRefreshDisposition::StageFailed {
                stage:
                    RetainedRefreshStagePoint::LaterCapture {
                        requested_page: 2,
                        actual_pages: 2,
                    },
                error: StageError::Capacity,
                staged_cancelled: true,
                preamble_captured: true,
                captured_pages,
                ..
            } => {
                assert_eq!(captured_pages, vec![1]);
            }
            other => panic!("expected StageFailed(Capacity) at page 2, got {other:?}"),
        }
        assert!(!cap_pool.has_staged());
        assert_eq!(cap_pool.generation(), 0);
        assert_eq!(cap_pool.len(), 2);
        assert_eq!(cap_session.continuity_head(), Some(1));
        assert_eq!(cap_files_before, record_files(&cap_dir));
    }

    // 6. CommitFailed(ContinuityNotReady) when a newer request arrives between preview and finish.
    chain
        .session
        .request_source_revision(&disk_request())
        .expect("req commit-fail");
    let commit_fail_preview = preview_page_from_retention_with_refresh(
        &mut chain.pool,
        &chain.session,
        &chain.run_token,
        EditedInput::Disk,
        target_2,
        RetainedRefreshPlan::new(true, Vec::new()).unwrap(),
        &mut backend,
        req,
    )
    .expect("preview for commit-fail");
    assert!(commit_fail_preview.preamble_captured);
    // Advance request epoch while paused -> commit must fail closed without durable writes.
    chain
        .session
        .request_source_revision(&disk_request())
        .expect("superseding request");
    match commit_fail_preview.finish_and_promote(&chain.session) {
        RetainedRefreshDisposition::CommitFailed {
            error: CommitError::ContinuityNotReady { .. },
            staged_cancelled: true,
            preamble_captured: true,
            ..
        } => {}
        other => panic!("expected CommitFailed(ContinuityNotReady), got {other:?}"),
    }
    assert!(!chain.pool.has_staged());
    assert_eq!(chain.pool.generation(), 0);
    assert_eq!(chain.pool.len(), 3);
    assert_eq!(chain.session.continuity_head(), Some(1));
    assert_eq!(files_before, record_files(&chain.run_dir));

    // 7. CommittedNotPromoted(PromoteError::Empty):
    //    late edit selects p1 (not EndPreamble -> preamble_captured == false) and requested page 99
    //    is past document end -> commit succeeds (head advances, matches clean oracle), promote
    //    refuses with Empty, staged set is retired, old pool stays at generation 0.
    let late_edit = ARTICLE_SOURCE.replace(ORIGINAL_MARKER, EDITED_MARKERS[0]);
    std::fs::write(chain.run_dir.join("main.tex"), &late_edit).expect("write late edit");
    let oracle_late = run_clean_oracle(&format, &chain.run_dir, &root, "late-empty-promote");
    chain
        .session
        .request_source_revision(&disk_request())
        .expect("req empty promote");
    let empty_promote_preview = preview_page_from_retention_with_refresh(
        &mut chain.pool,
        &chain.session,
        &chain.run_token,
        EditedInput::Disk,
        target_2,
        RetainedRefreshPlan::new(true, vec![target_99]).unwrap(),
        &mut backend,
        req,
    )
    .expect("preview for empty promote");
    assert_eq!(empty_promote_preview.selected_id, chain.id_p1);
    assert_eq!(empty_promote_preview.selected_captured_pages, 1);
    assert!(
        !empty_promote_preview.preamble_captured,
        "selected page-1 owner cannot capture preamble"
    );
    match empty_promote_preview.finish_and_promote(&chain.session) {
        RetainedRefreshDisposition::CommittedNotPromoted {
            committed,
            terminal_bytes,
            promote_error: PromoteError::Empty,
            staged_cancelled: true,
            preamble_captured: false,
            captured_pages,
            skipped_capture_pages,
            ..
        } => {
            assert!(captured_pages.is_empty());
            assert_eq!(skipped_capture_pages, vec![99]);
            assert_eq!(committed.continuity_head, Some(2));
            assert_committed_matches_oracle(
                &committed,
                terminal_bytes.as_deref().expect("late terminal"),
                &oracle_late,
                "committed not promoted",
            );
        }
        other => panic!("expected CommittedNotPromoted(Empty), got {other:?}"),
    }
    assert!(!chain.pool.has_staged());
    assert_eq!(chain.pool.generation(), 0);
    assert_eq!(chain.pool.len(), 3);
    assert_eq!(chain.session.continuity_head(), Some(2));
    assert_eq!(chain.session.continuity_generation(), Some(0));

    // 8. Preview page 2 with plan [1, 2] + preserve_preamble:
    //    does NOT pause at page 1 in preview wall; finish skips page 1, captures page 2 right at
    //    the preview pause, commits, and promotes g1 with [preamble(0), p2].
    std::fs::write(chain.run_dir.join("main.tex"), &early_edit).expect("write early again");
    chain
        .session
        .request_source_revision(&disk_request())
        .expect("req skip-and-capture");
    let skip_preview = preview_page_from_retention_with_refresh(
        &mut chain.pool,
        &chain.session,
        &chain.run_token,
        EditedInput::Disk,
        target_2,
        RetainedRefreshPlan::new(true, vec![target_1, target_2]).unwrap(),
        &mut backend,
        req,
    )
    .expect("preview page 2 with plan [1, 2]");
    assert_eq!(skip_preview.selected_id, chain.id_p0);
    assert!(skip_preview.preamble_captured);
    assert_eq!(skip_preview.pending.pool().staged_len(), 1);
    match skip_preview.finish_and_promote(&chain.session) {
        RetainedRefreshDisposition::Promoted {
            committed,
            terminal_bytes,
            promoted_generation: 1,
            preamble_captured: true,
            captured_pages,
            skipped_capture_pages,
            ..
        } => {
            assert_eq!(captured_pages, vec![2]);
            assert_eq!(skipped_capture_pages, vec![1]);
            assert_eq!(committed.continuity_head, Some(3));
            assert_committed_matches_oracle(
                &committed,
                terminal_bytes.as_deref().expect("early terminal"),
                &oracle_early,
                "skip p1 capture p2",
            );
        }
        other => panic!("expected Promoted with skipped [1] and captured [2], got {other:?}"),
    }
    assert_eq!(chain.pool.generation(), 1);
    assert_eq!(chain.pool.len(), 2);
    assert!(!chain.pool.has_staged());

    let _ = std::fs::remove_dir_all(&root);
}

#[cfg(target_os = "linux")]
#[test]
fn retained_preview_refresh_multi_shipout_overshoot_skips_and_preserves_pool() {
    let Some(format) = require_format() else {
        return;
    };
    assert!(Path::new(PDFTOPPM).is_file(), "pdftoppm missing at {PDFTOPPM}");

    let overshoot_source = "\\documentclass{article}\n\
\\pdfcompresslevel=0\n\
\\pdfobjcompresslevel=0\n\
\\begin{document}\n\
Page one intro.\n\
Page one text.\n\
\\newpage\n\
\\begingroup\n\
\\output={}\n\
\\setbox0=\\vbox{\\hbox{Page two line.}\\penalty-10000\\hbox{Page three line.}\\penalty-10000\\hbox{Page four line.}}\n\
\\unvbox0\n\
\\par\n\
\\endgroup\n\
TAIL-ONE\n\
\\newpage\n\
Page five text.\n\
TAIL-TWO\n\
\\end{document}\n";

    let root = scratch("retained-preview-refresh-overshoot");
    let template = root.join("warm-template");
    std::fs::create_dir_all(&template).expect("template dir");
    std::fs::write(template.join("main.tex"), overshoot_source).expect("write overshoot tex");

    // Two warm passes so main.aux stabilizes and EndPreamble is reachable.
    let warm_profile = SessionProfile {
        clock: ClockProfile::Fixed {
            secs: 946_684_800,
            micros: 0,
        },
        ..SessionProfile::default()
    };
    let warm_session = Session::new(&format, &template, warm_profile).expect("warm session");
    let mut prev_aux: Option<Vec<u8>> = None;
    let mut total_pages = 0i32;
    for pass in 1..=2 {
        let mut attempt = warm_session.start(disk_request()).expect("warm attempt");
        let st = attempt.try_run().expect("warm run");
        assert!(!st.exit_failure, "warm pass {pass} failed");
        total_pages = st.pages;
        attempt.commit().expect("warm commit");
        let aux = std::fs::read(template.join("main.aux")).expect("warm aux");
        if let Some(prev) = &prev_aux {
            assert_eq!(prev, &aux, "warm aux did not stabilize");
        }
        prev_aux = Some(aux);
    }
    let _ = std::fs::remove_file(template.join("main.pdf"));
    let _ = std::fs::remove_file(template.join("main.log"));

    let run_dir = root.join("live");
    copy_tree_preserving(&template, &run_dir);
    let session = Session::new(&format, &run_dir, continuity_profile()).expect("continuity session");
    let mut p0 = session.start(disk_request()).expect("p0 start");
    let run_token = p0.run_token().expect("run token").clone();
    let mut pool = SnapshotRetention::new(NonZeroUsize::new(4).unwrap());

    match p0
        .try_run_until(SnapshotBoundary::EndPreamble)
        .expect("p0 EndPreamble")
    {
        RunUntil::Paused(st) => assert_eq!(st.pages, 0),
        RunUntil::Finished(st) => panic!("finished before EndPreamble: {st:?}"),
    }
    let id_p0 = retain_paused(&mut pool, &session, &mut p0);

    let target_1 = ShippedPageTarget::new(1).unwrap();
    let target_2 = ShippedPageTarget::new(2).unwrap();
    match p0.try_continue_until(target_1).expect("p0 page 1") {
        RunUntil::Paused(st) => assert_eq!(st.pages, 1),
        RunUntil::Finished(st) => panic!("finished before page 1: {st:?}"),
    }
    let _id_p1 = retain_paused(&mut pool, &session, &mut p0);

    // Probe the actual multi-page shipout overshoot count (>= 3) on target 2 without retaining it.
    let actual_overshoot_pages = match p0.try_continue_until(target_2).expect("p0 probe target 2") {
        RunUntil::Paused(st) => {
            assert!(
                st.pages >= 3,
                "expected multi-page default_output overshoot (>= 3), got {}",
                st.pages
            );
            st.pages
        }
        RunUntil::Finished(st) => panic!("overshoot fixture finished early: {st:?}"),
    };
    let later_clean_page = actual_overshoot_pages + 1;
    let final_page = later_clean_page + 1;
    assert_eq!(total_pages, final_page);

    let p0_done = p0.try_continue().expect("p0 finish");
    assert!(!p0_done.exit_failure && p0_done.pages == total_pages);
    let p0_commit = p0.commit().expect("p0 commit");
    assert_eq!(p0_commit.continuity_head, Some(1));
    assert_eq!(pool.len(), 2);
    assert_eq!(pool.generation(), 0);

    let target_overshot = ShippedPageTarget::new(actual_overshoot_pages).unwrap();
    let target_later = ShippedPageTarget::new(later_clean_page).unwrap();
    let target_final = ShippedPageTarget::new(final_page).unwrap();
    let req = PreviewRasterRequest::viewport(
        150,
        PixelViewport {
            x: 180,
            y: 180,
            width: 900,
            height: 600,
        },
    );
    let mut backend = PreviewRasterBackend::SingleShot(PopplerPreviewRasterizer::new());

    // 1. Plan requests [2, actual_overshoot_pages] with preserve_preamble=false:
    //    - target 2 overshoots to actual_overshoot_pages -> skipped, never staged;
    //    - target actual_overshoot_pages matches current_pages but paused_at is stale
    //      AfterShippedPages(2) -> conservatively skipped, never boundary-mislabeled;
    //    - same edited owner commits cleanly (head -> 2, matches oracle), promote refuses
    //      with PromoteError::Empty, staged set is cancelled, and old pool stays untouched at g0.
    let edit1 = overshoot_source.replace("Page one text.", "Page one ED01.");
    std::fs::write(run_dir.join("main.tex"), &edit1).expect("write edit1");
    let oracle1 = run_clean_oracle(&format, &run_dir, &root, "overshoot-edit1");
    let oracle1_p1 = rasterize_oracle_page(
        &oracle1.pdf_bytes,
        1,
        req,
        &root.join("oracle-overshoot-edit1-p1.pdf"),
    );
    session
        .request_source_revision(&disk_request())
        .expect("req edit1");
    let preview1 = preview_page_from_retention_with_refresh(
        &mut pool,
        &session,
        &run_token,
        EditedInput::Disk,
        target_1,
        RetainedRefreshPlan::new(false, vec![target_2, target_overshot]).unwrap(),
        &mut backend,
        req,
    )
    .expect("preview edit1 page 1");
    assert_eq!(preview1.selected_id, id_p0);
    assert!(!preview1.preamble_captured);
    assert_eq!(preview1.raster.rgba, oracle1_p1.rgba);
    match preview1.finish_and_promote(&session) {
        RetainedRefreshDisposition::CommittedNotPromoted {
            committed,
            terminal_bytes,
            promote_error: PromoteError::Empty,
            staged_cancelled: true,
            preamble_captured: false,
            captured_pages,
            skipped_capture_pages,
            ..
        } => {
            assert!(
                captured_pages.is_empty(),
                "overshot and stale-boundary pages must not be staged: {captured_pages:?}"
            );
            assert_eq!(skipped_capture_pages, vec![2, actual_overshoot_pages]);
            assert_eq!(committed.continuity_head, Some(2));
            assert_committed_matches_oracle(
                &committed,
                terminal_bytes.as_deref().expect("edit1 terminal"),
                &oracle1,
                "overshoot empty promote commit",
            );
        }
        other => panic!("expected CommittedNotPromoted(Empty), got {other:?}"),
    }
    assert!(!pool.has_staged());
    assert_eq!(pool.generation(), 0);
    assert_eq!(pool.len(), 2);
    assert_eq!(session.continuity_head(), Some(2));
    assert_eq!(session.continuity_generation(), Some(0));

    // 2. Plan requests [2, actual_overshoot_pages, later_clean_page] with preserve_preamble=true:
    //    - 2 and actual_overshoot_pages are skipped;
    //    - later_clean_page pauses cleanly with exact AfterShippedPages(later_clean_page) and is
    //      staged alongside derived preamble;
    //    - pool promotes cleanly to g1 with ONLY [preamble(0), later_clean_page], and a follow-up
    //      late edit selects later_clean_page with exact boundary metadata and oracle parity.
    let edit2 = overshoot_source.replace("Page one text.", "Page one ED02.");
    std::fs::write(run_dir.join("main.tex"), &edit2).expect("write edit2");
    let oracle2 = run_clean_oracle(&format, &run_dir, &root, "overshoot-edit2");
    let oracle2_p1 = rasterize_oracle_page(
        &oracle2.pdf_bytes,
        1,
        req,
        &root.join("oracle-overshoot-edit2-p1.pdf"),
    );
    session
        .request_source_revision(&disk_request())
        .expect("req edit2");
    let preview2 = preview_page_from_retention_with_refresh(
        &mut pool,
        &session,
        &run_token,
        EditedInput::Disk,
        target_1,
        RetainedRefreshPlan::new(true, vec![target_2, target_overshot, target_later]).unwrap(),
        &mut backend,
        req,
    )
    .expect("preview edit2 page 1");
    assert_eq!(preview2.selected_id, id_p0);
    assert!(preview2.preamble_captured);
    assert_eq!(preview2.raster.rgba, oracle2_p1.rgba);
    match preview2.finish_and_promote(&session) {
        RetainedRefreshDisposition::Promoted {
            committed,
            terminal_bytes,
            promoted_generation: 1,
            preamble_captured: true,
            captured_pages,
            skipped_capture_pages,
            ..
        } => {
            assert_eq!(captured_pages, vec![later_clean_page]);
            assert_eq!(skipped_capture_pages, vec![2, actual_overshoot_pages]);
            assert_eq!(committed.continuity_head, Some(3));
            assert_committed_matches_oracle(
                &committed,
                terminal_bytes.as_deref().expect("edit2 terminal"),
                &oracle2,
                "overshoot promoted commit",
            );
        }
        other => panic!("expected Promoted with [later_clean_page], got {other:?}"),
    }
    assert!(!pool.has_staged());
    assert_eq!(pool.generation(), 1);
    assert_eq!(pool.len(), 2);

    // Verify follow-up late edit selects the promoted later_clean_page with exact boundary metadata.
    let edit3 = edit2.replace("TAIL-TWO", "TAIL-ED2");
    std::fs::write(run_dir.join("main.tex"), &edit3).expect("write edit3");
    let oracle3 = run_clean_oracle(&format, &run_dir, &root, "overshoot-edit3");
    let oracle3_final = rasterize_oracle_page(
        &oracle3.pdf_bytes,
        final_page as usize,
        req,
        &root.join("oracle-overshoot-edit3-final.pdf"),
    );
    session
        .request_source_revision(&disk_request())
        .expect("req edit3");
    match pool.select_before_page(&session, &run_token, EditedInput::Disk, target_final) {
        SelectionOutcome::Selected(sel) => {
            assert_eq!(sel.snapshot.shipped_pages(), later_clean_page);
            assert_eq!(
                sel.snapshot.boundary(),
                SnapshotBoundary::AfterShippedPages(target_later)
            );
        }
        SelectionOutcome::NotSelected(failure) => {
            panic!("expected promoted later_clean_page selection, got {failure:?}");
        }
    }
    let mut late_preview = preview_page_from_retention(
        &pool,
        &session,
        &run_token,
        EditedInput::Disk,
        target_final,
        &mut backend,
        req,
    )
    .expect("preview final page from promoted later_clean_page");
    assert_eq!(late_preview.selected_captured_pages, later_clean_page);
    assert_eq!(late_preview.preview.page_number, final_page as usize);
    assert_eq!(late_preview.raster.rgba, oracle3_final.rgba);
    let late_st = late_preview.owner.try_continue().expect("finish edit3");
    assert!(!late_st.exit_failure && late_st.pages == total_pages);
    let late_term = terminal(&late_preview.owner);
    let late_commit = late_preview.owner.commit().expect("commit edit3");
    assert_eq!(late_commit.continuity_head, Some(4));
    assert_committed_matches_oracle(&late_commit, &late_term, &oracle3, "overshoot edit3 commit");

    let _ = std::fs::remove_dir_all(&root);
}

#[cfg(target_os = "linux")]
#[test]
#[ignore]
fn paired_release_retained_preview_refresh_perf() {
    let Some(format) = require_format() else {
        return;
    };
    assert!(Path::new(PDFTOPPM).is_file(), "pdftoppm missing at {PDFTOPPM}");

    let fixture_02010 = Path::new(FIXTURE_02010_DIR);
    let use_02010 = fixture_02010.join("main.tex").is_file()
        && fixture_02010.join("main.aux").is_file();
    let root = scratch("retained-preview-refresh-paired-perf");

    let (
        fixture_label,
        template_dir,
        original_source,
        expected_total_pages,
        capture_pages,
        early_target,
        late_target,
        expected_late_refreshed_pages,
        vp,
    ) = if use_02010 {
        let tpl = root.join("template-02010");
        std::fs::create_dir_all(&tpl).expect("tpl dir");
        for name in ["main.tex", "main.aux"] {
            std::fs::copy(fixture_02010.join(name), tpl.join(name)).expect("copy 02010");
        }
        let src = std::fs::read_to_string(tpl.join("main.tex")).expect("read 02010");
        (
            "02010",
            tpl,
            src,
            27i32,
            vec![10i32, 20, 25],
            ShippedPageTarget::new(2).unwrap(),
            ShippedPageTarget::new(26).unwrap(),
            25i32,
            PixelViewport {
                x: 150,
                y: 700,
                width: 900,
                height: 600,
            },
        )
    } else {
        let tpl = build_article_template(&format, &root);
        (
            "article",
            tpl,
            ARTICLE_SOURCE.to_string(),
            3i32,
            vec![1i32, 2],
            ShippedPageTarget::new(1).unwrap(),
            ShippedPageTarget::new(3).unwrap(),
            2i32,
            PixelViewport {
                x: 180,
                y: 260,
                width: 900,
                height: 600,
            },
        )
    };

    struct RefreshPerfArm {
        run_dir: PathBuf,
        session: Session,
        run_token: RunToken,
        pool: SnapshotRetention,
    }

    let build_arm = |name: &str| -> RefreshPerfArm {
        let run_dir = root.join(name);
        copy_tree_preserving(&template_dir, &run_dir);
        let session = Session::new(&format, &run_dir, continuity_profile()).expect("session");
        let mut p0 = session.start(disk_request()).expect("p0 start");
        let run_token = p0.run_token().expect("run token").clone();
        let mut pool = SnapshotRetention::new(NonZeroUsize::new(1 + capture_pages.len()).unwrap());
        match p0
            .try_run_until(SnapshotBoundary::EndPreamble)
            .expect("EndPreamble")
        {
            RunUntil::Paused(st) => assert_eq!(st.pages, 0),
            RunUntil::Finished(st) => panic!("finished before EndPreamble: {st:?}"),
        }
        let _ = retain_paused(&mut pool, &session, &mut p0);
        for &page in &capture_pages {
            match p0
                .try_continue_until(ShippedPageTarget::new(page).unwrap())
                .expect("capture page")
            {
                RunUntil::Paused(st) => assert_eq!(st.pages, page),
                RunUntil::Finished(st) => panic!("finished before page {page}: {st:?}"),
            }
            let _ = retain_paused(&mut pool, &session, &mut p0);
        }
        let st = p0.try_continue().expect("finish p0");
        assert!(!st.exit_failure && st.pages == expected_total_pages);
        assert_eq!(p0.commit().expect("commit p0").continuity_head, Some(1));
        RefreshPerfArm {
            run_dir,
            session,
            run_token,
            pool,
        }
    };

    let mut arm_u = build_arm("arm-unrefreshed");
    let mut arm_r = build_arm("arm-refreshed");

    let capture_targets: Vec<ShippedPageTarget> = capture_pages
        .iter()
        .map(|&page| ShippedPageTarget::new(page).unwrap())
        .collect();
    let req = PreviewRasterRequest::viewport(150, vp);
    let (mut backend, backend_label) = match resolve_worker_binary() {
        Some(worker) => (
            PreviewRasterBackend::WarmWorker(
                WarmPopplerPreviewRasterizer::start(&worker, PreviewRasterLimits::default())
                    .expect("start warm worker"),
            ),
            "warm_worker",
        ),
        None => (
            PreviewRasterBackend::SingleShot(PopplerPreviewRasterizer::new()),
            "single_shot",
        ),
    };

    let ms = |ns: u128| ns as f64 / 1_000_000.0;
    let msi = |ns: i128| ns as f64 / 1_000_000.0;
    let median_i128 = |values: &[i128]| -> i128 {
        let mut s = values.to_vec();
        s.sort_unstable();
        s[s.len() / 2]
    };

    println!(
        "SCOPE=PAIRED_RETAINED_PREVIEW_REFRESH_{} BACKEND={backend_label} EARLY_PAGE={} LATE_PAGE={}\n\
         pair\trole\torder\tu_early_vp_ms\tr_early_vp_ms\tr_pre_cap_ms\tr_later_caps_ms\tr_commit_ms\tr_promote_ms\tu_late_vp_ms\tr_late_vp_ms\tlate_save_ms\tu_late_sel\tr_late_sel\tr_gen",
        fixture_label.to_uppercase(),
        early_target.get(),
        late_target.get(),
    );

    let mut u_early_vp = Vec::new();
    let mut r_early_vp = Vec::new();
    let mut r_pre_cap = Vec::new();
    let mut r_later_caps = Vec::new();
    let mut r_commit = Vec::new();
    let mut r_promote = Vec::new();
    let mut u_late_vp = Vec::new();
    let mut r_late_vp = Vec::new();
    let mut s_late_vp = Vec::new();

    // 2 warmup + 5 measured pairs; each pair does early prefix edit -> late edit.
    for pair in 1..=7usize {
        let measured = pair >= 3;
        let role = if measured { "measured" } else { "warmup" };
        let u_first = pair % 2 == 1;
        let order = if u_first { "U_then_R" } else { "R_then_U" };

        let early_source = if use_02010 {
            let mut s = edit_source_line(
                &original_source,
                178,
                "classical",
                &format!("classic{pair:02}"),
            );
            if pair > 1 {
                s = edit_source_line(&s, 1520, "variety", &format!("varie{:02}", pair - 1));
            }
            s
        } else {
            let mut s = original_source.replace(
                "Page one text A B a.",
                &format!("Page one t{pair:02}t A B a."),
            );
            if pair > 1 {
                s = s.replace(
                    "Page three text. No preview.",
                    &format!("Page three t{:02}t. No preview.", pair - 1),
                );
            }
            s
        };
        let late_source = if use_02010 {
            edit_source_line(&early_source, 1520, &if pair > 1 { format!("varie{:02}", pair - 1) } else { "variety".to_string() }, &format!("varie{pair:02}"))
        } else {
            early_source.replace(
                &if pair > 1 {
                    format!("Page three t{:02}t. No preview.", pair - 1)
                } else {
                    "Page three text. No preview.".to_string()
                },
                &format!("Page three t{pair:02}t. No preview."),
            )
        };

        let expected_early_head = (2 * pair) as u64;
        let expected_late_head = (2 * pair + 1) as u64;

        let run_u = |arm: &mut RefreshPerfArm, backend: &mut PreviewRasterBackend| {
            // Early edit without refresh.
            let t_early = Instant::now();
            std::fs::write(arm.run_dir.join("main.tex"), &early_source).expect("write u early");
            arm.session
                .request_source_revision(&disk_request())
                .expect("req u early");
            let mut early_res = preview_page_from_retention(
                &arm.pool,
                &arm.session,
                &arm.run_token,
                EditedInput::Disk,
                early_target,
                backend,
                req,
            )
            .expect("u early preview");
            let early_vp_ns = t_early.elapsed().as_nanos();
            assert_eq!(early_res.selected_captured_pages, 0);
            let st = early_res.owner.try_continue().expect("u early finish");
            assert!(!st.exit_failure && st.pages == expected_total_pages);
            let early_commit = early_res.owner.commit().expect("u early commit");
            assert_eq!(early_commit.continuity_head, Some(expected_early_head));

            // Late edit: unrefreshed g0 pool must fall back to EndPreamble (page 0).
            let t_late = Instant::now();
            std::fs::write(arm.run_dir.join("main.tex"), &late_source).expect("write u late");
            arm.session
                .request_source_revision(&disk_request())
                .expect("req u late");
            let mut late_res = preview_page_from_retention(
                &arm.pool,
                &arm.session,
                &arm.run_token,
                EditedInput::Disk,
                late_target,
                backend,
                req,
            )
            .expect("u late preview");
            let late_vp_ns = t_late.elapsed().as_nanos();
            assert_eq!(late_res.selected_captured_pages, 0);
            let st = late_res.owner.try_continue().expect("u late finish");
            assert!(!st.exit_failure && st.pages == expected_total_pages);
            let late_term = terminal(&late_res.owner);
            let late_commit = late_res.owner.commit().expect("u late commit");
            assert_eq!(late_commit.continuity_head, Some(expected_late_head));
            assert_eq!(arm.pool.generation(), 0);
            (
                early_vp_ns,
                late_vp_ns,
                late_res.selected_captured_pages,
                early_res.raster.rgba,
                late_res.preview.bytes,
                late_res.raster.rgba,
                late_commit,
                late_term,
            )
        };

        let run_r = |arm: &mut RefreshPerfArm, backend: &mut PreviewRasterBackend| {
            // Early edit WITH explicit refresh plan.
            let t_early = Instant::now();
            std::fs::write(arm.run_dir.join("main.tex"), &early_source).expect("write r early");
            arm.session
                .request_source_revision(&disk_request())
                .expect("req r early");
            let plan = RetainedRefreshPlan::new(true, capture_targets.clone()).expect("plan");
            let RetainedPreviewRefresh {
                selected_captured_pages: early_sel_pages,
                preamble_captured,
                raster: early_raster,
                timings: early_timings,
                pending: early_pending,
                ..
            } = preview_page_from_retention_with_refresh(
                &mut arm.pool,
                &arm.session,
                &arm.run_token,
                EditedInput::Disk,
                early_target,
                plan,
                backend,
                req,
            )
            .expect("r early preview with refresh");
            let early_vp_ns = t_early.elapsed().as_nanos();
            assert_eq!(early_sel_pages, 0);
            assert!(preamble_captured);
            let pre_cap_ns = early_timings.preamble_capture.as_nanos();
            let early_rgba = early_raster.rgba;
            let (later_caps_ns, commit_ns, promote_ns, promoted_gen) =
                match early_pending.finish_and_promote(&arm.session) {
                    RetainedRefreshDisposition::Promoted {
                        committed,
                        promoted_generation,
                        captured_pages,
                        timings,
                        ..
                    } => {
                        assert_eq!(committed.continuity_head, Some(expected_early_head));
                        assert_eq!(promoted_generation, pair as u64);
                        assert_eq!(captured_pages, capture_pages);
                        (
                            timings.later_captures.as_nanos(),
                            timings.commit.as_nanos(),
                            timings.promote.as_nanos(),
                            promoted_generation,
                        )
                    }
                    other => panic!("pair {pair}: expected Promoted, got {other:?}"),
                };

            // Late edit: refreshed pool selects latest checkpoint strictly before late_target.
            let t_late = Instant::now();
            std::fs::write(arm.run_dir.join("main.tex"), &late_source).expect("write r late");
            arm.session
                .request_source_revision(&disk_request())
                .expect("req r late");
            let mut late_res = preview_page_from_retention(
                &arm.pool,
                &arm.session,
                &arm.run_token,
                EditedInput::Disk,
                late_target,
                backend,
                req,
            )
            .expect("r late preview");
            let late_vp_ns = t_late.elapsed().as_nanos();
            assert_eq!(
                late_res.selected_captured_pages,
                expected_late_refreshed_pages
            );
            let st = late_res.owner.try_continue().expect("r late finish");
            assert!(!st.exit_failure && st.pages == expected_total_pages);
            let late_term = terminal(&late_res.owner);
            let late_commit = late_res.owner.commit().expect("r late commit");
            assert_eq!(late_commit.continuity_head, Some(expected_late_head));
            (
                early_vp_ns,
                pre_cap_ns,
                later_caps_ns,
                commit_ns,
                promote_ns,
                late_vp_ns,
                late_res.selected_captured_pages,
                promoted_gen,
                early_rgba,
                late_res.preview.bytes,
                late_res.raster.rgba,
                late_commit,
                late_term,
            )
        };

        let (ru, rr) = if u_first {
            let ru = run_u(&mut arm_u, &mut backend);
            let rr = run_r(&mut arm_r, &mut backend);
            (ru, rr)
        } else {
            let rr = run_r(&mut arm_r, &mut backend);
            let ru = run_u(&mut arm_u, &mut backend);
            (ru, rr)
        };

        assert_eq!(ru.3, rr.8, "pair {pair}: early preview RGBA diverged");
        assert_eq!(ru.4, rr.9, "pair {pair}: late preview PDF diverged");
        assert_eq!(ru.5, rr.10, "pair {pair}: late preview RGBA diverged");

        if pair == 3 || pair == 7 {
            let oracle = run_clean_oracle(&format, &arm_r.run_dir, &root, &format!("pair-{pair}"));
            let oracle_rgba = rasterize_oracle_page(
                &oracle.pdf_bytes,
                late_target.get() as usize,
                req,
                &root.join(format!("oracle-pair-{pair}.pdf")),
            );
            assert_eq!(rr.10, oracle_rgba.rgba, "pair {pair}: oracle RGBA mismatch");
            assert_committed_matches_oracle(&ru.6, &ru.7, &oracle, &format!("pair {pair} U"));
            assert_committed_matches_oracle(&rr.11, &rr.12, &oracle, &format!("pair {pair} R"));
        }

        let late_save = ru.1 as i128 - rr.5 as i128;
        println!(
            "{pair}\t{role}\t{order}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{:+.3}\t{}\t{}\t{}",
            ms(ru.0),
            ms(rr.0),
            ms(rr.1),
            ms(rr.2),
            ms(rr.3),
            ms(rr.4),
            ms(ru.1),
            ms(rr.5),
            msi(late_save),
            ru.2,
            rr.6,
            rr.7,
        );
        if measured {
            u_early_vp.push(ru.0);
            r_early_vp.push(rr.0);
            r_pre_cap.push(rr.1);
            r_later_caps.push(rr.2);
            r_commit.push(rr.3);
            r_promote.push(rr.4);
            u_late_vp.push(ru.1);
            r_late_vp.push(rr.5);
            s_late_vp.push(late_save);
        }
    }

    println!(
        "REFRESH_SUMMARY (n=5, fixture={fixture_label}): \
         early_vp U={:.3}ms R={:.3}ms (preamble_cap={:.3}ms) | \
         refresh_tail later_caps={:.3}ms commit={:.3}ms promote={:.3}ms | \
         late_vp U(p0)={:.3}ms R(p{})={:.3}ms paired_save={:+.3}ms ({:.2}x)",
        ms(median_u128(&u_early_vp)),
        ms(median_u128(&r_early_vp)),
        ms(median_u128(&r_pre_cap)),
        ms(median_u128(&r_later_caps)),
        ms(median_u128(&r_commit)),
        ms(median_u128(&r_promote)),
        ms(median_u128(&u_late_vp)),
        expected_late_refreshed_pages,
        ms(median_u128(&r_late_vp)),
        msi(median_i128(&s_late_vp)),
        median_u128(&u_late_vp) as f64 / median_u128(&r_late_vp).max(1) as f64,
    );

    if let PreviewRasterBackend::WarmWorker(mut warm) = backend {
        warm.shutdown().expect("shutdown warm worker");
    }
    let _ = std::fs::remove_dir_all(&root);
}

#[cfg(target_os = "linux")]
#[inline(never)]
fn verify_exact_target_metadata_predicates(
    target_1: ShippedPageTarget,
    target_2: ShippedPageTarget,
    target_3: ShippedPageTarget,
) {
    assert!(!SnapshotBoundary::EndPreamble.matches_exact_shipped_page(0, target_1));
    assert!(!SnapshotBoundary::EndPreamble.matches_exact_shipped_page(1, target_1));
    assert!(SnapshotBoundary::AfterFirstShipout.matches_exact_shipped_page(1, target_1));
    assert!(!SnapshotBoundary::AfterFirstShipout.matches_exact_shipped_page(2, target_1));
    assert!(!SnapshotBoundary::AfterFirstShipout.matches_exact_shipped_page(2, target_2));
    assert!(SnapshotBoundary::AfterShippedPages(target_2).matches_exact_shipped_page(2, target_2));
    assert!(!SnapshotBoundary::AfterShippedPages(target_1).matches_exact_shipped_page(2, target_2));
    assert!(!SnapshotBoundary::AfterShippedPages(target_2).matches_exact_shipped_page(3, target_2));
    assert!(!SnapshotBoundary::AfterShippedPages(target_2).matches_exact_shipped_page(3, target_3));
}

#[cfg(target_os = "linux")]
#[inline(never)]
fn verify_exact_target_unadvanced_refusal(
    chain: &ArticlePoolChain,
    target_2: ShippedPageTarget,
    backend: &mut PreviewRasterBackend,
    req: PreviewRasterRequest,
) {
    match preview_page_from_retention_allowing_exact_target(
        &chain.pool,
        &chain.session,
        &chain.run_token,
        EditedInput::Disk,
        target_2,
        backend,
        req,
    ) {
        Err(RetainedPreviewError::Selection(failure)) => {
            assert!(
                matches!(failure.kind, SelectionFailureKind::RequestNotAdvanced { .. }),
                "expected RequestNotAdvanced, got {:?}",
                failure.kind
            );
        }
        Ok(_) => panic!("unadvanced request_epoch must refuse on exact-target route"),
        Err(other) => panic!("unexpected unadvanced error: {other}"),
    }
}

#[cfg(target_os = "linux")]
#[inline(never)]
fn run_earlier_only_preview_bytes(
    chain: &ArticlePoolChain,
    target_2: ShippedPageTarget,
    backend: &mut PreviewRasterBackend,
    req: PreviewRasterRequest,
    oracle_p3_p2_rgba: &[u8],
) -> Vec<u8> {
    let earlier_res = preview_page_from_retention(
        &chain.pool,
        &chain.session,
        &chain.run_token,
        EditedInput::Disk,
        target_2,
        backend,
        req,
    )
    .expect("default earlier-only preview");
    assert_eq!(earlier_res.selected_id, chain.id_p1);
    assert_eq!(earlier_res.selected_captured_pages, 1);
    assert!(!earlier_res.used_exact_target_capture());
    assert_eq!(earlier_res.raster.rgba, oracle_p3_p2_rgba);
    let earlier_pdf_bytes = earlier_res.preview.bytes.clone();
    let _ = earlier_res.owner.discard();
    earlier_pdf_bytes
}

#[cfg(target_os = "linux")]
#[inline(never)]
fn verify_exact_target_p3_suffix_reuse(
    format: &Path,
    chain: &ArticlePoolChain,
    root: &Path,
    target_2: ShippedPageTarget,
    backend: &mut PreviewRasterBackend,
    req: PreviewRasterRequest,
) -> Vec<u8> {
    let edited_p3 = ARTICLE_SOURCE.replace(
        "Page three text. No preview.",
        "Page three EXACT-TARGET suffix edit. No preview.",
    );
    std::fs::write(chain.run_dir.join("main.tex"), &edited_p3).expect("write page-3 edit");
    let oracle_p3 = run_clean_oracle(format, &chain.run_dir, root, "oracle-p3");
    let oracle_p3_p2_rgba = rasterize_oracle_page(
        &oracle_p3.pdf_bytes,
        2,
        req,
        &root.join("oracle-p3-p2.pdf"),
    );

    let files_before_preview = record_files(&chain.run_dir);
    chain
        .session
        .request_source_revision(&disk_request())
        .expect("request page-3 edit");

    let earlier_pdf_bytes = run_earlier_only_preview_bytes(
        chain,
        target_2,
        backend,
        req,
        &oracle_p3_p2_rgba.rgba,
    );

    let mut exact_res = preview_page_from_retention_allowing_exact_target(
        &chain.pool,
        &chain.session,
        &chain.run_token,
        EditedInput::Disk,
        target_2,
        backend,
        req,
    )
    .expect("opt-in exact-target preview");
    assert_eq!(exact_res.selected_id, chain.id_p2);
    assert_eq!(exact_res.selected_captured_pages, 2);
    assert!(exact_res.used_exact_target_capture());
    assert_eq!(
        exact_res.timings.continue_to_page,
        std::time::Duration::ZERO,
        "exact-target hit must not run pre-preview continuation"
    );
    assert_eq!(exact_res.preview.page_number, 2);
    assert_eq!(exact_res.preview.continuity_request_epoch, Some(2));
    assert_eq!(exact_res.preview.continuity_head, Some(1));
    assert_eq!(exact_res.preview.continuity_generation, Some(0));
    assert_eq!(exact_res.owner.phase(), AttemptPhase::Paused);
    assert_eq!(exact_res.owner.status().pages, 2);
    assert_eq!(
        files_before_preview,
        record_files(&chain.run_dir),
        "exact-target preview must not touch durable files before commit"
    );
    assert_eq!(
        exact_res.preview.bytes, earlier_pdf_bytes,
        "exact-target exported one-page PDF must match earlier-checkpoint export"
    );
    assert_eq!(
        exact_res.raster.rgba, oracle_p3_p2_rgba.rgba,
        "exact-target page-2 pixels must match clean oracle bit-for-bit"
    );

    let st_p3 = exact_res.owner.try_continue().expect("continue exact-target owner");
    assert!(!st_p3.exit_failure && st_p3.pages == 3);
    let term_p3 = terminal(&exact_res.owner);
    let committed_p3 = exact_res.owner.commit().expect("commit exact-target owner");
    assert_eq!(committed_p3.continuity_head, Some(2));
    assert_committed_matches_oracle(&committed_p3, &term_p3, &oracle_p3, "exact-target p3 edit");
    oracle_p3_p2_rgba.rgba
}

#[cfg(target_os = "linux")]
#[inline(never)]
fn verify_exact_target_p2_prefix_fallback(
    format: &Path,
    chain: &ArticlePoolChain,
    root: &Path,
    target_2: ShippedPageTarget,
    backend: &mut PreviewRasterBackend,
    req: PreviewRasterRequest,
    oracle_p3_p2_rgba: &[u8],
) {
    let edited_p2 = ARTICLE_SOURCE.replace(ORIGINAL_MARKER, EDITED_MARKERS[0]);
    std::fs::write(chain.run_dir.join("main.tex"), &edited_p2).expect("write page-2 edit");
    let oracle_p2 = run_clean_oracle(format, &chain.run_dir, root, "oracle-p2");
    let oracle_p2_rgba = rasterize_oracle_page(
        &oracle_p2.pdf_bytes,
        2,
        req,
        &root.join("oracle-p2-p2.pdf"),
    );
    assert_ne!(
        oracle_p2_rgba.rgba, oracle_p3_p2_rgba,
        "page-2 edit must visibly change page-2 pixels"
    );

    chain
        .session
        .request_source_revision(&disk_request())
        .expect("request page-2 edit");
    let mut fallback_res = preview_page_from_retention_allowing_exact_target(
        &chain.pool,
        &chain.session,
        &chain.run_token,
        EditedInput::Disk,
        target_2,
        backend,
        req,
    )
    .expect("exact-target route fallback on viewed-prefix edit");
    assert_eq!(fallback_res.selected_id, chain.id_p1);
    assert_eq!(fallback_res.selected_captured_pages, 1);
    assert!(!fallback_res.used_exact_target_capture());
    assert_eq!(fallback_res.preview.page_number, 2);
    assert_eq!(
        fallback_res.raster.rgba, oracle_p2_rgba.rgba,
        "changed viewed prefix must render updated page-2 pixels"
    );

    let st_p2 = fallback_res.owner.try_continue().expect("continue fallback owner");
    assert!(!st_p2.exit_failure && st_p2.pages == 3);
    let term_p2 = terminal(&fallback_res.owner);
    let committed_p2 = fallback_res.owner.commit().expect("commit fallback owner");
    assert_eq!(committed_p2.continuity_head, Some(3));
    assert_committed_matches_oracle(&committed_p2, &term_p2, &oracle_p2, "exact-target fallback p2");
}

#[cfg(target_os = "linux")]
#[inline(never)]
fn verify_exact_target_article_scenarios(
    format: &Path,
    template: &Path,
    root: &Path,
    target_2: ShippedPageTarget,
    backend: &mut PreviewRasterBackend,
    req: PreviewRasterRequest,
) {
    let chain = start_article_pool_chain(format, template, root, "live");

    // 1. Stale/unadvanced request epoch must refuse before instantiation/export/raster.
    verify_exact_target_unadvanced_refusal(&chain, target_2, backend, req);

    // 2. Off-page edit strictly in unread suffix of exact-target page-2 capture (edit on page 3):
    //    - default earlier-only route still selects page 1 (unchanged);
    //    - opt-in exact-target route selects page 2 with zero pre-preview continuation,
    //      produces bit-identical page-2 PDF and RGBA pixels to both earlier-only and clean oracle,
    //      preserves the pending token, and publishes the exact final document via the same owner.
    let oracle_p3_p2_rgba =
        verify_exact_target_p3_suffix_reuse(format, &chain, root, target_2, backend, req);

    // 3. Edit that changes the viewed page-2 prefix must NOT reuse page-2 capture;
    //    it must fall back safely to page-1 capture, re-typeset page 2, match updated oracle
    //    pixels, and publish the exact final document via the same owner.
    verify_exact_target_p2_prefix_fallback(
        format,
        &chain,
        root,
        target_2,
        backend,
        req,
        &oracle_p3_p2_rgba,
    );
}

#[cfg(target_os = "linux")]
#[inline(never)]
fn capture_after_first_shipout_snapshots(
    format: &Path,
    template: &Path,
    root: &Path,
    target_2: ShippedPageTarget,
) -> (
    PathBuf,
    Session,
    RunToken,
    Arc<super::snapshot::SessionSnapshot>,
    Arc<super::snapshot::SessionSnapshot>,
) {
    let afs_dir = root.join("after-first-shipout");
    copy_tree_preserving(template, &afs_dir);
    let afs_session =
        Session::new(format, &afs_dir, continuity_profile()).expect("afs continuity session");
    let mut afs_p0 = afs_session.start(disk_request()).expect("afs p0 start");
    let afs_run = afs_p0.run_token().expect("afs run token").clone();
    match afs_p0
        .try_run_until(SnapshotBoundary::AfterFirstShipout)
        .expect("pause AfterFirstShipout")
    {
        RunUntil::Paused(st) => assert_eq!(st.pages, 1),
        RunUntil::Finished(st) => panic!("finished before AfterFirstShipout: {st:?}"),
    }
    let snap_afs = Arc::new(afs_p0.snapshot().expect("capture AfterFirstShipout"));
    assert_eq!(snap_afs.boundary(), SnapshotBoundary::AfterFirstShipout);
    assert_eq!(snap_afs.shipped_pages(), 1);
    match afs_p0.try_continue_until(target_2).expect("pause page 2") {
        RunUntil::Paused(st) => assert_eq!(st.pages, 2),
        RunUntil::Finished(st) => panic!("finished before page 2: {st:?}"),
    }
    let snap_after = Arc::new(afs_p0.snapshot().expect("capture page 2"));
    let afs_end = afs_p0.try_continue().expect("finish afs p0");
    assert!(!afs_end.exit_failure && afs_end.pages == 3);
    afs_p0.commit().expect("commit afs p0");
    (afs_dir, afs_session, afs_run, snap_afs, snap_after)
}

#[cfg(target_os = "linux")]
#[inline(never)]
fn verify_exact_target_after_first_shipout(
    format: &Path,
    template: &Path,
    root: &Path,
    target_1: ShippedPageTarget,
    target_2: ShippedPageTarget,
    backend: &mut PreviewRasterBackend,
    req: PreviewRasterRequest,
) {
    let (afs_dir, afs_session, afs_run, snap_afs, snap_after) =
        capture_after_first_shipout_snapshots(format, template, root, target_2);

    let mut only_after_pool = SnapshotRetention::new(NonZeroUsize::new(2).unwrap());
    let after_id = match only_after_pool
        .retain(&afs_session, Arc::clone(&snap_after))
        .expect("retain page 2")
    {
        RetainOutcome::Retained { id, .. } | RetainOutcome::AlreadyRetained(id) => id,
    };

    let edited_after_p1 = ARTICLE_SOURCE.replace(ORIGINAL_MARKER, EDITED_MARKERS[1]);
    std::fs::write(afs_dir.join("main.tex"), &edited_after_p1).expect("write afs edit");
    let oracle_afs = run_clean_oracle(format, &afs_dir, root, "oracle-afs");
    let oracle_afs_p1 = rasterize_oracle_page(
        &oracle_afs.pdf_bytes,
        1,
        req,
        &root.join("oracle-afs-p1.pdf"),
    );
    afs_session
        .request_source_revision(&disk_request())
        .expect("request afs edit");

    match preview_page_from_retention_allowing_exact_target(
        &only_after_pool,
        &afs_session,
        &afs_run,
        EditedInput::Disk,
        target_1,
        backend,
        req,
    ) {
        Err(RetainedPreviewError::Selection(failure)) => {
            assert_eq!(
                failure.kind,
                SelectionFailureKind::NoCheckpointAtOrBeforePage {
                    target_page: 1,
                    earliest_captured_pages: 2,
                }
            );
            assert!(failure.candidates.iter().any(|c| {
                c.id == after_id
                    && matches!(
                        c.rejection,
                        CandidateRejection::CapturedAtOrAfterTargetPage {
                            captured_pages: 2,
                            target_page: 1,
                        }
                    )
            }));
        }
        Ok(_) => panic!("after-target capture must never be selected"),
        Err(other) => panic!("unexpected after-target error: {other}"),
    }

    let mut afs_pool = SnapshotRetention::new(NonZeroUsize::new(2).unwrap());
    let afs_id = match afs_pool.retain(&afs_session, snap_afs).expect("retain afs") {
        RetainOutcome::Retained { id, .. } | RetainOutcome::AlreadyRetained(id) => id,
    };
    let mut afs_res = preview_page_from_retention_allowing_exact_target(
        &afs_pool,
        &afs_session,
        &afs_run,
        EditedInput::Disk,
        target_1,
        backend,
        req,
    )
    .expect("genuine AfterFirstShipout exact-target preview");
    assert_eq!(afs_res.selected_id, afs_id);
    assert_eq!(afs_res.selected_captured_pages, 1);
    assert!(afs_res.used_exact_target_capture());
    assert_eq!(afs_res.timings.continue_to_page, std::time::Duration::ZERO);
    assert_eq!(afs_res.raster.rgba, oracle_afs_p1.rgba);
    let afs_st = afs_res.owner.try_continue().expect("continue afs owner");
    assert!(!afs_st.exit_failure && afs_st.pages == 3);
    let afs_term = terminal(&afs_res.owner);
    let afs_committed = afs_res.owner.commit().expect("commit afs owner");
    assert_committed_matches_oracle(&afs_committed, &afs_term, &oracle_afs, "AfterFirstShipout");
}

#[cfg(target_os = "linux")]
#[inline(never)]
fn prepare_overshoot_template(format: &Path, root: &Path, overshoot_source: &str) -> (PathBuf, i32) {
    let ov_tpl = root.join("overshoot-template");
    std::fs::create_dir_all(&ov_tpl).expect("ov template dir");
    std::fs::write(ov_tpl.join("main.tex"), overshoot_source).expect("write overshoot tex");
    let warm_profile = SessionProfile {
        clock: ClockProfile::Fixed {
            secs: 946_684_800,
            micros: 0,
        },
        ..SessionProfile::default()
    };
    let warm_session = Session::new(format, &ov_tpl, warm_profile).expect("ov warm session");
    let mut ov_total_pages = 0i32;
    for _ in 0..2 {
        let mut attempt = warm_session.start(disk_request()).expect("ov warm start");
        let st = attempt.try_run().expect("ov warm run");
        assert!(!st.exit_failure);
        ov_total_pages = st.pages;
        attempt.commit().expect("ov warm commit");
    }
    let _ = std::fs::remove_file(ov_tpl.join("main.pdf"));
    let _ = std::fs::remove_file(ov_tpl.join("main.log"));
    (ov_tpl, ov_total_pages)
}

#[cfg(target_os = "linux")]
#[inline(never)]
fn capture_overshoot_snapshots(
    format: &Path,
    ov_tpl: &Path,
    root: &Path,
    target_1: ShippedPageTarget,
    target_2: ShippedPageTarget,
    ov_total_pages: i32,
) -> (
    PathBuf,
    Session,
    RunToken,
    Arc<super::snapshot::SessionSnapshot>,
    Arc<super::snapshot::SessionSnapshot>,
    i32,
) {
    let ov_dir = root.join("overshoot-live");
    copy_tree_preserving(ov_tpl, &ov_dir);
    let ov_session =
        Session::new(format, &ov_dir, continuity_profile()).expect("ov continuity session");
    let mut ov_p0 = ov_session.start(disk_request()).expect("ov p0 start");
    let ov_run = ov_p0.run_token().expect("ov run token").clone();
    match ov_p0
        .try_run_until(SnapshotBoundary::AfterShippedPages(target_1))
        .expect("ov pause p1")
    {
        RunUntil::Paused(st) => assert_eq!(st.pages, 1),
        RunUntil::Finished(st) => panic!("ov finished before page 1: {st:?}"),
    }
    let ov_snap_p1 = Arc::new(ov_p0.snapshot().expect("capture ov p1"));

    let actual_overshoot_pages = match ov_p0.try_continue_until(target_2).expect("ov pause p2") {
        RunUntil::Paused(st) => {
            assert!(
                st.pages >= 3,
                "expected multi-page overshoot (>= 3), got {}",
                st.pages
            );
            st.pages
        }
        RunUntil::Finished(st) => panic!("ov finished before overshoot: {st:?}"),
    };
    let ov_snap_overshot = Arc::new(ov_p0.snapshot().expect("capture overshot"));
    assert_eq!(
        ov_snap_overshot.boundary(),
        SnapshotBoundary::AfterShippedPages(target_2)
    );
    assert_eq!(ov_snap_overshot.shipped_pages(), actual_overshoot_pages);
    let ov_end = ov_p0.try_continue().expect("ov p0 finish");
    assert!(!ov_end.exit_failure && ov_end.pages == ov_total_pages);
    ov_p0.commit().expect("ov p0 commit");
    (
        ov_dir,
        ov_session,
        ov_run,
        ov_snap_p1,
        ov_snap_overshot,
        actual_overshoot_pages,
    )
}

#[cfg(target_os = "linux")]
#[inline(never)]
fn verify_exact_target_overshot_refusal_and_fallback(
    format: &Path,
    root: &Path,
    target_1: ShippedPageTarget,
    target_2: ShippedPageTarget,
    backend: &mut PreviewRasterBackend,
    req: PreviewRasterRequest,
) {
    let overshoot_source = "\\documentclass{article}\n\
\\pdfcompresslevel=0\n\
\\pdfobjcompresslevel=0\n\
\\begin{document}\n\
Page one intro.\n\
Page one text.\n\
\\newpage\n\
\\begingroup\n\
\\output={}\n\
\\setbox0=\\vbox{\\hbox{Page two line.}\\penalty-10000\\hbox{Page three line.}\\penalty-10000\\hbox{Page four line.}}\n\
\\unvbox0\n\
\\par\n\
\\endgroup\n\
TAIL-ONE\n\
\\newpage\n\
Page five text.\n\
TAIL-TWO\n\
\\end{document}\n";

    let (ov_tpl, ov_total_pages) = prepare_overshoot_template(format, root, overshoot_source);
    let (ov_dir, ov_session, ov_run, ov_snap_p1, ov_snap_overshot, actual_overshoot_pages) =
        capture_overshoot_snapshots(format, &ov_tpl, root, target_1, target_2, ov_total_pages);

    let overshoot_target = ShippedPageTarget::new(actual_overshoot_pages).unwrap();
    let edited_ov = overshoot_source.replace("TAIL-TWO", "TAIL-TWO-EDITED");
    std::fs::write(ov_dir.join("main.tex"), &edited_ov).expect("write ov edit");
    let oracle_ov = run_clean_oracle(format, &ov_dir, root, "oracle-ov");
    let oracle_ov_rgba = rasterize_oracle_page(
        &oracle_ov.pdf_bytes,
        actual_overshoot_pages as usize,
        req,
        &root.join("oracle-ov-page.pdf"),
    );
    ov_session
        .request_source_revision(&disk_request())
        .expect("request ov edit");

    let mut only_overshot_pool = SnapshotRetention::new(NonZeroUsize::new(2).unwrap());
    let overshot_only_id = match only_overshot_pool
        .retain(&ov_session, Arc::clone(&ov_snap_overshot))
        .expect("retain overshot")
    {
        RetainOutcome::Retained { id, .. } | RetainOutcome::AlreadyRetained(id) => id,
    };
    match preview_page_from_retention_allowing_exact_target(
        &only_overshot_pool,
        &ov_session,
        &ov_run,
        EditedInput::Disk,
        overshoot_target,
        backend,
        req,
    ) {
        Err(RetainedPreviewError::Selection(failure)) => {
            assert_eq!(
                failure.kind,
                SelectionFailureKind::NoCheckpointAtOrBeforePage {
                    target_page: actual_overshoot_pages,
                    earliest_captured_pages: actual_overshoot_pages,
                }
            );
            assert!(failure.candidates.iter().any(|c| {
                c.id == overshot_only_id
                    && matches!(
                        c.rejection,
                        CandidateRejection::InexactTargetBoundary {
                            boundary,
                            captured_pages,
                            target_page,
                        } if boundary == SnapshotBoundary::AfterShippedPages(target_2)
                            && captured_pages == actual_overshoot_pages
                            && target_page == actual_overshoot_pages
                    )
            }));
        }
        Ok(_) => panic!("overshot/mislabeled capture must never be accepted as exact-target"),
        Err(other) => panic!("unexpected overshot error: {other}"),
    }

    let mut ov_fallback_pool = SnapshotRetention::new(NonZeroUsize::new(2).unwrap());
    let ov_p1_id = match ov_fallback_pool
        .retain(&ov_session, ov_snap_p1)
        .expect("retain ov p1")
    {
        RetainOutcome::Retained { id, .. } | RetainOutcome::AlreadyRetained(id) => id,
    };
    ov_fallback_pool
        .retain(&ov_session, ov_snap_overshot)
        .expect("retain ov overshot");

    let mut ov_res = preview_page_from_retention_allowing_exact_target(
        &ov_fallback_pool,
        &ov_session,
        &ov_run,
        EditedInput::Disk,
        overshoot_target,
        backend,
        req,
    )
    .expect("fallback past overshot capture to earlier page-1 capture");
    assert_eq!(ov_res.selected_id, ov_p1_id);
    assert_eq!(ov_res.selected_captured_pages, 1);
    assert!(!ov_res.used_exact_target_capture());
    assert_eq!(ov_res.raster.rgba, oracle_ov_rgba.rgba);
    let ov_st = ov_res.owner.try_continue().expect("continue ov fallback");
    assert!(!ov_st.exit_failure && ov_st.pages == ov_total_pages);
    let ov_term = terminal(&ov_res.owner);
    let ov_committed = ov_res.owner.commit().expect("commit ov fallback");
    assert_committed_matches_oracle(&ov_committed, &ov_term, &oracle_ov, "overshot fallback");
}

#[cfg(target_os = "linux")]
#[test]
fn retained_preview_exact_target_reuse_fallback_refusals_and_oracle() {
    let Some(format) = require_format() else {
        return;
    };
    assert!(Path::new(PDFTOPPM).is_file(), "pdftoppm missing at {PDFTOPPM}");

    let target_1 = ShippedPageTarget::new(1).unwrap();
    let target_2 = ShippedPageTarget::new(2).unwrap();
    let target_3 = ShippedPageTarget::new(3).unwrap();

    // 0. Exact-boundary metadata predicate checks.
    verify_exact_target_metadata_predicates(target_1, target_2, target_3);

    let root = scratch("retained-preview-exact-target");
    let template = build_article_template(&format, &root);

    let vp = PixelViewport {
        x: 180,
        y: 260,
        width: 900,
        height: 600,
    };
    let req = PreviewRasterRequest::viewport(150, vp);
    let mut backend = PreviewRasterBackend::SingleShot(PopplerPreviewRasterizer::new());

    // 1-3. Stale epoch refusal, exact-target off-page suffix hit, and viewed-prefix fallback.
    verify_exact_target_article_scenarios(&format, &template, &root, target_2, &mut backend, req);

    // 4. Genuine AfterFirstShipout (shipped_pages == 1) is accepted as exact target for page 1,
    //    while an after-target page-2 capture is refused when requesting page 1.
    verify_exact_target_after_first_shipout(
        &format,
        &template,
        &root,
        target_1,
        target_2,
        &mut backend,
        req,
    );

    // 5. Overshot/mislabeled capture (boundary AfterShippedPages(2) that actually shipped >= 3
    //    pages in one multi-page shipout): must never be treated as an exact-target capture for
    //    its overshot page count, must refuse when alone, and must safely fall back to page 1.
    verify_exact_target_overshot_refusal_and_fallback(
        &format,
        &root,
        target_1,
        target_2,
        &mut backend,
        req,
    );

    let _ = std::fs::remove_dir_all(&root);
}

/// Small paired release timing comparing the default earlier-only retained
/// preview (`preview_page_from_retention`) against the opt-in exact-target
/// route (`preview_page_from_retention_allowing_exact_target`) on an off-page
/// suffix edit after a retained exact-target checkpoint.
#[cfg(target_os = "linux")]
#[test]
#[ignore]
fn paired_release_retained_preview_exact_target_perf() {
    let Some(format) = require_format() else {
        return;
    };
    assert!(Path::new(PDFTOPPM).is_file(), "pdftoppm missing at {PDFTOPPM}");

    let fixture_02010 = Path::new(FIXTURE_02010_DIR);
    let use_02010 = fixture_02010.join("main.tex").is_file()
        && fixture_02010.join("main.aux").is_file();
    let root = scratch("retained-preview-exact-target-perf");

    let (
        fixture_label,
        template_dir,
        original_source,
        pool_pages,
        target_page,
        expected_earlier_pages,
        expected_total_pages,
        vp,
    ) = if use_02010 {
        let tpl = root.join("template-02010");
        std::fs::create_dir_all(&tpl).expect("tpl dir");
        for name in ["main.tex", "main.aux"] {
            std::fs::copy(fixture_02010.join(name), tpl.join(name))
                .expect("copy 02010 template");
        }
        let src = std::fs::read_to_string(tpl.join("main.tex")).expect("read 02010");
        (
            "02010_p25_on_p27_edit",
            tpl,
            src,
            vec![10i32, 20, 25],
            ShippedPageTarget::new(25).unwrap(),
            20i32,
            27i32,
            PixelViewport {
                x: 150,
                y: 700,
                width: 900,
                height: 600,
            },
        )
    } else {
        let tpl = build_article_template(&format, &root);
        (
            "article_p2_on_p3_edit",
            tpl,
            ARTICLE_SOURCE.to_string(),
            vec![1i32, 2],
            ShippedPageTarget::new(2).unwrap(),
            1i32,
            3i32,
            PixelViewport {
                x: 180,
                y: 260,
                width: 900,
                height: 600,
            },
        )
    };

    struct Arm {
        run_dir: PathBuf,
        session: Session,
        run_token: RunToken,
        pool: SnapshotRetention,
    }

    let build_arm = |name: &str| -> Arm {
        let run_dir = root.join(name);
        copy_tree_preserving(&template_dir, &run_dir);
        let session = Session::new(&format, &run_dir, continuity_profile()).expect("session");
        let mut p0 = session.start(disk_request()).expect("p0 start");
        let run_token = p0.run_token().expect("run token").clone();
        let mut pool = SnapshotRetention::new(NonZeroUsize::new(1 + pool_pages.len()).unwrap());

        match p0
            .try_run_until(SnapshotBoundary::EndPreamble)
            .expect("pause EndPreamble")
        {
            RunUntil::Paused(st) => assert_eq!(st.pages, 0),
            RunUntil::Finished(st) => panic!("finished before EndPreamble: {st:?}"),
        }
        retain_paused(&mut pool, &session, &mut p0);

        for &page in &pool_pages {
            match p0
                .try_continue_until(ShippedPageTarget::new(page).unwrap())
                .expect("continue to capture page")
            {
                RunUntil::Paused(st) => assert_eq!(st.pages, page),
                RunUntil::Finished(st) => panic!("finished before page {page}: {st:?}"),
            }
            retain_paused(&mut pool, &session, &mut p0);
        }

        let st = p0.try_continue().expect("finish initial run");
        assert!(!st.exit_failure && st.pages == expected_total_pages);
        let committed = p0.commit().expect("commit initial run");
        assert_eq!(committed.continuity_head, Some(1));

        Arm {
            run_dir,
            session,
            run_token,
            pool,
        }
    };

    let arm_b = build_arm("arm-earlier-only");
    let arm_e = build_arm("arm-exact-target");
    let req = PreviewRasterRequest::viewport(150, vp);

    let worker_bin = resolve_worker_binary();
    let (mut backend, backend_label) = match &worker_bin {
        Some(worker) => (
            PreviewRasterBackend::WarmWorker(
                WarmPopplerPreviewRasterizer::start(worker, PreviewRasterLimits::default())
                    .expect("start warm worker"),
            ),
            "warm_worker",
        ),
        None => (
            PreviewRasterBackend::SingleShot(PopplerPreviewRasterizer::new()),
            "single_shot",
        ),
    };

    let make_edited = |pair: usize| -> String {
        if use_02010 {
            let marker = "\\end{document}";
            let offset = original_source.rfind(marker).expect("02010 \\end{document}");
            let insertion = format!(
                "\\par Off-page suffix edit {pair} after page-25 exact capture.\\par\n"
            );
            let mut out = original_source.clone();
            out.insert_str(offset, &insertion);
            out
        } else {
            ARTICLE_SOURCE.replace(
                "Page three text. No preview.",
                &format!("Page three EXACT-PERF-{pair} text. No preview."),
            )
        }
    };

    let ms = |ns: u128| ns as f64 / 1_000_000.0;
    let msi = |ns: i128| ns as f64 / 1_000_000.0;
    let median_i128 = |values: &[i128]| -> i128 {
        let mut s = values.to_vec();
        s.sort_unstable();
        s[s.len() / 2]
    };

    println!(
        "SCOPE=PAIRED_EXACT_TARGET_REUSE FIXTURE={fixture_label} BACKEND={backend_label} TARGET_PAGE={}\n\
         pair\trole\torder\tb_cont_ms\te_cont_ms\tb_vp_ms\te_vp_ms\tvp_save_ms\tb_whole_ms\te_whole_ms\twhole_save_ms",
        target_page.get()
    );

    let mut b_cont = Vec::new();
    let mut e_cont = Vec::new();
    let mut b_vp = Vec::new();
    let mut e_vp = Vec::new();
    let mut s_vp = Vec::new();
    let mut b_whole = Vec::new();
    let mut e_whole = Vec::new();
    let mut s_whole = Vec::new();

    for pair in 1..=6usize {
        let measured = pair >= 2;
        let role = if measured { "measured" } else { "warmup" };
        let b_first = pair % 2 == 1;
        let order = if b_first { "B_then_E" } else { "E_then_B" };
        let edited_source = make_edited(pair);
        let expected_head = (pair + 1) as u64;

        let run_arm = |arm: &Arm, allow_exact: bool, backend: &mut PreviewRasterBackend| {
            let t_all = Instant::now();
            std::fs::write(arm.run_dir.join("main.tex"), &edited_source).expect("write edit");
            arm.session
                .request_source_revision(&disk_request())
                .expect("request edit");
            let mut res = if allow_exact {
                preview_page_from_retention_allowing_exact_target(
                    &arm.pool,
                    &arm.session,
                    &arm.run_token,
                    EditedInput::Disk,
                    target_page,
                    backend,
                    req,
                )
            } else {
                preview_page_from_retention(
                    &arm.pool,
                    &arm.session,
                    &arm.run_token,
                    EditedInput::Disk,
                    target_page,
                    backend,
                    req,
                )
            }
            .expect("retained preview");
            let vp_ns = t_all.elapsed().as_nanos();
            let cont_ns = res.timings.continue_to_page.as_nanos();
            if allow_exact {
                assert_eq!(res.selected_captured_pages, target_page.get());
                assert!(res.used_exact_target_capture());
                assert_eq!(cont_ns, 0);
            } else {
                assert_eq!(res.selected_captured_pages, expected_earlier_pages);
                assert!(!res.used_exact_target_capture());
            }
            let st = res.owner.try_continue().expect("continue tail");
            assert!(!st.exit_failure && st.pages == expected_total_pages);
            let term = terminal(&res.owner);
            let committed = res.owner.commit().expect("commit tail");
            assert_eq!(committed.continuity_head, Some(expected_head));
            let whole_ns = t_all.elapsed().as_nanos();
            (
                cont_ns,
                vp_ns,
                whole_ns,
                res.preview.bytes,
                res.raster.rgba,
                committed,
                term,
            )
        };

        let (rb, re) = if b_first {
            let rb = run_arm(&arm_b, false, &mut backend);
            let re = run_arm(&arm_e, true, &mut backend);
            (rb, re)
        } else {
            let re = run_arm(&arm_e, true, &mut backend);
            let rb = run_arm(&arm_b, false, &mut backend);
            (rb, re)
        };

        assert_eq!(rb.3, re.3, "pair {pair}: exported preview PDF diverged");
        assert_eq!(rb.4, re.4, "pair {pair}: preview RGBA diverged");
        if pair == 2 || pair == 6 {
            let oracle = run_clean_oracle(&format, &arm_e.run_dir, &root, &format!("oracle-{pair}"));
            let oracle_rgba = rasterize_oracle_page(
                &oracle.pdf_bytes,
                target_page.get() as usize,
                req,
                &root.join(format!("oracle-{pair}.pdf")),
            );
            assert_eq!(re.4, oracle_rgba.rgba, "pair {pair}: oracle RGBA mismatch");
            assert_committed_matches_oracle(&rb.5, &rb.6, &oracle, &format!("pair {pair} B"));
            assert_committed_matches_oracle(&re.5, &re.6, &oracle, &format!("pair {pair} E"));
        }

        let vp_save = rb.1 as i128 - re.1 as i128;
        let whole_save = rb.2 as i128 - re.2 as i128;
        println!(
            "{pair}\t{role}\t{order}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{:+.3}\t{:.3}\t{:.3}\t{:+.3}",
            ms(rb.0),
            ms(re.0),
            ms(rb.1),
            ms(re.1),
            msi(vp_save),
            ms(rb.2),
            ms(re.2),
            msi(whole_save),
        );
        if measured {
            b_cont.push(rb.0);
            e_cont.push(re.0);
            b_vp.push(rb.1);
            e_vp.push(re.1);
            s_vp.push(vp_save);
            b_whole.push(rb.2);
            e_whole.push(re.2);
            s_whole.push(whole_save);
        }
    }

    println!(
        "EXACT_TARGET_SUMMARY (n=5, fixture={fixture_label}, backend={backend_label}): \
         cont B={:.3}ms E={:.3}ms | vp B={:.3}ms E={:.3}ms save={:+.3}ms ({:.2}x) | \
         whole B={:.3}ms E={:.3}ms save={:+.3}ms ({:.2}x)",
        ms(median_u128(&b_cont)),
        ms(median_u128(&e_cont)),
        ms(median_u128(&b_vp)),
        ms(median_u128(&e_vp)),
        msi(median_i128(&s_vp)),
        median_u128(&b_vp) as f64 / median_u128(&e_vp).max(1) as f64,
        ms(median_u128(&b_whole)),
        ms(median_u128(&e_whole)),
        msi(median_i128(&s_whole)),
        median_u128(&b_whole) as f64 / median_u128(&e_whole).max(1) as f64,
    );

    if let PreviewRasterBackend::WarmWorker(mut warm) = backend {
        warm.shutdown().expect("shutdown warm worker");
    }
    let _ = std::fs::remove_dir_all(&root);
}

#[cfg(target_os = "linux")]
#[test]
fn retained_preview_cached_exact_target_hits_misses_fallback_and_liveness() {
    let Some(format) = require_format() else {
        return;
    };
    assert!(Path::new(PDFTOPPM).is_file(), "pdftoppm missing at {PDFTOPPM}");

    let root = scratch("retained-preview-cached-exact-target");
    let template = build_article_template(&format, &root);
    let chain = start_article_pool_chain(&format, &template, &root, "live");

    let target_2 = ShippedPageTarget::new(2).unwrap();
    let req_vp1 = PreviewRasterRequest::viewport(
        150,
        PixelViewport {
            x: 180,
            y: 260,
            width: 900,
            height: 600,
        },
    );
    let req_vp2 = PreviewRasterRequest::viewport(
        150,
        PixelViewport {
            x: 180,
            y: 280,
            width: 900,
            height: 600,
        },
    );

    let worker_bin = resolve_worker_binary();
    let mut cached = CachedPreviewRasterBackend::new(match &worker_bin {
        Some(worker) => PreviewRasterBackend::WarmWorker(
            WarmPopplerPreviewRasterizer::start(worker, PreviewRasterLimits::default())
                .expect("start warm worker"),
        ),
        None => PreviewRasterBackend::SingleShot(PopplerPreviewRasterizer::new()),
    });
    let expected_reqs = |n: u64| worker_bin.as_ref().map(|_| n);

    // 1. Stale/unadvanced request epoch refuses BEFORE cache lookup or renderer dispatch.
    match preview_page_from_retention_cached_allowing_exact_target(
        &chain.pool,
        &chain.session,
        &chain.run_token,
        EditedInput::Disk,
        target_2,
        &mut cached,
        req_vp1,
    ) {
        Err(RetainedPreviewError::Selection(failure)) => {
            assert!(
                matches!(failure.kind, SelectionFailureKind::RequestNotAdvanced { .. }),
                "expected RequestNotAdvanced, got {:?}",
                failure.kind
            );
        }
        Ok(_) => panic!("unadvanced epoch must refuse before cache/render"),
        Err(other) => panic!("unexpected error: {other}"),
    }
    assert!(!cached.has_cached_frame());
    assert_eq!(worker_requests_sent(cached.backend()), expected_reqs(0));

    // 2. Off-page edit #1 (page 3):
    //    - default cached route keeps strictly-earlier p1 selection;
    //    - opt-in cached exact-target route selects p2 with zero continuation, cold-fills cache,
    //      returns fresh continuity metadata, exact oracle pixels, and commits cleanly.
    let edited_p3_1 = ARTICLE_SOURCE.replace(
        "Page three text. No preview.",
        "Page three CACHED-EXACT-1 text. No preview.",
    );
    std::fs::write(chain.run_dir.join("main.tex"), &edited_p3_1).expect("write p3 edit 1");
    let oracle_1 = run_clean_oracle(&format, &chain.run_dir, &root, "oracle-p3-1");
    let oracle_1_vp1 = rasterize_oracle_page(
        &oracle_1.pdf_bytes,
        2,
        req_vp1,
        &root.join("oracle-p3-1-vp1.pdf"),
    );

    chain
        .session
        .request_source_revision(&disk_request())
        .expect("request p3 edit 1");

    {
        let mut default_cached = CachedPreviewRasterBackend::new(
            PreviewRasterBackend::SingleShot(PopplerPreviewRasterizer::new()),
        );
        let default_res = preview_page_from_retention_cached(
            &chain.pool,
            &chain.session,
            &chain.run_token,
            EditedInput::Disk,
            target_2,
            &mut default_cached,
            req_vp1,
        )
        .expect("default cached route");
        assert_eq!(default_res.selected_id, chain.id_p1);
        assert_eq!(default_res.selected_captured_pages, 1);
        assert!(!default_res.used_exact_target_capture());
        assert!(!default_res.raster_cache_hit);
        assert_eq!(default_res.raster.rgba, oracle_1_vp1.rgba);
        default_res.owner.discard();
    }

    let mut cold = preview_page_from_retention_cached_allowing_exact_target(
        &chain.pool,
        &chain.session,
        &chain.run_token,
        EditedInput::Disk,
        target_2,
        &mut cached,
        req_vp1,
    )
    .expect("cold cached exact-target preview");
    assert_eq!(cold.selected_id, chain.id_p2);
    assert_eq!(cold.selected_captured_pages, 2);
    assert!(cold.used_exact_target_capture());
    assert_eq!(cold.timings.continue_to_page, std::time::Duration::ZERO);
    assert!(!cold.raster_cache_hit);
    assert!(cached.has_cached_frame());
    assert_eq!(worker_requests_sent(cached.backend()), expected_reqs(1));
    assert_eq!(cold.preview.page_number, 2);
    assert_eq!(cold.preview.continuity_request_epoch, Some(2));
    assert_eq!(cold.preview.continuity_head, Some(1));
    assert_eq!(cold.preview.continuity_generation, Some(0));
    assert_eq!(cold.raster.rgba, oracle_1_vp1.rgba);
    let st_1 = cold.owner.try_continue().expect("continue cold owner");
    assert!(!st_1.exit_failure && st_1.pages == 3);
    let term_1 = terminal(&cold.owner);
    let committed_1 = cold.owner.commit().expect("commit cold owner");
    assert_eq!(committed_1.continuity_head, Some(2));
    assert_committed_matches_oracle(&committed_1, &term_1, &oracle_1, "cached exact cold");

    // 3. Off-page edit #2 (page 3): combined exact-target + cache HIT
    //    (zero continuation, no renderer dispatch, fresh owner/head/epoch, oracle pixels & commit).
    let edited_p3_2 = ARTICLE_SOURCE.replace(
        "Page three text. No preview.",
        "Page three CACHED-EXACT-2 text. No preview.",
    );
    std::fs::write(chain.run_dir.join("main.tex"), &edited_p3_2).expect("write p3 edit 2");
    let oracle_2 = run_clean_oracle(&format, &chain.run_dir, &root, "oracle-p3-2");
    let oracle_2_vp1 = rasterize_oracle_page(
        &oracle_2.pdf_bytes,
        2,
        req_vp1,
        &root.join("oracle-p3-2-vp1.pdf"),
    );

    let files_before_hit = record_files(&chain.run_dir);
    chain
        .session
        .request_source_revision(&disk_request())
        .expect("request p3 edit 2");
    let mut hit = preview_page_from_retention_cached_allowing_exact_target(
        &chain.pool,
        &chain.session,
        &chain.run_token,
        EditedInput::Disk,
        target_2,
        &mut cached,
        req_vp1,
    )
    .expect("combined exact-target + cache hit");
    assert_eq!(hit.selected_id, chain.id_p2);
    assert_eq!(hit.selected_captured_pages, 2);
    assert!(hit.used_exact_target_capture());
    assert_eq!(hit.timings.continue_to_page, std::time::Duration::ZERO);
    assert!(hit.raster_cache_hit, "off-page edit must hit last-frame cache");
    assert_eq!(
        worker_requests_sent(cached.backend()),
        expected_reqs(1),
        "combined hit must dispatch zero renderer requests"
    );
    assert_eq!(hit.preview.page_number, 2);
    assert_eq!(hit.preview.continuity_request_epoch, Some(3));
    assert_eq!(hit.preview.continuity_head, Some(2));
    assert_eq!(hit.preview.continuity_generation, Some(0));
    assert_eq!(hit.owner.phase(), AttemptPhase::Paused);
    assert_eq!(hit.owner.status().pages, 2);
    assert_eq!(files_before_hit, record_files(&chain.run_dir));
    assert_eq!(hit.raster.rgba, oracle_2_vp1.rgba);
    let st_2 = hit.owner.try_continue().expect("continue hit owner");
    assert!(!st_2.exit_failure && st_2.pages == 3);
    let term_2 = terminal(&hit.owner);
    let committed_2 = hit.owner.commit().expect("commit hit owner");
    assert_eq!(committed_2.continuity_head, Some(3));
    assert_committed_matches_oracle(&committed_2, &term_2, &oracle_2, "cached exact hit");

    // 4. Admission still runs before cache use even while cache is warm
    //    (wrong-origin Memory input on a disk-source pool fails closed before cache lookup).
    match preview_page_from_retention_cached_allowing_exact_target(
        &chain.pool,
        &chain.session,
        &chain.run_token,
        EditedInput::Memory(edited_p3_2.as_bytes()),
        target_2,
        &mut cached,
        req_vp1,
    ) {
        Err(RetainedPreviewError::Selection(failure)) => {
            assert!(
                matches!(failure.kind, SelectionFailureKind::InputMismatch { .. }),
                "expected InputMismatch, got {:?}",
                failure.kind
            );
        }
        Ok(_) => panic!("mismatched memory input must never hit warm cache"),
        Err(other) => panic!("unexpected warm admission error: {other}"),
    }
    assert!(cached.has_cached_frame());
    assert_eq!(worker_requests_sent(cached.backend()), expected_reqs(1));

    // 5. Viewport change on off-page edit #3: exact-target still skips continuation, cache misses
    //    and dispatches renderer; off-page edit #4 at new viewport hits both again.
    let edited_p3_3 = ARTICLE_SOURCE.replace(
        "Page three text. No preview.",
        "Page three CACHED-EXACT-3 text. No preview.",
    );
    std::fs::write(chain.run_dir.join("main.tex"), &edited_p3_3).expect("write p3 edit 3");
    let oracle_3 = run_clean_oracle(&format, &chain.run_dir, &root, "oracle-p3-3");
    let oracle_3_vp2 = rasterize_oracle_page(
        &oracle_3.pdf_bytes,
        2,
        req_vp2,
        &root.join("oracle-p3-3-vp2.pdf"),
    );
    assert_ne!(oracle_3_vp2.rgba, oracle_2_vp1.rgba);

    chain
        .session
        .request_source_revision(&disk_request())
        .expect("request p3 edit 3");
    let mut vp_miss = preview_page_from_retention_cached_allowing_exact_target(
        &chain.pool,
        &chain.session,
        &chain.run_token,
        EditedInput::Disk,
        target_2,
        &mut cached,
        req_vp2,
    )
    .expect("viewport-change miss on exact-target");
    assert!(vp_miss.used_exact_target_capture());
    assert_eq!(vp_miss.timings.continue_to_page, std::time::Duration::ZERO);
    assert!(!vp_miss.raster_cache_hit);
    assert_eq!(worker_requests_sent(cached.backend()), expected_reqs(2));
    assert_eq!(vp_miss.raster.rgba, oracle_3_vp2.rgba);
    let st_3 = vp_miss.owner.try_continue().expect("continue vp_miss");
    assert!(!st_3.exit_failure && st_3.pages == 3);
    let term_3 = terminal(&vp_miss.owner);
    let committed_3 = vp_miss.owner.commit().expect("commit vp_miss");
    assert_eq!(committed_3.continuity_head, Some(4));
    assert_committed_matches_oracle(&committed_3, &term_3, &oracle_3, "cached exact vp miss");

    let edited_p3_4 = ARTICLE_SOURCE.replace(
        "Page three text. No preview.",
        "Page three CACHED-EXACT-4 text. No preview.",
    );
    std::fs::write(chain.run_dir.join("main.tex"), &edited_p3_4).expect("write p3 edit 4");
    chain
        .session
        .request_source_revision(&disk_request())
        .expect("request p3 edit 4");
    let vp2_hit = preview_page_from_retention_cached_allowing_exact_target(
        &chain.pool,
        &chain.session,
        &chain.run_token,
        EditedInput::Disk,
        target_2,
        &mut cached,
        req_vp2,
    )
    .expect("hit at new viewport");
    assert!(vp2_hit.used_exact_target_capture());
    assert_eq!(vp2_hit.timings.continue_to_page, std::time::Duration::ZERO);
    assert!(vp2_hit.raster_cache_hit);
    assert_eq!(worker_requests_sent(cached.backend()), expected_reqs(2));
    assert_eq!(vp2_hit.preview.continuity_request_epoch, Some(5));
    assert_eq!(vp2_hit.preview.continuity_head, Some(4));
    assert_eq!(vp2_hit.raster.rgba, oracle_3_vp2.rgba);
    vp2_hit.owner.discard();

    // 6. Real miss + earlier-checkpoint fallback on edit affecting displayed page 2.
    let edited_p2 = ARTICLE_SOURCE.replace(ORIGINAL_MARKER, EDITED_MARKERS[0]);
    std::fs::write(chain.run_dir.join("main.tex"), &edited_p2).expect("write p2 edit");
    let oracle_p2 = run_clean_oracle(&format, &chain.run_dir, &root, "oracle-p2");
    let oracle_p2_vp2 = rasterize_oracle_page(
        &oracle_p2.pdf_bytes,
        2,
        req_vp2,
        &root.join("oracle-p2-vp2.pdf"),
    );
    assert_ne!(oracle_p2_vp2.rgba, oracle_3_vp2.rgba);

    chain
        .session
        .request_source_revision(&disk_request())
        .expect("request p2 edit");
    let mut fallback = preview_page_from_retention_cached_allowing_exact_target(
        &chain.pool,
        &chain.session,
        &chain.run_token,
        EditedInput::Disk,
        target_2,
        &mut cached,
        req_vp2,
    )
    .expect("fallback + miss on displayed-page edit");
    assert_eq!(fallback.selected_id, chain.id_p1);
    assert_eq!(fallback.selected_captured_pages, 1);
    assert!(!fallback.used_exact_target_capture());
    assert!(!fallback.raster_cache_hit);
    assert_eq!(worker_requests_sent(cached.backend()), expected_reqs(3));
    assert_eq!(fallback.preview.continuity_request_epoch, Some(6));
    assert_eq!(fallback.preview.continuity_head, Some(4));
    assert_eq!(fallback.raster.rgba, oracle_p2_vp2.rgba);
    let st_p2 = fallback.owner.try_continue().expect("continue fallback");
    assert!(!st_p2.exit_failure && st_p2.pages == 3);
    let term_p2 = terminal(&fallback.owner);
    let committed_p2 = fallback.owner.commit().expect("commit fallback");
    assert_eq!(committed_p2.continuity_head, Some(5));
    assert_committed_matches_oracle(&committed_p2, &term_p2, &oracle_p2, "cached exact fallback");

    // 7. No raster failure masked & backend liveness/poison check on exact-target hit path.
    let edited_p3_5 = ARTICLE_SOURCE.replace(
        "Page three text. No preview.",
        "Page three CACHED-EXACT-5 text. No preview.",
    );
    std::fs::write(chain.run_dir.join("main.tex"), &edited_p3_5).expect("write p3 edit 5");
    chain
        .session
        .request_source_revision(&disk_request())
        .expect("request p3 edit 5");
    let refill = preview_page_from_retention_cached_allowing_exact_target(
        &chain.pool,
        &chain.session,
        &chain.run_token,
        EditedInput::Disk,
        target_2,
        &mut cached,
        req_vp2,
    )
    .expect("refill exact-target cache");
    assert!(refill.used_exact_target_capture());
    assert!(!refill.raster_cache_hit);
    assert_eq!(worker_requests_sent(cached.backend()), expected_reqs(4));
    refill.owner.discard();

    let oob_req = PreviewRasterRequest::viewport(
        150,
        PixelViewport {
            x: 50_000,
            y: 0,
            width: 100,
            height: 100,
        },
    );
    match preview_page_from_retention_cached_allowing_exact_target(
        &chain.pool,
        &chain.session,
        &chain.run_token,
        EditedInput::Disk,
        target_2,
        &mut cached,
        oob_req,
    ) {
        Err(RetainedPreviewError::Raster(PreviewRasterError::InvalidGeometry(_))) => {}
        Ok(_) => panic!("out-of-bounds raster failure must not be masked"),
        Err(other) => panic!("expected InvalidGeometry, got {other}"),
    }

    if let PreviewRasterBackend::WarmWorker(worker) = cached.backend() {
        let pid = worker.worker_pid().expect("worker pid");
        assert_eq!(unsafe { libc::kill(pid as libc::pid_t, libc::SIGKILL) }, 0);
        let stat_path = format!("/proc/{pid}/stat");
        let wait_deadline = Instant::now() + std::time::Duration::from_millis(500);
        while Instant::now() < wait_deadline {
            match std::fs::read_to_string(&stat_path) {
                Ok(stat) if stat.contains(") Z ") => break,
                Err(_) => break,
                _ => std::thread::sleep(std::time::Duration::from_millis(5)),
            }
        }
        chain
            .session
            .request_source_revision(&disk_request())
            .expect("request after kill");
        match preview_page_from_retention_cached_allowing_exact_target(
            &chain.pool,
            &chain.session,
            &chain.run_token,
            EditedInput::Disk,
            target_2,
            &mut cached,
            req_vp2,
        ) {
            Err(RetainedPreviewError::Raster(
                PreviewRasterError::ProcessFailed { .. } | PreviewRasterError::WorkerProtocol(_),
            )) => {}
            Ok(_) => panic!("dead warm worker must never serve cached exact-target frame"),
            Err(other) => panic!("expected ProcessFailed or WorkerProtocol, got {other}"),
        }
        assert!(!cached.has_cached_frame());
        assert!(!cached.backend().is_usable());
        assert_eq!(worker_requests_sent(cached.backend()), Some(4));

        match preview_page_from_retention_cached_allowing_exact_target(
            &chain.pool,
            &chain.session,
            &chain.run_token,
            EditedInput::Disk,
            target_2,
            &mut cached,
            req_vp2,
        ) {
            Err(RetainedPreviewError::Raster(PreviewRasterError::WorkerUnavailable(_))) => {}
            Ok(_) => panic!("poisoned worker must fail closed with WorkerUnavailable"),
            Err(other) => panic!("expected WorkerUnavailable, got {other}"),
        }
    } else {
        cached.shutdown_worker().expect("shutdown single shot");
    }

    let _ = std::fs::remove_dir_all(&root);
}

/// Short paired release timing on 02010 p25 view / p27 edit comparing exact-target
/// reuse without cache (`preview_page_from_retention_allowing_exact_target`) vs with
/// the one-entry cache (`preview_page_from_retention_cached_allowing_exact_target`):
/// - Hit phase: 2 warmup (excluding first cold miss) + 6 measured pairs, alternating order.
/// - Realistic miss phase A: 1 warmup + 4 measured viewport-pan misses on exact-target p25.
/// - Realistic miss phase B: 1 warmup + 4 measured displayed-page p25 edit fallback+misses.
#[cfg(target_os = "linux")]
#[test]
#[ignore]
fn paired_release_retained_preview_cached_exact_target_perf() {
    let Some(format) = require_format() else {
        return;
    };
    assert!(Path::new(PDFTOPPM).is_file(), "pdftoppm missing at {PDFTOPPM}");

    let fixture_02010 = Path::new(FIXTURE_02010_DIR);
    let use_02010 = fixture_02010.join("main.tex").is_file()
        && fixture_02010.join("main.aux").is_file();
    let root = scratch("retained-preview-cached-exact-target-perf");

    let (
        fixture_label,
        template_dir,
        original_source,
        pool_pages,
        target_page,
        expected_earlier_pages,
        expected_total_pages,
        base_vp,
    ) = if use_02010 {
        let tpl = root.join("template-02010");
        std::fs::create_dir_all(&tpl).expect("tpl dir");
        for name in ["main.tex", "main.aux"] {
            std::fs::copy(fixture_02010.join(name), tpl.join(name))
                .expect("copy 02010 template");
        }
        let src = std::fs::read_to_string(tpl.join("main.tex")).expect("read 02010");
        (
            "02010_p25_on_p27_edit",
            tpl,
            src,
            vec![10i32, 20, 25],
            ShippedPageTarget::new(25).unwrap(),
            20i32,
            27i32,
            PixelViewport {
                x: 150,
                y: 700,
                width: 900,
                height: 600,
            },
        )
    } else {
        let tpl = build_article_template(&format, &root);
        (
            "article_p2_on_p3_edit",
            tpl,
            ARTICLE_SOURCE.to_string(),
            vec![1i32, 2],
            ShippedPageTarget::new(2).unwrap(),
            1i32,
            3i32,
            PixelViewport {
                x: 180,
                y: 260,
                width: 900,
                height: 600,
            },
        )
    };

    struct Arm {
        run_dir: PathBuf,
        session: Session,
        run_token: RunToken,
        pool: SnapshotRetention,
    }

    let build_arm = |name: &str| -> Arm {
        let run_dir = root.join(name);
        copy_tree_preserving(&template_dir, &run_dir);
        let session = Session::new(&format, &run_dir, continuity_profile()).expect("session");
        let mut p0 = session.start(disk_request()).expect("p0 start");
        let run_token = p0.run_token().expect("run token").clone();
        let mut pool = SnapshotRetention::new(NonZeroUsize::new(1 + pool_pages.len()).unwrap());

        match p0
            .try_run_until(SnapshotBoundary::EndPreamble)
            .expect("pause EndPreamble")
        {
            RunUntil::Paused(st) => assert_eq!(st.pages, 0),
            RunUntil::Finished(st) => panic!("finished before EndPreamble: {st:?}"),
        }
        retain_paused(&mut pool, &session, &mut p0);

        for &page in &pool_pages {
            match p0
                .try_continue_until(ShippedPageTarget::new(page).unwrap())
                .expect("continue to capture page")
            {
                RunUntil::Paused(st) => assert_eq!(st.pages, page),
                RunUntil::Finished(st) => panic!("finished before page {page}: {st:?}"),
            }
            retain_paused(&mut pool, &session, &mut p0);
        }

        let st = p0.try_continue().expect("finish initial run");
        assert!(!st.exit_failure && st.pages == expected_total_pages);
        let committed = p0.commit().expect("commit initial run");
        assert_eq!(committed.continuity_head, Some(1));

        Arm {
            run_dir,
            session,
            run_token,
            pool,
        }
    };

    let arm_u = build_arm("arm-exact-uncached");
    let arm_c = build_arm("arm-exact-cached");
    let req = PreviewRasterRequest::viewport(150, base_vp);

    let worker_bin = resolve_worker_binary();
    let make_backend = || match &worker_bin {
        Some(worker) => (
            PreviewRasterBackend::WarmWorker(
                WarmPopplerPreviewRasterizer::start(worker, PreviewRasterLimits::default())
                    .expect("start warm worker"),
            ),
            "warm_worker",
        ),
        None => (
            PreviewRasterBackend::SingleShot(PopplerPreviewRasterizer::new()),
            "single_shot",
        ),
    };
    let (mut uncached_backend, backend_label) = make_backend();
    let (raw_cached_backend, _) = make_backend();
    let mut cached_backend = CachedPreviewRasterBackend::new(raw_cached_backend);

    let make_off_page_edit = |tag: usize| -> String {
        if use_02010 {
            let marker = "\\end{document}";
            let offset = original_source.rfind(marker).expect("02010 \\end{document}");
            let insertion = format!(
                "\\par Off-page suffix edit {tag} after page-25 exact capture.\\par\n"
            );
            let mut out = original_source.clone();
            out.insert_str(offset, &insertion);
            out
        } else {
            ARTICLE_SOURCE.replace(
                "Page three text. No preview.",
                &format!("Page three CACHED-EXACT-PERF-{tag} text. No preview."),
            )
        }
    };

    let make_viewed_page_edit = |idx: usize| -> String {
        if use_02010 {
            edit_source_line(
                &original_source,
                1462,
                "assertion",
                &format!("asserti0{idx}"),
            )
        } else {
            ARTICLE_SOURCE.replace(ORIGINAL_MARKER, EDITED_MARKERS[idx])
        }
    };

    let ms = |ns: u128| ns as f64 / 1_000_000.0;
    let msi = |ns: i128| ns as f64 / 1_000_000.0;
    let med_u = |values: &[u128]| -> u128 {
        let mut s = values.to_vec();
        s.sort_unstable();
        let m = s.len() / 2;
        if s.len() % 2 == 1 {
            s[m]
        } else {
            (s[m - 1] + s[m]) / 2
        }
    };
    let med_i = |values: &[i128]| -> i128 {
        let mut s = values.to_vec();
        s.sort_unstable();
        let m = s.len() / 2;
        if s.len() % 2 == 1 {
            s[m]
        } else {
            (s[m - 1] + s[m]) / 2
        }
    };

    let run_u = |backend: &mut PreviewRasterBackend,
                 edited_source: &str,
                 cur_req: PreviewRasterRequest,
                 expected_head: u64,
                 expect_exact: bool| {
        let t_all = Instant::now();
        std::fs::write(arm_u.run_dir.join("main.tex"), edited_source).expect("write u");
        arm_u
            .session
            .request_source_revision(&disk_request())
            .expect("req u");
        let mut res = preview_page_from_retention_allowing_exact_target(
            &arm_u.pool,
            &arm_u.session,
            &arm_u.run_token,
            EditedInput::Disk,
            target_page,
            backend,
            cur_req,
        )
        .expect("uncached exact preview");
        let vp_ns = t_all.elapsed().as_nanos();
        let cont_ns = res.timings.continue_to_page.as_nanos();
        let rast_ns = res.timings.raster.as_nanos();
        if expect_exact {
            assert_eq!(res.selected_captured_pages, target_page.get());
            assert!(res.used_exact_target_capture());
            assert_eq!(cont_ns, 0);
        } else {
            assert_eq!(res.selected_captured_pages, expected_earlier_pages);
            assert!(!res.used_exact_target_capture());
        }
        let st = res.owner.try_continue().expect("continue u");
        assert!(!st.exit_failure && st.pages == expected_total_pages);
        let term = terminal(&res.owner);
        let committed = res.owner.commit().expect("commit u");
        assert_eq!(committed.continuity_head, Some(expected_head));
        let whole_ns = t_all.elapsed().as_nanos();
        (
            cont_ns,
            rast_ns,
            vp_ns,
            whole_ns,
            res.preview.bytes,
            res.raster.rgba,
            committed,
            term,
        )
    };

    let run_c = |backend: &mut CachedPreviewRasterBackend,
                 edited_source: &str,
                 cur_req: PreviewRasterRequest,
                 expected_head: u64,
                 expect_exact: bool| {
        let t_all = Instant::now();
        std::fs::write(arm_c.run_dir.join("main.tex"), edited_source).expect("write c");
        arm_c
            .session
            .request_source_revision(&disk_request())
            .expect("req c");
        let mut res = preview_page_from_retention_cached_allowing_exact_target(
            &arm_c.pool,
            &arm_c.session,
            &arm_c.run_token,
            EditedInput::Disk,
            target_page,
            backend,
            cur_req,
        )
        .expect("cached exact preview");
        let vp_ns = t_all.elapsed().as_nanos();
        let cont_ns = res.timings.continue_to_page.as_nanos();
        let rast_ns = res.timings.raster.as_nanos();
        if expect_exact {
            assert_eq!(res.selected_captured_pages, target_page.get());
            assert!(res.used_exact_target_capture());
            assert_eq!(cont_ns, 0);
        } else {
            assert_eq!(res.selected_captured_pages, expected_earlier_pages);
            assert!(!res.used_exact_target_capture());
        }
        let st = res.owner.try_continue().expect("continue c");
        assert!(!st.exit_failure && st.pages == expected_total_pages);
        let term = terminal(&res.owner);
        let committed = res.owner.commit().expect("commit c");
        assert_eq!(committed.continuity_head, Some(expected_head));
        let whole_ns = t_all.elapsed().as_nanos();
        (
            cont_ns,
            rast_ns,
            vp_ns,
            whole_ns,
            res.preview.bytes,
            res.raster,
            res.raster_cache_hit,
            committed,
            term,
        )
    };

    println!(
        "SCOPE=PAIRED_CACHED_EXACT_TARGET FIXTURE={fixture_label} BACKEND={backend_label} TARGET_PAGE={}\n\
         pair\trole\torder\tu_cont_ms\tc_cont_ms\tu_rast_ms\tc_rast_ms\trast_save_ms\tu_vp_ms\tc_vp_ms\tvp_save_ms\tu_whole_ms\tc_whole_ms\twhole_save_ms\tc_hit\tu_reqs\tc_reqs\tpdf_bytes",
        target_page.get()
    );

    let mut head = 1u64;
    let mut u_rast = Vec::new();
    let mut c_rast = Vec::new();
    let mut s_rast = Vec::new();
    let mut u_vp = Vec::new();
    let mut c_vp = Vec::new();
    let mut s_vp = Vec::new();
    let mut u_whole = Vec::new();
    let mut c_whole = Vec::new();
    let mut s_whole = Vec::new();
    let mut pdf_bytes_len = 0usize;

    // Hit phase: 2 warmup (pair 1 cold miss, pair 2 warmup hit) + 6 measured (3 U_then_C, 3 C_then_U).
    for pair in 1..=8usize {
        head += 1;
        let measured = pair >= 3;
        let role = if measured { "measured" } else { "warmup" };
        let u_first = pair % 2 == 1;
        let order = if u_first { "U_then_C" } else { "C_then_U" };
        let edited_source = make_off_page_edit(pair);

        let (ru, rc) = if u_first {
            let ru = run_u(&mut uncached_backend, &edited_source, req, head, true);
            let rc = run_c(&mut cached_backend, &edited_source, req, head, true);
            (ru, rc)
        } else {
            let rc = run_c(&mut cached_backend, &edited_source, req, head, true);
            let ru = run_u(&mut uncached_backend, &edited_source, req, head, true);
            (ru, rc)
        };

        assert_eq!(ru.4, rc.4, "pair {pair}: preview PDF diverged");
        assert_eq!(ru.5, rc.5.rgba, "pair {pair}: preview RGBA diverged");
        if pair == 1 {
            assert!(!rc.6, "pair 1 must be cold miss");
        } else {
            assert!(rc.6, "pair {pair} off-page edit must hit cache");
        }
        let u_reqs = worker_requests_sent(&uncached_backend).unwrap_or(0);
        let c_reqs = worker_requests_sent(cached_backend.backend()).unwrap_or(0);
        if worker_bin.is_some() {
            assert_eq!(u_reqs, pair as u64);
            assert_eq!(c_reqs, 1, "cached exact-target worker must stay at 1 dispatch");
        }

        if pair == 3 || pair == 8 {
            let oracle = run_clean_oracle(&format, &arm_c.run_dir, &root, &format!("hit-p{pair}"));
            let oracle_rgba = rasterize_oracle_page(
                &oracle.pdf_bytes,
                target_page.get() as usize,
                req,
                &root.join(format!("oracle-hit-p{pair}.pdf")),
            );
            assert_eq!(rc.5.rgba, oracle_rgba.rgba, "pair {pair}: oracle RGBA mismatch");
            assert_committed_matches_oracle(&ru.6, &ru.7, &oracle, &format!("hit p{pair} U"));
            assert_committed_matches_oracle(&rc.7, &rc.8, &oracle, &format!("hit p{pair} C"));
        }

        pdf_bytes_len = rc.4.len();
        let sr = ru.1 as i128 - rc.1 as i128;
        let sv = ru.2 as i128 - rc.2 as i128;
        let sw = ru.3 as i128 - rc.3 as i128;
        println!(
            "{pair}\t{role}\t{order}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{:+.3}\t{:.3}\t{:.3}\t{:+.3}\t{:.3}\t{:.3}\t{:+.3}\t{}\t{u_reqs}\t{c_reqs}\t{pdf_bytes_len}",
            ms(ru.0),
            ms(rc.0),
            ms(ru.1),
            ms(rc.1),
            msi(sr),
            ms(ru.2),
            ms(rc.2),
            msi(sv),
            ms(ru.3),
            ms(rc.3),
            msi(sw),
            rc.6,
        );
        if measured {
            u_rast.push(ru.1);
            c_rast.push(rc.1);
            s_rast.push(sr);
            u_vp.push(ru.2);
            c_vp.push(rc.2);
            s_vp.push(sv);
            u_whole.push(ru.3);
            c_whole.push(rc.3);
            s_whole.push(sw);
        }
    }

    println!(
        "CACHED_EXACT_HIT_SUMMARY (n=6, fixture={fixture_label}, backend={backend_label}, pdf_bytes={pdf_bytes_len}): \
         raster U={:.3}ms C={:.3}ms paired_save={:+.3}ms ({:.1}x) | \
         edit_to_viewport U={:.3}ms C={:.3}ms paired_save={:+.3}ms ({:.2}x) | \
         whole_edit_commit U={:.3}ms C={:.3}ms paired_save={:+.3}ms ({:.2}x) | \
         dispatches U={:?} C={:?}",
        ms(med_u(&u_rast)),
        ms(med_u(&c_rast)),
        msi(med_i(&s_rast)),
        med_u(&u_rast) as f64 / med_u(&c_rast).max(1) as f64,
        ms(med_u(&u_vp)),
        ms(med_u(&c_vp)),
        msi(med_i(&s_vp)),
        med_u(&u_vp) as f64 / med_u(&c_vp).max(1) as f64,
        ms(med_u(&u_whole)),
        ms(med_u(&c_whole)),
        msi(med_i(&s_whole)),
        med_u(&u_whole) as f64 / med_u(&c_whole).max(1) as f64,
        worker_requests_sent(&uncached_backend),
        worker_requests_sent(cached_backend.backend()),
    );

    // Realistic miss phase A (1 warmup + 4 measured, balanced alternating order):
    // viewport pan on exact-target p25 with p27 edit (isolates cache-miss overhead with zero replay).
    let mut vp_mu_rast = Vec::new();
    let mut vp_mc_rast = Vec::new();
    let mut vp_md_rast = Vec::new();
    let mut vp_mu_vp = Vec::new();
    let mut vp_mc_vp = Vec::new();
    let mut vp_md_vp = Vec::new();
    for idx in 0..5usize {
        head += 1;
        let measured = idx >= 1;
        let u_first = idx % 2 == 0;
        let edited_source = make_off_page_edit(100 + idx);
        let pan_req = PreviewRasterRequest::viewport(
            150,
            PixelViewport {
                x: base_vp.x,
                y: base_vp.y + ((idx as u32) + 1) * 4,
                width: base_vp.width,
                height: base_vp.height,
            },
        );
        let (ru, rc) = if u_first {
            let ru = run_u(&mut uncached_backend, &edited_source, pan_req, head, true);
            let rc = run_c(&mut cached_backend, &edited_source, pan_req, head, true);
            (ru, rc)
        } else {
            let rc = run_c(&mut cached_backend, &edited_source, pan_req, head, true);
            let ru = run_u(&mut uncached_backend, &edited_source, pan_req, head, true);
            (ru, rc)
        };
        assert!(!rc.6, "viewport pan idx {idx} must miss cache");
        assert_eq!(ru.5, rc.5.rgba, "viewport pan idx {idx}: RGBA diverged");
        if measured {
            vp_mu_rast.push(ru.1);
            vp_mc_rast.push(rc.1);
            vp_md_rast.push(rc.1 as i128 - ru.1 as i128);
            vp_mu_vp.push(ru.2);
            vp_mc_vp.push(rc.2);
            vp_md_vp.push(rc.2 as i128 - ru.2 as i128);
        }
    }
    if worker_bin.is_some() {
        assert_eq!(worker_requests_sent(&uncached_backend), Some(13));
        assert_eq!(worker_requests_sent(cached_backend.backend()), Some(6));
    }
    println!(
        "CACHED_EXACT_VIEWPORT_MISS_SUMMARY (n=4, exact-target p{} viewport pan): \
         raster U={:.3}ms C_miss={:.3}ms paired_delta(C-U)={:+.3}ms | \
         edit_to_viewport U={:.3}ms C_miss={:.3}ms paired_delta(C-U)={:+.3}ms | \
         dispatches U={:?} C={:?}",
        target_page.get(),
        ms(med_u(&vp_mu_rast)),
        ms(med_u(&vp_mc_rast)),
        msi(med_i(&vp_md_rast)),
        ms(med_u(&vp_mu_vp)),
        ms(med_u(&vp_mc_vp)),
        msi(med_i(&vp_md_vp)),
        worker_requests_sent(&uncached_backend),
        worker_requests_sent(cached_backend.backend()),
    );

    // Realistic miss phase B (1 warmup + 4 measured, balanced alternating order):
    // edit on displayed page 25 -> earlier-checkpoint fallback (p20) + cache miss.
    let mut fb_mu_rast = Vec::new();
    let mut fb_mc_rast = Vec::new();
    let mut fb_md_rast = Vec::new();
    let mut fb_mu_vp = Vec::new();
    let mut fb_mc_vp = Vec::new();
    let mut fb_md_vp = Vec::new();
    for idx in 0..5usize {
        head += 1;
        let measured = idx >= 1;
        let u_first = idx % 2 == 0;
        let edited_source = make_viewed_page_edit(idx);
        let (ru, rc) = if u_first {
            let ru = run_u(&mut uncached_backend, &edited_source, req, head, false);
            let rc = run_c(&mut cached_backend, &edited_source, req, head, false);
            (ru, rc)
        } else {
            let rc = run_c(&mut cached_backend, &edited_source, req, head, false);
            let ru = run_u(&mut uncached_backend, &edited_source, req, head, false);
            (ru, rc)
        };
        assert!(!rc.6, "displayed-page edit idx {idx} must miss cache");
        assert_eq!(ru.4, rc.4, "fallback miss idx {idx}: PDF diverged");
        assert_eq!(ru.5, rc.5.rgba, "fallback miss idx {idx}: RGBA diverged");
        if idx == 4 {
            let oracle = run_clean_oracle(&format, &arm_c.run_dir, &root, "fallback-miss-last");
            let oracle_rgba = rasterize_oracle_page(
                &oracle.pdf_bytes,
                target_page.get() as usize,
                req,
                &root.join("oracle-fallback-miss-last.pdf"),
            );
            assert_eq!(rc.5.rgba, oracle_rgba.rgba, "fallback miss oracle RGBA mismatch");
            assert_committed_matches_oracle(&rc.7, &rc.8, &oracle, "fallback miss C");
        }
        if measured {
            fb_mu_rast.push(ru.1);
            fb_mc_rast.push(rc.1);
            fb_md_rast.push(rc.1 as i128 - ru.1 as i128);
            fb_mu_vp.push(ru.2);
            fb_mc_vp.push(rc.2);
            fb_md_vp.push(rc.2 as i128 - ru.2 as i128);
        }
    }
    if worker_bin.is_some() {
        assert_eq!(worker_requests_sent(&uncached_backend), Some(18));
        assert_eq!(worker_requests_sent(cached_backend.backend()), Some(11));
    }
    println!(
        "CACHED_EXACT_FALLBACK_MISS_SUMMARY (n=4, displayed-page p{} edit -> p{} fallback): \
         raster U={:.3}ms C_miss={:.3}ms paired_delta(C-U)={:+.3}ms | \
         edit_to_viewport U={:.3}ms C_miss={:.3}ms paired_delta(C-U)={:+.3}ms | \
         dispatches U={:?} C={:?}",
        target_page.get(),
        expected_earlier_pages,
        ms(med_u(&fb_mu_rast)),
        ms(med_u(&fb_mc_rast)),
        msi(med_i(&fb_md_rast)),
        ms(med_u(&fb_mu_vp)),
        ms(med_u(&fb_mc_vp)),
        msi(med_i(&fb_md_vp)),
        worker_requests_sent(&uncached_backend),
        worker_requests_sent(cached_backend.backend()),
    );

    if let PreviewRasterBackend::WarmWorker(mut warm) = uncached_backend {
        warm.shutdown().expect("shutdown uncached warm worker");
    }
    cached_backend
        .shutdown_worker()
        .expect("shutdown cached warm worker");
    let _ = std::fs::remove_dir_all(&root);
}

#[cfg(target_os = "linux")]
#[test]
fn session_pdf_resource_cache_cow_invalidation_and_exact_parity() {
    let Some(format) = require_format() else {
        return;
    };
    let root = scratch("pdf-resource-cache-regression");

    // 1. Copy-on-write isolation and `in_use` refusal on shared default FontMap,
    //    plus content-addressed invalidation when a local `pdftex.map` changes.
    {
        let cow_dir = root.join("cow-isolation");
        std::fs::create_dir_all(&cow_dir).expect("cow dir");
        let base_doc = "\\documentclass{article}\n\\begin{document}\nHello cache.\n\\end{document}\n";
        let mutate_doc = "\\documentclass{article}\n\\begin{document}\nHello cache.\n\
            \\newpage\n\
            \\pdfmapline{-cmr10}\n\
            \\pdfmapline{=cmbx10 CMR10 <cmr10.pfb}\n\
            {\\bfseries Bold text.}\n\
            \\end{document}\n";

        let cow_profile = SessionProfile {
            clock: ClockProfile::Fixed {
                secs: 946_684_800,
                micros: 0,
            },
            observation: ObservationPolicy::FieldSensitive,
            continuity: ContinuityPolicy::Disabled,
            ..SessionProfile::default()
        };
        let session_cached = Session::new(&format, &cow_dir, cow_profile.clone()).expect("cached session");
        let mut session_uncached =
            Session::new(&format, &cow_dir, cow_profile).expect("uncached session");
        session_uncached.disable_pdf_resource_cache_for_test();

        let run_mem = |session: &Session, tex: &str| {
            let req = CompileRequest {
                source: SourceInput::Memory {
                    logical_path: "main.tex".into(),
                    bytes: tex.as_bytes().to_vec(),
                },
                job_name: Some("main".into()),
            };
            let mut attempt = session.start(req).expect("start");
            let st = attempt.try_run().expect("run");
            assert!(!st.exit_failure, "expected clean compile");
            let artifacts = attempt.vm.host.attempt_layer_mut().expect("layer").artifact_bytes();
            let term = terminal(&attempt);
            attempt.discard();
            (artifacts, term)
        };

        // Prime session cache with attempt 1.
        let (u1, tu1) = run_mem(&session_uncached, base_doc);
        let (c1, tc1) = run_mem(&session_cached, base_doc);
        assert_eq!(c1, u1, "priming PDF/log/aux mismatch");
        assert_eq!(tc1, tu1, "priming terminal mismatch");

        // Attempt 2: hits shared default map, then mutates via `\pdfmapline`
        // (both `-cmr10` which is already `in_use` and `=cmbx10` which is unused).
        let (u2, tu2) = run_mem(&session_uncached, mutate_doc);
        let (c2, tc2) = run_mem(&session_cached, mutate_doc);
        assert_eq!(c2, u2, "CoW map mutation PDF/log/aux mismatch");
        assert_eq!(tc2, tu2, "CoW map mutation terminal mismatch");
        let log2 = c2
            .iter()
            .find(|(name, _)| name == "main.log")
            .map(|(_, bytes)| String::from_utf8_lossy(bytes).into_owned())
            .expect("main.log");
        assert!(
            log2.contains("has been used, replace/delete not allowed"),
            "expected in_use refusal warning after shared map lookup: {log2}"
        );

        // Attempt 3: clean run with `cmbx10` must NOT see attempt 2's `=cmbx10` mutation.
        let bold_doc = "\\documentclass{article}\n\\begin{document}\n{\\bfseries Pristine bold.}\n\\end{document}\n";
        let (u3, tu3) = run_mem(&session_uncached, bold_doc);
        let (c3, tc3) = run_mem(&session_cached, bold_doc);
        assert_eq!(c3, u3, "shared default map leaked mutation across attempts");
        assert_eq!(tc3, tu3, "post-mutation terminal mismatch");
        let (map_hits, face_hits, _) = session_cached.pdf_resource_cache_hits_for_test();
        assert!(map_hits >= 2, "expected default map cache hits, got {map_hits}");
        assert!(face_hits >= 1, "expected font face cache hits, got {face_hits}");

        // Content-addressed invalidation: drop a modified local `pdftex.map` into `cow_dir`
        // that rebinds `cmr10` to `cmbx10.pfb`. Fresh read + new SHA-256 must miss the
        // cached map and produce the updated PDF matching the uncached session.
        std::fs::write(cow_dir.join("pdftex.map"), b"cmr10 CMBX10 <cmbx10.pfb\n")
            .expect("write local pdftex.map");
        let (u4, tu4) = run_mem(&session_uncached, base_doc);
        let (c4, tc4) = run_mem(&session_cached, base_doc);
        assert_eq!(c4, u4, "modified local pdftex.map must invalidate cached map");
        assert_eq!(tc4, tu4, "modified local pdftex.map terminal mismatch");
        assert_ne!(c4, c1, "modified local pdftex.map should visibly change emitted PDF");
        std::fs::remove_file(cow_dir.join("pdftex.map")).expect("remove local pdftex.map");
    }

    // 2. Real warm early-body edit on 02010 (or article fallback): verify cache hits,
    //    exact preview PDF, exact changed RGBA pixels, and exact durable commit vs oracle.
    let fixture_02010 = Path::new(FIXTURE_02010_DIR);
    let use_02010 =
        fixture_02010.join("main.tex").is_file() && fixture_02010.join("main.aux").is_file();
    let (template_dir, original_source, target_page, expected_pages, vp) = if use_02010 {
        let tpl = root.join("tpl-02010");
        std::fs::create_dir_all(&tpl).expect("tpl dir");
        for name in ["main.tex", "main.aux"] {
            std::fs::copy(fixture_02010.join(name), tpl.join(name)).expect("copy 02010");
        }
        let src = std::fs::read_to_string(tpl.join("main.tex")).expect("read 02010");
        (
            tpl,
            src,
            ShippedPageTarget::new(2).unwrap(),
            27i32,
            PixelViewport {
                x: 150,
                y: 700,
                width: 900,
                height: 600,
            },
        )
    } else {
        let tpl = build_article_template(&format, &root);
        (
            tpl,
            ARTICLE_SOURCE.to_string(),
            ShippedPageTarget::new(2).unwrap(),
            3i32,
            PixelViewport {
                x: 180,
                y: 260,
                width: 900,
                height: 600,
            },
        )
    };

    let build_arm = |name: &str, disable_cache: bool| {
        let run_dir = root.join(name);
        copy_tree_preserving(&template_dir, &run_dir);
        let mut session = Session::new(&format, &run_dir, continuity_profile()).expect("session");
        if disable_cache {
            session.disable_pdf_resource_cache_for_test();
        }
        let mut p0 = session.start(disk_request()).expect("p0 start");
        let run_token = p0.run_token().expect("run token").clone();
        let mut pool = SnapshotRetention::new(NonZeroUsize::new(4).unwrap());
        match p0
            .try_run_until(SnapshotBoundary::EndPreamble)
            .expect("EndPreamble")
        {
            RunUntil::Paused(st) => assert_eq!(st.pages, 0),
            RunUntil::Finished(st) => panic!("finished before EndPreamble: {st:?}"),
        }
        let _ = retain_paused(&mut pool, &session, &mut p0);
        let st = p0.try_continue().expect("finish p0");
        assert!(!st.exit_failure && st.pages == expected_pages);
        assert_eq!(p0.commit().expect("commit p0").continuity_head, Some(1));
        (run_dir, session, run_token, pool)
    };

    let (dir_u, sess_u, tok_u, pool_u) = build_arm("arm-uncached", true);
    let (dir_c, sess_c, tok_c, pool_c) = build_arm("arm-cached", false);
    let req = PreviewRasterRequest::viewport(150, vp);
    let mut backend = match resolve_worker_binary() {
        Some(worker) => PreviewRasterBackend::WarmWorker(
            WarmPopplerPreviewRasterizer::start(&worker, PreviewRasterLimits::default())
                .expect("start warm worker"),
        ),
        None => PreviewRasterBackend::SingleShot(PopplerPreviewRasterizer::new()),
    };

    let mut prev_rgba: Option<Vec<u8>> = None;
    for iter in 1..=2usize {
        let edited = if use_02010 {
            edit_source_line(&original_source, 223, "Bergman", &format!("Bergm{iter:02}"))
        } else {
            original_source.replace(
                ORIGINAL_MARKER,
                EDITED_MARKERS[iter - 1],
            )
        };
        std::fs::write(dir_u.join("main.tex"), &edited).expect("write u");
        std::fs::write(dir_c.join("main.tex"), &edited).expect("write c");
        sess_u.request_source_revision(&disk_request()).expect("req u");
        sess_c.request_source_revision(&disk_request()).expect("req c");

        let mut ru = preview_page_from_retention(
            &pool_u,
            &sess_u,
            &tok_u,
            EditedInput::Disk,
            target_page,
            &mut backend,
            req,
        )
        .expect("u preview");
        let mut rc = preview_page_from_retention(
            &pool_c,
            &sess_c,
            &tok_c,
            EditedInput::Disk,
            target_page,
            &mut backend,
            req,
        )
        .expect("c preview");

        assert_eq!(ru.selected_captured_pages, 0);
        assert_eq!(rc.selected_captured_pages, 0);
        assert_eq!(rc.preview.bytes, ru.preview.bytes, "iter {iter}: preview PDF bytes diverged");
        assert_eq!(rc.raster.rgba, ru.raster.rgba, "iter {iter}: preview RGBA diverged");
        if let Some(prev) = &prev_rgba {
            assert_ne!(&rc.raster.rgba, prev, "iter {iter}: expected actual changed viewport pixels");
        }
        prev_rgba = Some(rc.raster.rgba.clone());

        let stu = ru.owner.try_continue().expect("finish u");
        assert!(!stu.exit_failure && stu.pages == expected_pages);
        let com_u = ru.owner.commit().expect("commit u");
        assert_eq!(com_u.continuity_head, Some((iter + 1) as u64));

        let stc = rc.owner.try_continue().expect("finish c");
        assert!(!stc.exit_failure && stc.pages == expected_pages);
        let term_c = terminal(&rc.owner);
        let com_c = rc.owner.commit().expect("commit c");
        assert_eq!(com_c.continuity_head, Some((iter + 1) as u64));

        if iter == 2 {
            let oracle = run_clean_oracle(&format, &dir_c, &root, "cached-early-oracle");
            let oracle_rgba = rasterize_oracle_page(
                &oracle.pdf_bytes,
                target_page.get() as usize,
                req,
                &root.join("cached-early-oracle.pdf"),
            );
            assert_eq!(rc.raster.rgba, oracle_rgba.rgba, "cached preview RGBA vs oracle mismatch");
            assert_committed_matches_oracle(&com_c, &term_c, &oracle, "cached early commit");
        }
    }

    let (map_hits, face_hits, subset_hits) = sess_c.pdf_resource_cache_hits_for_test();
    assert!(map_hits >= 2, "expected map hits on early edits, got {map_hits}");
    assert!(face_hits >= 2, "expected face hits on early edits, got {face_hits}");
    assert!(subset_hits >= 1, "expected subset hits on repeated early edits, got {subset_hits}");
    assert_eq!(sess_u.pdf_resource_cache_hits_for_test(), (0, 0, 0));

    if let PreviewRasterBackend::WarmWorker(mut warm) = backend {
        warm.shutdown().expect("shutdown warm worker");
    }
    let _ = std::fs::remove_dir_all(&root);
}

#[cfg(target_os = "linux")]
#[test]
#[ignore]
fn paired_release_early_edit_pdf_resource_cache_perf() {
    let Some(format) = require_format() else {
        return;
    };
    assert!(Path::new(PDFTOPPM).is_file(), "pdftoppm missing at {PDFTOPPM}");
    let fixture_02010 = Path::new(FIXTURE_02010_DIR);
    assert!(
        fixture_02010.join("main.tex").is_file() && fixture_02010.join("main.aux").is_file(),
        "02010 fixture required at {FIXTURE_02010_DIR}"
    );

    let root = scratch("paired-early-edit-pdf-cache-perf");
    let tpl = root.join("template-02010");
    std::fs::create_dir_all(&tpl).expect("tpl dir");
    for name in ["main.tex", "main.aux"] {
        std::fs::copy(fixture_02010.join(name), tpl.join(name)).expect("copy 02010");
    }
    let original_source = std::fs::read_to_string(tpl.join("main.tex")).expect("read 02010");

    struct Arm {
        run_dir: PathBuf,
        session: Session,
        run_token: RunToken,
        pool: SnapshotRetention,
    }

    let build_arm = |name: &str, disable_cache: bool| -> Arm {
        let run_dir = root.join(name);
        copy_tree_preserving(&tpl, &run_dir);
        let mut session = Session::new(&format, &run_dir, continuity_profile()).expect("session");
        if disable_cache {
            session.disable_pdf_resource_cache_for_test();
        }
        let mut p0 = session.start(disk_request()).expect("p0 start");
        let run_token = p0.run_token().expect("run token").clone();
        let mut pool = SnapshotRetention::new(NonZeroUsize::new(4).unwrap());
        match p0
            .try_run_until(SnapshotBoundary::EndPreamble)
            .expect("EndPreamble")
        {
            RunUntil::Paused(st) => assert_eq!(st.pages, 0),
            RunUntil::Finished(st) => panic!("finished before EndPreamble: {st:?}"),
        }
        let _ = retain_paused(&mut pool, &session, &mut p0);
        for &page in &[10i32, 20, 25] {
            match p0
                .try_continue_until(ShippedPageTarget::new(page).unwrap())
                .expect("capture page")
            {
                RunUntil::Paused(st) => assert_eq!(st.pages, page),
                RunUntil::Finished(st) => panic!("finished before page {page}: {st:?}"),
            }
            let _ = retain_paused(&mut pool, &session, &mut p0);
        }
        let st = p0.try_continue().expect("finish p0");
        assert!(!st.exit_failure && st.pages == 27);
        assert_eq!(p0.commit().expect("commit p0").continuity_head, Some(1));
        Arm {
            run_dir,
            session,
            run_token,
            pool,
        }
    };

    let arm_a = build_arm("arm-a-uncached", true);
    let arm_b = build_arm("arm-b-cached", false);

    let target = ShippedPageTarget::new(2).unwrap();
    let vp = PixelViewport {
        x: 150,
        y: 700,
        width: 900,
        height: 600,
    };
    let req = PreviewRasterRequest::viewport(150, vp);
    let worker = resolve_worker_binary().expect("warm Poppler worker required");
    let mut backend = PreviewRasterBackend::WarmWorker(
        WarmPopplerPreviewRasterizer::start(&worker, PreviewRasterLimits::default())
            .expect("start warm worker"),
    );

    let ms = |ns: u128| ns as f64 / 1_000_000.0;
    let msi = |ns: i128| ns as f64 / 1_000_000.0;
    let median_i128 = |values: &[i128]| -> i128 {
        let mut s = values.to_vec();
        s.sort_unstable();
        s[s.len() / 2]
    };

    println!(
        "SCOPE=PAIRED_EARLY_EDIT_02010_P2_PDF_RESOURCE_CACHE BACKEND=warm_worker TARGET_PAGE=2\n\
         pair\trole\torder\ta_sel_ms\tb_sel_ms\ta_inst_ms\tb_inst_ms\ta_cont_ms\tb_cont_ms\ta_exp_ms\tb_exp_ms\ta_rast_ms\tb_rast_ms\ta_vp_ms\tb_vp_ms\tvp_save_ms\ta_tail_ms\tb_tail_ms\tpx_diff"
    );

    let mut a_sel = Vec::new();
    let mut b_sel = Vec::new();
    let mut a_inst = Vec::new();
    let mut b_inst = Vec::new();
    let mut a_cont = Vec::new();
    let mut b_cont = Vec::new();
    let mut a_exp = Vec::new();
    let mut b_exp = Vec::new();
    let mut a_rast = Vec::new();
    let mut b_rast = Vec::new();
    let mut a_vp = Vec::new();
    let mut b_vp = Vec::new();
    let mut s_vp = Vec::new();
    let mut a_tail = Vec::new();
    let mut b_tail = Vec::new();
    let mut prev_rgba: Option<Vec<u8>> = None;

    // 2 warmup + 7 measured pairs; balanced alternating order.
    for pair in 1..=9usize {
        let measured = pair >= 3;
        let role = if measured { "measured" } else { "warmup" };
        let a_first = pair % 2 == 1;
        let order = if a_first { "A_then_B" } else { "B_then_A" };
        let expected_head = (pair + 1) as u64;
        let edited = edit_source_line(
            &original_source,
            223,
            "Bergman",
            &format!("Bergm{pair:02}"),
        );

        let run_one = |arm: &Arm, backend: &mut PreviewRasterBackend| {
            let t_vp = Instant::now();
            std::fs::write(arm.run_dir.join("main.tex"), &edited).expect("write edit");
            arm.session
                .request_source_revision(&disk_request())
                .expect("req rev");
            let mut res = preview_page_from_retention(
                &arm.pool,
                &arm.session,
                &arm.run_token,
                EditedInput::Disk,
                target,
                backend,
                req,
            )
            .expect("early preview");
            let vp_ns = t_vp.elapsed().as_nanos();
            assert_eq!(res.selected_captured_pages, 0);

            // Separate tail continuation + durable commit timing.
            let t_tail = Instant::now();
            let st = res.owner.try_continue().expect("finish");
            assert!(!st.exit_failure && st.pages == 27);
            let term = terminal(&res.owner);
            let committed = res.owner.commit().expect("commit");
            let tail_ns = t_tail.elapsed().as_nanos();
            assert_eq!(committed.continuity_head, Some(expected_head));

            (
                res.timings.select.as_nanos(),
                res.timings.instantiate.as_nanos(),
                res.timings.continue_to_page.as_nanos(),
                res.timings.export.as_nanos(),
                res.timings.raster.as_nanos(),
                vp_ns,
                tail_ns,
                res.preview.bytes,
                res.raster.rgba,
                committed,
                term,
            )
        };

        let (ra, rb) = if a_first {
            let ra = run_one(&arm_a, &mut backend);
            let rb = run_one(&arm_b, &mut backend);
            (ra, rb)
        } else {
            let rb = run_one(&arm_b, &mut backend);
            let ra = run_one(&arm_a, &mut backend);
            (ra, rb)
        };

        assert_eq!(ra.7, rb.7, "pair {pair}: preview PDF bytes diverged");
        assert_eq!(ra.8, rb.8, "pair {pair}: viewport RGBA diverged");
        let px_diff = prev_rgba.as_ref().map(|p| p != &rb.8).unwrap_or(true);
        assert!(px_diff, "pair {pair}: viewport pixels must actually change");
        prev_rgba = Some(rb.8.clone());

        if pair == 9 {
            let oracle = run_clean_oracle(&format, &arm_b.run_dir, &root, "final-pair-oracle");
            let oracle_rgba = rasterize_oracle_page(
                &oracle.pdf_bytes,
                target.get() as usize,
                req,
                &root.join("final-pair-oracle.pdf"),
            );
            assert_eq!(rb.8, oracle_rgba.rgba, "final pair RGBA vs clean oracle mismatch");
            assert_committed_matches_oracle(&rb.9, &rb.10, &oracle, "final pair B commit");
        }

        let save_ns = ra.5 as i128 - rb.5 as i128;
        println!(
            "{pair}\t{role}\t{order}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{:+.3}\t{:.3}\t{:.3}\t{px_diff}",
            ms(ra.0),
            ms(rb.0),
            ms(ra.1),
            ms(rb.1),
            ms(ra.2),
            ms(rb.2),
            ms(ra.3),
            ms(rb.3),
            ms(ra.4),
            ms(rb.4),
            ms(ra.5),
            ms(rb.5),
            msi(save_ns),
            ms(ra.6),
            ms(rb.6),
        );

        if measured {
            a_sel.push(ra.0);
            b_sel.push(rb.0);
            a_inst.push(ra.1);
            b_inst.push(rb.1);
            a_cont.push(ra.2);
            b_cont.push(rb.2);
            a_exp.push(ra.3);
            b_exp.push(rb.3);
            a_rast.push(ra.4);
            b_rast.push(rb.4);
            a_vp.push(ra.5);
            b_vp.push(rb.5);
            s_vp.push(save_ns);
            a_tail.push(ra.6);
            b_tail.push(rb.6);
        }
    }

    let (map_hits, face_hits, subset_hits) = arm_b.session.pdf_resource_cache_hits_for_test();
    assert_eq!(arm_a.session.pdf_resource_cache_hits_for_test(), (0, 0, 0));
    println!(
        "SUMMARY (n=7, 02010 early-body p2 edit from EndPreamble): \
         select A={:.3}ms B={:.3}ms | instantiate A={:.3}ms B={:.3}ms | \
         continue A={:.3}ms B={:.3}ms | export A={:.3}ms B={:.3}ms | \
         raster A={:.3}ms B={:.3}ms | edit_to_viewport A={:.3}ms B={:.3}ms paired_save={:+.3}ms | \
         tail_commit A={:.3}ms B={:.3}ms | cache_hits(map={map_hits},face={face_hits},subset={subset_hits})",
        ms(median_u128(&a_sel)),
        ms(median_u128(&b_sel)),
        ms(median_u128(&a_inst)),
        ms(median_u128(&b_inst)),
        ms(median_u128(&a_cont)),
        ms(median_u128(&b_cont)),
        ms(median_u128(&a_exp)),
        ms(median_u128(&b_exp)),
        ms(median_u128(&a_rast)),
        ms(median_u128(&b_rast)),
        ms(median_u128(&a_vp)),
        ms(median_u128(&b_vp)),
        msi(median_i128(&s_vp)),
        ms(median_u128(&a_tail)),
        ms(median_u128(&b_tail)),
    );

    if let PreviewRasterBackend::WarmWorker(mut warm) = backend {
        warm.shutdown().expect("shutdown warm worker");
    }
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn session_compression_and_png_cache_edit_invalidation_and_exact_parity() {
    use std::io::Write;

    let Some(format) = require_format() else {
        return;
    };
    let root = scratch("pdf-compression-png-cache");
    std::fs::create_dir_all(&root).expect("root dir");

    let push_chunk = |out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]| {
        out.extend_from_slice(&(data.len() as u32).to_be_bytes());
        out.extend_from_slice(kind);
        out.extend_from_slice(data);
        let mut crc = flate2::Crc::new();
        crc.update(kind);
        crc.update(data);
        out.extend_from_slice(&crc.sum().to_be_bytes());
    };
    let make_rgba_png = |w: u32, h: u32, seed: u8| -> Vec<u8> {
        let mut raw = Vec::new();
        for y in 0..h {
            raw.push(0); // filter None
            for x in 0..w {
                raw.push(((x as u8).wrapping_mul(7)).wrapping_add(seed));
                raw.push(((y as u8).wrapping_mul(11)).wrapping_add(seed));
                raw.push(((x ^ y) as u8).wrapping_add(seed));
                raw.push(if (x + y) % 2 == 0 { 255 } else { 128 });
            }
        }
        let mut enc = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
        enc.write_all(&raw).unwrap();
        let idat = enc.finish().unwrap();
        let mut png = vec![137, 80, 78, 71, 13, 10, 26, 10];
        let mut ihdr = Vec::new();
        ihdr.extend_from_slice(&w.to_be_bytes());
        ihdr.extend_from_slice(&h.to_be_bytes());
        ihdr.extend_from_slice(&[8, 6, 0, 0, 0]); // 8-bit RGBA (non-copy + SMask)
        push_chunk(&mut png, b"IHDR", &ihdr);
        push_chunk(&mut png, b"IDAT", &idat);
        push_chunk(&mut png, b"IEND", &[]);
        png
    };
    let make_indexed_png = |w: u32, h: u32| -> Vec<u8> {
        let mut raw = Vec::new();
        for y in 0..h {
            raw.push(0);
            for x in 0..w {
                raw.push(((x + y) & 3) as u8);
            }
        }
        let mut enc = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
        enc.write_all(&raw).unwrap();
        let idat = enc.finish().unwrap();
        let mut png = vec![137, 80, 78, 71, 13, 10, 26, 10];
        let mut ihdr = Vec::new();
        ihdr.extend_from_slice(&w.to_be_bytes());
        ihdr.extend_from_slice(&h.to_be_bytes());
        ihdr.extend_from_slice(&[8, 3, 0, 0, 0]); // 8-bit Indexed (non-copy + palette object)
        push_chunk(&mut png, b"IHDR", &ihdr);
        let plte = [255, 0, 0, 0, 255, 0, 0, 0, 255, 200, 200, 0];
        push_chunk(&mut png, b"PLTE", &plte);
        push_chunk(&mut png, b"IDAT", &idat);
        push_chunk(&mut png, b"IEND", &[]);
        png
    };

    // Make the RGBA image large enough (>2048B decoded) to exercise async
    // `PdfWorkPool` capture on pass 1 and cached reuse on pass 2.
    std::fs::write(root.join("alpha.png"), make_rgba_png(48, 48, 13)).expect("write alpha.png");
    std::fs::write(root.join("pal.png"), make_indexed_png(32, 32)).expect("write pal.png");

    let profile = SessionProfile {
        clock: ClockProfile::Fixed {
            secs: 946_684_800,
            micros: 0,
        },
        observation: ObservationPolicy::FieldSensitive,
        continuity: ContinuityPolicy::Disabled,
        ..SessionProfile::default()
    };
    let session_cached = Session::new(&format, &root, profile.clone()).expect("cached session");
    let mut session_uncached =
        Session::new(&format, &root, profile.clone()).expect("uncached session");
    session_uncached.disable_pdf_resource_cache_for_test();

    let run_mem = |session: &Session, tex: &str| {
        let req = CompileRequest {
            source: SourceInput::Memory {
                logical_path: "main.tex".into(),
                bytes: tex.as_bytes().to_vec(),
            },
            job_name: Some("main".into()),
        };
        let mut attempt = session.start(req).expect("start");
        let st = attempt.try_run().expect("run");
        assert!(
            !st.exit_failure,
            "expected clean compile: {}",
            String::from_utf8_lossy(&terminal(&attempt))
        );
        let artifacts = attempt.vm.host.attempt_layer_mut().expect("layer").artifact_bytes();
        let term = terminal(&attempt);
        attempt.discard();
        (artifacts, term)
    };

    let doc = |rev: &str, level: i32| {
        format!(
            "\\documentclass{{article}}\n\
             \\begin{{document}}\n\
             \\pdfcompresslevel={level}\n\
             Revision {rev}. \\pdfximage width 2in {{alpha.png}}\\pdfrefximage\\pdflastximage\n\
             \\pdfximage width 1in {{pal.png}}\\pdfrefximage\\pdflastximage\n\
             \\end{{document}}\n"
        )
    };

    // Pass 1: primes deflate & PNG caches; exact parity vs uncached.
    let (u1, tu1) = run_mem(&session_uncached, &doc("one", 9));
    let (c1, tc1) = run_mem(&session_cached, &doc("one", 9));
    assert_eq!(c1, u1, "pass 1 PDF/log/aux mismatch");
    assert_eq!(tc1, tu1, "pass 1 terminal mismatch");
    let (_, _, def_bytes1, png_bytes1) = session_cached.compression_cache_stats_for_test();
    assert!(def_bytes1 > 0 && def_bytes1 <= crate::pdf::font::MAX_CACHED_DEFLATE_BYTES);
    assert!(png_bytes1 > 0 && png_bytes1 <= crate::pdf::font::MAX_CACHED_PNG_BYTES);

    // Pass 2: edit TeX body, keep both PNGs unchanged -> hits deflate + both PNG entries.
    let (u2, tu2) = run_mem(&session_uncached, &doc("two", 9));
    let (c2, tc2) = run_mem(&session_cached, &doc("two", 9));
    assert_eq!(c2, u2, "pass 2 cached PDF/log/aux mismatch");
    assert_eq!(tc2, tu2, "pass 2 terminal mismatch");
    let (def_hits2, png_hits2, _, _) = session_cached.compression_cache_stats_for_test();
    assert!(def_hits2 > 0, "expected deflate cache hits on pass 2, got {def_hits2}");
    assert_eq!(png_hits2, 2, "expected both RGBA and indexed PNGs to hit cache");

    // Pass 3: edit `alpha.png` on disk -> fresh read invalidates ONLY `alpha.png`.
    std::fs::write(root.join("alpha.png"), make_rgba_png(48, 48, 99)).expect("update alpha.png");
    let (u3, tu3) = run_mem(&session_uncached, &doc("two", 9));
    let (c3, tc3) = run_mem(&session_cached, &doc("two", 9));
    assert_eq!(c3, u3, "pass 3 edited PNG must match uncached byte-for-byte");
    assert_eq!(tc3, tu3, "pass 3 terminal mismatch");
    assert_ne!(c3, c2, "edited PNG must visibly change PDF bytes");
    let (_, png_hits3, _, _) = session_cached.compression_cache_stats_for_test();
    assert_eq!(
        png_hits3,
        png_hits2 + 1,
        "edited alpha.png must miss while unchanged pal.png still hits"
    );

    // Pass 4: changing `\pdfcompresslevel=0` must miss level-9 cached streams and PNGs.
    let (u4, tu4) = run_mem(&session_uncached, &doc("two", 0));
    let (c4, tc4) = run_mem(&session_cached, &doc("two", 0));
    assert_eq!(c4, u4, "pass 4 compress_level=0 must match uncached byte-for-byte");
    assert_eq!(tc4, tu4, "pass 4 terminal mismatch");
    assert_ne!(c4, c3, "compress_level=0 must produce different PDF bytes than level 9");
    let (_, png_hits4, def_bytes4, png_bytes4) = session_cached.compression_cache_stats_for_test();
    assert_eq!(png_hits4, png_hits3, "compress_level=0 must miss level-9 PNG entries");
    assert!(def_bytes4 <= crate::pdf::font::MAX_CACHED_DEFLATE_BYTES);
    assert!(png_bytes4 <= crate::pdf::font::MAX_CACHED_PNG_BYTES);

    // Separate Session (separate job) starts completely empty: zero cross-job state.
    let other_job = Session::new(&format, &root, profile).expect("other job session");
    assert_eq!(other_job.compression_cache_stats_for_test(), (0, 0, 0, 0));
    assert_eq!(session_uncached.compression_cache_stats_for_test(), (0, 0, 0, 0));

    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn session_shared_compression_cache_isolates_per_session_maps_faces_and_subsets() {
    use std::io::Write;

    let Some(format) = require_format() else {
        return;
    };
    let root = scratch("pdf-compression-split-per-session");
    std::fs::create_dir_all(&root).expect("root dir");

    let push_chunk = |out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]| {
        out.extend_from_slice(&(data.len() as u32).to_be_bytes());
        out.extend_from_slice(kind);
        out.extend_from_slice(data);
        let mut crc = flate2::Crc::new();
        crc.update(kind);
        crc.update(data);
        out.extend_from_slice(&crc.sum().to_be_bytes());
    };
    let make_rgba_png = |w: u32, h: u32| -> Vec<u8> {
        let mut raw = Vec::new();
        for y in 0..h {
            raw.push(0);
            for x in 0..w {
                raw.push(((x * 5) & 0xff) as u8);
                raw.push(((y * 9) & 0xff) as u8);
                raw.push(((x ^ y) & 0xff) as u8);
                raw.push(192);
            }
        }
        let mut enc = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::fast());
        enc.write_all(&raw).unwrap();
        let idat = enc.finish().unwrap();
        let mut png = vec![137, 80, 78, 71, 13, 10, 26, 10];
        let mut ihdr = Vec::new();
        ihdr.extend_from_slice(&w.to_be_bytes());
        ihdr.extend_from_slice(&h.to_be_bytes());
        ihdr.extend_from_slice(&[8, 6, 0, 0, 0]);
        push_chunk(&mut png, b"IHDR", &ihdr);
        push_chunk(&mut png, b"IDAT", &idat);
        push_chunk(&mut png, b"IEND", &[]);
        png
    };
    // Oversized uncompressed payload (2500x2500x3 = 18.75 MiB > 16 MiB cap)
    // compresses tiny on disk (solid RGB + alpha) so the test stays fast while
    // exercising the pre-admission size gate when `\pdfcompresslevel=0`.
    let make_oversized_rgba_png = |w: u32, h: u32| -> Vec<u8> {
        let row = vec![0u8; 1 + (w as usize) * 4];
        let mut enc = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::fast());
        for _ in 0..h {
            enc.write_all(&row).unwrap();
        }
        let idat = enc.finish().unwrap();
        let mut png = vec![137, 80, 78, 71, 13, 10, 26, 10];
        let mut ihdr = Vec::new();
        ihdr.extend_from_slice(&w.to_be_bytes());
        ihdr.extend_from_slice(&h.to_be_bytes());
        ihdr.extend_from_slice(&[8, 6, 0, 0, 0]);
        push_chunk(&mut png, b"IHDR", &ihdr);
        push_chunk(&mut png, b"IDAT", &idat);
        push_chunk(&mut png, b"IEND", &[]);
        png
    };
    std::fs::write(root.join("small.png"), make_rgba_png(40, 40)).expect("write small.png");
    std::fs::write(root.join("huge.png"), make_oversized_rgba_png(2500, 2500))
        .expect("write huge.png");

    let profile = SessionProfile {
        clock: ClockProfile::Fixed {
            secs: 946_684_800,
            micros: 0,
        },
        observation: ObservationPolicy::FieldSensitive,
        continuity: ContinuityPolicy::Disabled,
        ..SessionProfile::default()
    };
    let shared_compression = crate::pdf::font::PdfCompressionCache::new_handle();
    let session_a = Session::new_with_compression_cache(
        &format,
        &root,
        profile.clone(),
        std::sync::Arc::clone(&shared_compression),
    )
    .expect("session_a");
    let mut session_uncached =
        Session::new(&format, &root, profile.clone()).expect("uncached session");
    session_uncached.disable_pdf_resource_cache_for_test();

    let run_mem = |session: &Session, tex: &str| {
        let req = CompileRequest {
            source: SourceInput::Memory {
                logical_path: "main.tex".into(),
                bytes: tex.as_bytes().to_vec(),
            },
            job_name: Some("main".into()),
        };
        let mut attempt = session.start(req).expect("start");
        let st = attempt.try_run().expect("run");
        assert!(
            !st.exit_failure,
            "expected clean compile: {}",
            String::from_utf8_lossy(&terminal(&attempt))
        );
        let artifacts = attempt.vm.host.attempt_layer_mut().expect("layer").artifact_bytes();
        let term = terminal(&attempt);
        attempt.discard();
        (artifacts, term)
    };

    let doc = |rev: &str| {
        format!(
            "\\documentclass{{article}}\n\
             \\begin{{document}}\n\
             \\pdfcompresslevel=9\n\
             Rev {rev}. \\pdfximage width 1in {{small.png}}\\pdfrefximage\\pdflastximage\n\
             \\pdfximage width 1in {{small.png}}\\pdfrefximage\\pdflastximage\n\
             \\end{{document}}\n"
        )
    };

    // Pass 1 on session_a primes per-session maps/faces/subsets AND shared compression/PNG cache.
    let (u1, tu1) = run_mem(&session_uncached, &doc("ab"));
    let (a1, ta1) = run_mem(&session_a, &doc("ab"));
    assert_eq!(a1, u1);
    assert_eq!(ta1, tu1);
    assert_eq!(session_a.pdf_resource_cache_hits_for_test(), (0, 0, 0));

    // Pass 2 on the SAME session_a (same glyph set, different text) still hits
    // per-session map/face/subset caches as before.
    let _ = run_mem(&session_a, &doc("ba"));
    let (map_hits_a, face_hits_a, subset_hits_a) = session_a.pdf_resource_cache_hits_for_test();
    assert!(
        map_hits_a > 0 && face_hits_a > 0 && subset_hits_a > 0,
        "within-session map/face/subset caching should remain active: ({map_hits_a}, {face_hits_a}, {subset_hits_a})"
    );
    let (def_hits_before, png_hits_before, _, _) = session_a.compression_cache_stats_for_test();

    // Fresh rebuild creates a new Session sharing ONLY `shared_compression`.
    drop(session_a);
    let session_b = Session::new_with_compression_cache(
        &format,
        &root,
        profile.clone(),
        std::sync::Arc::clone(&shared_compression),
    )
    .expect("session_b");
    let (u3, tu3) = run_mem(&session_uncached, &doc("b1"));
    let (b1, tb1) = run_mem(&session_b, &doc("b1"));
    assert_eq!(b1, u3, "rebuilt session must match uncached byte-for-byte");
    assert_eq!(tb1, tu3);
    assert_eq!(
        session_b.pdf_resource_cache_hits_for_test(),
        (0, 0, 0),
        "maps, faces, and subsets must stay per-session across fresh rebuilds"
    );
    let (def_hits_after, png_hits_after, def_bytes, png_bytes) =
        session_b.compression_cache_stats_for_test();
    assert!(
        def_hits_after > def_hits_before,
        "shared compression cache must hit across fresh rebuilds"
    );
    assert_eq!(
        png_hits_after,
        png_hits_before + 2,
        "both references to small.png must hit shared PNG cache across rebuild"
    );
    assert!(def_bytes <= crate::pdf::font::MAX_CACHED_DEFLATE_BYTES);
    assert!(png_bytes <= crate::pdf::font::MAX_CACHED_PNG_BYTES);

    // Pre-admission rejection for oversized uncompressed PNG (> 16 MiB cap).
    let fresh_compression = crate::pdf::font::PdfCompressionCache::new_handle();
    let session_huge = Session::new_with_compression_cache(
        &format,
        &root,
        profile,
        fresh_compression,
    )
    .expect("session_huge");
    let huge_doc = "\\documentclass{article}\n\
                    \\begin{document}\n\
                    \\pdfcompresslevel=0\n\
                    \\pdfximage width 1in {huge.png}\\pdfrefximage\\pdflastximage\n\
                    \\end{document}\n";
    let (uh, tuh) = run_mem(&session_uncached, huge_doc);
    let (ch, tch) = run_mem(&session_huge, huge_doc);
    assert_eq!(ch, uh, "oversized PNG must match uncached byte-for-byte");
    assert_eq!(tch, tuh);
    let (_, huge_png_hits, _, huge_png_bytes) = session_huge.compression_cache_stats_for_test();
    assert_eq!(huge_png_hits, 0);
    assert_eq!(
        huge_png_bytes, 0,
        "oversized (>16 MiB) PNG must be rejected before admission"
    );

    let _ = std::fs::remove_dir_all(&root);
}
