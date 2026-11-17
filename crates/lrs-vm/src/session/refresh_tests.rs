//! P0 focused tests for staged-refresh provenance, branch identity and the
//! verified commit seal.  Promotion/selection is deliberately absent: these
//! tests exercise internal fail-closed facts only.

use std::path::{Path, PathBuf};

use super::edit::{capture_derived_edit_baseline, SourceRevisionProvenance};
use super::snapshot::{RunUntil, SessionSnapshot, ShippedPageTarget, SnapshotBoundary};
use super::snapshot_tests::{copy_tree_preserving, format_path, open_session, scratch, start};
use super::*;

fn continuity_profile() -> SessionProfile {
    SessionProfile {
        clock: ClockProfile::Fixed {
            secs: 946_684_800,
            micros: 0,
        },
        observation: ObservationPolicy::Enabled,
        continuity: ContinuityPolicy::Enabled,
        ..SessionProfile::default()
    }
}

fn disk_request() -> CompileRequest {
    CompileRequest {
        source: SourceInput::Disk {
            path: "main.tex".into(),
        },
        job_name: Some("main".into()),
    }
}

fn pause(attempt: &mut CompileAttempt, boundary: SnapshotBoundary) {
    match attempt.try_run_until(boundary).expect("pause") {
        RunUntil::Paused(_) => {}
        RunUntil::Finished(status) => panic!("finished before {boundary:?}: {status:?}"),
    }
}

fn seed(source: &[u8], root: &Path) -> PathBuf {
    let baseline = root.join("baseline");
    std::fs::create_dir_all(&baseline).expect("baseline");
    std::fs::write(baseline.join("main.tex"), source).expect("source");
    let format = format_path().expect("format");
    let session = open_session(&format, &baseline);
    let mut attempt = start(&session, "main.tex", "main");
    assert!(!attempt.try_run().expect("seed run").exit_failure);
    attempt.commit().expect("seed commit");
    let run = root.join("run");
    copy_tree_preserving(&baseline, &run);
    run
}

fn edited(source: &[u8]) -> Vec<u8> {
    let marker = b"Second page text.";
    let replacement = b"Second page EDIT.";
    assert_eq!(marker.len(), replacement.len());
    let offset = source
        .windows(marker.len())
        .position(|window| window == marker)
        .expect("second-page marker");
    let mut out = source.to_vec();
    out.splice(offset..offset + marker.len(), replacement.iter().copied());
    out
}

struct Fixture {
    root: PathBuf,
    run: PathBuf,
    session: Session,
    owner: CompileAttempt,
    snapshot: SessionSnapshot,
    admission: SessionEditAdmission,
    edited: Vec<u8>,
}

impl Fixture {
    fn new(tag: &str, source: &[u8]) -> Option<Fixture> {
        let format = format_path()?;
        let root = scratch(tag);
        let run = seed(source, &root);
        let session = Session::new(&format, &run, continuity_profile()).expect("continuity");
        let mut owner = session.start(disk_request()).expect("continuity start");
        pause(&mut owner, SnapshotBoundary::EndPreamble);
        let snapshot = owner.snapshot().expect("original snapshot");
        let edited = edited(source);
        std::fs::write(run.join("main.tex"), &edited).expect("edit");
        session
            .request_source_revision(&disk_request())
            .expect("request edit");
        let admission = snapshot
            .admit_main_suffix_edit(&session, EditedInput::Disk)
            .expect("admission");
        Some(Fixture {
            root,
            run,
            session,
            owner,
            snapshot,
            admission,
            edited,
        })
    }

    fn branch(&self) -> CompileAttempt {
        self.snapshot
            .instantiate_edited(self.admission.clone())
            .expect("edited branch")
    }

    fn cleanup(self) {
        self.owner.discard();
        let _ = std::fs::remove_dir_all(self.root);
    }
}

