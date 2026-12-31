//! Focused P0 publication-continuity tests.
//!
//! These cover the opt-in owner/request/head/Unknown state, exact own-write
//! receipt production against the real commit path, exact-delta application,
//! and explicit fail-closed behaviour.  They do not claim a positive edited
//! continuity flow; P0 has none.

use std::collections::BTreeMap;
use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use super::continuity::{DirectoryDelta, DirectoryEntryFacts, DirectoryIdentity};
use super::observation::{LocalBaselineCaps, LocalBaselineFingerprint};
use super::retention::{
    RetainOutcome, RetentionId, SelectionOutcome, SelectionFailureKind,
};
use super::snapshot::{RunUntil, SessionSnapshot, ShippedPageTarget, SnapshotBoundary};
use super::snapshot_tests::{
    artifacts, assert_same_artifacts, copy_tree_preserving, format_path, mtime_ns, scratch, start,
    terminal,
};
use super::*;

const SOURCE: &[u8] =
    b"\\documentclass{article}\n\\begin{document}\nContinuity fixture.\n\\end{document}\n";
const TWO_PAGE: &[u8] = b"\\documentclass{article}\n\\nofiles\n\\begin{document}\nFirst page text.\n\\newpage\nSecond page text.\n\\end{document}\n";
const P2_SEED: &[u8] =
    b"\\newcommand{\\continuityseed}{SEED-INPUT}\n\\typeout{CONTINUITY-SEED-READ}\n";
const P2_SOURCE: &[u8] = b"\\documentclass{article}\n\\nofiles\n\
\\newwrite\\continuityside\n\
\\immediate\\openout\\continuityside=\\jobname.side\n\
\\immediate\\write\\continuityside{PREFIX-SIDE}\n\
\\input{continuity-seed}\n\
\\typeout{CONTINUITY-PREFIX-ONCE}\n\
\\everyjob={\\typeout{CONTINUITY-EVERYJOB-REPLAY}}\n\
\\begin{document}\n\
First page text.\n\
\\newpage\n\
\\immediate\\write\\continuityside{EDITION-0-\\continuityseed}\n\
Second page text.\n\
\\end{document}\n";
const NORMAL_TWO_PAGE: &[u8] = b"\\documentclass{article}\n\\begin{document}\nFirst page text.\n\\newpage\nSecond page text.\n\\end{document}\n";
const STAT_SOURCE: &[u8] = b"\\documentclass{article}\n\\nofiles\n\
\\typeout{STAMP-MOD:\\pdffilemoddate{continuity-stamp.tex}}\n\
\\typeout{CONTINUITY-PREFIX-ONCE}\n\
\\begin{document}\n\
First page text.\n\
\\newpage\n\
Second page text.\n\
\\end{document}\n";
const ABSENCE_SOURCE: &[u8] = b"\\documentclass{article}\n\\nofiles\n\
\\newwrite\\continuityside\n\
\\IfFileExists{\\jobname.side}{\\typeout{SIDE-PRESENT}}{\\typeout{SIDE-ABSENT}}\n\
\\immediate\\openout\\continuityside=\\jobname.side\n\
\\immediate\\write\\continuityside{PREFIX-SIDE}\n\
\\typeout{CONTINUITY-PREFIX-ONCE}\n\
\\begin{document}\n\
First page text.\n\
\\newpage\n\
\\immediate\\write\\continuityside{EDITION-0}\n\
Second page text.\n\
\\end{document}\n";

fn cleanup(dir: &Path) {
    let _ = std::fs::remove_dir_all(dir);
}

fn multi_page_article(pages: usize) -> Vec<u8> {
    let mut source = b"\\documentclass{article}\n\\begin{document}\n".to_vec();
    for page in 1..=pages {
        source.extend_from_slice(format!("PAGE-{page:02} marker text.\n").as_bytes());
        if page != pages {
            source.extend_from_slice(b"\\newpage\n");
        }
    }
    source.extend_from_slice(b"\\end{document}\n");
    source
}

fn captured_prefix(snapshot: &SessionSnapshot) -> (u64, usize, u64) {
    match &snapshot.edit_baseline {
        EditSnapshotBaseline::Available { prefix, .. } => (
            prefix.raw_prefix_len,
            prefix.next_line,
            match &snapshot.continuity {
                Some(continuity) => continuity.capture_request_epoch,
                None => 0,
            },
        ),
        EditSnapshotBaseline::Unavailable(reason) => {
            panic!("retained snapshot has unavailable edit baseline: {reason:?}")
        }
    }
}

fn expected_selection(
    snapshots: &[(RetentionId, Arc<SessionSnapshot>)],
    edited: &[u8],
) -> RetentionId {
    let mut best: Option<(u64, usize, u64, &RetentionId)> = None;
    for (id, snapshot) in snapshots {
        let (prefix_len, next_line, _) = captured_prefix(snapshot);
        if edited.len() < prefix_len as usize {
            continue;
        }
        let prefix = match &snapshot.edit_baseline {
            EditSnapshotBaseline::Available { prefix, .. } => prefix,
            _ => unreachable!(),
        };
        if crate::checkpoint::sha256(&edited[..prefix_len as usize]) != prefix.raw_prefix_sha256 {
            continue;
        }
        let rank = (prefix_len, next_line, id.value());
        if best
            .as_ref()
            .map(|(len, line, value, _)| rank > (*len, *line, *value))
            .unwrap_or(true)
        {
            best = Some((prefix_len, next_line, id.value(), id));
        }
    }
    best.map(|(_, _, _, id)| id.clone())
        .expect("at least one captured prefix must be compatible")
}

fn retained_id(outcome: RetainOutcome) -> RetentionId {
    match outcome {
        RetainOutcome::Retained { id, evicted } => {
            assert!(evicted.is_none(), "unexpected eviction in capacity-4 proof");
            id
        }
        RetainOutcome::AlreadyRetained(_) => panic!("duplicate capture in fresh pool"),
    }
}

fn select(
    pool: &super::retention::SnapshotRetention,
    session: &Session,
    run: &super::snapshot::RunToken,
) -> (RetentionId, super::retention::SelectedCheckpoint) {
    match pool.select(session, run, EditedInput::Disk) {
        SelectionOutcome::Selected(selected) => (selected.id.clone(), selected),
        SelectionOutcome::NotSelected(failure) => panic!(
            "expected selection, got {:?} with {} candidate failures: {:?}",
            failure.kind,
            failure.candidates.len(),
            failure.candidates
        ),
    }
}

fn retain_one(
    pool: &mut super::retention::SnapshotRetention,
    session: &Session,
    snapshot: Arc<SessionSnapshot>,
    retained: &mut Vec<(RetentionId, Arc<SessionSnapshot>)>,
) -> RetentionId {
    let id = match pool.retain(session, Arc::clone(&snapshot)).expect("retain") {
        RetainOutcome::Retained { id, evicted } => {
            assert!(evicted.is_none(), "unexpected capacity eviction");
            id
        }
        RetainOutcome::AlreadyRetained(_) => panic!("duplicate capture"),
    };
    retained.push((id.clone(), snapshot));
    id
}

fn save_selection_evidence(
    label: &str,
    selected: &RetentionId,
    expected: &RetentionId,
    snapshot: &SessionSnapshot,
    head: Option<u64>,
) {
    let Some(root) = evidence_root() else {
        return;
    };
    let dir = root.join(label);
    std::fs::create_dir_all(&dir).expect("selection evidence dir");
    let (prefix_len, next_line, capture_epoch) = captured_prefix(snapshot);
    std::fs::write(
        dir.join("selection.txt"),
        format!(
            "selected_id={}\nexpected_id={}\nprefix_len={}\nnext_line={}\ncapture_epoch={}\ncontinuity_head={:?}\n",
            selected.value(),
            expected.value(),
            prefix_len,
            next_line,
            capture_epoch,
            head
        ),
    )
    .expect("selection evidence");
}

fn fixed_profile() -> SessionProfile {
    SessionProfile {
        clock: ClockProfile::Fixed {
            secs: 946_684_800,
            micros: 0,
        },
        observation: ObservationPolicy::Enabled,
        ..SessionProfile::default()
    }
}

fn continuity_profile() -> SessionProfile {
    SessionProfile {
        continuity: ContinuityPolicy::Enabled,
        ..fixed_profile()
    }
}

fn plain_profile() -> SessionProfile {
    SessionProfile {
        clock: ClockProfile::Fixed {
            secs: 946_684_800,
            micros: 0,
        },
        ..SessionProfile::default()
    }
}

fn field_sensitive_continuity_profile() -> SessionProfile {
    SessionProfile {
        continuity: ContinuityPolicy::Enabled,
        observation: ObservationPolicy::FieldSensitive,
        ..plain_profile()
    }
}

fn open_field_sensitive_continuity(dir: &Path) -> Session {
    Session::new(
        &PathBuf::from(format_path().expect("format")),
        dir,
        field_sensitive_continuity_profile(),
    )
    .expect("field-sensitive continuity session")
}

fn open_continuity(dir: &Path) -> Session {
    Session::new(
        &PathBuf::from(format_path().expect("format")),
        dir,
        continuity_profile(),
    )
    .expect("continuity session")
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

fn test_key(dir: &Path, job: &str) -> DocumentJobKey {
    DocumentJobKey::new(
        dir.to_path_buf(),
        dir.to_path_buf(),
        dir.join("main.tex"),
        true,
        job.into(),
    )
}

fn write_main(dir: &Path) {
    std::fs::write(dir.join("main.tex"), SOURCE).expect("main source");
}

fn seeded_two_page_run(root: &Path) -> PathBuf {
    seeded_run(root, TWO_PAGE)
}

fn seeded_run(root: &Path, source: &[u8]) -> PathBuf {
    let baseline = root.join("baseline");
    std::fs::create_dir_all(&baseline).expect("baseline");
    std::fs::write(baseline.join("main.tex"), source).expect("source");
    let session = Session::new(
        &PathBuf::from(format_path().expect("format")),
        &baseline,
        plain_profile(),
    )
    .expect("seed session");
    let mut seed = session.start(disk_request()).expect("seed start");
    seed.try_run().expect("seed run");
    seed.commit().expect("seed commit");
    let run = root.join("run");
    copy_tree_preserving(&baseline, &run);
    run
}

fn tamper_same_size_inode(path: &Path) {
    use std::io::Write;
    let len = std::fs::metadata(path).expect("tamper metadata").len();
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .open(path)
        .expect("tamper open");
    file.write_all(&vec![b'X'; len as usize])
        .expect("tamper write");
    file.flush().expect("tamper flush");
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct InventoryEntry {
    rel: String,
    len: u64,
    mtime_ns: i128,
    ino: u64,
    nlink: u64,
    sha256: [u8; 32],
}

fn inventory(root: &Path) -> Vec<InventoryEntry> {
    use std::os::unix::fs::MetadataExt;
    fn walk(root: &Path, dir: &Path, out: &mut Vec<InventoryEntry>) {
        let mut entries: Vec<_> = std::fs::read_dir(dir)
            .expect("read dir")
            .map(|entry| entry.expect("entry"))
            .collect();
        entries.sort_by_key(|entry| entry.file_name());
        for entry in entries {
            let path = entry.path();
            let ty = entry.file_type().expect("type");
            if ty.is_dir() {
                walk(root, &path, out);
            } else if ty.is_file() {
                let bytes = std::fs::read(&path).expect("read inventory file");
                let meta = std::fs::metadata(&path).expect("inventory metadata");
                out.push(InventoryEntry {
                    rel: path
                        .strip_prefix(root)
                        .expect("under root")
                        .to_string_lossy()
                        .into_owned(),
                    len: bytes.len() as u64,
                    mtime_ns: mtime_ns(&path),
                    ino: meta.ino(),
                    nlink: meta.nlink(),
                    sha256: crate::checkpoint::sha256(&bytes),
                });
            }
        }
    }
    let mut out = Vec::new();
    walk(root, root, &mut out);
    out.sort_by(|a, b| a.rel.cmp(&b.rel));
    out
}

#[derive(Clone, Debug)]
struct PassEvidence {
    artifacts: Vec<(String, Vec<u8>)>,
    terminal: Vec<u8>,
    status: AttemptStatus,
    durable: Vec<(String, Vec<u8>)>,
    inventory: Vec<InventoryEntry>,
}

fn durable_from_commit(root: &Path, committed: &Committed) -> Vec<(String, Vec<u8>)> {
    let mut out = Vec::new();
    for file in committed.published() {
        let rel = file
            .path
            .strip_prefix(root)
            .unwrap_or(&file.path)
            .to_string_lossy()
            .into_owned();
        let bytes = std::fs::read(&file.path).expect("published bytes");
        out.push((rel, bytes));
    }
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}

fn run_clean_oracle(dir: &Path) -> PassEvidence {
    let session = Session::new(
        &PathBuf::from(format_path().expect("format")),
        dir,
        plain_profile(),
    )
    .expect("oracle session");
    let mut attempt = start(&session, "main.tex", "main");
    let status = attempt.try_run().expect("oracle run");
    assert!(!status.exit_failure, "oracle run failed");
    let artifacts = artifacts(&mut attempt);
    let terminal = terminal(&attempt);
    let committed = attempt.commit().expect("oracle commit");
    let durable = durable_from_commit(dir, &committed.files);
    PassEvidence {
        artifacts,
        terminal,
        status,
        durable,
        inventory: inventory(dir),
    }
}

fn artifact_named<'a>(artifacts: &'a [(String, Vec<u8>)], name: &str) -> &'a [u8] {
    &artifacts
        .iter()
        .find(|(candidate, _)| candidate == name)
        .unwrap_or_else(|| panic!("missing artifact {name}"))
        .1
}

fn assert_same_pass(candidate: &PassEvidence, oracle: &PassEvidence, label: &str) {
    assert_eq!(
        candidate.status.exit_failure, oracle.status.exit_failure,
        "{label}: exit status"
    );
    assert_eq!(
        candidate.status.pages, oracle.status.pages,
        "{label}: pages"
    );
    assert_eq!(
        candidate.terminal, oracle.terminal,
        "{label}: terminal bytes"
    );
    assert_same_artifacts(&oracle.artifacts, &candidate.artifacts, label);
    let map = |pass: &PassEvidence| {
        pass.durable
            .iter()
            .cloned()
            .collect::<BTreeMap<String, Vec<u8>>>()
    };
    assert_eq!(map(candidate), map(oracle), "{label}: durable bytes");
}

fn evidence_root() -> Option<PathBuf> {
    std::env::var_os("LRS_CONTINUITY_P2_EVIDENCE").map(PathBuf::from)
}

fn save_pass_evidence(label: &str, pass: &PassEvidence, prepass: &[InventoryEntry]) {
    let Some(root) = evidence_root() else {
        return;
    };
    let dir = root.join(label);
    std::fs::create_dir_all(dir.join("artifacts")).expect("evidence dir");
    for (name, bytes) in &pass.artifacts {
        let safe = name.replace(['/', '\\'], "_");
        std::fs::write(dir.join("artifacts").join(safe), bytes).expect("evidence artifact");
    }
    std::fs::write(dir.join("terminal.bin"), &pass.terminal).expect("evidence terminal");
    let rows: Vec<String> = pass
        .inventory
        .iter()
        .map(|entry| {
            format!(
                "{}\t{}\t{}\t{}\t{}\t{}",
                entry.rel,
                entry.len,
                entry.mtime_ns,
                entry.ino,
                entry.nlink,
                hex32(&entry.sha256)
            )
        })
        .collect();
    std::fs::write(dir.join("durable.tsv"), rows.join("\n") + "\n").expect("durable tsv");
    let rows: Vec<String> = prepass
        .iter()
        .map(|entry| {
            format!(
                "{}\t{}\t{}\t{}\t{}\t{}",
                entry.rel,
                entry.len,
                entry.mtime_ns,
                entry.ino,
                entry.nlink,
                hex32(&entry.sha256)
            )
        })
        .collect();
    std::fs::write(dir.join("prepass.tsv"), rows.join("\n") + "\n").expect("prepass tsv");
    let digest = |artifacts: &[(String, Vec<u8>)]| {
        let mut bytes = Vec::new();
        for (name, data) in artifacts {
            bytes.extend_from_slice(name.as_bytes());
            bytes.push(0);
            bytes.extend_from_slice(&crate::checkpoint::sha256(data));
        }
        hex32(&crate::checkpoint::sha256(&bytes))
    };
    std::fs::write(
        dir.join("summary.txt"),
        format!(
            "{label}\tpages={}\texit_failure={}\tterminal_sha256={}\tartifacts_sha256={}\tdurable_files={}\n",
            pass.status.pages,
            pass.status.exit_failure,
            hex32(&crate::checkpoint::sha256(&pass.terminal)),
            digest(&pass.artifacts),
            pass.durable.len()
        ),
    )
    .expect("summary");
}

fn hex32(bytes: &[u8; 32]) -> String {
    let mut out = String::with_capacity(64);
    for byte in bytes {
        out.push_str(&format!("{byte:02x}"));
    }
    out
}

fn inode_of(path: &Path) -> (u64, u64) {
    use std::os::unix::fs::MetadataExt;
    let meta = std::fs::metadata(path).expect("inode metadata");
    (meta.dev(), meta.ino())
}

fn paused_continuity(
    session: &Session,
    request: CompileRequest,
) -> (CompileAttempt, SessionSnapshot) {
    let mut attempt = session.start(request).expect("continuity start");
    match attempt
        .try_run_until(SnapshotBoundary::AfterFirstShipout)
        .expect("pause")
    {
        RunUntil::Paused(_) => {}
        RunUntil::Finished(status) => panic!("finished before checkpoint: {status:?}"),
    }
    let snapshot = attempt.snapshot().expect("continuity snapshot");
    (attempt, snapshot)
}

#[test]
fn continuity_disabled_default_constructs_nothing_and_commits_ordinarily() {
    let dir = scratch("continuity-disabled");
    write_main(&dir);
    let session = Session::new(
        &PathBuf::from(format_path().expect("format")),
        &dir,
        SessionProfile {
            clock: ClockProfile::Fixed {
                secs: 946_684_800,
                micros: 0,
            },
            ..SessionProfile::default()
        },
    )
    .expect("ordinary session");
    assert!(session.continuity_owner().is_none());
    assert_eq!(session.continuity_request_epoch(), None);
    assert_eq!(session.continuity_head(), None);

    let mut attempt = session.start(disk_request()).expect("ordinary start");
    assert!(attempt.continuity_ticket().is_none());
    attempt.try_run().expect("ordinary run");
    let committed = attempt.commit().expect("ordinary commit");
    assert!(committed.files.own_writes.is_none());
    assert!(dir.join("main.pdf").is_file());
    cleanup(&dir);
}

#[test]
fn continuity_explicit_requests_revoke_same_byte_memory_permission() {
    let dir = scratch("continuity-request");
    let session = open_continuity(&dir);
    let request = memory_request(SOURCE);

    let token1 = session
        .request_source_revision(&request)
        .expect("first explicit request");
    assert_eq!(token1.epoch(), 1);
    assert_eq!(session.continuity_request_epoch(), Some(1));
    assert_eq!(session.continuity_head(), Some(0));
    let ticket1 = DeferredPublicationTicket::mint(
        session.continuity_owner().expect("owner").clone(),
        token1.clone(),
    )
    .expect("deferred ticket");
    assert_eq!(ticket1.request_epoch(), 1);
    assert_eq!(ticket1.expected_head(), 0);
    // Ticket minting does not advance either counter.
    assert_eq!(session.continuity_request_epoch(), Some(1));
    assert_eq!(session.continuity_head(), Some(0));

    let token2 = session
        .request_source_revision(&request)
        .expect("same-byte explicit request");
    assert_eq!(token2.epoch(), 2);
    assert_eq!(
        token1.source().sha256(),
        token2.source().sha256(),
        "same memory bytes must still be a distinct request"
    );
    assert_eq!(session.continuity_head(), Some(0));

    let owner = session.continuity_owner().expect("owner").borrow();
    assert!(matches!(
        owner.check_publication(&ticket1),
        Err(ContinuityError::StaleSourceRequest {
            expected: 2,
            actual: 1
        })
    ));
    assert!(matches!(
        owner.state(),
        PublicationOwnerState::Uninitialized
    ));
    drop(owner);
    cleanup(&dir);
}

#[test]
fn continuity_start_is_a_request_event_and_original_commit_advances_head() {
    let dir = scratch("continuity-original");
    write_main(&dir);
    let session = open_continuity(&dir);
    let mut attempt = session.start(disk_request()).expect("continuity start");
    assert_eq!(session.continuity_request_epoch(), Some(1));
    assert_eq!(session.continuity_head(), Some(0));
    let ticket = attempt.continuity_ticket().expect("deferred ticket");
    assert_eq!(ticket.request_epoch(), 1);
    assert_eq!(ticket.expected_head(), 0);

    attempt.try_run().expect("continuity run");
    let committed = attempt.commit().expect("continuity original commit");
    assert_eq!(committed.continuity_head, Some(1));
    assert_eq!(session.continuity_head(), Some(1));
    assert_eq!(session.continuity_request_epoch(), Some(1));
    assert!(committed.files.own_writes.is_some());
    assert!(dir.join("main.pdf").is_file());
    assert!(dir.join("main.log").is_file());
    assert!(dir.join("main.aux").is_file());
    cleanup(&dir);
}

