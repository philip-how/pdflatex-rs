//! Focused P1/P2 edit-admission tests.  This module intentionally reuses the
//! existing snapshot fixture/copy/artifact helpers so rows stay small.

use std::path::{Path, PathBuf};

use super::observation::ObservationPolicy;
use super::snapshot::{RunUntil, SessionSnapshot, SnapshotBoundary, SnapshotError};
use super::snapshot_tests::*;
use super::*;

fn admission_err(result: Result<SessionEditAdmission, EditAdmissionError>) -> EditAdmissionError {
    match result {
        Ok(_) => panic!("admission unexpectedly succeeded"),
        Err(error) => error,
    }
}

fn cleanup(dir: &Path) {
    let _ = std::fs::remove_dir_all(dir);
}

fn enabled_profile() -> SessionProfile {
    SessionProfile {
        clock: ClockProfile::Fixed {
            secs: 946_684_800,
            micros: 0,
        },
        observation: ObservationPolicy::Enabled,
        ..SessionProfile::default()
    }
}

fn open_enabled(dir: &Path) -> Session {
    Session::new(
        &PathBuf::from(format_path().expect("format")),
        dir,
        enabled_profile(),
    )
    .expect("enabled session")
}

fn paused_snapshot(
    dir: &Path,
    boundary: SnapshotBoundary,
) -> (Session, CompileAttempt, SessionSnapshot) {
    let session = open_enabled(dir);
    let mut attempt = start(&session, "main.tex", "main");
    match attempt.try_run_until(boundary).expect("pause") {
        RunUntil::Paused(_) => {}
        RunUntil::Finished(status) => panic!("finished before {boundary:?}: {status:?}"),
    }
    let snapshot = attempt.snapshot().expect("snapshot");
    (session, attempt, snapshot)
}

fn paused_memory_snapshot(
    dir: &Path,
    boundary: SnapshotBoundary,
    source: &[u8],
) -> (Session, CompileAttempt, SessionSnapshot) {
    let session = open_enabled(dir);
    let mut attempt = session
        .start(CompileRequest {
            source: SourceInput::Memory {
                logical_path: "main.tex".into(),
                bytes: source.to_vec(),
            },
            job_name: Some("main".into()),
        })
        .expect("memory attempt");
    match attempt.try_run_until(boundary).expect("pause") {
        RunUntil::Paused(_) => {}
        RunUntil::Finished(status) => panic!("finished before {boundary:?}: {status:?}"),
    }
    let snapshot = attempt.snapshot().expect("snapshot");
    (session, attempt, snapshot)
}

fn clean_memory_run(dir: &Path, source: &[u8]) -> (Vec<(String, Vec<u8>)>, Vec<u8>) {
    let session = open_enabled(dir);
    let mut attempt = session
        .start(CompileRequest {
            source: SourceInput::Memory {
                logical_path: "main.tex".into(),
                bytes: source.to_vec(),
            },
            job_name: Some("main".into()),
        })
        .expect("memory clean attempt");
    attempt.try_run().expect("memory clean run");
    (artifacts(&mut attempt), terminal(&attempt))
}

fn plain_edit() -> Vec<u8> {
    plain_source()
        .windows(b"Second page text.".len())
        .position(|window| window == b"Second page text.")
        .map(|offset| {
            let mut bytes = plain_source();
            bytes.splice(
                offset..offset + b"Second page text.".len(),
                b"Second page edited text.".iter().copied(),
            );
            bytes
        })
        .expect("plain marker")
}

fn plain_second_edit() -> Vec<u8> {
    let mut bytes = plain_source();
    let marker = b"Second page text.";
    let offset = bytes
        .windows(marker.len())
        .position(|window| window == marker)
        .expect("plain marker");
    bytes.splice(
        offset..offset + marker.len(),
        b"Second page alternate text.".iter().copied(),
    );
    bytes
}

fn assert_edited_row(tag: &str, boundary: SnapshotBoundary, memory: bool, edited: Vec<u8>) {
    if format_path().is_none() {
        eprintln!("skipping {tag}: format missing");
        return;
    }
    let root = scratch(tag);
    let template = prepare_plain(&root);
    let oracle_root = root.join("oracle");
    copy_tree_preserving(&template, &oracle_root);
    if !memory {
        std::fs::write(oracle_root.join("main.tex"), &edited).expect("oracle edit");
    }
    let (expected, expected_terminal) = if memory {
        clean_memory_run(&oracle_root, &edited)
    } else {
        clean_run(&oracle_root, "main.tex", "main")
    };
    assert_pdf_contract(&expected, 2, 0, false);
    let original_root = root.join("original");
    copy_tree_preserving(&template, &original_root);
    let (original_artifacts, original_terminal) = if memory {
        clean_memory_run(&original_root, &plain_source())
    } else {
        clean_run(&original_root, "main.tex", "main")
    };
    assert_ne!(
        expected, original_artifacts,
        "edited output matches original"
    );
    let original = std::fs::read(template.join("main.tex")).expect("original");
    assert_ne!(edited, original);

    let run_root = root.join("run");
    copy_tree_preserving(&template, &run_root);
    let (session, mut owner, snapshot) = if memory {
        paused_memory_snapshot(&run_root, boundary, &plain_source())
    } else {
        paused_snapshot(&run_root, boundary)
    };
    if !memory {
        std::fs::write(run_root.join("main.tex"), &edited).expect("post-capture edit");
    }
    let admission = match snapshot.admit_main_suffix_edit(
        &session,
        if memory {
            EditedInput::Memory(&edited)
        } else {
            EditedInput::Disk
        },
    ) {
        Ok(admission) => admission,
        Err(error) => panic!("{tag} {boundary:?}: admission failed: {error}"),
    };
    let mut branch = snapshot
        .instantiate_edited(admission)
        .expect("instantiate edited");
    let prefix = artifacts(&mut branch);
    branch.try_continue().expect("continue edited");
    assert_eq!(branch.phase(), AttemptPhase::Finished, "{tag}");
    let actual = artifacts(&mut branch);
    assert_same_artifacts(&expected, &actual, tag);
    assert_eq!(terminal(&branch), expected_terminal, "{tag} terminal");
    assert_artifacts_have_prefix(&prefix, &actual, tag);
    // The snapshot owner remains usable independently.
    owner.try_continue().expect("owner continue");
    assert_eq!(terminal(&owner), original_terminal, "owner terminal");

    // Same immutable snapshot, a second distinct admission.
    if !memory {
        std::fs::write(run_root.join("main.tex"), plain_second_edit()).expect("second edit");
    }
    let second_bytes = plain_second_edit();
    let second_admission = snapshot
        .admit_main_suffix_edit(
            &session,
            if memory {
                EditedInput::Memory(&second_bytes)
            } else {
                EditedInput::Disk
            },
        )
        .expect("second admission");
    let mut second = snapshot
        .instantiate_edited(second_admission)
        .expect("second branch");
    second.try_continue().expect("second continue");
    let oracle_root2 = root.join("oracle2");
    copy_tree_preserving(&template, &oracle_root2);
    if !memory {
        std::fs::write(oracle_root2.join("main.tex"), &second_bytes).expect("oracle2 edit");
    }
    let (expected2, terminal2) = if memory {
        clean_memory_run(&oracle_root2, &second_bytes)
    } else {
        clean_run(&oracle_root2, "main.tex", "main")
    };
    assert_same_artifacts(&expected2, &artifacts(&mut second), "second edit");
    assert_eq!(terminal(&second), terminal2, "second terminal");
    cleanup(&root);
}

#[test]
fn edit_plain_disk_endpreamble_matches_clean() {
    assert_edited_row(
        "edit-plain-disk-preamble",
        SnapshotBoundary::EndPreamble,
        false,
        plain_edit(),
    );
}

#[test]
fn edit_plain_disk_after_first_shipout_matches_clean() {
    assert_edited_row(
        "edit-plain-disk-firstpage",
        SnapshotBoundary::AfterFirstShipout,
        false,
        plain_edit(),
    );
}

#[test]
fn edit_plain_memory_endpreamble_matches_clean() {
    assert_edited_row(
        "edit-plain-memory-preamble",
        SnapshotBoundary::EndPreamble,
        true,
        plain_edit(),
    );
}

fn case_a_edit() -> Vec<u8> {
    let source = std::fs::read(fixture_a().join("main.tex")).expect("fixture A source");
    let marker = b"Stable paragraph text ends the original run.";
    let offset = source
        .windows(marker.len())
        .position(|window| window == marker)
        .expect("case A marker");
    let mut edited = source;
    edited.splice(
        offset..offset + marker.len(),
        b"Stable paragraph text ends the edited run."
            .iter()
            .copied(),
    );
    edited
}

fn assert_case_a_row(tag: &str, boundary: SnapshotBoundary) {
    if format_path().is_none() {
        eprintln!("skipping {tag}: format missing");
        return;
    }
    let root = scratch(tag);
    let template = prepare_case_a(&root);
    let edited = case_a_edit();
    let oracle_root = root.join("oracle");
    copy_tree_preserving(&template, &oracle_root);
    std::fs::write(oracle_root.join("main.tex"), &edited).expect("oracle edit");
    let (expected, expected_terminal) = clean_run(&oracle_root, "main.tex", "main");
    assert_pdf_contract(&expected, 2, 2, true);

    let run_root = root.join("run");
    copy_tree_preserving(&template, &run_root);
    let (session, owner, snapshot) = paused_snapshot(&run_root, boundary);
    std::fs::write(run_root.join("main.tex"), &edited).expect("post-capture edit");
    let admission = snapshot
        .admit_main_suffix_edit(&session, EditedInput::Disk)
        .unwrap_or_else(|error| panic!("{tag} {boundary:?}: admission failed: {error}"));
    let mut branch = snapshot
        .instantiate_edited(admission)
        .expect("instantiate edited");
    branch.try_continue().expect("continue edited");
    assert_same_artifacts(&expected, &artifacts(&mut branch), tag);
    assert_eq!(terminal(&branch), expected_terminal, "{tag} terminal");
    assert_pdf_contract(&artifacts(&mut branch), 2, 2, true);
    branch.commit().expect("case A edited commit");
    owner.discard();
    cleanup(&root);
}

#[test]
fn edit_hyperref_case_a_endpreamble_matches_clean_pass2() {
    assert_case_a_row("edit-case-a-preamble", SnapshotBoundary::EndPreamble);
}

#[test]
fn edit_hyperref_case_a_after_first_shipout_matches_clean_pass2() {
    assert_case_a_row("edit-case-a-firstpage", SnapshotBoundary::AfterFirstShipout);
}

fn case_b_edit() -> Vec<u8> {
    let source = std::fs::read(fixture_b().join("main.tex")).expect("fixture B source");
    let marker = b"\\end{document}";
    let offset = source
        .windows(marker.len())
        .rposition(|window| window == marker)
        .expect("case B end");
    let mut edited = source;
    edited.splice(
        offset..offset,
        b"\\par Edited suffix after the captured warm-aux first page.\\par\n"
            .iter()
            .copied(),
    );
    edited
}

fn assert_case_b_row(tag: &str, boundary: SnapshotBoundary) {
    if format_path().is_none() {
        eprintln!("skipping {tag}: format missing");
        return;
    }
    let root = scratch(tag);
    let template = prepare_case_b(&root);
    let edited = case_b_edit();
    let oracle_root = root.join("oracle");
    copy_tree_preserving(&template, &oracle_root);
    std::fs::write(oracle_root.join("main.tex"), &edited).expect("oracle edit");
    let (expected, expected_terminal) = clean_run(&oracle_root, "main.tex", "main");
    let pdf = expected
        .iter()
        .find(|(name, _)| name.ends_with(".pdf"))
        .map(|(_, bytes)| bytes)
        .expect("02010 PDF");
    assert_eq!(
        lopdf::Document::load_mem(pdf)
            .expect("parse 02010 PDF")
            .get_pages()
            .len(),
        27,
        "02010 page count"
    );

    let run_root = root.join("run");
    copy_tree_preserving(&template, &run_root);
    let (session, owner, snapshot) = paused_snapshot(&run_root, boundary);
    std::fs::write(run_root.join("main.tex"), &edited).expect("post-capture edit");
    let admission = snapshot
        .admit_main_suffix_edit(&session, EditedInput::Disk)
        .unwrap_or_else(|error| panic!("{tag} {boundary:?}: admission failed: {error}"));
    let mut branch = snapshot
        .instantiate_edited(admission)
        .expect("instantiate edited");
    branch.try_continue().expect("continue edited");
    assert_same_artifacts(&expected, &artifacts(&mut branch), tag);
    assert_eq!(terminal(&branch), expected_terminal, "{tag} terminal");
    branch.commit().expect("case B edited commit");
    owner.discard();
    cleanup(&root);
}

#[test]
fn edit_02010_warm_aux_after_first_shipout_matches_clean() {
    assert_case_b_row("edit-02010-firstpage", SnapshotBoundary::AfterFirstShipout);
}

fn write_and_capture(
    dir: &Path,
    source: &[u8],
    boundary: SnapshotBoundary,
) -> (Session, CompileAttempt, SessionSnapshot) {
    std::fs::write(dir.join("main.tex"), source).expect("staged source");
    paused_snapshot(dir, boundary)
}

#[test]
fn edit_negative_disabled_profile_is_unavailable() {
    if format_path().is_none() {
        return;
    }
    let root = scratch("edit-disabled");
    let template = prepare_plain(&root);
    let run_root = root.join("run");
    copy_tree_preserving(&template, &run_root);
    let session = open_session(&PathBuf::from(format_path().unwrap()), &run_root);
    let mut attempt = start(&session, "main.tex", "main");
    assert!(matches!(
        attempt
            .try_run_until(SnapshotBoundary::EndPreamble)
            .expect("pause"),
        RunUntil::Paused(_)
    ));
    let snapshot = attempt.snapshot().expect("snapshot");
    let error = snapshot.admit_main_suffix_edit(&session, EditedInput::Disk);
    let error = admission_err(error);
    assert!(matches!(
        error,
        EditAdmissionError::Unavailable(EditUnavailableReason::ObservationDisabled)
    ));
    attempt.discard();
    cleanup(&root);
}

#[test]
fn edit_negative_consumed_prefix_or_buffered_line_changed() {
    if format_path().is_none() {
        return;
    }
    let root = scratch("edit-prefix");
    let template = prepare_plain(&root);
    let run_root = root.join("run");
    copy_tree_preserving(&template, &run_root);
    let (session, owner, snapshot) = paused_snapshot(&run_root, SnapshotBoundary::EndPreamble);
    // Mutate the buffered `\begin{document}` line (and also check preamble line).
    for marker in [
        b"\\begin{document}".as_slice(),
        b"\\documentclass".as_slice(),
    ] {
        let mut edited = plain_source();
        let offset = edited
            .windows(marker.len())
            .position(|window| window == marker)
            .expect("prefix marker");
        edited.insert(offset, b' ');
        std::fs::write(run_root.join("main.tex"), &edited).expect("prefix edit");
        let error = snapshot.admit_main_suffix_edit(&session, EditedInput::Disk);
        let error = admission_err(error);
        assert!(
            matches!(error, EditAdmissionError::PrefixOrBufferedLineChanged),
            "{error:?}"
        );
    }
    owner.discard();
    cleanup(&root);
}

#[test]
fn edit_negative_identical_source_has_no_unread_suffix() {
    if format_path().is_none() {
        return;
    }
    let root = scratch("edit-identical");
    let template = prepare_plain(&root);
    let run_root = root.join("run");
    copy_tree_preserving(&template, &run_root);
    let (session, owner, snapshot) = paused_snapshot(&run_root, SnapshotBoundary::EndPreamble);
    std::fs::write(run_root.join("main.tex"), plain_source()).expect("same source");
    let error = snapshot.admit_main_suffix_edit(&session, EditedInput::Disk);
    let error = admission_err(error);
    assert!(
        matches!(error, EditAdmissionError::NoUnreadSuffix),
        "{error:?}"
    );
    owner.discard();
    cleanup(&root);
}

#[test]
fn edit_negative_admission_token_cannot_cross_snapshots() {
    if format_path().is_none() {
        return;
    }
    let root = scratch("edit-cross");
    let template = prepare_plain(&root);
    let run_a = root.join("run-a");
    let run_b = root.join("run-b");
    copy_tree_preserving(&template, &run_a);
    copy_tree_preserving(&template, &run_b);
    let (session_a, owner_a, snapshot_a) = paused_snapshot(&run_a, SnapshotBoundary::EndPreamble);
    let (_session_b, owner_b, snapshot_b) = paused_snapshot(&run_b, SnapshotBoundary::EndPreamble);
    let edited = plain_edit();
    std::fs::write(run_a.join("main.tex"), &edited).expect("edit A");
    let admission = snapshot_a
        .admit_main_suffix_edit(&session_a, EditedInput::Disk)
        .expect("admission A");
    assert!(matches!(
        snapshot_b.instantiate_edited(admission),
        Err(SnapshotError::AdmissionFromDifferentSnapshot)
    ));
    owner_a.discard();
    owner_b.discard();
    cleanup(&root);
}

#[test]
fn edit_negative_main_raw_utility_is_unavailable() {
    if format_path().is_none() {
        return;
    }
    let root = scratch("edit-rawutil");
    let template = prepare_plain(&root);
    let run_root = root.join("run");
    copy_tree_preserving(&template, &run_root);
    let source = b"\\documentclass{article}\n\\typeout{SIZE:\\pdffilesize{main.tex}}\n\\begin{document}\nFirst page text.\n\\newpage\nSecond page text.\n\\end{document}\n";
    let (session, owner, snapshot) =
        write_and_capture(&run_root, source, SnapshotBoundary::EndPreamble);
    let edited = source
        .iter()
        .copied()
        .chain(b"Edited tail.\n".iter().copied())
        .collect::<Vec<_>>();
    std::fs::write(run_root.join("main.tex"), &edited).expect("edit");
    let error = snapshot.admit_main_suffix_edit(&session, EditedInput::Disk);
    let error = admission_err(error);
    assert!(
        matches!(
            error,
            EditAdmissionError::Unavailable(EditUnavailableReason::MainSourceRawUtility(_))
        ),
        "{error:?}"
    );
    owner.discard();
    cleanup(&root);
}

#[test]
fn edit_negative_same_len_mtime_external_rewrite_refused() {
    if format_path().is_none() {
        return;
    }
    let root = scratch("edit-external");
    let template = prepare_case_a(&root);
    let run_root = root.join("run");
    copy_tree_preserving(&template, &run_root);
    let (session, owner, snapshot) = paused_snapshot(&run_root, SnapshotBoundary::EndPreamble);
    let edited = case_a_edit();
    std::fs::write(run_root.join("main.tex"), &edited).expect("edit");
    let image = run_root.join("gray8.png");
    let modified = std::fs::metadata(&image).unwrap().modified().unwrap();
    let mut bytes = std::fs::read(&image).unwrap();
    let middle = bytes.len() / 2;
    bytes[middle] ^= 0x01;
    std::fs::write(&image, &bytes).unwrap();
    let file = std::fs::OpenOptions::new()
        .write(true)
        .open(&image)
        .unwrap();
    file.set_times(
        std::fs::FileTimes::new()
            .set_modified(modified)
            .set_accessed(modified),
    )
    .unwrap();
    drop(file);
    let error = snapshot.admit_main_suffix_edit(&session, EditedInput::Disk);
    let error = admission_err(error);
    match error {
        EditAdmissionError::ReadsetChanged(mismatch) => {
            assert_eq!(mismatch.category, "ExternalInputChanged");
        }
        other => panic!("unexpected error {other:?}"),
    }
    owner.discard();
    cleanup(&root);
}

