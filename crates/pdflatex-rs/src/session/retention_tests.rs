//! Focused unit tests for the private bounded retention/selection pool.
//!
//! These use the genuine retained format when available.  They exercise the
//! pool boundary, not a public selector or a performance/memory claim.

use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use super::retention::{
    RemoveError, RetainError, RetainOutcome, SelectionFailureKind, SelectionOutcome,
};
use super::snapshot::{
    RunUntil, SessionSnapshot, ShippedPageTarget, SnapshotBoundary, SnapshotError,
};
use super::snapshot_tests::{copy_tree_preserving, format_path, scratch};
use super::*;

const THREE_PAGE: &[u8] = b"\\documentclass{article}\n\\nofiles\n\
\\begin{document}\nPAGE-1 text.\n\\newpage\nPAGE-2 text.\n\\newpage\nPAGE-3 text.\n\
\\end{document}\n";
const FOUR_PAGE: &[u8] = b"\\documentclass{article}\n\\nofiles\n\
\\begin{document}\nPAGE-1 text.\n\\newpage\nPAGE-2 text.\n\\newpage\nPAGE-3 text.\n\
\\newpage\nPAGE-4 text.\n\\end{document}\n";

fn cleanup(dir: &Path) {
    let _ = std::fs::remove_dir_all(dir);
}

fn fixed_profile() -> SessionProfile {
    SessionProfile {
        clock: ClockProfile::Fixed {
            secs: 946_684_800,
            micros: 0,
        },
        ..SessionProfile::default()
    }
}

fn continuity_profile() -> SessionProfile {
    SessionProfile {
        continuity: ContinuityPolicy::Enabled,
        observation: ObservationPolicy::Enabled,
        ..fixed_profile()
    }
}

fn plain_profile() -> SessionProfile {
    fixed_profile()
}

fn open_continuity(format: &Path, dir: &Path) -> Session {
    Session::new(&format.to_path_buf(), dir, continuity_profile()).expect("continuity session")
}

fn disk_request() -> CompileRequest {
    CompileRequest {
        source: SourceInput::Disk {
            path: "main.tex".into(),
        },
        job_name: Some("main".into()),
    }
}

fn memory_request(bytes: &[u8]) -> CompileRequest {
    CompileRequest {
        source: SourceInput::Memory {
            logical_path: "main.tex".into(),
            bytes: bytes.to_vec(),
        },
        job_name: Some("main".into()),
    }
}

fn seeded_run(format: &Path, root: &Path, source: &[u8]) -> PathBuf {
    let baseline = root.join("baseline");
    std::fs::create_dir_all(&baseline).expect("baseline");
    std::fs::write(baseline.join("main.tex"), source).expect("source");
    let session =
        Session::new(&format.to_path_buf(), &baseline, plain_profile()).expect("seed session");
    let mut seed = session.start(disk_request()).expect("seed start");
    seed.try_run().expect("seed run");
    seed.commit().expect("seed commit");
    let run = root.join("run");
    copy_tree_preserving(&baseline, &run);
    run
}

fn pause(owner: &mut CompileAttempt, boundary: SnapshotBoundary) {
    match owner.try_run_until(boundary).expect("pause") {
        RunUntil::Paused(_) => {}
        RunUntil::Finished(status) => panic!("finished before checkpoint: {status:?}"),
    }
}

fn continue_to(owner: &mut CompileAttempt, pages: i32) {
    match owner
        .try_continue_until(ShippedPageTarget::new(pages).expect("positive target"))
        .expect("continue to page")
    {
        RunUntil::Paused(_) => {}
        RunUntil::Finished(status) => panic!("finished before page {pages}: {status:?}"),
    }
}

fn capture(owner: &mut CompileAttempt) -> Arc<SessionSnapshot> {
    Arc::new(owner.snapshot().expect("snapshot"))
}

fn selected(
    outcome: SelectionOutcome,
) -> (
    super::retention::RetentionId,
    super::retention::SelectedCheckpoint,
) {
    match outcome {
        SelectionOutcome::Selected(selected) => (selected.id.clone(), selected),
        SelectionOutcome::NotSelected(failure) => {
            panic!(
                "expected selection, got {:?} with {:?}",
                failure.kind, failure.candidates
            )
        }
    }
}

fn selected_failure(outcome: SelectionOutcome) -> super::retention::SelectionFailure {
    match outcome {
        SelectionOutcome::Selected(selected) => {
            panic!("expected refusal, selected {:?}", selected.id)
        }
        SelectionOutcome::NotSelected(failure) => failure,
    }
}

#[test]
fn retention_ordinary_path_has_no_run_token_or_continuity() {
    let Some(format) = format_path() else {
        eprintln!("skipping retention ordinary: no genuine format");
        return;
    };
    let root = scratch("retention-ordinary-lineage");
    let run = seeded_run(&format, &root, THREE_PAGE);
    let session = Session::new(&format, &run, plain_profile()).expect("ordinary session");
    let mut attempt = session.start(disk_request()).expect("ordinary start");
    assert!(attempt.lineage().is_none());
    assert!(attempt.run_token().is_none());
    pause(&mut attempt, SnapshotBoundary::AfterFirstShipout);
    let snapshot = capture(&mut attempt);
    assert!(snapshot.lineage().is_none());
    assert!(snapshot.run_token().is_none());
    assert!(snapshot.continuity.is_none());
    attempt.try_continue().expect("finish");
    attempt.commit().expect("ordinary commit");
    cleanup(&root);
}

