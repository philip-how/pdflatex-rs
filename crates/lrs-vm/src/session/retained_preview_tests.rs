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
    CandidateRejection, RetainOutcome, RetentionId, SelectionFailureKind, SelectionOutcome,
    SnapshotRetention,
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
    owner: &CompileAttempt,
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
    let id_p0 = retain_paused(&mut pool, &session, &p0);

    match p0
        .try_continue_until(ShippedPageTarget::new(1).unwrap())
        .expect("pause page 1")
    {
        RunUntil::Paused(status) => assert_eq!(status.pages, 1),
        RunUntil::Finished(status) => panic!("finished before page 1: {status:?}"),
    }
    let id_p1 = retain_paused(&mut pool, &session, &p0);

    match p0
        .try_continue_until(ShippedPageTarget::new(2).unwrap())
        .expect("pause page 2")
    {
        RunUntil::Paused(status) => assert_eq!(status.pages, 2),
        RunUntil::Finished(status) => panic!("finished before page 2: {status:?}"),
    }
    let id_p2 = retain_paused(&mut pool, &session, &p0);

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
    let over_id_p1 = retain_paused(&mut over_pool, &over_session, &over_p0);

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
    let over_id_overshot = retain_paused(&mut over_pool, &over_session, &over_p0);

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

        let retain_one = |pool: &mut SnapshotRetention, owner: &CompileAttempt| {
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
        retain_one(&mut pool, &p0);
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
            retain_one(&mut pool, &p0);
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