#[test]
fn edit_negative_new_local_baseline_file_refused() {
    if format_path().is_none() {
        return;
    }
    let root = scratch("edit-local-new");
    let template = prepare_plain(&root);
    let run_root = root.join("run");
    copy_tree_preserving(&template, &run_root);
    let (session, owner, snapshot) = paused_snapshot(&run_root, SnapshotBoundary::EndPreamble);
    std::fs::write(run_root.join("main.tex"), plain_edit()).expect("edit");
    std::fs::write(run_root.join("new-local.txt"), b"future local").expect("new local");
    let error = snapshot.admit_main_suffix_edit(&session, EditedInput::Disk);
    let error = admission_err(error);
    match error {
        EditAdmissionError::ReadsetChanged(mismatch) => {
            assert_eq!(mismatch.category, "LocalBaselineChanged");
        }
        other => panic!("unexpected error {other:?}"),
    }
    owner.discard();
    cleanup(&root);
}

#[test]
fn edit_negative_post_admission_external_change_poisons_commit() {
    if format_path().is_none() {
        return;
    }
    let root = scratch("edit-poison");
    let template = prepare_plain(&root);
    let run_root = root.join("run");
    copy_tree_preserving(&template, &run_root);
    let (session, owner, snapshot) = paused_snapshot(&run_root, SnapshotBoundary::EndPreamble);
    let edited = plain_edit();
    std::fs::write(run_root.join("main.tex"), &edited).expect("edit");
    let admission = snapshot
        .admit_main_suffix_edit(&session, EditedInput::Disk)
        .expect("admission");
    let mut branch = snapshot
        .instantiate_edited(admission)
        .expect("edited branch");
    // Change a pre-capture external input after admission; continuation never
    // re-reads main.aux, so only the full commit revalidation can catch it.
    let aux = run_root.join("main.aux");
    let mut aux_bytes = std::fs::read(&aux).expect("aux");
    aux_bytes.push(b'\n');
    std::fs::write(&aux, &aux_bytes).expect("late aux change");
    branch.try_continue().expect("continue");
    let before = record_files(&run_root);
    let error = branch.commit().expect_err("commit must refuse");
    assert!(
        matches!(error, CommitError::EditEpochChanged { .. }),
        "{error:?}"
    );
    assert_eq!(before, record_files(&run_root), "durable outputs unchanged");
    owner.discard();
    cleanup(&root);
}

#[test]
fn edit_negative_endlinechar_and_malformed_cursor_are_distinct() {
    if format_path().is_none() {
        return;
    }
    let root = scratch("edit-cursor-meta");
    let template = prepare_plain(&root);
    let run_root = root.join("run");
    copy_tree_preserving(&template, &run_root);
    let (_session, owner, snapshot) = paused_snapshot(&run_root, SnapshotBoundary::EndPreamble);
    let (source, prefix) = match &snapshot.edit_baseline {
        EditSnapshotBaseline::Available { source, prefix } => (source.clone(), prefix.clone()),
        other => panic!("baseline unavailable: {other:?}"),
    };
    let mut vm = super::snapshot::deep_clone_vm(snapshot.captured_vm()).expect("clone vm");
    vm.eqtb.set_int_par(crate::eqtb::END_LINE_CHAR_CODE, 10);
    assert!(matches!(
        main_prefix_matches(&vm, &source, &prefix),
        Err(EditAdmissionError::EndLineCharChanged)
    ));
    let mut vm = super::snapshot::deep_clone_vm(snapshot.captured_vm()).expect("clone vm");
    vm.input_stack[prefix.file_level_index].loc = prefix.buffer_limit + 2;
    assert!(matches!(
        main_prefix_matches(&vm, &source, &prefix),
        Err(EditAdmissionError::BufferedLineChanged)
    ));
    owner.discard();
    cleanup(&root);
}

#[test]
fn edit_negative_published_pass_baseline_change_refused() {
    if format_path().is_none() {
        return;
    }
    let root = scratch("edit-published");
    let template = prepare_plain(&root);
    let run_root = root.join("run");
    copy_tree_preserving(&template, &run_root);
    let (session, owner, snapshot) = paused_snapshot(&run_root, SnapshotBoundary::EndPreamble);
    let mut aux = std::fs::read(run_root.join("main.aux")).expect("aux");
    aux.extend_from_slice(b"\n\\relax\n");
    std::fs::write(run_root.join("main.aux"), aux).expect("changed pass baseline");
    std::fs::write(run_root.join("main.tex"), plain_edit()).expect("edit");
    let error = admission_err(snapshot.admit_main_suffix_edit(&session, EditedInput::Disk));
    match error {
        EditAdmissionError::ReadsetChanged(mismatch) => {
            assert!(
                matches!(
                    mismatch.category,
                    "ExternalSourceChanged" | "ExternalInputChanged" | "ExternalMetadataChanged"
                ),
                "{mismatch:?}"
            );
        }
        other => panic!("unexpected error {other:?}"),
    }
    owner.discard();
    cleanup(&root);
}

#[test]
fn edit_negative_late_new_local_input_poisons_commit() {
    if format_path().is_none() {
        return;
    }
    let root = scratch("edit-late-input");
    let dir = root.join("baseline");
    std::fs::create_dir_all(&dir).expect("baseline");
    let source = b"\\documentclass{article}\n\\begin{document}\nFirst page text.\\newpage\n\\input{future.tex}\nSecond page suffix text.\n\\end{document}\n";
    std::fs::write(dir.join("main.tex"), source).expect("source");
    std::fs::write(dir.join("future.tex"), b"seed\n").expect("seed future");
    let seed = open_enabled(&dir);
    let mut seed_attempt = start(&seed, "main.tex", "main");
    assert!(!seed_attempt.try_run().expect("seed run").exit_failure);
    seed_attempt.commit().expect("seed commit");
    std::fs::remove_file(dir.join("future.tex")).expect("remove seed future");

    let run_root = root.join("run");
    copy_tree_preserving(&dir, &run_root);
    let (session, _owner, snapshot) =
        paused_snapshot(&run_root, SnapshotBoundary::AfterFirstShipout);
    let marker = b"Second page suffix text.";
    let offset = source
        .windows(marker.len())
        .position(|window| window == marker)
        .expect("marker");
    let mut edited = source.to_vec();
    edited.splice(
        offset..offset + marker.len(),
        b"Second page edited suffix.".iter().copied(),
    );
    std::fs::write(run_root.join("main.tex"), &edited).expect("edit");
    let admission = snapshot
        .admit_main_suffix_edit(&session, EditedInput::Disk)
        .expect("admission");
    let mut branch = snapshot.instantiate_edited(admission).expect("branch");
    std::fs::write(run_root.join("future.tex"), b"late local input\n").expect("late future");
    branch.try_continue().expect("continue");
    let before = record_files(&run_root);
    let error = branch
        .commit()
        .expect_err("late unreceipted input must refuse");
    assert!(
        matches!(error, CommitError::EditEpochChanged { .. }),
        "{error:?}"
    );
    assert_eq!(before, record_files(&run_root), "durable outputs unchanged");
    cleanup(&root);
}

#[test]
fn edit_02010_warm_aux_endpreamble_matches_clean() {
    assert_case_b_row("edit-02010-preamble", SnapshotBoundary::EndPreamble);
}

#[test]
fn edit_plain_disk_committed_branch_publishes_exact_edited_outputs() {
    if format_path().is_none() {
        return;
    }
    let root = scratch("edit-commit");
    let template = prepare_plain(&root);
    let edited = plain_edit();
    let oracle_root = root.join("oracle");
    copy_tree_preserving(&template, &oracle_root);
    std::fs::write(oracle_root.join("main.tex"), &edited).expect("oracle edit");
    let (expected, expected_terminal) = clean_run(&oracle_root, "main.tex", "main");
    let run_root = root.join("run");
    copy_tree_preserving(&template, &run_root);
    let (session, owner, snapshot) = paused_snapshot(&run_root, SnapshotBoundary::EndPreamble);
    std::fs::write(run_root.join("main.tex"), &edited).expect("edit");
    let admission = snapshot
        .admit_main_suffix_edit(&session, EditedInput::Disk)
        .expect("admission");
    let mut branch = snapshot.instantiate_edited(admission).expect("branch");
    branch.try_continue().expect("continue");
    assert_eq!(terminal(&branch), expected_terminal);
    branch.commit().expect("committed edited branch");
    for (name, bytes) in &expected {
        let actual = std::fs::read(run_root.join(name)).expect("published artifact");
        assert_eq!(&actual, bytes, "published {name}");
    }
    owner.discard();
    cleanup(&root);
}

#[test]
fn edit_plain_memory_committed_branch_keeps_disk_source_untouched() {
    if format_path().is_none() {
        return;
    }
    let root = scratch("edit-memory-commit");
    let template = prepare_plain(&root);
    let edited = plain_edit();
    let oracle_root = root.join("oracle");
    copy_tree_preserving(&template, &oracle_root);
    let (expected, expected_terminal) = clean_memory_run(&oracle_root, &edited);
    let run_root = root.join("run");
    copy_tree_preserving(&template, &run_root);
    let original = std::fs::read(run_root.join("main.tex")).expect("original");
    let (session, owner, snapshot) =
        paused_memory_snapshot(&run_root, SnapshotBoundary::EndPreamble, &original);
    let admission = snapshot
        .admit_main_suffix_edit(&session, EditedInput::Memory(&edited))
        .expect("memory admission");
    let mut branch = snapshot.instantiate_edited(admission).expect("branch");
    branch.try_continue().expect("continue");
    assert_eq!(terminal(&branch), expected_terminal);
    branch.commit().expect("memory branch commit");
    assert_eq!(
        std::fs::read(run_root.join("main.tex")).expect("disk source"),
        original,
        "memory source must never publish over disk"
    );
    for (name, bytes) in &expected {
        let actual = std::fs::read(run_root.join(name)).expect("published artifact");
        assert_eq!(&actual, bytes, "published {name}");
    }
    owner.discard();
    cleanup(&root);
}

#[test]
fn edit_memory_future_reread_and_stat_see_admitted_bytes() {
    if format_path().is_none() {
        return;
    }
    let root = scratch("edit-memory-reread");
    let dir = root.join("baseline");
    std::fs::create_dir_all(&dir).expect("baseline");
    let source = b"\\documentclass{article}\n\\begin{document}\nFirst page.\\newpage\n\\typeout{SIZE:\\pdffilesize{main.tex}}\n\\typeout{MD5:\\pdfmdfivesum file {main.tex}}\nSecond page edited marker.\n\\end{document}\n";
    std::fs::write(dir.join("main.tex"), source).expect("source");
    let seed = open_enabled(&dir);
    let mut seed_attempt = start(&seed, "main.tex", "main");
    assert!(!seed_attempt.try_run().expect("seed").exit_failure);
    seed_attempt.commit().expect("seed commit");
    let edited = source
        .windows(b"Second page edited marker.".len())
        .position(|window| window == b"Second page edited marker.")
        .map(|offset| {
            let mut bytes = source.to_vec();
            bytes.splice(
                offset..offset + b"Second page edited marker.".len(),
                b"Second page reread edited marker.".iter().copied(),
            );
            bytes
        })
        .expect("marker");

    let oracle_root = root.join("oracle");
    copy_tree_preserving(&dir, &oracle_root);
    let (expected, expected_terminal) = clean_memory_run(&oracle_root, &edited);
    let run_root = root.join("run");
    copy_tree_preserving(&dir, &run_root);
    let (session, owner, snapshot) =
        paused_memory_snapshot(&run_root, SnapshotBoundary::AfterFirstShipout, source);
    let admission = snapshot
        .admit_main_suffix_edit(&session, EditedInput::Memory(&edited))
        .expect("memory admission");
    let mut branch = snapshot.instantiate_edited(admission).expect("branch");
    branch.try_continue().expect("continue");
    assert_same_artifacts(&expected, &artifacts(&mut branch), "memory reread");
    assert_eq!(
        terminal(&branch),
        expected_terminal,
        "memory reread terminal"
    );
    let log = String::from_utf8_lossy(&terminal(&branch)).to_string();
    assert!(log.contains("SIZE:"));
    assert!(log.contains("MD5:"));
    branch.commit().expect("memory reread commit");
    assert_eq!(
        std::fs::read(run_root.join("main.tex")).expect("disk source"),
        source,
        "memory source must not publish over disk"
    );
    owner.discard();
    cleanup(&root);
}

#[test]
fn edit_negative_each_main_raw_utility_is_unavailable() {
    if format_path().is_none() {
        return;
    }
    let expressions = [
        ("\\pdffilesize{main.tex}", "file metadata utility"),
        ("\\pdffilemoddate{main.tex}", "file metadata utility"),
        ("\\pdfmdfivesum file {main.tex}", "pdfmdfivesum file"),
        ("\\pdffiledump offset 0 length 4 {main.tex}", "pdffiledump"),
    ];
    for (index, (expression, expected_detail)) in expressions.iter().enumerate() {
        let root = scratch(&format!("edit-raw-{index}"));
        let dir = root.join("run");
        std::fs::create_dir_all(&dir).expect("run dir");
        let source = format!(
            "\\documentclass{{article}}\n\\typeout{{RAW:{expression}}}\n\\begin{{document}}\nFirst page.\\newpage\nSecond page.\\end{{document}}\n"
        );
        let (session, owner, snapshot) =
            write_and_capture(&dir, source.as_bytes(), SnapshotBoundary::AfterFirstShipout);
        let mut edited = source.into_bytes();
        edited.extend_from_slice(b"% edited suffix\n");
        std::fs::write(dir.join("main.tex"), &edited).expect("edit");
        let error = admission_err(snapshot.admit_main_suffix_edit(&session, EditedInput::Disk));
        match error {
            EditAdmissionError::Unavailable(EditUnavailableReason::MainSourceRawUtility(
                detail,
            )) => assert_eq!(detail, *expected_detail, "{expression}"),
            other => panic!("{expression}: unexpected error {other:?}"),
        }
        owner.discard();
        cleanup(&root);
    }
}

#[test]
fn edit_negative_lookup_absence_became_present() {
    if format_path().is_none() {
        return;
    }
    let root = scratch("edit-absence");
    let dir = root.join("baseline");
    std::fs::create_dir_all(&dir).expect("baseline");
    let source = b"\\documentclass{article}\n\\IfFileExists{future.tex}{\\typeout{FOUND}}{\\typeout{MISSING}}\n\\begin{document}\nFirst page.\\newpage\nSecond page.\\end{document}\n";
    std::fs::write(dir.join("main.tex"), source).expect("source");
    let seed = open_enabled(&dir);
    let mut seed_attempt = start(&seed, "main.tex", "main");
    assert!(!seed_attempt.try_run().expect("seed").exit_failure);
    seed_attempt.commit().expect("seed commit");
    let run_root = root.join("run");
    copy_tree_preserving(&dir, &run_root);
    let (session, owner, snapshot) =
        paused_snapshot(&run_root, SnapshotBoundary::AfterFirstShipout);
    std::fs::write(run_root.join("future.tex"), b"now present\n").expect("future");
    let mut edited = source.to_vec();
    edited.extend_from_slice(b"% edited suffix\n");
    std::fs::write(run_root.join("main.tex"), &edited).expect("edit");
    let error = admission_err(snapshot.admit_main_suffix_edit(&session, EditedInput::Disk));
    match error {
        EditAdmissionError::ReadsetChanged(mismatch) => {
            assert_eq!(mismatch.category, "AbsenceBecamePresent", "{mismatch:?}");
        }
        other => panic!("unexpected error {other:?}"),
    }
    owner.discard();
    cleanup(&root);
}

#[test]
fn edit_negative_second_main_open_input_is_unavailable() {
    if format_path().is_none() {
        return;
    }
    let root = scratch("edit-openin-main");
    let dir = root.join("run");
    std::fs::create_dir_all(&dir).expect("run dir");
    let source = b"\\documentclass{article}\n\\openin0=main.tex\n\\read0 to \\mainline\n\\begin{document}\nFirst page.\\newpage\nSecond page.\\end{document}\n";
    let (session, owner, snapshot) =
        write_and_capture(&dir, source, SnapshotBoundary::AfterFirstShipout);
    let mut edited = source.to_vec();
    edited.extend_from_slice(b"% edited suffix\n");
    std::fs::write(dir.join("main.tex"), &edited).expect("edit");
    let error = admission_err(snapshot.admit_main_suffix_edit(&session, EditedInput::Disk));
    assert!(
        matches!(
            error,
            EditAdmissionError::Unavailable(EditUnavailableReason::SecondMainSourceOccurrence)
        ),
        "{error:?}"
    );
    owner.discard();
    cleanup(&root);
}

#[test]
fn edit_negative_post_admission_cached_image_change_poisons_commit() {
    if format_path().is_none() {
        return;
    }
    let root = scratch("edit-image-poison");
    let template = prepare_case_a(&root);
    let run_root = root.join("run");
    copy_tree_preserving(&template, &run_root);
    let (session, owner, snapshot) = paused_snapshot(&run_root, SnapshotBoundary::EndPreamble);
    let edited = case_a_edit();
    std::fs::write(run_root.join("main.tex"), &edited).expect("edit");
    let admission = snapshot
        .admit_main_suffix_edit(&session, EditedInput::Disk)
        .expect("admission");
    let mut branch = snapshot.instantiate_edited(admission).expect("branch");
    let image = run_root.join("gray8.png");
    let modified = std::fs::metadata(&image).unwrap().modified().unwrap();
    let mut bytes = std::fs::read(&image).unwrap();
    let middle = bytes.len() / 2;
    bytes[middle] ^= 0x01;
    std::fs::write(&image, &bytes).unwrap();
    let file = std::fs::OpenOptions::new()
        .write(true)
        .open(&image)
        .unwrap();
    file.set_times(
        std::fs::FileTimes::new()
            .set_modified(modified)
            .set_accessed(modified),
    )
    .unwrap();
    drop(file);
    branch.try_continue().expect("continue");
    let before = record_files(&run_root);
    let error = branch
        .commit()
        .expect_err("cached image change must refuse");
    assert!(
        matches!(error, CommitError::EditEpochChanged { .. }),
        "{error:?}"
    );
    assert_eq!(before, record_files(&run_root), "durable outputs unchanged");
    owner.discard();
    cleanup(&root);
}