#[test]
fn continuity_second_start_same_memory_bytes_revokes_first_ticket() {
    let dir = scratch("continuity-memory-start");
    let session = open_continuity(&dir);
    let first = session
        .start(memory_request(SOURCE))
        .expect("first memory start");
    let first_ticket = first.continuity_ticket().expect("first ticket").clone();
    assert_eq!(session.continuity_request_epoch(), Some(1));

    let _second = session
        .start(memory_request(SOURCE))
        .expect("second memory start");
    assert_eq!(session.continuity_request_epoch(), Some(2));
    assert_eq!(session.continuity_head(), Some(0));
    let owner = session.continuity_owner().expect("owner").borrow();
    assert!(matches!(
        owner.check_publication(&first_ticket),
        Err(ContinuityError::StaleSourceRequest {
            expected: 2,
            actual: 1
        })
    ));
    drop(owner);
    cleanup(&dir);
}

#[test]
fn continuity_scope_change_and_epoch_overflow_fail_closed() {
    let base = scratch("continuity-scope");
    let mut owner = PublicationOwner::new();
    owner
        .register_request(
            test_key(&base, "main"),
            RequestedSource::memory(base.join("main.tex"), SOURCE),
        )
        .expect("first key");
    let error = owner
        .register_request(
            test_key(&base, "other"),
            RequestedSource::memory(base.join("other.tex"), SOURCE),
        )
        .expect_err("second key");
    assert!(matches!(error, ContinuityError::ScopeChanged { .. }));
    assert_eq!(owner.request_epoch(), 1);
    assert_eq!(owner.key().expect("key").job, "main");
    assert!(
        matches!(owner.state(), PublicationOwnerState::Uninitialized),
        "a typed scope refusal is not sticky Unknown"
    );

    owner.set_request_epoch_for_test(u64::MAX);
    let error = owner
        .register_request(
            test_key(&base, "main"),
            RequestedSource::memory(base.join("main.tex"), SOURCE),
        )
        .expect_err("overflow");
    assert!(matches!(error, ContinuityError::RequestEpochOverflow));
    assert_eq!(owner.request_epoch(), u64::MAX);
    assert!(matches!(owner.state(), PublicationOwnerState::Unknown(_)));
    let error = owner
        .register_request(
            test_key(&base, "main"),
            RequestedSource::memory(base.join("main.tex"), SOURCE),
        )
        .expect_err("sticky unknown");
    assert!(matches!(error, ContinuityError::Unknown(_)));
    assert_eq!(owner.request_epoch(), u64::MAX);
    cleanup(&base);
}

fn single_file_world_and_receipt(
    dir: &Path,
) -> (
    PublicationOwner,
    LocalBaselineFingerprint,
    PublicationReceipt,
) {
    std::fs::create_dir_all(dir).expect("dir");
    let path = dir.join("owned.txt");
    std::fs::write(&path, b"before\n").expect("before");
    let baseline =
        LocalBaselineFingerprint::capture(&[dir.to_path_buf()], LocalBaselineCaps::default());
    assert!(baseline.edit_available());
    let before = KnownFileState::capture_before(&path).expect("before state");
    let parent_before = DirectoryIdentity::capture(dir).expect("parent before");
    let before_entries = DirectoryEntryFacts::capture_dir(dir).expect("before entries");
    std::fs::write(&path, b"after\n").expect("after");
    let after = KnownFileState::capture_verified_after(&path, b"after\n").expect("after state");
    let parent_after = DirectoryIdentity::capture(dir).expect("parent after");
    let after_entries = DirectoryEntryFacts::capture_dir(dir).expect("after entries");
    let receipt = PublicationReceipt::from_verified_delta(
        0,
        1,
        Some(crate::checkpoint::sha256(SOURCE)),
        None,
        OwnWriteDelta {
            writes: vec![PublishedFileReceipt {
                role: PublishRole::Output,
                id: path.clone(),
                entry_path: path,
                strategy: WriteStrategy::WriteThrough,
                before,
                after,
            }],
            directories: vec![DirectoryDelta {
                before: parent_before,
                after: parent_after,
                before_entries,
                after_entries,
            }],
        },
    );
    let mut owner = PublicationOwner::new();
    owner
        .register_request(
            test_key(dir, "main"),
            RequestedSource::memory(dir.join("main.tex"), SOURCE),
        )
        .expect("request");
    let world = ExpectedLocalWorld::from_captured(&baseline).expect("world");
    owner.seed_current_for_test(world);
    (owner, baseline, receipt)
}

#[test]
fn continuity_receipt_head_overflow_marks_unknown() {
    let dir = scratch("continuity-head-overflow");
    let (mut owner, _baseline, mut receipt) = single_file_world_and_receipt(&dir);
    receipt.head_before = u64::MAX;
    owner.set_head_for_test(u64::MAX);
    let error = owner
        .apply_verified_receipt(&receipt)
        .expect_err("head overflow");
    assert!(matches!(error, ContinuityError::HeadOverflow));
    assert_eq!(owner.head(), u64::MAX);
    assert!(matches!(owner.state(), PublicationOwnerState::Unknown(_)));
    cleanup(&dir);
}

#[test]
fn continuity_receipt_apply_is_exact_and_replay_is_unknown() {
    let dir = scratch("continuity-producer-apply");
    write_main(&dir);
    std::fs::write(dir.join("main.log"), b"old log\n").expect("old log");
    let session = Session::new(
        &PathBuf::from(format_path().expect("format")),
        &dir,
        plain_profile(),
    )
    .expect("session");
    let mut attempt = session.start(disk_request()).expect("start");
    attempt.try_run().expect("run");
    // Capture the exact pre-commit world while the runner has only used its
    // overlay.
    let baseline = LocalBaselineFingerprint::capture(&[dir.clone()], LocalBaselineCaps::default());
    assert!(baseline.edit_available());
    let committed = attempt
        .commit_capturing_own_writes()
        .expect("producer commit");
    let published_count = committed.files.published().len();
    let delta = committed.files.own_writes.expect("own writes");
    assert_eq!(delta.writes.len(), published_count);
    let mut roles: Vec<PublishRole> = delta.writes.iter().map(|write| write.role).collect();
    roles.sort_by_key(|role| role.as_str());
    assert!(roles.contains(&PublishRole::Log));
    assert!(roles.contains(&PublishRole::Pdf));
    let log = delta
        .writes
        .iter()
        .find(|write| write.role == PublishRole::Log)
        .expect("log receipt");
    assert_eq!(log.strategy, WriteStrategy::WriteThrough);
    assert!(matches!(log.before, KnownFileState::Regular { .. }));
    let before = log.before.regular().expect("log before");
    assert_eq!(before.5, crate::checkpoint::sha256(b"old log\n"));
    let after = log.after.regular().expect("log after");
    assert_eq!(after.2, 1);
    assert_eq!(
        after.3,
        std::fs::metadata(dir.join("main.log"))
            .expect("log meta")
            .len()
    );
    assert_eq!(
        after.5,
        crate::checkpoint::sha256(&std::fs::read(dir.join("main.log")).expect("log bytes"))
    );
    for write in &delta.writes {
        assert!(
            matches!(write.after, KnownFileState::Regular { nlink: 1, .. }),
            "every receipt after-state is one regular link"
        );
        if write.role != PublishRole::Log {
            assert_eq!(write.strategy, WriteStrategy::NewRename);
            assert_eq!(write.before, KnownFileState::Absent);
        }
    }
    assert!(!delta.directories.is_empty());
    for directory in &delta.directories {
        assert_eq!(directory.before.dev, directory.after.dev);
        assert_eq!(directory.before.ino, directory.after.ino);
    }

    let world = ExpectedLocalWorld::from_captured(&baseline).expect("world");
    let mut owner = PublicationOwner::new();
    owner
        .register_request(
            test_key(&dir, "main"),
            RequestedSource::memory(dir.join("main.tex"), SOURCE),
        )
        .expect("owner request");
    owner.seed_current_for_test(world.clone());
    let receipt = PublicationReceipt::from_verified_delta(
        0,
        1,
        Some(crate::checkpoint::sha256(SOURCE)),
        Some(dir.join("main.tex")),
        delta.clone(),
    );

    // An unexpected path is refused and poisons continuity.
    let mut unexpected = receipt.clone();
    unexpected.writes[0].entry_path = dir.parent().expect("parent").join("escape.txt");
    let mut bad_owner = PublicationOwner::new();
    bad_owner
        .register_request(
            test_key(&dir, "main"),
            RequestedSource::memory(dir.join("main.tex"), SOURCE),
        )
        .expect("request");
    bad_owner.seed_current_for_test(world.clone());
    assert!(matches!(
        bad_owner.apply_verified_receipt(&unexpected),
        Err(ContinuityError::ReceiptRefused(_))
    ));
    assert_eq!(bad_owner.head(), 0);
    assert!(matches!(
        bad_owner.state(),
        PublicationOwnerState::Unknown(_)
    ));

    // A changed before digest is refused, not reinterpreted.
    let mut changed = receipt.clone();
    if let KnownFileState::Regular { sha256, .. } = &mut changed.writes[0].before {
        *sha256 = [0xAB; 32];
    }
    let mut bad_owner = PublicationOwner::new();
    bad_owner
        .register_request(
            test_key(&dir, "main"),
            RequestedSource::memory(dir.join("main.tex"), SOURCE),
        )
        .expect("request");
    bad_owner.seed_current_for_test(world.clone());
    assert!(matches!(
        bad_owner.apply_verified_receipt(&changed),
        Err(ContinuityError::ReceiptRefused(_))
    ));
    assert_eq!(bad_owner.head(), 0);

    owner
        .apply_verified_receipt(&receipt)
        .expect("verified receipt applies");
    assert_eq!(owner.head(), 1);
    let world_after = owner.current_world().expect("world");
    assert_ne!(world.world_digest(), world_after.world_digest());
    let main = world_after
        .entries()
        .iter()
        .find(|entry| entry.rel_path == Path::new("main.tex"))
        .expect("main entry");
    let baseline_main = world
        .entries()
        .iter()
        .find(|entry| entry.rel_path == Path::new("main.tex"))
        .expect("baseline main");
    assert_eq!(main, baseline_main, "main source is not adopted as output");
    let expected: Vec<PathBuf> = delta
        .writes
        .iter()
        .map(|write| {
            write
                .entry_path
                .strip_prefix(&dir)
                .expect("root")
                .to_path_buf()
        })
        .collect();
    for rel in &expected {
        assert!(
            world_after
                .entries()
                .iter()
                .any(|entry| entry.rel_path == *rel),
            "missing exact receipt entry {}",
            rel.display()
        );
    }
    let baseline_other: Vec<_> = world
        .entries()
        .iter()
        .filter(|entry| !expected.contains(&entry.rel_path))
        .cloned()
        .collect();
    for entry in baseline_other {
        assert!(
            world_after.entries().contains(&entry),
            "unexpected adoption of {}",
            entry.rel_path.display()
        );
    }
    assert!(matches!(
        owner.apply_verified_receipt(&receipt),
        Err(ContinuityError::StalePublicationHead { .. })
    ));
    assert!(matches!(owner.state(), PublicationOwnerState::Unknown(_)));
    assert_eq!(owner.head(), 1);
    cleanup(&dir);
}

#[test]
fn continuity_receipt_producer_refuses_hardlink_before_write() {
    let dir = scratch("continuity-hardlink");
    write_main(&dir);
    std::fs::write(dir.join("main.log"), b"old log\n").expect("log");
    std::fs::hard_link(dir.join("main.log"), dir.join("alias.log")).expect("hardlink");
    let session = Session::new(
        &PathBuf::from(format_path().expect("format")),
        &dir,
        plain_profile(),
    )
    .expect("session");
    let mut attempt = session.start(disk_request()).expect("start");
    attempt.try_run().expect("run");
    let error = attempt
        .commit_capturing_own_writes()
        .expect_err("hardlink must refuse");
    assert!(matches!(
        error,
        CommitError::ContinuityRefused {
            role: PublishRole::Log,
            ..
        }
    ));
    assert_eq!(
        std::fs::read(dir.join("main.log")).expect("log"),
        b"old log\n",
        "refusal happens before the first durable write"
    );
    assert!(!dir.join("main.pdf").exists());
    assert!(!dir.join("main.aux").exists());
    cleanup(&dir);
}

#[test]
fn continuity_receipt_producer_marks_unknown_after_failed_postverification() {
    let dir = scratch("continuity-unknown");
    write_main(&dir);
    let session = Session::new(
        &PathBuf::from(format_path().expect("format")),
        &dir,
        plain_profile(),
    )
    .expect("session");
    let mut attempt = session.start(disk_request()).expect("start");
    attempt.try_run().expect("run");
    let error = attempt
        .commit_capturing_own_writes_failing_verification(1)
        .expect_err("postverification failure");
    match error {
        CommitError::ContinuityUnknown { published, .. } => {
            assert_eq!(published.len(), 1);
            assert!(
                dir.join("main.log").is_file(),
                "a durable write is not rolled back"
            );
        }
        other => panic!("unexpected error {other:?}"),
    }
    assert!(!dir.join("main.pdf").exists());
    cleanup(&dir);
}

#[test]
fn continuity_receipt_producer_refuses_unexpected_directory_entry() {
    let dir = scratch("continuity-entry-delta");
    write_main(&dir);
    let intruder = dir.join("intruder.txt");
    let session = Session::new(
        &PathBuf::from(format_path().expect("format")),
        &dir,
        plain_profile(),
    )
    .expect("session");
    let mut attempt = session.start(disk_request()).expect("start");
    attempt.try_run().expect("run");
    let error = attempt
        .commit_capturing_own_writes_with_unexpected_entry(intruder.clone())
        .expect_err("unexpected entry must be Unknown");
    match error {
        CommitError::ContinuityUnknown { published, .. } => {
            assert!(!published.is_empty());
        }
        other => panic!("unexpected error {other:?}"),
    }
    assert!(
        intruder.is_file(),
        "an unexpected external entry is not adopted or removed"
    );
    cleanup(&dir);
}

/// P1 integration smoke: initial captured world ownership, immutable C,
/// latest explicit request/current head admission, derived-world runtime
/// guard, narrow physical rebind and receipt/head transition across two edits.
#[test]
fn continuity_one_checkpoint_p0_p1_p2_smoke() {
    let root = scratch("continuity-p1");
    let baseline = root.join("baseline");
    std::fs::create_dir_all(&baseline).expect("baseline");
    std::fs::write(baseline.join("main.tex"), TWO_PAGE).expect("source");
    {
        let session = Session::new(
            &PathBuf::from(format_path().expect("format")),
            &baseline,
            plain_profile(),
        )
        .expect("seed session");
        let mut seed = session.start(disk_request()).expect("seed start");
        seed.try_run().expect("seed run");
        seed.commit().expect("seed commit");
    }
    let run = root.join("run");
    copy_tree_preserving(&baseline, &run);

    let session = open_continuity(&run);
    let mut original = session.start(disk_request()).expect("continuity start");
    match original
        .try_run_until(SnapshotBoundary::AfterFirstShipout)
        .expect("pause")
    {
        RunUntil::Paused(_) => {}
        RunUntil::Finished(status) => panic!("finished before checkpoint: {status:?}"),
    }
    let snapshot = original.snapshot().expect("continuity snapshot");
    assert!(snapshot.continuity.is_some());
    original.try_continue().expect("continue original");
    let p0 = original.commit().expect("P0 commit");
    assert_eq!(p0.continuity_head, Some(1));
    assert_eq!(session.continuity_head(), Some(1));

    let edited = String::from_utf8(TWO_PAGE.to_vec()).expect("utf8");
    std::fs::write(
        run.join("main.tex"),
        edited.replace("Second page text.", "Second page edited text."),
    )
    .expect("edited source");
    session
        .request_source_revision(&disk_request())
        .expect("explicit edited request");
    assert_eq!(session.continuity_request_epoch(), Some(2));
    let admission = snapshot
        .admit_main_suffix_edit(&session, EditedInput::Disk)
        .expect("continuity admission");
    assert!(admission.continuity.is_some());
    let mut branch = snapshot
        .instantiate_edited(admission)
        .expect("instantiate edited continuity branch");
    branch.try_continue().expect("continue edited branch");
    let p1 = branch.commit().expect("P1 continuity commit");
    assert_eq!(p1.continuity_head, Some(2));
    assert_eq!(session.continuity_head(), Some(2));
    assert!(run.join("main.pdf").is_file());
    assert!(run.join("main.log").is_file());
    assert!(
        !run.join("main.aux").exists(),
        "the stable minimal \\nofiles probe has no aux input to restat"
    );
    let inode = |path: &Path| {
        use std::os::unix::fs::MetadataExt;
        let meta = std::fs::metadata(path).expect("published metadata");
        (meta.dev(), meta.ino())
    };
    let pdf_after_p1 = inode(&run.join("main.pdf"));
    let log_after_p1 = inode(&run.join("main.log"));

    let edited2 = std::fs::read_to_string(run.join("main.tex")).expect("edited source");
    std::fs::write(
        run.join("main.tex"),
        edited2.replace("Second page edited text.", "Second page alternate text."),
    )
    .expect("second edited source");
    session
        .request_source_revision(&disk_request())
        .expect("second explicit edited request");
    assert_eq!(session.continuity_request_epoch(), Some(3));
    let admission2 = snapshot
        .admit_main_suffix_edit(&session, EditedInput::Disk)
        .expect("second continuity admission");
    let mut branch2 = snapshot
        .instantiate_edited(admission2)
        .expect("second edited continuity branch");
    branch2
        .try_continue()
        .expect("continue second edited branch");
    let p2 = branch2.commit().expect("P2 continuity commit");
    assert_eq!(p2.continuity_head, Some(3));
    assert_eq!(session.continuity_head(), Some(3));
    assert_eq!(inode(&run.join("main.pdf")), pdf_after_p1);
    assert_eq!(inode(&run.join("main.log")), log_after_p1);
    cleanup(&root);
}

#[test]
fn continuity_receipt_apply_enforces_captured_entry_cap() {
    let dir = scratch("continuity-cap");
    let base = dir.join("base.txt");
    std::fs::write(&base, b"base\n").expect("base");
    let caps = LocalBaselineCaps {
        max_entries: 1,
        max_hashed_bytes: 1024 * 1024,
    };
    let baseline = LocalBaselineFingerprint::capture(&[dir.clone()], caps);
    assert!(baseline.edit_available());
    let world = ExpectedLocalWorld::from_captured(&baseline).expect("world");
    let parent_before = DirectoryIdentity::capture(&dir).expect("parent");
    let before_entries = DirectoryEntryFacts::capture_dir(&dir).expect("before");
    let extra = dir.join("extra.txt");
    std::fs::write(&extra, b"extra\n").expect("extra");
    let after = KnownFileState::capture_verified_after(&extra, b"extra\n").expect("after");
    let after_entries = DirectoryEntryFacts::capture_dir(&dir).expect("after");
    let receipt = PublicationReceipt::from_verified_delta(
        0,
        1,
        None,
        None,
        OwnWriteDelta {
            writes: vec![PublishedFileReceipt {
                role: PublishRole::Output,
                id: extra.clone(),
                entry_path: extra,
                strategy: WriteStrategy::NewRename,
                before: KnownFileState::Absent,
                after,
            }],
            directories: vec![DirectoryDelta {
                before: parent_before.clone(),
                after: DirectoryIdentity::capture(&dir).expect("parent after"),
                before_entries,
                after_entries,
            }],
        },
    );
    let mut owner = PublicationOwner::new();
    owner
        .register_request(
            test_key(&dir, "main"),
            RequestedSource::memory(dir.join("main.tex"), SOURCE),
        )
        .expect("request");
    owner.seed_current_for_test(world);
    assert!(matches!(
        owner.apply_verified_receipt(&receipt),
        Err(ContinuityError::ReceiptRefused(_))
    ));
    assert_eq!(owner.head(), 0);
    assert!(matches!(owner.state(), PublicationOwnerState::Unknown(_)));
    cleanup(&dir);
}