#[test]
fn retention_continuity_runs_are_original_tokens_and_new_start_is_a_new_run() {
    let Some(format) = format_path() else {
        eprintln!("skipping retention lineage: no genuine format");
        return;
    };
    let root = scratch("retention-lineage");
    let run = seeded_run(&format, &root, THREE_PAGE);
    let session = open_continuity(&format, &run);
    let mut first = session.start(disk_request()).expect("first start");
    let first_run = first.run_token().expect("first run").clone();
    assert!(first.lineage().expect("lineage").is_original());
    pause(&mut first, SnapshotBoundary::AfterFirstShipout);
    let snapshot = capture(&mut first);
    assert!(snapshot.run_token().expect("snapshot run").same(&first_run));
    assert!(snapshot.lineage().expect("snapshot lineage").is_original());

    let second = session.start(disk_request()).expect("second start");
    let second_run = second.run_token().expect("second run").clone();
    assert!(!second_run.same(&first_run), "a new start is a new run");
    assert!(second.lineage().expect("second lineage").is_original());
    drop(first);
    drop(second);
    drop(snapshot);
    cleanup(&root);
}

#[test]
fn retention_edited_branch_is_flagged_descendant_and_capture_refuses() {
    let Some(format) = format_path() else {
        eprintln!("skipping retention descendant: no genuine format");
        return;
    };
    let root = scratch("retention-descendant");
    let run = seeded_run(&format, &root, THREE_PAGE);
    let session = open_continuity(&format, &run);
    let mut original = session.start(disk_request()).expect("continuity start");
    let original_run = original.run_token().expect("run").clone();
    pause(&mut original, SnapshotBoundary::AfterFirstShipout);
    let snapshot = capture(&mut original);

    let source = std::fs::read_to_string(run.join("main.tex")).expect("source");
    std::fs::write(
        run.join("main.tex"),
        source.replace("PAGE-3 text.", "PAGE-3 edited."),
    )
    .expect("edit");
    session
        .request_source_revision(&disk_request())
        .expect("request");
    let admission = snapshot
        .admit_main_suffix_edit(&session, EditedInput::Disk)
        .expect("admission");
    let mut branch = snapshot
        .instantiate_edited(admission)
        .expect("edited branch");
    assert!(branch.run_token().expect("branch run").same(&original_run));
    assert!(!branch.lineage().expect("branch lineage").is_original());
    match branch.snapshot() {
        Err(SnapshotError::Unsupported(reason)) => {
            assert!(
                reason.contains("main edit baseline") || reason.contains("continuity"),
                "unexpected capture refusal: {reason}"
            );
        }
        Ok(_) => panic!("edited branch capture must not look like an original checkpoint"),
        Err(other) => panic!("unexpected edited capture error: {other:?}"),
    }
    cleanup(&root);
}

#[test]
fn retention_retains_original_snapshot_and_refuses_ordinary_snapshot() {
    let Some(format) = format_path() else {
        eprintln!("skipping retention retain: no genuine format");
        return;
    };
    let root = scratch("retention-retain");
    let run = seeded_run(&format, &root, THREE_PAGE);

    let ordinary = Session::new(&format, &run, plain_profile()).expect("ordinary session");
    let mut ordinary_attempt = ordinary.start(disk_request()).expect("ordinary start");
    pause(&mut ordinary_attempt, SnapshotBoundary::AfterFirstShipout);
    let ordinary_snapshot = capture(&mut ordinary_attempt);
    let mut pool = super::retention::SnapshotRetention::new(NonZeroUsize::new(2).unwrap());
    assert!(matches!(
        pool.retain(&ordinary, ordinary_snapshot),
        Err(RetainError::ContinuityRequired)
    ));
    assert_eq!(pool.len(), 0);
    ordinary_attempt.try_continue().expect("finish ordinary");

    let session = open_continuity(&format, &run);
    let mut original = session.start(disk_request()).expect("continuity start");
    let run_token = original.run_token().expect("run").clone();
    pause(&mut original, SnapshotBoundary::AfterFirstShipout);
    let snapshot = capture(&mut original);
    let outcome = pool
        .retain(&session, Arc::clone(&snapshot))
        .expect("retain original");
    let id = match outcome {
        RetainOutcome::Retained { id, evicted } => {
            assert!(evicted.is_none());
            id
        }
        RetainOutcome::AlreadyRetained(_) => panic!("fresh retain must not be duplicate"),
    };
    assert_eq!(pool.len(), 1);
    assert!(pool.run_token().expect("pool run").same(&run_token));
    assert!(matches!(
        pool.retain(&session, Arc::clone(&snapshot)),
        Ok(RetainOutcome::AlreadyRetained(existing)) if existing == id
    ));
    assert_eq!(pool.len(), 1);
    cleanup(&root);
}