fn custom_source_template(root: &Path, source: &[u8]) -> PathBuf {
    let dir = root.join("baseline");
    std::fs::create_dir_all(&dir).expect("baseline");
    std::fs::write(dir.join("main.tex"), source).expect("source");
    let seed = open_session(&PathBuf::from(format_path().expect("format")), &dir);
    let mut seed_attempt = start(&seed, "main.tex", "main");
    assert!(!seed_attempt.try_run().expect("seed").exit_failure);
    seed_attempt.commit().expect("seed commit");
    dir
}

fn assert_custom_raw_suffix_row(tag: &str, source: &[u8], edited: &[u8]) {
    if format_path().is_none() {
        return;
    }
    let root = scratch(tag);
    let template = custom_source_template(&root, source);
    let oracle_root = root.join("oracle");
    copy_tree_preserving(&template, &oracle_root);
    std::fs::write(oracle_root.join("main.tex"), edited).expect("oracle edit");
    let (expected, expected_terminal) = clean_run(&oracle_root, "main.tex", "main");
    let run_root = root.join("run");
    copy_tree_preserving(&template, &run_root);
    let (session, owner, snapshot) =
        paused_snapshot(&run_root, SnapshotBoundary::AfterFirstShipout);
    std::fs::write(run_root.join("main.tex"), edited).expect("post-capture edit");
    let admission = snapshot
        .admit_main_suffix_edit(&session, EditedInput::Disk)
        .unwrap_or_else(|error| panic!("{tag}: admission failed: {error}"));
    let mut branch = snapshot.instantiate_edited(admission).expect("branch");
    branch.try_continue().expect("continue");
    assert_same_artifacts(&expected, &artifacts(&mut branch), tag);
    assert_eq!(terminal(&branch), expected_terminal, "{tag} terminal");
    branch.commit().expect("custom raw suffix commit");
    owner.discard();
    cleanup(&root);
}

#[test]
fn edit_crlf_raw_suffix_matches_clean() {
    let source = b"\\documentclass{article}\r\n\\begin{document}\r\nFirst page text.\r\n\\newpage\r\nSecond page CRLF text.\r\n\\end{document}\r\n";
    let edited = b"\\documentclass{article}\r\n\\begin{document}\r\nFirst page text.\r\n\\newpage\r\nSecond page edited CRLF text.\r\n\\end{document}\r\n";
    assert_custom_raw_suffix_row("edit-crlf", source, edited);
}

#[test]
fn edit_no_final_newline_raw_suffix_matches_clean() {
    let source = b"\\documentclass{article}\n\\begin{document}\nFirst page text.\n\\newpage\nSecond page text.\nUnread final line text.\\end{document}";
    let edited = b"\\documentclass{article}\n\\begin{document}\nFirst page text.\n\\newpage\nSecond page text.\nUnread final line edited text.\\end{document}";
    assert_custom_raw_suffix_row("edit-no-final-newline", source, edited);
}

#[test]
fn edit_negative_branch_output_cannot_alias_admitted_main_source() {
    if format_path().is_none() {
        return;
    }
    let root = scratch("edit-output-alias");
    let template = prepare_plain(&root);
    let run_root = root.join("run");
    copy_tree_preserving(&template, &run_root);
    let (session, owner, snapshot) = paused_snapshot(&run_root, SnapshotBoundary::EndPreamble);
    let edited = plain_edit();
    std::fs::write(run_root.join("main.tex"), &edited).expect("edit");
    let admission = snapshot
        .admit_main_suffix_edit(&session, EditedInput::Disk)
        .expect("admission");
    let guard = EditGuard::new(
        admission.readset.clone(),
        admission.source.clone(),
        admission.edited_raw_sha256,
        admission.edited_raw.len() as u64,
    );
    let mut layer = FileLayer::with_policy(
        run_root.clone(),
        run_root.clone(),
        Arc::clone(session.resolver()),
        946_684_800,
        ObservationPolicy::Disabled,
    );
    layer.install_edit_guard(guard);
    assert!(layer.open_output(0, "main.tex").is_err());
    assert!(layer.open_log("main.tex").is_err());
    assert!(layer.publish_pdf("main.tex", b"not a pdf").is_err());
    owner.discard();
    cleanup(&root);
}

#[test]
fn edit_negative_hardlinked_main_source_is_unavailable() {
    if format_path().is_none() {
        return;
    }
    let root = scratch("edit-main-hardlink");
    let template = prepare_plain(&root);
    let run_root = root.join("run");
    copy_tree_preserving(&template, &run_root);
    std::fs::hard_link(run_root.join("main.tex"), run_root.join("main-alias.tex"))
        .expect("hardlink source");
    let (session, owner, snapshot) = paused_snapshot(&run_root, SnapshotBoundary::EndPreamble);
    let mut edited = plain_source();
    edited.extend_from_slice(b"% edited suffix\n");
    std::fs::write(run_root.join("main.tex"), &edited).expect("edit");
    let error = admission_err(snapshot.admit_main_suffix_edit(&session, EditedInput::Disk));
    assert!(
        matches!(
            error,
            EditAdmissionError::Unavailable(EditUnavailableReason::MainSourceAliased)
        ),
        "{error:?}"
    );
    owner.discard();
    cleanup(&root);
}

#[test]
fn edit_guard_local_read_binds_actual_returned_bytes() {
    if format_path().is_none() {
        return;
    }
    let root = scratch("edit-actual-local");
    let template = prepare_plain(&root);
    let run_root = root.join("run");
    copy_tree_preserving(&template, &run_root);
    std::fs::write(run_root.join("local-probe.bin"), b"captured local bytes").expect("probe");
    let (session, owner, snapshot) = paused_snapshot(&run_root, SnapshotBoundary::EndPreamble);
    let edited = plain_edit();
    std::fs::write(run_root.join("main.tex"), &edited).expect("edit");
    let admission = snapshot
        .admit_main_suffix_edit(&session, EditedInput::Disk)
        .expect("admission");
    let mut guard = EditGuard::new(
        admission.readset.clone(),
        admission.source.clone(),
        admission.edited_raw_sha256,
        admission.edited_raw.len() as u64,
    );
    let probe = run_root.join("local-probe.bin");
    let id = std::fs::canonicalize(&probe).expect("canonical");
    let inode = {
        use std::os::unix::fs::MetadataExt;
        let meta = std::fs::metadata(&id).expect("metadata");
        Some((meta.dev(), meta.ino()))
    };
    let target = super::io::Target {
        id: id.clone(),
        path: id.clone(),
        entry_path: probe.clone(),
        symlink: None,
        inode,
    };
    guard.check_read(
        &target,
        b"different bytes",
        ReadPhase::ExternalInputBaseline,
    );
    assert!(matches!(
        guard.poisoned().map(|finding| finding.category),
        Some("LocalBaselineChanged")
    ));
    let mut guard = EditGuard::new(
        admission.readset.clone(),
        admission.source.clone(),
        admission.edited_raw_sha256,
        admission.edited_raw.len() as u64,
    );
    guard.check_read(
        &target,
        b"captured local bytes",
        ReadPhase::ExternalInputBaseline,
    );
    assert!(guard.poisoned().is_none(), "{:?}", guard.poisoned());
    owner.discard();
    cleanup(&root);
}

#[test]
fn edit_negative_present_lookup_became_absent_poisons_commit() {
    if format_path().is_none() {
        return;
    }
    let root = scratch("edit-present-absent");
    let dir = root.join("baseline");
    std::fs::create_dir_all(&dir).expect("baseline");
    let source = b"\\documentclass{article}\n\\IfFileExists{future.tex}{\\typeout{ONE}}{\\typeout{ZERO}}\n\\begin{document}\nFirst page.\\newpage\n\\IfFileExists{future.tex}{\\typeout{TWO}}{\\typeout{THREE}}\n\\end{document}\n";
    std::fs::write(dir.join("main.tex"), source).expect("source");
    std::fs::write(dir.join("future.tex"), b"present at capture\n").expect("future");
    let seed = open_enabled(&dir);
    let mut seed_attempt = start(&seed, "main.tex", "main");
    assert!(!seed_attempt.try_run().expect("seed").exit_failure);
    seed_attempt.commit().expect("seed commit");
    let run_root = root.join("run");
    copy_tree_preserving(&dir, &run_root);
    let (session, owner, snapshot) =
        paused_snapshot(&run_root, SnapshotBoundary::AfterFirstShipout);
    let mut edited = source.to_vec();
    edited.extend_from_slice(b"% edited suffix\n");
    std::fs::write(run_root.join("main.tex"), &edited).expect("edit");
    let admission = snapshot
        .admit_main_suffix_edit(&session, EditedInput::Disk)
        .expect("admission");
    let mut branch = snapshot.instantiate_edited(admission).expect("branch");
    std::fs::remove_file(run_root.join("future.tex")).expect("remove future");
    branch.try_continue().expect("continue");
    let before = record_files(&run_root);
    let error = branch
        .commit()
        .expect_err("present became absent must refuse");
    assert!(
        matches!(error, CommitError::EditEpochChanged { .. }),
        "{error:?}"
    );
    assert_eq!(before, record_files(&run_root), "durable outputs unchanged");
    owner.discard();
    cleanup(&root);
}

#[test]
fn edit_negative_branch_openout_alias_cannot_overwrite_main_source() {
    if format_path().is_none() {
        return;
    }
    let root = scratch("edit-openout-main");
    let dir = root.join("baseline");
    std::fs::create_dir_all(&dir).expect("baseline");
    let seed_source = b"\\documentclass{article}\n\\begin{document}\nFirst page text.\n\\newpage\nSecond page suffix text.\n\\end{document}\n";
    std::fs::write(dir.join("main.tex"), seed_source).expect("seed source");
    let seed = open_enabled(&dir);
    let mut seed_attempt = start(&seed, "main.tex", "main");
    assert!(!seed_attempt.try_run().expect("seed").exit_failure);
    seed_attempt.commit().expect("seed commit");

    let source = b"\\documentclass{article}\n\\newwrite\\evil\n\\begin{document}\nFirst page text.\n\\newpage\n\\immediate\\openout\\evil=main.tex\n\\immediate\\write\\evil{DESTROY}\n\\immediate\\closeout\\evil\nSecond page suffix text.\n\\end{document}\n";
    let edited = b"\\documentclass{article}\n\\newwrite\\evil\n\\begin{document}\nFirst page text.\n\\newpage\n\\immediate\\openout\\evil=main.tex\n\\immediate\\write\\evil{DESTROY}\n\\immediate\\closeout\\evil\nSecond page edited suffix text.\n\\end{document}\n";
    let run_root = root.join("run");
    copy_tree_preserving(&dir, &run_root);
    std::fs::write(run_root.join("main.tex"), source).expect("source");
    let (session, owner, snapshot) =
        paused_snapshot(&run_root, SnapshotBoundary::AfterFirstShipout);
    std::fs::write(run_root.join("main.tex"), edited).expect("edited source");
    let admission = snapshot
        .admit_main_suffix_edit(&session, EditedInput::Disk)
        .expect("admission");
    let mut branch = snapshot.instantiate_edited(admission).expect("branch");
    branch.try_continue().expect("continue");
    assert_eq!(
        std::fs::read(run_root.join("main.tex")).expect("source"),
        edited,
        "branch openout overwrote the main source"
    );
    let _ = branch.commit();
    assert_eq!(
        std::fs::read(run_root.join("main.tex")).expect("source"),
        edited,
        "branch commit overwrote the main source"
    );
    owner.discard();
    cleanup(&root);
}

// A real tracked snapshot supplies the readset; each layer below exercises the
// runtime lookup/read/commit seams without needing synthetic font programs.
fn review_late_lookup_fixture(
    root: &Path,
) -> (
    PathBuf,
    PathBuf,
    Session,
    CompileAttempt,
    SessionEditAdmission,
) {
    review_late_lookup_fixture_with_local(root, |_| {})
}

fn review_late_lookup_fixture_with_local(
    root: &Path,
    prepare: impl FnOnce(&Path),
) -> (
    PathBuf,
    PathBuf,
    Session,
    CompileAttempt,
    SessionEditAdmission,
) {
    let template = prepare_plain(root);
    let run = root.join("review-run");
    copy_tree_preserving(&template, &run);
    prepare(&run);
    let external = root.join("external-search");
    std::fs::create_dir_all(external.join("first")).unwrap();
    std::fs::create_dir_all(external.join("second")).unwrap();
    let search = format!(
        "{}:{}:",
        external.join("first").display(),
        external.join("second").display()
    );
    let session = Session::new_with_env_overrides(
        &PathBuf::from(format_path().unwrap()),
        &run,
        enabled_profile(),
        vec![
            ("TFMFONTS".into(), search.clone()),
            ("TEXINPUTS".into(), search),
        ],
    )
    .unwrap();
    let mut owner = start(&session, "main.tex", "main");
    assert!(matches!(
        owner.try_run_until(SnapshotBoundary::EndPreamble).unwrap(),
        RunUntil::Paused(_)
    ));
    let snapshot = owner.snapshot().unwrap();
    let source = std::fs::read_to_string(run.join("main.tex")).unwrap();
    assert!(source.contains("Second page text."));
    std::fs::write(
        run.join("main.tex"),
        source.replace("Second page text.", "Second page edited text."),
    )
    .unwrap();
    let admission = snapshot
        .admit_main_suffix_edit(&session, EditedInput::Disk)
        .unwrap();
    (run, external, session, owner, admission)
}

fn review_guard_layer(
    run: &Path,
    session: &Session,
    admission: &SessionEditAdmission,
) -> FileLayer {
    let mut layer = FileLayer::with_policy(
        run.to_path_buf(),
        run.to_path_buf(),
        Arc::new(session.resolver().fresh_memo_view()),
        946_684_800,
        ObservationPolicy::Enabled,
    );
    layer.install_edit_guard(EditGuard::new(
        admission.readset.clone(),
        admission.source.clone(),
        admission.edited_raw_sha256,
        admission.edited_raw.len() as u64,
    ));
    layer
}

#[test]
fn edit_review_late_font_lookup_revalidates_request_and_alias_identity() {
    if format_path().is_none() {
        return;
    }
    use std::os::unix::fs::symlink;
    for change in [
        "stable",
        "retarget",
        "same-bytes-retarget",
        "second-alias",
        "search-shadow",
    ] {
        let root = scratch(&format!("review-font-{change}"));
        let (run, external, session, owner, admission) = review_late_lookup_fixture(&root);
        let a = external.join("a.tfm");
        let b = external.join("b.tfm");
        std::fs::write(&a, b"first font bytes").unwrap();
        std::fs::write(
            &b,
            if change == "same-bytes-retarget" {
                b"first font bytes".as_slice()
            } else {
                b"other font bytes".as_slice()
            },
        )
        .unwrap();
        let entry = external.join("second/review.tfm");
        symlink(&a, &entry).unwrap();
        let mut layer = review_guard_layer(&run, &session, &admission);
        let request = if change == "search-shadow" {
            "review".to_string()
        } else {
            entry.to_str().unwrap().to_string()
        };
        let (path, _) = layer
            .find_file(&request, pdflatex_rs_kpse::Format::Tfm)
            .unwrap();
        assert_eq!(
            layer.read_file(&path, super::io::ReadMode::Whole).unwrap(),
            b"first font bytes"
        );
        if change == "second-alias" {
            let alias = external.join("alias.tfm");
            symlink(&a, &alias).unwrap();
            let (path, _) = layer
                .find_file(alias.to_str().unwrap(), pdflatex_rs_kpse::Format::Tfm)
                .unwrap();
            layer.read_file(&path, super::io::ReadMode::Whole).unwrap();
            std::fs::remove_file(&alias).unwrap();
            symlink(&b, &alias).unwrap();
        } else if change == "search-shadow" {
            std::fs::write(external.join("first/review.tfm"), b"other font bytes").unwrap();
        } else if change != "stable" {
            std::fs::remove_file(&entry).unwrap();
            symlink(&b, &entry).unwrap();
        }
        let before = record_files(&run);
        let result = layer.commit();
        if change == "stable" {
            assert!(result.is_ok(), "{result:?}");
        } else {
            assert!(
                matches!(result, Err(CommitError::EditEpochChanged { .. })),
                "{change}: {result:?}"
            );
        }
        assert_eq!(before, record_files(&run));
        owner.discard();
        cleanup(&root);
    }
}

#[test]
fn edit_review_new_relative_miss_revalidated_across_external_search_roots() {
    if format_path().is_none() {
        return;
    }
    for appear in [false, true] {
        let root = scratch("review-new-miss");
        let (run, external, session, owner, admission) = review_late_lookup_fixture(&root);
        let mut layer = review_guard_layer(&run, &session, &admission);
        assert!(
            layer
                .find_file("review-new-miss.tex", pdflatex_rs_kpse::Format::Tex)
                .is_none()
        );
        if appear {
            std::fs::write(external.join("first/review-new-miss.tex"), b"now present").unwrap();
        }
        let before = record_files(&run);
        let result = layer.commit();
        if appear {
            assert!(
                matches!(result, Err(CommitError::EditEpochChanged { .. })),
                "{result:?}"
            );
        } else {
            assert!(result.is_ok(), "{result:?}");
        }
        assert_eq!(before, record_files(&run));
        owner.discard();
        cleanup(&root);
    }
}

#[test]
fn edit_review_byte_suffix_selection_matches_runtime_and_preserves_precedence() {
    if format_path().is_none() {
        return;
    }
    use std::os::unix::ffi::OsStrExt;
    for case in [
        "suffix",
        "explicit",
        "exact",
        "captured",
        "new-exact",
        "missing-appears",
    ] {
        let root = scratch(&format!("review-byte-{case}"));
        let bare = std::ffi::OsStr::from_bytes(b"byte-\xff");
        let suffixed = std::ffi::OsStr::from_bytes(b"byte-\xff.tex");
        let (run, _, session, owner, admission) = review_late_lookup_fixture_with_local(
            &root,
            |dir| {
                if case != "missing-appears" {
                    std::fs::write(dir.join(suffixed), b"suffix bytes").unwrap();
                }
                if case == "exact" {
                    std::fs::write(dir.join(bare), b"exact bytes").unwrap();
                }
                if case == "captured" {
                    let asset = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../docs/trial/unread-suffix-snapshot-2026-11-16/fixture/case-a/gray8.png");
                    std::fs::copy(asset, dir.join(suffixed)).unwrap();
                    let source = std::fs::read_to_string(dir.join("main.tex")).unwrap();
                    std::fs::write(
                        dir.join("main.tex"),
                        source.replace(
                            "\\begin{document}",
                            "\\catcode255=12\\relax\n\\pdfximage{byte-^^ff}\n\\begin{document}",
                        ),
                    )
                    .unwrap();
                }
            },
        );
        let mut layer = review_guard_layer(&run, &session, &admission);
        let request: &[u8] = if case == "explicit" {
            b"byte-\xff.tex"
        } else {
            b"byte-\xff"
        };
        let found = layer.find_file_bytes(request, pdflatex_rs_kpse::Format::Tex);
        if case == "missing-appears" {
            assert!(found.is_none());
            std::fs::write(run.join(suffixed), b"new bytes").unwrap();
        } else {
            let (path, _) = found.unwrap();
            let stored =
                std::fs::read(run.join(if case == "exact" { bare } else { suffixed })).unwrap();
            let expected: &[u8] = &stored;
            assert_eq!(
                layer.read_file(&path, super::io::ReadMode::Whole).unwrap(),
                expected
            );
            if case == "new-exact" {
                std::fs::write(run.join(bare), b"higher priority").unwrap();
            }
        }
        let before = record_files(&run);
        let result = layer.commit();
        if case == "new-exact" || case == "missing-appears" {
            assert!(
                matches!(result, Err(CommitError::EditEpochChanged { .. })),
                "{case}: {result:?}"
            );
        } else {
            assert!(result.is_ok(), "{case}: {result:?}");
        }
        assert_eq!(before, record_files(&run));
        owner.discard();
        cleanup(&root);
    }
}