#[test]
fn refresh_derived_source_links_original_open_and_admitted_edit() {
    let source = super::snapshot_tests::plain_source();
    let Some(fixture) = Fixture::new("refresh-derived-source", &source) else {
        eprintln!("skipping derived source: no genuine format");
        return;
    };
    let branch = fixture.branch();
    let request_epoch = branch
        .continuity_ticket()
        .expect("branch ticket")
        .request_epoch();
    let derived =
        capture_derived_edit_baseline(branch.vm(), request_epoch).expect("derived source baseline");

    let original_source = match &fixture.snapshot.edit_baseline {
        EditSnapshotBaseline::Available { source, .. } => source,
        other => panic!("original baseline unavailable: {other:?}"),
    };
    assert_eq!(derived.source.raw_len, fixture.edited.len() as u64);
    assert_eq!(
        derived.source.raw_sha256,
        crate::checkpoint::sha256(&fixture.edited)
    );
    assert!(derived.source.line_count > 0);
    assert!(derived.prefix.next_line > 0);
    assert!(derived.prefix.raw_prefix_len > 0);
    match &derived.provenance {
        SourceRevisionProvenance::DerivedFromEdit {
            parent_open_seq,
            parent_raw_len,
            parent_raw_sha256,
            request_epoch: provenance_epoch,
            admitted_raw_len,
            admitted_raw_sha256,
        } => {
            assert_eq!(*parent_open_seq, original_source.open_seq);
            assert_eq!(*parent_raw_len, original_source.raw_len);
            assert_eq!(*parent_raw_sha256, original_source.raw_sha256);
            assert_eq!(*provenance_epoch, request_epoch);
            assert_eq!(*admitted_raw_len, fixture.edited.len() as u64);
            assert_eq!(
                *admitted_raw_sha256,
                crate::checkpoint::sha256(&fixture.edited)
            );
        }
        other => panic!("unexpected provenance: {other:?}"),
    }
    let receipts: Vec<_> = branch
        .observation_ledger()
        .expect("ledger")
        .entries()
        .iter()
        .filter(|event| matches!(event, Observation::SourceOpen { file_index: 0, .. }))
        .collect();
    assert_eq!(receipts.len(), 1, "derived capture must not add SourceOpen");
    match receipts[0] {
        Observation::SourceOpen {
            raw_len,
            raw_sha256,
            ..
        } => {
            assert_eq!(*raw_len, original_source.raw_len);
            assert_eq!(*raw_sha256, original_source.raw_sha256);
        }
        _ => unreachable!(),
    }
    assert_eq!(branch.branch_token().is_some(), true);
    branch.discard();
    fixture.cleanup();
}

#[test]
fn refresh_derived_source_refuses_raw_utility_and_second_open() {
    let raw_source = br"\documentclass{article}
\begin{document}
First page text.
\newpage
\typeout{SIZE:\pdffilesize{main.tex}}
Second page text.
\newpage
Third page text.
\end{document}
";
    let second_open_source = br"\documentclass{article}
\begin{document}
First page text.
\newpage
\openin0=main.tex
\read0 to \mainline
Second page text.
\newpage
Third page text.
\end{document}
";
    for (tag, source, expect_second_open) in [
        ("refresh-derived-raw-utility", raw_source.as_slice(), false),
        (
            "refresh-derived-second-open",
            second_open_source.as_slice(),
            true,
        ),
    ] {
        let Some(fixture) = Fixture::new(tag, source) else {
            return;
        };
        let mut branch = fixture.branch();
        match branch
            .try_continue_until(ShippedPageTarget::new(2).expect("positive"))
            .expect("continue to second page")
        {
            RunUntil::Paused(_) => {}
            RunUntil::Finished(status) => panic!("{tag}: finished early: {status:?}"),
        }
        let epoch = branch.continuity_ticket().expect("ticket").request_epoch();
        let error = capture_derived_edit_baseline(branch.vm(), epoch)
            .expect_err("late main receipt must refuse");
        if expect_second_open {
            assert!(
                matches!(error, EditUnavailableReason::SecondMainSourceOccurrence),
                "{tag}: {error:?}"
            );
        } else {
            match error {
                EditUnavailableReason::DerivedGuardPoisoned(detail) => {
                    assert!(
                        detail.contains("MainSourceObservedByRawUtility"),
                        "{tag}: {detail}"
                    );
                }
                other => panic!("{tag}: unexpected error {other:?}"),
            }
        }
        branch.discard();
        fixture.cleanup();
    }
}

