//! Focused staged-refresh provenance, publication and generation proofs.
//! Ordinary and derived paths use independent exact-output oracles.

use std::path::{Path, PathBuf};

use super::edit::{
    capture_derived_edit_baseline, check_revision_child, revision_from_snapshot,
    MainSourceBaseline, MainSourceOrigin, RevisionWitnessError, SourceRevisionProvenance,
    SourceRevisionWitness,
};
use super::snapshot::{
    RunUntil, SessionSnapshot, ShippedPageTarget, SnapshotBoundary, SnapshotError,
};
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

fn witness_baseline() -> MainSourceBaseline {
    MainSourceBaseline {
        file_index: 0,
        canonical: "main.tex".into(),
        entry_path: "main.tex".into(),
        symlink: None,
        inode_at_open: Some((1, 2)),
        nlink_at_open: Some(1),
        open_seq: 9,
        origin: MainSourceOrigin::Disk,
        raw_len: 120,
        raw_sha256: [1; 32],
        translated_lines_sha256: [2; 32],
        line_count: 5,
        xord_sha256: [3; 32],
    }
}

fn derived_child_provenance(
    parent: &SourceRevisionWitness,
    parent_generation: u64,
    admitted: (u64, [u8; 32], [u8; 32], usize),
) -> SourceRevisionProvenance {
    let (open_seq, raw_len, raw_sha256, lines, count, xord) = parent.anchor();
    SourceRevisionProvenance::DerivedFromEdit {
        original_open_seq: open_seq,
        original_raw_len: raw_len,
        original_raw_sha256: raw_sha256,
        original_translated_lines_sha256: lines,
        original_line_count: count,
        original_xord_sha256: xord,
        parent_generation,
        parent_raw_len: parent.current_raw().0,
        parent_raw_sha256: parent.current_raw().1,
        request_epoch: 7,
        admitted_raw_len: admitted.0,
        admitted_raw_sha256: admitted.1,
        admitted_translated_lines_sha256: admitted.2,
        admitted_line_count: admitted.3,
    }
}

#[test]
fn refresh_revision_witness_legal_shape_anchor_current_raw_and_overflow() {
    let baseline = witness_baseline();
    let original = SourceRevisionWitness::original(&baseline);
    assert_eq!(original.generation, 0);
    assert_eq!(original.validate(), Ok(()));
    assert!(original.matches_source(&baseline));
    assert_eq!(original.current_raw(), (120, [1; 32]));
    assert_eq!(
        original.anchor(),
        (9, 120, [1; 32], [2; 32], 5, [3; 32])
    );

    let admitted = (99, [9; 32], [4; 32], 4);
    let child = derived_child_provenance(&original, 0, admitted);
    assert_eq!(check_revision_child(&child, &original, 7, admitted), Ok(()));
    let child_witness = SourceRevisionWitness {
        generation: 1,
        provenance: child.clone(),
    };
    assert_eq!(child_witness.validate(), Ok(()));
    assert_eq!(child_witness.current_raw(), (99, [9; 32]));
    assert_eq!(child_witness.current_line_facts(), ([4; 32], 4));
    assert_eq!(child_witness.anchor(), original.anchor());

    // An original revision is generation 0 only.
    assert_eq!(
        SourceRevisionWitness {
            generation: 1,
            provenance: original.provenance.clone(),
        }
        .validate(),
        Err(RevisionWitnessError::OriginalGeneration)
    );
    // No generation skipping: a child witness stamped 2 over parent 0.
    assert_eq!(
        SourceRevisionWitness {
            generation: 2,
            provenance: child.clone(),
        }
        .validate(),
        Err(RevisionWitnessError::ParentGeneration)
    );
    // Parent generation must be the immediate parent.
    let wrong_parent = derived_child_provenance(&original, 1, admitted);
    assert_eq!(
        check_revision_child(&wrong_parent, &original, 7, admitted),
        Err(RevisionWitnessError::ParentGeneration)
    );
    // Anchor tampering is refused even when raw/current facts are unchanged.
    let mut bad_anchor = child.clone();
    let SourceRevisionProvenance::DerivedFromEdit {
        original_open_seq, ..
    } = &mut bad_anchor
    else {
        unreachable!()
    };
    *original_open_seq = 10;
    assert_eq!(
        check_revision_child(&bad_anchor, &original, 7, admitted),
        Err(RevisionWitnessError::AnchorMismatch)
    );
    // Current/admitted raw and request epoch are bound.
    assert_eq!(
        check_revision_child(&child, &original, 7, (100, [9; 32], [4; 32], 4)),
        Err(RevisionWitnessError::AdmittedRawMismatch)
    );
    assert_eq!(
        check_revision_child(&child, &original, 7, (99, [9; 32], [5; 32], 4)),
        Err(RevisionWitnessError::AdmittedRawMismatch)
    );
    assert_eq!(
        check_revision_child(&child, &original, 8, admitted),
        Err(RevisionWitnessError::RequestEpochMismatch)
    );
    let mut changed_source = baseline.clone();
    changed_source.raw_sha256 = [8; 32];
    assert!(!original.matches_source(&changed_source));
    // Checked generation overflow is a refusal, never a wrap.
    let overflow = SourceRevisionProvenance::DerivedFromEdit {
        original_open_seq: 9,
        original_raw_len: 120,
        original_raw_sha256: [1; 32],
        original_translated_lines_sha256: [2; 32],
        original_line_count: 5,
        original_xord_sha256: [3; 32],
        parent_generation: u64::MAX,
        parent_raw_len: 120,
        parent_raw_sha256: [1; 32],
        request_epoch: 7,
        admitted_raw_len: 1,
        admitted_raw_sha256: [4; 32],
        admitted_translated_lines_sha256: [5; 32],
        admitted_line_count: 1,
    };
    assert_eq!(
        SourceRevisionWitness {
            generation: u64::MAX,
            provenance: overflow,
        }
        .validate(),
        Err(RevisionWitnessError::GenerationOverflow)
    );
}

