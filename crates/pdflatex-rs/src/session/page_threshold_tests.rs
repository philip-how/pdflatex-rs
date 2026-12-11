//! Focused proofs for the private positive shipped-page snapshot boundary.
//!
//! These tests reuse the existing snapshot fixture/artifact helpers.  They add
//! no production route, marker surgery or relaxed guard: the actual retained
//! 02010/hyperref fixtures and the existing edit admission/derive/commit path
//! are exercised through the new boundary.

use std::path::{Path, PathBuf};

use super::observation::ObservationPolicy;
use super::snapshot::{
    RunUntil, SessionSnapshot, ShippedPageTarget, SnapshotBoundary, SnapshotError,
    SnapshotTargetError,
};
use super::snapshot_tests::*;
use super::*;

pub(crate) fn enabled_profile() -> SessionProfile {
    SessionProfile {
        clock: ClockProfile::Fixed {
            secs: 946_684_800,
            micros: 0,
        },
        observation: ObservationPolicy::Enabled,
        ..SessionProfile::default()
    }
}

pub(crate) fn tracked_session(format: &Path, dir: &Path) -> Session {
    Session::new(format, dir, enabled_profile()).expect("tracked session")
}

pub(crate) fn plain_session(dir: &Path) -> Session {
    open_session(&format_path().expect("format"), dir)
}

pub(crate) fn heavy(context: &str) -> bool {
    if format_path().is_none() || pdflatex_rs_kpse::default_selfdir().is_none() {
        eprintln!("skipping {context}: format or TeX installation missing");
        return false;
    }
    if std::env::var_os("LRS_SNAPSHOT_PROOF").is_none() {
        eprintln!("skipping {context}: set LRS_SNAPSHOT_PROOF=1");
        return false;
    }
    true
}

pub(crate) fn write_source(dir: &Path, bytes: &[u8]) {
    std::fs::write(dir.join("main.tex"), bytes).expect("write edited source");
}

pub(crate) fn case_b_edit(second: bool) -> Vec<u8> {
    let source = std::fs::read(fixture_b().join("main.tex")).expect("case B source");
    let marker = b"\\end{document}";
    let offset = source
        .windows(marker.len())
        .rposition(|window| window == marker)
        .expect("case B end");
    let insertion: &[u8] = if second {
        b"\\typeout{LRS-UNREAD-SUFFIX-EDIT-TWO}\\label{lrs:unread-suffix-two}\\noindent LRS second suffix edit.\\par\n"
    } else {
        b"\\par Edited suffix after the captured warm-aux first page.\\par\n"
    };
    let mut edited = source;
    edited.splice(offset..offset, insertion.iter().copied());
    edited
}

