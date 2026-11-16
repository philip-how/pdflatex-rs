//! Focused proofs for private progressive paused-owner continuation.
//!
//! The feature keeps one original compile alive across successive shipped-page
//! targets.  These tests reuse the retained 02010/hyperref fixtures and the
//! existing snapshot/edit helpers; they add no production route, marker
//! surgery or relaxed guard.

use std::path::{Path, PathBuf};

use super::page_threshold_tests::{
    case_a_edit, case_b_edit, clean_map, commit_exact, continue_exact, end_insert_offset,
    expect_pause, heavy, plain_session, tracked_session, write_source,
};
use super::snapshot::{
    RunUntil, SessionSnapshot, ShippedPageTarget, SnapshotBoundary, SnapshotContinueError,
    SnapshotError, SnapshotTargetError,
};
use super::snapshot_tests::*;
use super::*;

use crate::eqtb::EVERY_JOB_LOC;
use crate::ids::TokenList;
use crate::token::Token;

const EVERYJOB_MARKER: &str = "LRS-PROGRESSIVE-EVERYJOB-ONCE";
const PENDING_MARKER: &str = "LRS-PROGRESSIVE-PENDING-ONCE";
const SECOND_MARKER: &str = "LRS-PROGRESSIVE-SECOND-ONCE";
const THIRD_MARKER: &str = "LRS-PROGRESSIVE-THIRD-ONCE";

fn progressive_evidence_root() -> Option<PathBuf> {
    std::env::var_os("LRS_PROGRESSIVE_OUT").map(PathBuf::from)
}

fn record_progressive(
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

fn count_marker(haystack: &[u8], needle: &str) -> usize {
    haystack
        .windows(needle.len())
        .filter(|window| *window == needle.as_bytes())
        .count()
}

fn artifact<'a>(files: &'a [(String, Vec<u8>)], suffix: &str) -> &'a [u8] {
    &files
        .iter()
        .find(|(name, _)| name.ends_with(suffix))
        .unwrap_or_else(|| panic!("missing artifact ending in {suffix}"))
        .1
}

/// Append a genuine `\message{...}` to the loaded format's `\everyjob` list.
/// The message runs only when the pause-capable entry point inserts the list.
fn inject_everyjob_message(attempt: &mut CompileAttempt, text: &str) {
    let message = attempt
        .vm()
        .eqtb
        .lookup(b"message")
        .expect("message primitive");
    let mut tokens = attempt
        .vm()
        .eqtb
        .toks_par(EVERY_JOB_LOC)
        .as_slice()
        .to_vec();
    tokens.push(Token::cs(message));
    tokens.push(Token::left_brace());
    tokens.extend(text.bytes().map(Token::other));
    tokens.push(Token::right_brace());
    attempt
        .vm_mut()
        .eqtb
        .assign_toks_par(EVERY_JOB_LOC, TokenList::new(tokens), true);
}

fn pending_cs_name(vm: &crate::Vm) -> Option<String> {
    vm.cur_tok
        .cs_id()
        .and_then(|cs| vm.eqtb.name(cs))
        .map(|name| String::from_utf8_lossy(name).into_owned())
}

/// Restore the pass-2 template without replacing inodes: the snapshot's
/// dependency baseline records aux/out inode, nlink and mtime.  Existing
/// template files are overwritten in place and their times restored; files a
/// publication created (PDF/log/extra outputs) are removed.
fn reset_run(template: &Path, run: &Path) {
    fn collect(dir: &Path, root: &Path, run: &Path, out: &mut Vec<PathBuf>) {
        let mut entries: Vec<_> = std::fs::read_dir(dir)
            .expect("read template")
            .map(|entry| entry.expect("template entry"))
            .collect();
        entries.sort_by_key(|entry| entry.file_name());
        for entry in entries {
            let path = entry.path();
            let rel = path
                .strip_prefix(root)
                .expect("under template")
                .to_path_buf();
            if entry.file_type().expect("template type").is_dir() {
                std::fs::create_dir_all(run.join(&rel)).expect("restore dir");
                collect(&path, root, run, out);
            } else {
                out.push(rel);
            }
        }
    }
    fn remove_extra(dir: &Path, run: &Path, expected: &[PathBuf]) {
        let mut entries: Vec<_> = std::fs::read_dir(dir)
            .expect("read run")
            .map(|entry| entry.expect("run entry"))
            .collect();
        entries.sort_by_key(|entry| entry.file_name());
        for entry in entries {
            let path = entry.path();
            let rel = path.strip_prefix(run).expect("under run").to_path_buf();
            if entry.file_type().expect("run type").is_dir() {
                remove_extra(&path, run, expected);
                if std::fs::read_dir(&path)
                    .map(|mut rest| rest.next().is_none())
                    .unwrap_or(false)
                {
                    let _ = std::fs::remove_dir(&path);
                }
            } else if !expected.contains(&rel) {
                std::fs::remove_file(&path).expect("remove published extra");
            }
        }
    }

    let mut files = Vec::new();
    collect(template, template, run, &mut files);
    for rel in &files {
        copy_file_preserving(&template.join(rel), &run.join(rel));
    }
    remove_extra(run, run, &files);
}