#[test]
fn continuity_memory_checkpoint_p0_p1_smoke() {
    let root = scratch("continuity-memory-p1");
    let run = seeded_two_page_run(&root);
    let session = open_continuity(&run);
    let mut original = session
        .start(memory_request(TWO_PAGE))
        .expect("memory continuity start");
    match original
        .try_run_until(SnapshotBoundary::AfterFirstShipout)
        .expect("pause")
    {
        RunUntil::Paused(_) => {}
        RunUntil::Finished(status) => panic!("finished before checkpoint: {status:?}"),
    }
    let snapshot = original.snapshot().expect("continuity snapshot");
    original.try_continue().expect("continue original");
    let p0 = original.commit().expect("P0 memory commit");
    assert_eq!(p0.continuity_head, Some(1));

    let edited = String::from_utf8(TWO_PAGE.to_vec())
        .expect("utf8")
        .replace("Second page text.", "Second page edited text.");
    session
        .request_source_revision(&memory_request(edited.as_bytes()))
        .expect("explicit memory edit request");
    let admission = snapshot
        .admit_main_suffix_edit(&session, EditedInput::Memory(edited.as_bytes()))
        .expect("memory continuity admission");
    let mut branch = snapshot
        .instantiate_edited(admission)
        .expect("memory edited branch");
    branch.try_continue().expect("continue memory branch");
    let p1 = branch.commit().expect("P1 memory commit");
    assert_eq!(p1.continuity_head, Some(2));
    assert_eq!(session.continuity_head(), Some(2));
    assert_eq!(
        std::fs::read(run.join("main.tex")).expect("disk source"),
        TWO_PAGE,
        "a memory source never overwrites the disk main file"
    );

    let edited2 = edited.replace("Second page edited text.", "Second page alternate text.");
    session
        .request_source_revision(&memory_request(edited2.as_bytes()))
        .expect("second explicit memory edit request");
    assert_eq!(session.continuity_request_epoch(), Some(3));
    let admission2 = snapshot
        .admit_main_suffix_edit(&session, EditedInput::Memory(edited2.as_bytes()))
        .expect("second memory continuity admission");
    let mut branch2 = snapshot
        .instantiate_edited(admission2)
        .expect("second memory edited branch");
    branch2
        .try_continue()
        .expect("continue second memory branch");
    let p2 = branch2.commit().expect("P2 memory commit");
    assert_eq!(p2.continuity_head, Some(3));
    assert_eq!(session.continuity_head(), Some(3));
    cleanup(&root);
}

#[test]
fn continuity_actual_commit_partial_marks_owner_unknown() {
    let dir = scratch("continuity-actual-unknown");
    write_main(&dir);
    let session = open_continuity(&dir);
    let mut attempt = session.start(disk_request()).expect("continuity start");
    attempt.try_run().expect("run");
    attempt.inject_continuity_failure_after(1);
    let error = attempt
        .commit()
        .expect_err("injected continuity failure must be Unknown");
    assert!(matches!(error, CommitError::ContinuityUnknown { .. }));
    assert_eq!(session.continuity_head(), Some(0));
    let owner = session.continuity_owner().expect("owner").borrow();
    assert!(matches!(owner.state(), PublicationOwnerState::Unknown(_)));
    drop(owner);
    assert!(
        dir.join("main.log").is_file(),
        "a durable partial write is not rolled back"
    );
    assert!(!dir.join("main.pdf").exists());
    cleanup(&dir);
}

#[test]
fn continuity_stale_head_after_admission_refuses_without_writes() {
    let root = scratch("continuity-stale-head");
    let run = seeded_two_page_run(&root);
    let session = open_continuity(&run);
    let mut original = session.start(disk_request()).expect("start");
    match original
        .try_run_until(SnapshotBoundary::AfterFirstShipout)
        .expect("pause")
    {
        RunUntil::Paused(_) => {}
        RunUntil::Finished(status) => panic!("finished before checkpoint: {status:?}"),
    }
    let snapshot = original.snapshot().expect("snapshot");
    original.try_continue().expect("continue");
    let p0 = original.commit().expect("P0 commit");
    assert_eq!(p0.continuity_head, Some(1));

    let edited = std::fs::read_to_string(run.join("main.tex")).expect("source");
    std::fs::write(
        run.join("main.tex"),
        edited.replace("Second page text.", "Second page edited text."),
    )
    .expect("edit");
    session
        .request_source_revision(&disk_request())
        .expect("one explicit request");
    let admission_a = snapshot
        .admit_main_suffix_edit(&session, EditedInput::Disk)
        .expect("admission A");
    let admission_b = snapshot
        .admit_main_suffix_edit(&session, EditedInput::Disk)
        .expect("admission B");
    let mut branch_a = snapshot.instantiate_edited(admission_a).expect("branch A");
    let mut branch_b = snapshot.instantiate_edited(admission_b).expect("branch B");
    branch_a.try_continue().expect("continue A");
    let p1 = branch_a.commit().expect("P1 commit");
    assert_eq!(p1.continuity_head, Some(2));
    let pdf = std::fs::read(run.join("main.pdf")).expect("pdf");
    let log = std::fs::read(run.join("main.log")).expect("log");

    branch_b.try_continue().expect("continue B");
    let error = branch_b
        .commit()
        .expect_err("stale head ticket must refuse");
    assert!(matches!(
        error,
        CommitError::ContinuityNotReady { .. } | CommitError::ContinuityRefused { .. }
    ));
    assert_eq!(std::fs::read(run.join("main.pdf")).expect("pdf"), pdf);
    assert_eq!(std::fs::read(run.join("main.log")).expect("log"), log);
    assert_eq!(session.continuity_head(), Some(2));
    cleanup(&root);
}

#[test]
fn continuity_same_byte_memory_request_revokes_admitted_ticket() {
    let root = scratch("continuity-stale-request");
    let run = seeded_two_page_run(&root);
    let session = open_continuity(&run);
    let mut original = session
        .start(memory_request(TWO_PAGE))
        .expect("memory start");
    match original
        .try_run_until(SnapshotBoundary::AfterFirstShipout)
        .expect("pause")
    {
        RunUntil::Paused(_) => {}
        RunUntil::Finished(status) => panic!("finished before checkpoint: {status:?}"),
    }
    let snapshot = original.snapshot().expect("snapshot");
    original.try_continue().expect("continue");
    let p0 = original.commit().expect("P0 commit");
    assert_eq!(p0.continuity_head, Some(1));

    let edited = String::from_utf8(TWO_PAGE.to_vec())
        .expect("utf8")
        .replace("Second page text.", "Second page edited text.");
    session
        .request_source_revision(&memory_request(edited.as_bytes()))
        .expect("edit request");
    let admission = snapshot
        .admit_main_suffix_edit(&session, EditedInput::Memory(edited.as_bytes()))
        .expect("admission");
    let mut branch = snapshot.instantiate_edited(admission).expect("branch");
    let pdf = std::fs::read(run.join("main.pdf")).expect("pdf");
    // A new even-identical memory request arrives after admission, before
    // publication.  The old ticket must not publish.
    session
        .request_source_revision(&memory_request(edited.as_bytes()))
        .expect("same-byte revoking request");
    assert_eq!(session.continuity_request_epoch(), Some(3));
    branch.try_continue().expect("continue branch");
    let error = branch.commit().expect_err("revoked ticket must refuse");
    assert!(matches!(
        error,
        CommitError::ContinuityNotReady { .. } | CommitError::ContinuityRefused { .. }
    ));
    assert_eq!(std::fs::read(run.join("main.pdf")).expect("pdf"), pdf);
    assert_eq!(session.continuity_head(), Some(1));
    cleanup(&root);
}

#[test]
fn continuity_normal_aux_old_c_refuses_and_fresh_c2_captures() {
    let root = scratch("continuity-normal-aux");
    let run = seeded_run(&root, NORMAL_TWO_PAGE);
    let session = open_continuity(&run);
    let (mut original, snapshot) = paused_continuity(&session, disk_request());
    let fingerprint = snapshot.fingerprint();
    // The captured normal-aux Stat has seconds resolution; let the wall clock
    // cross a second so P0's legitimate aux rewrite is a real metadata change,
    // not a same-second coincidence.  This is not a timestamp rewrite of any
    // published output.
    std::thread::sleep(std::time::Duration::from_millis(1100));
    original.try_continue().expect("continue");
    let p0 = original.commit().expect("P0 commit");
    assert_eq!(p0.continuity_head, Some(1));

    let edited = std::fs::read_to_string(run.join("main.tex")).expect("source");
    std::fs::write(
        run.join("main.tex"),
        edited.replace("Second page text.", "Second page edited text."),
    )
    .expect("edit");
    session
        .request_source_revision(&disk_request())
        .expect("edit request");
    let error = match snapshot.admit_main_suffix_edit(&session, EditedInput::Disk) {
        Ok(_) => panic!("normal aux Stat change must refuse old C"),
        Err(error) => error,
    };
    let mismatch = match error {
        EditAdmissionError::ReadsetChanged(mismatch) => mismatch,
        other => panic!("unexpected admission error {other:?}"),
    };
    assert!(
        mismatch.category == "ExternalMetadataChanged"
            || mismatch.category == "ExternalInputChanged",
        "unexpected category {mismatch:?}"
    );
    assert_eq!(session.continuity_head(), Some(1));
    assert_eq!(snapshot.fingerprint(), fingerprint);

    // A fresh ordinary pass over the now-current inputs succeeds, and a new
    // continuity Session captures a new checkpoint C2.  The old C/baseline is
    // never reset to manufacture reuse.
    let fresh = Session::new(
        &PathBuf::from(format_path().expect("format")),
        &run,
        plain_profile(),
    )
    .expect("fresh ordinary session");
    let mut attempt = start(&fresh, "main.tex", "main");
    assert!(!attempt.try_run().expect("fresh ordinary run").exit_failure);
    attempt.commit().expect("fresh ordinary commit");

    let fresh_continuity = open_continuity(&run);
    let (fresh_attempt, fresh_snapshot) = paused_continuity(&fresh_continuity, disk_request());
    assert!(fresh_snapshot.continuity.is_some());
    drop(fresh_attempt);
    cleanup(&root);
}

#[test]
fn continuity_changed_external_prefix_bytes_refuse_old_c() {
    let root = scratch("continuity-external-bytes");
    let run = root.join("run");
    std::fs::create_dir_all(&run).expect("run");
    std::fs::write(run.join("main.tex"), P2_SOURCE).expect("source");
    std::fs::write(run.join("continuity-seed.tex"), P2_SEED).expect("seed");
    let session = open_continuity(&run);
    let (mut original, snapshot) = paused_continuity(&session, disk_request());
    original.try_continue().expect("continue");
    let p0 = original.commit().expect("P0 commit");
    assert_eq!(p0.continuity_head, Some(1));
    let pdf = std::fs::read(run.join("main.pdf")).expect("pdf");

    std::fs::write(
        run.join("continuity-seed.tex"),
        b"\\newcommand{\\continuityseed}{CHANGED-SEED}\n\\typeout{CHANGED-SEED}\n",
    )
    .expect("changed seed");
    let edited = std::fs::read_to_string(run.join("main.tex")).expect("source");
    std::fs::write(
        run.join("main.tex"),
        edited
            .replace("EDITION-0", "EDITION-1")
            .replace("Second page text.", "Second page edited text."),
    )
    .expect("edit");
    session
        .request_source_revision(&disk_request())
        .expect("edit request");
    let error = match snapshot.admit_main_suffix_edit(&session, EditedInput::Disk) {
        Ok(_) => panic!("changed external prefix bytes must refuse"),
        Err(error) => error,
    };
    let mismatch = match error {
        EditAdmissionError::ReadsetChanged(mismatch) => mismatch,
        other => panic!("unexpected admission error {other:?}"),
    };
    assert!(
        mismatch.category == "ExternalSourceChanged"
            || mismatch.category == "ExternalInputChanged"
            || mismatch.category == "ExternalSourceLinesChanged"
            || mismatch.category == "ExternalMetadataChanged",
        "unexpected category {mismatch:?}"
    );
    assert_eq!(std::fs::read(run.join("main.pdf")).expect("pdf"), pdf);
    assert_eq!(session.continuity_head(), Some(1));
    cleanup(&root);
}

#[test]
fn continuity_stat_mtime_only_change_refuses_old_c() {
    let root = scratch("continuity-stat-mtime");
    let run = root.join("run");
    std::fs::create_dir_all(&run).expect("run");
    std::fs::write(run.join("main.tex"), STAT_SOURCE).expect("source");
    std::fs::write(run.join("continuity-stamp.tex"), b"stamp\n").expect("stamp");
    let session = open_continuity(&run);
    let (mut original, snapshot) = paused_continuity(&session, disk_request());
    original.try_continue().expect("continue");
    let p0 = original.commit().expect("P0 commit");
    assert_eq!(p0.continuity_head, Some(1));

    let stamp = run.join("continuity-stamp.tex");
    let modified = std::fs::metadata(&stamp)
        .expect("stamp meta")
        .modified()
        .expect("mtime");
    let file = std::fs::OpenOptions::new()
        .write(true)
        .open(&stamp)
        .expect("stamp open");
    file.set_times(
        std::fs::FileTimes::new().set_modified(modified + std::time::Duration::from_secs(1)),
    )
    .expect("stamp mtime");
    let edited = std::fs::read_to_string(run.join("main.tex")).expect("source");
    std::fs::write(
        run.join("main.tex"),
        edited.replace("Second page text.", "Second page edited text."),
    )
    .expect("edit");
    session
        .request_source_revision(&disk_request())
        .expect("edit request");
    let error = match snapshot.admit_main_suffix_edit(&session, EditedInput::Disk) {
        Ok(_) => panic!("stat mtime change must refuse"),
        Err(error) => error,
    };
    let mismatch = match error {
        EditAdmissionError::ReadsetChanged(mismatch) => mismatch,
        other => panic!("unexpected admission error {other:?}"),
    };
    assert_eq!(mismatch.category, "ExternalMetadataChanged");
    assert_eq!(session.continuity_head(), Some(1));
    cleanup(&root);
}

#[test]
fn continuity_own_output_satisfying_captured_absence_refuses() {
    let root = scratch("continuity-own-absence");
    let run = root.join("run");
    std::fs::create_dir_all(&run).expect("run");
    std::fs::write(run.join("main.tex"), ABSENCE_SOURCE).expect("source");
    let session = open_continuity(&run);
    let (mut original, snapshot) = paused_continuity(&session, disk_request());
    original.try_continue().expect("continue");
    let p0 = original.commit().expect("P0 commit");
    assert_eq!(p0.continuity_head, Some(1));
    assert!(run.join("main.side").is_file());

    let edited = std::fs::read_to_string(run.join("main.tex")).expect("source");
    std::fs::write(
        run.join("main.tex"),
        edited
            .replace("EDITION-0", "EDITION-1")
            .replace("Second page text.", "Second page edited text."),
    )
    .expect("edit");
    session
        .request_source_revision(&disk_request())
        .expect("edit request");
    let error = match snapshot.admit_main_suffix_edit(&session, EditedInput::Disk) {
        Ok(_) => panic!("own output satisfying absence must refuse"),
        Err(error) => error,
    };
    let mismatch = match error {
        EditAdmissionError::ReadsetChanged(mismatch) => mismatch,
        other => panic!("unexpected admission error {other:?}"),
    };
    assert_eq!(mismatch.category, "AbsenceBecamePresent");
    assert_eq!(session.continuity_head(), Some(1));
    cleanup(&root);
}

#[test]
fn continuity_source_request_scope_and_digest_mismatch_refuse() {
    let dir = scratch("continuity-source-scope");
    write_main(&dir);
    let session = open_continuity(&dir);
    session
        .request_source_revision(&disk_request())
        .expect("first document key");
    assert_eq!(session.continuity_request_epoch(), Some(1));
    let mut wrong_path = disk_request();
    wrong_path.source = SourceInput::Disk {
        path: "other.tex".into(),
    };
    assert!(matches!(
        session.request_source_revision(&wrong_path),
        Err(ContinuityError::ScopeChanged { .. })
    ));
    let mut wrong_job = disk_request();
    wrong_job.job_name = Some("other".into());
    assert!(matches!(
        session.request_source_revision(&wrong_job),
        Err(ContinuityError::ScopeChanged { .. })
    ));
    assert!(matches!(
        session.request_source_revision(&memory_request(SOURCE)),
        Err(ContinuityError::ScopeChanged { .. })
    ));
    assert_eq!(session.continuity_request_epoch(), Some(1));
    assert_eq!(session.continuity_head(), Some(0));
    cleanup(&dir);
}

#[test]
fn continuity_memory_request_digest_mismatch_refuses_admission() {
    let root = scratch("continuity-digest-mismatch");
    let run = seeded_two_page_run(&root);
    let session = open_continuity(&run);
    let (mut original, snapshot) = paused_continuity(&session, memory_request(TWO_PAGE));
    original.try_continue().expect("continue");
    let p0 = original.commit().expect("P0 commit");
    assert_eq!(p0.continuity_head, Some(1));
    let pdf = std::fs::read(run.join("main.pdf")).expect("pdf");

    let requested = String::from_utf8(TWO_PAGE.to_vec())
        .expect("utf8")
        .replace("Second page text.", "Second page edited text.");
    let actual = String::from_utf8(TWO_PAGE.to_vec())
        .expect("utf8")
        .replace("Second page text.", "Second page other text.");
    session
        .request_source_revision(&memory_request(requested.as_bytes()))
        .expect("edit request");
    let error =
        match snapshot.admit_main_suffix_edit(&session, EditedInput::Memory(actual.as_bytes())) {
            Ok(_) => panic!("digest mismatch must refuse admission"),
            Err(error) => error,
        };
    assert!(matches!(
        error,
        EditAdmissionError::Continuity(ContinuityError::SourceRequestMismatch(_))
    ));
    assert_eq!(std::fs::read(run.join("main.pdf")).expect("pdf"), pdf);
    assert_eq!(session.continuity_head(), Some(1));
    cleanup(&root);
}

#[test]
fn continuity_hardlink_output_to_main_refused() {
    let dir = scratch("continuity-main-hardlink");
    write_main(&dir);
    std::fs::hard_link(dir.join("main.tex"), dir.join("alias.tex")).expect("hardlink");
    std::fs::write(
        dir.join("main.tex"),
        b"\\documentclass{article}\n\\begin{document}\n\
          \\newwrite\\bad\\immediate\\openout\\bad=alias.tex\
          \\immediate\\write\\bad{overwritten}\n\\end{document}\n",
    )
    .expect("source");
    let original = std::fs::read(dir.join("main.tex")).expect("source bytes");
    let session = open_continuity(&dir);
    let mut attempt = session.start(disk_request()).expect("start");
    attempt.try_run().expect("run");
    let error = attempt.commit().expect_err("hardlink alias must refuse");
    assert!(matches!(
        error,
        CommitError::ContinuityRefused { .. }
    ));
    assert_eq!(
        std::fs::read(dir.join("main.tex")).expect("source bytes"),
        original
    );
    assert_eq!(session.continuity_head(), Some(0));
    cleanup(&dir);
}

#[test]
fn continuity_real_article_02010_control() {
    let Some(article) = std::env::var_os("LRS_CONTINUITY_REAL_ARTICLE")
        .map(PathBuf::from)
        .or_else(|| {
            let path = PathBuf::from(
                "/home/philip/.cache/latex-rs-perf-fontfor-2026-11-14/verification/runs/arxiv-2401.02010/candidate",
            );
            path.is_dir().then_some(path)
        })
    else {
        eprintln!("skipping real-article control: 02010 candidate unavailable");
        return;
    };
    if !article.join("main.tex").is_file() {
        eprintln!("skipping real-article control: main.tex unavailable");
        return;
    }
    let root = scratch("continuity-real-02010");
    let run = root.join("run");
    copy_tree_preserving(&article, &run);
    let session = open_continuity(&run);
    let (mut original, snapshot) = paused_continuity(&session, disk_request());
    let fingerprint = snapshot.fingerprint();
    let oracle_dir = root.join("oracle0");
    copy_tree_preserving(&run, &oracle_dir);
    let oracle = run_clean_oracle(&oracle_dir);
    original.try_continue().expect("continue real article");
    let artifacts0 = artifacts(&mut original);
    let terminal0 = terminal(&original);
    let p0 = match original.commit() {
        Ok(committed) => committed,
        Err(error) => panic!("real-article P0 continuity commit failed: {error:?}"),
    };
    let candidate = PassEvidence {
        artifacts: artifacts0,
        terminal: terminal0,
        status: p0.status,
        durable: durable_from_commit(&run, &p0.files),
        inventory: inventory(&run),
    };
    assert_same_pass(&candidate, &oracle, "02010 P0");
    assert_eq!(p0.continuity_head, Some(1));

    let source = std::fs::read_to_string(run.join("main.tex")).expect("real source");
    let edited = source.replace(
        "\\end{document}",
        "\\medskip\nContinuity real-article edited text.\n\\end{document}",
    );
    assert_ne!(edited, source, "real-article edit must be applied");
    std::fs::write(run.join("main.tex"), edited).expect("edited real source");
    session
        .request_source_revision(&disk_request())
        .expect("real edit request");
    let error = match snapshot.admit_main_suffix_edit(&session, EditedInput::Disk) {
        Ok(_) => panic!("real old-C reuse after true input generation must refuse"),
        Err(error) => error,
    };
    assert!(
        matches!(
            error,
            EditAdmissionError::ReadsetChanged(_) | EditAdmissionError::Continuity(_)
        ),
        "unexpected real-article refusal {error:?}"
    );
    assert_eq!(session.continuity_head(), Some(1));
    assert_eq!(snapshot.fingerprint(), fingerprint);

    // Recovery is an ordinary fresh pass plus a new continuity checkpoint,
    // never a reset of the old pass.
    let fresh = Session::new(
        &PathBuf::from(format_path().expect("format")),
        &run,
        plain_profile(),
    )
    .expect("real fresh session");
    let mut attempt = start(&fresh, "main.tex", "main");
    let status = attempt.try_run().expect("real fresh run");
    assert!(!status.exit_failure, "real fresh pass failed");
    attempt.commit().expect("real fresh commit");
    let fresh_continuity = open_continuity(&run);
    let (fresh_attempt, fresh_snapshot) = paused_continuity(&fresh_continuity, disk_request());
    assert!(fresh_snapshot.continuity.is_some());
    drop(fresh_attempt);
    cleanup(&root);
}