#[test]
fn refresh_derived_source_refuses_changed_source() {
    let source = super::snapshot_tests::plain_source();
    let Some(fixture) = Fixture::new("refresh-derived-source-change", &source) else {
        return;
    };
    let branch = fixture.branch();
    std::fs::write(fixture.run.join("main.tex"), b"changed source\n").expect("change");
    let epoch = branch.continuity_ticket().expect("ticket").request_epoch();
    assert!(matches!(
        capture_derived_edit_baseline(branch.vm(), epoch),
        Err(EditUnavailableReason::SourceChangedBeforeCapture)
    ));
    branch.discard();
    fixture.cleanup();
}

#[test]
fn refresh_derived_source_refuses_changed_linebank() {
    let source = super::snapshot_tests::plain_source();
    let Some(fixture) = Fixture::new("refresh-derived-linebank", &source) else {
        return;
    };
    let mut branch = fixture.branch();
    branch.vm_mut().files[0].lines[0].push(b'!');
    let epoch = branch.continuity_ticket().expect("ticket").request_epoch();
    assert!(matches!(
        capture_derived_edit_baseline(branch.vm(), epoch),
        Err(EditUnavailableReason::SourceLineBankChanged)
    ));
    branch.discard();
    fixture.cleanup();
}

#[test]
fn refresh_derived_source_refuses_consumed_cursor() {
    let source = super::snapshot_tests::plain_source();
    let Some(fixture) = Fixture::new("refresh-derived-cursor", &source) else {
        return;
    };
    let mut branch = fixture.branch();
    let end = branch.vm().files[0].lines.len();
    branch.vm_mut().files[0].next = end;
    let epoch = branch.continuity_ticket().expect("ticket").request_epoch();
    assert!(matches!(
        capture_derived_edit_baseline(branch.vm(), epoch),
        Err(EditUnavailableReason::NoUnreadSuffix)
    ));
    branch.discard();
    fixture.cleanup();
}

#[test]
fn refresh_derived_source_refuses_changed_prefix_cursor() {
    let source = super::snapshot_tests::plain_source();
    let Some(fixture) = Fixture::new("refresh-derived-prefix", &source) else {
        return;
    };
    let mut branch = fixture.branch();
    let first = branch.vm().first;
    branch.vm_mut().first = first.saturating_add(1);
    let epoch = branch.continuity_ticket().expect("ticket").request_epoch();
    assert!(matches!(
        capture_derived_edit_baseline(branch.vm(), epoch),
        Err(EditUnavailableReason::MalformedMainPrefix(_))
    ));
    branch.discard();
    fixture.cleanup();
}

#[test]
fn refresh_derived_source_refuses_hardlink_alias() {
    let source = super::snapshot_tests::plain_source();
    let Some(fixture) = Fixture::new("refresh-derived-alias", &source) else {
        return;
    };
    let branch = fixture.branch();
    std::fs::hard_link(
        fixture.run.join("main.tex"),
        fixture.run.join("main-alias.tex"),
    )
    .expect("hardlink");
    let epoch = branch.continuity_ticket().expect("ticket").request_epoch();
    assert!(matches!(
        capture_derived_edit_baseline(branch.vm(), epoch),
        Err(EditUnavailableReason::MainSourceAliased)
    ));
    branch.discard();
    fixture.cleanup();
}

#[test]
fn refresh_verified_commit_seal_binds_exact_branch() {
    let source = super::snapshot_tests::plain_source();
    let Some(fixture) = Fixture::new("refresh-commit-seal", &source) else {
        return;
    };
    let mut branch_a = fixture.branch();
    let branch_b = fixture.branch();
    let token_a = branch_a.branch_token().expect("branch A token").clone();
    let token_b = branch_b.branch_token().expect("branch B token").clone();
    assert!(
        !token_a.same(&token_b),
        "independently instantiated branches differ"
    );
    branch_a.try_continue().expect("finish branch A");
    let committed = branch_a.commit().expect("verified branch commit");
    let seal = committed.continuity_seal.expect("verified commit seal");
    assert!(seal.binds_branch(&token_a));
    assert!(!seal.binds_branch(&token_b));
    assert_eq!(seal.head_before(), 0);
    assert_eq!(seal.head_after(), 1);
    assert_eq!(seal.request_epoch(), 2);
    assert_eq!(seal.generation(), 0);
    assert_eq!(
        seal.source_sha256(),
        crate::checkpoint::sha256(&fixture.edited)
    );
    let owner_id = fixture
        .session
        .continuity_owner()
        .expect("owner")
        .borrow()
        .owner_id()
        .clone();
    assert!(seal.same_owner(&owner_id));
    branch_b.discard();
    fixture.cleanup();
}