#[test]
fn retention_capacity_one_evicts_fifo_and_keeps_ids_monotonic() {
    let Some(format) = format_path() else {
        eprintln!("skipping retention eviction: no genuine format");
        return;
    };
    let root = scratch("retention-evict");
    let run = seeded_run(&format, &root, FOUR_PAGE);
    let session = open_continuity(&format, &run);
    let mut owner = session.start(disk_request()).expect("start");
    pause(&mut owner, SnapshotBoundary::AfterFirstShipout);
    let first = capture(&mut owner);
    continue_to(&mut owner, 2);
    let second = capture(&mut owner);

    let mut pool = super::retention::SnapshotRetention::new(NonZeroUsize::new(1).unwrap());
    let first_id = match pool.retain(&session, first).expect("first retain") {
        RetainOutcome::Retained { id, evicted } => {
            assert!(evicted.is_none());
            id
        }
        _ => panic!("unexpected first retain"),
    };
    let second_id = match pool.retain(&session, second).expect("second retain") {
        RetainOutcome::Retained { id, evicted } => {
            assert_eq!(evicted.as_ref(), Some(&first_id));
            id
        }
        _ => panic!("unexpected second retain"),
    };
    assert!(second_id.value() > first_id.value());
    assert_eq!(pool.len(), 1);
    assert_ne!(first_id, second_id);
    owner.try_continue().expect("finish original");
    cleanup(&root);
}

#[test]
fn retention_wrong_session_and_new_run_are_typed() {
    let Some(format) = format_path() else {
        eprintln!("skipping retention affinity: no genuine format");
        return;
    };
    let root = scratch("retention-affinity");
    let run = seeded_run(&format, &root, THREE_PAGE);
    let session = open_continuity(&format, &run);
    let mut owner = session.start(disk_request()).expect("start");
    pause(&mut owner, SnapshotBoundary::AfterFirstShipout);
    let first = capture(&mut owner);
    let mut pool = super::retention::SnapshotRetention::new(NonZeroUsize::new(4).unwrap());
    pool.retain(&session, first).expect("retain first");

    let other = open_continuity(&format, &run);
    let mut other_owner = other.start(disk_request()).expect("other start");
    pause(&mut other_owner, SnapshotBoundary::AfterFirstShipout);
    let other_snapshot = capture(&mut other_owner);
    assert!(matches!(
        pool.retain(&other, other_snapshot),
        Err(RetainError::DifferentSession)
    ));

    let new_run = session.start(disk_request()).expect("new run start");
    let new_run_token = new_run.run_token().expect("new run").clone();
    drop(new_run);
    // A second paused snapshot from the same Session but a new start is a new
    // run; retain must not mix the runs even with identical bytes.
    let mut new_owner = session.start(disk_request()).expect("new run owner");
    pause(&mut new_owner, SnapshotBoundary::AfterFirstShipout);
    let new_snapshot = capture(&mut new_owner);
    assert!(matches!(
        pool.retain(&session, new_snapshot),
        Err(RetainError::DifferentRun)
    ));
    // A new-run token is also not the pool's expected run.
    let failure = selected_failure(pool.select(&session, &new_run_token, EditedInput::Disk));
    assert!(matches!(failure.kind, SelectionFailureKind::WrongRun));

    drop(owner);
    drop(other_owner);
    drop(new_owner);
    cleanup(&root);
}

#[test]
fn retention_cross_pool_ids_and_id_overflow_are_typed() {
    let Some(format) = format_path() else {
        eprintln!("skipping retention ids: no genuine format");
        return;
    };
    let root = scratch("retention-ids");
    let run = seeded_run(&format, &root, FOUR_PAGE);
    let session = open_continuity(&format, &run);
    let mut owner = session.start(disk_request()).expect("start");
    pause(&mut owner, SnapshotBoundary::AfterFirstShipout);
    let first = capture(&mut owner);
    continue_to(&mut owner, 2);
    let second = capture(&mut owner);

    let mut pool = super::retention::SnapshotRetention::new(NonZeroUsize::new(2).unwrap());
    let first_id = match pool.retain(&session, Arc::clone(&first)).expect("first") {
        RetainOutcome::Retained { id, .. } => id,
        _ => panic!("unexpected"),
    };
    let mut other = super::retention::SnapshotRetention::new(NonZeroUsize::new(2).unwrap());
    let other_id = match other.retain(&session, first).expect("other") {
        RetainOutcome::Retained { id, .. } => id,
        _ => panic!("unexpected"),
    };
    assert_ne!(first_id, other_id);
    assert!(matches!(
        other.remove(&first_id),
        Err(RemoveError::WrongPool)
    ));

    pool.set_next_id_for_test(u64::MAX);
    assert!(matches!(
        pool.retain(&session, second),
        Err(RetainError::IdSpaceExhausted)
    ));
    assert_eq!(pool.len(), 1);
    assert_eq!(pool.remove(&first_id).expect("remove own").is_some(), true);
    assert!(pool.remove(&first_id).expect("second remove").is_none());
    cleanup(&root);
}