#[test]
fn edit_negative_forged_expected_line_facts_refused_with_identical_raw() {
    if format_path().is_none() {
        return;
    }
    let root = scratch("edit-line-facts");
    let template = prepare_plain(&root);
    let run_root = root.join("run");
    copy_tree_preserving(&template, &run_root);
    let (session, owner, snapshot) = paused_snapshot(&run_root, SnapshotBoundary::EndPreamble);
    let edited = plain_edit();
    std::fs::write(run_root.join("main.tex"), &edited).expect("edited source");
    let admission = snapshot
        .admit_main_suffix_edit(&session, EditedInput::Disk)
        .expect("admission");
    // The untouched readset validates against actual bytes with the new path.
    super::edit::validate_readset(&admission.readset, &admission.source).expect("fresh readset");

    let index = admission
        .readset
        .observations
        .iter()
        .position(|event| {
            matches!(
                event,
                Observation::SourceOpen {
                    file_index,
                    origin: SourceOrigin::Disk,
                    ..
                } if *file_index != 0
            )
        })
        .expect("external disk source open");

    let mut forged = admission.readset.clone();
    match &mut Arc::make_mut(&mut forged.observations)[index] {
        Observation::SourceOpen { line_count, .. } => *line_count += 1,
        _ => unreachable!(),
    }
    let error = super::edit::validate_readset(&forged, &admission.source)
        .expect_err("forged line count must refuse");
    assert_eq!(error.category, "ExternalSourceLinesChanged", "{error:?}");

    let mut forged = admission.readset.clone();
    match &mut Arc::make_mut(&mut forged.observations)[index] {
        Observation::SourceOpen {
            translated_lines_sha256,
            ..
        } => translated_lines_sha256[0] ^= 1,
        _ => unreachable!(),
    }
    let error = super::edit::validate_readset(&forged, &admission.source)
        .expect_err("forged line digest must refuse");
    assert_eq!(error.category, "ExternalSourceLinesChanged", "{error:?}");

    // Byte-identical raw with the original expected facts still passes.
    super::edit::validate_readset(&admission.readset, &admission.source).expect("original readset");
    owner.discard();
    cleanup(&root);
}

#[test]
fn edit_negative_raw_change_that_normalises_to_same_lines_refused() {
    if format_path().is_none() {
        return;
    }
    let root = scratch("edit-normalised-source");
    let template = root.join("baseline");
    std::fs::create_dir_all(&template).expect("baseline");
    let main = b"\\documentclass{article}\n\\begin{document}\n\\input{local.tex}\nFirst page text.\n\\newpage\nSecond page text.\n\\end{document}\n";
    let local = b"First local line.\r\nSecond local line.\n";
    std::fs::write(template.join("main.tex"), main).expect("main");
    std::fs::write(template.join("local.tex"), local).expect("local");
    let seed = open_session(&PathBuf::from(format_path().unwrap()), &template);
    let mut seed_attempt = start(&seed, "main.tex", "main");
    assert!(!seed_attempt.try_run().expect("seed").exit_failure);
    seed_attempt.commit().expect("seed commit");

    let run_root = root.join("run");
    copy_tree_preserving(&template, &run_root);
    let (session, owner, snapshot) =
        paused_snapshot(&run_root, SnapshotBoundary::AfterFirstShipout);
    // Real post-capture main edit; the external file stays untouched here.
    let marker = b"Second page text.";
    let offset = main
        .windows(marker.len())
        .position(|window| window == marker)
        .expect("plain marker");
    let mut edited = main.to_vec();
    edited.splice(
        offset..offset + marker.len(),
        b"Second page edited text.".iter().copied(),
    );
    std::fs::write(run_root.join("main.tex"), &edited).expect("main edit");
    let admission = snapshot
        .admit_main_suffix_edit(&session, EditedInput::Disk)
        .expect("admission");

    let path = run_root.join("local.tex");
    let original = std::fs::read(&path).expect("local bytes");
    let modified = b"First local line. \nSecond local line.\n".to_vec();
    assert_eq!(original.len(), modified.len(), "same metadata length");
    assert_ne!(
        crate::checkpoint::sha256(&original),
        crate::checkpoint::sha256(&modified)
    );
    assert_eq!(
        super::observation::identity_lines_count_and_sha256(&original),
        super::observation::identity_lines_count_and_sha256(&modified),
        "the normalised line facts are equal, so only the raw check can refuse"
    );
    let modified_time = std::fs::metadata(&path).unwrap().modified().unwrap();
    std::fs::write(&path, &modified).expect("normalised rewrite");
    let file = std::fs::OpenOptions::new()
        .write(true)
        .open(&path)
        .unwrap();
    file.set_times(
        std::fs::FileTimes::new()
            .set_modified(modified_time)
            .set_accessed(modified_time),
    )
    .unwrap();
    drop(file);

    let error = super::edit::validate_readset(&admission.readset, &admission.source)
        .expect_err("same-normalised-bytes raw change must refuse");
    assert_eq!(error.category, "ExternalSourceChanged", "{error:?}");
    owner.discard();
    cleanup(&root);
}

fn open_field_sensitive(dir: &Path) -> Session {
    Session::new(
        &PathBuf::from(format_path().expect("format")),
        dir,
        SessionProfile {
            clock: ClockProfile::Fixed {
                secs: 946_684_800,
                micros: 0,
            },
            observation: ObservationPolicy::FieldSensitive,
            ..SessionProfile::default()
        },
    )
    .expect("field-sensitive session")
}

fn paused_field_sensitive(dir: &Path) -> (Session, CompileAttempt, SessionSnapshot) {
    let session = open_field_sensitive(dir);
    let mut attempt = start(&session, "main.tex", "main");
    match attempt
        .try_run_until(SnapshotBoundary::AfterFirstShipout)
        .expect("pause")
    {
        RunUntil::Paused(_) => {}
        RunUntil::Finished(status) => panic!("finished before snapshot: {status:?}"),
    }
    let snapshot = attempt.snapshot().expect("field-sensitive snapshot");
    (session, attempt, snapshot)
}

#[test]
fn field_sensitive_plain_edit_admission_accepts_mixed_scalar_readset() {
    if format_path().is_none() {
        return;
    }
    let root = scratch("field-sensitive-edit-admission");
    let template = prepare_plain(&root);
    let run_root = root.join("run");
    copy_tree_preserving(&template, &run_root);
    copy_file_preserving(&fixture_a().join("imported.pdf"), &run_root.join("imported.pdf"));
    let source = String::from_utf8(plain_source()).unwrap().replace(
        "\\begin{document}", "\\pdfximage{imported.pdf}\n\\begin{document}");
    std::fs::write(run_root.join("main.tex"), &source).unwrap();
    let (session, attempt, snapshot) = paused_field_sensitive(&run_root);
    let edited = source.replace("Second page text.", "Second page edited text.").into_bytes();
    std::fs::write(run_root.join("main.tex"), &edited).expect("post-capture edit");
    let admission = snapshot
        .admit_main_suffix_edit(&session, EditedInput::Disk)
        .expect("field-sensitive admission");
    assert_eq!(admission.readset.policy, ObservationPolicy::FieldSensitive);
    assert!(admission
        .readset
        .observations
        .iter()
        .any(|event| matches!(event, Observation::MetaProbe { .. })));
    assert!(admission.readset.observations.iter().any(|event|
        matches!(event, Observation::Stat { .. })), "live import full Stat coexists with scalar probes");
    super::edit::validate_readset(&admission.readset, &admission.source)
        .expect("fresh field-sensitive readset");
    attempt.discard();
    cleanup(&root);
}

#[test]
fn field_sensitive_captured_unavailable_probe_refuses_edited_reuse() {
    if format_path().is_none() {
        return;
    }
    use std::os::unix::fs::symlink;
    let root = scratch("field-sensitive-edit-unavailable-probe");
    let template = prepare_plain(&root);
    let run_root = root.join("run");
    copy_tree_preserving(&template, &run_root);
    let (session, attempt, snapshot) = paused_field_sensitive(&run_root);
    std::fs::write(run_root.join("main.tex"), plain_edit()).expect("post-capture edit");
    let admission = snapshot
        .admit_main_suffix_edit(&session, EditedInput::Disk)
        .expect("plain field-sensitive admission");
    let external = root.join("external");
    std::fs::create_dir_all(&external).unwrap();
    symlink("absent.bin", external.join("dangling.bin")).unwrap();
    let mut probe_layer = FileLayer::with_policy(
        external.clone(),
        external.clone(),
        Arc::new(session.resolver().fresh_memo_view()),
        946_684_800,
        ObservationPolicy::FieldSensitive,
    );
    assert_eq!(probe_layer.file_size(Path::new("dangling.bin")), None);
    let unavailable = probe_layer
        .ledger()
        .entries()
        .iter()
        .find(|event| matches!(event, Observation::MetaProbe { .. }))
        .expect("explicit failure probe")
        .clone();
    let mut forged = admission.readset.clone();
    Arc::make_mut(&mut forged.observations).push(unavailable);
    let error = super::edit::validate_readset(&forged, &admission.source)
        .expect_err("captured metadata failure must keep reuse unavailable");
    assert_eq!(error.category, "ExternalScalarMetadataUnavailable");
    attempt.discard();
    cleanup(&root);
}

#[test]
fn field_sensitive_scalar_profile_mismatch_refuses() {
    if format_path().is_none() {
        return;
    }
    let root = scratch("field-sensitive-profile-mismatch");
    let template = prepare_plain(&root);
    let run_root = root.join("run");
    copy_tree_preserving(&template, &run_root);
    let (session, attempt, snapshot) = paused_field_sensitive(&run_root);
    std::fs::write(run_root.join("main.tex"), plain_edit()).expect("post-capture edit");
    let admission = snapshot
        .admit_main_suffix_edit(&session, EditedInput::Disk)
        .expect("field-sensitive admission");
    let mut forged = admission.readset.clone();
    forged.policy = ObservationPolicy::Enabled;
    let error = super::edit::validate_readset(&forged, &admission.source)
        .expect_err("scalar probe under Enabled profile must fail closed");
    assert_eq!(error.category, "ObservationPolicyMismatch");
    attempt.discard();
    cleanup(&root);
}

#[test]
fn field_sensitive_scalar_runtime_guard_uses_actual_selected_field() {
    if format_path().is_none() {
        return;
    }
    let root = scratch("field-sensitive-runtime-scalar");
    let template = prepare_plain(&root);
    let run_root = root.join("run");
    copy_tree_preserving(&template, &run_root);
    let (session, owner, snapshot) =
        paused_snapshot(&run_root, SnapshotBoundary::AfterFirstShipout);
    std::fs::write(run_root.join("main.tex"), plain_edit()).unwrap();
    let admission = snapshot
        .admit_main_suffix_edit(&session, EditedInput::Disk)
        .expect("V1 admission for guard fixture");

    let external = root.join("external");
    std::fs::create_dir_all(&external).unwrap();
    let target = external.join("stamp.bin");
    std::fs::write(&target, b"12345678").unwrap();
    let mut probe_layer = FileLayer::with_policy(
        external.clone(),
        external.clone(),
        Arc::new(session.resolver().fresh_memo_view()),
        946_684_800,
        ObservationPolicy::FieldSensitive,
    );
    assert_eq!(probe_layer.file_size(Path::new("stamp.bin")), Some(8));
    let probe_events = probe_layer.ledger().entries().to_vec();
    assert!(matches!(
        probe_events.as_slice(),
        [Observation::MetaProbe {
            probe: super::observation::MetaProbeKind::Size { len: 8 },
            ..
        }]
    ));

    let mut readset = admission.readset.clone();
    readset.policy = ObservationPolicy::FieldSensitive;
    readset.observations = Arc::new(probe_events);
    let mut layer = FileLayer::with_policy(
        run_root.clone(),
        run_root.clone(),
        Arc::new(session.resolver().fresh_memo_view()),
        946_684_800,
        ObservationPolicy::FieldSensitive,
    );
    layer.install_edit_guard(EditGuard::new(
        readset,
        admission.source.clone(),
        admission.edited_raw_sha256,
        admission.edited_raw.len() as u64,
    ));
    assert_eq!(layer.file_size(&target), Some(8));
    assert!(layer
        .edit_guard()
        .is_some_and(|guard| guard.poisoned().is_none()));

    std::fs::write(&target, b"1234").unwrap();
    assert_eq!(layer.file_size(&target), Some(4));
    let poison = layer
        .edit_guard()
        .and_then(|guard| guard.poisoned())
        .expect("changed scalar length must poison");
    assert_eq!(poison.category, "ExternalMetadataChanged");
    owner.discard();
    cleanup(&root);
}

#[test]
fn field_sensitive_scalar_runtime_does_not_use_overlay_receipt_as_external() {
    if format_path().is_none() {
        return;
    }
    let root = scratch("field-sensitive-runtime-phase");
    let template = prepare_plain(&root);
    let run_root = root.join("run");
    copy_tree_preserving(&template, &run_root);
    let (session, owner, snapshot) =
        paused_snapshot(&run_root, SnapshotBoundary::AfterFirstShipout);
    std::fs::write(run_root.join("main.tex"), plain_edit()).unwrap();
    let admission = snapshot
        .admit_main_suffix_edit(&session, EditedInput::Disk)
        .expect("V1 admission for phase fixture");

    let external = root.join("external");
    std::fs::create_dir_all(&external).unwrap();
    let mut probe_layer = FileLayer::with_policy(
        external.clone(),
        external.clone(),
        Arc::new(session.resolver().fresh_memo_view()),
        946_684_800,
        ObservationPolicy::FieldSensitive,
    );
    probe_layer.install_source(Path::new("stamp.bin"), b"12345678".to_vec());
    assert_eq!(probe_layer.file_size(Path::new("stamp.bin")), Some(8));
    let overlay_events = probe_layer.ledger().entries().to_vec();
    assert!(matches!(
        overlay_events.as_slice(),
        [Observation::MetaProbe {
            phase: ReadPhase::SourceOverlay,
            probe: super::observation::MetaProbeKind::Size { len: 8 },
            ..
        }]
    ));
    // The same canonical path now exists externally with the same length.
    std::fs::write(external.join("stamp.bin"), b"12345678").unwrap();

    let mut readset = admission.readset.clone();
    readset.policy = ObservationPolicy::FieldSensitive;
    readset.observations = Arc::new(overlay_events);
    let mut layer = FileLayer::with_policy(
        run_root.clone(),
        run_root.clone(),
        Arc::new(session.resolver().fresh_memo_view()),
        946_684_800,
        ObservationPolicy::FieldSensitive,
    );
    layer.install_edit_guard(EditGuard::new(
        readset,
        admission.source.clone(),
        admission.edited_raw_sha256,
        admission.edited_raw.len() as u64,
    ));
    assert_eq!(layer.file_size(&external.join("stamp.bin")), Some(8));
    let poison = layer
        .edit_guard()
        .and_then(|guard| guard.poisoned())
        .expect("overlay receipt must not validate an external probe");
    assert_eq!(poison.category, "UnreceiptedExternalScalarProbe");
    owner.discard();
    cleanup(&root);
}

#[test]
fn field_sensitive_main_raw_metadata_utility_stays_unavailable() {
    if format_path().is_none() {
        return;
    }
    let sources: [(&str, &[u8]); 2] = [
        (
            "size",
            b"\\documentclass{article}\n\\typeout{MAIN-SIZE:\\pdffilesize{main.tex}}\n\\begin{document}\nFirst page text.\n\\newpage\nSecond page text.\n\\end{document}\n",
        ),
        (
            "date",
            b"\\documentclass{article}\n\\typeout{MAIN-DATE:\\pdffilemoddate{main.tex}}\n\\begin{document}\nFirst page text.\n\\newpage\nSecond page text.\n\\end{document}\n",
        ),
    ];
    for (tag, source) in sources {
        let root = scratch(&format!("field-sensitive-main-util-{tag}"));
        let template = prepare_plain(&root);
        let run_root = root.join("run");
        copy_tree_preserving(&template, &run_root);
        std::fs::write(run_root.join("main.tex"), source).unwrap();
        let (session, attempt, snapshot) = paused_field_sensitive(&run_root);
        match &snapshot.edit_baseline {
            EditSnapshotBaseline::Unavailable(EditUnavailableReason::MainSourceRawUtility(
                detail,
            )) => assert!(detail.contains("metadata"), "{tag}: {detail}"),
            other => panic!("{tag}: unexpected baseline {other:?}"),
        }
        std::fs::write(
            run_root.join("main.tex"),
            source
                .windows(b"Second page text.".len())
                .position(|w| w == b"Second page text.")
                .map(|offset| {
                    let mut bytes = source.to_vec();
                    bytes.splice(
                        offset..offset + b"Second page text.".len(),
                        b"Second page edited text.".iter().copied(),
                    );
                    bytes
                })
                .expect("marker"),
        )
        .unwrap();
        let error = match snapshot.admit_main_suffix_edit(&session, EditedInput::Disk) {
            Ok(_) => panic!("{tag}: main raw utility must stay unavailable"),
            Err(error) => error,
        };
        match error {
            EditAdmissionError::Unavailable(EditUnavailableReason::MainSourceRawUtility(
                detail,
            )) => assert!(detail.contains("metadata"), "{tag}: {detail}"),
            other => panic!("{tag}: unexpected admission error {other:?}"),
        }
        attempt.discard();
        cleanup(&root);
    }
}