#[test]
fn continuity_actual_commit_unexpected_entry_marks_unknown() {
    let dir = scratch("continuity-actual-entry");
    write_main(&dir);
    let intruder = dir.join("intruder.txt");
    let session = open_continuity(&dir);
    let mut attempt = session.start(disk_request()).expect("continuity start");
    attempt.try_run().expect("run");
    attempt.inject_continuity_entry_after_publish(intruder.clone());
    let error = attempt
        .commit()
        .expect_err("unexpected entry must be Unknown");
    assert!(matches!(error, CommitError::ContinuityUnknown { .. }));
    assert_eq!(session.continuity_head(), Some(0));
    assert!(matches!(
        session.continuity_owner().expect("owner").borrow().state(),
        PublicationOwnerState::Unknown(_)
    ));
    assert!(intruder.is_file());
    assert!(
        dir.join("main.pdf").is_file(),
        "all writes completed before the post-write delta refusal"
    );
    cleanup(&dir);
}

#[test]
fn continuity_replaced_output_parent_refuses_before_write() {
    let dir = scratch("continuity-parent-replace");
    std::fs::create_dir_all(dir.join("sub")).expect("sub");
    std::fs::write(
        dir.join("main.tex"),
        b"\\documentclass{article}\n\\nofiles\n\
          \\newwrite\\subside\n\\immediate\\openout\\subside=sub/side.txt\n\
          \\immediate\\write\\subside{PREFIX-SIDE}\n\
          \\begin{document}\nFirst page text.\n\\newpage\n\
          \\immediate\\write\\subside{EDITION-0}\nSecond page text.\n\\end{document}\n",
    )
    .expect("source");
    let session = open_continuity(&dir);
    let (mut original, snapshot) = paused_continuity(&session, disk_request());
    original.try_continue().expect("continue");
    let p0 = original.commit().expect("P0 commit");
    assert_eq!(p0.continuity_head, Some(1));
    assert!(dir.join("sub/side.txt").is_file());

    let source = std::fs::read_to_string(dir.join("main.tex")).expect("source");
    std::fs::write(
        dir.join("main.tex"),
        source
            .replace("EDITION-0", "EDITION-1")
            .replace("Second page text.", "Second page edited text."),
    )
    .expect("edit");
    session
        .request_source_revision(&disk_request())
        .expect("edit request");
    let admission = snapshot
        .admit_main_suffix_edit(&session, EditedInput::Disk)
        .expect("admission");
    let mut branch = snapshot.instantiate_edited(admission).expect("branch");
    std::fs::rename(dir.join("sub"), dir.join("sub-old")).expect("move parent");
    std::fs::create_dir_all(dir.join("sub")).expect("new parent");
    branch.try_continue().expect("continue branch");
    let error = branch
        .commit()
        .expect_err("replaced parent must refuse before write");
    assert!(matches!(
        error,
        CommitError::EditEpochChanged { .. }
            | CommitError::ContinuityRefused { .. }
            | CommitError::Preflight { .. }
    ));
    assert!(!dir.join("sub/side.txt").exists());
    assert_eq!(session.continuity_head(), Some(1));
    cleanup(&dir);
}

#[test]
fn continuity_output_hardlink_refuses_before_write() {
    let dir = scratch("continuity-output-hardlink");
    write_main(&dir);
    std::fs::write(dir.join("main.log"), b"old log\n").expect("log");
    std::fs::hard_link(dir.join("main.log"), dir.join("alias.log")).expect("hardlink");
    let session = open_continuity(&dir);
    let mut attempt = session.start(disk_request()).expect("start");
    attempt.try_run().expect("run");
    let error = attempt.commit().expect_err("hardlink output must refuse");
    assert!(matches!(
        error,
        CommitError::ContinuityRefused { .. } | CommitError::Preflight { .. }
    ));
    assert_eq!(
        std::fs::read(dir.join("main.log")).expect("log"),
        b"old log\n"
    );
    assert!(!dir.join("main.pdf").exists());
    assert_eq!(session.continuity_head(), Some(0));
    cleanup(&dir);
}

#[test]
fn continuity_p2_independent_oracle_p0_p1_p2() {
    let root = scratch("continuity-p2-oracle");
    let run = root.join("run");
    std::fs::create_dir_all(&run).expect("run dir");
    std::fs::write(run.join("main.tex"), P2_SOURCE).expect("main source");
    std::fs::write(run.join("continuity-seed.tex"), P2_SEED).expect("seed source");
    let session = open_continuity(&run);
    let mut original = session.start(disk_request()).expect("continuity start");
    match original
        .try_run_until(SnapshotBoundary::AfterFirstShipout)
        .expect("pause")
    {
        RunUntil::Paused(_) => {}
        RunUntil::Finished(status) => panic!("finished before checkpoint: {status:?}"),
    }
    let snapshot = original.snapshot().expect("continuity snapshot");
    let capture_fingerprint = snapshot.fingerprint();
    let capture_id = Arc::clone(&snapshot.capture_id);
    let continuity = snapshot.continuity.as_ref().expect("continuity binding");
    assert_eq!(continuity.capture_request_epoch, 1);
    assert_eq!(continuity.capture_head, 0);
    assert_eq!(session.continuity_head(), Some(0));

    // P0 oracle is copied from the actual pre-publication filesystem before
    // any original publication write.  The production directory is never
    // restored or cleaned.
    let prepass0 = inventory(&run);
    let oracle0_dir = root.join("oracle0");
    copy_tree_preserving(&run, &oracle0_dir);
    let oracle0 = run_clean_oracle(&oracle0_dir);
    original.try_continue().expect("continue original");
    let artifacts0 = artifacts(&mut original);
    let terminal0 = terminal(&original);
    let p0 = original.commit().expect("P0 continuity commit");
    let candidate0 = PassEvidence {
        artifacts: artifacts0,
        terminal: terminal0,
        status: p0.status,
        durable: durable_from_commit(&run, &p0.files),
        inventory: inventory(&run),
    };
    assert_same_pass(&candidate0, &oracle0, "P0");
    assert_eq!(p0.continuity_head, Some(1));
    assert_eq!(session.continuity_head(), Some(1));
    let side_inode0 = inode_of(&run.join("main.side"));
    let side0 = artifact_named(&candidate0.artifacts, "main.side");
    assert!(String::from_utf8_lossy(side0).contains("PREFIX-SIDE"));
    assert!(String::from_utf8_lossy(side0).contains("EDITION-0-SEED-INPUT"));
    save_pass_evidence("p0", &candidate0, &prepass0);
    save_pass_evidence("oracle0", &oracle0, &prepass0);

    // First distinct edited publication.
    let source = std::fs::read_to_string(run.join("main.tex")).expect("source");
    std::fs::write(
        run.join("main.tex"),
        source
            .replace("EDITION-0", "EDITION-1")
            .replace("Second page text.", "Second page edited text."),
    )
    .expect("E1 source");
    let prepass1 = inventory(&run);
    let oracle1_dir = root.join("oracle1");
    copy_tree_preserving(&run, &oracle1_dir);
    let oracle1 = run_clean_oracle(&oracle1_dir);
    session
        .request_source_revision(&disk_request())
        .expect("E1 explicit request");
    assert_eq!(session.continuity_request_epoch(), Some(2));
    let admission1 = snapshot
        .admit_main_suffix_edit(&session, EditedInput::Disk)
        .expect("E1 continuity admission");
    assert!(Arc::ptr_eq(&admission1.snapshot_id, &capture_id));
    let ticket1 = admission1
        .continuity
        .as_ref()
        .expect("E1 bound ticket")
        .ticket
        .clone();
    assert_eq!(ticket1.request_epoch(), 2);
    assert_eq!(ticket1.expected_head(), 1);
    let mut branch1 = snapshot
        .instantiate_edited(admission1)
        .expect("instantiate E1");
    branch1.try_continue().expect("continue E1");
    let artifacts1 = artifacts(&mut branch1);
    let terminal1 = terminal(&branch1);
    let p1 = branch1.commit().expect("P1 continuity commit");
    let candidate1 = PassEvidence {
        artifacts: artifacts1,
        terminal: terminal1,
        status: p1.status,
        durable: durable_from_commit(&run, &p1.files),
        inventory: inventory(&run),
    };
    assert_same_pass(&candidate1, &oracle1, "E1");
    assert_eq!(p1.continuity_head, Some(2));
    assert_eq!(session.continuity_head(), Some(2));
    assert_eq!(inode_of(&run.join("main.side")), side_inode0);
    let side1 = artifact_named(&candidate1.artifacts, "main.side");
    assert!(String::from_utf8_lossy(side1).contains("EDITION-1-SEED-INPUT"));
    save_pass_evidence("e1", &candidate1, &prepass1);
    save_pass_evidence("oracle1", &oracle1, &prepass1);

    // Second distinct edited publication from the SAME immutable C.
    let source = std::fs::read_to_string(run.join("main.tex")).expect("source");
    std::fs::write(
        run.join("main.tex"),
        source
            .replace("EDITION-1", "EDITION-2")
            .replace("Second page edited text.", "Second page alternate text."),
    )
    .expect("E2 source");
    let prepass2 = inventory(&run);
    let oracle2_dir = root.join("oracle2");
    copy_tree_preserving(&run, &oracle2_dir);
    let oracle2 = run_clean_oracle(&oracle2_dir);
    session
        .request_source_revision(&disk_request())
        .expect("E2 explicit request");
    assert_eq!(session.continuity_request_epoch(), Some(3));
    let admission2 = snapshot
        .admit_main_suffix_edit(&session, EditedInput::Disk)
        .expect("E2 continuity admission");
    assert!(Arc::ptr_eq(&admission2.snapshot_id, &capture_id));
    let ticket2 = admission2
        .continuity
        .as_ref()
        .expect("E2 bound ticket")
        .ticket
        .clone();
    assert_eq!(ticket2.request_epoch(), 3);
    assert_eq!(ticket2.expected_head(), 2);
    let mut branch2 = snapshot
        .instantiate_edited(admission2)
        .expect("instantiate E2");
    branch2.try_continue().expect("continue E2");
    let artifacts2 = artifacts(&mut branch2);
    let terminal2 = terminal(&branch2);
    let p2 = branch2.commit().expect("P2 continuity commit");
    let candidate2 = PassEvidence {
        artifacts: artifacts2,
        terminal: terminal2,
        status: p2.status,
        durable: durable_from_commit(&run, &p2.files),
        inventory: inventory(&run),
    };
    assert_same_pass(&candidate2, &oracle2, "E2");
    assert_eq!(p2.continuity_head, Some(3));
    assert_eq!(session.continuity_head(), Some(3));
    assert_eq!(inode_of(&run.join("main.side")), side_inode0);
    let side2 = artifact_named(&candidate2.artifacts, "main.side");
    assert!(String::from_utf8_lossy(side2).contains("EDITION-2-SEED-INPUT"));
    save_pass_evidence("e2", &candidate2, &prepass2);
    save_pass_evidence("oracle2", &oracle2, &prepass2);

    let pdf0 = artifact_named(&candidate0.artifacts, "main.pdf");
    let pdf1 = artifact_named(&candidate1.artifacts, "main.pdf");
    let pdf2 = artifact_named(&candidate2.artifacts, "main.pdf");
    assert_ne!(pdf0, pdf1);
    assert_ne!(pdf1, pdf2);
    for (label, terminal) in [
        ("P0", &candidate0.terminal),
        ("P1", &candidate1.terminal),
        ("P2", &candidate2.terminal),
    ] {
        let count = |needle: &[u8]| {
            terminal
                .windows(needle.len())
                .filter(|window| *window == needle)
                .count()
        };
        assert_eq!(
            count(b"CONTINUITY-PREFIX-ONCE"),
            1,
            "{label}: hidden prefix replay"
        );
        assert_eq!(
            count(b"CONTINUITY-EVERYJOB-REPLAY"),
            0,
            "{label}: everyjob/startup replay"
        );
    }
    assert_eq!(
        snapshot.fingerprint(),
        capture_fingerprint,
        "immutable C changed during publications"
    );
    assert!(Arc::ptr_eq(&snapshot.capture_id, &capture_id));
    cleanup(&root);
}

#[test]
fn continuity_pre_admission_owned_tamper_refuses() {
    let root = scratch("continuity-pre-tamper");
    let run = seeded_two_page_run(&root);
    let session = open_continuity(&run);
    let mut original = session.start(disk_request()).expect("continuity start");
    match original
        .try_run_until(SnapshotBoundary::AfterFirstShipout)
        .expect("pause")
    {
        RunUntil::Paused(_) => {}
        RunUntil::Finished(status) => panic!("finished before checkpoint: {status:?}"),
    }
    let snapshot = original.snapshot().expect("continuity snapshot");
    original.try_continue().expect("continue original");
    let p0 = original.commit().expect("P0 commit");
    assert_eq!(p0.continuity_head, Some(1));
    tamper_same_size_inode(&run.join("main.pdf"));

    let edited = std::fs::read_to_string(run.join("main.tex")).expect("edited source");
    std::fs::write(
        run.join("main.tex"),
        edited.replace("Second page text.", "Second page edited text."),
    )
    .expect("edited source");
    session
        .request_source_revision(&disk_request())
        .expect("explicit edited request");
    let error = match snapshot.admit_main_suffix_edit(&session, EditedInput::Disk) {
        Ok(_) => panic!("tampered owned output unexpectedly admitted"),
        Err(error) => error,
    };
    assert!(matches!(
        error,
        EditAdmissionError::ReadsetChanged(_) | EditAdmissionError::Continuity(_)
    ));
    assert_eq!(session.continuity_head(), Some(1));
    cleanup(&root);
}

#[test]
fn continuity_post_admission_owned_tamper_refuses_before_write() {
    let root = scratch("continuity-post-tamper");
    let run = seeded_two_page_run(&root);
    let session = open_continuity(&run);
    let mut original = session.start(disk_request()).expect("continuity start");
    match original
        .try_run_until(SnapshotBoundary::AfterFirstShipout)
        .expect("pause")
    {
        RunUntil::Paused(_) => {}
        RunUntil::Finished(status) => panic!("finished before checkpoint: {status:?}"),
    }
    let snapshot = original.snapshot().expect("continuity snapshot");
    original.try_continue().expect("continue original");
    let p0 = original.commit().expect("P0 commit");
    assert_eq!(p0.continuity_head, Some(1));

    let edited = std::fs::read_to_string(run.join("main.tex")).expect("edited source");
    std::fs::write(
        run.join("main.tex"),
        edited.replace("Second page text.", "Second page edited text."),
    )
    .expect("edited source");
    session
        .request_source_revision(&disk_request())
        .expect("explicit edited request");
    let admission = snapshot
        .admit_main_suffix_edit(&session, EditedInput::Disk)
        .expect("continuity admission");
    let mut branch = snapshot
        .instantiate_edited(admission)
        .expect("edited branch");
    tamper_same_size_inode(&run.join("main.pdf"));
    let tampered = std::fs::read(run.join("main.pdf")).expect("tampered bytes");
    branch.try_continue().expect("continue edited branch");
    let error = branch
        .commit()
        .expect_err("post-admission tamper must refuse");
    assert!(matches!(
        error,
        CommitError::EditEpochChanged { .. } | CommitError::ContinuityRefused { .. }
    ));
    assert_eq!(
        std::fs::read(run.join("main.pdf")).expect("durable pdf"),
        tampered,
        "refusal must not repair or overwrite the external tamper"
    );
    assert_eq!(session.continuity_head(), Some(1));
    cleanup(&root);
}

#[test]
fn continuity_main_source_output_alias_refused() {
    let dir = scratch("continuity-main-alias");
    std::fs::write(
        dir.join("main.tex"),
        b"\\documentclass{article}\n\\begin{document}\n\
          \\newwrite\\bad\\immediate\\openout\\bad=main.tex\
          \\immediate\\write\\bad{overwritten}\n\\end{document}\n",
    )
    .expect("source");
    let original = std::fs::read(dir.join("main.tex")).expect("source bytes");
    let session = open_continuity(&dir);
    let mut attempt = session.start(disk_request()).expect("continuity start");
    attempt.try_run().expect("run");
    let error = attempt
        .commit()
        .expect_err("main source output must refuse");
    assert!(
        matches!(
            error,
            CommitError::ContinuityRefused { .. }
        ),
        "unexpected error {error:?}"
    );
    assert_eq!(
        std::fs::read(dir.join("main.tex")).expect("source bytes"),
        original,
        "the main source must never be overwritten by an output role"
    );
    assert_eq!(session.continuity_head(), Some(0));
    cleanup(&dir);
}


#[test]
fn continuity_uncovered_outputs_refuse_before_any_publication() {
    use std::os::unix::fs::symlink;
    for kind in ["absent-outside", "existing-outside", "symlink-parent"] {
        let root = scratch(kind);
        let run = root.join("run");
        let outside = root.join("outside");
        std::fs::create_dir_all(&run).expect("run");
        std::fs::create_dir_all(&outside).expect("outside");
        let output = if kind == "symlink-parent" {
            let actual = run.join("actual");
            std::fs::create_dir(&actual).expect("actual parent");
            symlink(&actual, run.join("alias")).expect("parent alias");
            run.join("alias/rejected.side")
        } else {
            outside.join("rejected.side")
        };
        if kind == "existing-outside" {
            std::fs::write(&output, b"KEEP").expect("existing outside");
        }
        let source = format!(
            "\\documentclass{{article}}\n\\nofiles\n\\begin{{document}}\n\\newwrite\\bad\n\\immediate\\openout\\bad={}\n\\immediate\\write\\bad{{CHANGED}}\nCovered output refusal.\n\\end{{document}}\n",
            output.display()
        );
        std::fs::write(run.join("main.tex"), source).expect("source");
        std::fs::write(run.join("main.log"), b"OLD LOG").expect("old log");
        std::fs::write(run.join("main.pdf"), b"OLD PDF").expect("old PDF");
        let session = open_continuity(&run);
        let mut attempt = session.start(disk_request()).expect("start");
        attempt.try_run().expect("run");
        let epoch = session.continuity_request_epoch();
        let error = attempt.commit().expect_err("uncovered publication must refuse");
        assert!(matches!(error, CommitError::ContinuityRefused { .. }), "{kind}: {error:?}");
        assert_eq!(std::fs::read(run.join("main.log")).unwrap(), b"OLD LOG");
        assert_eq!(std::fs::read(run.join("main.pdf")).unwrap(), b"OLD PDF");
        if kind == "existing-outside" {
            assert_eq!(std::fs::read(&output).unwrap(), b"KEEP");
        } else {
            assert!(!output.exists());
        }
        assert_eq!(session.continuity_head(), Some(0));
        assert_eq!(session.continuity_request_epoch(), epoch);
        cleanup(&root);
    }
}

#[test]
fn continuity_root_replacement_preserving_children_refuses_at_every_stage() {
    for stage in ["before-admission", "before-rebind", "before-commit"] {
        let root = scratch(stage);
        let run = root.join("run");
        std::fs::create_dir_all(&run).unwrap();
        std::fs::write(run.join("main.tex"), TWO_PAGE).unwrap();
        let session = open_continuity(&run);
        let (mut original, snapshot) = paused_continuity(&session, disk_request());
        original.try_continue().unwrap();
        original.commit().expect("original publication");
        let edited = String::from_utf8(TWO_PAGE.to_vec()).unwrap()
            .replace("Second page text.", "Root replacement edit.");
        std::fs::write(run.join("main.tex"), &edited).unwrap();
        session.request_source_revision(&disk_request()).unwrap();
        let replace = || {
            let before = inventory(&run);
            let identity = inode_of(&run);
            let old = root.join("old-root");
            std::fs::rename(&run, &old).unwrap();
            std::fs::create_dir(&run).unwrap();
            for entry in std::fs::read_dir(&old).unwrap() {
                let entry = entry.unwrap();
                std::fs::rename(entry.path(), run.join(entry.file_name())).unwrap();
            }
            assert_ne!(inode_of(&run), identity);
            assert_eq!(inventory(&run), before, "all child facts preserved");
            before
        };
        let before;
        if stage == "before-admission" {
            before = replace();
            let error = snapshot.admit_main_suffix_edit(&session, EditedInput::Disk)
                .err().expect("replacement must refuse admission");
            assert!(format!("{error:?}").contains("root identity"), "{error:?}");
        } else {
            let admission = snapshot.admit_main_suffix_edit(&session, EditedInput::Disk).unwrap();
            if stage == "before-rebind" {
                before = replace();
                let error = snapshot.instantiate_edited(admission)
                    .err().expect("replacement must refuse rebinding");
                assert!(format!("{error:?}").contains("root identity"), "{error:?}");
            } else {
                let mut branch = snapshot.instantiate_edited(admission).unwrap();
                branch.try_continue().unwrap();
                before = replace();
                let error = branch.commit().expect_err("replacement must refuse commit");
                assert!(matches!(error, CommitError::EditEpochChanged { .. }
                    | CommitError::ContinuityRefused { .. }), "{error:?}");
            }
        }
        assert_eq!(inventory(&run), before, "no publication or repair");
        assert_eq!(session.continuity_head(), Some(1));
        assert_eq!(session.continuity_request_epoch(), Some(2));
        assert!(!matches!(session.continuity_owner().unwrap().borrow().state(),
            PublicationOwnerState::Unknown(_)));
        cleanup(&root);
    }
}