#[test]
fn retention_clear_resets_affinity_but_keeps_monotonic_ids_and_leases() {
    let Some(format) = format_path() else {
        eprintln!("skipping retention clear: no genuine format");
        return;
    };
    let root = scratch("retention-clear");
    let run = seeded_run(&format, &root, THREE_PAGE);
    let session = open_continuity(&format, &run);
    let mut owner = session.start(disk_request()).expect("start");
    let run_token = owner.run_token().expect("run").clone();
    pause(&mut owner, SnapshotBoundary::AfterFirstShipout);
    let snapshot = capture(&mut owner);
    let fingerprint = snapshot.fingerprint();
    let mut pool = super::retention::SnapshotRetention::new(NonZeroUsize::new(2).unwrap());
    let id = match pool
        .retain(&session, Arc::clone(&snapshot))
        .expect("retain")
    {
        RetainOutcome::Retained { id, .. } => id,
        _ => panic!("unexpected"),
    };

    owner.try_continue().expect("finish original");
    owner.commit().expect("P0 commit");
    let source = std::fs::read_to_string(run.join("main.tex")).expect("source");
    std::fs::write(
        run.join("main.tex"),
        source.replace("PAGE-3 text.", "PAGE-3 edited."),
    )
    .expect("edit");
    session
        .request_source_revision(&disk_request())
        .expect("request");

    let (selected_id, selected) = selected(pool.select(&session, &run_token, EditedInput::Disk));
    assert_eq!(selected_id, id);
    assert_eq!(selected.snapshot.fingerprint(), fingerprint);
    assert!(selected.id.value() == id.value());
    let head_before = session.continuity_head();
    let epoch_before = session.continuity_request_epoch();
    pool.clear();
    assert_eq!(pool.len(), 0);
    assert!(pool.run_token().is_none());
    assert_eq!(session.continuity_head(), head_before);
    assert_eq!(session.continuity_request_epoch(), epoch_before);
    assert!(matches!(
        selected_failure(pool.select(&session, &run_token, EditedInput::Disk)).kind,
        SelectionFailureKind::EmptyPool
    ));
    let mut branch = selected.instantiate().expect("lease survives clear");
    branch.try_continue().expect("continue selected");
    let committed = branch.commit().expect("commit selected");
    assert_eq!(committed.continuity_head, Some(2));
    assert!(run.join("main.pdf").is_file());
    cleanup(&root);
}

#[test]
fn retention_selection_request_and_prefix_refusals_are_typed() {
    let Some(format) = format_path() else {
        eprintln!("skipping retention screen: no genuine format");
        return;
    };
    let root = scratch("retention-screen");
    let run = seeded_run(&format, &root, THREE_PAGE);
    let session = open_continuity(&format, &run);
    let mut owner = session.start(disk_request()).expect("start");
    let run_token = owner.run_token().expect("run").clone();
    pause(&mut owner, SnapshotBoundary::AfterFirstShipout);
    let snapshot = capture(&mut owner);
    let mut pool = super::retention::SnapshotRetention::new(NonZeroUsize::new(2).unwrap());
    pool.retain(&session, snapshot).expect("retain");
    owner.try_continue().expect("finish original");
    owner.commit().expect("P0 commit");

    let source = std::fs::read_to_string(run.join("main.tex")).expect("source");
    std::fs::write(
        run.join("main.tex"),
        source.replace("PAGE-3 text.", "PAGE-3 edited."),
    )
    .expect("end edit");
    let failure = selected_failure(pool.select(&session, &run_token, EditedInput::Disk));
    assert!(matches!(
        failure.kind,
        SelectionFailureKind::RequestNotAdvanced { .. }
    ));

    session
        .request_source_revision(&disk_request())
        .expect("request");
    let source = std::fs::read_to_string(run.join("main.tex")).expect("source");
    std::fs::write(
        run.join("main.tex"),
        source.replace("\\documentclass{article}", "\\documentclass{article}%early"),
    )
    .expect("early edit");
    session
        .request_source_revision(&disk_request())
        .expect("request early edit");
    let failure = selected_failure(pool.select(&session, &run_token, EditedInput::Disk));
    assert!(matches!(
        failure.kind,
        SelectionFailureKind::NoPrefixCompatible { .. }
    ));
    assert!(!failure.candidates.is_empty());

    let failure =
        selected_failure(pool.select(&session, &run_token, EditedInput::Memory(b"memory bytes")));
    assert!(matches!(
        failure.kind,
        SelectionFailureKind::InputMismatch { .. }
    ));
    cleanup(&root);
}