#[test]
fn field_sensitive_late_resource_scalar_results_revalidate_without_real_paper() {
    if format_path().is_none() { return; }
    let root = scratch("field-sensitive-late-scalar-unit");
    let template = prepare_plain(&root);
    let run = root.join("run");
    copy_tree_preserving(&template, &run);
    let (session, owner, snapshot) = paused_field_sensitive(&run);
    std::fs::write(run.join("main.tex"), plain_edit()).unwrap();
    let admission = snapshot.admit_main_suffix_edit(&session, EditedInput::Disk).unwrap();
    let path = root.join("external.fd");
    std::fs::write(&path, b"late resource bytes").unwrap();
    let mut layer = FileLayer::with_policy(
        run.clone(),
        run.clone(),
        Arc::new(session.resolver().fresh_memo_view()),
        946_684_800,
        ObservationPolicy::FieldSensitive,
    );
    layer.install_edit_guard(EditGuard::new(
        admission.readset.clone(),
        admission.source.clone(),
        admission.edited_raw_sha256,
        admission.edited_raw.len() as u64,
    ));
    assert!(
        layer
            .find_file(path.to_str().unwrap(), pdflatex_rs_kpse::Format::Tex)
            .is_some()
    );
    let before_probe = layer.edit_guard().unwrap().clone();
    assert_eq!(before_probe.late_resources.len(), 1);
    assert!(layer.file_mod_date(&path).unwrap().is_some());
    assert!(layer.read_file(&path, super::io::ReadMode::Whole).is_some());
    let mut date_guard = layer.edit_guard().unwrap().clone();
    date_guard.revalidate(&layer).expect("unchanged late date");
    let old = std::fs::metadata(&path).unwrap().modified().unwrap();
    let file = std::fs::OpenOptions::new().write(true).open(&path).unwrap();
    file.set_times(std::fs::FileTimes::new().set_modified(old + std::time::Duration::from_secs(86400))).unwrap();
    assert_eq!(date_guard.revalidate(&layer).unwrap_err().category, "ExternalScalarDateChanged");

    // Size-only late observations still ignore unconsumed mtime changes.
    layer.install_edit_guard(before_probe);
    assert_eq!(layer.file_size(&path), Some(19));
    assert!(layer.read_file(&path, super::io::ReadMode::Whole).is_some());
    let mut size_guard = layer.edit_guard().unwrap().clone();
    file.set_times(std::fs::FileTimes::new().set_modified(old + std::time::Duration::from_secs(172800))).unwrap();
    size_guard.revalidate(&layer).expect("same late size and read bytes");
    let bounded_guard = layer.edit_guard().unwrap().clone();
    for _ in 0..4096 { layer.file_size(&path); }
    assert_eq!(layer.edit_guard().unwrap().poisoned().unwrap().category,
        "LateScalarProbeOverflow");
    layer.install_edit_guard(bounded_guard);
    // A path without an accepted bounded late lookup cannot use the rule.
    std::fs::write(root.join("unknown.fd"), b"unknown").unwrap();
    layer.file_size(&root.join("unknown.fd"));
    assert_eq!(layer.edit_guard().unwrap().poisoned().unwrap().category,
        "UnreceiptedExternalScalarProbe");
    owner.discard();
    cleanup(&root);
}

#[test]
fn cr_only_source_admits_suffix_edit_and_rejects_cr_to_crlf_prefix_boundary() {
    if format_path().is_none() {
        return;
    }
    let root = scratch("cr-only-edit-admission");
    let template = root.join("baseline");
    std::fs::create_dir_all(&template).expect("baseline");
    let main = b"\\documentclass{article}\r\\begin{document}\rFirst page CR text.\r\\newpage\rSecond page CR text.\r\\end{document}\r";
    std::fs::write(template.join("main.tex"), main).expect("main");
    let seed = open_session(&PathBuf::from(format_path().unwrap()), &template);
    let mut seed_attempt = start(&seed, "main.tex", "main");
    assert!(!seed_attempt.try_run().expect("seed").exit_failure);
    seed_attempt.commit().expect("seed commit");

    let run = root.join("run");
    copy_tree_preserving(&template, &run);
    let (session, owner, snapshot) = paused_snapshot(&run, SnapshotBoundary::AfterFirstShipout);
    let prefix = match &snapshot.edit_baseline {
        EditSnapshotBaseline::Available { prefix, .. } => prefix.clone(),
        EditSnapshotBaseline::Unavailable(reason) => panic!("expected baseline: {reason:?}"),
    };
    let prefix_len = prefix.raw_prefix_len as usize;
    assert_eq!(
        main[prefix_len - 1],
        b'\r',
        "captured CR-only prefix must end on CR"
    );

    // Turning the saved CR prefix terminator into CRLF changes line next_line's
    // raw boundary even though raw bytes [..prefix_len] are unchanged.
    let mut crlf_mutated = Vec::with_capacity(main.len() + 1);
    crlf_mutated.extend_from_slice(&main[..prefix_len]);
    crlf_mutated.push(b'\n');
    crlf_mutated.extend_from_slice(&main[prefix_len..]);
    let marker = b"Second page CR text.";
    let pos = crlf_mutated
        .windows(marker.len())
        .position(|w| w == marker)
        .expect("marker");
    crlf_mutated.splice(pos..pos + marker.len(), b"Second page CR edited.".iter().copied());
    std::fs::write(run.join("main.tex"), &crlf_mutated).expect("crlf edit");
    assert_eq!(
        snapshot
            .admit_main_suffix_edit(&session, EditedInput::Disk)
            .err(),
        Some(EditAdmissionError::PrefixOrBufferedLineChanged),
        "CR->CRLF mutation at prefix boundary must reject"
    );

    // Pure suffix edit after the CR boundary is admitted cleanly.
    let mut edited = main.to_vec();
    let pos = edited
        .windows(marker.len())
        .position(|w| w == marker)
        .expect("marker");
    edited.splice(pos..pos + marker.len(), b"Second page CR edited.".iter().copied());
    std::fs::write(run.join("main.tex"), &edited).expect("suffix edit");
    let admission = snapshot
        .admit_main_suffix_edit(&session, EditedInput::Disk)
        .expect("CR-only suffix edit should admit");
    assert!(!admission.replacement_lines.is_empty());

    owner.discard();
    cleanup(&root);
}

#[test]
fn field_sensitive_local_baseline_scalar_probe_validation_and_rejection() {
    use std::os::unix::fs::symlink;

    if format_path().is_none() {
        return;
    }
    let root = scratch("field-sensitive-local-scalar-probe");
    let template = prepare_plain(&root);
    let run = root.join("run");
    copy_tree_preserving(&template, &run);
    std::fs::create_dir_all(run.join("figures")).unwrap();
    let local_file = run.join("fig.png");
    let sub_file = run.join("figures/sub.png");
    let local_link = run.join("link.png");
    let dir_link = run.join("sublink");
    let outside = root.join("outside.png");
    std::fs::write(&local_file, b"local-png-12345").unwrap();
    std::fs::write(&sub_file, b"subdir-png-67890").unwrap();
    symlink("fig.png", &local_link).unwrap();
    symlink("figures", &dir_link).unwrap();
    std::fs::write(&outside, b"external-png-000").unwrap();

    let (session, owner, snapshot) = paused_field_sensitive(&run);
    std::fs::write(run.join("main.tex"), plain_edit()).unwrap();
    let admission = snapshot
        .admit_main_suffix_edit(&session, EditedInput::Disk)
        .expect("admit suffix edit");

    let make_layer = |readset: super::edit::EditReadset| {
        let mut layer = FileLayer::with_policy(
            run.clone(),
            run.clone(),
            Arc::new(session.resolver().fresh_memo_view()),
            946_684_800,
            ObservationPolicy::FieldSensitive,
        );
        layer.install_edit_guard(EditGuard::new(
            readset,
            admission.source.clone(),
            admission.edited_raw_sha256,
            admission.edited_raw.len() as u64,
        ));
        layer
    };

    // 1. Unchanged local regular file and `./figures/sub.png` (CurDir spelling)
    //    pass both size and moddate scalar probes and revalidate cleanly.
    let mut layer = make_layer(admission.readset.clone());
    assert_eq!(layer.file_size(Path::new("fig.png")), Some(15));
    assert!(layer.file_mod_date(Path::new("fig.png")).unwrap().is_some());
    assert_eq!(layer.file_size(Path::new("./figures/sub.png")), Some(16));
    assert!(layer
        .file_mod_date(Path::new("./figures/sub.png"))
        .unwrap()
        .is_some());
    assert!(
        layer.edit_guard().unwrap().poisoned().is_none(),
        "unchanged local baseline files must pass scalar probes"
    );
    let mut ok_guard = layer.edit_guard().unwrap().clone();
    ok_guard.revalidate(&layer).expect("unchanged local world revalidates");

    // 2. ParentDir (`..`) spelling inside cwd is refused lexically.
    let mut layer = make_layer(admission.readset.clone());
    assert_eq!(
        layer.file_size(Path::new("figures/../figures/sub.png")),
        Some(16)
    );
    assert_eq!(
        layer.edit_guard().unwrap().poisoned().unwrap().category,
        "UnreceiptedExternalScalarProbe"
    );

    // 3. Leaf symlink inside cwd is rejected with UnsupportedLocalSymlinkScalarProbe.
    let mut layer = make_layer(admission.readset.clone());
    assert_eq!(layer.file_size(Path::new("link.png")), Some(15));
    assert_eq!(
        layer.edit_guard().unwrap().poisoned().unwrap().category,
        "UnsupportedLocalSymlinkScalarProbe"
    );

    // 4. Ancestor symlinked directory inside cwd is rejected.
    let mut layer = make_layer(admission.readset.clone());
    assert_eq!(layer.file_size(Path::new("sublink/sub.png")), Some(16));
    assert!(matches!(
        layer.edit_guard().unwrap().poisoned().unwrap().category,
        "LocalBaselineChanged" | "UnreceiptedExternalScalarProbe"
    ));

    // 5. External file outside cwd still poisons with UnreceiptedExternalScalarProbe.
    let mut layer = make_layer(admission.readset.clone());
    assert_eq!(layer.file_size(&outside), Some(16));
    assert_eq!(
        layer.edit_guard().unwrap().poisoned().unwrap().category,
        "UnreceiptedExternalScalarProbe"
    );

    // 6. Overflowed local_baseline (when expected_world is None) cannot validate probes.
    let mut overflow_readset = admission.readset.clone();
    overflow_readset.expected_world = None;
    let mut overflow_baseline = (*overflow_readset.local_baseline).clone();
    overflow_baseline.overflow = Some(super::observation::LocalBaselineOverflow::Entries);
    overflow_readset.local_baseline = Arc::new(overflow_baseline);
    let mut layer = make_layer(overflow_readset);
    assert_eq!(layer.file_size(Path::new("fig.png")), Some(15));
    assert_eq!(
        layer.edit_guard().unwrap().poisoned().unwrap().category,
        "UnreceiptedExternalScalarProbe"
    );

    // 7. Mid-compile mtime-only mutation poisons moddate immediately AND fails
    //    commit-time revalidate even when only size was probed.
    let orig_mtime = std::fs::metadata(&local_file).unwrap().modified().unwrap();
    let orig_bytes = std::fs::read(&local_file).unwrap();
    let f = std::fs::OpenOptions::new().write(true).open(&local_file).unwrap();
    f.set_times(
        std::fs::FileTimes::new()
            .set_modified(orig_mtime + std::time::Duration::from_secs(3600)),
    )
    .unwrap();
    drop(f);
    let mut layer = make_layer(admission.readset.clone());
    assert!(layer.file_mod_date(Path::new("fig.png")).unwrap().is_some());
    assert_eq!(
        layer.edit_guard().unwrap().poisoned().unwrap().category,
        "LocalBaselineChanged"
    );
    let mut size_layer = make_layer(admission.readset.clone());
    assert_eq!(size_layer.file_size(Path::new("fig.png")), Some(15));
    let mut guard_after_size = size_layer.edit_guard().unwrap().clone();
    assert_eq!(
        guard_after_size.revalidate(&size_layer).unwrap_err().category,
        "LocalBaselineChanged"
    );

    // 8. Mid-compile atomic inode replacement with identical bytes & mtime
    //    poisons immediately on inode mismatch.
    let tmp = run.join(".fig.tmp");
    std::fs::write(&tmp, &orig_bytes).unwrap();
    let f = std::fs::OpenOptions::new().write(true).open(&tmp).unwrap();
    f.set_times(std::fs::FileTimes::new().set_modified(orig_mtime)).unwrap();
    drop(f);
    std::fs::rename(&tmp, &local_file).unwrap();
    let mut layer = make_layer(admission.readset.clone());
    assert_eq!(layer.file_size(Path::new("fig.png")), Some(15));
    assert_eq!(
        layer.edit_guard().unwrap().poisoned().unwrap().category,
        "LocalBaselineChanged"
    );

    // 9. Mid-compile deletion poisons with ExternalScalarMetadataUnavailable.
    std::fs::remove_file(&local_file).unwrap();
    let mut layer = make_layer(admission.readset.clone());
    assert_eq!(layer.file_size(Path::new("fig.png")), None);
    assert_eq!(
        layer.edit_guard().unwrap().poisoned().unwrap().category,
        "ExternalScalarMetadataUnavailable"
    );

    owner.discard();
    cleanup(&root);
}

#[test]
fn microtype_font_cfg_late_receipt_revalidates_changes_replacements_and_rejects_blanket_cfg() {
    if format_path().is_none() {
        return;
    }

    // 1. Predicate boundary checks: only plain `mt-<family>.cfg` basenames.
    for ok in [
        b"mt-cmr.cfg".as_slice(),
        b"mt-msa.cfg",
        b"mt-msb.cfg",
        b"mt-LatinModernRoman.cfg",
        b"mt-TU-basic.cfg",
        b"mt-a_b+1.cfg",
    ] {
        assert!(
            super::edit::is_microtype_font_cfg(ok),
            "expected microtype font cfg {:?} to match",
            String::from_utf8_lossy(ok)
        );
    }
    for bad in [
        b"mt-.cfg".as_slice(),
        b".cfg",
        b"microtype.cfg",
        b"color.cfg",
        b"graphics.cfg",
        b"custom.cfg",
        b"dir/mt-cmr.cfg",
        b"../mt-cmr.cfg",
        b"/tmp/mt-cmr.cfg",
        b"mt-cmr.cfg.bak",
        b"mt-cmr.tex",
        b"mt-cmr cfg",
        b"mt-cmr\0.cfg",
    ] {
        assert!(
            !super::edit::is_microtype_font_cfg(bad),
            "expected non-microtype-font-cfg {:?} to fail closed",
            String::from_utf8_lossy(bad)
        );
    }

    let root = scratch("microtype-cfg-late-receipt");
    let template = prepare_plain(&root);
    let run = root.join("run");
    copy_tree_preserving(&template, &run);
    let ext_texmf = root.join("ext-texmf");
    std::fs::create_dir_all(&ext_texmf).unwrap();
    let ext_mt = ext_texmf.join("mt-custom.cfg");
    let ext_other_cfg = ext_texmf.join("other.cfg");
    std::fs::write(&ext_mt, b"% mt-custom v1\n").unwrap();
    std::fs::write(&ext_other_cfg, b"% other cfg\n").unwrap();

    // Build a Session whose TEXINPUTS searches cwd then ext_texmf (outside cwd).
    let mut profile = enabled_profile();
    profile.observation = ObservationPolicy::FieldSensitive;
    let overrides = vec![(
        "TEXINPUTS".to_string(),
        format!(".::{}//:", ext_texmf.display()),
    )];
    let session = Session::new_with_env_overrides(
        &PathBuf::from(format_path().unwrap()),
        &run,
        profile,
        overrides,
    )
    .expect("session with ext_texmf");
    let mut owner = start(&session, "main.tex", "main");
    match owner
        .try_run_until(SnapshotBoundary::AfterFirstShipout)
        .expect("pause")
    {
        RunUntil::Paused(_) => {}
        RunUntil::Finished(status) => panic!("unexpected finish: {status:?}"),
    }
    let snapshot = owner.snapshot().expect("snapshot");
    std::fs::write(run.join("main.tex"), plain_edit()).unwrap();
    let admission = snapshot
        .admit_main_suffix_edit(&session, EditedInput::Disk)
        .expect("admit suffix edit");

    let make_layer = || {
        let mut layer = FileLayer::with_policy(
            run.clone(),
            run.clone(),
            Arc::new(session.resolver().fresh_memo_view()),
            946_684_800,
            ObservationPolicy::FieldSensitive,
        );
        layer.install_edit_guard(EditGuard::new(
            admission.readset.clone(),
            admission.source.clone(),
            admission.edited_raw_sha256,
            admission.edited_raw.len() as u64,
        ));
        layer
    };

    // 2. Arbitrary external `.cfg` (`other.cfg`) MUST still poison with UnreceiptedExternalLookup.
    {
        let mut layer = make_layer();
        assert!(
            layer
                .find_file("other.cfg", pdflatex_rs_kpse::Format::Tex)
                .is_some()
        );
        assert_eq!(
            layer.edit_guard().unwrap().poisoned().unwrap().category,
            "UnreceiptedExternalLookup"
        );
    }

    // 3. Path-qualified `../ext-texmf/mt-custom.cfg` MUST still poison with UnreceiptedExternalLookup.
    {
        let mut layer = make_layer();
        assert!(
            layer
                .find_file("../ext-texmf/mt-custom.cfg", pdflatex_rs_kpse::Format::Tex)
                .is_some()
        );
        assert_eq!(
            layer.edit_guard().unwrap().poisoned().unwrap().category,
            "UnreceiptedExternalLookup"
        );
    }

    // 4. Plain `mt-custom.cfg` resolved outside cwd registers a bounded late receipt,
    //    revalidates when unchanged, and fails closed on edit / atomic replace / shadow / delete.
    let mut layer = make_layer();
    let (found, _) = layer
        .find_file("mt-custom.cfg", pdflatex_rs_kpse::Format::Tex)
        .expect("resolve mt-custom.cfg in ext_texmf");
    assert!(
        layer.edit_guard().unwrap().poisoned().is_none(),
        "plain external mt-custom.cfg must not poison lookup"
    );
    assert_eq!(layer.edit_guard().unwrap().late_resources.len(), 1);
    assert!(layer.read_file(&found, super::io::ReadMode::Whole).is_some());
    assert!(layer.edit_guard().unwrap().poisoned().is_none());

    let mut unchanged = layer.edit_guard().unwrap().clone();
    unchanged
        .revalidate(&layer)
        .expect("unchanged external mt-custom.cfg must revalidate");

    // 4a. In-place edit -> LateResourceChanged.
    let mut for_edit = layer.edit_guard().unwrap().clone();
    std::fs::write(&ext_mt, b"% mt-custom v2 edited\n").unwrap();
    assert_eq!(
        for_edit.revalidate(&layer).unwrap_err().category,
        "LateResourceChanged"
    );
    std::fs::write(&ext_mt, b"% mt-custom v1\n").unwrap();

    // 4b. Atomic rename replacement (new inode, identical bytes) -> TargetIdentityChanged.
    let mut for_replace = layer.edit_guard().unwrap().clone();
    let tmp_mt = ext_texmf.join(".mt-custom.tmp");
    std::fs::write(&tmp_mt, b"% mt-custom v1\n").unwrap();
    std::fs::rename(&tmp_mt, &ext_mt).unwrap();
    assert_eq!(
        for_replace.revalidate(&layer).unwrap_err().category,
        "TargetIdentityChanged"
    );

    // 4c. Shadowing by a newly created local `cwd/mt-custom.cfg` -> LookupPathChanged on revalidate,
    //     AND immediate LocalBaselineChanged if looked up on a fresh layer.
    let local_mt = run.join("mt-custom.cfg");
    std::fs::write(&local_mt, b"% local shadow\n").unwrap();
    let mut for_shadow = layer.edit_guard().unwrap().clone();
    assert_eq!(
        for_shadow.revalidate(&layer).unwrap_err().category,
        "LookupPathChanged"
    );
    {
        let mut mid_layer = make_layer();
        assert!(
            mid_layer
                .find_file("mt-custom.cfg", pdflatex_rs_kpse::Format::Tex)
                .is_some()
        );
        assert_eq!(
            mid_layer.edit_guard().unwrap().poisoned().unwrap().category,
            "LocalBaselineChanged"
        );
    }
    std::fs::remove_file(&local_mt).unwrap();

    // 4d. Deleting external `mt-custom.cfg` -> LookupBecameAbsent.
    std::fs::remove_file(&ext_mt).unwrap();
    let mut for_delete = layer.edit_guard().unwrap().clone();
    assert_eq!(
        for_delete.revalidate(&layer).unwrap_err().category,
        "LookupBecameAbsent"
    );

    owner.discard();
    cleanup(&root);
}