fn expect_continue_pause(
    attempt: &mut CompileAttempt,
    target: i32,
) -> (AttemptStatus, SnapshotBoundary) {
    let boundary = SnapshotBoundary::after_shipped_pages(target).expect("positive target");
    let status = match attempt
        .try_continue_until(ShippedPageTarget::new(target).expect("positive target"))
        .expect("continue until target")
    {
        RunUntil::Paused(status) => status,
        RunUntil::Finished(status) => {
            panic!("target {target} finished before pausing: {status:?}")
        }
    };
    assert_eq!(attempt.phase(), AttemptPhase::Paused);
    assert_eq!(attempt.status(), status);
    assert_eq!(attempt.paused_at, Some(boundary));
    assert!(
        status.pages >= target,
        "target {target} paused below target: {}",
        status.pages
    );
    assert_eq!(attempt.vm().total_pages, status.pages);
    (status, boundary)
}

fn assert_snapshot_state(
    snapshot: &SessionSnapshot,
    boundary: SnapshotBoundary,
    pages: i32,
    fingerprint: &str,
    context: &str,
) {
    assert_eq!(snapshot.boundary(), boundary, "{context}: boundary");
    assert_eq!(
        snapshot.captured_vm().total_pages,
        pages,
        "{context}: captured pages"
    );
    assert_eq!(
        snapshot.fingerprint(),
        fingerprint,
        "{context}: fingerprint"
    );
}