pub(crate) fn case_a_edit() -> Vec<u8> {
    let source = std::fs::read(fixture_a().join("main.tex")).expect("case A source");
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

pub(crate) fn end_insert_offset(source: &[u8]) -> usize {
    let marker = b"\\end{document}";
    source
        .windows(marker.len())
        .rposition(|window| window == marker)
        .expect("end marker")
}

pub(crate) fn clean_map(
    template: &Path,
    tag: &str,
    edited: Option<&[u8]>,
) -> (Vec<(String, Vec<u8>)>, Vec<u8>) {
    let root = scratch(tag);
    let dir = root.join("run");
    copy_tree_preserving(template, &dir);
    if let Some(bytes) = edited {
        write_source(&dir, bytes);
    }
    let result = clean_run(&dir, "main.tex", "main");
    let _ = std::fs::remove_dir_all(&root);
    result
}

pub(crate) fn continue_exact(
    mut attempt: CompileAttempt,
    expected: &[(String, Vec<u8>)],
    expected_terminal: &[u8],
    context: &str,
    final_pages: i32,
) -> (Vec<(String, Vec<u8>)>, Vec<u8>) {
    let status = attempt.try_continue().expect("continue exactly once");
    assert_eq!(
        attempt.phase(),
        AttemptPhase::Finished,
        "{context}: lifecycle"
    );
    assert_eq!(status.pages, final_pages, "{context}: final actual pages");
    let files = artifacts(&mut attempt);
    assert_same_artifacts(expected, &files, context);
    let terminal_bytes = terminal(&attempt);
    assert_eq!(terminal_bytes, expected_terminal, "{context}: terminal");
    (files, terminal_bytes)
}

pub(crate) fn evidence_root() -> Option<PathBuf> {
    std::env::var_os("LRS_PAGE_THRESHOLD_OUT").map(PathBuf::from)
}

pub(crate) fn record_evidence(
    out: Option<&Path>,
    tag: &str,
    boundary: SnapshotBoundary,
    variant: &str,
    files: &[(String, Vec<u8>)],
    terminal_bytes: &[u8],
) {
    if let Some(out) = out {
        evidence_artifacts(out, tag, boundary, variant, files);
        evidence_terminal(out, tag, boundary, variant, terminal_bytes);
    }
}

pub(crate) fn commit_exact(
    attempt: CompileAttempt,
    expected: &[(String, Vec<u8>)],
    context: &str,
    final_pages: i32,
) {
    let committed = attempt.commit().expect("commit finished attempt");
    assert_eq!(
        committed.status.pages, final_pages,
        "{context}: committed pages"
    );
    for (name, bytes) in expected {
        let published = committed
            .files
            .published()
            .into_iter()
            .find(|file| {
                file.path
                    .file_name()
                    .map(|value| value.to_string_lossy() == name.as_str())
                    .unwrap_or(false)
            })
            .unwrap_or_else(|| panic!("{context}: missing published artifact {name}"));
        assert_eq!(
            std::fs::read(&published.path).expect("read published"),
            *bytes,
            "{context}: published {name}"
        );
    }
}

pub(crate) fn expect_pause(
    attempt: &mut CompileAttempt,
    boundary: SnapshotBoundary,
) -> (AttemptStatus, SessionSnapshot) {
    let status = match attempt.try_run_until(boundary).expect("run until target") {
        RunUntil::Paused(status) => status,
        RunUntil::Finished(status) => {
            panic!("target {boundary:?} finished before pausing: {status:?}")
        }
    };
    assert_eq!(attempt.phase(), AttemptPhase::Paused);
    assert_eq!(attempt.status(), status);
    let snapshot = attempt.snapshot().expect("capture target snapshot");
    assert_eq!(snapshot.boundary(), boundary);
    assert_eq!(snapshot.captured_vm().total_pages, status.pages);
    let live = attempt.vm();
    let captured = snapshot.captured_vm();
    assert_eq!(captured.cur_tok, live.cur_tok, "pending token");
    assert_eq!(captured.cur_cmd, live.cur_cmd, "pending command");
    assert_eq!(captured.cur_chr, live.cur_chr, "pending char");
    assert_eq!(captured.after_token, live.after_token, "after token");
    assert_eq!(captured.reswitch, live.reswitch, "reswitch");
    assert_eq!(
        captured.cur_input().loc,
        live.cur_input().loc,
        "input cursor"
    );
    assert_eq!(
        captured.input_stack.len(),
        live.input_stack.len(),
        "input depth"
    );
    assert_eq!(
        captured
            .files
            .iter()
            .map(|file| (file.name.clone(), file.next))
            .collect::<Vec<_>>(),
        live.files
            .iter()
            .map(|file| (file.name.clone(), file.next))
            .collect::<Vec<_>>(),
        "file cursors"
    );
    assert_eq!(captured.buffer, live.buffer, "input buffer");
    (status, snapshot)
}

#[test]
fn page_target_rejects_nonpositive_before_touching_prepared_attempt() {
    assert_eq!(
        SnapshotBoundary::after_shipped_pages(0),
        Err(SnapshotTargetError::NonPositive(0))
    );
    assert_eq!(
        SnapshotBoundary::after_shipped_pages(-7),
        Err(SnapshotTargetError::NonPositive(-7))
    );
    assert_eq!(
        ShippedPageTarget::new(i32::MIN),
        Err(SnapshotTargetError::NonPositive(i32::MIN))
    );
    assert_eq!(
        ShippedPageTarget::new(25).expect("positive target").get(),
        25
    );

    if format_path().is_none() {
        eprintln!("skipping prepared-attempt target check: format missing");
        return;
    }
    let root = scratch("target-invalid");
    let template = prepare_plain(&root);
    let session = plain_session(&template);
    let mut attempt = start(&session, "main.tex", "main");
    assert_eq!(attempt.phase(), AttemptPhase::Prepared);
    assert_eq!(
        SnapshotBoundary::after_shipped_pages(0),
        Err(SnapshotTargetError::NonPositive(0))
    );
    assert_eq!(attempt.phase(), AttemptPhase::Prepared);
    assert!(attempt.paused_at.is_none());
    let boundary = SnapshotBoundary::after_shipped_pages(1).expect("positive");
    let (status, _snapshot) = expect_pause(&mut attempt, boundary);
    assert_eq!(status.pages, 1);
    let (expected, expected_terminal) = clean_map(&template, "target-invalid-clean", None);
    attempt
        .try_continue()
        .expect("owner usable after invalid request");
    assert_same_artifacts(&expected, &artifacts(&mut attempt), "invalid-request owner");
    assert_eq!(terminal(&attempt), expected_terminal);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn page_target_one_matches_after_first_shipout_exactly() {
    if format_path().is_none() {
        eprintln!("skipping page-one equivalence: format missing");
        return;
    }
    let root = scratch("target-one-equivalence");
    let template = prepare_plain(&root);
    let (expected, expected_terminal) = clean_map(&template, "target-one-clean", None);

    let run_a = root.join("after-first");
    copy_tree_preserving(&template, &run_a);
    let session_a = plain_session(&run_a);
    let mut owner_a = start(&session_a, "main.tex", "main");
    let (status_a, snapshot_a) = expect_pause(&mut owner_a, SnapshotBoundary::AfterFirstShipout);

    let run_b = root.join("target-one");
    copy_tree_preserving(&template, &run_b);
    let session_b = plain_session(&run_b);
    let mut owner_b = start(&session_b, "main.tex", "main");
    let boundary = SnapshotBoundary::after_shipped_pages(1).expect("positive");
    let (status_b, snapshot_b) = expect_pause(&mut owner_b, boundary);
    assert_eq!(snapshot_b.boundary(), boundary);

    assert_eq!(status_a, status_b, "status equivalence");
    assert_eq!(status_a.pages, 1);
    assert_eq!(snapshot_a.fingerprint(), snapshot_b.fingerprint());
    assert_eq!(
        snapshot_a.captured_vm().cur_tok,
        snapshot_b.captured_vm().cur_tok
    );
    assert_eq!(
        snapshot_a.captured_vm().cur_input().loc,
        snapshot_b.captured_vm().cur_input().loc
    );

    let mut branch_a = snapshot_a
        .instantiate(&session_a)
        .expect("old boundary branch");
    let mut branch_b = snapshot_b
        .instantiate(&session_b)
        .expect("new boundary branch");
    branch_a.try_continue().expect("old boundary continue");
    branch_b.try_continue().expect("new boundary continue");
    for (context, branch) in [("old", &mut branch_a), ("new", &mut branch_b)] {
        assert_same_artifacts(&expected, &artifacts(branch), context);
        assert_eq!(terminal(branch), expected_terminal, "{context}: terminal");
        assert_eq!(branch.status().pages, 2, "{context}: pages");
    }
    owner_a.try_continue().expect("old owner continue");
    owner_b.try_continue().expect("new owner continue");
    assert_same_artifacts(&expected, &artifacts(&mut owner_a), "old owner");
    assert_same_artifacts(&expected, &artifacts(&mut owner_b), "new owner");

    // A refused capture at the new boundary leaves the paused owner usable
    // and a later capture of the same owner still succeeds.
    let run_c = root.join("failed-capture");
    copy_tree_preserving(&template, &run_c);
    let session_c = plain_session(&run_c);
    let mut owner_c = start(&session_c, "main.tex", "main");
    let status_c = match owner_c.try_run_until(boundary).expect("pause for capture") {
        RunUntil::Paused(status) => status,
        RunUntil::Finished(status) => panic!("target-one finished: {status:?}"),
    };
    assert_eq!(status_c.pages, 1);
    owner_c.vm_mut().loaded_checkpoint_tracking = crate::LoadedCheckpointTracking::Enabled;
    assert!(matches!(
        owner_c.snapshot(),
        Err(SnapshotError::Unsupported(reason)) if reason.contains("checkpoint")
    ));
    owner_c.vm_mut().loaded_checkpoint_tracking = crate::LoadedCheckpointTracking::Disabled;
    let snapshot_c = owner_c.snapshot().expect("capture after refused capture");
    assert_eq!(snapshot_c.boundary(), boundary);
    let (files_c, terminal_c) = continue_exact(
        owner_c,
        &expected,
        &expected_terminal,
        "owner after refused capture",
        2,
    );
    assert_same_artifacts(&expected, &files_c, "refused-capture owner");
    assert_eq!(terminal_c, expected_terminal);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn page_target_beyond_end_finishes_and_publishes_normally() {
    if format_path().is_none() {
        eprintln!("skipping beyond-end target: format missing");
        return;
    }
    let root = scratch("target-beyond");
    let template = prepare_plain(&root);
    let (expected, expected_terminal) = clean_map(&template, "target-beyond-clean", None);
    let run = root.join("run");
    copy_tree_preserving(&template, &run);
    let before = record_files(&run);
    let session = plain_session(&run);
    let mut attempt = start(&session, "main.tex", "main");
    let boundary = SnapshotBoundary::after_shipped_pages(3).expect("positive");
    let status = match attempt.try_run_until(boundary).expect("run past end") {
        RunUntil::Finished(status) => status,
        RunUntil::Paused(status) => panic!("phantom pause beyond end: {status:?}"),
    };
    assert_eq!(status.pages, 2, "actual pages at job end");
    assert_eq!(attempt.phase(), AttemptPhase::Finished);
    assert!(attempt.paused_at.is_none());
    assert_eq!(terminal(&attempt), expected_terminal);
    assert_same_artifacts(&expected, &artifacts(&mut attempt), "beyond-end finished");
    assert!(matches!(attempt.snapshot(), Err(SnapshotError::NotPaused)));
    assert_eq!(attempt.try_continue(), Err(AttemptError::NotPaused));
    assert_eq!(before, record_files(&run), "finished run touched durables");
    commit_exact(attempt, &expected, "beyond-end commit", 2);
    let _ = std::fs::remove_dir_all(&root);
}

fn assert_cached_font_dependencies_in_ledger(
    vm: &crate::Vm,
    ledger: &super::observation::ObservationLedger,
    target: i32,
) {
    use super::observation::{Observation, ReadPhase};
    let entries = ledger.entries();
    assert!(!ledger.overflowed(), "target {target}: ledger overflowed");
    assert!(
        ledger.unavailable().is_none(),
        "target {target}: ledger unavailable: {:?}",
        ledger.unavailable()
    );

    // Default font map lookup + external baseline read must be receipted.
    let map_target = entries.iter().find_map(|event| match event {
        Observation::Lookup {
            request,
            format: pdflatex_rs_kpse::Format::Map,
            target: Some(id),
            absence: false,
            ..
        } if request.as_slice() == b"pdftex.map" => Some(&id.id),
        _ => None,
    });
    let map_id = map_target.unwrap_or_else(|| {
        panic!("target {target}: missing pdftex.map lookup receipt in observation ledger")
    });
    assert!(
        entries.iter().any(|event| matches!(
            event,
            Observation::Read {
                target,
                phase: ReadPhase::ExternalInputBaseline,
                ..
            } if &target.id == map_id
        )),
        "target {target}: missing pdftex.map read receipt in observation ledger"
    );

    // Every real TFM name cached in `VfStore::real_names` must retain its
    // first-use negative `.vf` lookup receipt so a shadowing `.vf` still
    // invalidates snapshot reuse.
    let real_names: Vec<&str> = vm.pdf_vf.known_real_names().collect();
    assert!(
        !real_names.is_empty(),
        "target {target}: expected cached real font names"
    );
    for required in ["ptmr8r", "ptmri8r", "msbm10", "msam10"] {
        assert!(
            real_names.contains(&required),
            "target {target}: expected reused font {required} in VfStore::real_names"
        );
    }
    for name in real_names {
        let req = format!("{name}.vf").into_bytes();
        assert!(
            entries.iter().any(|event| matches!(
                event,
                Observation::Lookup {
                    request,
                    format: pdflatex_rs_kpse::Format::Vf,
                    absence: true,
                    ..
                } if *request == req
            )),
            "target {target}: cached real font {name} lost its absent .vf lookup receipt"
        );
    }

    // Every native face cached in `FontCache::faces_by_slot` must retain both
    // its lookup receipt and external-baseline read receipt for its `.pfb` and
    // optional `.enc` files.
    let slot_deps = vm.pdf_font_cache.cached_slot_dependencies();
    assert!(
        !slot_deps.is_empty(),
        "target {target}: expected cached native font faces"
    );
    for (tfm, font_file, enc_file) in slot_deps {
        if let Some(ff) = font_file {
            let pfb_id = entries
                .iter()
                .find_map(|event| match event {
                    Observation::Lookup {
                        request,
                        format: pdflatex_rs_kpse::Format::Type1,
                        target: Some(id),
                        absence: false,
                        ..
                    } if *request == ff => Some(&id.id),
                    _ => None,
                })
                .unwrap_or_else(|| {
                    panic!(
                        "target {target}: cached face {tfm} missing Type1 lookup receipt for {}",
                        String::from_utf8_lossy(&ff)
                    )
                });
            assert!(
                entries.iter().any(|event| matches!(
                    event,
                    Observation::Read {
                        target,
                        phase: ReadPhase::ExternalInputBaseline,
                        ..
                    } if &target.id == pfb_id
                )),
                "target {target}: cached face {tfm} missing Type1 read receipt for {}",
                String::from_utf8_lossy(&ff)
            );
        }
        if let Some(ef) = enc_file {
            let enc_id = entries
                .iter()
                .find_map(|event| match event {
                    Observation::Lookup {
                        request,
                        format: pdflatex_rs_kpse::Format::Enc,
                        target: Some(id),
                        absence: false,
                        ..
                    } if *request == ef => Some(&id.id),
                    _ => None,
                })
                .unwrap_or_else(|| {
                    panic!(
                        "target {target}: cached face {tfm} missing Enc lookup receipt for {}",
                        String::from_utf8_lossy(&ef)
                    )
                });
            assert!(
                entries.iter().any(|event| matches!(
                    event,
                    Observation::Read {
                        target,
                        phase: ReadPhase::ExternalInputBaseline,
                        ..
                    } if &target.id == enc_id
                )),
                "target {target}: cached face {tfm} missing Enc read receipt for {}",
                String::from_utf8_lossy(&ef)
            );
        }
    }
}

fn assert_cached_font_shadow_invalidates(
    snapshot: &SessionSnapshot,
    session: &Session,
    run: &Path,
    edited_source: &[u8],
) {
    write_source(run, edited_source);
    for (shadow_name, expected_category) in [
        ("ptmr8r.vf", "AbsenceBecamePresent"),
        ("utmr8a.pfb", "LookupPathChanged"),
        ("8r.enc", "LookupPathChanged"),
    ] {
        let shadow_path = run.join(shadow_name);
        std::fs::write(&shadow_path, b"shadow").expect("write shadow font file");
        let err = match snapshot.admit_main_suffix_edit(session, EditedInput::Disk) {
            Ok(_) => panic!("shadowing cached font resource {shadow_name} must refuse admission"),
            Err(err) => err,
        };
        let _ = std::fs::remove_file(&shadow_path);
        match err {
            EditAdmissionError::ReadsetChanged(mismatch) => {
                assert_eq!(
                    mismatch.category, expected_category,
                    "shadowing {shadow_name} returned unexpected mismatch category: {mismatch}"
                );
                assert_eq!(
                    mismatch.detail, shadow_name,
                    "shadowing {shadow_name} returned unexpected mismatch detail: {mismatch}"
                );
            }
            other => panic!(
                "shadowing {shadow_name} expected ReadsetChanged({expected_category}), got {other}"
            ),
        }
    }
}

#[test]
fn page_target_02010_later_pages_exact_edits_and_owner() {
    if !heavy("02010 later-page target proof") {
        return;
    }
    let root = scratch("target-02010");
    let template = prepare_case_b(&root);
    let original = std::fs::read(template.join("main.tex")).expect("02010 source");
    let edit1 = case_b_edit(false);
    let edit2 = case_b_edit(true);
    let edit_offset = end_insert_offset(&original);
    assert_eq!(&edit1[..edit_offset], &original[..edit_offset]);
    let (expected1, terminal1) = clean_map(&template, "target-02010-edit1", Some(&edit1));
    let (expected2, terminal2) = clean_map(&template, "target-02010-edit2", Some(&edit2));
    let (expected_original, terminal_original) =
        clean_map(&template, "target-02010-original", None);
    assert_pdf_contract(&expected1, 27, 0, false);
    assert_pdf_contract(&expected2, 27, 0, false);
    let evidence = evidence_root();
    let mut prev_ledger_len = 0usize;

    for target in [10_i32, 20, 25] {
        let boundary = SnapshotBoundary::after_shipped_pages(target).expect("positive target");
        let run = root.join(format!("run-{target}"));
        copy_tree_preserving(&template, &run);
        let baseline = record_files(&run);
        let session = tracked_session(&format_path().expect("format"), &run);
        let mut owner = start(&session, "main.tex", "main");
        let (status, snapshot) = expect_pause(&mut owner, boundary);
        assert!(
            status.pages >= target,
            "target {target} overshot below: {}",
            status.pages
        );
        // The retained fixture emits one page per safe action at these rows;
        // the contract itself is `>=` and does not promise this equality.
        // Multiple-shipout overshoot remains untested (see CONTRACT.md): two
        // legal synthetic sources still paused page-by-page.
        assert_eq!(status.pages, target, "measured 02010 actual page");
        assert_eq!(snapshot.captured_vm().total_pages, target);
        assert_eq!(
            snapshot.captured_vm().cur_input().loc,
            owner.vm().cur_input().loc
        );

        let (source, prefix) = match &snapshot.edit_baseline {
            EditSnapshotBaseline::Available { source, prefix } => (source, prefix),
            EditSnapshotBaseline::Unavailable(reason) => {
                panic!("target {target}: edit unavailable at capture: {reason:?}")
            }
        };
        assert_eq!(source.raw_len as usize, original.len());
        assert_eq!(source.raw_sha256, crate::checkpoint::sha256(&original));
        assert!(
            (prefix.raw_prefix_len as usize) <= edit_offset,
            "target {target}: prefix {} past edit offset {edit_offset}",
            prefix.raw_prefix_len
        );
        assert!(
            prefix.next_line < source.line_count,
            "target {target}: no unread source suffix at capture"
        );
        let (expected_prefix, expected_file_next, expected_ahead) = match target {
            10 => (46_359_u64, 708_usize, 55_193_usize),
            20 => (75_306, 1_227, 26_246),
            25 => (92_553, 1_510, 8_999),
            other => panic!("unexpected target {other}"),
        };
        assert_eq!(
            prefix.raw_prefix_len, expected_prefix,
            "target {target}: prefix len"
        );
        assert_eq!(
            snapshot.captured_vm().files[0].next,
            expected_file_next,
            "target {target}: source cursor"
        );
        assert_eq!(
            edit_offset - prefix.raw_prefix_len as usize,
            expected_ahead,
            "target {target}: unread bytes before edit"
        );
        let ledger = snapshot
            .observation_ledger()
            .expect("tracked observation ledger at target");
        assert!(
            ledger.entries().len() > prev_ledger_len,
            "target {target}: ledger {} did not grow past {prev_ledger_len}",
            ledger.entries().len()
        );
        prev_ledger_len = ledger.entries().len();
        assert_cached_font_dependencies_in_ledger(snapshot.captured_vm(), ledger, target);
        eprintln!(
            "PAGE-THRESHOLD 02010 target={target} actual={} prefix={} next={} edit_offset={} unread_before_edit={} ledger={}",
            status.pages,
            prefix.raw_prefix_len,
            snapshot.captured_vm().files[0].next,
            edit_offset,
            edit_offset - prefix.raw_prefix_len as usize,
            ledger.entries().len()
        );
        assert_eq!(
            baseline,
            record_files(&run),
            "target {target}: capture changed durable baseline"
        );

        if target == 10 {
            assert_cached_font_shadow_invalidates(&snapshot, &session, &run, &edit1);
        }

        // Edited branch 1 from the immutable snapshot.
        write_source(&run, &edit1);
        let admission = snapshot
            .admit_main_suffix_edit(&session, EditedInput::Disk)
            .unwrap_or_else(|error| panic!("target {target}: admission 1 failed: {error}"));
        let mut branch1 = snapshot
            .instantiate_edited(admission)
            .expect("instantiate edit 1");
        assert_eq!(branch1.status().pages, target);
        branch1.try_continue().expect("continue edit 1");
        assert_eq!(branch1.status().pages, 27);
        let files1 = artifacts(&mut branch1);
        assert_same_artifacts(&expected1, &files1, "edit 1 artifacts");
        let terminal_bytes1 = terminal(&branch1);
        assert_eq!(
            terminal_bytes1, terminal1,
            "target {target}: edit 1 terminal"
        );
        let tag = format!("02010-page{target}");
        record_evidence(
            evidence.as_deref(),
            &tag,
            boundary,
            "expected-edit1",
            &expected1,
            &terminal1,
        );
        record_evidence(
            evidence.as_deref(),
            &tag,
            boundary,
            "branch-edit1",
            &files1,
            &terminal_bytes1,
        );
        assert!(
            same_nonmain(&baseline, &record_files(&run)),
            "target {target}: uncommitted edit 1 changed durable outputs"
        );
        drop(branch1);

        // A second distinct edit from the same immutable snapshot.  The
        // durable aux/out still equal the frozen template; only main.tex
        // changes, exactly as in the retained measurement.
        write_source(&run, &edit2);
        let admission2 = snapshot
            .admit_main_suffix_edit(&session, EditedInput::Disk)
            .unwrap_or_else(|error| panic!("target {target}: admission 2 failed: {error}"));
        let mut branch2 = snapshot
            .instantiate_edited(admission2)
            .expect("instantiate edit 2");
        branch2.try_continue().expect("continue edit 2");
        let files2 = artifacts(&mut branch2);
        assert_same_artifacts(&expected2, &files2, "edit 2 artifacts");
        let terminal_bytes2 = terminal(&branch2);
        assert_eq!(
            terminal_bytes2, terminal2,
            "target {target}: edit 2 terminal"
        );
        record_evidence(
            evidence.as_deref(),
            &tag,
            boundary,
            "expected-edit2",
            &expected2,
            &terminal2,
        );
        record_evidence(
            evidence.as_deref(),
            &tag,
            boundary,
            "branch-edit2",
            &files2,
            &terminal_bytes2,
        );
        assert!(
            same_nonmain(&baseline, &record_files(&run)),
            "target {target}: uncommitted edit 2 changed durable outputs"
        );
        commit_exact(branch2, &expected2, "edit 2 commit", 27);

        // The original paused owner was never mutated by either branch and
        // continues to its clean original outputs.
        let (owner_files, owner_terminal) = continue_exact(
            owner,
            &expected_original,
            &terminal_original,
            "original paused owner",
            27,
        );
        record_evidence(
            evidence.as_deref(),
            &tag,
            boundary,
            "owner-original",
            &owner_files,
            &owner_terminal,
        );
        record_evidence(
            evidence.as_deref(),
            &tag,
            boundary,
            "expected-original",
            &expected_original,
            &terminal_original,
        );
    }
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn page_target_hyperref_image_import_page_one_control() {
    if !heavy("hyperref page-target control") {
        return;
    }
    let root = scratch("target-hyperref");
    let template = prepare_case_a(&root);
    let original = std::fs::read(template.join("main.tex")).expect("case A source");
    let edited = case_a_edit();
    let marker = b"Stable paragraph text ends the original run.";
    let edit_offset = original
        .windows(marker.len())
        .position(|window| window == marker)
        .expect("case A marker");
    let (expected, expected_terminal) =
        clean_map(&template, "target-hyperref-clean", Some(&edited));
    let evidence = evidence_root();

    let run = root.join("run");
    copy_tree_preserving(&template, &run);
    let baseline = record_files(&run);
    let session = tracked_session(&format_path().expect("format"), &run);
    let mut owner = start(&session, "main.tex", "main");
    let boundary = SnapshotBoundary::after_shipped_pages(1).expect("positive");
    let (status, snapshot) = expect_pause(&mut owner, boundary);
    assert_eq!(status.pages, 1);
    let (source, prefix) = match &snapshot.edit_baseline {
        EditSnapshotBaseline::Available { source, prefix } => (source, prefix),
        EditSnapshotBaseline::Unavailable(reason) => {
            panic!("hyperref edit unavailable: {reason:?}")
        }
    };
    assert_eq!(source.raw_sha256, crate::checkpoint::sha256(&original));
    assert!((prefix.raw_prefix_len as usize) <= edit_offset);
    assert!(
        snapshot.captured_vm().pdf_imports.open_count() >= 1,
        "imported PDF is not open at the page-1 checkpoint"
    );
    eprintln!(
        "PAGE-THRESHOLD hyperref target=1 actual={} prefix={} edit_offset={} unread_before_edit={}",
        status.pages,
        prefix.raw_prefix_len,
        edit_offset,
        edit_offset - prefix.raw_prefix_len as usize
    );
    assert_eq!(
        baseline,
        record_files(&run),
        "hyperref capture changed durables"
    );

    write_source(&run, &edited);
    let admission = snapshot
        .admit_main_suffix_edit(&session, EditedInput::Disk)
        .expect("hyperref admission");
    let mut branch = snapshot
        .instantiate_edited(admission)
        .expect("hyperref edited branch");
    branch.try_continue().expect("hyperref edited continue");
    let files = artifacts(&mut branch);
    assert_same_artifacts(&expected, &files, "hyperref edited");
    let terminal_bytes = terminal(&branch);
    assert_eq!(terminal_bytes, expected_terminal, "hyperref terminal");
    assert_pdf_contract(&files, 2, 2, true);
    let (_, pdf_bytes) = files
        .iter()
        .find(|(name, _)| name.ends_with(".pdf"))
        .expect("hyperref PDF");
    let pdf_text = String::from_utf8_lossy(pdf_bytes);
    assert!(
        pdf_text.contains("PTEX.FileName") && pdf_text.contains("imported.pdf"),
        "imported PDF form filename missing from hyperref output"
    );
    let pdf_doc = lopdf::Document::load_mem(pdf_bytes).expect("parse hyperref PDF");
    assert!(
        pdf_doc.objects.values().any(|object| matches!(
            object,
            lopdf::Object::Stream(stream)
                if stream
                    .dict
                    .get(b"Subtype")
                    .and_then(lopdf::Object::as_name)
                    .is_ok_and(|name| name == b"Form")
        )),
        "imported PDF Form XObject missing"
    );
    assert!(same_nonmain(&baseline, &record_files(&run)));
    record_evidence(
        evidence.as_deref(),
        "hyperref-page1",
        boundary,
        "expected-edit1",
        &expected,
        &expected_terminal,
    );
    record_evidence(
        evidence.as_deref(),
        "hyperref-page1",
        boundary,
        "branch-edit1",
        &files,
        &terminal_bytes,
    );
    commit_exact(branch, &expected, "hyperref edited commit", 2);

    let (expected_original, terminal_original) =
        clean_map(&template, "target-hyperref-original", None);
    let (owner_files, owner_terminal) = continue_exact(
        owner,
        &expected_original,
        &terminal_original,
        "hyperref original owner",
        2,
    );
    record_evidence(
        evidence.as_deref(),
        "hyperref-page1",
        boundary,
        "owner-original",
        &owner_files,
        &owner_terminal,
    );
    record_evidence(
        evidence.as_deref(),
        "hyperref-page1",
        boundary,
        "expected-original",
        &expected_original,
        &terminal_original,
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn page_target_02010_later_page_refusals_keep_owner_and_baseline() {
    if !heavy("02010 later-page refusal proof") {
        return;
    }
    let target = 20_i32;
    let root = scratch("target-02010-refusals");
    let template = prepare_case_b(&root);
    let edit1 = case_b_edit(false);
    let (expected_original, terminal_original) =
        clean_map(&template, "target-02010-refusal-original", None);

    let run = root.join("run");
    copy_tree_preserving(&template, &run);
    let session = tracked_session(&format_path().expect("format"), &run);
    let mut owner = start(&session, "main.tex", "main");
    let boundary = SnapshotBoundary::after_shipped_pages(target).expect("positive");
    let (status, snapshot) = expect_pause(&mut owner, boundary);
    assert_eq!(status.pages, target);
    let baseline = record_files(&run);

    // (a) A changed consumed prefix refuses at admission, before mutation.
    let mut changed_prefix = edit1.clone();
    changed_prefix[0] = b'X';
    write_source(&run, &changed_prefix);
    let changed = record_files(&run);
    let result = snapshot.admit_main_suffix_edit(&session, EditedInput::Disk);
    match result {
        Err(EditAdmissionError::PrefixOrBufferedLineChanged) => {}
        Err(error) => panic!("changed prefix refused for the wrong reason: {error:?}"),
        Ok(_) => panic!("changed prefix unexpectedly admitted"),
    }
    note_refusal("page-threshold-changed-prefix");
    assert!(
        same_nonmain(&changed, &record_files(&run)),
        "prefix refusal changed durable outputs"
    );
    copy_file_preserving(&template.join("main.tex"), &run.join("main.tex"));
    assert_eq!(
        baseline,
        record_files(&run),
        "prefix refusal baseline changed"
    );

    // (b) A cached aux changed after admission poisons commit before any
    // publication; the intentionally mutated aux is never rewritten by the
    // refused commit, then the baseline is restored metadata-exactly.
    write_source(&run, &edit1);
    let admission = snapshot
        .admit_main_suffix_edit(&session, EditedInput::Disk)
        .expect("later-page admission");
    let mut branch = snapshot
        .instantiate_edited(admission)
        .expect("later-page edited branch");
    let aux_path = run.join("main.aux");
    let aux_before = std::fs::read(&aux_path).expect("aux");
    let mut aux_changed = aux_before.clone();
    aux_changed.extend_from_slice(b"\n");
    std::fs::write(&aux_path, &aux_changed).expect("change cached aux");
    let mutated = record_files(&run);
    assert_ne!(baseline, mutated, "aux mutation not observed");
    let continued = branch.try_continue().expect("continuation after admission");
    assert_eq!(continued.pages, 27);
    assert!(
        matches!(branch.commit(), Err(CommitError::EditEpochChanged { .. })),
        "changed cached aux did not poison commit"
    );
    note_refusal("page-threshold-changed-cached-aux");
    assert_eq!(
        mutated,
        record_files(&run),
        "refused commit published or rewrote durable files"
    );
    copy_file_preserving(&template.join("main.aux"), &aux_path);
    copy_file_preserving(&template.join("main.tex"), &run.join("main.tex"));
    assert_eq!(baseline, record_files(&run), "restored refusal baseline");

    // The paused owner survived every refusal and continues exactly.
    continue_exact(
        owner,
        &expected_original,
        &terminal_original,
        "owner after later-page refusals",
        27,
    );

    // (c) Source read-ahead: at page 27 the source cursor has already passed
    // the end-suffix insertion point, so the edit is no longer a suffix edit.
    // Admission must fail closed and the same paused owner must still finish.
    let run27 = root.join("run-27");
    copy_tree_preserving(&template, &run27);
    let session27 = tracked_session(&format_path().expect("format"), &run27);
    let mut owner27 = start(&session27, "main.tex", "main");
    let near_end = SnapshotBoundary::after_shipped_pages(27).expect("positive");
    let (status27, snapshot27) = expect_pause(&mut owner27, near_end);
    assert_eq!(status27.pages, 27);
    let (source27, prefix27) = match &snapshot27.edit_baseline {
        EditSnapshotBaseline::Available { source, prefix } => (source, prefix),
        EditSnapshotBaseline::Unavailable(reason) => {
            panic!("page-27 baseline unavailable: {reason:?}")
        }
    };
    let edit27_offset =
        end_insert_offset(&std::fs::read(template.join("main.tex")).expect("02010 original"));
    assert!(
        prefix27.raw_prefix_len as usize > edit27_offset,
        "page-27 cursor did not read past the edit: prefix {} edit {edit27_offset}",
        prefix27.raw_prefix_len
    );
    assert_eq!(prefix27.next_line, 1_736);
    assert_eq!(source27.line_count, 1_737);
    eprintln!(
        "PAGE-THRESHOLD 02010 read-ahead actual={} prefix={} next={} edit_offset={}",
        status27.pages, prefix27.raw_prefix_len, prefix27.next_line, edit27_offset
    );
    write_source(&run27, &edit1);
    let changed27 = record_files(&run27);
    match snapshot27.admit_main_suffix_edit(&session27, EditedInput::Disk) {
        Err(EditAdmissionError::PrefixOrBufferedLineChanged) => {}
        Err(error) => panic!("page-27 read-ahead refused incorrectly: {error:?}"),
        Ok(_) => panic!("page-27 read-ahead edit unexpectedly admitted"),
    }
    note_refusal("page-threshold-read-ahead");
    assert!(
        same_nonmain(&changed27, &record_files(&run27)),
        "page-27 read-ahead refusal changed durable outputs"
    );
    continue_exact(
        owner27,
        &expected_original,
        &terminal_original,
        "owner after page-27 read-ahead refusal",
        27,
    );
    let _ = std::fs::remove_dir_all(&root);
}