#[test]
fn edit_end_preamble_admits_first_body_line_after_begin_document() {
    if format_path().is_none() {
        return;
    }
    let root = scratch("edit-first-body-line");
    let template = prepare_plain(&root);
    let run_root = root.join("run");
    copy_tree_preserving(&template, &run_root);
    let (session, owner, snapshot) = paused_snapshot(&run_root, SnapshotBoundary::EndPreamble);

    let mut edited = plain_source();
    let marker = b"First page text";
    let offset = edited
        .windows(marker.len())
        .position(|window| window == marker)
        .expect("first body marker");
    edited.splice(
        offset..offset + marker.len(),
        b"Edited first body line".iter().copied(),
    );
    std::fs::write(run_root.join("main.tex"), &edited).expect("write edited first body");

    let admission = snapshot
        .admit_main_suffix_edit(&session, EditedInput::Disk)
        .expect("first line after \\begin{document} must be unread at EndPreamble");
    let mut derived = snapshot
        .instantiate_edited(admission)
        .expect("instantiate edited");
    let status = derived.try_continue().expect("continue edited");
    assert!(!status.exit_failure);
    let derived_artifacts = artifacts(&mut derived);
    let derived_term = terminal(&derived);
    owner.discard();

    let clean_root = root.join("clean");
    copy_tree_preserving(&template, &clean_root);
    std::fs::write(clean_root.join("main.tex"), &edited).expect("write clean edited");
    let clean_session = open_enabled(&clean_root);
    let mut clean = start(&clean_session, "main.tex", "main");
    assert!(!clean.try_run().expect("clean run").exit_failure);
    assert_same_artifacts(
        &artifacts(&mut clean),
        &derived_artifacts,
        "first body line",
    );
    assert_eq!(terminal(&clean), derived_term, "first body line terminal");
    cleanup(&root);
}

#[test]
fn edit_end_preamble_hooks_and_inline_begin_document_semantics() {
    if format_path().is_none() {
        return;
    }
    let root = scratch("edit-end-preamble-hooks");
    // 1. \AtBeginDocument{\ignorespaces ...} and \g@addto@macro\document{...}
    //    must NOT pause prematurely before those hooks finish.
    let hook_src = b"\\documentclass{article}\n\
\\makeatletter\n\
\\AtBeginDocument{\\ignorespaces\\def\\hookflag{HOOK-OK}}\n\
\\g@addto@macro\\document{\\def\\afterdocflag{AFTERDOC-OK}}\n\
\\makeatother\n\
\\begin{document}\n\
\\title{Initial Title}\\author{Author}\\maketitle\n\
Flags: \\hookflag{} and \\afterdocflag.\n\
\\end{document}\n";
    let hook_base = root.join("hook-base");
    std::fs::create_dir_all(&hook_base).unwrap();
    std::fs::write(hook_base.join("main.tex"), hook_src).unwrap();
    let pass1_session = open_enabled(&hook_base);
    let mut pass1 = start(&pass1_session, "main.tex", "main");
    assert!(!pass1.try_run().unwrap().exit_failure);
    pass1.commit().unwrap();

    let hook_run = root.join("hook-run");
    copy_tree_preserving(&hook_base, &hook_run);
    let (session, owner, snapshot) = paused_snapshot(&hook_run, SnapshotBoundary::EndPreamble);
    let mut resumed = snapshot.instantiate(&session).expect("instantiate hook");
    assert!(!resumed.try_continue().unwrap().exit_failure);
    let resumed_artifacts = artifacts(&mut resumed);
    let resumed_term = terminal(&resumed);
    owner.discard();

    let hook_clean = root.join("hook-clean");
    copy_tree_preserving(&hook_base, &hook_clean);
    let clean_session = open_enabled(&hook_clean);
    let mut clean = start(&clean_session, "main.tex", "main");
    assert!(!clean.try_run().unwrap().exit_failure);
    assert_same_artifacts(&artifacts(&mut clean), &resumed_artifacts, "hook resume");
    assert_eq!(terminal(&clean), resumed_term, "hook resume terminal");

    // 2. Standard \AtBeginDocument{\ignorespaces ...}: must pause ONLY at the
    //    final \ignorespaces AFTER \hookflag is defined, keeping \title/\maketitle
    //    unread and editable with byte-exact parity.
    let std_hook_src = b"\\documentclass{article}\n\
\\AtBeginDocument{\\ignorespaces\\def\\hookflag{HOOK-OK}}\n\
\\begin{document}\n\
\\title{Initial Title}\\author{Author}\\maketitle\n\
Flag: \\hookflag.\n\
\\end{document}\n";
    let std_base = root.join("std-hook-base");
    std::fs::create_dir_all(&std_base).unwrap();
    std::fs::write(std_base.join("main.tex"), std_hook_src).unwrap();
    let s1 = open_enabled(&std_base);
    let mut p1 = start(&s1, "main.tex", "main");
    assert!(!p1.try_run().unwrap().exit_failure);
    p1.commit().unwrap();

    let std_run = root.join("std-hook-run");
    copy_tree_preserving(&std_base, &std_run);
    let (std_session, std_owner, std_snap) =
        paused_snapshot(&std_run, SnapshotBoundary::EndPreamble);
    let std_edited = String::from_utf8(std_hook_src.to_vec())
        .unwrap()
        .replace("Initial Title", "Updated Title")
        .into_bytes();
    std::fs::write(std_run.join("main.tex"), &std_edited).unwrap();
    let admission = std_snap
        .admit_main_suffix_edit(&std_session, EditedInput::Disk)
        .expect(
            "\\title line after \\begin{document} must be unread after \\AtBeginDocument{\\ignorespaces}",
        );
    let mut derived = std_snap
        .instantiate_edited(admission)
        .expect("instantiate std hook edit");
    assert!(!derived.try_continue().unwrap().exit_failure);
    let derived_artifacts = artifacts(&mut derived);
    let derived_term = terminal(&derived);
    std_owner.discard();

    let std_clean = root.join("std-hook-clean");
    copy_tree_preserving(&std_base, &std_clean);
    std::fs::write(std_clean.join("main.tex"), &std_edited).unwrap();
    let sc = open_enabled(&std_clean);
    let mut c = start(&sc, "main.tex", "main");
    assert!(!c.try_run().unwrap().exit_failure);
    assert_same_artifacts(
        &artifacts(&mut c),
        &derived_artifacts,
        "std hook title edit",
    );
    assert_eq!(terminal(&c), derived_term, "std hook title edit terminal");

    // 3. Inline text on the same line as \begin{document}: editing that line
    //    must still be rejected as PrefixOrBufferedLineChanged, while editing
    //    the following line must succeed with exact parity.
    let inline_src = b"\\documentclass{article}\n\
\\begin{document} Inline lead.\n\
Second body line.\n\
\\end{document}\n";
    let inl_base = root.join("inline-base");
    std::fs::create_dir_all(&inl_base).unwrap();
    std::fs::write(inl_base.join("main.tex"), inline_src).unwrap();
    let is1 = open_enabled(&inl_base);
    let mut ip1 = start(&is1, "main.tex", "main");
    assert!(!ip1.try_run().unwrap().exit_failure);
    ip1.commit().unwrap();

    let inl_run = root.join("inline-run");
    copy_tree_preserving(&inl_base, &inl_run);
    let (inl_session, inl_owner, inl_snap) =
        paused_snapshot(&inl_run, SnapshotBoundary::EndPreamble);
    let bad_inline = String::from_utf8(inline_src.to_vec())
        .unwrap()
        .replace("Inline lead.", "Changed lead.")
        .into_bytes();
    std::fs::write(inl_run.join("main.tex"), &bad_inline).unwrap();
    let err = admission_err(inl_snap.admit_main_suffix_edit(&inl_session, EditedInput::Disk));
    assert!(
        matches!(err, EditAdmissionError::PrefixOrBufferedLineChanged),
        "editing same line as \\begin{{document}} must reject: {err:?}"
    );
    let good_next = String::from_utf8(inline_src.to_vec())
        .unwrap()
        .replace("Second body line.", "Edited second body line.")
        .into_bytes();
    std::fs::write(inl_run.join("main.tex"), &good_next).unwrap();
    let admission = inl_snap
        .admit_main_suffix_edit(&inl_session, EditedInput::Disk)
        .expect("line after inline \\begin{document} must be unread");
    let mut derived = inl_snap
        .instantiate_edited(admission)
        .expect("instantiate inline next edit");
    assert!(!derived.try_continue().unwrap().exit_failure);
    let derived_artifacts = artifacts(&mut derived);
    let derived_term = terminal(&derived);
    inl_owner.discard();

    let inl_clean = root.join("inline-clean");
    copy_tree_preserving(&inl_base, &inl_clean);
    std::fs::write(inl_clean.join("main.tex"), &good_next).unwrap();
    let ic = open_enabled(&inl_clean);
    let mut c = start(&ic, "main.tex", "main");
    assert!(!c.try_run().unwrap().exit_failure);
    assert_same_artifacts(&artifacts(&mut c), &derived_artifacts, "inline next line");
    assert_eq!(terminal(&c), derived_term, "inline next line terminal");

    cleanup(&root);
}

#[test]
fn edit_child_input_exact_bytes_and_negative_guards() {
    use std::os::unix::fs::symlink;

    if format_path().is_none() {
        return;
    }
    let root = scratch("edit-child-exact-and-neg");
    let base = root.join("base");
    std::fs::create_dir_all(&base).unwrap();
    let main_src = b"\\documentclass{article}\n\
\\begin{document}\n\
Body: \\input{child1} and \\input{child2}.\n\
\\end{document}\n";
    std::fs::write(base.join("main.tex"), main_src).unwrap();
    std::fs::write(base.join("child1.tex"), b"Child one initial.\n").unwrap();
    std::fs::write(base.join("child2.tex"), b"Child two initial.\n").unwrap();
    let s1 = open_enabled(&base);
    let mut p1 = start(&s1, "main.tex", "main");
    assert!(!p1.try_run().unwrap().exit_failure);
    p1.commit().unwrap();

    // 1. Positive: strict `admit_main_suffix_edit` stays main-suffix-only (rejects
    //    child-only edit with NoUnreadSuffix), while watch-scoped
    //    `admit_main_suffix_or_unobserved_child_edit` admits it and matches clean
    //    compile byte-for-byte (PDF, log, aux, and terminal output).
    let run1 = root.join("run1");
    copy_tree_preserving(&base, &run1);
    let (sess1, owner1, snap1) = paused_snapshot(&run1, SnapshotBoundary::EndPreamble);
    std::fs::write(run1.join("child1.tex"), b"Child one EXACT PARITY.\n").unwrap();
    assert!(
        matches!(
            admission_err(snap1.admit_main_suffix_edit(&sess1, EditedInput::Disk)),
            EditAdmissionError::NoUnreadSuffix
        ),
        "strict admit_main_suffix_edit must stay main-suffix-only"
    );
    let adm1 = snap1
        .admit_main_suffix_or_unobserved_child_edit(&sess1, EditedInput::Disk)
        .expect("unobserved child1 edit must admit on watch-scoped path");
    assert!(adm1.admitted_child.is_some());
    let mut der1 = snap1.instantiate_edited(adm1).expect("instantiate child1");
    assert!(!der1.try_continue().unwrap().exit_failure);
    let der1_art = artifacts(&mut der1);
    let der1_term = terminal(&der1);
    owner1.discard();

    let clean1 = root.join("clean1");
    copy_tree_preserving(&base, &clean1);
    std::fs::write(clean1.join("child1.tex"), b"Child one EXACT PARITY.\n").unwrap();
    let cs1 = open_enabled(&clean1);
    let mut c1 = start(&cs1, "main.tex", "main");
    assert!(!c1.try_run().unwrap().exit_failure);
    assert_same_artifacts(&artifacts(&mut c1), &der1_art, "child1 exact parity");
    assert_eq!(terminal(&c1), der1_term, "child1 terminal exact parity");

    // 2. Negative: 2 children edited simultaneously -> refused.
    let run2 = root.join("run2");
    copy_tree_preserving(&base, &run2);
    let (sess2, owner2, snap2) = paused_snapshot(&run2, SnapshotBoundary::EndPreamble);
    std::fs::write(run2.join("child1.tex"), b"Child one mod.\n").unwrap();
    std::fs::write(run2.join("child2.tex"), b"Child two mod.\n").unwrap();
    assert!(matches!(
        admission_err(snap2.admit_main_suffix_or_unobserved_child_edit(&sess2, EditedInput::Disk)),
        EditAdmissionError::ReadsetChanged(ref m) if m.category == "LocalBaselineChanged"
    ));

    // 3. Negative: new file created alongside child1 edit -> refused.
    std::fs::write(run2.join("child2.tex"), b"Child two initial.\n").unwrap();
    std::fs::write(run2.join("extra.tex"), b"Brand new.\n").unwrap();
    assert!(matches!(
        admission_err(snap2.admit_main_suffix_or_unobserved_child_edit(&sess2, EditedInput::Disk)),
        EditAdmissionError::ReadsetChanged(ref m) if m.category == "LocalBaselineChanged"
    ));
    std::fs::remove_file(run2.join("extra.tex")).unwrap();

    // 4. Negative: child1 deleted -> refused.
    std::fs::remove_file(run2.join("child1.tex")).unwrap();
    assert!(matches!(
        admission_err(snap2.admit_main_suffix_or_unobserved_child_edit(&sess2, EditedInput::Disk)),
        EditAdmissionError::ReadsetChanged(ref m) if m.category == "LocalBaselineChanged"
    ));
    owner2.discard();

    // 5. Negative: \IfFileExists{child1.tex} or \pdffilemoddate{child1.tex} in preamble ->
    //    child1 was observed before EndPreamble, so editing child1 MUST be refused.
    for (tag, pre_probe) in [
        ("iffileexists", "\\IfFileExists{child1.tex}{}{}"),
        ("moddate", "\\edef\\cdate{\\pdffilemoddate{child1.tex}}"),
    ] {
        let pbase = root.join(format!("probe-{tag}-base"));
        std::fs::create_dir_all(&pbase).unwrap();
        let src = format!(
            "\\documentclass{{article}}\n{pre_probe}\n\\begin{{document}}\n\\input{{child1}}\n\\end{{document}}\n"
        );
        std::fs::write(pbase.join("main.tex"), src.as_bytes()).unwrap();
        std::fs::write(pbase.join("child1.tex"), b"Probed v0.\n").unwrap();
        let ps = open_enabled(&pbase);
        let mut pa = start(&ps, "main.tex", "main");
        assert!(!pa.try_run().unwrap().exit_failure);
        pa.commit().unwrap();

        let prun = root.join(format!("probe-{tag}-run"));
        copy_tree_preserving(&pbase, &prun);
        let (sess_p, owner_p, snap_p) = paused_snapshot(&prun, SnapshotBoundary::EndPreamble);
        std::fs::write(prun.join("child1.tex"), b"Probed v1 changed.\n").unwrap();
        assert!(
            matches!(
                admission_err(
                    snap_p.admit_main_suffix_or_unobserved_child_edit(&sess_p, EditedInput::Disk)
                ),
                EditAdmissionError::ReadsetChanged(_)
            ),
            "{tag}: child observed before EndPreamble must be refused"
        );
        owner_p.discard();
    }

    // 6. Negative: accessing edited child through a symlink alias -> poisons EditGuard.
    let sbase = root.join("sym-alias-base");
    std::fs::create_dir_all(&sbase).unwrap();
    std::fs::write(sbase.join("child1.tex"), b"Real child v0.\n").unwrap();
    symlink("child1.tex", sbase.join("alias.tex")).unwrap();
    std::fs::write(
        sbase.join("main.tex"),
        b"\\documentclass{article}\n\\begin{document}\n\\input{alias}\n\\end{document}\n",
    )
    .unwrap();
    let ss = open_enabled(&sbase);
    let mut sa = start(&ss, "main.tex", "main");
    assert!(!sa.try_run().unwrap().exit_failure);
    sa.commit().unwrap();

    let srun = root.join("sym-alias-run");
    copy_tree_preserving(&sbase, &srun);
    if !srun.join("alias.tex").exists() {
        symlink("child1.tex", srun.join("alias.tex")).unwrap();
    }
    let (sess_s, owner_s, snap_s) = paused_snapshot(&srun, SnapshotBoundary::EndPreamble);
    std::fs::write(srun.join("child1.tex"), b"Real child v1.\n").unwrap();
    let adm_s = snap_s
        .admit_main_suffix_or_unobserved_child_edit(&sess_s, EditedInput::Disk)
        .expect("admit child1 before alias lookup");
    let mut der_s = snap_s.instantiate_edited(adm_s).expect("instantiate alias");
    assert!(!der_s.try_continue().unwrap().exit_failure);
    assert!(
        matches!(der_s.commit(), Err(CommitError::EditEpochChanged { .. })),
        "accessing admitted child through symlink alias must poison commit"
    );
    owner_s.discard();

    cleanup(&root);
}