#[test]
fn continuity_field_sensitive_normal_aux_c_p0_e1_e2() {
    if format_path().is_none() {
        return;
    }
    let root = scratch("continuity-field-sensitive-aux");
    let run = seeded_run(&root, NORMAL_TWO_PAGE);
    let session = open_field_sensitive_continuity(&run);
    let (mut original, snapshot) = paused_continuity(&session, disk_request());
    let capture_fingerprint = snapshot.fingerprint();
    let capture_id = Arc::clone(&snapshot.capture_id);
    let continuity = snapshot.continuity.as_ref().expect("continuity binding");
    assert_eq!(continuity.capture_request_epoch, 1);
    assert_eq!(continuity.capture_head, 0);
    assert!(snapshot
        .vm
        .host
        .observation_ledger()
        .expect("snapshot ledger")
        .entries()
        .iter()
        .any(|event| matches!(event, Observation::MetaProbe { .. })));

    // P0: actual prepass directory copied to a clean ordinary oracle.
    let prepass0 = inventory(&run);
    let oracle0_dir = root.join("oracle0");
    copy_tree_preserving(&run, &oracle0_dir);
    let oracle0 = run_clean_oracle(&oracle0_dir);
    original.try_continue().expect("continue P0");
    let artifacts0 = artifacts(&mut original);
    let terminal0 = terminal(&original);
    let p0 = original.commit().expect("P0 commit");
    let candidate0 = PassEvidence {
        artifacts: artifacts0,
        terminal: terminal0,
        status: p0.status,
        durable: durable_from_commit(&run, &p0.files),
        inventory: inventory(&run),
    };
    assert_same_pass(&candidate0, &oracle0, "field-sensitive P0");
    assert_eq!(p0.continuity_head, Some(1));
    let aux0 = artifact_named(&candidate0.artifacts, "main.aux").to_vec();
    assert!(!aux0.is_empty());
    save_pass_evidence("field-sensitive-p0", &candidate0, &prepass0);
    save_pass_evidence("field-sensitive-oracle0", &oracle0, &prepass0);

    let mut candidate_aux = vec![aux0];
    let mut pdfs = vec![artifact_named(&candidate0.artifacts, "main.pdf").to_vec()];
    for (index, (old, new, head, epoch)) in [
        (
            "Second page text.",
            "Second page edited text.",
            2,
            2,
        ),
        (
            "Second page edited text.",
            "Second page alternate text.",
            3,
            3,
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let source = std::fs::read_to_string(run.join("main.tex")).expect("source");
        std::fs::write(run.join("main.tex"), source.replace(old, new)).expect("edit");
        let prepass = inventory(&run);
        let oracle_dir = root.join(format!("oracle{}", index + 1));
        copy_tree_preserving(&run, &oracle_dir);
        let oracle = run_clean_oracle(&oracle_dir);
        session
            .request_source_revision(&disk_request())
            .expect("explicit request");
        assert_eq!(session.continuity_request_epoch(), Some(epoch));
        let admission = snapshot
            .admit_main_suffix_edit(&session, EditedInput::Disk)
            .expect("field-sensitive continuity admission");
        assert!(Arc::ptr_eq(&admission.snapshot_id, &capture_id));
        let ticket = admission
            .continuity
            .as_ref()
            .expect("bound ticket")
            .ticket
            .clone();
        assert_eq!(ticket.request_epoch(), epoch);
        assert_eq!(ticket.expected_head(), head - 1);
        let mut branch = snapshot
            .instantiate_edited(admission)
            .expect("instantiate edited branch");
        branch.try_continue().expect("continue edited branch");
        let artifacts = artifacts(&mut branch);
        let terminal_bytes = terminal(&branch);
        let committed = branch.commit().expect("edited commit");
        let candidate = PassEvidence {
            artifacts,
            terminal: terminal_bytes,
            status: committed.status,
            durable: durable_from_commit(&run, &committed.files),
            inventory: inventory(&run),
        };
        let label = format!("field-sensitive E{}", index + 1);
        assert_same_pass(&candidate, &oracle, &label);
        assert_eq!(committed.continuity_head, Some(head));
        assert_eq!(session.continuity_head(), Some(head));
        let aux = artifact_named(&candidate.artifacts, "main.aux").to_vec();
        candidate_aux.push(aux);
        pdfs.push(artifact_named(&candidate.artifacts, "main.pdf").to_vec());
        save_pass_evidence(&format!("field-sensitive-e{}", index + 1), &candidate, &prepass);
        save_pass_evidence(&format!("field-sensitive-oracle{}", index + 1), &oracle, &prepass);
    }
    assert!(candidate_aux.windows(2).all(|pair| pair[0] == pair[1]));
    assert!(run.join("main.aux").is_file());
    assert_eq!(std::fs::read(run.join("main.aux")).unwrap(), candidate_aux[0]);
    assert_ne!(pdfs[0], pdfs[1]);
    assert_ne!(pdfs[1], pdfs[2]);
    assert_eq!(snapshot.fingerprint(), capture_fingerprint);
    assert!(Arc::ptr_eq(&snapshot.capture_id, &capture_id));
    cleanup(&root);
}

const SCALAR_SIZE_SOURCE: &[u8] = b"\\documentclass{article}\n\
\\typeout{SCALAR-SIZE:\\pdffilesize{scalar-stamp.tex}}\n\
\\begin{document}\nFirst page text.\n\\newpage\nSecond page text.\n\\end{document}\n";
const SCALAR_DATE_SOURCE: &[u8] = b"\\documentclass{article}\n\
\\typeout{SCALAR-DATE:\\pdffilemoddate{scalar-stamp.tex}}\n\
\\begin{document}\nFirst page text.\n\\newpage\nSecond page text.\n\\end{document}\n";

fn seeded_run_env(root: &Path, source: &[u8], env: &[(String, String)]) -> PathBuf {
    let baseline = root.join("baseline");
    std::fs::create_dir_all(&baseline).expect("baseline");
    std::fs::write(baseline.join("main.tex"), source).expect("source");
    let session = Session::new_with_env_overrides(
        &PathBuf::from(format_path().expect("format")),
        &baseline,
        plain_profile(),
        env.to_vec(),
    )
    .expect("seed session");
    let mut seed = session.start(disk_request()).expect("seed start");
    seed.try_run().expect("seed run");
    seed.commit().expect("seed commit");
    let run = root.join("run");
    copy_tree_preserving(&baseline, &run);
    run
}

fn open_field_sensitive_continuity_env(
    dir: &Path,
    env: &[(String, String)],
) -> Session {
    Session::new_with_env_overrides(
        &PathBuf::from(format_path().expect("format")),
        dir,
        field_sensitive_continuity_profile(),
        env.to_vec(),
    )
    .expect("field-sensitive continuity env session")
}

#[test]
fn continuity_field_sensitive_size_ignores_mtime_but_refuses_length_change() {
    if format_path().is_none() {
        return;
    }
    let root = scratch("continuity-field-sensitive-size");
    let external = root.join("external");
    std::fs::create_dir_all(&external).unwrap();
    let stamp = external.join("scalar-stamp.tex");
    std::fs::write(&stamp, b"12345678").unwrap();
    let env = vec![(
        "TEXINPUTS".to_string(),
        format!("{}:", external.display()),
    )];
    let run = seeded_run_env(&root, SCALAR_SIZE_SOURCE, &env);
    let session = open_field_sensitive_continuity_env(&run, &env);
    let (mut original, snapshot) = paused_continuity(&session, disk_request());
    let capture_fingerprint = snapshot.fingerprint();
    assert!(snapshot
        .vm
        .host
        .observation_ledger()
        .expect("ledger")
        .entries()
        .iter()
        .any(|event| matches!(
            event,
            Observation::MetaProbe {
                probe: super::observation::MetaProbeKind::Size { len: 8 },
                ..
            }
        )));
    original.try_continue().expect("continue P0");
    let p0 = original.commit().expect("P0 commit");
    assert_eq!(p0.continuity_head, Some(1));

    // Same length, changed mtime: the scalar size result is unchanged.
    let later = std::time::SystemTime::now() + std::time::Duration::from_secs(5);
    let file = std::fs::OpenOptions::new().write(true).open(&stamp).unwrap();
    file.set_times(std::fs::FileTimes::new().set_modified(later))
        .unwrap();
    let source = std::fs::read_to_string(run.join("main.tex")).unwrap();
    std::fs::write(
        run.join("main.tex"),
        source.replace("Second page text.", "Second page edited text."),
    )
    .unwrap();
    session
        .request_source_revision(&disk_request())
        .expect("E1 request");
    let admission = snapshot
        .admit_main_suffix_edit(&session, EditedInput::Disk)
        .expect("same-length mtime change must pass scalar admission");
    let mut branch = snapshot.instantiate_edited(admission).expect("E1 branch");
    branch.try_continue().expect("E1 continue");
    assert!(String::from_utf8_lossy(&terminal(&branch)).contains("SCALAR-SIZE:8"));
    let p1 = branch.commit().expect("E1 commit");
    assert_eq!(p1.continuity_head, Some(2));

    // Changed length refuses the actual scalar result; no durable write.
    std::fs::write(&stamp, b"1234").unwrap();
    let pdf_before = std::fs::read(run.join("main.pdf")).unwrap();
    let source = std::fs::read_to_string(run.join("main.tex")).unwrap();
    std::fs::write(
        run.join("main.tex"),
        source.replace("Second page edited text.", "Second page alternate text."),
    )
    .unwrap();
    session
        .request_source_revision(&disk_request())
        .expect("E2 request");
    let error = match snapshot.admit_main_suffix_edit(&session, EditedInput::Disk) {
        Ok(_) => panic!("changed length must refuse"),
        Err(error) => error,
    };
    match error {
        EditAdmissionError::ReadsetChanged(mismatch) => {
            assert_eq!(mismatch.category, "ExternalScalarSizeChanged")
        }
        other => panic!("unexpected admission error {other:?}"),
    }
    assert_eq!(session.continuity_head(), Some(2));
    assert_eq!(std::fs::read(run.join("main.pdf")).unwrap(), pdf_before);
    assert_eq!(snapshot.fingerprint(), capture_fingerprint);
    cleanup(&root);
}

#[test]
fn continuity_field_sensitive_moddate_none_fallback_refuses_mtime_transition() {
    if format_path().is_none() {
        return;
    }
    let root = scratch("continuity-field-sensitive-date");
    let external = root.join("external");
    std::fs::create_dir_all(&external).unwrap();
    let stamp = external.join("scalar-stamp.tex");
    std::fs::write(&stamp, b"12345678").unwrap();
    let pre_epoch =
        std::time::UNIX_EPOCH - std::time::Duration::from_secs(10);
    let file = std::fs::OpenOptions::new().write(true).open(&stamp).unwrap();
    file.set_times(std::fs::FileTimes::new().set_modified(pre_epoch))
        .unwrap();
    let env = vec![(
        "TEXINPUTS".to_string(),
        format!("{}:", external.display()),
    )];
    let run = seeded_run_env(&root, SCALAR_DATE_SOURCE, &env);
    let session = open_field_sensitive_continuity_env(&run, &env);
    let (mut original, snapshot) = paused_continuity(&session, disk_request());
    let capture_fingerprint = snapshot.fingerprint();
    assert!(snapshot
        .vm
        .host
        .observation_ledger()
        .expect("ledger")
        .entries()
        .iter()
        .any(|event| matches!(
            event,
            Observation::MetaProbe {
                probe: super::observation::MetaProbeKind::ModDate { mtime: None },
                ..
            }
        )));
    original.try_continue().expect("continue P0");
    let p0 = original.commit().expect("P0 commit");
    assert_eq!(p0.continuity_head, Some(1));

    // None means the primitive used its captured epoch; a now-usable mtime
    // changes the actual date result and must refuse.
    let later = std::time::SystemTime::now() + std::time::Duration::from_secs(5);
    let file = std::fs::OpenOptions::new().write(true).open(&stamp).unwrap();
    file.set_times(std::fs::FileTimes::new().set_modified(later))
        .unwrap();
    let source = std::fs::read_to_string(run.join("main.tex")).unwrap();
    std::fs::write(
        run.join("main.tex"),
        source.replace("Second page text.", "Second page edited text."),
    )
    .unwrap();
    session
        .request_source_revision(&disk_request())
        .expect("explicit request");
    let error = match snapshot.admit_main_suffix_edit(&session, EditedInput::Disk) {
        Ok(_) => panic!("None->Some date transition must refuse"),
        Err(error) => error,
    };
    match error {
        EditAdmissionError::ReadsetChanged(mismatch) => {
            assert_eq!(mismatch.category, "ExternalScalarDateChanged")
        }
        other => panic!("unexpected admission error {other:?}"),
    }
    assert_eq!(session.continuity_head(), Some(1));
    assert_eq!(snapshot.fingerprint(), capture_fingerprint);
    cleanup(&root);
}

#[test]
fn continuity_field_sensitive_late_size_change_refuses_at_commit() {
    if format_path().is_none() {
        return;
    }
    let root = scratch("continuity-field-sensitive-late");
    let external = root.join("external");
    std::fs::create_dir_all(&external).unwrap();
    let stamp = external.join("scalar-stamp.tex");
    std::fs::write(&stamp, b"12345678").unwrap();
    let env = vec![(
        "TEXINPUTS".to_string(),
        format!("{}:", external.display()),
    )];
    let run = seeded_run_env(&root, SCALAR_SIZE_SOURCE, &env);
    let session = open_field_sensitive_continuity_env(&run, &env);
    let (mut original, snapshot) = paused_continuity(&session, disk_request());
    original.try_continue().expect("continue P0");
    let p0 = original.commit().expect("P0 commit");
    assert_eq!(p0.continuity_head, Some(1));
    let pdf_before = std::fs::read(run.join("main.pdf")).unwrap();

    let source = std::fs::read_to_string(run.join("main.tex")).unwrap();
    std::fs::write(
        run.join("main.tex"),
        source.replace("Second page text.", "Second page edited text."),
    )
    .unwrap();
    session
        .request_source_revision(&disk_request())
        .expect("request");
    let admission = snapshot
        .admit_main_suffix_edit(&session, EditedInput::Disk)
        .expect("admission");
    let mut branch = snapshot.instantiate_edited(admission).expect("branch");
    branch.try_continue().expect("finish compile");
    // Change the scalar result after admission but before durable publication.
    std::fs::write(&stamp, b"1234").unwrap();
    let error = branch.commit().expect_err("late scalar change must refuse");
    match error {
        CommitError::EditEpochChanged { first } => {
            assert!(first.contains("ExternalScalarSizeChanged"), "{first}")
        }
        other => panic!("unexpected commit error {other:?}"),
    }
    assert_eq!(session.continuity_head(), Some(1));
    assert_eq!(std::fs::read(run.join("main.pdf")).unwrap(), pdf_before);
    cleanup(&root);
}

#[test]
fn continuity_field_sensitive_changed_aux_bytes_refuse_and_fresh_c2_recovers() {
    if format_path().is_none() {
        return;
    }
    let root = scratch("continuity-field-sensitive-changed-aux");
    let run = seeded_run(&root, NORMAL_TWO_PAGE);
    let session = open_field_sensitive_continuity(&run);
    let (mut original, snapshot) = paused_continuity(&session, disk_request());
    let capture_fingerprint = snapshot.fingerprint();
    original.try_continue().expect("continue P0");
    let p0 = original.commit().expect("P0 commit");
    assert_eq!(p0.continuity_head, Some(1));

    // Same length, different valid aux bytes: the Read/SourceOpen hashes, not
    // the scalar size probe, must refuse old C.
    let aux_path = run.join("main.aux");
    let aux_text = std::fs::read_to_string(&aux_path).unwrap();
    let replaced = aux_text.replacen("@abspage@last{2}", "@abspage@last{3}", 1);
    let changed = if replaced == aux_text {
        format!("{aux_text}\\relax\n")
    } else {
        replaced
    };
    assert_ne!(changed, aux_text);
    std::fs::write(&aux_path, changed).unwrap();
    let source = std::fs::read_to_string(run.join("main.tex")).unwrap();
    std::fs::write(
        run.join("main.tex"),
        source.replace("Second page text.", "Second page edited text."),
    )
    .unwrap();
    session
        .request_source_revision(&disk_request())
        .expect("request");
    let error = match snapshot.admit_main_suffix_edit(&session, EditedInput::Disk) {
        Ok(_) => panic!("changed aux bytes must refuse old C"),
        Err(error) => error,
    };
    let mismatch = match error {
        EditAdmissionError::ReadsetChanged(mismatch) => mismatch,
        other => panic!("unexpected admission error {other:?}"),
    };
    assert!(
        matches!(
            mismatch.category,
            "ExternalInputChanged"
                | "ExternalReadResultChanged"
                | "ExternalSourceChanged"
                | "ExternalSourceLinesChanged"
        ),
        "unexpected category {mismatch:?}"
    );
    assert_eq!(session.continuity_head(), Some(1));
    assert_eq!(snapshot.fingerprint(), capture_fingerprint);

    // Fresh ordinary pass over the actual current inputs, then a fresh C2.
    let fresh = Session::new(
        &PathBuf::from(format_path().expect("format")),
        &run,
        plain_profile(),
    )
    .expect("fresh ordinary session");
    let mut attempt = start(&fresh, "main.tex", "main");
    assert!(!attempt.try_run().expect("fresh ordinary run").exit_failure);
    attempt.commit().expect("fresh ordinary commit");
    assert!(run.join("main.aux").is_file());

    let fresh_continuity = open_field_sensitive_continuity(&run);
    let (fresh_attempt, fresh_snapshot) =
        paused_continuity(&fresh_continuity, disk_request());
    assert!(fresh_snapshot.continuity.is_some());
    let source = std::fs::read_to_string(run.join("main.tex")).unwrap();
    std::fs::write(
        run.join("main.tex"),
        source.replace("Second page edited text.", "Second page recovered text."),
    )
    .unwrap();
    fresh_continuity
        .request_source_revision(&disk_request())
        .expect("C2 request");
    let c2_admission = fresh_snapshot
        .admit_main_suffix_edit(&fresh_continuity, EditedInput::Disk)
        .expect("fresh C2 admission");
    assert!(c2_admission.continuity.is_some());
    drop(fresh_attempt);
    cleanup(&root);
}

const SCALAR_ABSENCE_SOURCE: &[u8] = b"\\documentclass{article}\n\
\\IfFileExists{scalar-gone.tex}{\\typeout{SCALAR-ABSENT-FILE-PRESENT}}{\\typeout{SCALAR-ABSENT-FILE-ABSENT}}\n\
\\begin{document}\nFirst page text.\n\\newpage\nSecond page text.\n\\end{document}\n";

#[test]
fn continuity_field_sensitive_lookup_absence_became_present_refuses() {
    if format_path().is_none() {
        return;
    }
    let root = scratch("continuity-field-sensitive-absence");
    let external = root.join("external");
    std::fs::create_dir_all(&external).unwrap();
    let env = vec![(
        "TEXINPUTS".to_string(),
        format!("{}:", external.display()),
    )];
    let run = seeded_run_env(&root, SCALAR_ABSENCE_SOURCE, &env);
    let session = open_field_sensitive_continuity_env(&run, &env);
    let (mut original, snapshot) = paused_continuity(&session, disk_request());
    assert!(snapshot
        .vm
        .host
        .observation_ledger()
        .expect("ledger")
        .entries()
        .iter()
        .any(|event| matches!(
            event,
            Observation::Lookup {
                request,
                absence: true,
                ..
            } if request == b"scalar-gone.tex"
        )));
    original.try_continue().expect("continue P0");
    let p0 = original.commit().expect("P0 commit");
    assert_eq!(p0.continuity_head, Some(1));

    std::fs::write(external.join("scalar-gone.tex"), b"now present").unwrap();
    let source = std::fs::read_to_string(run.join("main.tex")).unwrap();
    std::fs::write(
        run.join("main.tex"),
        source.replace("Second page text.", "Second page edited text."),
    )
    .unwrap();
    session
        .request_source_revision(&disk_request())
        .expect("request");
    let error = match snapshot.admit_main_suffix_edit(&session, EditedInput::Disk) {
        Ok(_) => panic!("absence became present must refuse"),
        Err(error) => error,
    };
    match error {
        EditAdmissionError::ReadsetChanged(mismatch) => {
            assert!(
                matches!(mismatch.category, "AbsenceBecamePresent" | "LookupBecamePresent"),
                "{mismatch:?}"
            )
        }
        other => panic!("unexpected admission error {other:?}"),
    }
    assert_eq!(session.continuity_head(), Some(1));
    cleanup(&root);
}

#[test]
fn continuity_field_sensitive_size_same_result_inode_replacement_passes() {
    if format_path().is_none() {
        return;
    }
    let root = scratch("continuity-field-sensitive-same-result-inode");
    let external = root.join("external");
    std::fs::create_dir_all(&external).unwrap();
    let stamp = external.join("scalar-stamp.tex");
    std::fs::write(&stamp, b"12345678").unwrap();
    let inode_before = inode_of(&stamp);
    let env = vec![(
        "TEXINPUTS".to_string(),
        format!("{}:", external.display()),
    )];
    let run = seeded_run_env(&root, SCALAR_SIZE_SOURCE, &env);
    let session = open_field_sensitive_continuity_env(&run, &env);
    let (mut original, snapshot) = paused_continuity(&session, disk_request());
    original.try_continue().expect("continue P0");
    let p0 = original.commit().expect("P0 commit");
    assert_eq!(p0.continuity_head, Some(1));

    // Same length/bytes, different inode: the size result is unchanged.
    let replacement = external.join("scalar-stamp.replacement");
    std::fs::write(&replacement, b"12345678").unwrap();
    std::fs::rename(&replacement, &stamp).unwrap();
    assert_ne!(inode_of(&stamp), inode_before);
    let source = std::fs::read_to_string(run.join("main.tex")).unwrap();
    std::fs::write(
        run.join("main.tex"),
        source.replace("Second page text.", "Second page edited text."),
    )
    .unwrap();
    session
        .request_source_revision(&disk_request())
        .expect("request");
    let admission = snapshot
        .admit_main_suffix_edit(&session, EditedInput::Disk)
        .expect("same-result inode replacement is scalar-identical");
    let mut branch = snapshot.instantiate_edited(admission).expect("branch");
    branch.try_continue().expect("continue");
    assert!(String::from_utf8_lossy(&terminal(&branch)).contains("SCALAR-SIZE:8"));
    let committed = branch.commit().expect("edited commit");
    assert_eq!(committed.continuity_head, Some(2));
    cleanup(&root);
}

const SCALAR_READ_SOURCE: &[u8] = b"\\documentclass{article}\n\
\\input{scalar-read.tex}\n\
\\begin{document}\nFirst page text.\n\\newpage\nSecond page text.\n\\end{document}\n";

#[test]
fn continuity_field_sensitive_real_read_still_binds_inode_identity() {
    if format_path().is_none() {
        return;
    }
    let root = scratch("continuity-field-sensitive-read-inode");
    let external = root.join("external");
    std::fs::create_dir_all(&external).unwrap();
    let read_file = external.join("scalar-read.tex");
    std::fs::write(&read_file, b"\\typeout{SCALAR-READ-OK}\n").unwrap();
    let inode_before = inode_of(&read_file);
    let env = vec![(
        "TEXINPUTS".to_string(),
        format!("{}:", external.display()),
    )];
    let run = seeded_run_env(&root, SCALAR_READ_SOURCE, &env);
    let session = open_field_sensitive_continuity_env(&run, &env);
    let (mut original, snapshot) = paused_continuity(&session, disk_request());
    original.try_continue().expect("continue P0");
    let p0 = original.commit().expect("P0 commit");
    assert_eq!(p0.continuity_head, Some(1));

    let replacement = external.join("scalar-read.replacement");
    std::fs::write(&replacement, b"\\typeout{SCALAR-READ-OK}\n").unwrap();
    std::fs::rename(&replacement, &read_file).unwrap();
    assert_ne!(inode_of(&read_file), inode_before);
    let source = std::fs::read_to_string(run.join("main.tex")).unwrap();
    std::fs::write(
        run.join("main.tex"),
        source.replace("Second page text.", "Second page edited text."),
    )
    .unwrap();
    session
        .request_source_revision(&disk_request())
        .expect("request");
    let error = match snapshot.admit_main_suffix_edit(&session, EditedInput::Disk) {
        Ok(_) => panic!("real read must keep inode identity"),
        Err(error) => error,
    };
    match error {
        EditAdmissionError::ReadsetChanged(mismatch) => assert!(
            matches!(
                mismatch.category,
                "TargetIdentityChanged" | "ExternalSourceChanged" | "ExternalIdentityMissing"
            ),
            "{mismatch:?}"
        ),
        other => panic!("unexpected admission error {other:?}"),
    }
    assert_eq!(session.continuity_head(), Some(1));
    cleanup(&root);
}

fn run_clean_oracle_env(dir: &Path, env: &[(String, String)]) -> PassEvidence {
    let session = Session::new_with_env_overrides(
        &PathBuf::from(format_path().expect("format")),
        dir,
        plain_profile(),
        env.to_vec(),
    )
    .expect("oracle env session");
    let mut attempt = start(&session, "main.tex", "main");
    let status = attempt.try_run().expect("oracle env run");
    assert!(!status.exit_failure, "oracle env run failed");
    let artifacts = artifacts(&mut attempt);
    let terminal = terminal(&attempt);
    let committed = attempt.commit().expect("oracle env commit");
    let durable = durable_from_commit(dir, &committed.files);
    PassEvidence {
        artifacts,
        terminal,
        status,
        durable,
        inventory: inventory(dir),
    }
}

fn terminal_value(terminal: &[u8], prefix: &[u8]) -> Vec<u8> {
    let start = terminal
        .windows(prefix.len())
        .position(|window| window == prefix)
        .unwrap_or_else(|| panic!("missing terminal prefix {:?}", String::from_utf8_lossy(prefix)));
    let rest = &terminal[start..];
    let end = rest
        .iter()
        .position(|byte| *byte == b'\n')
        .unwrap_or(rest.len());
    rest[..end].to_vec()
}

fn date_stamp(external: &Path) -> PathBuf {
    external.join("scalar-stamp.tex")
}

fn set_file_mtime(path: &Path, time: std::time::SystemTime) {
    let file = std::fs::OpenOptions::new().write(true).open(path).unwrap();
    file.set_times(std::fs::FileTimes::new().set_modified(time))
        .unwrap();
}

#[test]
fn continuity_field_sensitive_moddate_some_to_some_result_refuses() {
    if format_path().is_none() {
        return;
    }
    let root = scratch("continuity-field-sensitive-date-some");
    let external = root.join("external");
    std::fs::create_dir_all(&external).unwrap();
    let stamp = date_stamp(&external);
    std::fs::write(&stamp, b"12345678").unwrap();
    let first = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_600_000_000);
    set_file_mtime(&stamp, first);
    let env = vec![(
        "TEXINPUTS".to_string(),
        format!("{}:", external.display()),
    )];
    let run = seeded_run_env(&root, SCALAR_DATE_SOURCE, &env);
    let session = open_field_sensitive_continuity_env(&run, &env);
    let (mut original, snapshot) = paused_continuity(&session, disk_request());
    let capture_fingerprint = snapshot.fingerprint();
    assert!(snapshot
        .vm
        .host
        .observation_ledger()
        .expect("ledger")
        .entries()
        .iter()
        .any(|event| matches!(
            event,
            Observation::MetaProbe {
                probe: super::observation::MetaProbeKind::ModDate { mtime: Some(_) },
                ..
            }
        )));
    original.try_continue().expect("continue P0");
    let terminal0 = terminal(&original);
    let p0 = original.commit().expect("P0 commit");
    assert_eq!(p0.continuity_head, Some(1));
    let stamp_before = terminal_value(&terminal0, b"SCALAR-DATE:");

    // A change large enough to alter the actual formatted date under the
    // effective policy, not merely the unused metadata field.
    let later = first + std::time::Duration::from_secs(86_400);
    set_file_mtime(&stamp, later);
    let oracle_dir = root.join("oracle-date-changed");
    copy_tree_preserving(&run, &oracle_dir);
    let oracle = run_clean_oracle_env(&oracle_dir, &env);
    let stamp_after = terminal_value(&oracle.terminal, b"SCALAR-DATE:");
    assert_ne!(stamp_before, stamp_after, "primitive result must differ");

    let source = std::fs::read_to_string(run.join("main.tex")).unwrap();
    std::fs::write(
        run.join("main.tex"),
        source.replace("Second page text.", "Second page edited text."),
    )
    .unwrap();
    session
        .request_source_revision(&disk_request())
        .expect("request");
    let error = match snapshot.admit_main_suffix_edit(&session, EditedInput::Disk) {
        Ok(_) => panic!("changed date result must refuse"),
        Err(error) => error,
    };
    match error {
        EditAdmissionError::ReadsetChanged(mismatch) => {
            assert_eq!(mismatch.category, "ExternalScalarDateChanged")
        }
        other => panic!("unexpected admission error {other:?}"),
    }
    assert_eq!(session.continuity_head(), Some(1));
    assert_eq!(snapshot.fingerprint(), capture_fingerprint);
    cleanup(&root);
}