/// The explicit plain probe: LaTeX redefines `\shipout` as an L3 wrapper, so
/// the token actually pending at the page-one pause is an internal `let`
/// control sequence, not the source marker that follows.  Command tracing, a
/// recoverable undefined control sequence and a real injected `\everyjob`
/// marker make dispatch-once and safe continuation observable against a clean
/// uninterrupted run without claiming a direct marker-token identity.
#[test]
fn progressive_pause_plain_dispatch_once_tracing_and_error_recovery() {
    if format_path().is_none() {
        eprintln!("skipping plain progressive control: no genuine format");
        return;
    }
    let root = scratch("progressive-plain");
    let source = b"\\documentclass{article}\\begin{document}\n\
\\tracingcommands=1\n\
\\font\\lrsrm=cmr10\n\
\\shipout\\vbox{\\hbox{\\lrsrm LRS-PAGE-ONE}}\n\
\\message{LRS-PROGRESSIVE-PENDING-ONCE}\n\
\\message{LRS-PROGRESSIVE-AFTER-PENDING}\n\
\\lrsundefinedcommand\n\
\\message{LRS-PROGRESSIVE-AFTER-ERROR}\n\
\\shipout\\vbox{\\hbox{\\lrsrm LRS-PAGE-TWO}}\n\
\\message{LRS-PROGRESSIVE-SECOND-ONCE}\n\
\\shipout\\vbox{\\hbox{\\lrsrm LRS-PAGE-THREE}}\n\
\\message{LRS-PROGRESSIVE-THIRD-ONCE}\n\
\\end{document}\n";

    let clean_dir = root.join("clean");
    std::fs::create_dir_all(&clean_dir).expect("clean dir");
    write_source(&clean_dir, source);
    let clean_session = plain_session(&clean_dir);
    let mut clean = start(&clean_session, "main.tex", "main");
    inject_everyjob_message(&mut clean, EVERYJOB_MARKER);
    let clean_status = clean.try_run().expect("uninterrupted run");
    let clean_files = artifacts(&mut clean);
    let clean_terminal = terminal(&clean);
    assert!(clean_files.iter().any(|(name, _)| name.ends_with(".log")));

    let run = root.join("run");
    std::fs::create_dir_all(&run).expect("run dir");
    write_source(&run, source);
    let session = plain_session(&run);
    let mut owner = start(&session, "main.tex", "main");
    inject_everyjob_message(&mut owner, EVERYJOB_MARKER);
    let first = SnapshotBoundary::AfterShippedPages(ShippedPageTarget::new(1).unwrap());
    let (status1, _snapshot1) = expect_pause(&mut owner, first);
    assert_eq!(status1.pages, 1);
    // LaTeX redefines \shipout as an L3 wrapper, so the token actually
    // pending at this boundary is an internal control sequence (observed as
    // `let`), not the following source marker.  The marker is still emitted
    // once after that pending token is dispatched; the exact trace/log
    // equality against the uninterrupted run below is the dispatch-once
    // check.  Do not claim a direct marker-token identity here.
    let pending_one = pending_cs_name(owner.vm());
    assert!(
        pending_one.is_some(),
        "pending token is not a control sequence"
    );

    let (status2, second) = expect_continue_pause(&mut owner, 2);
    assert_eq!(status2.pages, 2);
    assert_eq!(
        second,
        SnapshotBoundary::AfterShippedPages(ShippedPageTarget::new(2).unwrap())
    );
    let pending_two = pending_cs_name(owner.vm());
    assert!(
        pending_two.is_some(),
        "page-two pending token is not a control sequence"
    );
    eprintln!("PROGRESSIVE plain pending page1={pending_one:?} page2={pending_two:?}");

    let final_status = owner.try_continue().expect("finish after second pause");
    assert_eq!(final_status, clean_status, "paused vs uninterrupted status");
    assert_eq!(owner.phase(), AttemptPhase::Finished);
    assert!(owner.paused_at.is_none());
    assert_same_artifacts(&clean_files, &artifacts(&mut owner), "progressive plain");
    assert_eq!(
        terminal(&owner),
        clean_terminal,
        "progressive plain terminal"
    );

    let log = artifact(&clean_files, ".log");
    assert_eq!(count_marker(log, EVERYJOB_MARKER), 1, "Everyjob marker");
    assert_eq!(count_marker(log, PENDING_MARKER), 1, "pending marker");
    assert_eq!(count_marker(log, SECOND_MARKER), 1, "second marker");
    assert_eq!(count_marker(log, THIRD_MARKER), 1, "third marker");
    assert_eq!(
        count_marker(log, "Undefined control sequence"),
        1,
        "recoverable error"
    );
    assert!(
        log.windows(b"\\lrsundefinedcommand".len())
            .any(|window| window == b"\\lrsundefinedcommand"),
        "trace does not mention the error token"
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn progressive_pause_refuses_nonlater_nonpaused_and_keeps_owner_usable() {
    if format_path().is_none() {
        eprintln!("skipping non-later refusals: format missing");
        return;
    }
    assert_eq!(
        ShippedPageTarget::new(0),
        Err(SnapshotTargetError::NonPositive(0))
    );
    assert_eq!(
        ShippedPageTarget::new(-3),
        Err(SnapshotTargetError::NonPositive(-3))
    );
    assert_eq!(
        ShippedPageTarget::new(i32::MIN),
        Err(SnapshotTargetError::NonPositive(i32::MIN))
    );

    let root = scratch("progressive-refusals");
    let template = prepare_plain(&root);
    let run = root.join("run");
    copy_tree_preserving(&template, &run);
    let baseline = record_files(&run);
    let expected_root = scratch("progressive-refusals-oracle");
    let expected_dir = expected_root.join("run");
    copy_tree_preserving(&template, &expected_dir);
    let (expected, expected_terminal) = clean_run(&expected_dir, "main.tex", "main");

    let session = plain_session(&run);
    let mut prepared = start(&session, "main.tex", "main");
    assert_eq!(prepared.phase(), AttemptPhase::Prepared);
    assert_eq!(
        prepared.try_continue_until(ShippedPageTarget::new(2).unwrap()),
        Err(SnapshotContinueError::NotPaused)
    );
    assert_eq!(prepared.phase(), AttemptPhase::Prepared);
    assert!(prepared.paused_at.is_none());
    assert_eq!(baseline, record_files(&run));

    let boundary1 = SnapshotBoundary::after_shipped_pages(1).expect("positive");
    let (status1, _snapshot1) = expect_pause(&mut prepared, boundary1);
    assert_eq!(status1.pages, 1);
    prepared.vm_mut().loaded_checkpoint_tracking = crate::LoadedCheckpointTracking::Enabled;
    assert!(matches!(
        prepared.snapshot(),
        Err(SnapshotError::Unsupported(reason)) if reason.contains("checkpoint")
    ));
    prepared.vm_mut().loaded_checkpoint_tracking = crate::LoadedCheckpointTracking::Disabled;
    let snapshot = prepared.snapshot().expect("retry capture");
    let snapshot_fingerprint = snapshot.fingerprint();

    let (status2, boundary2) = expect_continue_pause(&mut prepared, 2);
    assert_eq!(status2.pages, 2);
    assert_eq!(boundary2, SnapshotBoundary::after_shipped_pages(2).unwrap());
    assert_eq!(snapshot.fingerprint(), snapshot_fingerprint);

    let pending_before = prepared.vm().cur_tok;
    let cursor_before = prepared.vm().cur_input().loc;
    let run_time_before = prepared.run_time;
    let artifacts_before = artifacts(&mut prepared);
    let baseline_before_refusals = record_files(&run);
    for target in [2_i32, 1] {
        assert_eq!(
            prepared.try_continue_until(ShippedPageTarget::new(target).unwrap()),
            Err(SnapshotContinueError::NotLater {
                requested: target,
                actual: 2,
            }),
            "target {target}"
        );
        assert_eq!(prepared.phase(), AttemptPhase::Paused);
        assert_eq!(prepared.paused_at, Some(boundary2));
        assert_eq!(prepared.status(), status2);
        assert_eq!(prepared.run_time, run_time_before);
        assert_eq!(prepared.vm().cur_tok, pending_before);
        assert_eq!(prepared.vm().cur_input().loc, cursor_before);
        assert_eq!(prepared.vm().total_pages, 2);
    }
    assert_eq!(
        artifacts_before,
        artifacts(&mut prepared),
        "refused target changed pending artifacts"
    );
    assert_eq!(
        baseline_before_refusals,
        record_files(&run),
        "refused target changed durable files"
    );
    note_refusal("progressive-equal-or-backward-target");

    let _ = prepared
        .try_continue()
        .expect("old continue after refusals");
    assert_eq!(prepared.status().pages, 2);
    assert_same_artifacts(&expected, &artifacts(&mut prepared), "owner after refusals");
    assert_eq!(terminal(&prepared), expected_terminal);
    assert_eq!(
        baseline,
        record_files(&run),
        "owner continuation wrote durables"
    );
    assert_eq!(prepared.phase(), AttemptPhase::Finished);
    let artifacts_after = artifacts(&mut prepared);
    assert_eq!(
        prepared.try_continue_until(ShippedPageTarget::new(3).unwrap()),
        Err(SnapshotContinueError::NotPaused)
    );
    assert_eq!(prepared.phase(), AttemptPhase::Finished);
    assert_eq!(artifacts_after, artifacts(&mut prepared));
    note_refusal("progressive-nonpaused-finished");
    commit_exact(prepared, &expected, "progressive refusal owner commit", 2);

    let _ = std::fs::remove_dir_all(&root);
    let _ = std::fs::remove_dir_all(&expected_root);
}

#[test]
fn progressive_pause_beyond_end_finishes_without_phantom_pause() {
    if format_path().is_none() {
        eprintln!("skipping progressive beyond-end: format missing");
        return;
    }
    let root = scratch("progressive-beyond");
    let template = prepare_plain(&root);
    let (expected, expected_terminal) = clean_map(&template, "progressive-beyond-clean", None);
    let run = root.join("run");
    copy_tree_preserving(&template, &run);
    let before = record_files(&run);
    let session = plain_session(&run);
    let mut owner = start(&session, "main.tex", "main");
    let boundary1 = SnapshotBoundary::after_shipped_pages(1).expect("positive");
    let (status1, _snapshot) = expect_pause(&mut owner, boundary1);
    assert_eq!(status1.pages, 1);

    let status = match owner
        .try_continue_until(ShippedPageTarget::new(9).expect("positive"))
        .expect("continue beyond end")
    {
        RunUntil::Finished(status) => status,
        RunUntil::Paused(status) => panic!("phantom pause beyond end: {status:?}"),
    };
    assert_eq!(status.pages, 2, "actual final pages");
    assert_eq!(owner.phase(), AttemptPhase::Finished);
    assert!(owner.paused_at.is_none());
    assert!(matches!(owner.snapshot(), Err(SnapshotError::NotPaused)));
    assert_eq!(owner.try_continue(), Err(AttemptError::NotPaused));
    assert_same_artifacts(&expected, &artifacts(&mut owner), "beyond-end finished");
    assert_eq!(terminal(&owner), expected_terminal);
    assert_eq!(
        before,
        record_files(&run),
        "finished progression wrote durables"
    );
    commit_exact(owner, &expected, "beyond-end progressive commit", 2);
    note_refusal("progressive-beyond-end");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn progressive_pause_02010_owner_sequence_two_snapshots_and_publications() {
    if !heavy("02010 progressive sequence proof") {
        return;
    }
    let root = scratch("progressive-02010");
    let template = prepare_case_b(&root);
    let original = std::fs::read(template.join("main.tex")).expect("02010 source");
    let edit1 = case_b_edit(false);
    let edit2 = case_b_edit(true);
    let edit_offset = end_insert_offset(&original);
    assert_eq!(&edit1[..edit_offset], &original[..edit_offset]);
    assert_eq!(&edit2[..edit_offset], &original[..edit_offset]);
    let (expected_original, terminal_original) =
        clean_map(&template, "progressive-02010-original", None);
    let (expected1, terminal1) = clean_map(&template, "progressive-02010-edit1", Some(&edit1));
    let (expected2, terminal2) = clean_map(&template, "progressive-02010-edit2", Some(&edit2));
    assert_pdf_contract(&expected_original, 27, 0, false);
    assert_pdf_contract(&expected1, 27, 0, false);
    assert_pdf_contract(&expected2, 27, 0, false);
    let evidence = progressive_evidence_root();

    let run = root.join("run");
    copy_tree_preserving(&template, &run);
    let baseline = record_files(&run);
    let session = tracked_session(&format_path().expect("format"), &run);
    let mut owner = start(&session, "main.tex", "main");

    // Exactly two paginated snapshots are manually retained in this sequence.
    let boundary1 = SnapshotBoundary::after_shipped_pages(1).expect("positive");
    let (status1, early) = expect_pause(&mut owner, boundary1);
    assert_eq!(status1.pages, 1);
    let early_fingerprint = early.fingerprint();
    let (source, prefix) = match &early.edit_baseline {
        EditSnapshotBaseline::Available { source, prefix } => (source, prefix),
        EditSnapshotBaseline::Unavailable(reason) => {
            panic!("page-one edit unavailable: {reason:?}")
        }
    };
    assert_eq!(source.raw_len as usize, original.len());
    assert_eq!(source.raw_sha256, crate::checkpoint::sha256(&original));
    assert!(prefix.raw_prefix_len as usize <= edit_offset);
    assert!(prefix.next_line < source.line_count);

    let (status10, boundary10) = expect_continue_pause(&mut owner, 10);
    assert_eq!(status10.pages, 10);
    assert_eq!(
        boundary10,
        SnapshotBoundary::after_shipped_pages(10).unwrap()
    );
    assert_snapshot_state(
        &early,
        boundary1,
        1,
        &early_fingerprint,
        "early snapshot after owner reached 10",
    );
    let later = owner.snapshot().expect("capture later snapshot");
    assert_eq!(later.boundary(), boundary10);
    assert_eq!(later.captured_vm().total_pages, 10);
    let later_fingerprint = later.fingerprint();
    let (later_source, later_prefix) = match &later.edit_baseline {
        EditSnapshotBaseline::Available { source, prefix } => (source, prefix),
        EditSnapshotBaseline::Unavailable(reason) => {
            panic!("page-ten edit unavailable: {reason:?}")
        }
    };
    assert_eq!(later_source.raw_sha256, source.raw_sha256);
    assert!(later_prefix.raw_prefix_len as usize <= edit_offset);
    assert!(later_prefix.next_line < later_source.line_count);

    let (status20, _) = expect_continue_pause(&mut owner, 20);
    assert_eq!(status20.pages, 20);
    assert_snapshot_state(
        &early,
        boundary1,
        1,
        &early_fingerprint,
        "early snapshot after owner reached 20",
    );
    assert_snapshot_state(
        &later,
        boundary10,
        10,
        &later_fingerprint,
        "later snapshot after owner reached 20",
    );
    let (status25, _) = expect_continue_pause(&mut owner, 25);
    assert_eq!(status25.pages, 25);
    assert_snapshot_state(
        &early,
        boundary1,
        1,
        &early_fingerprint,
        "early snapshot after owner reached 25",
    );
    assert_snapshot_state(
        &later,
        boundary10,
        10,
        &later_fingerprint,
        "later snapshot after owner reached 25",
    );

    let final_status = owner.try_continue().expect("finish original progression");
    assert_eq!(final_status.pages, 27);
    assert_eq!(owner.phase(), AttemptPhase::Finished);
    assert!(owner.paused_at.is_none());
    assert_same_artifacts(
        &expected_original,
        &artifacts(&mut owner),
        "original progressive owner",
    );
    assert_eq!(terminal(&owner), terminal_original);
    assert_eq!(
        baseline,
        record_files(&run),
        "uncommitted progression wrote durables"
    );
    assert_snapshot_state(
        &early,
        boundary1,
        1,
        &early_fingerprint,
        "early snapshot after owner finished",
    );
    assert_snapshot_state(
        &later,
        boundary10,
        10,
        &later_fingerprint,
        "later snapshot after owner finished",
    );
    record_progressive(
        evidence.as_deref(),
        "progressive-02010-sequence",
        boundary1,
        "expected-original",
        &expected_original,
        &terminal_original,
    );
    let owner_files = artifacts(&mut owner);
    let owner_terminal = terminal(&owner);
    record_progressive(
        evidence.as_deref(),
        "progressive-02010-sequence",
        boundary1,
        "owner-original",
        &owner_files,
        &owner_terminal,
    );
    commit_exact(
        owner,
        &expected_original,
        "original progressive owner commit",
        27,
    );

    // Restore the immutable pass-2 baseline before each branch publication so
    // no branch sees the previous branch's durable aux/out (no pass-2→pass-3
    // drift).  The snapshots continue to own their captured pass state.
    reset_run(&template, &run);
    assert_eq!(
        baseline,
        record_files(&run),
        "restored baseline before branch 1"
    );

    // Older snapshot: page-one checkpoint with the edit still far in the
    // unread suffix.
    write_source(&run, &edit1);
    let admission = early
        .admit_main_suffix_edit(&session, EditedInput::Disk)
        .expect("older snapshot admission");
    let mut older_branch = early
        .instantiate_edited(admission)
        .expect("older snapshot branch");
    assert_eq!(older_branch.status().pages, 1);
    older_branch.try_continue().expect("older branch continue");
    assert_eq!(older_branch.status().pages, 27);
    let older_files = artifacts(&mut older_branch);
    assert_same_artifacts(&expected1, &older_files, "older snapshot edit 1");
    let older_terminal = terminal(&older_branch);
    assert_eq!(older_terminal, terminal1, "older snapshot terminal");
    record_progressive(
        evidence.as_deref(),
        "progressive-02010-branch",
        boundary1,
        "expected-edit1",
        &expected1,
        &terminal1,
    );
    record_progressive(
        evidence.as_deref(),
        "progressive-02010-branch",
        boundary1,
        "older-branch-edit1",
        &older_files,
        &older_terminal,
    );
    commit_exact(older_branch, &expected1, "older snapshot edit 1 commit", 27);
    reset_run(&template, &run);
    assert_eq!(
        baseline,
        record_files(&run),
        "restored baseline after branch 1"
    );
    assert_snapshot_state(
        &early,
        boundary1,
        1,
        &early_fingerprint,
        "early snapshot after branch 1",
    );

    // Two distinct edits published from the immutable later snapshot.
    for (label, edit, expected, expected_terminal) in [
        ("later-edit1", &edit1, &expected1, &terminal1),
        ("later-edit2", &edit2, &expected2, &terminal2),
    ] {
        write_source(&run, edit);
        let admission = later
            .admit_main_suffix_edit(&session, EditedInput::Disk)
            .unwrap_or_else(|error| panic!("{label}: admission failed: {error}"));
        let mut branch = later
            .instantiate_edited(admission)
            .expect("later snapshot branch");
        assert_eq!(branch.status().pages, 10);
        branch.try_continue().expect("later branch continue");
        assert_eq!(branch.status().pages, 27);
        let files = artifacts(&mut branch);
        assert_same_artifacts(expected, &files, label);
        let terminal_bytes = terminal(&branch);
        assert_eq!(&terminal_bytes, expected_terminal, "{label}: terminal");
        record_progressive(
            evidence.as_deref(),
            "progressive-02010-branch",
            boundary10,
            &format!("expected-{label}"),
            expected,
            expected_terminal,
        );
        record_progressive(
            evidence.as_deref(),
            "progressive-02010-branch",
            boundary10,
            &format!("branch-{label}"),
            &files,
            &terminal_bytes,
        );
        commit_exact(branch, expected, &format!("{label} commit"), 27);
        reset_run(&template, &run);
        assert_eq!(
            baseline,
            record_files(&run),
            "{label}: restored baseline before next publication"
        );
        assert_snapshot_state(
            &later,
            boundary10,
            10,
            &later_fingerprint,
            &format!("later snapshot after {label}"),
        );
    }
    assert_snapshot_state(
        &early,
        boundary1,
        1,
        &early_fingerprint,
        "early snapshot after later publications",
    );
    let _ = std::fs::remove_dir_all(&root);
}

fn assert_imported_form(files: &[(String, Vec<u8>)], context: &str) {
    let (_, pdf_bytes) = files
        .iter()
        .find(|(name, _)| name.ends_with(".pdf"))
        .unwrap_or_else(|| panic!("{context}: PDF artifact"));
    let pdf_text = String::from_utf8_lossy(pdf_bytes);
    assert!(
        pdf_text.contains("PTEX.FileName") && pdf_text.contains("imported.pdf"),
        "{context}: imported PDF form filename missing"
    );
    let doc = lopdf::Document::load_mem(pdf_bytes).expect("parse hyperref PDF");
    assert!(
        doc.objects.values().any(|object| matches!(
            object,
            lopdf::Object::Stream(stream)
                if stream
                    .dict
                    .get(b"Subtype")
                    .and_then(lopdf::Object::as_name)
                    .is_ok_and(|name| name == b"Form")
        )),
        "{context}: imported PDF Form XObject missing"
    );
}

#[test]
fn progressive_pause_hyperref_pass2_images_import_control() {
    if !heavy("hyperref progressive control") {
        return;
    }
    let root = scratch("progressive-hyperref");
    let template = prepare_case_a(&root);
    let original = std::fs::read(template.join("main.tex")).expect("case A source");
    let edited = case_a_edit();
    let marker = b"Stable paragraph text ends the original run.";
    let edit_offset = original
        .windows(marker.len())
        .position(|window| window == marker)
        .expect("case A marker");
    let (expected_original, terminal_original) =
        clean_map(&template, "progressive-hyperref-original", None);
    let (expected_edited, terminal_edited) =
        clean_map(&template, "progressive-hyperref-edited", Some(&edited));
    let evidence = progressive_evidence_root();

    let run = root.join("run");
    copy_tree_preserving(&template, &run);
    let baseline = record_files(&run);
    let session = tracked_session(&format_path().expect("format"), &run);
    let mut owner = start(&session, "main.tex", "main");
    let boundary1 = SnapshotBoundary::after_shipped_pages(1).expect("positive");
    let (status1, snapshot) = expect_pause(&mut owner, boundary1);
    assert_eq!(status1.pages, 1);
    let (source, prefix) = match &snapshot.edit_baseline {
        EditSnapshotBaseline::Available { source, prefix } => (source, prefix),
        EditSnapshotBaseline::Unavailable(reason) => {
            panic!("hyperref page-one edit unavailable: {reason:?}")
        }
    };
    assert_eq!(source.raw_sha256, crate::checkpoint::sha256(&original));
    assert!((prefix.raw_prefix_len as usize) <= edit_offset);
    assert!(
        snapshot.captured_vm().pdf_imports.open_count() >= 1,
        "imported PDF is not open at page one"
    );

    let boundary2 = SnapshotBoundary::after_shipped_pages(2).expect("positive");
    let progressive_finished = match owner
        .try_continue_until(ShippedPageTarget::new(2).expect("positive"))
        .expect("hyperref progressive continuation")
    {
        RunUntil::Paused(status) => {
            assert_eq!(owner.phase(), AttemptPhase::Paused);
            assert_eq!(owner.paused_at, Some(boundary2));
            assert!(status.pages >= 2);
            assert_eq!(owner.status(), status);
            owner
                .try_continue()
                .expect("hyperref finish after page two");
            false
        }
        RunUntil::Finished(status) => {
            assert_eq!(owner.phase(), AttemptPhase::Finished);
            assert!(owner.paused_at.is_none());
            assert_eq!(status.pages, 2);
            true
        }
    };
    assert_eq!(owner.status().pages, 2);
    assert_same_artifacts(
        &expected_original,
        &artifacts(&mut owner),
        "hyperref progressive original",
    );
    assert_eq!(terminal(&owner), terminal_original);
    eprintln!(
        "PROGRESSIVE hyperref actual_page_one={} page_two={} finished_before_pause={}",
        status1.pages,
        owner.status().pages,
        progressive_finished
    );
    assert_eq!(
        baseline,
        record_files(&run),
        "hyperref progression wrote durables"
    );
    record_progressive(
        evidence.as_deref(),
        "progressive-hyperref",
        boundary1,
        "expected-original",
        &expected_original,
        &terminal_original,
    );
    let owner_files = artifacts(&mut owner);
    let owner_terminal = terminal(&owner);
    record_progressive(
        evidence.as_deref(),
        "progressive-hyperref",
        boundary1,
        "owner-original",
        &owner_files,
        &owner_terminal,
    );
    commit_exact(
        owner,
        &expected_original,
        "hyperref progressive owner commit",
        2,
    );

    reset_run(&template, &run);
    assert_eq!(baseline, record_files(&run), "hyperref baseline restored");
    write_source(&run, &edited);
    let admission = snapshot
        .admit_main_suffix_edit(&session, EditedInput::Disk)
        .expect("hyperref admission");
    let mut branch = snapshot
        .instantiate_edited(admission)
        .expect("hyperref edited branch");
    branch
        .try_continue()
        .expect("hyperref edited branch continue");
    assert_eq!(branch.status().pages, 2);
    let files = artifacts(&mut branch);
    assert_same_artifacts(&expected_edited, &files, "hyperref progressive edited");
    let terminal_bytes = terminal(&branch);
    assert_eq!(terminal_bytes, terminal_edited, "hyperref terminal");
    assert_pdf_contract(&files, 2, 2, true);
    assert_imported_form(&files, "hyperref progressive edited");
    record_progressive(
        evidence.as_deref(),
        "progressive-hyperref",
        boundary1,
        "expected-edited",
        &expected_edited,
        &terminal_edited,
    );
    record_progressive(
        evidence.as_deref(),
        "progressive-hyperref",
        boundary1,
        "branch-edited",
        &files,
        &terminal_bytes,
    );
    commit_exact(branch, &expected_edited, "hyperref edited commit", 2);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn progressive_pause_later_refusals_preserve_owner_and_durables() {
    if !heavy("02010 progressive refusal proof") {
        return;
    }
    let root = scratch("progressive-02010-refusals");
    let template = prepare_case_b(&root);
    let edit1 = case_b_edit(false);
    let (expected_original, terminal_original) =
        clean_map(&template, "progressive-refusal-original", None);

    let run = root.join("run");
    copy_tree_preserving(&template, &run);
    let baseline = record_files(&run);
    let session = tracked_session(&format_path().expect("format"), &run);
    let mut owner = start(&session, "main.tex", "main");
    let boundary1 = SnapshotBoundary::after_shipped_pages(1).expect("positive");
    let (status1, _early) = expect_pause(&mut owner, boundary1);
    assert_eq!(status1.pages, 1);
    let (status10, boundary10) = expect_continue_pause(&mut owner, 10);
    assert_eq!(status10.pages, 10);
    let snapshot = owner.snapshot().expect("later refusal snapshot");

    // (a) Changed consumed prefix refuses at admission before mutation.
    let mut changed_prefix = edit1.clone();
    changed_prefix[0] = b'X';
    write_source(&run, &changed_prefix);
    let changed = record_files(&run);
    match snapshot.admit_main_suffix_edit(&session, EditedInput::Disk) {
        Err(EditAdmissionError::PrefixOrBufferedLineChanged) => {}
        Err(error) => panic!("changed prefix refused for the wrong reason: {error:?}"),
        Ok(_) => panic!("changed prefix unexpectedly admitted"),
    }
    note_refusal("progressive-changed-prefix");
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

    // (b) Cached aux changed after admission poisons commit before publish.
    write_source(&run, &edit1);
    let admission = snapshot
        .admit_main_suffix_edit(&session, EditedInput::Disk)
        .expect("later refusal admission");
    let mut branch = snapshot
        .instantiate_edited(admission)
        .expect("later refusal branch");
    let aux_path = run.join("main.aux");
    let aux_before = std::fs::read(&aux_path).expect("aux");
    let mut aux_changed = aux_before;
    aux_changed.extend_from_slice(b"\n");
    std::fs::write(&aux_path, &aux_changed).expect("change cached aux");
    let mutated = record_files(&run);
    assert_ne!(baseline, mutated, "aux mutation not observed");
    branch.try_continue().expect("refusal branch continuation");
    assert_eq!(branch.status().pages, 27);
    assert!(
        matches!(branch.commit(), Err(CommitError::EditEpochChanged { .. })),
        "changed cached aux did not poison commit"
    );
    note_refusal("progressive-changed-cached-aux");
    assert_eq!(
        mutated,
        record_files(&run),
        "refused commit published or rewrote durable files"
    );
    copy_file_preserving(&template.join("main.aux"), &aux_path);
    copy_file_preserving(&template.join("main.tex"), &run.join("main.tex"));
    assert_eq!(baseline, record_files(&run), "restored refusal baseline");

    // The paused owner survives both refusals and still finishes exactly.
    let (owner_files, owner_terminal) = continue_exact(
        owner,
        &expected_original,
        &terminal_original,
        "owner after progressive refusals",
        27,
    );
    record_progressive(
        progressive_evidence_root().as_deref(),
        "progressive-02010-refusals",
        boundary10,
        "expected-original",
        &expected_original,
        &terminal_original,
    );
    record_progressive(
        progressive_evidence_root().as_deref(),
        "progressive-02010-refusals",
        boundary10,
        "owner-original",
        &owner_files,
        &owner_terminal,
    );
    let _ = std::fs::remove_dir_all(&root);
}