#[test]
fn retention_selection_success_uses_full_admission_and_survives_remove() {
    let Some(format) = format_path() else {
        eprintln!("skipping retention success: no genuine format");
        return;
    };
    let root = scratch("retention-success");
    let run = seeded_run(&format, &root, FOUR_PAGE);
    let session = open_continuity(&format, &run);
    let mut owner = session.start(disk_request()).expect("start");
    let run_token = owner.run_token().expect("run").clone();
    pause(&mut owner, SnapshotBoundary::AfterFirstShipout);
    let early = capture(&mut owner);
    continue_to(&mut owner, 2);
    let late = capture(&mut owner);
    let early_fingerprint = early.fingerprint();
    let late_fingerprint = late.fingerprint();
    let mut pool = super::retention::SnapshotRetention::new(NonZeroUsize::new(2).unwrap());
    let early_id = match pool.retain(&session, Arc::clone(&early)).expect("early") {
        RetainOutcome::Retained { id, .. } => id,
        _ => panic!("unexpected"),
    };
    let late_id = match pool.retain(&session, Arc::clone(&late)).expect("late") {
        RetainOutcome::Retained { id, .. } => id,
        _ => panic!("unexpected"),
    };
    assert!(late_id.value() > early_id.value());
    owner.try_continue().expect("finish original");
    owner.commit().expect("P0 commit");

    let source = std::fs::read_to_string(run.join("main.tex")).expect("source");
    std::fs::write(
        run.join("main.tex"),
        source.replace("PAGE-4 text.", "PAGE-4 edited."),
    )
    .expect("edit");
    session
        .request_source_revision(&disk_request())
        .expect("request");
    let head_before = session.continuity_head();
    let epoch_before = session.continuity_request_epoch();
    let pdf_before = std::fs::read(run.join("main.pdf")).expect("pre-selection pdf");
    let (selected_id, selected) = selected(pool.select(&session, &run_token, EditedInput::Disk));
    assert_eq!(
        session.continuity_head(),
        head_before,
        "selection must not advance head"
    );
    assert_eq!(
        session.continuity_request_epoch(),
        epoch_before,
        "selection must not register a request"
    );
    assert_eq!(
        std::fs::read(run.join("main.pdf")).expect("post-selection pdf"),
        pdf_before,
        "selection must not write"
    );
    assert_eq!(selected_id, late_id, "nearest captured prefix wins");
    assert_eq!(selected.snapshot.fingerprint(), late_fingerprint);
    assert_eq!(early.fingerprint(), early_fingerprint);
    let removed = pool.remove(&late_id).expect("remove selected entry");
    assert!(removed.is_some());
    let mut branch = selected
        .instantiate()
        .expect("selected lease survives remove");
    branch.try_continue().expect("continue branch");
    let committed = branch.commit().expect("commit branch");
    assert_eq!(committed.continuity_head, Some(2));
    assert_eq!(session.continuity_head(), Some(2));
    cleanup(&root);
}

#[test]
fn retention_wrong_session_new_run_and_ordinary_selection_are_typed() {
    let Some(format) = format_path() else {
        eprintln!("skipping retention select identity: no genuine format");
        return;
    };
    let root = scratch("retention-select-identity");
    let run = seeded_run(&format, &root, THREE_PAGE);
    let session = open_continuity(&format, &run);
    let mut owner = session.start(disk_request()).expect("start");
    let run_token = owner.run_token().expect("run").clone();
    pause(&mut owner, SnapshotBoundary::AfterFirstShipout);
    let snapshot = capture(&mut owner);
    let mut pool = super::retention::SnapshotRetention::new(NonZeroUsize::new(2).unwrap());
    pool.retain(&session, snapshot).expect("retain");

    let other = open_continuity(&format, &run);
    let failure = selected_failure(pool.select(&other, &run_token, EditedInput::Disk));
    assert!(matches!(
        failure.kind,
        SelectionFailureKind::NeedsNewSession { .. }
    ));

    let new_owner = session.start(disk_request()).expect("new run");
    let new_token = new_owner.run_token().expect("new token").clone();
    let failure = selected_failure(pool.select(&session, &new_token, EditedInput::Disk));
    assert!(matches!(failure.kind, SelectionFailureKind::WrongRun));

    drop(owner);
    drop(new_owner);
    cleanup(&root);
}

#[test]
fn retention_capacity_is_positive_and_empty_pool_is_typed() {
    let mut pool = super::retention::SnapshotRetention::new(NonZeroUsize::new(1).unwrap());
    assert_eq!(pool.capacity().get(), 1);
    assert!(pool.is_empty());
    assert!(pool.run_token().is_none());
    // Empty selection is exercised with a live Session in
    // `retention_clear_resets_affinity_but_keeps_monotonic_ids_and_leases`.
    assert_eq!(NonZeroUsize::new(0), None);
    pool.clear();
    assert!(pool.is_empty());
}