#[test]
fn edit_child_output_collision_refused_before_writes_with_and_without_continuity_and_aliases() {
    use std::os::unix::fs::symlink;

    if format_path().is_none() {
        return;
    }
    let root = scratch("edit-child-output-collision");
    let cases = [
        ("direct", "side.dat", false),
        ("dot-slash", "./side.dat", false),
        ("dot-dot", "sub/../side.dat", false),
        ("symlink", "outlink.dat", true),
    ];
    for continuity in [ContinuityPolicy::Disabled, ContinuityPolicy::Enabled] {
        for (tag, openout_target, make_symlink) in cases {
            let dir = root.join(format!("{continuity:?}-{tag}"));
            std::fs::create_dir_all(dir.join("sub")).unwrap();
            let main_src = format!(
                "\\documentclass{{article}}\n\
\\newwrite\\lateoutput\n\
\\begin{{document}}\n\
Read: \\input{{side.dat}}\n\
\\immediate\\openout\\lateoutput={openout_target}\n\
\\immediate\\write\\lateoutput{{TeX output}}\n\
\\immediate\\closeout\\lateoutput\n\
\\end{{document}}\n"
            );
            std::fs::write(dir.join("main.tex"), main_src.as_bytes()).unwrap();
            std::fs::write(dir.join("side.dat"), b"initial side\n").unwrap();
            if make_symlink {
                symlink("side.dat", dir.join("outlink.dat")).unwrap();
            }

            // Prime main.aux once using a plain continuity-disabled session so
            // EndPreamble pauses cleanly (matching real multi-pass TeX).
            {
                let prime = open_enabled(&dir);
                let mut base = start(&prime, "main.tex", "main");
                assert!(!base.try_run().unwrap().exit_failure);
                base.commit().unwrap();
            }
            // Continuity publication itself refuses symlink/dotdot outputs during
            // baseline commit; test all 4 aliases under continuity-disabled and
            // direct/dot-slash under continuity-enabled as well.
            if continuity == ContinuityPolicy::Enabled && matches!(tag, "dot-dot" | "symlink") {
                continue;
            }

            let mut profile = enabled_profile();
            profile.continuity = continuity;
            if continuity == ContinuityPolicy::Enabled {
                profile.observation = ObservationPolicy::FieldSensitive;
            }
            let session = Session::new(
                &PathBuf::from(format_path().expect("format")),
                &dir,
                profile,
            )
            .expect("session");
            let mut owner = start(&session, "main.tex", "main");
            match owner
                .try_run_until(SnapshotBoundary::EndPreamble)
                .expect("pause")
            {
                RunUntil::Paused(_) => {}
                RunUntil::Finished(status) => panic!("finished early: {status:?}"),
            }
            let snap = owner.snapshot().expect("snapshot");
            if continuity == ContinuityPolicy::Enabled {
                assert!(!owner.try_continue().unwrap().exit_failure);
                owner.commit().unwrap();
            } else {
                assert!(session.continuity_owner().is_none());
                owner.discard();
            }
            let pdf_before = std::fs::read(dir.join("main.pdf")).ok();
            let log_before = std::fs::read(dir.join("main.log")).ok();

            let edited_side = b"external edit MUST NOT be clobbered\n";
            std::fs::write(dir.join("side.dat"), edited_side).unwrap();
            if continuity == ContinuityPolicy::Enabled {
                session
                    .request_source_revision(&CompileRequest {
                        source: SourceInput::Disk {
                            path: "main.tex".into(),
                        },
                        job_name: Some("main".into()),
                    })
                    .expect("request revision");
            }
            let adm = snap
                .admit_main_suffix_or_unobserved_child_edit(&session, EditedInput::Disk)
                .unwrap_or_else(|err| panic!("{continuity:?}/{tag}: admit failed: {err:?}"));
            assert!(adm.admitted_child.is_some());
            let mut branch = snap.instantiate_edited(adm).expect("instantiate");
            assert!(!branch.try_continue().unwrap().exit_failure);
            match branch.commit() {
                Err(CommitError::EditEpochChanged { first }) => {
                    assert!(
                        first.starts_with("AdmittedChildAliasedByOutput:"),
                        "{continuity:?}/{tag}: expected AdmittedChildAliasedByOutput, got {first}"
                    );
                }
                other => panic!(
                    "{continuity:?}/{tag}: expected AdmittedChildAliasedByOutput refusal, got {other:?}"
                ),
            }
            assert_eq!(
                std::fs::read(dir.join("side.dat")).unwrap(),
                edited_side,
                "{continuity:?}/{tag}: side.dat was clobbered on refused commit!"
            );
            assert_eq!(
                std::fs::read(dir.join("main.pdf")).ok(),
                pdf_before,
                "{continuity:?}/{tag}: main.pdf was modified on refused commit!"
            );
            assert_eq!(
                std::fs::read(dir.join("main.log")).ok(),
                log_before,
                "{continuity:?}/{tag}: main.log was modified on refused commit!"
            );
        }
    }
    cleanup(&root);
}

fn set_dir_mtime_past(dir: &Path, secs_ago: u64) {
    use std::time::{Duration, SystemTime};
    let past = SystemTime::now() - Duration::from_secs(secs_ago);
    let f = std::fs::File::open(dir).unwrap();
    f.set_times(std::fs::FileTimes::new().set_modified(past))
        .unwrap();
}

fn atomic_replace_bytes(path: &Path, bytes: &[u8]) {
    let tmp = path.parent().unwrap().join(format!(
        ".{}.atomic.tmp",
        path.file_name().unwrap().to_string_lossy()
    ));
    std::fs::write(&tmp, bytes).unwrap();
    std::fs::rename(&tmp, path).unwrap();
}

#[test]
fn edit_subdir_atomic_child_replace_positive_and_continuity() {
    if format_path().is_none() {
        return;
    }
    let root = scratch("edit-subdir-atomic-pos");

    // Positive (both continuity-disabled and continuity-enabled):
    // atomic replace of sub/child.tex updates sub/ mtime; strict
    // admit_main_suffix_edit stays NoUnreadSuffix, while watch-scoped
    // admit_main_suffix_or_unobserved_child_edit pins exact parent_dir
    // before/after, matches clean compile byte-for-byte, commits cleanly,
    // and allows a second consecutive atomic replace + follow-up main edit.
    for continuity in [ContinuityPolicy::Disabled, ContinuityPolicy::Enabled] {
        let dir = root.join(format!("pos-{continuity:?}"));
        std::fs::create_dir_all(dir.join("sub")).unwrap();
        std::fs::create_dir_all(dir.join("other")).unwrap();
        let main_src = b"\\documentclass{article}\n\
\\begin{document}\n\
Body: \\input{sub/child} end.\n\
\\end{document}\n";
        std::fs::write(dir.join("main.tex"), main_src).unwrap();
        std::fs::write(dir.join("sub/child.tex"), b"Sub child v0.\n").unwrap();
        std::fs::write(dir.join("other/keep.tex"), b"Unrelated.\n").unwrap();

        {
            let prime = open_enabled(&dir);
            let mut base = start(&prime, "main.tex", "main");
            assert!(!base.try_run().unwrap().exit_failure);
            base.commit().unwrap();
        }
        set_dir_mtime_past(&dir.join("sub"), 20);

        let mut profile = enabled_profile();
        profile.continuity = continuity;
        if continuity == ContinuityPolicy::Enabled {
            profile.observation = ObservationPolicy::FieldSensitive;
        }
        let session = Session::new(
            &PathBuf::from(format_path().expect("format")),
            &dir,
            profile,
        )
        .expect("session");
        let mut owner = start(&session, "main.tex", "main");
        match owner
            .try_run_until(SnapshotBoundary::EndPreamble)
            .expect("pause")
        {
            RunUntil::Paused(_) => {}
            RunUntil::Finished(status) => panic!("finished early: {status:?}"),
        }
        let snap = owner.snapshot().expect("snapshot");
        if continuity == ContinuityPolicy::Enabled {
            assert!(!owner.try_continue().unwrap().exit_failure);
            owner.commit().unwrap();
        } else {
            owner.discard();
        }

        atomic_replace_bytes(&dir.join("sub/child.tex"), b"Sub child ATOMIC V1.\n");
        if continuity == ContinuityPolicy::Enabled {
            session
                .request_source_revision(&CompileRequest {
                    source: SourceInput::Disk {
                        path: "main.tex".into(),
                    },
                    job_name: Some("main".into()),
                })
                .expect("request rev 1");
        }
        assert!(matches!(
            admission_err(snap.admit_main_suffix_edit(&session, EditedInput::Disk)),
            EditAdmissionError::NoUnreadSuffix
        ));
        let adm1 = snap
            .admit_main_suffix_or_unobserved_child_edit(&session, EditedInput::Disk)
            .expect("admit subdir atomic v1");
        assert!(
            adm1.admitted_child
                .as_ref()
                .and_then(|c| c.parent_dir.as_ref())
                .is_some(),
            "{continuity:?}: parent_dir must be explicitly pinned"
        );
        let mut der1 = snap.instantiate_edited(adm1).expect("instantiate v1");
        assert!(!der1.try_continue().unwrap().exit_failure);
        let der1_art = artifacts(&mut der1);
        let der1_term = terminal(&der1);
        der1.commit().expect("commit subdir atomic v1");

        let clean1 = root.join(format!("clean1-{continuity:?}"));
        copy_tree_preserving(&dir, &clean1);
        let cs1 = open_enabled(&clean1);
        let mut c1 = start(&cs1, "main.tex", "main");
        assert!(!c1.try_run().unwrap().exit_failure);
        assert_same_artifacts(&artifacts(&mut c1), &der1_art, "subdir atomic v1");
        assert_eq!(terminal(&c1), der1_term, "subdir atomic v1 terminal");

        if continuity == ContinuityPolicy::Enabled {
            // Second consecutive atomic replace in sub/ (advancing mtime again)
            // plus follow-up main.tex edit must both succeed cleanly!
            atomic_replace_bytes(&dir.join("sub/child.tex"), b"Sub child ATOMIC V2.\n");
            session
                .request_source_revision(&CompileRequest {
                    source: SourceInput::Disk {
                        path: "main.tex".into(),
                    },
                    job_name: Some("main".into()),
                })
                .expect("request rev 2");
            let adm2 = snap
                .admit_main_suffix_or_unobserved_child_edit(&session, EditedInput::Disk)
                .expect("admit subdir atomic v2");
            let mut der2 = snap.instantiate_edited(adm2).expect("instantiate v2");
            assert!(!der2.try_continue().unwrap().exit_failure);
            der2.commit().expect("commit subdir atomic v2");

            std::fs::write(
                dir.join("main.tex"),
                b"\\documentclass{article}\n\\begin{document}\nBody MAIN V3: \\input{sub/child} end.\n\\end{document}\n",
            )
            .unwrap();
            session
                .request_source_revision(&CompileRequest {
                    source: SourceInput::Disk {
                        path: "main.tex".into(),
                    },
                    job_name: Some("main".into()),
                })
                .expect("request rev 3");
            let adm3 = snap
                .admit_main_suffix_edit(&session, EditedInput::Disk)
                .expect("follow-up main edit after subdir atomic commits");
            assert!(adm3.admitted_child.is_none());
            let mut der3 = snap.instantiate_edited(adm3).expect("instantiate v3");
            assert!(!der3.try_continue().unwrap().exit_failure);
            der3.commit().expect("commit main v3");
        }
    }
    cleanup(&root);
}

#[test]
fn edit_subdir_atomic_child_replace_earlier_observation_and_structural_guards() {
    use std::os::unix::fs::symlink;

    if format_path().is_none() {
        return;
    }
    let root = scratch("edit-subdir-atomic-neg-obs");

    // Earlier directory observations (scalar moddate/size on sub, ./sub,
    // symlink alias symdir -> sub, negative lookup in sub/, or casefold lookup
    // in sub/) MUST refuse!
    for (tag, pre_probe, make_sym) in [
        ("moddate-sub", "\\edef\\d{\\pdffilemoddate{sub}}", false),
        ("size-sub", "\\edef\\s{\\pdffilesize{sub}}", false),
        (
            "moddate-dot-sub",
            "\\edef\\d{\\pdffilemoddate{./sub}}",
            false,
        ),
        (
            "moddate-symdir",
            "\\edef\\d{\\pdffilemoddate{symdir}}",
            true,
        ),
        (
            "neg-lookup-sub",
            "\\IfFileExists{sub/missing.tex}{}{}",
            false,
        ),
        ("casefold-sub", "\\input{sub/CASEPRE}", false),
    ] {
        let dir = root.join(format!("neg-obs-{tag}"));
        std::fs::create_dir_all(dir.join("sub")).unwrap();
        let src = format!(
            "\\documentclass{{article}}\n{pre_probe}\n\\begin{{document}}\n\\input{{sub/child}}\n\\end{{document}}\n"
        );
        std::fs::write(dir.join("main.tex"), src.as_bytes()).unwrap();
        std::fs::write(dir.join("sub/child.tex"), b"v0.\n").unwrap();
        std::fs::write(dir.join("sub/casepre.tex"), b"\\def\\cpre{1}\n").unwrap();
        if make_sym {
            symlink("sub", dir.join("symdir")).unwrap();
        }
        {
            let prime = open_enabled(&dir);
            let mut base = start(&prime, "main.tex", "main");
            assert!(!base.try_run().unwrap().exit_failure);
            base.commit().unwrap();
        }
        set_dir_mtime_past(&dir.join("sub"), 20);
        let (sess, owner, snap) = paused_snapshot(&dir, SnapshotBoundary::EndPreamble);
        atomic_replace_bytes(&dir.join("sub/child.tex"), b"v1 replaced.\n");
        let err = match snap.admit_main_suffix_or_unobserved_child_edit(&sess, EditedInput::Disk) {
            Ok(_) => {
                panic!("{tag}: earlier observation of sub/ must refuse subdir atomic admission")
            }
            Err(err) => err,
        };
        assert!(
            matches!(err, EditAdmissionError::ReadsetChanged(_)),
            "{tag}: expected ReadsetChanged, got {err:?}"
        );
        owner.discard();
    }

    // Structural guards: directory-only touch, unrelated directory change,
    // directory identity replaced (new inode), leftover temp file, and
    // hardlinked child inside subdir MUST all refuse!
    let base = root.join("neg-struct-base");
    std::fs::create_dir_all(base.join("sub")).unwrap();
    std::fs::create_dir_all(base.join("other")).unwrap();
    std::fs::write(
        base.join("main.tex"),
        b"\\documentclass{article}\n\\begin{document}\n\\input{sub/child}\n\\end{document}\n",
    )
    .unwrap();
    std::fs::write(base.join("sub/child.tex"), b"v0.\n").unwrap();
    std::fs::write(base.join("other/keep.tex"), b"keep.\n").unwrap();
    {
        let prime = open_enabled(&base);
        let mut p = start(&prime, "main.tex", "main");
        assert!(!p.try_run().unwrap().exit_failure);
        p.commit().unwrap();
    }

    for kind in [
        "dir-only",
        "in-place-and-touch",
        "unrel-dir",
        "dir-inode",
        "extra-file",
        "hardlink",
    ] {
        let dir = root.join(format!("neg-{kind}"));
        copy_tree_preserving(&base, &dir);
        if kind == "hardlink" {
            std::fs::hard_link(dir.join("sub/child.tex"), dir.join("sub/child_hl.tex")).unwrap();
        }
        set_dir_mtime_past(&dir.join("sub"), 20);
        set_dir_mtime_past(&dir.join("other"), 20);
        let (s, o, snap) = paused_snapshot(&dir, SnapshotBoundary::EndPreamble);
        match kind {
            "in-place-and-touch" => {
                std::fs::write(dir.join("sub/child.tex"), b"v1.\n").unwrap();
                set_dir_mtime_past(&dir.join("sub"), 5);
            }
            "dir-only" => set_dir_mtime_past(&dir.join("sub"), 5),
            "unrel-dir" => {
                atomic_replace_bytes(&dir.join("sub/child.tex"), b"v1.\n");
                set_dir_mtime_past(&dir.join("other"), 5);
            }
            "dir-inode" => {
                // Create replacement directory BEFORE removing `sub` so ext4
                // cannot immediately recycle the freed inode number.
                let sub_new = dir.join("sub_new");
                std::fs::create_dir(&sub_new).unwrap();
                std::fs::write(sub_new.join("child.tex"), b"v1 new dir inode.\n").unwrap();
                std::fs::remove_dir_all(dir.join("sub")).unwrap();
                std::fs::rename(&sub_new, dir.join("sub")).unwrap();
            }
            "extra-file" => {
                atomic_replace_bytes(&dir.join("sub/child.tex"), b"v1.\n");
                std::fs::write(dir.join("sub/child.tex~"), b"backup").unwrap();
            }
            "hardlink" => {
                atomic_replace_bytes(&dir.join("sub/child.tex"), b"v1.\n");
            }
            _ => unreachable!(),
        }
        let err = match snap.admit_main_suffix_or_unobserved_child_edit(&s, EditedInput::Disk) {
            Ok(_) => panic!("{kind}: structural guard must refuse"),
            Err(err) => err,
        };
        assert!(
            matches!(err, EditAdmissionError::ReadsetChanged(_)),
            "{kind}: expected ReadsetChanged, got {err:?}"
        );
        o.discard();
    }
    cleanup(&root);
}