#[test]
fn continuity_field_sensitive_moddate_some_to_none_refuses() {
    if format_path().is_none() {
        return;
    }
    let root = scratch("continuity-field-sensitive-date-to-none");
    let external = root.join("external");
    std::fs::create_dir_all(&external).unwrap();
    let stamp = date_stamp(&external);
    std::fs::write(&stamp, b"12345678").unwrap();
    set_file_mtime(
        &stamp,
        std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_600_000_000),
    );
    let env = vec![(
        "TEXINPUTS".to_string(),
        format!("{}:", external.display()),
    )];
    let run = seeded_run_env(&root, SCALAR_DATE_SOURCE, &env);
    let session = open_field_sensitive_continuity_env(&run, &env);
    let (mut original, snapshot) = paused_continuity(&session, disk_request());
    original.try_continue().expect("continue P0");
    let p0 = original.commit().expect("P0 commit");
    assert_eq!(p0.continuity_head, Some(1));

    set_file_mtime(
        &stamp,
        std::time::UNIX_EPOCH - std::time::Duration::from_secs(10),
    );
    let source = std::fs::read_to_string(run.join("main.tex")).unwrap();
    std::fs::write(
        run.join("main.tex"),
        source.replace("Second page text.", "Second page edited text."),
    )
    .unwrap();
    session
        .request_source_revision(&disk_request())
        .expect("request");
    let error = match snapshot.admit_main_suffix_edit(&session, EditedInput::Disk) {
        Ok(_) => panic!("Some->None date transition must refuse"),
        Err(error) => error,
    };
    match error {
        EditAdmissionError::ReadsetChanged(mismatch) => {
            assert_eq!(mismatch.category, "ExternalScalarDateChanged")
        }
        other => panic!("unexpected admission error {other:?}"),
    }
    assert_eq!(session.continuity_head(), Some(1));
    cleanup(&root);
}

#[test]
fn continuity_field_sensitive_moddate_none_fallback_positive_matches_oracle() {
    if format_path().is_none() {
        return;
    }
    let root = scratch("continuity-field-sensitive-date-none-positive");
    let external = root.join("external");
    std::fs::create_dir_all(&external).unwrap();
    let stamp = date_stamp(&external);
    std::fs::write(&stamp, b"12345678").unwrap();
    set_file_mtime(
        &stamp,
        std::time::UNIX_EPOCH - std::time::Duration::from_secs(10),
    );
    let env = vec![(
        "TEXINPUTS".to_string(),
        format!("{}:", external.display()),
    )];
    let run = seeded_run_env(&root, SCALAR_DATE_SOURCE, &env);
    let session = open_field_sensitive_continuity_env(&run, &env);
    let (mut original, snapshot) = paused_continuity(&session, disk_request());
    let capture_fingerprint = snapshot.fingerprint();
    assert!(snapshot
        .vm
        .host
        .observation_ledger()
        .expect("ledger")
        .entries()
        .iter()
        .any(|event| matches!(
            event,
            Observation::MetaProbe {
                probe: super::observation::MetaProbeKind::ModDate { mtime: None },
                ..
            }
        )));
    let prepass0 = inventory(&run);
    let oracle0_dir = root.join("oracle-none-0");
    copy_tree_preserving(&run, &oracle0_dir);
    let oracle0 = run_clean_oracle_env(&oracle0_dir, &env);
    original.try_continue().expect("continue P0");
    let artifacts0 = artifacts(&mut original);
    let terminal0 = terminal(&original);
    let p0 = original.commit().expect("P0 commit");
    let candidate0 = PassEvidence {
        artifacts: artifacts0,
        terminal: terminal0,
        status: p0.status,
        durable: durable_from_commit(&run, &p0.files),
        inventory: inventory(&run),
    };
    assert_same_pass(&candidate0, &oracle0, "date-none P0");
    assert_eq!(p0.continuity_head, Some(1));
    let fallback0 = terminal_value(&candidate0.terminal, b"SCALAR-DATE:");
    assert_eq!(fallback0, terminal_value(&oracle0.terminal, b"SCALAR-DATE:"));

    let source = std::fs::read_to_string(run.join("main.tex")).unwrap();
    std::fs::write(
        run.join("main.tex"),
        source.replace("Second page text.", "Second page edited text."),
    )
    .unwrap();
    let prepass1 = inventory(&run);
    let oracle1_dir = root.join("oracle-none-1");
    copy_tree_preserving(&run, &oracle1_dir);
    let oracle1 = run_clean_oracle_env(&oracle1_dir, &env);
    session
        .request_source_revision(&disk_request())
        .expect("request");
    let admission = snapshot
        .admit_main_suffix_edit(&session, EditedInput::Disk)
        .expect("None fallback remains a valid scalar result");
    let mut branch = snapshot.instantiate_edited(admission).expect("branch");
    branch.try_continue().expect("continue E1");
    let artifacts1 = artifacts(&mut branch);
    let terminal1 = terminal(&branch);
    let p1 = branch.commit().expect("E1 commit");
    let candidate1 = PassEvidence {
        artifacts: artifacts1,
        terminal: terminal1,
        status: p1.status,
        durable: durable_from_commit(&run, &p1.files),
        inventory: inventory(&run),
    };
    assert_same_pass(&candidate1, &oracle1, "date-none E1");
    assert_eq!(p1.continuity_head, Some(2));
    assert_eq!(
        fallback0,
        terminal_value(&candidate1.terminal, b"SCALAR-DATE:")
    );
    save_pass_evidence("date-none-p0", &candidate0, &prepass0);
    save_pass_evidence("date-none-e1", &candidate1, &prepass1);
    assert_eq!(snapshot.fingerprint(), capture_fingerprint);
    cleanup(&root);
}

const SCALAR_RAW_SOURCE: &[u8] = b"\\documentclass{article}\n\
\\typeout{DIGEST:\\pdfmdfivesum file {scalar-bytes.dat}}\n\
\\typeout{RANGE:\\pdffiledump offset 2 length 4 {scalar-bytes.dat}}\n\
\\typeout{ZERO:[\\pdffiledump length 0 {absent-bytes.dat}]}\n\
\\begin{document}\nFirst page text.\n\\newpage\nSecond page text.\n\\end{document}\n";

#[test]
fn continuity_field_sensitive_digest_range_and_zero_length_stay_exact() {
    if format_path().is_none() {
        return;
    }
    let root = scratch("continuity-field-sensitive-digest-range");
    let external = root.join("external");
    std::fs::create_dir_all(&external).unwrap();
    let data = external.join("scalar-bytes.dat");
    let original_bytes = b"0123456789abcdef";
    std::fs::write(&data, original_bytes).unwrap();
    let env = vec![(
        "TEXINPUTS".to_string(),
        format!("{}:", external.display()),
    )];
    let run = seeded_run_env(&root, SCALAR_RAW_SOURCE, &env);
    let session = open_field_sensitive_continuity_env(&run, &env);
    let (mut original, snapshot) = paused_continuity(&session, disk_request());
    let capture_fingerprint = snapshot.fingerprint();
    let entries = snapshot
        .vm
        .host
        .observation_ledger()
        .expect("ledger")
        .entries();
    assert!(entries.iter().any(|event| matches!(
        event,
        Observation::Read {
            mode: ReadMode::Digest,
            ..
        }
    )));
    assert!(entries.iter().any(|event| matches!(
        event,
        Observation::Read {
            mode: ReadMode::Range {
                offset: 2,
                requested: 4,
                returned: 4
            },
            ..
        }
    )));
    assert!(
        !entries.iter().any(|event| matches!(
            event,
            Observation::Lookup { request, .. }
                if request == b"absent-bytes.dat"
        )),
        "zero-length dump must not issue a lookup/receipt"
    );
    original.try_continue().expect("continue P0");
    let p0 = original.commit().expect("P0 commit");
    assert_eq!(p0.continuity_head, Some(1));

    // A change outside the requested range still changes the whole-file
    // binding and refuses; scalar size is unchanged.
    let mut outside = original_bytes.to_vec();
    outside[10] = b'Z';
    std::fs::write(&data, &outside).unwrap();
    let source = std::fs::read_to_string(run.join("main.tex")).unwrap();
    std::fs::write(
        run.join("main.tex"),
        source.replace("Second page text.", "Second page edited text."),
    )
    .unwrap();
    session
        .request_source_revision(&disk_request())
        .expect("request");
    let error = match snapshot.admit_main_suffix_edit(&session, EditedInput::Disk) {
        Ok(_) => panic!("out-of-range change must refuse whole binding"),
        Err(error) => error,
    };
    match error {
        EditAdmissionError::ReadsetChanged(mismatch) => {
            assert_eq!(mismatch.category, "ExternalInputChanged")
        }
        other => panic!("unexpected admission error {other:?}"),
    }

    // Restore: the same range/digest results admit again.
    std::fs::write(&data, original_bytes).unwrap();
    let source = std::fs::read_to_string(run.join("main.tex")).unwrap();
    std::fs::write(
        run.join("main.tex"),
        source.replace("Second page edited text.", "Second page alternate text."),
    )
    .unwrap();
    session
        .request_source_revision(&disk_request())
        .expect("request");
    let _admission = snapshot
        .admit_main_suffix_edit(&session, EditedInput::Disk)
        .expect("restored bytes admit");

    // A change inside the range also refuses.
    let mut inside = original_bytes.to_vec();
    inside[3] = b'Q';
    std::fs::write(&data, &inside).unwrap();
    let source = std::fs::read_to_string(run.join("main.tex")).unwrap();
    std::fs::write(
        run.join("main.tex"),
        source.replace("Second page alternate text.", "Second page final text."),
    )
    .unwrap();
    session
        .request_source_revision(&disk_request())
        .expect("request");
    let error = match snapshot.admit_main_suffix_edit(&session, EditedInput::Disk) {
        Ok(_) => panic!("in-range change must refuse"),
        Err(error) => error,
    };
    match error {
        EditAdmissionError::ReadsetChanged(mismatch) => {
            assert_eq!(mismatch.category, "ExternalInputChanged")
        }
        other => panic!("unexpected admission error {other:?}"),
    }
    assert_eq!(session.continuity_head(), Some(1));
    assert_eq!(snapshot.fingerprint(), capture_fingerprint);
    cleanup(&root);
}

#[test]
fn continuity_field_sensitive_local_mtime_only_late_change_refuses() {
    if format_path().is_none() {
        return;
    }
    let root = scratch("continuity-field-sensitive-local-mtime");
    let run = seeded_run(&root, NORMAL_TWO_PAGE);
    let session = open_field_sensitive_continuity(&run);
    let (mut original, snapshot) = paused_continuity(&session, disk_request());
    original.try_continue().expect("continue P0");
    let p0 = original.commit().expect("P0 commit");
    assert_eq!(p0.continuity_head, Some(1));

    let local = run.join("main.log");
    set_file_mtime(
        &local,
        std::time::SystemTime::now() + std::time::Duration::from_secs(7),
    );
    let source = std::fs::read_to_string(run.join("main.tex")).unwrap();
    std::fs::write(
        run.join("main.tex"),
        source.replace("Second page text.", "Second page edited text."),
    )
    .unwrap();
    session
        .request_source_revision(&disk_request())
        .expect("request");
    let error = match snapshot.admit_main_suffix_edit(&session, EditedInput::Disk) {
        Ok(_) => panic!("local mtime-only change must refuse through world"),
        Err(error) => error,
    };
    match error {
        EditAdmissionError::LocalBaselineChanged(_) => {}
        EditAdmissionError::ReadsetChanged(mismatch) => {
            assert!(
                matches!(
                    mismatch.category,
                    "LocalBaselineChanged" | "ExternalMetadataChanged"
                ),
                "{mismatch:?}"
            )
        }
        other => panic!("unexpected admission error {other:?}"),
    }
    assert_eq!(session.continuity_head(), Some(1));
    cleanup(&root);
}

