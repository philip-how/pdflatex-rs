//! Focused P0 publication-continuity tests.
//!
//! These cover the opt-in owner/request/head/Unknown state, exact own-write
//! receipt production against the real commit path, exact-delta application,
//! and explicit fail-closed behaviour.  They do not claim a positive edited
//! continuity flow; P0 has none.

use std::path::{Path, PathBuf};

use super::continuity::{DirectoryDelta, DirectoryEntryFacts, DirectoryIdentity};
use super::observation::{LocalBaselineCaps, LocalBaselineFingerprint};
use super::snapshot::{RunUntil, SnapshotBoundary};
use super::snapshot_tests::{copy_tree_preserving, format_path, scratch};
use super::*;

const SOURCE: &[u8] =
    b"\\documentclass{article}\n\\begin{document}\nContinuity fixture.\n\\end{document}\n";
const TWO_PAGE: &[u8] = b"\\documentclass{article}\n\\nofiles\n\\begin{document}\nFirst page text.\n\\newpage\nSecond page text.\n\\end{document}\n";

fn cleanup(dir: &Path) {
    let _ = std::fs::remove_dir_all(dir);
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
    let baseline = root.join("baseline");
    std::fs::create_dir_all(&baseline).expect("baseline");
    std::fs::write(baseline.join("main.tex"), TWO_PAGE).expect("source");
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
                | CommitError::Preflight { .. }
                | CommitError::ContinuityNotReady { .. }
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