#[test]
fn edit_subdir_atomic_child_replace_race_late_probe_and_output_collision() {
    if format_path().is_none() {
        return;
    }
    let root = scratch("edit-subdir-atomic-late");

    // 1. Concurrent parent-dir mutation after admission before commit -> refused before writes.
    {
        let dir = root.join("dir-race");
        std::fs::create_dir_all(dir.join("sub")).unwrap();
        std::fs::write(
            dir.join("main.tex"),
            b"\\documentclass{article}\n\\begin{document}\n\\input{sub/child}\n\\end{document}\n",
        )
        .unwrap();
        std::fs::write(dir.join("sub/child.tex"), b"v0.\n").unwrap();
        {
            let prime = open_enabled(&dir);
            let mut p = start(&prime, "main.tex", "main");
            assert!(!p.try_run().unwrap().exit_failure);
            p.commit().unwrap();
        }
        set_dir_mtime_past(&dir.join("sub"), 20);
        let (s, o, snap) = paused_snapshot(&dir, SnapshotBoundary::EndPreamble);
        atomic_replace_bytes(&dir.join("sub/child.tex"), b"v1 before race.\n");
        let adm = snap
            .admit_main_suffix_or_unobserved_child_edit(&s, EditedInput::Disk)
            .expect("admit before dir race");
        let mut br = snap.instantiate_edited(adm).expect("instantiate");
        assert!(!br.try_continue().unwrap().exit_failure);
        let tmp_race = dir.join("sub/.concurrent.tmp");
        std::fs::write(&tmp_race, b"x").unwrap();
        std::fs::remove_file(&tmp_race).unwrap();
        let pdf_before = std::fs::read(dir.join("main.pdf")).unwrap();
        assert!(
            matches!(br.commit(), Err(CommitError::EditEpochChanged { .. })),
            "concurrent parent-dir mutation must poison commit before durable writes"
        );
        assert_eq!(std::fs::read(dir.join("main.pdf")).unwrap(), pdf_before);
        o.discard();
    }

    // 2. Late directory probe (\pdffilemoddate{sub}) after checkpoint -> AdmittedParentDirObservedLate.
    {
        let dir = root.join("late-dir-probe");
        std::fs::create_dir_all(dir.join("sub")).unwrap();
        std::fs::write(
            dir.join("main.tex"),
            b"\\documentclass{article}\n\\begin{document}\nDir=\\pdffilemoddate{sub} \\input{sub/child}\n\\end{document}\n",
        )
        .unwrap();
        std::fs::write(dir.join("sub/child.tex"), b"v0.\n").unwrap();
        {
            let prime = open_enabled(&dir);
            let mut p = start(&prime, "main.tex", "main");
            assert!(!p.try_run().unwrap().exit_failure);
            p.commit().unwrap();
        }
        set_dir_mtime_past(&dir.join("sub"), 20);
        let (s, o, snap) = paused_snapshot(&dir, SnapshotBoundary::EndPreamble);
        atomic_replace_bytes(&dir.join("sub/child.tex"), b"v1.\n");
        let adm = snap
            .admit_main_suffix_or_unobserved_child_edit(&s, EditedInput::Disk)
            .expect("admit before late dir probe");
        let mut br = snap.instantiate_edited(adm).expect("instantiate");
        assert!(!br.try_continue().unwrap().exit_failure);
        let pdf_before = std::fs::read(dir.join("main.pdf")).unwrap();
        match br.commit() {
            Err(CommitError::EditEpochChanged { first }) => {
                assert!(
                    first.starts_with("AdmittedParentDirObservedLate:"),
                    "expected AdmittedParentDirObservedLate, got {first}"
                );
            }
            other => panic!("expected AdmittedParentDirObservedLate, got {other:?}"),
        }
        assert_eq!(std::fs::read(dir.join("main.pdf")).unwrap(), pdf_before);
        o.discard();
    }

    // 3. Output collision (\openout=sub/side.dat) -> AdmittedChildAliasedByOutput before writes.
    for sibling in [false, true] {
        let dir = root.join(if sibling {
            "late-sibling"
        } else {
            "subdir-output-collision"
        });
        std::fs::create_dir_all(dir.join("sub")).unwrap();
        std::fs::write(
            dir.join("main.tex"),
            if sibling {
                &b"\\documentclass{article}\n\\newwrite\\outf\n\\begin{document}\n\\input{sub/side.dat}\n\\end{document}\n"[..]
            } else {
                b"\\documentclass{article}\n\\newwrite\\outf\n\\begin{document}\n\\input{sub/side.dat}\n\\immediate\\openout\\outf=sub/side.dat\n\\immediate\\write\\outf{TeX output}\n\\immediate\\closeout\\outf\n\\end{document}\n"
            },
        )
        .unwrap();
        std::fs::write(dir.join("sub/side.dat"), b"seed.\n").unwrap();
        {
            let prime = open_enabled(&dir);
            let mut p = start(&prime, "main.tex", "main");
            assert!(!p.try_run().unwrap().exit_failure);
            p.commit().unwrap();
        }
        set_dir_mtime_past(&dir.join("sub"), 20);
        let (s, o, snap) = paused_snapshot(&dir, SnapshotBoundary::EndPreamble);
        let edited: &[u8] = if sibling {
            b"changed.\n\\immediate\\openout\\outf=sub/new.dat\n\\immediate\\write\\outf{late}\n\\immediate\\closeout\\outf\n"
        } else {
            b"atomic external edit MUST NOT clobber\n"
        };
        atomic_replace_bytes(&dir.join("sub/side.dat"), edited);
        let adm = snap
            .admit_main_suffix_or_unobserved_child_edit(&s, EditedInput::Disk)
            .expect("admit before collision");
        let mut br = snap.instantiate_edited(adm).expect("instantiate");
        assert!(!br.try_continue().unwrap().exit_failure);
        match br.commit() {
            Err(CommitError::EditEpochChanged { first }) => {
                assert!(
                    first.starts_with("AdmittedChildAliasedByOutput:"),
                    "expected AdmittedChildAliasedByOutput, got {first}"
                );
            }
            other => panic!("expected AdmittedChildAliasedByOutput, got {other:?}"),
        }
        assert_eq!(std::fs::read(dir.join("sub/side.dat")).unwrap(), edited);
        assert!(!dir.join("sub/new.dat").exists());
        o.discard();
    }

    cleanup(&root);
}

#[test]
fn edit_subdir_atomic_child_replace_effective_resolver_and_lookup_spelling_guards() {
    use std::os::unix::fs::{PermissionsExt, symlink};

    if format_path().is_none() {
        return;
    }
    let root = scratch("edit-subdir-atomic-resolver");
    let fmt = PathBuf::from(format_path().expect("format"));

    // 1. TEXMFDOTDIR=.:sub// (Sol's recursive-resolver repro): bypasses raw
    //    env name lists via texmf.cnf expansion; effective expand_path(Tex)
    //    must refuse subdir atomic admission.
    {
        let dir = root.join("texmfdotdir-sub");
        std::fs::create_dir_all(dir.join("sub")).unwrap();
        std::fs::write(
            dir.join("main.tex"),
            b"\\documentclass{article}\n\\IfFileExists{unique-r5-missing.tex}{}{}\n\\begin{document}\n\\input{sub/child}\n\\end{document}\n",
        )
        .unwrap();
        std::fs::write(dir.join("sub/child.tex"), b"v0.\n").unwrap();
        std::fs::write(dir.join("main.aux"), b"\\relax \n").unwrap();
        set_dir_mtime_past(&dir.join("sub"), 20);
        let sess = Session::new_with_env_overrides(
            &fmt,
            &dir,
            enabled_profile(),
            vec![("TEXMFDOTDIR".into(), ".:sub//".into())],
        )
        .expect("session");
        let mut owner = start(&sess, "main.tex", "main");
        assert!(matches!(
            owner.try_run_until(SnapshotBoundary::EndPreamble).unwrap(),
            RunUntil::Paused(_)
        ));
        let snap = owner.snapshot().expect("snapshot");
        atomic_replace_bytes(&dir.join("sub/child.tex"), b"v1.\n");
        let err = admission_err(
            snap.admit_main_suffix_or_unobserved_child_edit(&sess, EditedInput::Disk),
        );
        assert!(
            matches!(err, EditAdmissionError::ReadsetChanged(_)),
            "TEXMFDOTDIR=.:sub// must refuse subdir atomic admission, got {err:?}"
        );
        owner.discard();
    }

    // 2. TEXMFDOTDIR=.:dirlink// with dirlink -> sub and two symlinks to the
    //    same canonical shared-real.tex (Sol's resolver-alias repro).
    {
        let dir = root.join("texmfdotdir-dirlink");
        std::fs::create_dir_all(dir.join("sub/a")).unwrap();
        std::fs::create_dir_all(dir.join("sub/b")).unwrap();
        std::fs::write(dir.join("shared-real.tex"), b"\\def\\sharedtag{OK}\n").unwrap();
        symlink(
            "../../shared-real.tex",
            dir.join("sub/a/unique-r5-shared.tex"),
        )
        .unwrap();
        symlink(
            "../../shared-real.tex",
            dir.join("sub/b/unique-r5-shared.tex"),
        )
        .unwrap();
        symlink("sub", dir.join("dirlink")).unwrap();
        std::fs::write(
            dir.join("main.tex"),
            b"\\documentclass{article}\n\\input{unique-r5-shared}\n\\begin{document}\n\\sharedtag \\input{sub/child}\n\\end{document}\n",
        )
        .unwrap();
        std::fs::write(dir.join("sub/child.tex"), b"v0.\n").unwrap();
        std::fs::write(dir.join("main.aux"), b"\\relax \n").unwrap();
        set_dir_mtime_past(&dir.join("sub"), 20);
        let sess = Session::new_with_env_overrides(
            &fmt,
            &dir,
            enabled_profile(),
            vec![("TEXMFDOTDIR".into(), ".:dirlink//".into())],
        )
        .expect("session");
        let mut owner = start(&sess, "main.tex", "main");
        assert!(matches!(
            owner.try_run_until(SnapshotBoundary::EndPreamble).unwrap(),
            RunUntil::Paused(_)
        ));
        let snap = owner.snapshot().expect("snapshot");
        atomic_replace_bytes(&dir.join("sub/child.tex"), b"v1.\n");
        let err = admission_err(
            snap.admit_main_suffix_or_unobserved_child_edit(&sess, EditedInput::Disk),
        );
        assert!(
            matches!(err, EditAdmissionError::ReadsetChanged(_)),
            "TEXMFDOTDIR=.:dirlink// must refuse subdir atomic admission, got {err:?}"
        );
        owner.discard();
    }

    // 3. validate_lookup_observation rejects same-canonical alternate entry
    //    path AND changed symlink text even on a main-file edit!
    for change_kind in ["alternate-entry", "symlink-text"] {
        let dir = root.join(format!("same-canon-{change_kind}"));
        let ext = root.join(format!("same-canon-ext-{change_kind}"));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::create_dir_all(ext.join("a")).unwrap();
        std::fs::create_dir_all(ext.join("b")).unwrap();
        let real = ext.join("shared-real.tex");
        std::fs::write(&real, b"\\def\\sharedtag{S}\n").unwrap();
        let link_a = ext.join("a/unique-shared.tex");
        let link_b = ext.join("b/unique-shared.tex");
        if change_kind == "alternate-entry" {
            symlink("../shared-real.tex", &link_a).unwrap();
            symlink("../shared-real.tex", &link_b).unwrap();
        } else {
            symlink("../shared-real.tex", &link_a).unwrap();
        }
        std::fs::write(
            dir.join("main.tex"),
            b"\\documentclass{article}\n\\input{unique-shared}\n\\begin{document}\n\\sharedtag v0.\n\\end{document}\n",
        )
        .unwrap();
        std::fs::write(dir.join("main.aux"), b"\\relax \n").unwrap();
        let search = format!("{}:{}:", ext.join("a").display(), ext.join("b").display());
        let sess = Session::new_with_env_overrides(
            &fmt,
            &dir,
            enabled_profile(),
            vec![("TEXINPUTS".into(), search)],
        )
        .expect("session");
        let mut owner = start(&sess, "main.tex", "main");
        assert!(matches!(
            owner.try_run_until(SnapshotBoundary::EndPreamble).unwrap(),
            RunUntil::Paused(_)
        ));
        let snap = owner.snapshot().expect("snapshot");
        if change_kind == "alternate-entry" {
            // Remove a/unique-shared.tex so lookup now resolves to
            // b/unique-shared.tex with the EXACT same canonical target!
            std::fs::remove_file(&link_a).unwrap();
        } else {
            // Replace relative symlink with absolute symlink to the exact same
            // canonical target!
            std::fs::remove_file(&link_a).unwrap();
            let abs_real = std::fs::canonicalize(&real).unwrap();
            symlink(&abs_real, &link_a).unwrap();
        }
        std::fs::write(
            dir.join("main.tex"),
            b"\\documentclass{article}\n\\input{unique-shared}\n\\begin{document}\n\\sharedtag v1.\n\\end{document}\n",
        )
        .unwrap();
        let err = admission_err(snap.admit_main_suffix_edit(&sess, EditedInput::Disk));
        match err {
            EditAdmissionError::ReadsetChanged(m) => {
                assert_eq!(
                    m.category, "LookupPathChanged",
                    "{change_kind}: expected LookupPathChanged, got {m:?}"
                );
            }
            other => {
                panic!("{change_kind}: expected ReadsetChanged(LookupPathChanged), got {other:?}")
            }
        }
        owner.discard();
    }

    // 4. External texmf.cnf (via TEXMFCNF) using a custom variable expanding
    //    to sub// (no env var mentions sub or //).
    {
        let dir = root.join("ext-texmfcnf");
        let ext_cnf = root.join("ext-cnf-dir");
        std::fs::create_dir_all(dir.join("sub")).unwrap();
        std::fs::create_dir_all(&ext_cnf).unwrap();
        std::fs::write(
            ext_cnf.join("texmf.cnf"),
            b"CUSTOM_R5_SUB = sub//\nTEXINPUTS.pdflatex = .:$CUSTOM_R5_SUB:\n",
        )
        .unwrap();
        std::fs::write(
            dir.join("main.tex"),
            b"\\documentclass{article}\n\\begin{document}\n\\input{sub/child}\n\\end{document}\n",
        )
        .unwrap();
        std::fs::write(dir.join("sub/child.tex"), b"v0.\n").unwrap();
        std::fs::write(dir.join("main.aux"), b"\\relax \n").unwrap();
        set_dir_mtime_past(&dir.join("sub"), 20);
        let sess = Session::new_with_env_overrides(
            &fmt,
            &dir,
            enabled_profile(),
            vec![("TEXMFCNF".into(), format!("{}:", ext_cnf.display()))],
        )
        .expect("session");
        assert!(
            sess.resolver()
                .expand_path(pdflatex_rs_kpse::Format::Tex)
                .iter()
                .any(|p| p.to_string_lossy().contains("sub//")),
            "test setup: external texmf.cnf must expand CUSTOM_R5_SUB into sub//"
        );
        let mut owner = start(&sess, "main.tex", "main");
        assert!(matches!(
            owner.try_run_until(SnapshotBoundary::EndPreamble).unwrap(),
            RunUntil::Paused(_)
        ));
        let snap = owner.snapshot().expect("snapshot");
        atomic_replace_bytes(&dir.join("sub/child.tex"), b"v1.\n");
        let err = admission_err(
            snap.admit_main_suffix_or_unobserved_child_edit(&sess, EditedInput::Disk),
        );
        assert!(
            matches!(err, EditAdmissionError::ReadsetChanged(_)),
            "external texmf.cnf custom variable expanding to sub// must refuse, got {err:?}"
        );
        owner.discard();
    }

    // 5. Non-recursive symlinked search base (TEXMFDOTDIR=.:dirlink) and
    //    non-recursive search base containing symlink to sub with negative
    //    slash lookup (\IfFileExists{sublink/missing.tex}).
    for case in ["direct-dirlink", "nested-sublink-absence"] {
        let dir = root.join(format!("nonrec-{case}"));
        std::fs::create_dir_all(dir.join("sub")).unwrap();
        std::fs::create_dir_all(dir.join("ext")).unwrap();
        symlink("sub", dir.join("dirlink")).unwrap();
        symlink("../sub", dir.join("ext/sublink")).unwrap();
        let (pre, env) = if case == "direct-dirlink" {
            ("", vec![("TEXMFDOTDIR".into(), ".:dirlink".into())])
        } else {
            (
                "\\IfFileExists{sublink/missing.tex}{}{}",
                vec![("TEXINPUTS".into(), ".:ext:".into())],
            )
        };
        std::fs::write(
            dir.join("main.tex"),
            format!(
                "\\documentclass{{article}}\n{pre}\n\\begin{{document}}\n\\input{{sub/child}}\n\\end{{document}}\n"
            )
            .as_bytes(),
        )
        .unwrap();
        std::fs::write(dir.join("sub/child.tex"), b"v0.\n").unwrap();
        std::fs::write(dir.join("main.aux"), b"\\relax \n").unwrap();
        set_dir_mtime_past(&dir.join("sub"), 20);
        let sess =
            Session::new_with_env_overrides(&fmt, &dir, enabled_profile(), env).expect("session");
        let mut owner = start(&sess, "main.tex", "main");
        assert!(matches!(
            owner.try_run_until(SnapshotBoundary::EndPreamble).unwrap(),
            RunUntil::Paused(_)
        ));
        let snap = owner.snapshot().expect("snapshot");
        atomic_replace_bytes(&dir.join("sub/child.tex"), b"v1.\n");
        let err = admission_err(
            snap.admit_main_suffix_or_unobserved_child_edit(&sess, EditedInput::Disk),
        );
        assert!(
            matches!(err, EditAdmissionError::ReadsetChanged(_)),
            "{case}: must refuse subdir atomic admission, got {err:?}"
        );
        owner.discard();
    }

    // 6. Unreadable recursive search dir fails closed.
    {
        let dir = root.join("unreadable-rec");
        let unreadable = root.join("unreadable-ext");
        std::fs::create_dir_all(dir.join("sub")).unwrap();
        std::fs::create_dir_all(&unreadable).unwrap();
        std::fs::write(
            dir.join("main.tex"),
            b"\\documentclass{article}\n\\begin{document}\n\\input{sub/child}\n\\end{document}\n",
        )
        .unwrap();
        std::fs::write(dir.join("sub/child.tex"), b"v0.\n").unwrap();
        std::fs::write(dir.join("main.aux"), b"\\relax \n").unwrap();
        set_dir_mtime_past(&dir.join("sub"), 20);
        std::fs::set_permissions(&unreadable, std::fs::Permissions::from_mode(0o000)).unwrap();
        let sess = Session::new_with_env_overrides(
            &fmt,
            &dir,
            enabled_profile(),
            vec![("TEXINPUTS".into(), format!(".:{}//:", unreadable.display()))],
        )
        .expect("session");
        let mut owner = start(&sess, "main.tex", "main");
        assert!(matches!(
            owner.try_run_until(SnapshotBoundary::EndPreamble).unwrap(),
            RunUntil::Paused(_)
        ));
        let snap = owner.snapshot().expect("snapshot");
        atomic_replace_bytes(&dir.join("sub/child.tex"), b"v1.\n");
        let res = snap.admit_main_suffix_or_unobserved_child_edit(&sess, EditedInput::Disk);
        std::fs::set_permissions(&unreadable, std::fs::Permissions::from_mode(0o755)).unwrap();
        let err = admission_err(res);
        assert!(
            matches!(err, EditAdmissionError::ReadsetChanged(_)),
            "unreadable recursive search dir must fail closed, got {err:?}"
        );
        owner.discard();
    }

    // 7. Late lookup in another format (Format::Bib) whose effective path
    //    touches sub// must poison EditGuard with AdmittedParentDirObservedLate!
    {
        let dir = root.join("late-bib-format");
        std::fs::create_dir_all(dir.join("sub")).unwrap();
        std::fs::write(
            dir.join("main.tex"),
            b"\\documentclass{article}\n\\begin{document}\n\\input{sub/child}\n\\end{document}\n",
        )
        .unwrap();
        std::fs::write(dir.join("sub/child.tex"), b"v0.\n").unwrap();
        std::fs::write(dir.join("main.aux"), b"\\relax \n").unwrap();
        set_dir_mtime_past(&dir.join("sub"), 20);
        let sess = Session::new_with_env_overrides(
            &fmt,
            &dir,
            enabled_profile(),
            vec![("BIBINPUTS".into(), ".:sub//:".into())],
        )
        .expect("session");
        let mut owner = start(&sess, "main.tex", "main");
        assert!(matches!(
            owner.try_run_until(SnapshotBoundary::EndPreamble).unwrap(),
            RunUntil::Paused(_)
        ));
        let snap = owner.snapshot().expect("snapshot");
        atomic_replace_bytes(&dir.join("sub/child.tex"), b"v1.\n");
        let adm = snap
            .admit_main_suffix_or_unobserved_child_edit(&sess, EditedInput::Disk)
            .expect("BIBINPUTS does not touch Tex; admission succeeds until Bib is looked up");
        let mut guard = EditGuard::new(
            adm.readset.clone(),
            adm.source.clone(),
            adm.edited_raw_sha256,
            adm.edited_raw.len() as u64,
        )
        .with_admitted_child(adm.admitted_child.clone());
        guard.check_lookup(
            b"missing.bib",
            pdflatex_rs_kpse::Format::Bib,
            None,
            None,
            true,
        );
        let poisoned = guard
            .poisoned()
            .expect("late Format::Bib lookup with BIBINPUTS=.:sub//: must poison");
        assert_eq!(poisoned.category, "AdmittedParentDirObservedLate");
        owner.discard();
    }

    cleanup(&root);
}