#[test]
fn continuity_field_sensitive_real_article_02010_control() {
    let required = std::env::var_os("LRS_REQUIRE_REAL_ARTICLE").is_some();
    let Some(article) = std::env::var_os("LRS_CONTINUITY_REAL_ARTICLE")
        .map(PathBuf::from)
        .or_else(|| {
            let path = PathBuf::from(
                "/home/philip/.cache/latex-rs-perf-fontfor-2026-11-14/verification/runs/arxiv-2401.02010/candidate",
            );
            path.is_dir().then_some(path)
        })
    else {
        assert!(!required, "required real-02010 fixture unavailable");
        eprintln!("skipping field-sensitive real-article control: 02010 candidate unavailable");
        return;
    };
    if !article.join("main.tex").is_file() {
        assert!(!required, "required real-02010 main source unavailable");
        eprintln!("skipping field-sensitive real-article control: main.tex unavailable");
        return;
    }
    let root = scratch("continuity-field-sensitive-real-02010");
    let run = root.join("run");
    copy_tree_preserving(&article, &run);
    let aux_before = std::fs::read(run.join("main.aux")).expect("warm aux");
    let session = open_field_sensitive_continuity(&run);
    let (mut original, snapshot) = paused_continuity(&session, disk_request());
    let fingerprint = snapshot.fingerprint();
    let prepass0 = inventory(&run);
    let oracle0_dir = root.join("oracle0");
    copy_tree_preserving(&run, &oracle0_dir);
    let oracle0 = run_clean_oracle(&oracle0_dir);
    original.try_continue().expect("continue real article");
    let artifacts0 = artifacts(&mut original);
    let terminal0 = terminal(&original);
    let p0 = original.commit().expect("real P0 commit");
    let candidate0 = PassEvidence {
        artifacts: artifacts0,
        terminal: terminal0,
        status: p0.status,
        durable: durable_from_commit(&run, &p0.files),
        inventory: inventory(&run),
    };
    assert_same_pass(&candidate0, &oracle0, "field-sensitive 02010 P0");
    assert_eq!(p0.continuity_head, Some(1));
    assert_eq!(std::fs::read(run.join("main.aux")).unwrap(), aux_before);
    save_pass_evidence("field-sensitive-02010-p0", &candidate0, &prepass0);
    save_pass_evidence("field-sensitive-02010-oracle0", &oracle0, &prepass0);

    let source = std::fs::read_to_string(run.join("main.tex")).expect("real source");
    let edited = source.replace(
        "\\end{document}",
        "\\medskip\nContinuity field-sensitive real-article edited text.\n\\end{document}",
    );
    assert_ne!(edited, source, "real-article edit must be applied");
    std::fs::write(run.join("main.tex"), edited).expect("edited real source");
    let prepass1 = inventory(&run);
    let oracle1_dir = root.join("oracle1");
    copy_tree_preserving(&run, &oracle1_dir);
    let oracle1 = run_clean_oracle(&oracle1_dir);
    session
        .request_source_revision(&disk_request())
        .expect("real edit request");
    match snapshot.admit_main_suffix_edit(&session, EditedInput::Disk) {
        Ok(admission) => {
            eprintln!("field-sensitive 02010: edited admission succeeded");
            let mut branch = snapshot.instantiate_edited(admission).expect("real branch");
            branch.try_continue().expect("continue real edit");
            let artifacts1 = artifacts(&mut branch);
            let terminal1 = terminal(&branch);
            let p1 = branch.commit().expect("real edited commit");
            let candidate1 = PassEvidence {
                artifacts: artifacts1,
                terminal: terminal1,
                status: p1.status,
                durable: durable_from_commit(&run, &p1.files),
                inventory: inventory(&run),
            };
            assert_same_pass(&candidate1, &oracle1, "field-sensitive 02010 E1");
            assert_eq!(p1.continuity_head, Some(2));
            assert_eq!(
                std::fs::read(run.join("main.aux")).unwrap(),
                aux_before,
                "admitted real edit keeps aux bytes stable"
            );
            save_pass_evidence("field-sensitive-02010-e1", &candidate1, &prepass1);
            save_pass_evidence("field-sensitive-02010-oracle1", &oracle1, &prepass1);
        }
        Err(error) => {
            assert!(!required, "required real-02010 edited admission refused: {error:?}");
            eprintln!("field-sensitive 02010: edited admission refused: {error:?}");
            assert!(
                matches!(
                    error,
                    EditAdmissionError::ReadsetChanged(_) | EditAdmissionError::Continuity(_)
                ),
                "unexpected real-article refusal {error:?}"
            );
            assert_eq!(session.continuity_head(), Some(1));
            assert_eq!(snapshot.fingerprint(), fingerprint);
            // Recovery: ordinary fresh pass plus a new continuity checkpoint.
            let fresh = Session::new(
                &PathBuf::from(format_path().expect("format")),
                &run,
                plain_profile(),
            )
            .expect("fresh ordinary session");
            let mut attempt = start(&fresh, "main.tex", "main");
            attempt.try_run().expect("fresh real run");
            attempt.commit().expect("fresh real commit");
            let fresh_continuity = open_field_sensitive_continuity(&run);
            let (fresh_attempt, fresh_snapshot) =
                paused_continuity(&fresh_continuity, disk_request());
            assert!(fresh_snapshot.continuity.is_some());
            drop(fresh_attempt);
        }
    }
    cleanup(&root);
}

#[test]
fn continuity_field_sensitive_root_replacement_refuses_at_every_stage() {
    if format_path().is_none() {
        return;
    }
    for stage in ["before-admission", "before-rebind", "before-commit"] {
        let root = scratch(&format!("field-sensitive-root-{stage}"));
        let run = seeded_run(&root, NORMAL_TWO_PAGE);
        let session = open_field_sensitive_continuity(&run);
        let (mut original, snapshot) = paused_continuity(&session, disk_request());
        original.try_continue().unwrap();
        original.commit().expect("original publication");
        let edited = String::from_utf8(NORMAL_TWO_PAGE.to_vec())
            .unwrap()
            .replace("Second page text.", "Root replacement edit.");
        std::fs::write(run.join("main.tex"), &edited).unwrap();
        session.request_source_revision(&disk_request()).unwrap();
        let replace = || {
            let before = inventory(&run);
            let identity = inode_of(&run);
            let old = root.join("old-root");
            std::fs::rename(&run, &old).unwrap();
            std::fs::create_dir(&run).unwrap();
            for entry in std::fs::read_dir(&old).unwrap() {
                let entry = entry.unwrap();
                std::fs::rename(entry.path(), run.join(entry.file_name())).unwrap();
            }
            assert_ne!(inode_of(&run), identity);
            assert_eq!(inventory(&run), before, "all child facts preserved");
            before
        };
        let before;
        if stage == "before-admission" {
            before = replace();
            let error = snapshot
                .admit_main_suffix_edit(&session, EditedInput::Disk)
                .err()
                .expect("replacement must refuse admission");
            assert!(format!("{error:?}").contains("root identity"), "{error:?}");
        } else {
            let admission = snapshot
                .admit_main_suffix_edit(&session, EditedInput::Disk)
                .unwrap();
            if stage == "before-rebind" {
                before = replace();
                let error = snapshot
                    .instantiate_edited(admission)
                    .err()
                    .expect("replacement must refuse rebinding");
                assert!(format!("{error:?}").contains("root identity"), "{error:?}");
            } else {
                let mut branch = snapshot.instantiate_edited(admission).unwrap();
                branch.try_continue().unwrap();
                before = replace();
                let error = branch.commit().expect_err("replacement must refuse commit");
                assert!(
                    matches!(
                        error,
                        CommitError::EditEpochChanged { .. }
                            | CommitError::ContinuityRefused { .. }
                    ),
                    "{error:?}"
                );
            }
        }
        assert_eq!(inventory(&run), before, "no publication or repair");
        assert_eq!(session.continuity_head(), Some(1));
        assert_eq!(session.continuity_request_epoch(), Some(2));
        cleanup(&root);
    }
}

/// Bounded retention primary proof: one original owner captures a manual
/// EndPreamble/10/20/25 set, publishes P0, then five persistent edits are made
/// later-to-earlier.  Expected choices are computed from the actual captured
/// raw prefix, not from printed page labels.  Every pass is compared with an
/// independent ordinary clean oracle copied from the actual pre-pass state.
#[test]
fn retention_capacity4_later_to_earlier_edits_select_actual_prefix_nearest() {
    if format_path().is_none() {
        eprintln!("skipping retention capacity4 proof: no genuine format");
        return;
    }
    let root = scratch("retention-capacity4");
    let source = multi_page_article(27);
    let run = seeded_run(&root, &source);
    let session = open_field_sensitive_continuity(&run);
    let mut owner = session.start(disk_request()).expect("continuity start");
    let run_token = owner.run_token().expect("original run").clone();
    let mut pool = super::retention::SnapshotRetention::new(NonZeroUsize::new(4).unwrap());
    let mut retained: Vec<(RetentionId, Arc<SessionSnapshot>)> = Vec::new();

    let pause = |owner: &mut CompileAttempt, boundary: SnapshotBoundary| {
        match owner.try_run_until(boundary).expect("pause") {
            RunUntil::Paused(status) => status,
            RunUntil::Finished(status) => panic!("finished before checkpoint: {status:?}"),
        }
    };
    let continue_to = |owner: &mut CompileAttempt, pages: i32| {
        match owner
            .try_continue_until(ShippedPageTarget::new(pages).expect("positive target"))
            .expect("continue")
        {
            RunUntil::Paused(status) => status,
            RunUntil::Finished(status) => panic!("finished before page {pages}: {status:?}"),
        }
    };

    let pre_status = pause(&mut owner, SnapshotBoundary::EndPreamble);
    assert_eq!(pre_status.pages, 0);
    let pre = Arc::new(owner.snapshot().expect("EndPreamble snapshot"));
    assert_eq!(pre.boundary(), SnapshotBoundary::EndPreamble);
    assert!(pre.continuity.is_some());
    let pre_id = retain_one(&mut pool, &session, Arc::clone(&pre), &mut retained);

    let ten_status = continue_to(&mut owner, 10);
    assert_eq!(ten_status.pages, 10);
    let ten = Arc::new(owner.snapshot().expect("page-10 snapshot"));
    let ten_id = retain_one(&mut pool, &session, Arc::clone(&ten), &mut retained);

    let twenty_status = continue_to(&mut owner, 20);
    assert_eq!(twenty_status.pages, 20);
    let twenty = Arc::new(owner.snapshot().expect("page-20 snapshot"));
    let twenty_id = retain_one(&mut pool, &session, Arc::clone(&twenty), &mut retained);

    let twentyfive_status = continue_to(&mut owner, 25);
    assert_eq!(twentyfive_status.pages, 25);
    let twentyfive = Arc::new(owner.snapshot().expect("page-25 snapshot"));
    let twentyfive_id = retain_one(&mut pool, &session, Arc::clone(&twentyfive), &mut retained);
    assert_eq!(pool.len(), 4);
    assert_eq!(
        retained
            .iter()
            .map(|(id, _)| id.value())
            .collect::<Vec<_>>(),
        vec![
            pre_id.value(),
            ten_id.value(),
            twenty_id.value(),
            twentyfive_id.value()
        ]
    );
    let captures = [
        ("preamble", &pre, &pre_id),
        ("page10", &ten, &ten_id),
        ("page20", &twenty, &twenty_id),
        ("page25", &twentyfive, &twentyfive_id),
    ];
    let fingerprints: Vec<_> = captures
        .iter()
        .map(|(_, snapshot, _)| snapshot.fingerprint())
        .collect();
    let capture_ids: Vec<_> = captures
        .iter()
        .map(|(_, snapshot, _)| Arc::clone(&snapshot.capture_id))
        .collect();

    // P0: the actual pre-publication directory is the clean oracle input.
    let prepass0 = inventory(&run);
    let oracle0_dir = root.join("oracle-p0");
    copy_tree_preserving(&run, &oracle0_dir);
    let oracle0 = run_clean_oracle(&oracle0_dir);
    owner.try_continue().expect("finish original P0");
    let artifacts0 = artifacts(&mut owner);
    let terminal0 = terminal(&owner);
    let p0 = owner.commit().expect("P0 commit");
    let candidate0 = PassEvidence {
        artifacts: artifacts0,
        terminal: terminal0,
        status: p0.status,
        durable: durable_from_commit(&run, &p0.files),
        inventory: inventory(&run),
    };
    assert_same_pass(&candidate0, &oracle0, "retention P0");
    assert_eq!(p0.continuity_head, Some(1));
    save_pass_evidence("retention-p0", &candidate0, &prepass0);
    save_pass_evidence("retention-oracle-p0", &oracle0, &prepass0);
    let pdf_inode = inode_of(&run.join("main.pdf"));
    let log_inode = inode_of(&run.join("main.log"));
    let aux_inode = inode_of(&run.join("main.aux"));
    let aux0 = artifact_named(&candidate0.artifacts, "main.aux").to_vec();
    assert!(!aux0.is_empty(), "real aux must exist");
    let mut pdfs = vec![artifact_named(&candidate0.artifacts, "main.pdf").to_vec()];
    let mut last_inventory = candidate0.inventory.clone();

    // Later-to-earlier persistent edits.  The expected id is recomputed from
    // captured raw prefixes and the actual edited bytes each time.
    let edits = [
        ("e1-end", "PAGE-27 marker text.", "PAGE-27 edited text.", &twentyfive_id),
        ("e2-middle", "PAGE-23 marker text.", "PAGE-23 edited text.", &twenty_id),
        ("e3-earlier", "PAGE-13 marker text.", "PAGE-13 edited text.", &ten_id),
        ("e4-earlybody", "PAGE-02 marker text.", "PAGE-02 edited text.", &pre_id),
        ("e5-repeat-end", "PAGE-26 marker text.", "PAGE-26 edited text.", &pre_id),
    ];
    for (index, (label, old, new, intended)) in edits.iter().enumerate() {
        let source = std::fs::read_to_string(run.join("main.tex")).expect("source");
        let edited = source.replace(old, new);
        assert_ne!(edited, source, "{label}: edit must apply");
        std::fs::write(run.join("main.tex"), edited.as_bytes()).expect("write edit");
        let prepass = inventory(&run);
        let oracle_dir = root.join(format!("oracle-{label}"));
        copy_tree_preserving(&run, &oracle_dir);
        let oracle = run_clean_oracle(&oracle_dir);
        session
            .request_source_revision(&disk_request())
            .expect("explicit edit request");
        let expected = expected_selection(&retained, edited.as_bytes());
        assert_eq!(
            &expected, *intended,
            "{label}: actual raw-prefix expectation differs from intended phase"
        );
        let (selected_id, selected) = select(&pool, &session, &run_token);
        assert_eq!(selected_id, expected, "{label}: selected wrong prefix");
        let selected_snapshot = Arc::clone(&selected.snapshot);
        let mut branch = selected.instantiate().expect("instantiate selected");
        branch.try_continue().expect("continue selected branch");
        let artifacts_pass = artifacts(&mut branch);
        let terminal_pass = terminal(&branch);
        let committed = branch.commit().expect("commit selected branch");
        let candidate = PassEvidence {
            artifacts: artifacts_pass,
            terminal: terminal_pass,
            status: committed.status,
            durable: durable_from_commit(&run, &committed.files),
            inventory: inventory(&run),
        };
        assert_same_pass(&candidate, &oracle, label);
        assert_eq!(committed.continuity_head, Some(2 + index as u64));
        assert_eq!(
            session.continuity_head(),
            Some(2 + index as u64),
            "{label}: one head advance"
        );
        assert_eq!(inode_of(&run.join("main.pdf")), pdf_inode, "{label}: PDF inode");
        assert_eq!(inode_of(&run.join("main.log")), log_inode, "{label}: log inode");
        assert_eq!(inode_of(&run.join("main.aux")), aux_inode, "{label}: aux inode");
        assert_eq!(
            artifact_named(&candidate.artifacts, "main.aux"),
            aux0,
            "{label}: stable real aux bytes"
        );
        assert_eq!(
            last_inventory
                .iter()
                .map(|entry| entry.rel.clone())
                .collect::<Vec<_>>(),
            candidate
                .inventory
                .iter()
                .map(|entry| entry.rel.clone())
                .collect::<Vec<_>>(),
            "{label}: no output file set reset/deletion"
        );
        last_inventory = candidate.inventory.clone();
        pdfs.push(artifact_named(&candidate.artifacts, "main.pdf").to_vec());
        save_selection_evidence(label, &selected_id, &expected, &selected_snapshot, committed.continuity_head);
        save_pass_evidence(&format!("retention-{label}"), &candidate, &prepass);
        save_pass_evidence(
            &format!("retention-oracle-{label}"),
            &oracle,
            &prepass,
        );
    }
    assert!(
        pdfs.windows(2).all(|pair| pair[0] != pair[1]),
        "every visible edit must produce a distinct PDF"
    );
    for (index, (_, snapshot, id)) in captures.iter().enumerate() {
        assert_eq!(
            snapshot.fingerprint(),
            fingerprints[index],
            "capture {id:?} must remain immutable"
        );
        assert!(Arc::ptr_eq(&snapshot.capture_id, &capture_ids[index]));
    }
    cleanup(&root);
}

/// A nearer candidate can pass the cheap prefix screen and still fail the
/// unchanged full readset validator.  Selection must then fall back to an
/// older, still fully admissible capture rather than returning the nearest
/// screen hit.
#[test]
fn retention_full_validation_failure_falls_back_but_suffix_guard_refuses_new_input() {
    if format_path().is_none() {
        eprintln!("skipping retention fallback proof: no genuine format");
        return;
    }
    let root = scratch("retention-fallback");
    let baseline = root.join("baseline");
    std::fs::create_dir_all(&baseline).expect("baseline");
    let source = b"\\documentclass{article}\n\\begin{document}\n\
PAGE-1 text.\n\\newpage\n\\input{../external/side}\nPAGE-2 text.\n\\newpage\nPAGE-3 text.\n\
\\end{document}\n";
    std::fs::write(baseline.join("main.tex"), source).expect("main source");
    std::fs::create_dir_all(root.join("external")).expect("external dir");
    std::fs::write(root.join("external/side.tex"), b"SIDE text.\n").expect("side source");
    let seed = Session::new(
        &PathBuf::from(format_path().expect("format")),
        &baseline,
        plain_profile(),
    )
    .expect("seed session");
    let mut seed_attempt = seed.start(disk_request()).expect("seed start");
    seed_attempt.try_run().expect("seed run");
    seed_attempt.commit().expect("seed commit");
    let run = root.join("run");
    copy_tree_preserving(&baseline, &run);

    let session = open_field_sensitive_continuity(&run);
    let mut owner = session.start(disk_request()).expect("continuity start");
    let run_token = owner.run_token().expect("run").clone();
    match owner
        .try_run_until(SnapshotBoundary::AfterFirstShipout)
        .expect("pause page1")
    {
        RunUntil::Paused(_) => {}
        RunUntil::Finished(status) => panic!("finished before page1: {status:?}"),
    }
    let early = Arc::new(owner.snapshot().expect("page1 snapshot"));
    match owner
        .try_continue_until(ShippedPageTarget::new(2).expect("positive"))
        .expect("pause page2")
    {
        RunUntil::Paused(_) => {}
        RunUntil::Finished(status) => panic!("finished before page2: {status:?}"),
    }
    let later = Arc::new(owner.snapshot().expect("page2 snapshot"));
    let mut pool = super::retention::SnapshotRetention::new(NonZeroUsize::new(2).unwrap());
    let early_id = retain_one(&mut pool, &session, Arc::clone(&early), &mut Vec::new());
    let later_id = retain_one(&mut pool, &session, Arc::clone(&later), &mut Vec::new());
    assert!(later_id.value() > early_id.value());
    owner.try_continue().expect("finish P0");
    owner.commit().expect("P0 commit");

    let source = std::fs::read_to_string(run.join("main.tex")).expect("source");
    let edited = source.replace("PAGE-3 text.", "PAGE-3 edited text.");
    assert_ne!(edited, source);
    std::fs::write(run.join("main.tex"), edited.as_bytes()).expect("edit source");
    std::fs::write(root.join("external/side.tex"), b"SIDE tampered text.\n").expect("tamper side");
    session
        .request_source_revision(&disk_request())
        .expect("request");
    let later_error = match later.admit_main_suffix_edit(&session, EditedInput::Disk) {
        Ok(_) => panic!("nearer capture must fail full readset validation"),
        Err(error) => error,
    };
    assert!(
        matches!(later_error, EditAdmissionError::ReadsetChanged(_)),
        "unexpected nearer failure: {later_error:?}"
    );
    let (selected_id, selected) = select(&pool, &session, &run_token);
    assert_eq!(selected_id, early_id, "older admission-valid capture is returned");
    let prepass = inventory(&run);
    let oracle_dir = root.join("oracle");
    copy_tree_preserving(&run, &oracle_dir);
    let oracle = run_clean_oracle(&oracle_dir);
    assert!(!oracle.status.exit_failure);
    assert_eq!(oracle.status.pages, 3);
    let mut branch = selected.instantiate().expect("instantiate fallback");
    branch.try_continue().expect("continue fallback");
    let before = inventory(&run);
    let error = branch
        .commit()
        .expect_err("the unchanged suffix guard must refuse the unreceipted new input");
    assert!(
        matches!(error, CommitError::EditEpochChanged { .. }),
        "unexpected fallback commit error: {error:?}"
    );
    if let CommitError::EditEpochChanged { first } = &error {
        assert!(
            first.contains("UnreceiptedExternalLookup"),
            "unexpected suffix guard: {first}"
        );
    }
    assert_eq!(inventory(&run), before, "refusal must not publish or reset");
    assert_eq!(session.continuity_head(), Some(1));
    save_pass_evidence("retention-fallback-refused", &oracle, &prepass);
    let fresh = Session::new(
        &PathBuf::from(format_path().expect("format")),
        &run,
        plain_profile(),
    )
    .expect("fresh fallback session");
    let mut fresh_attempt = fresh.start(disk_request()).expect("fresh fallback start");
    let status = fresh_attempt.try_run().expect("fresh fallback run");
    assert!(!status.exit_failure, "fresh fallback must compile actual inputs");
    fresh_attempt.commit().expect("fresh fallback commit");
    cleanup(&root);
}