#[test]
fn refresh_ordinary_admission_carries_no_revision_witness() {
    let Some(format) = format_path() else {
        eprintln!("skipping ordinary witness: no genuine format");
        return;
    };
    let source = super::snapshot_tests::plain_source();
    let root = scratch("refresh-ordinary-witness");
    let run = seed(&source, &root);
    let session = Session::new(
        &format,
        &run,
        SessionProfile {
            clock: ClockProfile::Fixed {
                secs: 946_684_800,
                micros: 0,
            },
            observation: ObservationPolicy::Enabled,
            ..SessionProfile::default()
        },
    )
    .expect("ordinary observed session");
    assert!(session.continuity_owner().is_none());
    let mut owner = start(&session, "main.tex", "main");
    pause(&mut owner, SnapshotBoundary::EndPreamble);
    let snapshot = owner.snapshot().expect("ordinary snapshot");
    std::fs::write(run.join("main.tex"), edited(&source)).expect("edit");
    let admission = snapshot
        .admit_main_suffix_edit(&session, EditedInput::Disk)
        .expect("ordinary admission");
    assert!(admission.continuity.is_none());
    assert!(admission.parent_revision.is_none());
    let branch = snapshot
        .instantiate_edited(admission)
        .expect("ordinary edited branch");
    assert!(branch.branch_token().is_none());
    assert!(branch.parent_revision().is_none());
    branch.discard();
    owner.discard();
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn refresh_promoted_preamble_parentage_requires_live_g1_parent() {
    if format_path().is_none() {
        eprintln!("skipping promoted preamble refusal: no genuine format");
        return;
    }
    let source = multi_page_article(3);
    let root = scratch("refresh-promoted-preamble");
    let run = seed(&source, &root);
    let session = open_field_sensitive_continuity(&run);
    let mut owner = session.start(disk_request()).expect("P0 start");
    inject_refresh_job(&mut owner);
    let run_token = owner.run_token().expect("run token").clone();
    let mut pool =
        super::retention::SnapshotRetention::new(std::num::NonZeroUsize::new(4).expect("capacity"));
    pause_owner(&mut owner, SnapshotBoundary::EndPreamble);
    let pre = retain_one(&mut pool, &session, &mut owner);
    let original_witness = pool
        .affinity_revision_for_test()
        .expect("g0 pool revision")
        .clone();
    assert_eq!(original_witness.generation, 0);
    assert!(matches!(
        original_witness.provenance,
        SourceRevisionProvenance::OriginalOpen { .. }
    ));
    let original_source = match &pre.1.edit_baseline {
        EditSnapshotBaseline::Available { source, .. } => source.clone(),
        other => panic!("original baseline: {other:?}"),
    };
    assert_eq!(
        revision_from_snapshot(&pre.1).expect("checked original witness"),
        original_witness
    );
    assert_eq!(
        original_witness.current_raw(),
        (original_source.raw_len, original_source.raw_sha256)
    );
    assert_eq!(original_witness.anchor().0, original_source.open_seq);

    let p0_oracle_dir = root.join("oracle-p0");
    copy_tree_preserving(&run, &p0_oracle_dir);
    let p0_oracle = clean_oracle(&p0_oracle_dir, "preamble P0 oracle");
    owner.try_continue().expect("finish P0");
    let p0_artifacts = super::snapshot_tests::artifacts(&mut owner);
    let p0_terminal = super::snapshot_tests::terminal(&owner);
    let p0_status = owner.status();
    let p0 = owner.commit().expect("P0 commit");
    assert_oracle(
        &p0_artifacts,
        &p0_terminal,
        p0_status,
        &p0_oracle,
        "preamble P0",
    );
    assert_eq!(p0.continuity_head, Some(1));

    let early = String::from_utf8(source.clone())
        .expect("source utf8")
        .replace("PAGE-02 marker text.", "PAGE-02 earlier text.");
    std::fs::write(run.join("main.tex"), &early).expect("early edit");
    let early_oracle_dir = root.join("oracle-early");
    copy_tree_preserving(&run, &early_oracle_dir);
    let early_oracle = clean_oracle(&early_oracle_dir, "preamble early oracle");
    session
        .request_source_revision(&disk_request())
        .expect("early request");
    let (selected_id, selected) = match pool.select(&session, &run_token, EditedInput::Disk) {
        super::retention::SelectionOutcome::Selected(selected) => (selected.id.clone(), selected),
        super::retention::SelectionOutcome::NotSelected(failure) => {
            panic!("preamble early selection failed: {failure:?}")
        }
    };
    assert_eq!(selected_id, pre.0, "early edit must select the preamble");

    // A synthetic malformed/missing witness and a branch from another
    // admission are refused before any staged entry exists.
    let mut negative = selected
        .snapshot
        .instantiate_edited(selected.admission.clone())
        .expect("negative branch");
    assert_eq!(
        negative.parent_revision(),
        Some(&original_witness),
        "admission must carry the checked g0 parent"
    );
    negative.set_parent_revision_for_test(None);
    assert!(matches!(
        pool.begin_staged(&session, &negative),
        Err(super::retention::StageError::Unsupported(_))
    ));
    assert!(!pool.has_staged());
    let mut bad_witness = original_witness.clone();
    let SourceRevisionProvenance::OriginalOpen { raw_len, .. } = &mut bad_witness.provenance else {
        unreachable!()
    };
    *raw_len = raw_len.saturating_add(1);
    negative.set_parent_revision_for_test(Some(bad_witness));
    assert!(matches!(
        pool.begin_staged(&session, &negative),
        Err(super::retention::StageError::Unsupported(_))
    ));
    assert!(!pool.has_staged());
    assert_eq!(session.continuity_head(), Some(1));
    assert_eq!(session.continuity_generation(), Some(0));
    negative.set_parent_revision_for_test(Some(original_witness.clone()));

    let mut branch = selected.instantiate().expect("early branch");
    pool.begin_staged(&session, &branch)
        .expect("begin staged set");
    assert_eq!(
        pool.staged_parent_revision_for_test(),
        Some(&original_witness)
    );
    assert!(matches!(
        pool.capture_staged(&mut negative),
        Err(super::retention::StageError::DifferentBranch)
    ));
    negative.discard();
    // Root correction: stage the DERIVED PREAMBLE immediately while the
    // branch is still paused at its selected preamble.
    pool.capture_staged(&mut branch)
        .expect("stage derived preamble immediately");
    let preamble_entry = pool
        .staged_revision_for_test()
        .expect("checked preamble revision")
        .clone();
    assert_eq!(preamble_entry.generation, 1);
    match &preamble_entry.provenance {
        SourceRevisionProvenance::DerivedFromEdit {
            parent_generation,
            admitted_raw_sha256,
            ..
        } => {
            assert_eq!(*parent_generation, 0);
            assert_eq!(
                *admitted_raw_sha256,
                crate::checkpoint::sha256(early.as_bytes())
            );
        }
        other => panic!("derived preamble provenance: {other:?}"),
    }
    continue_owner(&mut branch, 1);
    pool.capture_staged(&mut branch).expect("stage page1");
    assert_eq!(
        pool.staged_revision_for_test(),
        Some(&preamble_entry),
        "all staged entries must share the exact new revision witness"
    );
    assert_eq!(pool.staged_len(), 2);

    branch.try_continue().expect("finish early branch");
    let early_artifacts = super::snapshot_tests::artifacts(&mut branch);
    let early_terminal = super::snapshot_tests::terminal(&branch);
    let early_status = branch.status();
    let early_commit = branch.commit().expect("early commit");
    assert_oracle(
        &early_artifacts,
        &early_terminal,
        early_status,
        &early_oracle,
        "preamble early",
    );
    assert_eq!(early_commit.continuity_head, Some(2));
    pool.promote_staged(&session, &early_commit)
        .expect("g0 promotion");
    assert_eq!(session.continuity_generation(), Some(1));
    assert_eq!(pool.generation(), 1);
    let installed = pool
        .affinity_revision_for_test()
        .expect("g1 pool revision")
        .clone();
    assert_eq!(installed.generation, 1);
    assert_eq!(installed, preamble_entry);
    assert_eq!(
        installed.anchor(),
        original_witness.anchor(),
        "the original anchor must survive promotion unchanged"
    );
    assert!(matches!(
        pool.retain(&session, std::sync::Arc::clone(&pre.1)),
        Err(super::retention::RetainError::PromotedPool)
    ));

    // Actual generation-1 second stage: full admission and instantiation
    // succeed from the promoted derived preamble, but a claimed original/g0
    // parent still refuses before any staged entry or durable effect.  The
    // exact live g1 parent is the only admitted parent.
    let early2 = std::fs::read_to_string(run.join("main.tex"))
        .expect("early source")
        .replacen("\\newpage\n", "\\newpage%stage2\n", 1);
    std::fs::write(run.join("main.tex"), &early2).expect("second early edit");
    session
        .request_source_revision(&disk_request())
        .expect("second early request");
    let (_, selected) = match pool.select(&session, &run_token, EditedInput::Disk) {
        super::retention::SelectionOutcome::Selected(selected) => (selected.id.clone(), selected),
        super::retention::SelectionOutcome::NotSelected(failure) => {
            panic!("second early selection failed: {failure:?}")
        }
    };
    assert_eq!(
        selected.snapshot.captured_vm().total_pages, 0,
        "second early edit must select the promoted preamble, not page1"
    );
    let staged_binding = selected.snapshot.staged.as_ref().expect("staged snapshot");
    assert_eq!(staged_binding.to_generation, 1);
    assert_eq!(staged_binding.parent_revision, original_witness);
    assert_eq!(
        revision_from_snapshot(&selected.snapshot).expect("checked staged witness"),
        installed
    );
    let durable_before = super::snapshot_tests::record_files(&run);
    let mut second = selected.instantiate().expect("second early branch");
    assert_eq!(second.parent_revision(), Some(&installed));
    second.set_parent_revision_for_test(Some(original_witness.clone()));
    assert!(matches!(
        pool.begin_staged(&session, &second),
        Err(super::retention::StageError::Unsupported(_))
    ));
    assert!(!pool.has_staged());
    second.set_parent_revision_for_test(Some(installed.clone()));
    pool.begin_staged(&session, &second)
        .expect("exact live g1 parent opens the second stage");
    assert_eq!(
        pool.staged_parent_revision_for_test(),
        Some(&installed)
    );
    assert!(pool.cancel_staged());
    assert_eq!(pool.generation(), 1);
    assert_eq!(session.continuity_head(), Some(2));
    assert_eq!(session.continuity_generation(), Some(1));
    assert_eq!(session.continuity_request_epoch(), Some(3));
    assert_eq!(durable_before, super::snapshot_tests::record_files(&run));
    second.discard();
    let _ = std::fs::remove_dir_all(root);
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
        capture_derived_edit_baseline(branch.vm(), branch.continuity_ticket().expect("ticket"))
            .expect("derived source baseline");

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
            original_open_seq,
            original_raw_len,
            original_raw_sha256,
            original_translated_lines_sha256,
            original_line_count,
            original_xord_sha256,
            parent_generation,
            parent_raw_len,
            parent_raw_sha256,
            request_epoch: provenance_epoch,
            admitted_raw_len,
            admitted_raw_sha256,
            admitted_translated_lines_sha256,
            admitted_line_count,
        } => {
            assert_eq!(*original_open_seq, original_source.open_seq);
            assert_eq!(*original_raw_len, original_source.raw_len);
            assert_eq!(*original_raw_sha256, original_source.raw_sha256);
            assert_eq!(
                *original_translated_lines_sha256,
                original_source.translated_lines_sha256
            );
            assert_eq!(*original_line_count, original_source.line_count);
            assert_eq!(*original_xord_sha256, original_source.xord_sha256);
            assert_eq!(*parent_generation, 0);
            assert_eq!(*parent_raw_len, original_source.raw_len);
            assert_eq!(*parent_raw_sha256, original_source.raw_sha256);
            assert_eq!(*provenance_epoch, request_epoch);
            assert_eq!(*admitted_raw_len, fixture.edited.len() as u64);
            assert_eq!(
                *admitted_raw_sha256,
                crate::checkpoint::sha256(&fixture.edited)
            );
            assert_eq!(
                *admitted_translated_lines_sha256,
                derived.source.translated_lines_sha256
            );
            assert_eq!(*admitted_line_count, derived.source.line_count);
        }
        other => panic!("unexpected provenance: {other:?}"),
    }
    // The branch carries the checked original parent witness from admission.
    let parent_witness = branch
        .parent_revision()
        .expect("continuity branch has an admission witness");
    assert_eq!(
        parent_witness,
        &super::edit::SourceRevisionWitness::original(original_source)
    );
    assert!(parent_witness.matches_source(original_source));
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
        let error =
            capture_derived_edit_baseline(branch.vm(), branch.continuity_ticket().expect("ticket"))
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
    assert!(matches!(
        capture_derived_edit_baseline(branch.vm(), branch.continuity_ticket().expect("ticket")),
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
    assert!(matches!(
        capture_derived_edit_baseline(branch.vm(), branch.continuity_ticket().expect("ticket")),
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
    assert!(matches!(
        capture_derived_edit_baseline(branch.vm(), branch.continuity_ticket().expect("ticket")),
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
    assert!(matches!(
        capture_derived_edit_baseline(branch.vm(), branch.continuity_ticket().expect("ticket")),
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
    assert!(matches!(
        capture_derived_edit_baseline(branch.vm(), branch.continuity_ticket().expect("ticket")),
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

fn multi_page_article(pages: usize) -> Vec<u8> {
    let mut source =
        b"\\documentclass{article}\n\\typeout{REFRESH-PREFIX-ONCE}\n\\begin{document}\n".to_vec();
    for page in 1..=pages {
        source.extend_from_slice(format!("PAGE-{page:02} marker text.\n").as_bytes());
        if page != pages {
            source.extend_from_slice(b"\\newpage\n");
        }
    }
    source.extend_from_slice(b"\\end{document}\n");
    source
}

fn field_sensitive_continuity_profile() -> SessionProfile {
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

fn open_field_sensitive_continuity(dir: &Path) -> Session {
    Session::new(
        &format_path().expect("genuine format"),
        dir,
        field_sensitive_continuity_profile(),
    )
    .expect("field-sensitive continuity session")
}

fn clean_oracle(dir: &Path, label: &str) -> (Vec<(String, Vec<u8>)>, Vec<u8>, AttemptStatus) {
    let session = open_session(&format_path().expect("format"), dir);
    let mut attempt = start(&session, "main.tex", "main");
    inject_refresh_job(&mut attempt);
    let status = attempt.try_run().expect(label);
    assert!(!status.exit_failure, "{label}: oracle failed");
    let artifacts = super::snapshot_tests::artifacts(&mut attempt);
    let terminal = super::snapshot_tests::terminal(&attempt);
    let committed = attempt.commit().expect(label);
    assert_durable_outputs(dir, &artifacts, &committed, label);
    (artifacts, terminal, status)
}

fn pause_owner(owner: &mut CompileAttempt, boundary: SnapshotBoundary) {
    match owner.try_run_until(boundary).expect("pause") {
        RunUntil::Paused(_) => {}
        RunUntil::Finished(status) => panic!("finished before {boundary:?}: {status:?}"),
    }
}

fn continue_owner(owner: &mut CompileAttempt, pages: i32) {
    match owner
        .try_continue_until(ShippedPageTarget::new(pages).expect("positive target"))
        .expect("continue")
    {
        RunUntil::Paused(_) => {}
        RunUntil::Finished(status) => panic!("finished before page {pages}: {status:?}"),
    }
}

fn assert_oracle(
    artifacts: &[(String, Vec<u8>)],
    terminal: &[u8],
    status: AttemptStatus,
    oracle: &(Vec<(String, Vec<u8>)>, Vec<u8>, AttemptStatus),
    label: &str,
) {
    assert_eq!(
        status.exit_failure, oracle.2.exit_failure,
        "{label}: status"
    );
    assert_eq!(status.pages, oracle.2.pages, "{label}: pages");
    assert_eq!(terminal, oracle.1, "{label}: terminal");
    super::snapshot_tests::assert_same_artifacts(&oracle.0, artifacts, label);
    if let Some(out) = std::env::var_os("LRS_REFRESH_EVIDENCE_ROOT") {
        let dir = PathBuf::from(out)
            .join("pass-bytes")
            .join(label.replace(' ', "-"));
        assert!(!dir.exists(), "never overwrite retained pass bytes");
        std::fs::create_dir_all(dir.join("candidate")).unwrap();
        std::fs::create_dir_all(dir.join("oracle")).unwrap();
        for (name, bytes) in artifacts {
            std::fs::write(dir.join("candidate").join(name), bytes).unwrap();
        }
        for (name, bytes) in &oracle.0 {
            std::fs::write(dir.join("oracle").join(name), bytes).unwrap();
        }
        std::fs::write(dir.join("candidate-terminal.bin"), terminal).unwrap();
        std::fs::write(dir.join("oracle-terminal.bin"), &oracle.1).unwrap();
        std::fs::write(
            dir.join("status.txt"),
            format!("{status:?}\n{:?}\n", oracle.2),
        )
        .unwrap();
    }

    let log = artifacts
        .iter()
        .find(|(name, _)| name.ends_with(".log"))
        .expect("log");
    assert_eq!(
        count_refresh_marker(&log.1, "REFRESH-JOB-ONCE"),
        1,
        "{label}: everyjob replay"
    );
    if log
        .1
        .windows(b"REFRESH-PREFIX-ONCE".len())
        .any(|s| s == b"REFRESH-PREFIX-ONCE")
    {
        assert_eq!(
            count_refresh_marker(&log.1, "REFRESH-PREFIX-ONCE"),
            1,
            "{label}: prefix replay"
        );
    }
}

fn g1_staged_fixture(
    tag: &str,
) -> Option<(
    PathBuf,
    PathBuf,
    Session,
    super::retention::SnapshotRetention,
    CommittedAttempt,
)> {
    let source = multi_page_article(3);
    let root = scratch(tag);
    let run = seed(&source, &root);
    let session = open_field_sensitive_continuity(&run);
    let mut owner = session.start(disk_request()).expect("owner start");
    let run_token = owner.run_token().expect("run token").clone();
    let mut pool =
        super::retention::SnapshotRetention::new(std::num::NonZeroUsize::new(4).expect("capacity"));
    pause_owner(&mut owner, SnapshotBoundary::EndPreamble);
    let _pre = retain_one(&mut pool, &session, &mut owner);
    continue_owner(&mut owner, 1);
    retain_one(&mut pool, &session, &mut owner);
    owner.try_continue().expect("finish P0");
    owner.commit().expect("P0 commit");

    let early1 = String::from_utf8(source)
        .expect("utf8")
        .replacen("\\newpage\n", "\\newpage%e1\n", 1);
    std::fs::write(run.join("main.tex"), &early1).expect("early1 edit");
    session
        .request_source_revision(&disk_request())
        .expect("early1 request");
    let selected = match pool.select(&session, &run_token, EditedInput::Disk) {
        super::retention::SelectionOutcome::Selected(selected) => selected,
        super::retention::SelectionOutcome::NotSelected(failure) => {
            panic!("g1 fixture early1 selection: {failure:?}")
        }
    };
    let mut branch = selected.instantiate().expect("early1 branch");
    pool.begin_staged(&session, &branch)
        .expect("early1 begin staged");
    pool.capture_staged(&mut branch).expect("early1 preamble");
    continue_owner(&mut branch, 1);
    pool.capture_staged(&mut branch).expect("early1 page1");
    branch.try_continue().expect("finish early1");
    let committed = branch.commit().expect("early1 commit");
    pool.promote_staged(&session, &committed)
        .expect("early1 promotion");
    assert_eq!(session.continuity_generation(), Some(1));

    let early2 = std::fs::read_to_string(run.join("main.tex"))
        .expect("early1 source")
        .replace("%e1", "%e2");
    std::fs::write(run.join("main.tex"), &early2).expect("early2 edit");
    session
        .request_source_revision(&disk_request())
        .expect("early2 request");
    let selected = match pool.select(&session, &run_token, EditedInput::Disk) {
        super::retention::SelectionOutcome::Selected(selected) => selected,
        super::retention::SelectionOutcome::NotSelected(failure) => {
            panic!("g1 fixture early2 selection: {failure:?}")
        }
    };
    let mut branch = selected.instantiate().expect("early2 branch");
    pool.begin_staged(&session, &branch)
        .expect("early2 begin staged");
    pool.capture_staged(&mut branch).expect("early2 preamble");
    continue_owner(&mut branch, 1);
    pool.capture_staged(&mut branch).expect("early2 page1");
    branch.try_continue().expect("finish early2");
    let committed = branch.commit().expect("early2 commit");
    assert_eq!(committed.continuity_head, Some(3));
    assert_eq!(pool.staged_len(), 2);
    Some((root, run, session, pool, committed))
}

#[test]
fn refresh_g1_stale_head_refuses_promotion() {
    if format_path().is_none() {
        return;
    }
    let Some((root, run, session, mut pool, committed)) = g1_staged_fixture("p2-stale-head")
    else {
        return;
    };
    let before = super::snapshot_tests::record_files(&run);
    session
        .continuity_owner()
        .expect("owner")
        .borrow_mut()
        .set_head_for_test(4);
    assert_eq!(
        pool.promote_staged(&session, &committed)
            .expect_err("stale head"),
        super::retention::PromoteError::StaleHead
    );
    assert_eq!(session.continuity_generation(), Some(1));
    assert_eq!(pool.generation(), 1);
    assert_eq!(pool.staged_len(), 2);
    assert_eq!(before, super::snapshot_tests::record_files(&run));
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn refresh_g1_stale_request_refuses_promotion() {
    if format_path().is_none() {
        return;
    }
    let Some((root, run, session, mut pool, committed)) = g1_staged_fixture("p2-stale-request")
    else {
        return;
    };
    let before = super::snapshot_tests::record_files(&run);
    session
        .request_source_revision(&disk_request())
        .expect("new request");
    assert_eq!(
        pool.promote_staged(&session, &committed)
            .expect_err("stale request"),
        super::retention::PromoteError::StaleRequest
    );
    assert_eq!(session.continuity_generation(), Some(1));
    assert_eq!(pool.generation(), 1);
    assert_eq!(pool.staged_len(), 2);
    assert_eq!(before, super::snapshot_tests::record_files(&run));
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn refresh_g1_stale_source_refuses_promotion() {
    if format_path().is_none() {
        return;
    }
    let Some((root, run, session, mut pool, committed)) = g1_staged_fixture("p2-stale-source")
    else {
        return;
    };
    std::fs::write(run.join("main.tex"), b"changed source\n").expect("source change");
    assert!(matches!(
        pool.promote_staged(&session, &committed)
            .expect_err("stale source"),
        super::retention::PromoteError::StaleSource(_)
    ));
    assert_eq!(session.continuity_generation(), Some(1));
    assert_eq!(pool.generation(), 1);
    assert_eq!(pool.staged_len(), 2);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn refresh_g1_stale_world_refuses_promotion() {
    if format_path().is_none() {
        return;
    }
    let Some((root, run, session, mut pool, committed)) = g1_staged_fixture("p2-stale-world")
    else {
        return;
    };
    let aux = std::fs::read(run.join("main.aux")).expect("aux");
    std::fs::write(run.join("main.aux"), [aux, b"\n".to_vec()].concat()).expect("aux change");
    assert!(matches!(
        pool.promote_staged(&session, &committed)
            .expect_err("stale world"),
        super::retention::PromoteError::StaleWorld(_)
    ));
    assert_eq!(session.continuity_generation(), Some(1));
    assert_eq!(pool.generation(), 1);
    assert_eq!(pool.staged_len(), 2);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn refresh_g1_root_replacement_after_commit_refuses_promotion() {
    if format_path().is_none() {
        return;
    }
    let Some((root, run, session, mut pool, committed)) = g1_staged_fixture("p2-stale-root")
    else {
        return;
    };
    let displaced = root.join("displaced");
    let before = super::snapshot_tests::record_files(&run);
    std::fs::rename(&run, &displaced).unwrap();
    std::fs::create_dir(&run).unwrap();
    for entry in std::fs::read_dir(&displaced).unwrap() {
        let entry = entry.unwrap();
        std::fs::rename(entry.path(), run.join(entry.file_name())).unwrap();
    }
    assert_eq!(before, super::snapshot_tests::record_files(&run));
    assert!(matches!(
        pool.promote_staged(&session, &committed)
            .expect_err("replacement root"),
        super::retention::PromoteError::StaleWorld(_)
    ));
    assert_eq!(session.continuity_generation(), Some(1));
    assert_eq!(pool.generation(), 1);
    assert_eq!(pool.staged_len(), 2);
    assert_eq!(before, super::snapshot_tests::record_files(&run));
    let _ = std::fs::remove_dir_all(root);
}

fn staged_small_fixture(
    tag: &str,
) -> Option<(
    PathBuf,
    Session,
    super::retention::SnapshotRetention,
    CommittedAttempt,
)> {
    let source = multi_page_article(3);
    let root = scratch(tag);
    let run = seed(&source, &root);
    let session = open_field_sensitive_continuity(&run);
    let mut owner = session.start(disk_request()).expect("owner start");
    let mut pool =
        super::retention::SnapshotRetention::new(std::num::NonZeroUsize::new(4).expect("capacity"));
    pause_owner(&mut owner, SnapshotBoundary::EndPreamble);
    let pre = retain_one(&mut pool, &session, &mut owner);
    continue_owner(&mut owner, 1);
    let _page1 = retain_one(&mut pool, &session, &mut owner);
    continue_owner(&mut owner, 2);
    let _page2 = retain_one(&mut pool, &session, &mut owner);
    owner.try_continue().expect("finish P0");
    owner.commit().expect("P0 commit");
    let early = String::from_utf8(source)
        .expect("utf8")
        .replace("PAGE-02 marker text.", "PAGE-02 earlier text.");
    std::fs::write(run.join("main.tex"), &early).expect("edit");
    session
        .request_source_revision(&disk_request())
        .expect("request");
    let admission = pre
        .1
        .admit_main_suffix_edit(&session, EditedInput::Disk)
        .expect("admission");
    let mut branch = pre.1.instantiate_edited(admission).expect("edited branch");
    pool.begin_staged(&session, &branch).expect("begin staged");
    continue_owner(&mut branch, 1);
    pool.capture_staged(&mut branch).expect("stage page1");
    branch.try_continue().expect("finish edited branch");
    let committed = branch.commit().expect("edited commit");
    Some((root, session, pool, committed))
}

#[test]
fn refresh_guard_only_late_receipts_must_be_ledger_closed() {
    if format_path().is_none() {
        return;
    }
    let source = multi_page_article(3);
    let root = scratch("refresh-late-closure");
    let run = seed(&source, &root);
    let session = open_field_sensitive_continuity(&run);
    let mut owner = session.start(disk_request()).expect("owner");
    let mut pool =
        super::retention::SnapshotRetention::new(std::num::NonZeroUsize::new(4).expect("capacity"));
    pause_owner(&mut owner, SnapshotBoundary::EndPreamble);
    let pre = retain_one(&mut pool, &session, &mut owner);
    let early = String::from_utf8(source)
        .expect("utf8")
        .replace("PAGE-02 marker text.", "PAGE-02 earlier text.");
    std::fs::write(run.join("main.tex"), &early).expect("edit");
    session
        .request_source_revision(&disk_request())
        .expect("request");
    let admission = pre
        .1
        .admit_main_suffix_edit(&session, EditedInput::Disk)
        .expect("admission");
    let mut branch = pre.1.instantiate_edited(admission).expect("branch");
    pool.begin_staged(&session, &branch).expect("begin staged");
    let target = TargetIdentity {
        id: PathBuf::from("/missing/late-font.tfm"),
        entry_path: PathBuf::from("/missing/late-font.tfm"),
        symlink: None,
        inode: None,
        nlink: None,
    };
    {
        let guard = branch
            .vm_mut()
            .host
            .attempt_layer_mut()
            .expect("layer")
            .edit_guard_mut()
            .expect("guard");
        guard.late_resources.push(super::edit::LateResource {
            target: target.clone(),
            whole_sha256: Some([0; 32]),
        });
    }
    let missing = pool
        .capture_staged(&mut branch)
        .expect_err("missing ledger read");
    assert!(
        format!("{missing:?}").contains("DerivedObservationClosure"),
        "{missing:?}"
    );
    {
        let guard = branch
            .vm_mut()
            .host
            .attempt_layer_mut()
            .expect("layer")
            .edit_guard_mut()
            .expect("guard");
        guard.late_resources.clear();
        guard.late_resources.push(super::edit::LateResource {
            target,
            whole_sha256: None,
        });
    }
    let unread = pool
        .capture_staged(&mut branch)
        .expect_err("unread late resource");
    assert!(
        format!("{unread:?}").contains("DerivedObservationClosure"),
        "{unread:?}"
    );
    assert_eq!(pool.len(), 1);
    assert_eq!(pool.staged_len(), 0);
    branch.discard();
    owner.discard();
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn refresh_staged_lifecycle_capacity_cancel_and_single_active() {
    if format_path().is_none() {
        return;
    }
    let source = multi_page_article(6);
    let root = scratch("refresh-staged-lifecycle");
    let run = seed(&source, &root);
    let session = open_field_sensitive_continuity(&run);
    let mut owner = session.start(disk_request()).expect("owner start");
    let mut pool =
        super::retention::SnapshotRetention::new(std::num::NonZeroUsize::new(4).expect("capacity"));
    pause_owner(&mut owner, SnapshotBoundary::EndPreamble);
    let pre = retain_one(&mut pool, &session, &mut owner);
    continue_owner(&mut owner, 1);
    let _page1 = retain_one(&mut pool, &session, &mut owner);
    continue_owner(&mut owner, 2);
    let _page2 = retain_one(&mut pool, &session, &mut owner);
    let early = String::from_utf8(source)
        .expect("utf8")
        .replace("PAGE-02 marker text.", "PAGE-02 earlier text.");
    std::fs::write(run.join("main.tex"), &early).expect("edit");
    session
        .request_source_revision(&disk_request())
        .expect("request");
    let admission = pre
        .1
        .admit_main_suffix_edit(&session, EditedInput::Disk)
        .expect("admission");
    let mut branch = pre.1.instantiate_edited(admission).expect("branch");
    pool.begin_staged(&session, &branch).expect("begin staged");
    assert!(matches!(
        pool.begin_staged(&session, &branch),
        Err(super::retention::StageError::AlreadyActive)
    ));
    for page in 1..=4 {
        continue_owner(&mut branch, page);
        pool.capture_staged(&mut branch).expect("capture staged");
    }
    assert_eq!(pool.staged_len(), 4);
    let before_capacity = pool
        .staged_revision_for_test()
        .expect("checked set revision")
        .clone();
    continue_owner(&mut branch, 5);
    assert!(matches!(
        pool.capture_staged(&mut branch),
        Err(super::retention::StageError::Capacity)
    ));
    assert_eq!(pool.staged_len(), 4);
    assert_eq!(pool.staged_revision_for_test(), Some(&before_capacity));
    assert!(pool.cancel_staged());
    assert!(!pool.has_staged());
    assert_eq!(pool.staged_len(), 0);
    assert_eq!(pool.len(), 3);
    assert_eq!(session.continuity_generation(), Some(0));
    branch.discard();
    owner.discard();
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn refresh_stale_head_refuses_promotion_and_preserves_pool() {
    if format_path().is_none() {
        return;
    }
    let Some((root, session, mut pool, committed)) = staged_small_fixture("refresh-stale-head")
    else {
        return;
    };
    session
        .continuity_owner()
        .expect("owner")
        .borrow_mut()
        .set_head_for_test(3);
    let error = pool
        .promote_staged(&session, &committed)
        .expect_err("stale head must refuse promotion");
    assert!(matches!(error, super::retention::PromoteError::StaleHead));
    assert_eq!(session.continuity_head(), Some(3));
    assert_eq!(session.continuity_generation(), Some(0));
    assert_eq!(pool.generation(), 0);
    assert_eq!(pool.len(), 3);
    assert!(pool.has_staged());
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn refresh_stale_source_refuses_promotion_and_preserves_pool() {
    if format_path().is_none() {
        return;
    }
    let Some((root, session, mut pool, committed)) = staged_small_fixture("refresh-stale-source")
    else {
        return;
    };
    std::fs::write(root.join("run/main.tex"), b"changed source\n").expect("source change");
    let error = pool
        .promote_staged(&session, &committed)
        .expect_err("changed source must refuse promotion");
    assert!(matches!(
        error,
        super::retention::PromoteError::StaleSource(_)
    ));
    assert_eq!(session.continuity_head(), Some(2));
    assert_eq!(session.continuity_generation(), Some(0));
    assert_eq!(pool.generation(), 0);
    assert_eq!(pool.len(), 3);
    assert!(pool.has_staged());
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn refresh_stale_request_refuses_promotion_and_preserves_pool() {
    if format_path().is_none() {
        return;
    }
    let Some((root, session, mut pool, committed)) = staged_small_fixture("refresh-stale-request")
    else {
        return;
    };
    session
        .request_source_revision(&disk_request())
        .expect("new request");
    let error = pool
        .promote_staged(&session, &committed)
        .expect_err("new request must refuse promotion");
    assert!(matches!(
        error,
        super::retention::PromoteError::StaleRequest
    ));
    assert_eq!(session.continuity_head(), Some(2));
    assert_eq!(session.continuity_generation(), Some(0));
    assert_eq!(pool.generation(), 0);
    assert_eq!(pool.len(), 3);
    assert!(pool.has_staged());
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn refresh_stale_world_refuses_promotion_and_preserves_pool() {
    if format_path().is_none() {
        return;
    }
    let Some((root, session, mut pool, committed)) = staged_small_fixture("refresh-stale-world")
    else {
        return;
    };
    let aux = std::fs::read(root.join("run/main.aux")).expect("aux");
    std::fs::write(root.join("run/main.aux"), [aux, b"\n".to_vec()].concat()).expect("aux change");
    let error = pool
        .promote_staged(&session, &committed)
        .expect_err("changed world must refuse promotion");
    assert!(matches!(
        error,
        super::retention::PromoteError::StaleWorld(_)
    ));
    assert_eq!(session.continuity_head(), Some(2));
    assert_eq!(session.continuity_generation(), Some(0));
    assert_eq!(pool.generation(), 0);
    assert_eq!(pool.len(), 3);
    assert!(pool.has_staged());
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn refresh_wrong_branch_seal_preserves_old_pool_and_live_head() {
    if format_path().is_none() {
        return;
    }
    let source = multi_page_article(3);
    let root = scratch("refresh-wrong-seal");
    let run = seed(&source, &root);
    let session = open_field_sensitive_continuity(&run);
    let mut owner = session.start(disk_request()).expect("owner start");
    let mut pool =
        super::retention::SnapshotRetention::new(std::num::NonZeroUsize::new(4).expect("capacity"));
    pause_owner(&mut owner, SnapshotBoundary::EndPreamble);
    let pre = retain_one(&mut pool, &session, &mut owner);
    continue_owner(&mut owner, 1);
    let _page1 = retain_one(&mut pool, &session, &mut owner);
    continue_owner(&mut owner, 2);
    let _page2 = retain_one(&mut pool, &session, &mut owner);
    let old_fingerprints = vec![
        pre.1.fingerprint(),
        _page1.1.fingerprint(),
        _page2.1.fingerprint(),
    ];

    let early = String::from_utf8(source)
        .expect("utf8")
        .replace("PAGE-02 marker text.", "PAGE-02 earlier text.");
    std::fs::write(run.join("main.tex"), &early).expect("edit");
    session
        .request_source_revision(&disk_request())
        .expect("request");
    let admission = pre
        .1
        .admit_main_suffix_edit(&session, EditedInput::Disk)
        .expect("admission");
    let mut branch_a = pre
        .1
        .instantiate_edited(admission.clone())
        .expect("branch A");
    let mut branch_b = pre.1.instantiate_edited(admission).expect("branch B");
    pool.begin_staged(&session, &branch_a)
        .expect("begin staged");
    continue_owner(&mut branch_a, 1);
    pool.capture_staged(&mut branch_a).expect("stage A page1");
    assert!(matches!(
        pool.capture_staged(&mut branch_b),
        Err(super::retention::StageError::DifferentBranch)
    ));
    branch_b.try_continue().expect("finish branch B");
    let committed_b = branch_b.commit().expect("branch B commit");
    assert_eq!(committed_b.continuity_head, Some(1));
    assert!(committed_b.continuity_seal.is_some());
    let error = pool
        .promote_staged(&session, &committed_b)
        .expect_err("other branch seal must not promote");
    assert_eq!(error, super::retention::PromoteError::WrongBranchSeal);
    assert_eq!(session.continuity_head(), Some(1));
    assert_eq!(session.continuity_generation(), Some(0));
    assert_eq!(pool.generation(), 0);
    assert_eq!(pool.len(), 3);
    assert!(pool.has_staged());
    assert_eq!(
        old_fingerprints,
        vec![
            pre.1.fingerprint(),
            _page1.1.fingerprint(),
            _page2.1.fingerprint()
        ]
    );
    assert_eq!(
        session.continuity_owner().expect("owner").borrow().head(),
        1
    );
    branch_a.discard();
    owner.discard();
    let _ = std::fs::remove_dir_all(root);
}

fn edit_source_line(source: &str, line: usize, from: &str, to: &str) -> Vec<u8> {
    let mut lines: Vec<String> = source.lines().map(str::to_string).collect();
    let target = lines.get_mut(line - 1).expect("source line");
    let replaced = target.replacen(from, to, 1);
    assert_ne!(replaced, *target, "line {line} marker must apply");
    *target = replaced;
    let mut out = lines.join("\n");
    if source.ends_with('\n') {
        out.push('\n');
    }
    out.into_bytes()
}

#[test]
fn refresh_real_02010_early_stage_promote_late_selects_new_page() {
    let fixture =
        Path::new("/home/philip/.cache/latex-rs-perf-fontfor-2026-11-14/verification/runs/arxiv-2401.02010/candidate");
    if format_path().is_none() || !fixture.join("main.tex").is_file() {
        eprintln!("skipping real 02010 refresh: fixture/format missing");
        return;
    }
    let source = std::fs::read_to_string(fixture.join("main.tex")).expect("02010 source");
    let root = scratch("refresh-real-02010");
    let run = root.join("run");
    copy_tree_preserving(fixture, &run);
    let session = open_field_sensitive_continuity(&run);
    let mut owner = session.start(disk_request()).expect("P0 start");
    inject_refresh_job(&mut owner);
    let run_token = owner.run_token().expect("run token").clone();
    let mut pool =
        super::retention::SnapshotRetention::new(std::num::NonZeroUsize::new(4).expect("capacity"));
    pause_owner(&mut owner, SnapshotBoundary::EndPreamble);
    let pre = retain_one(&mut pool, &session, &mut owner);
    continue_owner(&mut owner, 10);
    let _ten = retain_one(&mut pool, &session, &mut owner);
    continue_owner(&mut owner, 20);
    let _twenty = retain_one(&mut pool, &session, &mut owner);
    continue_owner(&mut owner, 25);
    let _twentyfive = retain_one(&mut pool, &session, &mut owner);
    assert_eq!(pool.len(), 4);

    let p0_oracle_dir = root.join("oracle-p0");
    copy_tree_preserving(&run, &p0_oracle_dir);
    let p0_oracle = clean_oracle(&p0_oracle_dir, "02010 P0 oracle");
    owner.try_continue().expect("finish 02010 P0");
    let p0_artifacts = super::snapshot_tests::artifacts(&mut owner);
    let p0_terminal = super::snapshot_tests::terminal(&owner);
    let p0_status = owner.status();
    let p0 = owner.commit().expect("02010 P0 commit");
    assert_oracle(
        &p0_artifacts,
        &p0_terminal,
        p0_status,
        &p0_oracle,
        "02010 P0",
    );
    assert_durable_outputs(&run, &p0_artifacts, &p0, "P0 durable");
    let p0_inodes = output_inodes(&run, &p0_artifacts);
    assert_eq!(p0.continuity_head, Some(1));

    let early = edit_source_line(&source, 178, "classical", "classic01");
    std::fs::write(run.join("main.tex"), &early).expect("early 02010 edit");
    let early_oracle_dir = root.join("oracle-early");
    copy_tree_preserving(&run, &early_oracle_dir);
    let early_oracle = clean_oracle(&early_oracle_dir, "02010 early oracle");
    session
        .request_source_revision(&disk_request())
        .expect("early request");
    let (selected_id, selected) = match pool.select(&session, &run_token, EditedInput::Disk) {
        super::retention::SelectionOutcome::Selected(selected) => (selected.id.clone(), selected),
        super::retention::SelectionOutcome::NotSelected(failure) => {
            panic!("02010 early selection failed: {failure:?}")
        }
    };
    assert_eq!(selected_id, pre.0, "02010 early edit must select preamble");
    let mut branch = selected.instantiate().expect("02010 early branch");
    pool.begin_staged(&session, &branch)
        .expect("02010 begin staged");
    continue_owner(&mut branch, 10);
    pool.capture_staged(&mut branch).expect("02010 stage page10");
    continue_owner(&mut branch, 20);
    pool.capture_staged(&mut branch).expect("02010 stage page20");
    continue_owner(&mut branch, 25);
    pool.capture_staged(&mut branch).expect("02010 stage page25");
    branch.try_continue().expect("finish 02010 early branch");
    let early_artifacts = super::snapshot_tests::artifacts(&mut branch);
    let early_terminal = super::snapshot_tests::terminal(&branch);
    let early_status = branch.status();
    let early_commit = branch.commit().expect("02010 early commit");
    assert_oracle(
        &early_artifacts,
        &early_terminal,
        early_status,
        &early_oracle,
        "02010 early",
    );
    assert_durable_outputs(&run, &early_artifacts, &early_commit, "early durable");
    assert_eq!(p0_inodes, output_inodes(&run, &early_artifacts));
    assert_eq!(early_commit.continuity_head, Some(2));
    assert!(early_commit.continuity_seal.is_some());
    pool.promote_staged(&session, &early_commit)
        .expect("02010 promotion");
    assert_eq!(session.continuity_generation(), Some(1));

    let late = edit_source_line(
        &std::fs::read_to_string(run.join("main.tex")).expect("early source"),
        1520,
        "variety",
        "varie01",
    );
    std::fs::write(run.join("main.tex"), &late).expect("late 02010 edit");
    let late_oracle_dir = root.join("oracle-late");
    copy_tree_preserving(&run, &late_oracle_dir);
    let late_oracle = clean_oracle(&late_oracle_dir, "02010 late oracle");
    session
        .request_source_revision(&disk_request())
        .expect("late request");
    let (_, selected) = match pool.select(&session, &run_token, EditedInput::Disk) {
        super::retention::SelectionOutcome::Selected(selected) => (selected.id.clone(), selected),
        super::retention::SelectionOutcome::NotSelected(failure) => {
            panic!("02010 late selection failed: {failure:?}")
        }
    };
    save_late_selection(&root, &selected.snapshot);
    assert!(selected.snapshot.staged.is_some());
    let mut late_branch = selected.instantiate().expect("02010 late branch");
    late_branch
        .try_continue()
        .expect("finish 02010 late branch");
    let late_artifacts = super::snapshot_tests::artifacts(&mut late_branch);
    let late_terminal = super::snapshot_tests::terminal(&late_branch);
    let late_status = late_branch.status();
    let late_commit = late_branch.commit().expect("02010 late commit");
    assert_oracle(
        &late_artifacts,
        &late_terminal,
        late_status,
        &late_oracle,
        "02010 late",
    );
    assert_durable_outputs(&run, &late_artifacts, &late_commit, "late durable");
    assert_eq!(p0_inodes, output_inodes(&run, &late_artifacts));
    assert_eq!(late_commit.continuity_head, Some(3));
    assert_eq!(session.continuity_generation(), Some(1));
    retain_refresh_proof(&root, "real-02010");
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn refresh_real_02010_two_promotions_selects_new_c2_page25() {
    let fixture =
        Path::new("/home/philip/.cache/latex-rs-perf-fontfor-2026-11-14/verification/runs/arxiv-2401.02010/candidate");
    assert!(format_path().is_some(), "real control requires genuine format");
    assert!(
        fixture.join("main.tex").is_file(),
        "real 02010 fixture is required for the claimed P2 control"
    );
    let source = std::fs::read_to_string(fixture.join("main.tex")).expect("02010 source");
    let root = scratch("refresh-real-02010-g2");
    let run = root.join("run");
    copy_tree_preserving(fixture, &run);
    let session = open_field_sensitive_continuity(&run);
    let mut owner = session.start(disk_request()).expect("P0 start");
    inject_refresh_job(&mut owner);
    let run_token = owner.run_token().expect("run token").clone();
    let mut pool =
        super::retention::SnapshotRetention::new(std::num::NonZeroUsize::new(4).expect("capacity"));
    pause_owner(&mut owner, SnapshotBoundary::EndPreamble);
    let pre = retain_one(&mut pool, &session, &mut owner);
    continue_owner(&mut owner, 10);
    retain_one(&mut pool, &session, &mut owner);
    continue_owner(&mut owner, 20);
    retain_one(&mut pool, &session, &mut owner);
    continue_owner(&mut owner, 25);
    retain_one(&mut pool, &session, &mut owner);
    assert_eq!(pool.len(), 4);

    let mut aux_facts = String::new();
    let aux_sha = |run: &Path| {
        crate::checkpoint::sha256(&std::fs::read(run.join("main.aux")).expect("aux"))
    };
    let p0_oracle_dir = root.join("oracle-p0");
    copy_tree_preserving(&run, &p0_oracle_dir);
    let p0_oracle = clean_oracle(&p0_oracle_dir, "02010-g2 P0 oracle");
    aux_facts.push_str(&format!("P0 before {:x?}\n", aux_sha(&run)));
    owner.try_continue().expect("finish P0");
    let p0_artifacts = super::snapshot_tests::artifacts(&mut owner);
    let p0_terminal = super::snapshot_tests::terminal(&owner);
    let p0_status = owner.status();
    let p0 = owner.commit().expect("P0 commit");
    assert_oracle(
        &p0_artifacts,
        &p0_terminal,
        p0_status,
        &p0_oracle,
        "02010-g2 P0",
    );
    assert_durable_outputs(&run, &p0_artifacts, &p0, "02010-g2 P0 durable");
    let p0_inodes = output_inodes(&run, &p0_artifacts);
    aux_facts.push_str(&format!("P0 after {:x?}\n", aux_sha(&run)));
    assert_eq!(p0.continuity_head, Some(1));

    let early1 = edit_source_line(&source, 178, "classical", "classic01");
    std::fs::write(run.join("main.tex"), &early1).expect("early1 edit");
    let early1_oracle_dir = root.join("oracle-early1");
    copy_tree_preserving(&run, &early1_oracle_dir);
    let early1_oracle = clean_oracle(&early1_oracle_dir, "02010-g2 early1 oracle");
    aux_facts.push_str(&format!("early1 before {:x?}\n", aux_sha(&run)));
    session
        .request_source_revision(&disk_request())
        .expect("early1 request");
    let (selected_id, selected) = match pool.select(&session, &run_token, EditedInput::Disk) {
        super::retention::SelectionOutcome::Selected(selected) => (selected.id.clone(), selected),
        super::retention::SelectionOutcome::NotSelected(failure) => {
            panic!("02010-g2 early1 selection failed: {failure:?}")
        }
    };
    assert_eq!(selected_id, pre.0, "early1 must select original preamble");
    assert_eq!(selected.snapshot.captured_vm().total_pages, 0);
    let mut early1_branch = selected.instantiate().expect("early1 branch");
    pool.begin_staged(&session, &early1_branch)
        .expect("early1 begin staged");
    pool.capture_staged(&mut early1_branch)
        .expect("early1 derived preamble");
    continue_owner(&mut early1_branch, 10);
    pool.capture_staged(&mut early1_branch).expect("early1 page10");
    continue_owner(&mut early1_branch, 20);
    pool.capture_staged(&mut early1_branch).expect("early1 page20");
    continue_owner(&mut early1_branch, 25);
    pool.capture_staged(&mut early1_branch).expect("early1 page25");
    assert_eq!(pool.staged_len(), 4);
    early1_branch.try_continue().expect("finish early1");
    let early1_artifacts = super::snapshot_tests::artifacts(&mut early1_branch);
    let early1_terminal = super::snapshot_tests::terminal(&early1_branch);
    let early1_status = early1_branch.status();
    let early1_commit = early1_branch.commit().expect("early1 commit");
    assert_oracle(
        &early1_artifacts,
        &early1_terminal,
        early1_status,
        &early1_oracle,
        "02010-g2 early1",
    );
    assert_durable_outputs(&run, &early1_artifacts, &early1_commit, "02010-g2 early1 durable");
    assert_eq!(p0_inodes, output_inodes(&run, &early1_artifacts));
    aux_facts.push_str(&format!("early1 after {:x?}\n", aux_sha(&run)));
    assert_eq!(early1_commit.continuity_head, Some(2));
    pool.promote_staged(&session, &early1_commit)
        .expect("02010 early1 promotion");
    assert_eq!(session.continuity_generation(), Some(1));
    let installed_g1 = pool
        .affinity_revision_for_test()
        .expect("g1 revision")
        .clone();

    let late1 = edit_source_line(
        &std::fs::read_to_string(run.join("main.tex")).expect("early1 source"),
        1520,
        "variety",
        "varie01",
    );
    std::fs::write(run.join("main.tex"), &late1).expect("late1 edit");
    let late1_oracle_dir = root.join("oracle-late1");
    copy_tree_preserving(&run, &late1_oracle_dir);
    let late1_oracle = clean_oracle(&late1_oracle_dir, "02010-g2 late1 oracle");
    aux_facts.push_str(&format!("late1 before {:x?}\n", aux_sha(&run)));
    session
        .request_source_revision(&disk_request())
        .expect("late1 request");
    let (_, selected) = match pool.select(&session, &run_token, EditedInput::Disk) {
        super::retention::SelectionOutcome::Selected(selected) => (selected.id.clone(), selected),
        super::retention::SelectionOutcome::NotSelected(failure) => {
            panic!("02010-g2 late1 selection failed: {failure:?}")
        }
    };
    assert_eq!(selected.snapshot.captured_vm().total_pages, 25);
    save_selection_facts(&root, "late1-selection.txt", &selected.snapshot, 25, 1);
    let mut late1_branch = selected.instantiate().expect("late1 branch");
    late1_branch.try_continue().expect("finish late1");
    let late1_artifacts = super::snapshot_tests::artifacts(&mut late1_branch);
    let late1_terminal = super::snapshot_tests::terminal(&late1_branch);
    let late1_status = late1_branch.status();
    let late1_commit = late1_branch.commit().expect("late1 commit");
    assert_oracle(
        &late1_artifacts,
        &late1_terminal,
        late1_status,
        &late1_oracle,
        "02010-g2 late1",
    );
    assert_durable_outputs(&run, &late1_artifacts, &late1_commit, "02010-g2 late1 durable");
    assert_eq!(p0_inodes, output_inodes(&run, &late1_artifacts));
    aux_facts.push_str(&format!("late1 after {:x?}\n", aux_sha(&run)));
    assert_eq!(late1_commit.continuity_head, Some(3));
    assert_eq!(session.continuity_generation(), Some(1));

    let early2 = edit_source_line(
        &std::fs::read_to_string(run.join("main.tex")).expect("late1 source"),
        178,
        "classic01",
        "classic02",
    );
    std::fs::write(run.join("main.tex"), &early2).expect("early2 edit");
    let early2_oracle_dir = root.join("oracle-early2");
    copy_tree_preserving(&run, &early2_oracle_dir);
    let early2_oracle = clean_oracle(&early2_oracle_dir, "02010-g2 early2 oracle");
    aux_facts.push_str(&format!("early2 before {:x?}\n", aux_sha(&run)));
    session
        .request_source_revision(&disk_request())
        .expect("early2 request");
    let (_, selected) = match pool.select(&session, &run_token, EditedInput::Disk) {
        super::retention::SelectionOutcome::Selected(selected) => (selected.id.clone(), selected),
        super::retention::SelectionOutcome::NotSelected(failure) => {
            panic!("02010-g2 early2 selection failed: {failure:?}")
        }
    };
    assert_eq!(selected.snapshot.captured_vm().total_pages, 0);
    assert_eq!(
        revision_from_snapshot(&selected.snapshot).expect("C1 preamble witness"),
        installed_g1
    );
    save_selection_facts(&root, "early2-selection.txt", &selected.snapshot, 0, 1);
    let mut early2_branch = selected.instantiate().expect("early2 branch");
    pool.begin_staged(&session, &early2_branch)
        .expect("early2 begin staged");
    pool.capture_staged(&mut early2_branch)
        .expect("early2 derived preamble");
    continue_owner(&mut early2_branch, 10);
    pool.capture_staged(&mut early2_branch).expect("early2 page10");
    continue_owner(&mut early2_branch, 20);
    pool.capture_staged(&mut early2_branch).expect("early2 page20");
    continue_owner(&mut early2_branch, 25);
    pool.capture_staged(&mut early2_branch).expect("early2 page25");
    assert_eq!(pool.staged_len(), 4);
    early2_branch.try_continue().expect("finish early2");
    let early2_artifacts = super::snapshot_tests::artifacts(&mut early2_branch);
    let early2_terminal = super::snapshot_tests::terminal(&early2_branch);
    let early2_status = early2_branch.status();
    let early2_commit = early2_branch.commit().expect("early2 commit");
    assert_oracle(
        &early2_artifacts,
        &early2_terminal,
        early2_status,
        &early2_oracle,
        "02010-g2 early2",
    );
    assert_durable_outputs(&run, &early2_artifacts, &early2_commit, "02010-g2 early2 durable");
    assert_eq!(p0_inodes, output_inodes(&run, &early2_artifacts));
    aux_facts.push_str(&format!("early2 after {:x?}\n", aux_sha(&run)));
    assert_eq!(early2_commit.continuity_head, Some(4));
    pool.promote_staged(&session, &early2_commit)
        .expect("02010 early2 promotion");
    assert_eq!(session.continuity_generation(), Some(2));
    let installed_g2 = pool
        .affinity_revision_for_test()
        .expect("g2 revision")
        .clone();
    assert_eq!(installed_g2.generation, 2);

    let late2 = edit_source_line(
        &std::fs::read_to_string(run.join("main.tex")).expect("early2 source"),
        1520,
        "varie01",
        "varie02",
    );
    std::fs::write(run.join("main.tex"), &late2).expect("late2 edit");
    let late2_oracle_dir = root.join("oracle-late2");
    copy_tree_preserving(&run, &late2_oracle_dir);
    let late2_oracle = clean_oracle(&late2_oracle_dir, "02010-g2 late2 oracle");
    aux_facts.push_str(&format!("late2 before {:x?}\n", aux_sha(&run)));
    session
        .request_source_revision(&disk_request())
        .expect("late2 request");
    let (_, selected) = match pool.select(&session, &run_token, EditedInput::Disk) {
        super::retention::SelectionOutcome::Selected(selected) => (selected.id.clone(), selected),
        super::retention::SelectionOutcome::NotSelected(failure) => {
            panic!("02010-g2 late2 selection failed: {failure:?}")
        }
    };
    assert_eq!(selected.snapshot.captured_vm().total_pages, 25);
    assert_eq!(
        revision_from_snapshot(&selected.snapshot).expect("C2 page25 witness"),
        installed_g2
    );
    save_selection_facts(&root, "late2-selection.txt", &selected.snapshot, 25, 2);
    let mut late2_branch = selected.instantiate().expect("late2 branch");
    late2_branch.try_continue().expect("finish late2");
    let late2_artifacts = super::snapshot_tests::artifacts(&mut late2_branch);
    let late2_terminal = super::snapshot_tests::terminal(&late2_branch);
    let late2_status = late2_branch.status();
    let late2_commit = late2_branch.commit().expect("late2 commit");
    assert_oracle(
        &late2_artifacts,
        &late2_terminal,
        late2_status,
        &late2_oracle,
        "02010-g2 late2",
    );
    assert_durable_outputs(&run, &late2_artifacts, &late2_commit, "02010-g2 late2 durable");
    assert_eq!(p0_inodes, output_inodes(&run, &late2_artifacts));
    aux_facts.push_str(&format!("late2 after {:x?}\n", aux_sha(&run)));
    assert_eq!(late2_commit.continuity_head, Some(5));
    assert_eq!(session.continuity_head(), Some(5));
    assert_eq!(session.continuity_request_epoch(), Some(5));
    assert_eq!(session.continuity_generation(), Some(2));
    std::fs::write(root.join("aux-facts.txt"), aux_facts).unwrap();
    retain_refresh_proof(&root, "real-02010-g2");
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn refresh_green_stages_early_branch_promotes_and_selects_next_page() {
    if format_path().is_none() {
        eprintln!("skipping refresh green: no genuine format");
        return;
    }
    let source = multi_page_article(27);
    let root = scratch("refresh-green");
    let run = seed(&source, &root);
    let session = open_field_sensitive_continuity(&run);
    let mut owner = session.start(disk_request()).expect("P0 start");
    inject_refresh_job(&mut owner);
    let run_token = owner.run_token().expect("run token").clone();
    let mut pool =
        super::retention::SnapshotRetention::new(std::num::NonZeroUsize::new(4).expect("capacity"));
    let mut original = Vec::new();

    pause_owner(&mut owner, SnapshotBoundary::EndPreamble);
    original.push(retain_one(&mut pool, &session, &mut owner));
    continue_owner(&mut owner, 10);
    original.push(retain_one(&mut pool, &session, &mut owner));
    continue_owner(&mut owner, 20);
    original.push(retain_one(&mut pool, &session, &mut owner));
    continue_owner(&mut owner, 25);
    original.push(retain_one(&mut pool, &session, &mut owner));
    assert_eq!(pool.len(), 4);
    let original_fingerprints: Vec<_> = original
        .iter()
        .map(|(_, snapshot)| snapshot.fingerprint())
        .collect();
    let old_ids: Vec<_> = original.iter().map(|(id, _)| id.clone()).collect();
    let original_source = match &original[0].1.edit_baseline {
        EditSnapshotBaseline::Available { source, .. } => source.clone(),
        other => panic!("original baseline: {other:?}"),
    };
    let original_witness = SourceRevisionWitness::original(&original_source);

    let p0_oracle_dir = root.join("oracle-p0");
    copy_tree_preserving(&run, &p0_oracle_dir);
    let p0_oracle = clean_oracle(&p0_oracle_dir, "P0 oracle");
    owner.try_continue().expect("finish P0");
    let p0_artifacts = super::snapshot_tests::artifacts(&mut owner);
    let p0_terminal = super::snapshot_tests::terminal(&owner);
    let p0_status = owner.status();
    let p0 = owner.commit().expect("P0 commit");
    assert_oracle(&p0_artifacts, &p0_terminal, p0_status, &p0_oracle, "P0");
    assert_durable_outputs(&run, &p0_artifacts, &p0, "P0 durable");
    let p0_inodes = output_inodes(&run, &p0_artifacts);
    assert_eq!(p0.continuity_head, Some(1));
    assert_eq!(session.continuity_generation(), Some(0));

    // Generation 1, early1: select the original preamble and stage the DERIVED
    // PREAMBLE immediately while the branch is still paused there, then the
    // actual page10/20/25 captures; cap 4 total.
    let early = String::from_utf8(source.clone())
        .expect("source utf8")
        .replace("PAGE-02 marker text.", "PAGE-02 earlier text.");
    assert_ne!(early.as_bytes(), source);
    std::fs::write(run.join("main.tex"), &early).expect("early edit");
    let early_oracle_dir = root.join("oracle-early");
    copy_tree_preserving(&run, &early_oracle_dir);
    let early_oracle = clean_oracle(&early_oracle_dir, "early oracle");
    session
        .request_source_revision(&disk_request())
        .expect("early request");

    let (selected_id, selected) = match pool.select(&session, &run_token, EditedInput::Disk) {
        super::retention::SelectionOutcome::Selected(selected) => (selected.id.clone(), selected),
        super::retention::SelectionOutcome::NotSelected(failure) => {
            panic!("early selection failed: {failure:?}")
        }
    };
    assert_eq!(
        selected_id, original[0].0,
        "early edit must select preamble"
    );
    let mut branch = selected.instantiate().expect("early branch");
    assert_eq!(branch.parent_revision(), Some(&original_witness));
    pool.begin_staged(&session, &branch)
        .expect("begin staged set");
    assert_eq!(pool.staged_parent_revision_for_test(), Some(&original_witness));
    assert_eq!(branch.status().pages, 0);
    pool.capture_staged(&mut branch)
        .expect("stage derived preamble immediately");
    continue_owner(&mut branch, 10);
    pool.capture_staged(&mut branch).expect("stage page10");
    continue_owner(&mut branch, 20);
    pool.capture_staged(&mut branch).expect("stage page20");
    continue_owner(&mut branch, 25);
    pool.capture_staged(&mut branch).expect("stage page25");
    assert_eq!(pool.staged_len(), 4);
    let c1_revision = pool
        .staged_revision_for_test()
        .expect("checked C1 revision")
        .clone();
    assert_eq!(
        branch
            .observation_ledger()
            .expect("ledger")
            .entries()
            .iter()
            .filter(|event| matches!(event, Observation::SourceOpen { file_index: 0, .. }))
            .count(),
        1,
        "no fabricated SourceOpen"
    );
    assert_eq!(c1_revision.generation, 1);
    match &c1_revision.provenance {
        SourceRevisionProvenance::DerivedFromEdit {
            parent_generation,
            parent_raw_sha256,
            admitted_raw_sha256,
            original_raw_sha256,
            ..
        } => {
            assert_eq!(*parent_generation, 0);
            assert_eq!(*parent_raw_sha256, original_source.raw_sha256);
            assert_eq!(*admitted_raw_sha256, crate::checkpoint::sha256(early.as_bytes()));
            assert_eq!(*original_raw_sha256, original_source.raw_sha256);
        }
        other => panic!("C1 provenance: {other:?}"),
    }
    branch.try_continue().expect("finish early branch");
    let early_artifacts = super::snapshot_tests::artifacts(&mut branch);
    let early_terminal = super::snapshot_tests::terminal(&branch);
    let early_status = branch.status();
    let early_commit = branch.commit().expect("early branch commit");
    assert_oracle(
        &early_artifacts,
        &early_terminal,
        early_status,
        &early_oracle,
        "early",
    );
    assert_durable_outputs(&run, &early_artifacts, &early_commit, "early durable");
    assert_eq!(p0_inodes, output_inodes(&run, &early_artifacts));
    assert_eq!(early_commit.continuity_head, Some(2));
    let early_seal = early_commit.continuity_seal.as_ref().expect("early seal");
    assert_eq!(early_seal.head_before(), 1);
    assert_eq!(early_seal.head_after(), 2);
    assert_eq!(early_seal.request_epoch(), 2);
    assert_eq!(early_seal.generation(), 0);
    assert_eq!(
        early_seal.source_sha256(),
        crate::checkpoint::sha256(early.as_bytes())
    );
    let stale_lease = match pool.select(&session, &run_token, EditedInput::Disk) {
        super::retention::SelectionOutcome::Selected(selected) => selected,
        super::retention::SelectionOutcome::NotSelected(failure) => {
            panic!("pre-promotion old lease selection failed: {failure:?}")
        }
    };
    let stale_ticket = stale_lease
        .admission
        .continuity
        .as_ref()
        .expect("old lease continuity admission")
        .ticket
        .clone();
    let generation = pool
        .promote_staged(&session, &early_commit)
        .expect("seal-bound first promotion");
    assert_eq!(generation, 1);
    assert_eq!(session.continuity_generation(), Some(1));
    assert_eq!(session.continuity_head(), Some(2));
    assert_eq!(session.continuity_request_epoch(), Some(2));
    assert_eq!(pool.generation(), 1);
    assert!(!pool.has_staged());
    let installed_g1 = pool
        .affinity_revision_for_test()
        .expect("installed g1 revision")
        .clone();
    assert_eq!(installed_g1, c1_revision);
    assert_eq!(installed_g1.anchor(), original_witness.anchor());
    assert_eq!(installed_g1.current_raw(), (early.len() as u64, crate::checkpoint::sha256(early.as_bytes())));
    assert!(matches!(
        pool.remove(&old_ids[0]),
        Err(super::retention::RemoveError::WrongPool)
    ));
    assert!(matches!(
        session
            .continuity_owner()
            .expect("owner")
            .borrow()
            .check_publication(&stale_ticket),
        Err(ContinuityError::StaleGeneration { .. })
    ));
    let durable_before_stale_lease = super::snapshot_tests::record_files(&run);
    assert!(
        matches!(stale_lease.instantiate(), Err(SnapshotError::Unsupported(ref message))
        if message.contains("stale checkpoint generation"))
    );
    assert_eq!(
        durable_before_stale_lease,
        super::snapshot_tests::record_files(&run)
    );
    assert!(matches!(
        pool.promote_staged(&session, &early_commit),
        Err(super::retention::PromoteError::NoStaged)
    ));
    let after_fingerprints: Vec<_> = original
        .iter()
        .map(|(_, snapshot)| snapshot.fingerprint())
        .collect();
    assert_eq!(original_fingerprints, after_fingerprints);

    // Late1: select the new C1 page25, commit only (no staged set).  The same
    // generation-1 positive guard is exercised, then cancelled before commit.
    let late = std::fs::read_to_string(run.join("main.tex"))
        .expect("early source")
        .replace("PAGE-27 marker text.", "PAGE-27 later text.");
    std::fs::write(run.join("main.tex"), &late).expect("late edit");
    let late_oracle_dir = root.join("oracle-late");
    copy_tree_preserving(&run, &late_oracle_dir);
    let late_oracle = clean_oracle(&late_oracle_dir, "late oracle");
    session
        .request_source_revision(&disk_request())
        .expect("late request");
    let (late1_id, selected) = match pool.select(&session, &run_token, EditedInput::Disk) {
        super::retention::SelectionOutcome::Selected(selected) => (selected.id.clone(), selected),
        super::retention::SelectionOutcome::NotSelected(failure) => {
            panic!("late selection failed: {failure:?}")
        }
    };
    save_late_selection(&root, &selected.snapshot);
    assert!(
        selected.snapshot.staged.is_some(),
        "next late edit must select a promoted staged checkpoint"
    );
    assert_eq!(
        selected
            .snapshot
            .continuity
            .as_ref()
            .expect("staged continuity")
            .capture_generation,
        1
    );
    let late1_snapshot = std::sync::Arc::clone(&selected.snapshot);
    let late1_admission = selected.admission.clone();
    let late1_fingerprint = selected.snapshot.fingerprint();
    let mut late_branch = selected.instantiate().expect("late branch");
    pool.begin_staged(&session, &late_branch)
        .expect("positive g1 staging guard");
    assert_eq!(pool.staged_parent_revision_for_test(), Some(&installed_g1));
    assert!(pool.cancel_staged(), "late1 remains commit-only");
    late_branch.try_continue().expect("finish late branch");
    let late_artifacts = super::snapshot_tests::artifacts(&mut late_branch);
    let late_terminal = super::snapshot_tests::terminal(&late_branch);
    let late_status = late_branch.status();
    let late_commit = late_branch.commit().expect("late branch commit");
    assert_oracle(
        &late_artifacts,
        &late_terminal,
        late_status,
        &late_oracle,
        "late",
    );
    assert_durable_outputs(&run, &late_artifacts, &late_commit, "late durable");
    assert_eq!(p0_inodes, output_inodes(&run, &late_artifacts));
    assert_eq!(late_commit.continuity_head, Some(3));
    assert_eq!(session.continuity_head(), Some(3));
    assert_eq!(session.continuity_request_epoch(), Some(3));
    assert_eq!(session.continuity_generation(), Some(1));

    // Generation 2, early2: select the promoted C1 preamble, stage its derived
    // preamble immediately and then actual 10/20/25; promote only after exact
    // oracle+commit.
    let early2 = std::fs::read_to_string(run.join("main.tex"))
        .expect("late source")
        .replace("PAGE-03 marker text.", "PAGE-03 second text.");
    std::fs::write(run.join("main.tex"), &early2).expect("second early edit");
    let early2_oracle_dir = root.join("oracle-early2");
    copy_tree_preserving(&run, &early2_oracle_dir);
    let early2_oracle = clean_oracle(&early2_oracle_dir, "early2 oracle");
    session
        .request_source_revision(&disk_request())
        .expect("second early request");
    let (_, selected) = match pool.select(&session, &run_token, EditedInput::Disk) {
        super::retention::SelectionOutcome::Selected(selected) => (selected.id.clone(), selected),
        super::retention::SelectionOutcome::NotSelected(failure) => {
            panic!("second early selection failed: {failure:?}")
        }
    };
    assert_eq!(selected.snapshot.captured_vm().total_pages, 0);
    assert_eq!(
        selected.snapshot.staged.as_ref().expect("staged").to_generation,
        1
    );
    assert_eq!(
        revision_from_snapshot(&selected.snapshot).expect("checked C1 preamble witness"),
        installed_g1
    );
    save_selection_facts(&root, "early2-selection.txt", &selected.snapshot, 0, 1);
    let mut second = selected.instantiate().expect("second early branch");
    assert_eq!(second.parent_revision(), Some(&installed_g1));
    second.set_parent_revision_for_test(Some(original_witness.clone()));
    assert!(matches!(
        pool.begin_staged(&session, &second),
        Err(super::retention::StageError::Unsupported(_))
    ));
    assert!(!pool.has_staged());
    second.set_parent_revision_for_test(Some(installed_g1.clone()));
    pool.begin_staged(&session, &second)
        .expect("exact g1 parent opens early2 staging");
    assert_eq!(pool.staged_parent_revision_for_test(), Some(&installed_g1));
    assert_eq!(second.status().pages, 0);
    pool.capture_staged(&mut second)
        .expect("stage derived C2 preamble immediately");
    continue_owner(&mut second, 10);
    pool.capture_staged(&mut second).expect("stage C2 page10");
    continue_owner(&mut second, 20);
    pool.capture_staged(&mut second).expect("stage C2 page20");
    continue_owner(&mut second, 25);
    pool.capture_staged(&mut second).expect("stage C2 page25");
    assert_eq!(pool.staged_len(), 4);
    let c2_revision = pool
        .staged_revision_for_test()
        .expect("checked C2 revision")
        .clone();
    assert_eq!(
        second
            .observation_ledger()
            .expect("ledger")
            .entries()
            .iter()
            .filter(|event| matches!(event, Observation::SourceOpen { file_index: 0, .. }))
            .count(),
        1,
        "the original SourceOpen remains the only physical receipt"
    );
    assert_eq!(c2_revision.generation, 2);
    match &c2_revision.provenance {
        SourceRevisionProvenance::DerivedFromEdit {
            parent_generation,
            parent_raw_sha256,
            admitted_raw_sha256,
            original_raw_sha256,
            original_translated_lines_sha256,
            original_line_count,
            ..
        } => {
            assert_eq!(*parent_generation, 1);
            assert_eq!(*parent_raw_sha256, crate::checkpoint::sha256(early.as_bytes()));
            assert_eq!(*admitted_raw_sha256, crate::checkpoint::sha256(early2.as_bytes()));
            assert_eq!(*original_raw_sha256, original_source.raw_sha256);
            assert_eq!(*original_translated_lines_sha256, original_source.translated_lines_sha256);
            assert_eq!(*original_line_count, original_source.line_count);
        }
        other => panic!("C2 provenance: {other:?}"),
    }
    second.try_continue().expect("finish second early branch");
    let second_artifacts = super::snapshot_tests::artifacts(&mut second);
    let second_terminal = super::snapshot_tests::terminal(&second);
    let second_status = second.status();
    let second_commit = second.commit().expect("second early commit");
    assert_oracle(
        &second_artifacts,
        &second_terminal,
        second_status,
        &early2_oracle,
        "early2",
    );
    assert_durable_outputs(&run, &second_artifacts, &second_commit, "early2 durable");
    assert_eq!(p0_inodes, output_inodes(&run, &second_artifacts));
    assert_eq!(second_commit.continuity_head, Some(4));
    let second_seal = second_commit
        .continuity_seal
        .as_ref()
        .expect("second seal");
    assert_eq!(second_seal.head_before(), 3);
    assert_eq!(second_seal.head_after(), 4);
    assert_eq!(second_seal.request_epoch(), 4);
    assert_eq!(second_seal.generation(), 1);

    // Wrong branch seal and retired g1 lease fail closed without changing the
    // live post-commit head or the staged set.
    let durable_before_wrong_seal = super::snapshot_tests::record_files(&run);
    assert_eq!(
        pool.promote_staged(&session, &late_commit)
            .expect_err("late1 seal must not promote the C2 set"),
        super::retention::PromoteError::WrongBranchSeal
    );
    assert_eq!(session.continuity_head(), Some(4));
    assert_eq!(session.continuity_generation(), Some(1));
    assert_eq!(pool.generation(), 1);
    assert_eq!(pool.staged_len(), 4);
    assert_eq!(
        durable_before_wrong_seal,
        super::snapshot_tests::record_files(&run)
    );
    let generation = pool
        .promote_staged(&session, &second_commit)
        .expect("seal-bound second promotion");
    assert_eq!(generation, 2);
    assert_eq!(session.continuity_generation(), Some(2));
    assert_eq!(session.continuity_head(), Some(4));
    assert_eq!(session.continuity_request_epoch(), Some(4));
    assert_eq!(pool.generation(), 2);
    assert!(!pool.has_staged());
    let installed_g2 = pool
        .affinity_revision_for_test()
        .expect("installed g2 revision")
        .clone();
    assert_eq!(installed_g2, c2_revision);
    assert_eq!(installed_g2.anchor(), original_witness.anchor());
    assert!(matches!(
        pool.remove(&late1_id),
        Err(super::retention::RemoveError::WrongPool)
    ));
    let durable_before_retired = super::snapshot_tests::record_files(&run);
    assert!(
        matches!(late1_snapshot.instantiate_edited(late1_admission), Err(SnapshotError::Unsupported(ref message))
        if message.contains("stale checkpoint generation"))
    );
    assert_eq!(
        durable_before_retired,
        super::snapshot_tests::record_files(&run)
    );
    assert_eq!(late1_snapshot.fingerprint(), late1_fingerprint);

    // Late2 must select the NEW C2 page25, never the retired C1 page25 or the
    // preamble, and publish the exact prepass ordinary oracle.
    let late2 = std::fs::read_to_string(run.join("main.tex"))
        .expect("second early source")
        .replace("PAGE-27 later text.", "PAGE-27 final text.");
    std::fs::write(run.join("main.tex"), &late2).expect("second late edit");
    let late2_oracle_dir = root.join("oracle-late2");
    copy_tree_preserving(&run, &late2_oracle_dir);
    let late2_oracle = clean_oracle(&late2_oracle_dir, "late2 oracle");
    session
        .request_source_revision(&disk_request())
        .expect("second late request");
    let (_, selected) = match pool.select(&session, &run_token, EditedInput::Disk) {
        super::retention::SelectionOutcome::Selected(selected) => (selected.id.clone(), selected),
        super::retention::SelectionOutcome::NotSelected(failure) => {
            panic!("late2 selection failed: {failure:?}")
        }
    };
    assert_eq!(selected.snapshot.captured_vm().total_pages, 25);
    assert_eq!(
        revision_from_snapshot(&selected.snapshot).expect("checked C2 page25 witness"),
        installed_g2
    );
    save_selection_facts(&root, "late2-selection.txt", &selected.snapshot, 25, 2);
    let mut late2_branch = selected.instantiate().expect("late2 branch");
    late2_branch
        .try_continue()
        .expect("finish late2 branch");
    let late2_artifacts = super::snapshot_tests::artifacts(&mut late2_branch);
    let late2_terminal = super::snapshot_tests::terminal(&late2_branch);
    let late2_status = late2_branch.status();
    let late2_commit = late2_branch.commit().expect("late2 commit");
    assert_oracle(
        &late2_artifacts,
        &late2_terminal,
        late2_status,
        &late2_oracle,
        "late2",
    );
    assert_durable_outputs(&run, &late2_artifacts, &late2_commit, "late2 durable");
    assert_eq!(p0_inodes, output_inodes(&run, &late2_artifacts));
    assert_eq!(late2_commit.continuity_head, Some(5));
    assert_eq!(session.continuity_head(), Some(5));
    assert_eq!(session.continuity_request_epoch(), Some(5));
    assert_eq!(session.continuity_generation(), Some(2));
    let late2_seal = late2_commit
        .continuity_seal
        .as_ref()
        .expect("late2 seal");
    assert_eq!(late2_seal.head_before(), 4);
    assert_eq!(late2_seal.head_after(), 5);
    assert_eq!(late2_seal.request_epoch(), 5);
    assert_eq!(late2_seal.generation(), 2);
    assert_eq!(
        late2_seal.source_sha256(),
        crate::checkpoint::sha256(late2.as_bytes())
    );

    // The old generation-0 snapshot cannot be admitted through a direct path.
    let stale = match original[0]
        .1
        .admit_main_suffix_edit(&session, EditedInput::Disk)
    {
        Ok(_) => panic!("old direct snapshot must refuse"),
        Err(error) => error,
    };
    assert!(
        matches!(
            stale,
            EditAdmissionError::Continuity(ContinuityError::StaleGeneration { .. })
        ),
        "{stale:?}"
    );
    let next_source = std::fs::read_to_string(run.join("main.tex"))
        .expect("late2 source")
        .replace("PAGE-27 final text.", "PAGE-27 last text.");
    assert_ne!(
        next_source.as_bytes(),
        std::fs::read(run.join("main.tex")).unwrap()
    );
    std::fs::write(run.join("main.tex"), next_source).expect("prefix compatible next edit");
    let aux = std::fs::read(run.join("main.aux")).expect("stable aux");
    std::fs::write(run.join("main.aux"), [aux, b"\n".to_vec()].concat()).expect("change aux");
    session
        .request_source_revision(&disk_request())
        .expect("changed-aux request");
    match pool.select(&session, &run_token, EditedInput::Disk) {
        super::retention::SelectionOutcome::Selected(_) => {
            panic!("changed aux must invalidate staged candidate")
        }
        super::retention::SelectionOutcome::NotSelected(failure) => {
            assert!(
                failure
                    .candidates
                    .iter()
                    .any(|candidate| match &candidate.rejection {
                        super::retention::CandidateRejection::Admission(
                            EditAdmissionError::ReadsetChanged(m),
                        ) => m.detail.contains("main.aux"),
                        super::retention::CandidateRejection::Admission(
                            EditAdmissionError::Continuity(ContinuityError::StaleWorld(detail)),
                        ) => detail.contains("main.aux"),
                        _ => false,
                    }),
                "must reach an aux-related validator, not NoUnreadSuffix: {failure:?}"
            );
        }
    }
    // Explicit recovery: a new continuity Session on the changed semantic aux
    // is a fresh pass, not a settling/rebind of the old C2 owner.
    let fresh = open_field_sensitive_continuity(&run);
    let mut recovery = fresh.start(disk_request()).expect("fresh recovery start");
    let recovery_status = recovery.try_run().expect("fresh recovery run");
    assert!(!recovery_status.exit_failure);
    let recovery_commit = recovery.commit().expect("fresh recovery commit");
    assert_eq!(recovery_commit.continuity_head, Some(1));
    std::fs::write(
        root.join("fresh-recovery.txt"),
        format!(
            "status={recovery_status:?}\nhead={:?}\ngeneration={:?}\n",
            recovery_commit.continuity_head,
            fresh.continuity_generation()
        ),
    )
    .unwrap();
    retain_refresh_proof(&root, "controlled-g2");
    let _ = std::fs::remove_dir_all(root);
}


fn retain_one(
    pool: &mut super::retention::SnapshotRetention,
    session: &Session,
    owner: &mut CompileAttempt,
) -> (
    super::retention::RetentionId,
    std::sync::Arc<super::snapshot::SessionSnapshot>,
) {
    let snapshot = std::sync::Arc::new(owner.snapshot().expect("snapshot"));
    let id = match pool.retain(session, std::sync::Arc::clone(&snapshot)) {
        Ok(super::retention::RetainOutcome::Retained { id, .. })
        | Ok(super::retention::RetainOutcome::AlreadyRetained(id)) => id,
        Err(error) => panic!("retain failed: {error:?}"),
    };
    (id, snapshot)
}

fn inject_refresh_job(attempt: &mut CompileAttempt) {
    use crate::{eqtb::EVERY_JOB_LOC, ids::TokenList, token::Token};
    let message = attempt.vm().eqtb.lookup(b"message").expect("message");
    let mut tokens = attempt
        .vm()
        .eqtb
        .toks_par(EVERY_JOB_LOC)
        .as_slice()
        .to_vec();
    tokens.push(Token::cs(message));
    tokens.push(Token::left_brace());
    tokens.extend(b"REFRESH-JOB-ONCE".iter().copied().map(Token::other));
    tokens.push(Token::right_brace());
    attempt
        .vm_mut()
        .eqtb
        .assign_toks_par(EVERY_JOB_LOC, TokenList::new(tokens), true);
}

fn count_refresh_marker(bytes: &[u8], marker: &str) -> usize {
    bytes
        .windows(marker.len())
        .filter(|window| *window == marker.as_bytes())
        .count()
}

fn assert_durable_outputs(
    run: &Path,
    artifacts: &[(String, Vec<u8>)],
    committed: &CommittedAttempt,
    label: &str,
) {
    let mut published: Vec<_> = committed
        .files
        .published()
        .into_iter()
        .map(|file| {
            file.path
                .file_name()
                .unwrap()
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    let mut expected: Vec<_> = artifacts.iter().map(|(name, _)| name.clone()).collect();
    published.sort();
    expected.sort();
    assert_eq!(published, expected, "{label}: full published union");
    for (name, bytes) in artifacts {
        assert_eq!(
            &std::fs::read(run.join(name)).expect("durable output"),
            bytes,
            "{label}: {name}"
        );
    }
    if std::env::var_os("LRS_REFRESH_EVIDENCE_ROOT").is_some() {
        let dir = run
            .parent()
            .unwrap()
            .join("published-passes")
            .join(label.replace(' ', "-"));
        assert!(!dir.exists(), "never overwrite retained published bytes");
        std::fs::create_dir_all(&dir).unwrap();
        for (name, _) in artifacts {
            std::fs::write(dir.join(name), std::fs::read(run.join(name)).unwrap()).unwrap();
        }
        std::fs::write(dir.join("commit.txt"), format!("{committed:#?}")).unwrap();
        std::fs::write(
            dir.join("inodes.txt"),
            format!("{:?}", output_inodes(run, artifacts)),
        )
        .unwrap();
    }
}

fn output_inodes(run: &Path, artifacts: &[(String, Vec<u8>)]) -> Vec<(String, u64, u64)> {
    use std::os::unix::fs::MetadataExt;
    artifacts
        .iter()
        .map(|(name, _)| {
            let m = std::fs::metadata(run.join(name)).expect("output metadata");
            (name.clone(), m.dev(), m.ino())
        })
        .collect()
}

fn save_late_selection(root: &Path, snapshot: &SessionSnapshot) {
    save_selection_facts(root, "late-selection.txt", snapshot, 25, 1);
}

fn save_selection_facts(
    root: &Path,
    name: &str,
    snapshot: &SessionSnapshot,
    pages: i32,
    generation: u64,
) {
    assert_eq!(
        snapshot.captured_vm().total_pages, pages,
        "selected capture pages"
    );
    let continuity = snapshot.continuity.as_ref().expect("continuity");
    assert_eq!(continuity.capture_generation, generation);
    let EditSnapshotBaseline::Available { prefix, source } = &snapshot.edit_baseline else {
        panic!("derived baseline")
    };
    let witness = revision_from_snapshot(snapshot).expect("checked selection witness");
    std::fs::write(
        root.join(name),
        format!(
            "pages={pages}\ngeneration={generation}\ncapture_head={}\nrequest_epoch={}\n\
             next_line={}\nraw_prefix_len={}\nraw_prefix_sha256={:x?}\n\
             source_raw_len={}\nsource_sha256={:x?}\nsource_lines_sha256={:x?}\n\
             source_line_count={}\nwitness_generation={}\nwitness={:?}\n\
             cursor_start={}\ncursor_loc={}\ncursor_limit={}\ncursor_first={}\n\
             cursor_state={:?}\ncursor_buffer_sha256={:x?}\ncursor_after_token={:?}\n",
            continuity.capture_head,
            continuity.capture_request_epoch,
            prefix.next_line,
            prefix.raw_prefix_len,
            prefix.raw_prefix_sha256,
            source.raw_len,
            source.raw_sha256,
            source.translated_lines_sha256,
            source.line_count,
            witness.generation,
            witness,
            prefix.buffer_start,
            prefix.buffer_loc,
            prefix.buffer_limit,
            prefix.buffer_first,
            prefix.file_level_state,
            prefix.buffer_sha256,
            prefix.after_token,
        ),
    )
    .unwrap();
}

fn retain_refresh_proof(root: &Path, tag: &str) {
    if let Some(out) = std::env::var_os("LRS_REFRESH_EVIDENCE_ROOT") {
        let dest = PathBuf::from(out).join(tag);
        assert!(
            !dest.exists(),
            "never overwrite retained proof {}",
            dest.display()
        );
        copy_tree_preserving(root, &dest);
    }
}

#[test]
fn refresh_staged_capture_rejects_tracking_and_dead_states_before_clone() {
    let Some(fixture) = Fixture::new(
        "refresh-capture-profile",
        &super::snapshot_tests::plain_source(),
    ) else {
        return;
    };
    let mut branch = fixture.branch();
    for flag in 0..4 {
        branch.vm_mut().loaded_checkpoint_tracking = if flag == 0 {
            crate::LoadedCheckpointTracking::Enabled
        } else {
            crate::LoadedCheckpointTracking::Disabled
        };
        branch.vm_mut().done = flag == 1;
        branch.vm_mut().fatal = flag == 2;
        branch.vm_mut().pdf_aborted = flag == 3;
        assert!(matches!(
            branch.snapshot_staged_replacement(),
            Err(SnapshotError::Unsupported(_))
        ));
        assert_eq!(branch.phase(), AttemptPhase::Paused);
    }
    branch.vm_mut().loaded_checkpoint_tracking = crate::LoadedCheckpointTracking::Disabled;
    branch.vm_mut().done = false;
    branch.vm_mut().fatal = false;
    branch.vm_mut().pdf_aborted = false;
    branch
        .snapshot_staged_replacement()
        .expect("refused captures leave valid branch usable");
    branch.discard();
    fixture.cleanup();
}

#[test]
fn refresh_derived_provenance_refuses_retired_request_ticket() {
    let Some(fixture) = Fixture::new(
        "refresh-derived-epoch",
        &super::snapshot_tests::plain_source(),
    ) else {
        return;
    };
    let branch = fixture.branch();
    fixture
        .session
        .request_source_revision(&disk_request())
        .expect("new same-byte revision");
    assert!(matches!(
        capture_derived_edit_baseline(branch.vm(), branch.continuity_ticket().unwrap()),
        Err(EditUnavailableReason::SourceRevisionMismatch)
    ));
    branch.discard();
    fixture.cleanup();
}

#[test]
fn refresh_promotion_root_swap_preserving_children_refuses_without_effects() {
    if format_path().is_none() {
        return;
    }
    let Some((root, session, mut pool, committed)) = staged_small_fixture("refresh-promotion-root")
    else {
        return;
    };
    let run = root.join("run");
    let displaced = root.join("displaced");
    let before = super::snapshot_tests::record_files(&run);
    std::fs::rename(&run, &displaced).unwrap();
    std::fs::create_dir(&run).unwrap();
    for entry in std::fs::read_dir(&displaced).unwrap() {
        let entry = entry.unwrap();
        std::fs::rename(entry.path(), run.join(entry.file_name())).unwrap();
    }
    assert_eq!(before, super::snapshot_tests::record_files(&run));
    let error = pool
        .promote_staged(&session, &committed)
        .expect_err("replacement root must refuse");
    assert!(
        matches!(error, super::retention::PromoteError::StaleWorld(_)),
        "{error:?}"
    );
    assert_eq!(pool.len(), 3);
    assert!(pool.has_staged());
    assert_eq!(pool.generation(), 0);
    assert_eq!(session.continuity_generation(), Some(0));
    assert_eq!(session.continuity_head(), Some(2));
    assert_eq!(before, super::snapshot_tests::record_files(&run));
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn refresh_alias_survives_two_promotions_and_refuses_at_g2_edges() {
    use std::os::unix::fs::{symlink, MetadataExt};
    if format_path().is_none() {
        return;
    }
    for change in [
        "stable",
        "before-g2-admission",
        "after-g2-admission",
        "after-g2-promotion-before-late2",
        "after-late2-admission-before-commit",
        "resource-changed-after-g2",
        "resource-changed-after-late2-admission",
    ] {
        let root = scratch(&format!("refresh-alias-two-promotions-{change}"));
        let source = multi_page_article(3);
        let run = seed(&source, &root);
        let session = open_field_sensitive_continuity(&run);
        let external = root.join("external");
        std::fs::create_dir_all(external.join("second")).unwrap();
        let font = session
            .resolver()
            .find("cmr10", pdflatex_rs_kpse::Format::Tfm)
            .expect("real TFM");
        let font = PathBuf::from(font);
        let a = external.join("a.tfm");
        std::fs::copy(font, &a).unwrap();
        let a = std::fs::canonicalize(a).unwrap();
        let alias = external.join("second/review.tfm");
        symlink(&a, &alias).unwrap();
        let identity = {
            let m = std::fs::metadata(&a).unwrap();
            (m.dev(), m.ino(), m.nlink(), std::fs::read(&a).unwrap())
        };
        let mutate_alias = || {
            std::fs::remove_file(&alias).unwrap();
            symlink("../a.tfm", &alias).unwrap();
            let m = std::fs::metadata(&a).unwrap();
            assert_eq!(
                (m.dev(), m.ino(), m.nlink(), std::fs::read(&a).unwrap()),
                identity
            );
            assert_eq!(std::fs::canonicalize(&alias).unwrap(), a);
        };

        let mut owner = session.start(disk_request()).unwrap();
        inject_refresh_job(&mut owner);
        let run_token = owner.run_token().unwrap().clone();
        let mut pool =
            super::retention::SnapshotRetention::new(std::num::NonZeroUsize::new(4).unwrap());
        pause_owner(&mut owner, SnapshotBoundary::EndPreamble);
        let _pre = retain_one(&mut pool, &session, &mut owner);
        continue_owner(&mut owner, 1);
        retain_one(&mut pool, &session, &mut owner);
        continue_owner(&mut owner, 2);
        retain_one(&mut pool, &session, &mut owner);
        let p0_oracle_dir = root.join("oracle-p0");
        copy_tree_preserving(&run, &p0_oracle_dir);
        let p0_oracle = clean_oracle(&p0_oracle_dir, &format!("alias2 P0 {change} oracle"));
        owner.try_continue().unwrap();
        let p0_artifacts = super::snapshot_tests::artifacts(&mut owner);
        let p0_terminal = super::snapshot_tests::terminal(&owner);
        let p0_status = owner.status();
        let p0 = owner.commit().unwrap();
        assert_eq!(p0.continuity_head, Some(1));
        assert_oracle(
            &p0_artifacts,
            &p0_terminal,
            p0_status,
            &p0_oracle,
            &format!("alias2 P0 {change}"),
        );
        assert_durable_outputs(
            &run,
            &p0_artifacts,
            &p0,
            &format!("alias2 P0 {change} durable"),
        );
        let p0_inodes = output_inodes(&run, &p0_artifacts);

        // Early1 acquires the external alias exactly once before staging.
        let early = String::from_utf8(source.clone())
            .unwrap()
            .replacen("\\newpage\n", "\\newpage%early1\n", 1);
        std::fs::write(run.join("main.tex"), &early).unwrap();
        let early_oracle_dir = root.join("oracle-early");
        copy_tree_preserving(&run, &early_oracle_dir);
        let early_oracle = clean_oracle(&early_oracle_dir, &format!("alias2 early {change} oracle"));
        session.request_source_revision(&disk_request()).unwrap();
        let selected = match pool.select(&session, &run_token, EditedInput::Disk) {
            super::retention::SelectionOutcome::Selected(selected) => selected,
            super::retention::SelectionOutcome::NotSelected(failure) => {
                panic!("alias2 early selection: {failure:?}")
            }
        };
        let mut early_branch = selected.instantiate().unwrap();
        let early_guard = early_branch
            .vm_mut()
            .host
            .attempt_layer_mut()
            .unwrap();
        let (path, _) = early_guard
            .find_file(alias.to_str().unwrap(), pdflatex_rs_kpse::Format::Tfm)
            .unwrap();
        assert_eq!(
            early_guard
                .read_file(&path, super::io::ReadMode::Whole)
                .unwrap(),
            identity.3
        );
        let alias_budget = {
            let guard = early_branch
                .vm()
                .host
                .attempt_layer()
                .unwrap()
                .edit_guard()
                .unwrap();
            (guard.late_resources.len(), guard.late_hashed_bytes)
        };
        pool.begin_staged(&session, &early_branch).unwrap();
        pool.capture_staged(&mut early_branch)
            .expect("stage derived preamble");
        continue_owner(&mut early_branch, 1);
        pool.capture_staged(&mut early_branch).unwrap();
        continue_owner(&mut early_branch, 2);
        pool.capture_staged(&mut early_branch).unwrap();
        early_branch.try_continue().unwrap();
        let early_artifacts = super::snapshot_tests::artifacts(&mut early_branch);
        let early_terminal = super::snapshot_tests::terminal(&early_branch);
        let early_status = early_branch.status();
        let early_commit = early_branch.commit().unwrap();
        assert_oracle(
            &early_artifacts,
            &early_terminal,
            early_status,
            &early_oracle,
            &format!("alias2 early {change}"),
        );
        assert_durable_outputs(
            &run,
            &early_artifacts,
            &early_commit,
            &format!("alias2 early {change} durable"),
        );
        assert_eq!(p0_inodes, output_inodes(&run, &early_artifacts));
        let g1 = pool.promote_staged(&session, &early_commit).unwrap();
        assert_eq!(g1, 1);
        let installed_g1 = pool
            .affinity_revision_for_test()
            .expect("g1 revision")
            .clone();

        // Late1 inherits the alias; it is not looked up again.
        let late = std::fs::read_to_string(run.join("main.tex"))
            .unwrap()
            .replace("PAGE-03 marker text.", "PAGE-03 later text.");
        std::fs::write(run.join("main.tex"), &late).unwrap();
        let late_oracle_dir = root.join("oracle-late1");
        copy_tree_preserving(&run, &late_oracle_dir);
        let late_oracle = clean_oracle(&late_oracle_dir, &format!("alias2 late1 {change} oracle"));
        session.request_source_revision(&disk_request()).unwrap();
        let selected = match pool.select(&session, &run_token, EditedInput::Disk) {
            super::retention::SelectionOutcome::Selected(selected) => selected,
            super::retention::SelectionOutcome::NotSelected(failure) => {
                panic!("alias2 late1 selection: {failure:?}")
            }
        };
        let mut late_branch = selected.instantiate().unwrap();
        late_branch.try_continue().unwrap();
        let late_artifacts = super::snapshot_tests::artifacts(&mut late_branch);
        let late_terminal = super::snapshot_tests::terminal(&late_branch);
        let late_status = late_branch.status();
        let late_commit = late_branch.commit().unwrap();
        assert_oracle(
            &late_artifacts,
            &late_terminal,
            late_status,
            &late_oracle,
            &format!("alias2 late1 {change}"),
        );
        assert_durable_outputs(
            &run,
            &late_artifacts,
            &late_commit,
            &format!("alias2 late1 {change} durable"),
        );
        assert_eq!(p0_inodes, output_inodes(&run, &late_artifacts));
        assert_eq!(late_commit.continuity_head, Some(3));
        assert_eq!(session.continuity_generation(), Some(1));

        // Early2 from the promoted C1 preamble; only this prefix remains
        // compatible after the g2 edit in the first newpage region.
        let early2 = std::fs::read_to_string(run.join("main.tex"))
            .unwrap()
            .replace("%early1", "%early2");
        std::fs::write(run.join("main.tex"), &early2).unwrap();
        if change == "before-g2-admission" {
            mutate_alias();
        }
        session.request_source_revision(&disk_request()).unwrap();
        let before_admission = super::snapshot_tests::record_files(&run);
        let selected = match pool.select(&session, &run_token, EditedInput::Disk) {
            super::retention::SelectionOutcome::Selected(selected) => {
                assert_ne!(
                    change, "before-g2-admission",
                    "mutated alias must refuse before admission"
                );
                selected
            }
            super::retention::SelectionOutcome::NotSelected(failure) => {
                assert_eq!(change, "before-g2-admission", "{failure:?}");
                assert!(
                    failure.candidates.iter().any(|candidate| matches!(
                        &candidate.rejection,
                        super::retention::CandidateRejection::Admission(
                            EditAdmissionError::ReadsetChanged(m)
                        ) if m.category == "LateLookupIdentityChanged"
                    )),
                    "{failure:?}"
                );
                assert_eq!(before_admission, super::snapshot_tests::record_files(&run));
                assert_eq!(session.continuity_head(), Some(3));
                assert_eq!(session.continuity_generation(), Some(1));
                std::fs::write(
                    root.join("alias-result.txt"),
                    format!(
                        "case={change}\nhead=3\ngeneration=1\nrefusal={failure:?}\n"
                    ),
                )
                .unwrap();
                retain_refresh_proof(&root, &format!("alias2-{change}"));
                let _ = std::fs::remove_dir_all(root);
                continue;
            }
        };
        assert_eq!(
            revision_from_snapshot(&selected.snapshot).expect("C1 preamble witness"),
            installed_g1
        );
        let early2_oracle = if change == "after-g2-admission" {
            None
        } else {
            let dir = root.join("oracle-early2");
            copy_tree_preserving(&run, &dir);
            Some(clean_oracle(&dir, &format!("alias2 early2 {change} oracle")))
        };
        let mut second = selected.instantiate().unwrap();
        pool.begin_staged(&session, &second).unwrap();
        pool.capture_staged(&mut second)
            .expect("stage derived C2 preamble");
        if change == "after-g2-admission" {
            mutate_alias();
        }
        continue_owner(&mut second, 1);
        pool.capture_staged(&mut second).unwrap();
        continue_owner(&mut second, 2);
        pool.capture_staged(&mut second).unwrap();
        second.try_continue().unwrap();
        let second_artifacts = super::snapshot_tests::artifacts(&mut second);
        let second_terminal = super::snapshot_tests::terminal(&second);
        let second_status = second.status();
        let result = second.commit();
        std::fs::write(
            root.join("alias-result.txt"),
            format!(
                "case={change}\ncanonical={}\nlink={:?}\nhead=3\ngeneration=1\nresult={result:?}\n",
                a.display(),
                std::fs::read_link(&alias).unwrap()
            ),
        )
        .unwrap();
        if change == "after-g2-admission" {
            assert!(
                matches!(result, Err(CommitError::EditEpochChanged { ref first })
                    if first.contains("LateLookupIdentityChanged")),
                "{result:?}"
            );
            assert_eq!(before_admission, super::snapshot_tests::record_files(&run));
            assert_eq!(session.continuity_head(), Some(3));
            assert_eq!(session.continuity_generation(), Some(1));
            assert!(pool.cancel_staged());
            assert_eq!(pool.generation(), 1);
            retain_refresh_proof(&root, &format!("alias2-{change}"));
            let _ = std::fs::remove_dir_all(root);
            continue;
        }
        let second_commit = result.expect("stable alias permits g2");
        assert_oracle(
            &second_artifacts,
            &second_terminal,
            second_status,
            early2_oracle.as_ref().unwrap(),
            &format!("alias2 early2 {change}"),
        );
        assert_durable_outputs(
            &run,
            &second_artifacts,
            &second_commit,
            &format!("alias2 early2 {change} durable"),
        );
        assert_eq!(p0_inodes, output_inodes(&run, &second_artifacts));
        assert_eq!(second_commit.continuity_head, Some(4));
        assert_eq!(pool.promote_staged(&session, &second_commit).unwrap(), 2);
        assert_eq!(session.continuity_generation(), Some(2));
        let installed_g2 = pool
            .affinity_revision_for_test()
            .expect("g2 revision")
            .clone();
        assert_eq!(installed_g2.generation, 2);

        if change == "resource-changed-after-g2" {
            let late2 = std::fs::read_to_string(run.join("main.tex"))
                .unwrap()
                .replace("PAGE-03 later text.", "PAGE-03 final text.");
            std::fs::write(run.join("main.tex"), &late2).unwrap();
            let before = super::snapshot_tests::record_files(&run);
            let m = std::fs::metadata(&a).unwrap();
            let original_inode = (m.dev(), m.ino(), m.nlink());
            let mut changed = std::fs::read(&a).unwrap();
            changed[0] ^= 0x01;
            std::fs::write(&a, &changed).unwrap();
            let after_meta = std::fs::metadata(&a).unwrap();
            assert_eq!(
                (after_meta.dev(), after_meta.ino(), after_meta.nlink()),
                original_inode
            );
            session.request_source_revision(&disk_request()).unwrap();
            let failure = match pool.select(&session, &run_token, EditedInput::Disk) {
                super::retention::SelectionOutcome::Selected(_) => {
                    panic!("changed inherited resource must refuse admission")
                }
                super::retention::SelectionOutcome::NotSelected(failure) => failure,
            };
            assert!(
                failure.candidates.iter().any(|candidate| matches!(
                    &candidate.rejection,
                    super::retention::CandidateRejection::Admission(
                        EditAdmissionError::ReadsetChanged(m)
                    ) if m.category == "LateResourceChanged"
                        || m.category == "ExternalInputChanged"
                )),
                "{failure:?}"
            );
            assert_eq!(before, super::snapshot_tests::record_files(&run));
            assert_eq!(session.continuity_head(), Some(4));
            assert_eq!(session.continuity_generation(), Some(2));
            std::fs::write(
                root.join("alias-result.txt"),
                format!(
                    "case={change}\nhead=4\ngeneration=2\nrefusal={failure:?}\n"
                ),
            )
            .unwrap();
            retain_refresh_proof(&root, &format!("alias2-{change}"));
            let _ = std::fs::remove_dir_all(root);
            continue;
        }

        if change == "after-g2-promotion-before-late2" {
            let late2 = std::fs::read_to_string(run.join("main.tex"))
                .unwrap()
                .replace("PAGE-03 later text.", "PAGE-03 final text.");
            std::fs::write(run.join("main.tex"), &late2).unwrap();
            mutate_alias();
            session.request_source_revision(&disk_request()).unwrap();
            let before = super::snapshot_tests::record_files(&run);
            let failure = match pool.select(&session, &run_token, EditedInput::Disk) {
                super::retention::SelectionOutcome::Selected(_) => {
                    panic!("mutated alias must refuse before late2 admission")
                }
                super::retention::SelectionOutcome::NotSelected(failure) => failure,
            };
            assert!(
                failure.candidates.iter().any(|candidate| matches!(
                    &candidate.rejection,
                    super::retention::CandidateRejection::Admission(
                        EditAdmissionError::ReadsetChanged(m)
                    ) if m.category == "LateLookupIdentityChanged"
                )),
                "{failure:?}"
            );
            assert_eq!(before, super::snapshot_tests::record_files(&run));
            assert_eq!(session.continuity_head(), Some(4));
            assert_eq!(session.continuity_generation(), Some(2));
            assert!(!pool.has_staged());
            std::fs::write(
                root.join("alias-result.txt"),
                format!(
                    "case={change}\nhead=4\ngeneration=2\nrefusal={failure:?}\n"
                ),
            )
            .unwrap();
            retain_refresh_proof(&root, &format!("alias2-{change}"));
            let _ = std::fs::remove_dir_all(root);
            continue;
        }

        // Late2 selects the NEW C2 page2 after both promotions.  The inherited
        // alias must still be present exactly once with its read budget moved.
        let late2 = std::fs::read_to_string(run.join("main.tex"))
            .unwrap()
            .replace("PAGE-03 later text.", "PAGE-03 final text.");
        std::fs::write(run.join("main.tex"), &late2).unwrap();
        let late2_oracle = if change == "stable" {
            let dir = root.join("oracle-late2");
            copy_tree_preserving(&run, &dir);
            Some(clean_oracle(&dir, &format!("alias2 late2 {change} oracle")))
        } else {
            None
        };
        session.request_source_revision(&disk_request()).unwrap();
        let selected = match pool.select(&session, &run_token, EditedInput::Disk) {
            super::retention::SelectionOutcome::Selected(selected) => selected,
            super::retention::SelectionOutcome::NotSelected(failure) => {
                panic!("alias2 late2 selection: {failure:?}")
            }
        };
        assert_eq!(selected.snapshot.captured_vm().total_pages, 2);
        assert_eq!(
            revision_from_snapshot(&selected.snapshot).expect("C2 page2 witness"),
            installed_g2
        );
        let guard = selected
            .snapshot
            .captured_vm()
            .host
            .attempt_layer()
            .unwrap()
            .edit_guard()
            .unwrap();
        assert!(
            guard.late_resources.len() >= alias_budget.0
                && guard.late_hashed_bytes >= alias_budget.1,
            "inherited resource counters must remain cumulative, never reset"
        );
        let inherited = guard
            .late_resources
            .iter()
            .find(|resource| resource.target.entry_path == alias || resource.target.id == a)
            .expect("inherited alias resource must survive both promotions");
        assert_eq!(
            inherited.whole_sha256,
            Some(crate::checkpoint::sha256(&identity.3)),
            "inherited alias resource hash must survive unchanged"
        );
        let mut late2_branch = selected.instantiate().unwrap();
        if change == "after-late2-admission-before-commit" {
            mutate_alias();
        }
        if change == "resource-changed-after-late2-admission" {
            let mut changed = std::fs::read(&a).unwrap();
            changed[0] ^= 0x01;
            std::fs::write(&a, &changed).unwrap();
        }
        let before_late2_commit = super::snapshot_tests::record_files(&run);
        late2_branch.try_continue().unwrap();
        let late2_artifacts = super::snapshot_tests::artifacts(&mut late2_branch);
        let late2_terminal = super::snapshot_tests::terminal(&late2_branch);
        let late2_status = late2_branch.status();
        assert_eq!(
            late2_branch
                .observation_ledger()
                .unwrap()
                .entries()
                .iter()
                .filter(|event| matches!(event,
                    Observation::Lookup { target: Some(target), .. } if target.entry_path == alias))
                .count(),
            1,
            "the cached alias must not be looked up again after either promotion"
        );
        let late2_result = late2_branch.commit();
        std::fs::write(
            root.join("alias-result.txt"),
            format!(
                "case={change}\ncanonical={}\nlink={:?}\nhead=4\ngeneration=2\nresult={late2_result:?}\n",
                a.display(),
                std::fs::read_link(&alias).unwrap()
            ),
        )
        .unwrap();
        if change == "after-late2-admission-before-commit"
            || change == "resource-changed-after-late2-admission"
        {
            let expected = if change == "after-late2-admission-before-commit" {
                "LateLookupIdentityChanged"
            } else {
                "LateResourceChanged"
            };
            assert!(
                matches!(late2_result, Err(CommitError::EditEpochChanged { ref first })
                    if first.contains(expected)),
                "{late2_result:?}"
            );
            assert_eq!(before_late2_commit, super::snapshot_tests::record_files(&run));
            assert_eq!(session.continuity_head(), Some(4));
            assert_eq!(session.continuity_generation(), Some(2));
            retain_refresh_proof(&root, &format!("alias2-{change}"));
            let _ = std::fs::remove_dir_all(root);
            continue;
        }
        let late2_commit = late2_result.expect("stable alias late2");
        assert_oracle(
            &late2_artifacts,
            &late2_terminal,
            late2_status,
            late2_oracle.as_ref().unwrap(),
            &format!("alias2 late2 {change}"),
        );
        assert_durable_outputs(
            &run,
            &late2_artifacts,
            &late2_commit,
            &format!("alias2 late2 {change} durable"),
        );
        assert_eq!(p0_inodes, output_inodes(&run, &late2_artifacts));
        assert_eq!(late2_commit.continuity_head, Some(5));
        assert_eq!(session.continuity_generation(), Some(2));
        retain_refresh_proof(&root, &format!("alias2-{change}"));
        let _ = std::fs::remove_dir_all(root);
    }
}

#[test]
fn refresh_third_generation_boundedness_control() {
    if format_path().is_none() {
        return;
    }
    let source = multi_page_article(3);
    let root = scratch("refresh-third-generation");
    let run = seed(&source, &root);
    let session = open_field_sensitive_continuity(&run);
    let mut owner = session.start(disk_request()).expect("P0 start");
    inject_refresh_job(&mut owner);
    let run_token = owner.run_token().expect("run token").clone();
    let mut pool =
        super::retention::SnapshotRetention::new(std::num::NonZeroUsize::new(2).expect("capacity"));
    pause_owner(&mut owner, SnapshotBoundary::EndPreamble);
    let pre = retain_one(&mut pool, &session, &mut owner);
    continue_owner(&mut owner, 1);
    retain_one(&mut pool, &session, &mut owner);
    let p0_oracle_dir = root.join("oracle-p0");
    copy_tree_preserving(&run, &p0_oracle_dir);
    let p0_oracle = clean_oracle(&p0_oracle_dir, "third P0 oracle");
    owner.try_continue().expect("finish P0");
    let p0_artifacts = super::snapshot_tests::artifacts(&mut owner);
    let p0_terminal = super::snapshot_tests::terminal(&owner);
    let p0_status = owner.status();
    let p0 = owner.commit().expect("P0 commit");
    assert_oracle(&p0_artifacts, &p0_terminal, p0_status, &p0_oracle, "third P0");
    let p0_inodes = output_inodes(&run, &p0_artifacts);
    assert_eq!(p0.continuity_head, Some(1));
    let original_source = match &pre.1.edit_baseline {
        EditSnapshotBaseline::Available { source, .. } => source.clone(),
        other => panic!("original baseline: {other:?}"),
    };
    let original_anchor = SourceRevisionWitness::original(&original_source).anchor();

    for generation in 1..=3u64 {
        let current = std::fs::read_to_string(run.join("main.tex")).expect("current source");
        let edited = if generation == 1 {
            current.replacen("\\newpage\n", "\\newpage%e1\n", 1)
        } else {
            current.replace(&format!("%e{}", generation - 1), &format!("%e{generation}"))
        };
        std::fs::write(run.join("main.tex"), &edited).expect("edit");
        let oracle_dir = root.join(format!("oracle-g{generation}"));
        copy_tree_preserving(&run, &oracle_dir);
        let oracle = clean_oracle(&oracle_dir, &format!("third g{generation} oracle"));
        session
            .request_source_revision(&disk_request())
            .expect("request");
        let (_, selected) = match pool.select(&session, &run_token, EditedInput::Disk) {
            super::retention::SelectionOutcome::Selected(selected) => {
                (selected.id.clone(), selected)
            }
            super::retention::SelectionOutcome::NotSelected(failure) => {
                panic!("g{generation} selection failed: {failure:?}")
            }
        };
        assert_eq!(selected.snapshot.captured_vm().total_pages, 0);
        assert_eq!(
            selected
                .snapshot
                .continuity
                .as_ref()
                .expect("continuity")
                .capture_generation,
            generation - 1
        );
        let parent = revision_from_snapshot(&selected.snapshot).expect("parent witness");
        assert_eq!(parent.generation, generation - 1);
        let mut branch = selected.instantiate().expect("branch");
        assert_eq!(branch.parent_revision(), Some(&parent));
        pool.begin_staged(&session, &branch).expect("begin staged");
        pool.capture_staged(&mut branch).expect("stage preamble");
        continue_owner(&mut branch, 1);
        pool.capture_staged(&mut branch).expect("stage page1");
        assert_eq!(pool.staged_len(), 2);
        let revision = pool
            .staged_revision_for_test()
            .expect("checked revision")
            .clone();
        assert_eq!(revision.generation, generation);
        match &revision.provenance {
            SourceRevisionProvenance::DerivedFromEdit {
                parent_generation,
                original_raw_sha256,
                admitted_raw_sha256,
                ..
            } => {
                assert_eq!(*parent_generation, generation - 1);
                assert_eq!(*original_raw_sha256, original_source.raw_sha256);
                assert_eq!(
                    *admitted_raw_sha256,
                    crate::checkpoint::sha256(edited.as_bytes())
                );
            }
            other => panic!("g{generation} provenance: {other:?}"),
        }
        branch.try_continue().expect("finish branch");
        let artifacts = super::snapshot_tests::artifacts(&mut branch);
        let terminal = super::snapshot_tests::terminal(&branch);
        let status = branch.status();
        let committed = branch.commit().expect("commit");
        assert_oracle(
            &artifacts,
            &terminal,
            status,
            &oracle,
            &format!("third g{generation}"),
        );
        assert_eq!(p0_inodes, output_inodes(&run, &artifacts));
        assert_eq!(committed.continuity_head, Some(generation + 1));
        let seal = committed.continuity_seal.as_ref().expect("seal");
        assert_eq!(seal.generation(), generation - 1);
        assert_eq!(seal.head_before(), generation);
        assert_eq!(seal.head_after(), generation + 1);
        assert_eq!(seal.request_epoch(), generation + 1);
        assert_eq!(seal.source_sha256(), crate::checkpoint::sha256(edited.as_bytes()));
        let promoted = pool.promote_staged(&session, &committed).expect("promote");
        assert_eq!(promoted, generation);
        assert_eq!(session.continuity_generation(), Some(generation));
        assert_eq!(session.continuity_head(), Some(generation + 1));
        let installed = pool
            .affinity_revision_for_test()
            .expect("installed revision")
            .clone();
        assert_eq!(installed.generation, generation);
        assert_eq!(installed.anchor(), original_anchor);
        assert_eq!(installed.current_raw().1, crate::checkpoint::sha256(edited.as_bytes()));
        assert_eq!(pool.len(), 2, "bounded pool replaces rather than chains");
    }

    let late3 = std::fs::read_to_string(run.join("main.tex"))
        .expect("third source")
        .replace("PAGE-03 marker text.", "PAGE-03 final text.");
    std::fs::write(run.join("main.tex"), &late3).expect("late3 edit");
    let late3_oracle_dir = root.join("oracle-late3");
    copy_tree_preserving(&run, &late3_oracle_dir);
    let late3_oracle = clean_oracle(&late3_oracle_dir, "third late3 oracle");
    session
        .request_source_revision(&disk_request())
        .expect("late3 request");
    let (_, selected) = match pool.select(&session, &run_token, EditedInput::Disk) {
        super::retention::SelectionOutcome::Selected(selected) => (selected.id.clone(), selected),
        super::retention::SelectionOutcome::NotSelected(failure) => {
            panic!("late3 selection failed: {failure:?}")
        }
    };
    assert_eq!(selected.snapshot.captured_vm().total_pages, 1);
    assert_eq!(
        selected
            .snapshot
            .continuity
            .as_ref()
            .expect("continuity")
            .capture_generation,
        3
    );
    save_selection_facts(&root, "third-late3-selection.txt", &selected.snapshot, 1, 3);
    let mut late3_branch = selected.instantiate().expect("late3 branch");
    late3_branch.try_continue().expect("finish late3");
    let late3_artifacts = super::snapshot_tests::artifacts(&mut late3_branch);
    let late3_terminal = super::snapshot_tests::terminal(&late3_branch);
    let late3_status = late3_branch.status();
    let late3_commit = late3_branch.commit().expect("late3 commit");
    assert_oracle(
        &late3_artifacts,
        &late3_terminal,
        late3_status,
        &late3_oracle,
        "third late3",
    );
    assert_durable_outputs(&run, &late3_artifacts, &late3_commit, "third late3 durable");
    assert_eq!(p0_inodes, output_inodes(&run, &late3_artifacts));
    assert_eq!(late3_commit.continuity_head, Some(5));
    assert_eq!(session.continuity_generation(), Some(3));
    assert_eq!(session.continuity_head(), Some(5));
    retain_refresh_proof(&root, "third-generation");
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn refresh_promoted_late_lookup_keeps_external_alias_provenance() {
    use std::os::unix::fs::{symlink, MetadataExt};
    if format_path().is_none() {
        return;
    }
    for change in ["stable", "before-admission", "after-admission"] {
        let root = scratch(&format!("refresh-inherited-alias-{change}"));
        let source = multi_page_article(4);
        let run = seed(&source, &root);
        let session = open_field_sensitive_continuity(&run);
        let external = root.join("external");
        std::fs::create_dir_all(external.join("second")).unwrap();
        let font = session
            .resolver()
            .find("cmr10", pdflatex_rs_kpse::Format::Tfm)
            .expect("real TFM");
        let font = PathBuf::from(font);
        let a = external.join("a.tfm");
        std::fs::copy(font, &a).unwrap();
        let a = std::fs::canonicalize(a).unwrap();
        let alias = external.join("second/review.tfm");
        symlink(&a, &alias).unwrap();
        let identity = {
            let m = std::fs::metadata(&a).unwrap();
            (m.dev(), m.ino(), m.nlink(), std::fs::read(&a).unwrap())
        };
        let mut owner = session.start(disk_request()).unwrap();
        inject_refresh_job(&mut owner);
        let run_token = owner.run_token().unwrap().clone();
        let mut pool =
            super::retention::SnapshotRetention::new(std::num::NonZeroUsize::new(2).unwrap());
        pause_owner(&mut owner, SnapshotBoundary::EndPreamble);
        let pre = retain_one(&mut pool, &session, &mut owner);
        continue_owner(&mut owner, 1);
        retain_one(&mut pool, &session, &mut owner);
        owner.try_continue().unwrap();
        owner.commit().unwrap();
        let early = String::from_utf8(source)
            .unwrap()
            .replace("PAGE-02 marker text.", "PAGE-02 earlier text.");
        std::fs::write(run.join("main.tex"), &early).unwrap();
        session.request_source_revision(&disk_request()).unwrap();
        let admission = pre
            .1
            .admit_main_suffix_edit(&session, EditedInput::Disk)
            .unwrap();
        let mut branch = pre.1.instantiate_edited(admission).unwrap();
        // Actual lookup/read producers, outside the captured document/output roots.
        // It is already cached before staging and is not looked up in the next suffix.
        let layer = branch.vm_mut().host.attempt_layer_mut().unwrap();
        let (path, _) = layer
            .find_file(alias.to_str().unwrap(), pdflatex_rs_kpse::Format::Tfm)
            .unwrap();
        assert_eq!(
            layer.read_file(&path, super::io::ReadMode::Whole).unwrap(),
            identity.3
        );
        pool.begin_staged(&session, &branch).unwrap();
        continue_owner(&mut branch, 2);
        pool.capture_staged(&mut branch).unwrap();
        branch.try_continue().unwrap();
        let committed = branch.commit().unwrap();
        pool.promote_staged(&session, &committed).unwrap();
        assert_eq!(session.continuity_generation(), Some(1));
        assert_eq!(session.continuity_head(), Some(2));
        let late = early.replace("PAGE-04 marker text.", "PAGE-04 later text.");
        std::fs::write(run.join("main.tex"), late).unwrap();
        session.request_source_revision(&disk_request()).unwrap();
        let mutate_alias = || {
            std::fs::remove_file(&alias).unwrap();
            symlink("../a.tfm", &alias).unwrap();
            let m = std::fs::metadata(&a).unwrap();
            assert_eq!(
                (m.dev(), m.ino(), m.nlink(), std::fs::read(&a).unwrap()),
                identity
            );
            assert_eq!(std::fs::canonicalize(&alias).unwrap(), a);
        };
        if change == "before-admission" {
            mutate_alias();
        }
        let before = super::snapshot_tests::record_files(&run);
        let selected = match pool.select(&session, &run_token, EditedInput::Disk) {
            super::retention::SelectionOutcome::Selected(selected) => {
                assert_ne!(
                    change, "before-admission",
                    "inherited alias change must refuse admission"
                );
                selected
            }
            super::retention::SelectionOutcome::NotSelected(failure) => {
                assert_eq!(change, "before-admission", "{failure:?}");
                assert!(failure.candidates.iter().any(|candidate|matches!(&candidate.rejection,
                    super::retention::CandidateRejection::Admission(EditAdmissionError::ReadsetChanged(m))
                    if m.category=="LateLookupIdentityChanged")),"{failure:?}");
                assert_eq!(before, super::snapshot_tests::record_files(&run));
                assert_eq!(session.continuity_head(), Some(2));
                std::fs::write(root.join("alias-result.txt"), format!("case={change}\ncanonical={}\nlink={:?}\nhead=2\ngeneration=1\nrefusal={failure:?}\n",a.display(),std::fs::read_link(&alias).unwrap())).unwrap();
                retain_refresh_proof(&root, &format!("alias-{change}"));
                let _ = std::fs::remove_dir_all(root);
                continue;
            }
        };
        let oracle = if change == "stable" {
            let dir = root.join("oracle-late");
            copy_tree_preserving(&run, &dir);
            Some(clean_oracle(&dir, "alias stable oracle"))
        } else {
            None
        };
        let prior_guard = selected
            .snapshot
            .captured_vm()
            .host
            .attempt_layer()
            .unwrap()
            .edit_guard()
            .unwrap();
        let prior_budget = (
            prior_guard.late_resources.len(),
            prior_guard.late_hashed_bytes,
        );
        let mut next = selected.instantiate().unwrap();
        let new_guard = next
            .vm()
            .host
            .attempt_layer()
            .unwrap()
            .edit_guard()
            .unwrap();
        assert_eq!(
            prior_budget,
            (new_guard.late_resources.len(), new_guard.late_hashed_bytes)
        );

        if change == "after-admission" {
            mutate_alias();
        }
        next.try_continue().unwrap();
        let artifacts = super::snapshot_tests::artifacts(&mut next);
        let terminal = super::snapshot_tests::terminal(&next);
        let status = next.status();
        assert_eq!(
            next.observation_ledger()
                .unwrap()
                .entries()
                .iter()
                .filter(|event| matches!(event,
            Observation::Lookup{target:Some(target),..} if target.entry_path==alias))
                .count(),
            1,
            "the cached alias must not be looked up again in the next suffix"
        );
        let result = next.commit();
        std::fs::write(
            root.join("alias-result.txt"),
            format!(
                "case={change}\ncanonical={}\nlink={:?}\nresult={result:?}\n",
                a.display(),
                std::fs::read_link(&alias).unwrap()
            ),
        )
        .unwrap();
        if change == "after-admission" {
            assert!(
                matches!(result,Err(CommitError::EditEpochChanged{ref first})
                if first.contains("LateLookupIdentityChanged")),
                "{result:?}"
            );
            assert_eq!(before, super::snapshot_tests::record_files(&run));
            assert_eq!(session.continuity_head(), Some(2));
        } else {
            let result = result.expect("stable external alias remains legal");
            assert_oracle(
                &artifacts,
                &terminal,
                status,
                oracle.as_ref().unwrap(),
                "alias stable",
            );
            assert_durable_outputs(&run, &artifacts, &result, "alias stable durable");
            assert_eq!(session.continuity_head(), Some(3));
        }
        assert_eq!(session.continuity_generation(), Some(1));
        retain_refresh_proof(&root, &format!("alias-{change}"));
        let _ = std::fs::remove_dir_all(root);
    }
}

#[test]
fn staged_replacement_captures_share_frozen_prefix_and_leave_refusals_untouched() {
    if format_path().is_none() {
        return;
    }
    let source = multi_page_article(3);
    let root = scratch("staged-prefix-sharing");
    let run = seed(&source, &root);
    let session = open_field_sensitive_continuity(&run);
    let mut owner = session.start(disk_request()).expect("P0 start");
    inject_refresh_job(&mut owner);
    let run_token = owner.run_token().expect("run token").clone();
    let mut pool =
        super::retention::SnapshotRetention::new(std::num::NonZeroUsize::new(3).expect("capacity"));
    pause_owner(&mut owner, SnapshotBoundary::EndPreamble);
    let pre = retain_one(&mut pool, &session, &mut owner);
    continue_owner(&mut owner, 1);
    let p1 = retain_one(&mut pool, &session, &mut owner);
    let pre_cs_ptr = pre
        .1
        .captured_vm()
        .state
        .eqtb
        .cs
        .shared_base_ptr()
        .expect("pre cs base");
    assert_eq!(
        p1.1.captured_vm().state.eqtb.cs.shared_base_ptr(),
        Some(pre_cs_ptr),
        "sibling original checkpoints must share packed CsBase"
    );
    owner.try_continue().expect("finish P0");
    owner.commit().expect("commit P0");

    // Edit on page 1 so we select EndPreamble and capture two staged snapshots
    // (EndPreamble' and page 1') from the same edited branch.
    let current = std::fs::read_to_string(run.join("main.tex")).expect("read main.tex");
    let edited = current.replacen("\\newpage\n", "\\def\\stagedOnlyMacro{S1}\\stagedOnlyMacro\\newpage\n", 1);
    std::fs::write(run.join("main.tex"), &edited).expect("write edit");
    session
        .request_source_revision(&disk_request())
        .expect("request");
    let selected = match pool.select(&session, &run_token, EditedInput::Disk) {
        super::retention::SelectionOutcome::Selected(s) => s,
        super::retention::SelectionOutcome::NotSelected(f) => panic!("select failed: {f:?}"),
    };
    let mut branch = selected.instantiate().expect("instantiate");
    assert_eq!(
        branch.vm().state.eqtb.cs.shared_base_ptr(),
        Some(pre_cs_ptr)
    );

    // Refusal (tracking guard) must leave the branch's ledger prefix untouched.
    let ledger_prefix_before = branch
        .vm()
        .host
        .observation_ledger()
        .expect("ledger")
        .shared_prefix_len_for_test();
    branch.vm_mut().loaded_checkpoint_tracking = crate::LoadedCheckpointTracking::Enabled;
    assert!(matches!(
        branch.snapshot_staged_replacement(),
        Err(SnapshotError::Unsupported(_))
    ));
    assert_eq!(
        branch
            .vm()
            .host
            .observation_ledger()
            .expect("ledger")
            .shared_prefix_len_for_test(),
        ledger_prefix_before
    );
    branch.vm_mut().loaded_checkpoint_tracking = crate::LoadedCheckpointTracking::Disabled;

    let staged_pre = branch
        .snapshot_staged_replacement()
        .expect("staged preamble");
    continue_owner(&mut branch, 1);
    let staged_p1 = branch.snapshot_staged_replacement().expect("staged p1");

    assert_eq!(
        staged_pre.captured_vm().state.eqtb.cs.shared_base_ptr(),
        Some(pre_cs_ptr)
    );
    assert_eq!(
        staged_p1.captured_vm().state.eqtb.cs.shared_base_ptr(),
        Some(pre_cs_ptr)
    );
    assert!(staged_pre
        .captured_vm()
        .state
        .eqtb
        .lookup(b"stagedOnlyMacro")
        .is_none());
    assert!(staged_p1
        .captured_vm()
        .state
        .eqtb
        .lookup(b"stagedOnlyMacro")
        .is_some());
    assert!(
        staged_p1
            .captured_vm()
            .host
            .observation_ledger()
            .expect("staged_p1 ledger")
            .shares_prefix_with_for_test(
                branch
                    .vm()
                    .host
                    .observation_ledger()
                    .expect("branch ledger")
            ),
        "staged checkpoint must share ObservationLedger prefix with the branch"
    );
    branch.discard();
    let _ = std::fs::remove_dir_all(&root);
}