#[test]
fn refresh_failed_commit_mints_no_seal() {
    let source = super::snapshot_tests::plain_source();

    let Some(fixture) = Fixture::new("refresh-seal-prewrite", &source) else {
        return;
    };
    let mut branch = fixture.branch();
    std::fs::write(fixture.run.join("main.tex"), b"changed before commit\n").expect("change");
    branch.try_continue().expect("continue changed branch");
    let result = branch.commit();
    assert!(result.is_err(), "pre-write refusal must not return a seal");
    fixture.cleanup();

    let Some(fixture) = Fixture::new("refresh-seal-partial", &source) else {
        return;
    };
    let mut branch = fixture.branch();
    branch.inject_continuity_failure_after(1);
    branch.try_continue().expect("continue injected branch");
    let result = branch.commit();
    assert!(
        result.is_err(),
        "partial/unknown commit must not return a seal"
    );
    assert!(
        matches!(
            fixture
                .session
                .continuity_owner()
                .expect("owner")
                .borrow()
                .state(),
            PublicationOwnerState::Unknown(_)
        ),
        "post-write failure must leave continuity Unknown"
    );
    fixture.cleanup();
}

#[test]
fn refresh_stale_generation_checks_ticket_and_direct_snapshot() {
    let source = super::snapshot_tests::plain_source();
    let Some(fixture) = Fixture::new("refresh-stale-generation", &source) else {
        return;
    };
    let ticket = fixture.owner.continuity_ticket().expect("ticket").clone();
    let handle = fixture.session.continuity_owner().expect("owner").clone();
    assert_eq!(ticket.generation(), 0);
    assert_eq!(
        fixture
            .snapshot
            .continuity
            .as_ref()
            .expect("continuity snapshot")
            .capture_generation,
        0
    );
    handle
        .borrow_mut()
        .advance_generation_for_test(1)
        .expect("checked generation advance");
    assert!(matches!(
        handle.borrow().check_publication(&ticket),
        Err(ContinuityError::StaleGeneration {
            expected: 1,
            actual: 0
        })
    ));
    assert!(matches!(
        fixture
            .snapshot
            .admit_main_suffix_edit(&fixture.session, EditedInput::Disk),
        Err(EditAdmissionError::Continuity(
            ContinuityError::StaleGeneration {
                expected: 1,
                actual: 0
            }
        ))
    ));
    handle.borrow_mut().set_generation_for_test(u64::MAX);
    assert!(matches!(
        handle.borrow_mut().advance_generation_for_test(0),
        Err(ContinuityError::GenerationOverflow)
    ));
    fixture.cleanup();
}

#[test]
fn refresh_ordinary_attempt_has_no_branch_or_seal_state() {
    let Some(format) = format_path() else {
        return;
    };
    let root = scratch("refresh-ordinary");
    std::fs::write(root.join("main.tex"), super::snapshot_tests::plain_source()).expect("source");
    let session = open_session(&format, &root);
    let mut attempt = start(&session, "main.tex", "main");
    assert!(attempt.branch_token().is_none());
    assert!(attempt.continuity_ticket().is_none());
    assert!(attempt.lineage().is_none());
    attempt.try_run().expect("ordinary run");
    let committed = attempt.commit().expect("ordinary commit");
    assert!(committed.continuity_head.is_none());
    assert!(committed.continuity_seal.is_none());
    assert!(session.continuity_owner().is_none());
    let _ = std::fs::remove_dir_all(root);
}