/// A changed semantic aux invalidates an old capture.  The same continuity
/// Session refuses a fresh start with its sticky world (`StaleWorld`); the
/// actual recovery is an ordinary fresh pass plus a new continuity checkpoint,
/// never an automatic clean or a reseed.
#[test]
fn retention_changed_aux_needs_clean_and_fresh_session_checkpoint() {
    if format_path().is_none() {
        eprintln!("skipping retention aux invalidation: no genuine format");
        return;
    }
    let root = scratch("retention-aux-invalidation");
    let source = multi_page_article(3);
    let run = seeded_run(&root, &source);
    let session = open_field_sensitive_continuity(&run);
    let mut owner = session.start(disk_request()).expect("continuity start");
    let run_token = owner.run_token().expect("run").clone();
    match owner
        .try_run_until(SnapshotBoundary::AfterFirstShipout)
        .expect("pause")
    {
        RunUntil::Paused(_) => {}
        RunUntil::Finished(status) => panic!("finished before checkpoint: {status:?}"),
    }
    let snapshot = Arc::new(owner.snapshot().expect("snapshot"));
    let mut pool = super::retention::SnapshotRetention::new(NonZeroUsize::new(2).unwrap());
    pool.retain(&session, Arc::clone(&snapshot))
        .expect("retain");
    owner.try_continue().expect("finish P0");
    owner.commit().expect("P0 commit");
    assert!(run.join("main.aux").is_file());

    // External semantic edit of the captured aux input; source is unchanged.
    let mut aux = std::fs::read(run.join("main.aux")).expect("aux");
    aux.extend_from_slice(b"% semantic external aux change\n");
    std::fs::write(run.join("main.aux"), &aux).expect("tamper aux");
    session
        .request_source_revision(&disk_request())
        .expect("request current source");
    let failure = match pool.select(&session, &run_token, EditedInput::Disk) {
        SelectionOutcome::NotSelected(failure) => failure,
        SelectionOutcome::Selected(selected) => {
            panic!("changed aux must not select {:?}", selected.id)
        }
    };
    assert!(
        matches!(
            failure.kind,
            SelectionFailureKind::NeedsClean { .. }
                | SelectionFailureKind::NeedsNewSession { .. }
        ),
        "unexpected aux invalidation: {:?}",
        failure.kind
    );
    assert!(!failure.candidates.is_empty());

    let same_session_start = session.start(disk_request());
    match same_session_start {
        Err(SessionError::Continuity(ContinuityError::StaleWorld(_))) => {}
        Err(error) => panic!("unexpected same-session fresh-start error: {error:?}"),
        Ok(_) => panic!("sticky owner world must refuse the same-Session fresh start"),
    }

    let fresh = Session::new(
        &PathBuf::from(format_path().expect("format")),
        &run,
        plain_profile(),
    )
    .expect("fresh ordinary session");
    let mut attempt = fresh.start(disk_request()).expect("fresh pass start");
    let status = attempt.try_run().expect("fresh pass run");
    assert!(!status.exit_failure, "fresh pass failed");
    attempt.commit().expect("fresh pass commit");
    assert!(run.join("main.pdf").is_file());

    let fresh_continuity = open_continuity(&run);
    let mut fresh_owner = fresh_continuity.start(disk_request()).expect("fresh continuity start");
    let fresh_run = fresh_owner.run_token().expect("fresh run").clone();
    match fresh_owner
        .try_run_until(SnapshotBoundary::AfterFirstShipout)
        .expect("fresh pause")
    {
        RunUntil::Paused(_) => {}
        RunUntil::Finished(status) => panic!("fresh finished before checkpoint: {status:?}"),
    }
    let fresh_snapshot = fresh_owner.snapshot().expect("fresh C2");
    assert!(fresh_snapshot.continuity.is_some());
    assert!(fresh_snapshot
        .run_token()
        .expect("fresh run token")
        .same(&fresh_run));
    let mut fresh_pool = super::retention::SnapshotRetention::new(NonZeroUsize::new(2).unwrap());
    let fresh_id = retain_one(
        &mut fresh_pool,
        &fresh_continuity,
        Arc::new(fresh_snapshot),
        &mut Vec::new(),
    );
    assert_eq!(fresh_pool.len(), 1);
    assert_eq!(fresh_pool.run_token().expect("pool run").same(&fresh_run), true);
    let _ = fresh_id;
    cleanup(&root);
}

/// A returned selection is an admission lease, not a commit permission.
/// Tampering the admitted source after selection must refuse before the first
/// durable write and must not fall back to another candidate.
#[test]
fn retention_selected_source_tamper_refuses_before_publication() {
    if format_path().is_none() {
        eprintln!("skipping retention selected tamper: no genuine format");
        return;
    }
    let root = scratch("retention-selected-tamper");
    let source = multi_page_article(3);
    let run = seeded_run(&root, &source);
    let session = open_field_sensitive_continuity(&run);
    let mut owner = session.start(disk_request()).expect("start");
    let run_token = owner.run_token().expect("run").clone();
    match owner
        .try_run_until(SnapshotBoundary::AfterFirstShipout)
        .expect("pause")
    {
        RunUntil::Paused(_) => {}
        RunUntil::Finished(status) => panic!("finished before checkpoint: {status:?}"),
    }
    let snapshot = Arc::new(owner.snapshot().expect("snapshot"));
    let mut pool = super::retention::SnapshotRetention::new(NonZeroUsize::new(2).unwrap());
    pool.retain(&session, snapshot).expect("retain");
    owner.try_continue().expect("finish P0");
    owner.commit().expect("P0 commit");
    let source = std::fs::read_to_string(run.join("main.tex")).expect("source");
    std::fs::write(
        run.join("main.tex"),
        source.replace("PAGE-03 marker text.", "PAGE-03 selected edit."),
    )
    .expect("edit");
    session
        .request_source_revision(&disk_request())
        .expect("request");
    let (_, selected) = select(&pool, &session, &run_token);
    // The edit is now changed after admission.  The branch may run, but the
    // unchanged commit guard must refuse before publication.
    let admitted = std::fs::read_to_string(run.join("main.tex")).expect("source");
    std::fs::write(
        run.join("main.tex"),
        admitted.replace("PAGE-03 selected edit.", "PAGE-03 post-selection tamper."),
    )
    .expect("tamper after selection");
    let before = inventory(&run);
    let head = session.continuity_head();
    let mut branch = selected.instantiate().expect("instantiate selected");
    branch.try_continue().expect("continue selected");
    let error = branch
        .commit()
        .expect_err("late source tamper must refuse before publication");
    assert!(
        matches!(
            error,
            CommitError::EditEpochChanged { .. } | CommitError::ContinuityRefused { .. }
        ),
        "unexpected late tamper error: {error:?}"
    );
    assert_eq!(inventory(&run), before, "refusal must not publish or reset");
    assert_eq!(session.continuity_head(), head, "head must not advance");
    cleanup(&root);
}

/// Two outstanding admission leases from the same capture are not both
/// publishable: a later request/head advances the owner, and the stale lease
/// refuses before any durable write.
#[test]
fn retention_stale_outstanding_lease_refuses_after_new_request_and_head() {
    if format_path().is_none() {
        eprintln!("skipping retention stale lease: no genuine format");
        return;
    }
    let root = scratch("retention-stale-lease");
    let source = multi_page_article(3);
    let run = seeded_run(&root, &source);
    let session = open_field_sensitive_continuity(&run);
    let mut owner = session.start(disk_request()).expect("start");
    let run_token = owner.run_token().expect("run").clone();
    match owner
        .try_run_until(SnapshotBoundary::AfterFirstShipout)
        .expect("pause")
    {
        RunUntil::Paused(_) => {}
        RunUntil::Finished(status) => panic!("finished before checkpoint: {status:?}"),
    }
    let snapshot = Arc::new(owner.snapshot().expect("snapshot"));
    let mut pool = super::retention::SnapshotRetention::new(NonZeroUsize::new(2).unwrap());
    pool.retain(&session, snapshot).expect("retain");
    owner.try_continue().expect("finish P0");
    owner.commit().expect("P0 commit");
    let source = std::fs::read_to_string(run.join("main.tex")).expect("source");
    std::fs::write(
        run.join("main.tex"),
        source.replace("PAGE-03 marker text.", "PAGE-03 shared edit."),
    )
    .expect("edit");
    session
        .request_source_revision(&disk_request())
        .expect("first request");
    let (_, stale) = select(&pool, &session, &run_token);
    session
        .request_source_revision(&disk_request())
        .expect("second request same bytes");
    let (_, fresh) = select(&pool, &session, &run_token);

    let mut fresh_branch = fresh.instantiate().expect("fresh instantiate");
    fresh_branch.try_continue().expect("fresh continue");
    let fresh_commit = fresh_branch.commit().expect("fresh commit");
    assert_eq!(fresh_commit.continuity_head, Some(2));
    let before = inventory(&run);
    let mut stale_branch = stale.instantiate().expect("stale instantiate");
    stale_branch.try_continue().expect("stale continue");
    let error = stale_branch
        .commit()
        .expect_err("stale lease must refuse before publication");
    assert!(
        matches!(
            error,
            CommitError::ContinuityNotReady { .. }
                | CommitError::ContinuityRefused { .. }
                | CommitError::EditEpochChanged { .. }
        ),
        "unexpected stale lease error: {error:?}"
    );
    assert_eq!(inventory(&run), before, "stale lease must not write");
    assert_eq!(session.continuity_head(), Some(2));
    cleanup(&root);
}

/// Positive full-validation fallback: a later capture has already observed an
/// external font resource; changing that resource invalidates the later
/// capture, while the earlier capture re-reads it as a bounded late resource
/// and publishes exactly against the clean oracle for the changed input.
#[test]
fn retention_full_validation_failure_falls_back_to_older_resource_capture() {
    if format_path().is_none() {
        eprintln!("skipping retention resource fallback: no genuine format");
        return;
    }
    let root = scratch("retention-resource-fallback");
    std::fs::create_dir_all(root.join("external")).expect("external dir");
    std::fs::write(root.join("external/late.map"), b"% base map\n").expect("map file");
    let source = b"\\documentclass{article}\n\\begin{document}\n\
PAGE-1 text.\n\\newpage\n\\pdfmapfile{=../external/late.map}\n\
PAGE-2 text.\n\\newpage\nPAGE-3 text.\n\\end{document}\n";
    let run = seeded_run(&root, source);
    let session = open_field_sensitive_continuity(&run);
    let mut owner = session.start(disk_request()).expect("start");
    let run_token = owner.run_token().expect("run").clone();
    match owner
        .try_run_until(SnapshotBoundary::AfterFirstShipout)
        .expect("pause page1")
    {
        RunUntil::Paused(_) => {}
        RunUntil::Finished(status) => panic!("finished before page1: {status:?}"),
    }
    let early = Arc::new(owner.snapshot().expect("page1 snapshot"));
    match owner
        .try_continue_until(ShippedPageTarget::new(2).expect("positive"))
        .expect("pause page2")
    {
        RunUntil::Paused(_) => {}
        RunUntil::Finished(status) => panic!("finished before page2: {status:?}"),
    }
    let later = Arc::new(owner.snapshot().expect("page2 snapshot"));
    let mut pool = super::retention::SnapshotRetention::new(NonZeroUsize::new(2).unwrap());
    let early_id = retain_one(&mut pool, &session, Arc::clone(&early), &mut Vec::new());
    let later_id = retain_one(&mut pool, &session, Arc::clone(&later), &mut Vec::new());
    assert!(later_id.value() > early_id.value());
    owner.try_continue().expect("finish P0");
    owner.commit().expect("P0 commit");

    std::fs::write(root.join("external/late.map"), b"% changed map\n").expect("tamper map");
    let source = std::fs::read_to_string(run.join("main.tex")).expect("source");
    std::fs::write(
        run.join("main.tex"),
        source.replace("PAGE-3 text.", "PAGE-3 edited text."),
    )
    .expect("edit source");
    session
        .request_source_revision(&disk_request())
        .expect("request");
    let later_error = match later.admit_main_suffix_edit(&session, EditedInput::Disk) {
        Ok(_) => panic!("nearer capture must fail the changed resource readset"),
        Err(error) => error,
    };
    assert!(
        matches!(later_error, EditAdmissionError::ReadsetChanged(_)),
        "unexpected nearer resource failure: {later_error:?}"
    );
    let (selected_id, selected) = select(&pool, &session, &run_token);
    assert_eq!(selected_id, early_id);
    let prepass = inventory(&run);
    let oracle_dir = root.join("oracle");
    copy_tree_preserving(&run, &oracle_dir);
    let oracle = run_clean_oracle(&oracle_dir);
    let mut branch = selected.instantiate().expect("instantiate resource fallback");
    branch.try_continue().expect("continue resource fallback");
    let artifacts_pass = artifacts(&mut branch);
    let terminal_pass = terminal(&branch);
    let committed = branch.commit().expect("commit resource fallback");
    let candidate = PassEvidence {
        artifacts: artifacts_pass,
        terminal: terminal_pass,
        status: committed.status,
        durable: durable_from_commit(&run, &committed.files),
        inventory: inventory(&run),
    };
    assert_same_pass(&candidate, &oracle, "retention resource fallback");
    assert_eq!(committed.continuity_head, Some(2));
    save_pass_evidence("retention-resource-fallback", &candidate, &prepass);
    save_pass_evidence("retention-oracle-resource-fallback", &oracle, &prepass);
    cleanup(&root);
}

#[test]
fn streaming_known_file_state_matches_exact_bytes_and_rejects_corruption() {
    use std::os::unix::fs::symlink;

    let dir = scratch("streaming-known-file-state");
    let path = dir.join("payload.pdf");

    // Test empty, small, exact-buffer-boundary (32 KiB), and multi-chunk (> 96 KiB) files.
    for len in [0usize, 17, 32 * 1024, 32 * 1024 + 1, 97 * 1024 + 13] {
        let expected: Vec<u8> = (0..len)
            .map(|i| ((i.wrapping_mul(31)).wrapping_add(7) & 0xff) as u8)
            .collect();
        std::fs::write(&path, &expected).expect("write payload");
        let digest = crate::checkpoint::sha256(&expected);

        let before = KnownFileState::capture_before(&path).expect("capture_before");
        let after_hashed =
            KnownFileState::capture_verified_after(&path, &expected).expect("after hashed");
        let after_reused = KnownFileState::capture_verified_after_with_sha256(
            &path,
            &expected,
            Some(digest),
        )
        .expect("after reused");

        assert_eq!(before, after_hashed);
        assert_eq!(after_hashed, after_reused);
        assert_eq!(after_reused.regular().expect("regular").5, digest);
    }

    // Multi-chunk corruption detection must still reject every mismatch even
    // when a cached expected_sha256 is passed.
    let expected: Vec<u8> = (0..(96 * 1024 + 19))
        .map(|i| ((i * 13 + 5) & 0xff) as u8)
        .collect();
    let digest = crate::checkpoint::sha256(&expected);

    // 1) Single-byte flip past the 32 KiB chunk boundary.
    let mut flipped = expected.clone();
    flipped[65 * 1024 + 3] ^= 0x01;
    std::fs::write(&path, &flipped).expect("write flipped");
    let err = KnownFileState::capture_verified_after_with_sha256(&path, &expected, Some(digest))
        .expect_err("byte flip past 32 KiB must fail");
    assert!(err.contains("differ from the write"), "{err}");

    // 2) Truncated file.
    std::fs::write(&path, &expected[..expected.len() - 1]).expect("write truncated");
    let err = KnownFileState::capture_verified_after_with_sha256(&path, &expected, Some(digest))
        .expect_err("truncated file must fail");
    assert!(err.contains("differ from the write"), "{err}");

    // 3) Extra trailing byte.
    let mut extended = expected.clone();
    extended.push(0x42);
    std::fs::write(&path, &extended).expect("write extended");
    let err = KnownFileState::capture_verified_after_with_sha256(&path, &expected, Some(digest))
        .expect_err("extended file must fail");
    assert!(err.contains("differ from the write"), "{err}");

    // 4) Hardlinked file (nlink == 2) must be rejected by both capture_before and after.
    std::fs::write(&path, &expected).expect("restore payload");
    let link = dir.join("hardlink.pdf");
    std::fs::hard_link(&path, &link).expect("hard link");
    let err = KnownFileState::capture_before(&path).expect_err("hardlink before must fail");
    assert!(err.contains("links"), "{err}");
    let err = KnownFileState::capture_verified_after_with_sha256(&path, &expected, Some(digest))
        .expect_err("hardlink after must fail");
    assert!(err.contains("links"), "{err}");
    std::fs::remove_file(&link).expect("unlink hardlink");

    // 5) Symlink replacement must be rejected.
    let target = dir.join("real.pdf");
    std::fs::rename(&path, &target).expect("rename target");
    symlink(&target, &path).expect("symlink");
    let err = KnownFileState::capture_before(&path).expect_err("symlink before must fail");
    assert!(err.contains("symlink"), "{err}");
    let err = KnownFileState::capture_verified_after_with_sha256(&path, &expected, Some(digest))
        .expect_err("symlink after must fail");
    assert!(err.contains("symlink"), "{err}");

    cleanup(&dir);
}

#[test]
fn file_layer_cached_sha256_tracks_publish_close_and_invalidation() {
    use super::io::FileLayer;
    use super::observation::ObservationPolicy;

    let dir = scratch("file-layer-cached-sha256");
    write_main(&dir);
    let session = open_continuity(&dir);
    let mut layer = FileLayer::with_policy(
        dir.clone(),
        dir.clone(),
        session.resolver().clone(),
        0,
        ObservationPolicy::FieldSensitive,
    );

    // Owned PDF publication populates cached_sha256 without duplicating bytes.
    let pdf_bytes = vec![b'%'; 48 * 1024];
    let pdf_sha = crate::checkpoint::sha256(&pdf_bytes);
    layer
        .publish_pdf_owned("out.pdf", pdf_bytes.clone())
        .expect("publish owned pdf");
    assert_eq!(layer.overlay_cached_sha256("out.pdf"), Some(pdf_sha));

    // Output write -> close populates cached_sha256; reopening/writing invalidates it.
    layer.open_output(1, "out.aux").expect("open aux");
    layer.write_output(1, b"\\relax\n");
    layer.close_output(1);
    let aux_sha = crate::checkpoint::sha256(b"\\relax\n");
    assert_eq!(layer.overlay_cached_sha256("out.aux"), Some(aux_sha));

    layer.open_output(1, "out.aux").expect("reopen aux");
    layer.write_output(1, b"\\changed\n");
    layer.flush_outputs();
    assert_eq!(
        layer.overlay_cached_sha256("out.aux"),
        None,
        "mutating output bytes must invalidate cached_sha256"
    );

    // Log buffer flush invalidates cached_sha256 if any was set.
    layer.open_log("out.log").expect("open log");
    layer.write_log(b"line 1\n");
    layer.flush_log_buffer();
    assert_eq!(layer.overlay_cached_sha256("out.log"), None);

    // Source overlay replacement invalidates cached_sha256.
    layer.install_source(std::path::Path::new("main.tex"), b"v1".to_vec());
    layer.set_overlay_cached_sha256_for_test("main.tex", crate::checkpoint::sha256(b"v1"));
    assert_eq!(
        layer.overlay_cached_sha256("main.tex"),
        Some(crate::checkpoint::sha256(b"v1"))
    );
    let main_id = std::fs::canonicalize(dir.join("main.tex")).expect("canonical main.tex");
    layer
        .replace_source_overlay_bytes(&main_id, b"v2".to_vec())
        .expect("replace source overlay");
    assert_eq!(layer.overlay_cached_sha256("main.tex"), None);

    cleanup(&dir);
}