#[test]
fn retention_selected_lease_survives_capacity_eviction() {
    let Some(format) = format_path() else {
        eprintln!("skipping retention eviction lease: no genuine format");
        return;
    };
    let root = scratch("retention-evict-lease");
    let run = seeded_run(&format, &root, FOUR_PAGE);
    let session = open_continuity(&format, &run);
    let mut owner = session.start(disk_request()).expect("start");
    let run_token = owner.run_token().expect("run").clone();
    pause(&mut owner, SnapshotBoundary::AfterFirstShipout);
    let first = capture(&mut owner);
    continue_to(&mut owner, 2);
    let second = capture(&mut owner);
    let mut pool = super::retention::SnapshotRetention::new(NonZeroUsize::new(1).unwrap());
    let first_id = match pool.retain(&session, first).expect("first retain") {
        RetainOutcome::Retained { id, .. } => id,
        _ => panic!("unexpected"),
    };
    owner.try_continue().expect("finish original");
    owner.commit().expect("P0 commit");
    let source = std::fs::read_to_string(run.join("main.tex")).expect("source");
    std::fs::write(
        run.join("main.tex"),
        source.replace("PAGE-4 text.", "PAGE-4 edited."),
    )
    .expect("edit");
    session
        .request_source_revision(&disk_request())
        .expect("request");
    let (selected_id, selected) = selected(pool.select(&session, &run_token, EditedInput::Disk));
    assert_eq!(selected_id, first_id);
    let head_before = session.continuity_head();
    let epoch_before = session.continuity_request_epoch();
    // A full pool may evict the selected entry; the lease stays strong.
    let second_id = match pool.retain(&session, second).expect("second retain") {
        RetainOutcome::Retained { id, evicted } => {
            assert_eq!(evicted.as_ref(), Some(&first_id));
            id
        }
        _ => panic!("unexpected"),
    };
    assert!(second_id.value() > first_id.value());
    assert_eq!(session.continuity_head(), head_before);
    assert_eq!(session.continuity_request_epoch(), epoch_before);
    let mut branch = selected.instantiate().expect("lease after eviction");
    branch.try_continue().expect("continue after eviction");
    let committed = branch.commit().expect("commit after eviction");
    assert_eq!(committed.continuity_head, Some(2));
    cleanup(&root);
}

#[test]
fn retention_same_bytes_selection_keeps_no_unread_suffix_refusal() {
    let Some(format) = format_path() else {
        eprintln!("skipping retention no-suffix: no genuine format");
        return;
    };
    let root = scratch("retention-no-suffix");
    let run = seeded_run(&format, &root, THREE_PAGE);
    let session = open_continuity(&format, &run);
    let mut owner = session.start(disk_request()).expect("start");
    let run_token = owner.run_token().expect("run").clone();
    pause(&mut owner, SnapshotBoundary::AfterFirstShipout);
    let snapshot = capture(&mut owner);
    let mut pool = super::retention::SnapshotRetention::new(NonZeroUsize::new(2).unwrap());
    pool.retain(&session, snapshot.clone()).expect("retain");
    owner.try_continue().expect("finish original");
    owner.commit().expect("P0 commit");
    session
        .request_source_revision(&disk_request())
        .expect("same-bytes request");
    let direct = snapshot.admit_main_suffix_edit(&session, EditedInput::Disk);
    assert!(matches!(
        direct.err(),
        Some(EditAdmissionError::NoUnreadSuffix)
    ));
    let failure = selected_failure(pool.select(&session, &run_token, EditedInput::Disk));
    assert!(matches!(
        failure.kind,
        SelectionFailureKind::NeedsClean { .. }
    ));
    assert!(failure.candidates.iter().any(|candidate| matches!(
        candidate.rejection,
        super::retention::CandidateRejection::Admission(EditAdmissionError::NoUnreadSuffix)
    )));
    cleanup(&root);
}

#[test]
fn retention_request_digest_mismatch_is_not_an_epoch_advice() {
    let Some(format) = format_path() else {
        eprintln!("skipping retention request digest: no genuine format");
        return;
    };
    let root = scratch("retention-request-digest");
    let session = open_continuity(&format, &root);
    let original = THREE_PAGE.to_vec();
    let mut owner = session
        .start(memory_request(&original))
        .expect("memory start");
    let run_token = owner.run_token().expect("run").clone();
    pause(&mut owner, SnapshotBoundary::AfterFirstShipout);
    let snapshot = capture(&mut owner);
    let mut pool = super::retention::SnapshotRetention::new(NonZeroUsize::new(2).unwrap());
    pool.retain(&session, snapshot.clone()).expect("retain");
    owner.try_continue().expect("finish original");
    owner.commit().expect("P0 commit");
    let edited = String::from_utf8(original)
        .expect("utf8")
        .replace("PAGE-3 text.", "PAGE-3 edited.")
        .into_bytes();
    // Register a different revision than the bytes presented to selection.
    let wrong = String::from_utf8(THREE_PAGE.to_vec())
        .expect("utf8")
        .replace("PAGE-2 text.", "PAGE-2 request-only edit.")
        .into_bytes();
    assert_ne!(wrong, edited);
    session
        .request_source_revision(&memory_request(&wrong))
        .expect("wrong request");
    let failure = selected_failure(pool.select(&session, &run_token, EditedInput::Memory(&edited)));
    assert!(matches!(
        failure.kind,
        SelectionFailureKind::RequestMismatch { .. }
    ));
    assert!(failure.candidates.iter().any(|candidate| matches!(
        candidate.rejection,
        super::retention::CandidateRejection::Admission(EditAdmissionError::Continuity(
            ContinuityError::SourceRequestMismatch(_)
        ))
    )));
    cleanup(&root);
}

#[test]
fn retention_refuses_an_edited_descendant_snapshot() {
    let Some(format) = format_path() else {
        eprintln!("skipping retention descendant retain: no genuine format");
        return;
    };
    let root = scratch("retention-descendant-retain");
    let run = seeded_run(&format, &root, THREE_PAGE);
    let session = open_continuity(&format, &run);
    let mut owner = session.start(disk_request()).expect("start");
    pause(&mut owner, SnapshotBoundary::AfterFirstShipout);
    let snapshot = owner.snapshot().expect("snapshot");
    assert!(snapshot.lineage().expect("lineage").is_original());
    let descendant = Arc::new(snapshot.force_edited_descendant_for_test());
    let mut pool = super::retention::SnapshotRetention::new(NonZeroUsize::new(2).unwrap());
    assert!(matches!(
        pool.retain(&session, descendant),
        Err(RetainError::EditedDescendant)
    ));
    assert_eq!(pool.len(), 0);
    cleanup(&root);
}

#[test]
fn retention_affinity_mutations_are_typed_before_any_insertion() {
    let Some(format) = format_path() else {
        eprintln!("skipping retention affinity mutations: no genuine format");
        return;
    };
    let root = scratch("retention-affinity-typed");
    let run = seeded_run(&format, &root, FOUR_PAGE);
    let session = open_continuity(&format, &run);
    let mut owner = session.start(disk_request()).expect("start");
    pause(&mut owner, SnapshotBoundary::AfterFirstShipout);
    let first = capture(&mut owner);
    continue_to(&mut owner, 2);
    let mut second = owner.snapshot().expect("second snapshot");
    let mut pool = super::retention::SnapshotRetention::new(NonZeroUsize::new(2).unwrap());
    pool.retain(&session, first).expect("first retain");

    let saved_job = second.vm.job_name.clone();
    second.vm.job_name = "other-job".into();
    assert!(matches!(
        pool.retain(&session, Arc::new(second)),
        Err(RetainError::DifferentJob)
    ));
    // Reacquire a clean second capture for the remaining defensive fields.
    let mut second = owner.snapshot().expect("fresh second snapshot");
    let source = match &mut second.edit_baseline {
        EditSnapshotBaseline::Available { source, .. } => source,
        _ => panic!("second snapshot edit baseline unavailable"),
    };
    let saved_origin = source.origin;
    source.origin = MainSourceOrigin::SourceOverlay;
    assert!(matches!(
        pool.retain(&session, Arc::new(second)),
        Err(RetainError::DifferentSourceOrigin)
    ));
    let mut second = owner.snapshot().expect("fresh second snapshot");
    let source = match &mut second.edit_baseline {
        EditSnapshotBaseline::Available { source, .. } => source,
        _ => panic!("second snapshot edit baseline unavailable"),
    };
    let saved_hash = source.raw_sha256;
    source.raw_sha256 = [0x5a; 32];
    assert!(matches!(
        pool.retain(&session, Arc::new(second)),
        Err(RetainError::DifferentSourceVersion)
    ));
    let mut second = owner.snapshot().expect("fresh second snapshot");
    let source = match &mut second.edit_baseline {
        EditSnapshotBaseline::Available { source, .. } => source,
        _ => panic!("second snapshot edit baseline unavailable"),
    };
    source.canonical = root.join("other-main.tex");
    assert!(matches!(
        pool.retain(&session, Arc::new(second)),
        Err(RetainError::DifferentSource)
    ));
    assert_eq!(pool.len(), 1);
    // Silence intentional test-local saved values (they document the original
    // captured facts without mutating the owner).
    let _ = (saved_job, saved_origin, saved_hash);
    cleanup(&root);
}

#[test]
fn retention_same_prefix_double_capture_prefers_newer_id_and_agrees() {
    let Some(format) = format_path() else {
        return;
    };
    let root = scratch("retention-double-capture-root");
    let run = seeded_run(&format, &root, THREE_PAGE);
    let session = open_continuity(&format, &run);
    let mut owner = session.start(disk_request()).unwrap();
    let run_token = owner.run_token().unwrap().clone();
    pause(&mut owner, SnapshotBoundary::AfterFirstShipout);
    let first = capture(&mut owner);
    let second = capture(&mut owner);
    assert!(!Arc::ptr_eq(&first.capture_id, &second.capture_id));
    let mut pool = super::retention::SnapshotRetention::new(NonZeroUsize::new(2).unwrap());
    let first_id = match pool.retain(&session, Arc::clone(&first)).unwrap() {
        RetainOutcome::Retained { id, .. } => id,
        _ => panic!("first capture"),
    };
    let second_id = match pool.retain(&session, Arc::clone(&second)).unwrap() {
        RetainOutcome::Retained { id, .. } => id,
        _ => panic!("second capture"),
    };
    assert!(second_id.value() > first_id.value());
    owner.try_continue().unwrap();
    owner.commit().unwrap();
    let source = std::fs::read_to_string(run.join("main.tex")).unwrap();
    std::fs::write(
        run.join("main.tex"),
        source.replace("PAGE-3 text.", "PAGE-3 changed."),
    )
    .unwrap();
    session.request_source_revision(&disk_request()).unwrap();
    let earlier = first
        .admit_main_suffix_edit(&session, EditedInput::Disk)
        .unwrap();
    let later = second
        .admit_main_suffix_edit(&session, EditedInput::Disk)
        .unwrap();
    assert_eq!(earlier.prefix.raw_prefix_len, later.prefix.raw_prefix_len);
    assert_eq!(earlier.prefix.next_line, later.prefix.next_line);
    assert_eq!(earlier.edited_raw, later.edited_raw);
    assert_eq!(earlier.replacement_lines, later.replacement_lines);
    let (chosen, lease) = selected(pool.select(&session, &run_token, EditedInput::Disk));
    assert_eq!(chosen, second_id);
    assert_ne!(chosen, first_id);
    let mut old_branch = first.instantiate_edited(earlier).unwrap();
    let mut chosen_branch = lease.instantiate().unwrap();
    assert!(!old_branch.try_continue().unwrap().exit_failure);
    assert!(!chosen_branch.try_continue().unwrap().exit_failure);
    assert_eq!(
        super::snapshot_tests::artifacts(&mut old_branch),
        super::snapshot_tests::artifacts(&mut chosen_branch)
    );
    assert_eq!(
        super::snapshot_tests::terminal(&old_branch),
        super::snapshot_tests::terminal(&chosen_branch)
    );
    cleanup(&root);
}

#[test]
fn retention_remove_all_keeps_run_affinity_until_clear_then_new_run_selects() {
    let Some(format) = format_path() else {
        return;
    };
    let root = scratch("retention-clear-new-run-root");
    let run = seeded_run(&format, &root, THREE_PAGE);
    let session = open_continuity(&format, &run);
    let mut old_owner = session.start(disk_request()).unwrap();
    pause(&mut old_owner, SnapshotBoundary::AfterFirstShipout);
    let mut pool = super::retention::SnapshotRetention::new(NonZeroUsize::new(2).unwrap());
    let old_id = match pool.retain(&session, capture(&mut old_owner)).unwrap() {
        RetainOutcome::Retained { id, .. } => id,
        _ => panic!("old capture"),
    };
    assert!(pool.remove(&old_id).unwrap().is_some());
    assert!(pool.is_empty());
    assert!(pool.run_token().is_some());
    let mut new_owner = session.start(disk_request()).unwrap();
    let new_run = new_owner.run_token().unwrap().clone();
    pause(&mut new_owner, SnapshotBoundary::AfterFirstShipout);
    let new_snapshot = capture(&mut new_owner);
    assert!(matches!(
        pool.retain(&session, Arc::clone(&new_snapshot)),
        Err(RetainError::DifferentRun)
    ));
    assert!(pool.is_empty());
    pool.clear();
    let new_id = match pool.retain(&session, new_snapshot).unwrap() {
        RetainOutcome::Retained { id, .. } => id,
        _ => panic!("new capture"),
    };
    assert!(new_id.value() > old_id.value());
    assert!(pool.remove(&old_id).unwrap().is_none());
    assert_eq!(pool.len(), 1);
    new_owner.try_continue().unwrap();
    new_owner.commit().unwrap();
    let source = std::fs::read_to_string(run.join("main.tex")).unwrap();
    std::fs::write(
        run.join("main.tex"),
        source.replace("PAGE-3 text.", "PAGE-3 changed."),
    )
    .unwrap();
    session.request_source_revision(&disk_request()).unwrap();
    let (chosen, lease) = selected(pool.select(&session, &new_run, EditedInput::Disk));
    assert_eq!(chosen, new_id);
    let mut branch = lease.instantiate().unwrap();
    assert!(!branch.try_continue().unwrap().exit_failure);
    branch.commit().unwrap();
    assert_eq!(session.continuity_head(), Some(2));
    cleanup(&root);
}

#[test]
fn retention_unknown_owner_refuses_without_mutating_pool_or_counters() {
    let Some(format) = format_path() else {
        return;
    };
    let root = scratch("retention-unknown-owner-root");
    let run = seeded_run(&format, &root, THREE_PAGE);
    let session = open_continuity(&format, &run);
    let mut owner = session.start(disk_request()).unwrap();
    let run_token = owner.run_token().unwrap().clone();
    pause(&mut owner, SnapshotBoundary::AfterFirstShipout);
    let snap = capture(&mut owner);
    let fingerprint = snap.fingerprint();
    let mut pool = super::retention::SnapshotRetention::new(NonZeroUsize::new(1).unwrap());
    pool.retain(&session, Arc::clone(&snap)).unwrap();
    let head = session.continuity_head();
    let epoch = session.continuity_request_epoch();
    session
        .continuity_owner()
        .unwrap()
        .borrow_mut()
        .mark_unknown("test partial publication");
    let failure = selected_failure(pool.select(&session, &run_token, EditedInput::Disk));
    assert!(matches!(
        failure.kind,
        SelectionFailureKind::NeedsNewSession { .. }
    ));
    assert_eq!(session.continuity_head(), head);
    assert_eq!(session.continuity_request_epoch(), epoch);
    assert_eq!(pool.len(), 1);
    assert_eq!(snap.fingerprint(), fingerprint);
    cleanup(&root);
}
