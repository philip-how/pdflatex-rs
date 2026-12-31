//! Focused crate-private tests for the persistent session foundation.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use super::snapshot_tests::format_path;
use super::*;

static NEXT_DIR: AtomicU64 = AtomicU64::new(0);

fn require_format() -> Option<PathBuf> {
    if pdflatex_rs_kpse::default_selfdir().is_none() {
        eprintln!("skipping session test: no TeX installation/selfdir");
        return None;
    }
    let path = format_path();
    if path.is_none() {
        eprintln!("skipping session test: no genuine format (set LRS_SESSION_FORMAT)");
    }
    path
}

fn test_dir(tag: &str) -> PathBuf {
    let n = NEXT_DIR.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("lrs-session-{tag}-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("test dir");
    dir
}

fn cleanup(dir: &Path) {
    let _ = std::fs::remove_dir_all(dir);
}

fn profile() -> SessionProfile {
    SessionProfile {
        clock: ClockProfile::Fixed {
            secs: 946_684_800,
            micros: 0,
        },
        ..SessionProfile::default()
    }
}

fn session(format: &Path, dir: &Path) -> Session {
    Session::new(format, dir, profile()).expect("session")
}

fn article(body: &str) -> String {
    format!("\\documentclass{{article}}\n\\begin{{document}}\n{body}\n\\end{{document}}\n")
}

fn write_source(dir: &Path, name: &str, body: &str) {
    std::fs::write(dir.join(name), article(body)).expect("source");
}

fn run_attempt(session: &Session, source: &str, job: Option<&str>) -> CommittedAttempt {
    let mut attempt = session
        .start(CompileRequest {
            source: SourceInput::Disk {
                path: source.to_string(),
            },
            job_name: job.map(str::to_string),
        })
        .expect("start");
    attempt.run();
    attempt.commit().expect("commit")
}

fn snapshot_outputs(dir: &Path) -> Vec<(String, Vec<u8>)> {
    snapshot_dir(dir)
        .into_iter()
        .filter(|(name, _)| !name.ends_with(".tex"))
        .collect()
}

fn snapshot_dir(dir: &Path) -> Vec<(String, Vec<u8>)> {
    let mut out = Vec::new();
    for entry in std::fs::read_dir(dir).expect("read dir") {
        let entry = entry.expect("entry");
        if entry.file_type().expect("type").is_file() {
            let name = entry.file_name().to_string_lossy().into_owned();
            out.push((name, std::fs::read(entry.path()).expect("file")));
        }
    }
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}

fn assert_has_outputs(files: &[(String, Vec<u8>)], job: &str) {
    for name in [
        format!("{job}.log"),
        format!("{job}.pdf"),
        format!("{job}.aux"),
    ] {
        assert!(
            files
                .iter()
                .any(|(found, bytes)| found == &name && !bytes.is_empty()),
            "missing or empty published {name}: {files:?}"
        );
    }
}

fn assert_same_files(first: &[(String, Vec<u8>)], second: &[(String, Vec<u8>)], context: &str) {
    let names: Vec<&String> = first.iter().map(|(n, _)| n).collect();
    let second_names: Vec<&String> = second.iter().map(|(n, _)| n).collect();
    assert_eq!(names, second_names, "file set changed: {context}");
    for ((name, a), (_, b)) in first.iter().zip(second.iter()) {
        if a != b {
            let at = a.iter().zip(b.iter()).position(|(x, y)| x != y);
            panic!(
                "{context}: {name} differs (first {} bytes, second {} bytes, first diff at {at:?})",
                a.len(),
                b.len()
            );
        }
    }
}

#[test]
fn two_clean_attempts_are_independent_and_exact() {
    let Some(format) = require_format() else {
        return;
    };
    let dir = test_dir("two-clean");
    write_source(
        &dir,
        "main.tex",
        "\\section{One}Hello session.\\par\n\\typeout{SESSION-MARK}",
    );
    let session = session(&format, &dir);
    // The fixed schedule seeds the main auxiliary.  A warm attempt
    // establishes that baseline so later clean attempts compare like the
    // frozen single-pass oracle (whose aux is present).
    let warm = run_attempt(&session, "main.tex", None);
    assert!(!warm.status.exit_failure, "warm attempt failed");
    let first = run_attempt(&session, "main.tex", None);
    assert!(!first.status.exit_failure, "clean attempt failed");
    let first_files = snapshot_dir(&dir);
    assert_has_outputs(&first_files, "main");
    assert!(
        first.files.journal.iter().any(|event| matches!(
            event,
            JournalEvent::Publish {
                role: PublishRole::Pdf,
                ..
            }
        )),
        "committed journal must retain the PDF publication event"
    );
    let second = run_attempt(&session, "main.tex", None);
    assert!(!second.status.exit_failure, "second clean attempt failed");
    let second_files = snapshot_dir(&dir);
    assert_same_files(
        &first_files,
        &second_files,
        "two sequential session attempts",
    );
    let third = run_attempt(&session, "main.tex", None);
    assert!(!third.status.exit_failure);
    assert_same_files(&first_files, &snapshot_dir(&dir), "third session attempt");
    for (name, bytes) in &first_files {
        if name.ends_with(".log") {
            let log = String::from_utf8_lossy(bytes);
            assert!(log.contains("SESSION-MARK"), "missing marker: {log}");
        }
    }
    cleanup(&dir);
}

#[test]
fn discard_leaves_prior_artifacts_and_following_attempt_exact() {
    let Some(format) = require_format() else {
        return;
    };
    let dir = test_dir("discard");
    write_source(&dir, "main.tex", "discard baseline");
    let session = session(&format, &dir);
    // Warm the auxiliary baseline before measuring discard.
    let warm = run_attempt(&session, "main.tex", None);
    assert!(!warm.status.exit_failure);
    let first = run_attempt(&session, "main.tex", None);
    assert!(!first.status.exit_failure);
    let before = snapshot_dir(&dir);
    assert_has_outputs(&before, "main");

    let mut attempt = session
        .start(CompileRequest {
            source: SourceInput::Disk {
                path: "main.tex".into(),
            },
            job_name: None,
        })
        .expect("start discarded attempt");
    attempt.run();
    attempt.discard();
    assert_eq!(before, snapshot_dir(&dir), "discard changed durable files");

    let third = run_attempt(&session, "main.tex", None);
    assert!(!third.status.exit_failure);
    assert_eq!(before, snapshot_dir(&dir));
    cleanup(&dir);
}

#[test]
fn memory_source_matches_staged_bytes_and_never_writes_disk() {
    let Some(format) = require_format() else {
        return;
    };
    let staged = test_dir("staged");
    let overlaid = test_dir("overlaid");
    let body = "\\section{Memory}Unsaved source bytes.";
    let bytes = article(body).into_bytes();
    std::fs::write(staged.join("main.tex"), &bytes).expect("staged source");
    let disk_bytes = article("\\section{Disk}This must not be read.").into_bytes();
    std::fs::write(overlaid.join("main.tex"), &disk_bytes).expect("disk source");

    let staged_session = session(&format, &staged);
    let staged_result = run_attempt(&staged_session, "main", None);
    assert!(!staged_result.status.exit_failure);
    let staged_files = snapshot_outputs(&staged);
    let staged_disk = std::fs::read(staged.join("main.tex")).expect("staged source");

    let overlaid_session = session(&format, &overlaid);
    let mut attempt = overlaid_session
        .start(CompileRequest {
            source: SourceInput::Memory {
                logical_path: "main".into(),
                bytes: bytes.clone(),
            },
            job_name: None,
        })
        .expect("start overlay");
    attempt.run();
    let result = attempt.commit().expect("commit overlay");
    assert!(!result.status.exit_failure);
    let overlay_files = snapshot_outputs(&overlaid);
    assert_has_outputs(&overlay_files, "main");
    assert_same_files(
        &staged_files,
        &overlay_files,
        "memory source vs staged clean bytes",
    );
    assert_eq!(
        std::fs::read(overlaid.join("main.tex")).expect("disk source"),
        disk_bytes,
        "the unsaved-source overlay must never write the disk source"
    );
    assert_eq!(staged_disk, bytes, "staged bytes are unchanged");
    cleanup(&staged);
    cleanup(&overlaid);
}

#[test]
fn openout_truncation_read_after_write_and_generated_input() {
    let Some(format) = require_format() else {
        return;
    };
    let dir = test_dir("openout");
    std::fs::write(dir.join("probe.txt"), b"preexisting-content\n").expect("probe");
    write_source(
        &dir,
        "main.tex",
        "\\immediate\\openout1=probe.txt\n\
         \\immediate\\write1{first}\n\
         \\immediate\\closeout1\n\
         \\immediate\\openin2=probe.txt\n\
         \\read2 to \\probe\n\
         \\immediate\\closein2\n\
         \\typeout{READ-ONE:\\probe}\n\
         \\immediate\\openout1=probe.txt\n\
         \\immediate\\write1{second}\n\
         \\immediate\\closeout1\n\
         \\immediate\\openin2=probe.txt\n\
         \\read2 to \\probe\n\
         \\immediate\\closein2\n\
         \\typeout{READ-TWO:\\probe}\n\
         \\typeout{SIZE:\\pdffilesize{probe.txt}}\n\
         \\typeout{MD5:\\pdfmdfivesum file {probe.txt}}\n\
         \\typeout{DUMP:\\pdffiledump offset 1 length 3 {probe.txt}}\n\
         \\immediate\\openout1=generated.tex\n\
         \\immediate\\write1{generated-text}\n\
         \\immediate\\closeout1\n\
         \\input{generated.tex}",
    );
    let session = session(&format, &dir);
    let result = run_attempt(&session, "main.tex", None);
    assert!(!result.status.exit_failure);
    let log = std::fs::read_to_string(dir.join("main.log")).expect("log");
    assert!(log.contains("READ-ONE:first"), "truncation/read: {log}");
    assert!(log.contains("READ-TWO:second"), "reopen/read: {log}");
    assert!(log.contains("SIZE:7"), "size of the current overlay: {log}");
    assert!(log.contains("DUMP:65636F"), "range dump of second: {log}");
    assert_eq!(
        std::fs::read(dir.join("probe.txt")).expect("probe"),
        b"second\n",
        "commit publishes the final logical contents"
    );
    assert_eq!(
        std::fs::read(dir.join("generated.tex")).expect("generated"),
        b"generated-text\n"
    );
    let journal = read_last_journal(&session, "main.tex");
    assert!(
        journal_lookup_overlay(&journal, b"generated.tex", pdflatex_rs_kpse::Format::Tex),
        "generated input must resolve through the overlay"
    );
    cleanup(&dir);
}

// Re-run once to collect a journal for assertions without exposing it through
// the durable result API.
fn read_last_journal(session: &Session, source: &str) -> Vec<JournalEvent> {
    let mut attempt = session
        .start(CompileRequest {
            source: SourceInput::Disk {
                path: source.into(),
            },
            job_name: None,
        })
        .expect("journal start");
    attempt.run();
    let events = attempt.journal().events().to_vec();
    attempt.discard();
    events
}

fn journal_lookup_overlay(
    events: &[JournalEvent],
    name: &[u8],
    format: pdflatex_rs_kpse::Format,
) -> bool {
    events.iter().any(|event| match event {
        JournalEvent::Lookup {
            format: found,
            name: found_name,
            outcome: LookupOutcome::Present { via, .. },
        } => *found == format && found_name == name && *via == LookupVia::Overlay,
        _ => false,
    })
}

#[test]
fn two_interleaved_sessions_use_their_own_cwd_and_texinputs() {
    let Some(format) = require_format() else {
        return;
    };
    let a = test_dir("interleave-a");
    let b = test_dir("interleave-b");
    std::fs::create_dir_all(a.join("extra")).expect("a extra");
    std::fs::create_dir_all(b.join("extra")).expect("b extra");
    std::fs::write(a.join("extra/extra.tex"), "\\typeout{EXTRA-A}\n").expect("a extra");
    std::fs::write(b.join("extra/extra.tex"), "\\typeout{EXTRA-B}\n").expect("b extra");
    write_source(&a, "main.tex", "\\input{extra.tex}\nA-body");
    write_source(&b, "main.tex", "\\input{extra.tex}\nB-body");
    let texinputs = |dir: &Path| {
        format!(
            "{}/extra:$TEXMFDOTDIR:$TEXMF/tex/{{$progname,generic,latex,}}//",
            dir.display()
        )
    };
    let session_a = Session::new_with_env_overrides(
        &format,
        &a,
        profile(),
        vec![("TEXINPUTS".into(), texinputs(&a))],
    )
    .expect("session a");
    let session_b = Session::new_with_env_overrides(
        &format,
        &b,
        profile(),
        vec![("TEXINPUTS".into(), texinputs(&b))],
    )
    .expect("session b");

    let mut attempt_a = session_a
        .start(CompileRequest {
            source: SourceInput::Disk {
                path: "main.tex".into(),
            },
            job_name: None,
        })
        .expect("a start");
    let mut attempt_b = session_b
        .start(CompileRequest {
            source: SourceInput::Disk {
                path: "main.tex".into(),
            },
            job_name: None,
        })
        .expect("b start");
    attempt_a.run();
    attempt_b.run();
    let committed_a = attempt_a.commit().expect("a commit");
    let committed_b = attempt_b.commit().expect("b commit");
    assert!(!committed_a.status.exit_failure);
    assert!(!committed_b.status.exit_failure);
    let log_a = std::fs::read_to_string(a.join("main.log")).expect("a log");
    let log_b = std::fs::read_to_string(b.join("main.log")).expect("b log");
    assert!(log_a.contains("EXTRA-A") && !log_a.contains("EXTRA-B"));
    assert!(log_b.contains("EXTRA-B") && !log_b.contains("EXTRA-A"));
    cleanup(&a);
    cleanup(&b);
}

#[test]
fn cross_attempt_state_does_not_leak_into_a_fresh_session() {
    let Some(format) = require_format() else {
        return;
    };
    let dirty_dir = test_dir("leak-dirty");
    let probe = "\\typeout{COUNT:\\the\\count5}\n\
                 \\typeout{YEAR:\\the\\year}\n\
                 \\typeout{DATE:\\pdfcreationdate}\n\
                 \\typeout{RANDOM:\\the\\pdfrandomseed}\n\
                 \\typeout{FONT:\\ifdefined\\leakfont YES\\else NO\\fi}\n\
                 \\typeout{JOB:\\jobname}\n\
                 \\typeout{PDFOBJ:\\the\\pdflastobj}\n\
                 \\typeout{SHELL:\\the\\pdfshellescape}\n\
                 ok";
    write_source(
        &dirty_dir,
        "mutate.tex",
        "\\count5=99\n\
         \\font\\leakfont=cmr10\n\
         \\pdfsetrandomseed 12345\n\
         \\pdfglyphtounicode{leak}{0041}\n\
         \\pdfobj{<< /Leak true >>}\n\
         \\pdfcatalog{/PageMode /UseNone}\n\
         mutated",
    );
    write_source(&dirty_dir, "probe.tex", probe);
    let dirty_session = session(&format, &dirty_dir);
    let mut mutate = dirty_session
        .start(CompileRequest {
            source: SourceInput::Disk {
                path: "mutate.tex".into(),
            },
            job_name: Some("mutate".into()),
        })
        .expect("mutator");
    mutate.run();
    mutate.discard();
    let after_mutation = run_attempt(&dirty_session, "probe.tex", Some("probe"));
    assert!(!after_mutation.status.exit_failure);
    let dirty_log = std::fs::read_to_string(dirty_dir.join("probe.log")).expect("dirty log");

    let fresh_dir = test_dir("leak-fresh");
    write_source(&fresh_dir, "probe.tex", probe);
    let fresh_session = session(&format, &fresh_dir);
    let fresh = run_attempt(&fresh_session, "probe.tex", Some("probe"));
    assert!(!fresh.status.exit_failure);
    let fresh_log = std::fs::read_to_string(fresh_dir.join("probe.log")).expect("fresh log");
    assert_eq!(
        dirty_log, fresh_log,
        "a discarded attempt leaked interpreter or PDF state into the next attempt"
    );
    assert!(fresh_log.contains("COUNT:0"));
    assert!(fresh_log.contains("FONT:NO"));
    assert!(fresh_log.contains("PDFOBJ:0"));
    cleanup(&dirty_dir);
    cleanup(&fresh_dir);
}

#[test]
fn openin_before_openout_keeps_buffered_baseline() {
    let Some(format) = require_format() else {
        return;
    };
    let dir = test_dir("openin-before");
    std::fs::write(dir.join("probe.txt"), b"old-baseline\n").expect("probe");
    write_source(
        &dir,
        "main.tex",
        "\\immediate\\openin2=probe.txt\n\
         \\immediate\\openout1=probe.txt\n\
         \\immediate\\write1{new-output}\n\
         \\immediate\\closeout1\n\
         \\read2 to \\old\n\
         \\immediate\\closein2\n\
         \\typeout{OLD:\\old}\n\
         \\immediate\\openin2=probe.txt\n\
         \\read2 to \\new\n\
         \\immediate\\closein2\n\
         \\typeout{NEW:\\new}",
    );
    let session = session(&format, &dir);
    let result = run_attempt(&session, "main.tex", None);
    assert!(!result.status.exit_failure);
    let log = std::fs::read_to_string(dir.join("main.log")).expect("log");
    assert!(log.contains("OLD:old-baseline"), "buffered baseline: {log}");
    assert!(
        log.contains("NEW:new-output"),
        "new read sees output: {log}"
    );
    cleanup(&dir);
}

#[test]
fn raw_utilities_cover_missing_zero_length_source_and_ranges() {
    let Some(format) = require_format() else {
        return;
    };
    let dir = test_dir("raw-utils");
    let source = article(
        "\\typeout{ZERO:[\\pdffiledump length 0 {absent.dat}]}\n\
         \\typeout{MISSINGSIZE:[\\pdffilesize{absent.dat}]}\n\
         \\typeout{MISSINGMD5:[\\pdfmdfivesum file {absent.dat}]}\n\
         \\typeout{MAINSIZE:\\pdffilesize{main.tex}}\n\
         \\typeout{SHORT:[\\pdffiledump offset 9999 length 5 {main.tex}]}\n\
         \\typeout{WHOLE:\\pdffiledump offset 0 length 99999 {main.tex}}",
    );
    std::fs::write(dir.join("main.tex"), &source).expect("source");
    let session = session(&format, &dir);
    let mut attempt = session
        .start(CompileRequest {
            source: SourceInput::Disk {
                path: "main.tex".into(),
            },
            job_name: None,
        })
        .expect("start");
    attempt.run();
    let journal = attempt.journal().events().to_vec();
    let result = attempt.commit().expect("commit");
    assert!(!result.status.exit_failure);
    let log = std::fs::read_to_string(dir.join("main.log")).expect("log");
    assert!(log.contains("ZERO:[]"), "zero length dump: {log}");
    assert!(log.contains("MISSINGSIZE:[]"), "missing size: {log}");
    assert!(log.contains("MISSINGMD5:[]"), "missing md5: {log}");
    assert!(
        log.contains(&format!("MAINSIZE:{}", source.len())),
        "source size: {log}"
    );
    assert!(log.contains("SHORT:[]"), "past-EOF range: {log}");
    let whole = crate::pdfutil::escape_hex(source.as_bytes());
    assert!(
        log.contains(&format!("WHOLE:{}", String::from_utf8_lossy(&whole))),
        "whole-source range: {log}"
    );
    assert!(
        journal.iter().any(|event| matches!(
            event,
            JournalEvent::Lookup {
                outcome: LookupOutcome::Absent,
                ..
            }
        )),
        "missing observations must be journaled as absent"
    );
    assert!(
        !journal.iter().any(|event| matches!(
            event,
            JournalEvent::Read {
                mode: ReadMode::Range { .. },
                ..
            }
        ) && event_target_ends_with(event, b"absent.dat")),
        "zero-length pdffiledump must not read the missing file"
    );
    cleanup(&dir);
}

fn event_target_ends_with(event: &JournalEvent, suffix: &[u8]) -> bool {
    let target = match event {
        JournalEvent::Read { target, .. } => target,
        _ => return false,
    };
    crate::observation_path_bytes(target).ends_with(suffix)
}

#[test]
fn pdfobj_file_reads_the_current_overlay_contents() {
    let Some(format) = require_format() else {
        return;
    };
    let dir = test_dir("pdfobj-file");
    std::fs::write(dir.join("data.txt"), b"OLD-DISK-PAYLOAD\n").expect("data");
    write_source(
        &dir,
        "main.tex",
        "\\pdfcompresslevel=0\n\
         \\immediate\\openout1=data.txt\n\
         \\immediate\\write1{OVERLAY-PAYLOAD}\n\
         \\immediate\\closeout1\n\
         \\immediate\\pdfobj file {data.txt}\n\
         payload-page",
    );
    let session = session(&format, &dir);
    let result = run_attempt(&session, "main.tex", None);
    assert!(!result.status.exit_failure);
    let pdf = std::fs::read(dir.join("main.pdf")).expect("pdf");
    assert!(
        pdf.windows(b"OVERLAY-PAYLOAD".len())
            .any(|w| w == b"OVERLAY-PAYLOAD"),
        "pdfobj file must embed the attempt's logical bytes"
    );
    assert_eq!(
        std::fs::read(dir.join("data.txt")).expect("data"),
        b"OVERLAY-PAYLOAD\n"
    );
    cleanup(&dir);
}

#[test]
fn image_change_between_attempts_is_observed() {
    let Some(format) = require_format() else {
        return;
    };
    let repo = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs/trial/benchmark-2026-11-11/fixtures/gx-assets");
    let first_png = repo.join("rgb8.png");
    let second_png = repo.join("palette2.png");
    if !first_png.is_file() || !second_png.is_file() {
        return;
    }
    let dir = test_dir("image-change");
    std::fs::copy(&first_png, dir.join("pic.png")).expect("first image");
    std::fs::write(
        dir.join("main.tex"),
        "\\documentclass{article}\n\
         \\usepackage{graphicx}\n\
         \\begin{document}\n\
         Before.\\includegraphics[width=2cm,height=2cm]{pic.png}After.\n\
         \\end{document}\n",
    )
    .expect("source");
    let session = session(&format, &dir);
    let warm = run_attempt(&session, "main.tex", None);
    assert!(!warm.status.exit_failure);
    let first = run_attempt(&session, "main.tex", None);
    assert!(!first.status.exit_failure);
    let first_pdf = std::fs::read(dir.join("main.pdf")).expect("first pdf");
    std::fs::copy(&second_png, dir.join("pic.png")).expect("second image");
    let second = run_attempt(&session, "main.tex", None);
    assert!(!second.status.exit_failure);
    let second_pdf = std::fs::read(dir.join("main.pdf")).expect("second pdf");
    assert_ne!(
        first_pdf, second_pdf,
        "a changed image must be re-read by the next attempt"
    );
    cleanup(&dir);
}

#[test]
fn imported_pdf_stat_and_reread_between_attempts() {
    let Some(format) = require_format() else {
        return;
    };
    let dir = test_dir("import-pdf");
    write_source(&dir, "embedded.tex", "embedded page one");
    let session = session(&format, &dir);
    let embedded = run_attempt(&session, "embedded.tex", Some("embedded"));
    assert!(!embedded.status.exit_failure);
    let first_embedded = std::fs::read(dir.join("embedded.pdf")).expect("embedded pdf");
    write_source(
        &dir,
        "includer.tex",
        "Before.\\pdfximage width 2cm height 2cm {embedded.pdf}\n\
         \\pdfrefximage\\pdflastximage\n\
         \\pdfximage width 2cm height 2cm {embedded.pdf}\n\
         \\pdfrefximage\\pdflastximage After.\\par",
    );
    let warm = run_attempt(&session, "includer.tex", Some("includer"));
    assert!(!warm.status.exit_failure);
    let first = run_attempt(&session, "includer.tex", Some("includer"));
    assert!(!first.status.exit_failure);
    let first_pdf = std::fs::read(dir.join("includer.pdf")).expect("includer pdf");

    write_source(
        &dir,
        "embedded.tex",
        "embedded page two with different text",
    );
    let embedded = run_attempt(&session, "embedded.tex", Some("embedded"));
    assert!(!embedded.status.exit_failure);
    assert_ne!(
        first_embedded,
        std::fs::read(dir.join("embedded.pdf")).expect("changed embedded pdf")
    );
    let second = run_attempt(&session, "includer.tex", Some("includer"));
    assert!(!second.status.exit_failure);
    let second_pdf = std::fs::read(dir.join("includer.pdf")).expect("second includer pdf");
    assert_ne!(
        first_pdf, second_pdf,
        "a changed imported PDF must be re-read, not reused from a stale cache"
    );
    cleanup(&dir);
}

#[test]
fn symlink_commit_preserves_link_and_retarget_is_refused() {
    let Some(format) = require_format() else {
        return;
    };
    let dir = test_dir("symlink");
    std::fs::write(dir.join("target.txt"), b"old-target\n").expect("target");
    std::fs::write(dir.join("other.txt"), b"other-target\n").expect("other");
    std::os::unix::fs::symlink("target.txt", dir.join("link.txt")).expect("symlink");
    write_source(
        &dir,
        "main.tex",
        "\\immediate\\openout1=link.txt\n\\immediate\\write1{linked}\n\\immediate\\closeout1",
    );
    let session = session(&format, &dir);
    let result = run_attempt(&session, "main.tex", None);
    assert!(!result.status.exit_failure);
    assert!(std::fs::symlink_metadata(dir.join("link.txt"))
        .expect("link")
        .file_type()
        .is_symlink());
    assert_eq!(
        std::fs::read(dir.join("target.txt")).expect("target"),
        b"linked\n"
    );
    assert_eq!(
        std::fs::read(dir.join("other.txt")).expect("other"),
        b"other-target\n"
    );

    // Open through the link, then retarget it before commit: preflight must
    // refuse before publishing anything.
    let mut attempt = session
        .start(CompileRequest {
            source: SourceInput::Disk {
                path: "main.tex".into(),
            },
            job_name: None,
        })
        .expect("retarget attempt");
    attempt.run();
    std::fs::remove_file(dir.join("link.txt")).expect("unlink");
    std::os::unix::fs::symlink("other.txt", dir.join("link.txt")).expect("retarget");
    match attempt.commit() {
        Err(CommitError::Preflight { reason, .. }) => {
            assert!(reason.contains("symlink"), "reason: {reason}");
        }
        other => panic!("expected preflight refusal, got {other:?}"),
    }
    assert_eq!(
        std::fs::read(dir.join("target.txt")).expect("target"),
        b"linked\n"
    );
    assert_eq!(
        std::fs::read(dir.join("other.txt")).expect("other"),
        b"other-target\n"
    );
    cleanup(&dir);
}

#[test]
fn hardlink_targets_keep_native_content_semantics() {
    let Some(format) = require_format() else {
        return;
    };
    let dir = test_dir("hardlink");
    std::fs::write(dir.join("target.txt"), b"old\n").expect("target");
    std::fs::hard_link(dir.join("target.txt"), dir.join("alias.txt")).expect("hardlink");
    write_source(
        &dir,
        "main.tex",
        "\\immediate\\openout1=alias.txt\n\\immediate\\write1{hard}\n\\immediate\\closeout1\n\
         \\typeout{HARD-DUMP:\\pdffiledump offset 0 length 99 {target.txt}}",
    );
    let session = session(&format, &dir);
    let result = run_attempt(&session, "main.tex", None);
    assert!(!result.status.exit_failure);
    assert_eq!(
        std::fs::read(dir.join("target.txt")).expect("target"),
        b"hard\n"
    );
    assert_eq!(
        std::fs::read(dir.join("alias.txt")).expect("alias"),
        b"hard\n"
    );
    let log = std::fs::read_to_string(dir.join("main.log")).expect("log");
    assert!(
        log.contains("HARD-DUMP:686172640A"),
        "hardlink read view must see the written inode: {log}"
    );
    use std::os::unix::fs::MetadataExt;
    assert_eq!(
        std::fs::metadata(dir.join("target.txt"))
            .expect("meta")
            .nlink(),
        2,
        "direct publication must preserve the hardlink"
    );
    // Two concurrent handles through separate hardlink names are ambiguous.
    let mut layer = FileLayer::new(
        dir.clone(),
        dir.clone(),
        session.resolver().clone(),
        946_684_800,
    );
    layer
        .open_output(1, "target.txt")
        .expect("first hardlink handle");
    match layer.open_output(2, "alias.txt") {
        Err(error) => assert_eq!(error.kind(), std::io::ErrorKind::Unsupported),
        Ok(()) => panic!("two hardlink output handles must be refused"),
    }
    let mut layer = FileLayer::new(
        dir.clone(),
        dir.clone(),
        session.resolver().clone(),
        946_684_800,
    );
    layer.open_output(3, "alias.txt").expect("sequential alias");
    layer.write_output(3, b"seq-one\n");
    layer.close_output(3);
    layer
        .open_output(4, "target.txt")
        .expect("sequential target");
    layer.write_output(4, b"seq-two\n");
    layer.close_output(4);
    let committed = layer.commit().expect("sequential commit");
    assert_eq!(committed.outputs.len(), 1);
    assert_eq!(
        std::fs::read(dir.join("target.txt")).expect("target"),
        b"seq-two\n"
    );
    assert_eq!(
        std::fs::read(dir.join("alias.txt")).expect("alias"),
        b"seq-two\n"
    );
    cleanup(&dir);
}

#[test]
fn file_layer_models_two_handles_and_truncation() {
    let Some(format) = require_format() else {
        return;
    };
    let dir = test_dir("handles");
    let session = session(&format, &dir);
    let mut layer = FileLayer::new(
        dir.clone(),
        dir.clone(),
        session.resolver().clone(),
        946_684_800,
    );
    layer.open_output(1, "shared.txt").expect("open one");
    layer.write_output(1, b"abcdef\n");
    layer.open_output(2, "shared.txt").expect("open two");
    layer.write_output(2, b"XY\n");
    layer.write_output(1, b"Z\n");
    assert_eq!(
        layer
            .read_file(Path::new("shared.txt"), ReadMode::Whole)
            .expect("logical read"),
        b""
    );
    layer.close_output(1);
    assert_eq!(
        layer
            .read_file(Path::new("shared.txt"), ReadMode::Whole)
            .expect("logical read after close one"),
        b"abcdef\nZ\n"
    );
    layer.close_output(2);
    layer.open_output(3, "same.bin").expect("open same one");
    layer.write_output(3, b"AAAA");
    layer.close_output(3);
    let first_stat = layer
        .stat_identity(Path::new("same.bin"))
        .expect("stat one");
    layer.open_output(4, "same.bin").expect("open same two");
    layer.write_output(4, b"BBBB");
    layer.close_output(4);
    let second_stat = layer
        .stat_identity(Path::new("same.bin"))
        .expect("stat two");
    assert_ne!(
        first_stat.2, second_stat.2,
        "same-length content rewrite must change the released-document identity"
    );
    let committed = layer.commit().expect("commit");
    assert_eq!(committed.outputs.len(), 2);
    assert_eq!(
        std::fs::read(dir.join("shared.txt")).expect("durable"),
        b"XY\ndef\nZ\n"
    );
    cleanup(&dir);
}

#[test]
fn terminal_capture_and_zero_page_pdf_are_attempt_local() {
    let Some(format) = require_format() else {
        return;
    };
    let dir = test_dir("terminal-empty");
    write_source(&dir, "main.tex", "\\immediate\\pdfobj{<< /Empty true >>}");
    let session = session(&format, &dir);
    let mut attempt = session
        .start(CompileRequest {
            source: SourceInput::Disk {
                path: "main.tex".into(),
            },
            job_name: None,
        })
        .expect("start");
    attempt.run();
    let terminal = attempt.terminal_bytes().expect("captured terminal");
    assert!(
        terminal.starts_with(b"This is pdflatex-rs"),
        "terminal capture: {}",
        String::from_utf8_lossy(terminal)
    );
    let result = attempt.commit().expect("commit");
    assert!(!result.status.exit_failure);
    let pdf = std::fs::metadata(dir.join("main.pdf")).expect("empty pdf");
    assert_eq!(pdf.len(), 0, "zero-page PDF is an empty output entry");
    cleanup(&dir);
}

#[test]
fn recovered_tex_error_commits_but_cancelled_attempt_discards() {
    let Some(format) = require_format() else {
        return;
    };
    let dir = test_dir("recovered");
    write_source(&dir, "main.tex", "before\\undefinedsessioncommand after");
    let session = session(&format, &dir);
    let result = run_attempt(&session, "main.tex", None);
    assert!(
        result.status.exit_failure,
        "recovered error must set status"
    );
    assert!(
        result.files.pdf.is_some(),
        "recovered error keeps native outputs"
    );
    let before = snapshot_dir(&dir);
    assert!(
        String::from_utf8_lossy(&std::fs::read(dir.join("main.log")).unwrap())
            .contains("Undefined control sequence")
    );

    let mut cancelled = session
        .start(CompileRequest {
            source: SourceInput::Disk {
                path: "main.tex".into(),
            },
            job_name: None,
        })
        .expect("cancel attempt");
    cancelled.run();
    cancelled.discard();
    assert_eq!(before, snapshot_dir(&dir));
    cleanup(&dir);
}

// ---------------------------------------------------------------------
// Six-case acceptance campaign.  It is intentionally gated: the ordinary
// suite runs the focused tests above, while the retained measurement run sets
// `LRS_SESSION_CAMPAIGN=1` and a campaign root.
// ---------------------------------------------------------------------

const AUX_SUFFIXES: &[&str] = &[
    ".aux", ".bbl", ".bcf", ".idx", ".ind", ".lof", ".lot", ".nav", ".out", ".snm", ".toc",
];

struct CampaignCase {
    id: &'static str,
    kind: &'static str,
    source: &'static str,
    job: &'static str,
    assets: &'static [&'static str],
    warm: &'static [&'static str],
}

const CAMPAIGN_CASES: &[CampaignCase] = &[
    CampaignCase {
        id: "hello",
        kind: "fixture",
        source: "hello.tex",
        job: "hello",
        assets: &[],
        warm: &[],
    },
    CampaignCase {
        id: "gx",
        kind: "fixture",
        source: "gx-article.tex",
        job: "gx-article",
        assets: &["gx-assets"],
        warm: &[],
    },
    CampaignCase {
        id: "arxiv-2611.14493",
        kind: "corpus",
        source: "main.tex",
        job: "main",
        assets: &[],
        warm: &[],
    },
    CampaignCase {
        id: "arxiv-2401.02010",
        kind: "corpus",
        source: "main.tex",
        job: "main",
        assets: &[],
        warm: &[],
    },
    CampaignCase {
        id: "arxiv-2611.14140",
        kind: "corpus",
        source: "Main.tex",
        job: "Main",
        assets: &[],
        warm: &[],
    },
    CampaignCase {
        id: "arxiv-2611.14514",
        kind: "corpus",
        source: "main.tex",
        job: "main",
        assets: &[],
        warm: &["main.listing", "main.ptc"],
    },
];

fn hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        out.push_str(&format!("{byte:02x}"));
    }
    out
}

fn copy_tree(src: &Path, dest: &Path) {
    for entry in std::fs::read_dir(src).expect("read tree") {
        let entry = entry.expect("entry");
        let ty = entry.file_type().expect("type");
        let target = dest.join(entry.file_name());
        if ty.is_dir() {
            std::fs::create_dir_all(&target).expect("mkdir");
            copy_tree(&entry.path(), &target);
        } else if ty.is_file() {
            std::fs::copy(entry.path(), target).expect("copy");
        }
    }
}

fn prepare_case_dir(case: &CampaignCase, dest: &Path, fix: &Path, corpus: &Path, seeds: &Path) {
    let _ = std::fs::remove_dir_all(dest);
    std::fs::create_dir_all(dest).expect("case dir");
    if case.kind == "fixture" {
        std::fs::copy(fix.join(case.source), dest.join(case.source)).expect("fixture source");
        for asset in case.assets {
            let path = fix.join(asset);
            if path.is_dir() {
                for entry in std::fs::read_dir(&path).expect("assets") {
                    let entry = entry.expect("asset");
                    if entry.file_type().expect("type").is_file() {
                        std::fs::copy(entry.path(), dest.join(entry.file_name()))
                            .expect("asset copy");
                    }
                }
            }
        }
    } else {
        copy_tree(&corpus.join(case.id).join("prepared"), dest);
    }
    let seed = seeds.join(case.id);
    for entry in std::fs::read_dir(&seed).expect("seed dir") {
        let entry = entry.expect("seed");
        if entry.file_type().expect("type").is_file() {
            let name = entry.file_name();
            let keep = entry
                .path()
                .extension()
                .and_then(|ext| ext.to_str())
                .map(|ext| AUX_SUFFIXES.contains(&format!(".{ext}").as_str()))
                .unwrap_or(false)
                || case.warm.iter().any(|warm| name.to_string_lossy() == *warm);
            if keep {
                std::fs::copy(entry.path(), dest.join(name)).expect("seed copy");
            }
        }
    }
}

fn artifact_union(dir: &Path, job: &str) -> Vec<(String, Vec<u8>)> {
    let mut out = Vec::new();
    for entry in std::fs::read_dir(dir).expect("artifact dir") {
        let entry = entry.expect("entry");
        if !entry.file_type().expect("type").is_file() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        let is_aux = Path::new(&name)
            .extension()
            .and_then(|ext| ext.to_str())
            .map(|ext| AUX_SUFFIXES.contains(&format!(".{ext}").as_str()))
            .unwrap_or(false);
        let is_extra = name == "main.listing" || name == "main.ptc";
        if is_aux || is_extra || name == format!("{job}.log") || name == format!("{job}.pdf") {
            out.push((name, std::fs::read(entry.path()).expect("artifact")));
        }
    }
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}

fn artifact_digest(files: &[(String, Vec<u8>)], only_aux: bool, job: &str) -> String {
    let mut bytes = Vec::new();
    for (name, data) in files {
        if only_aux && (name == &format!("{job}.log") || name == &format!("{job}.pdf")) {
            continue;
        }
        bytes.extend_from_slice(name.as_bytes());
        bytes.push(0);
        bytes.extend_from_slice(&crate::checkpoint::sha256(data));
        bytes.push(b'\n');
    }
    hex(&crate::checkpoint::sha256(&bytes))
}

fn frozen_run(
    frozen: &Path,
    format: &Path,
    case: &CampaignCase,
    dir: &Path,
    fix: &Path,
    corpus: &Path,
    seeds: &Path,
) -> std::process::Output {
    prepare_case_dir(case, dir, fix, corpus, seeds);
    let mut command = std::process::Command::new(frozen);
    command
        .current_dir(dir)
        .arg("-interaction=batchmode")
        .arg("-no-shell-escape")
        .arg(format!("-fmt={}", format.display()))
        .arg(format!("-jobname={}", case.job))
        .arg("-progname=pdflatex")
        .arg(case.source)
        .env("SOURCE_DATE_EPOCH", "946684800")
        .env("FORCE_SOURCE_DATE", "1")
        .env("TZ", "UTC")
        .env("LC_ALL", "C")
        .env("LANG", "C")
        .env("TMPDIR", "/var/tmp")
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    command.output().expect("frozen run")
}

#[test]
fn fixed_six_case_three_attempt_campaign() {
    if std::env::var_os("LRS_SESSION_CAMPAIGN").is_none() {
        eprintln!("skipping gated six-case campaign (set LRS_SESSION_CAMPAIGN=1)");
        return;
    }
    let home = PathBuf::from(std::env::var_os("HOME").expect("HOME"));
    let frozen = home.join(".cache/latex-rs-perf-flush-node-clone-2026-11-15/bin/lrs-vm-candidate");
    let frozen_format =
        home.join(".cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt");
    let Some(format) = require_format() else {
        return;
    };
    let corpus =
        home.join(".cache/latex-rs-build-tmp/corpus-current-108-readiness-2026-11-13/cases");
    let seeds = home.join(".cache/latex-rs-incremental-foundation-2026-11-15/seed");
    let fix = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs/trial/benchmark-2026-11-11/fixtures");
    if !frozen.is_file() || !frozen_format.is_file() || !corpus.is_dir() || !seeds.is_dir() {
        eprintln!("session campaign inputs unavailable; skipping");
        return;
    }
    let root = std::env::var_os("LRS_SESSION_CAMPAIGN_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/var/tmp/lrs-session-campaign-2026-11-16"));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).expect("campaign root");

    let mut summary = String::from(
        "case\tattempt\tstatus\tpdf_match\tlog_match\taux_match\tsetup_ms\tcompile_ms\tpublication_ms\ttotal_ms\tpdf_sha\tlog_sha\taux_sha\n",
    );
    let mut frozen_tsv = String::from("case\trun\twall_ms\tpdf_sha\tlog_sha\taux_sha\n");
    let mut startup_tsv = String::from("case\tstartup_ms\n");
    let mut failures = Vec::new();

    for case in CAMPAIGN_CASES {
        let case_root = root.join(case.id);
        std::fs::create_dir_all(&case_root).expect("case root");
        let mut native_files = Vec::new();
        let mut native_dirs = Vec::new();
        for run in 0..3 {
            let dir = case_root.join(format!("native-{run}"));
            let start = Instant::now();
            let output = frozen_run(&frozen, &frozen_format, case, &dir, &fix, &corpus, &seeds);
            let wall = start.elapsed();
            assert!(
                output.status.success(),
                "{} frozen run {run} failed: {:?}",
                case.id,
                output.status
            );
            let files = artifact_union(&dir, case.job);
            assert!(!files.is_empty(), "{} produced no artifacts", case.id);
            let pdf = files
                .iter()
                .find(|(name, _)| name == &format!("{}.pdf", case.job))
                .map(|(_, data)| data.clone())
                .expect("native pdf");
            let log = files
                .iter()
                .find(|(name, _)| name == &format!("{}.log", case.job))
                .map(|(_, data)| data.clone())
                .expect("native log");
            assert!(
                !String::from_utf8_lossy(&log)
                    .lines()
                    .any(|line| line.starts_with('!')),
                "{} frozen run {run} has a TeX error",
                case.id
            );
            frozen_tsv.push_str(&format!(
                "{}\t{}\t{:.3}\t{}\t{}\t{}\n",
                case.id,
                run,
                wall.as_secs_f64() * 1000.0,
                hex(&crate::checkpoint::sha256(&pdf)),
                hex(&crate::checkpoint::sha256(&log)),
                artifact_digest(&files, true, case.job)
            ));
            if run == 0 {
                native_files = files;
            } else {
                assert_same_files(&native_files, &files, "frozen repeat");
            }
            native_dirs.push(dir);
        }

        let session_dir = case_root.join("session");
        prepare_case_dir(case, &session_dir, &fix, &corpus, &seeds);
        let profile = SessionProfile {
            interaction: crate::cmd::BATCH_MODE,
            etex: true,
            shell_escape: crate::shellescape::ShellEscapePolicy::new(
                crate::shellescape::ShellEscapeRequest::Disabled,
            )
            .expect("disabled shell policy"),
            progname: "pdflatex".into(),
            clock: ClockProfile::Live,
            terminal: TerminalPolicy::Capture,
            stdin: StdinPolicy::Closed,
            translate_file: None,
            observation: crate::session::ObservationPolicy::Disabled,
            continuity: crate::session::ContinuityPolicy::Disabled,
        };
        let session = Session::new_with_env_overrides(
            &format,
            &session_dir,
            profile,
            vec![
                ("SOURCE_DATE_EPOCH".into(), "946684800".into()),
                ("FORCE_SOURCE_DATE".into(), "1".into()),
                ("LC_ALL".into(), "C".into()),
                ("LANG".into(), "C".into()),
            ],
        )
        .expect("campaign session");
        startup_tsv.push_str(&format!(
            "{}\t{:.3}\n",
            case.id,
            session.startup_elapsed().as_secs_f64() * 1000.0
        ));
        for attempt_index in 0..3 {
            let mut attempt = session
                .start(CompileRequest {
                    source: SourceInput::Disk {
                        path: case.source.into(),
                    },
                    job_name: Some(case.job.into()),
                })
                .expect("campaign attempt");
            let status = attempt.run();
            let committed = attempt.commit().expect("campaign commit");
            let files = artifact_union(&session_dir, case.job);
            let pdf = files
                .iter()
                .find(|(name, _)| name == &format!("{}.pdf", case.job))
                .map(|(_, data)| data.clone())
                .expect("session pdf");
            let log = files
                .iter()
                .find(|(name, _)| name == &format!("{}.log", case.job))
                .map(|(_, data)| data.clone())
                .expect("session log");
            let native_pdf = native_files
                .iter()
                .find(|(name, _)| name == &format!("{}.pdf", case.job))
                .map(|(_, data)| data.clone())
                .expect("native pdf");
            let native_log = native_files
                .iter()
                .find(|(name, _)| name == &format!("{}.log", case.job))
                .map(|(_, data)| data.clone())
                .expect("native log");
            let pdf_match = pdf == native_pdf;
            let log_match = log == native_log;
            let aux_match = artifact_digest(&files, true, case.job)
                == artifact_digest(&native_files, true, case.job);
            if !pdf_match || !log_match || !aux_match {
                failures.push(format!(
                    "{} attempt {attempt_index}: pdf={pdf_match} log={log_match} aux={aux_match}",
                    case.id
                ));
            }
            let session_errors = String::from_utf8_lossy(&log)
                .lines()
                .filter(|line| line.starts_with('!'))
                .count();
            if session_errors != 0 {
                failures.push(format!(
                    "{} attempt {attempt_index}: {session_errors} new TeX error line(s)",
                    case.id
                ));
            }
            summary.push_str(&format!(
                "{}\t{}\t{}\t{}\t{}\t{}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{}\t{}\t{}\n",
                case.id,
                attempt_index,
                if status.exit_failure {
                    "exit-failure"
                } else {
                    "ok"
                },
                pdf_match,
                log_match,
                aux_match,
                committed.timings.setup.as_secs_f64() * 1000.0,
                committed.timings.compile.as_secs_f64() * 1000.0,
                committed.timings.publication.as_secs_f64() * 1000.0,
                (committed.timings.setup
                    + committed.timings.compile
                    + committed.timings.publication)
                    .as_secs_f64()
                    * 1000.0,
                hex(&crate::checkpoint::sha256(&pdf)),
                hex(&crate::checkpoint::sha256(&log)),
                artifact_digest(&files, true, case.job)
            ));
        }
    }
    std::fs::write(root.join("summary.tsv"), summary).expect("summary");
    std::fs::write(root.join("frozen.tsv"), frozen_tsv).expect("frozen summary");
    std::fs::write(root.join("startup.tsv"), startup_tsv).expect("startup summary");
    assert!(
        failures.is_empty(),
        "session campaign differences:\n{}",
        failures.join("\n")
    );
}

#[test]
fn unwritable_output_parent_is_refused_at_openout() {
    use std::os::unix::fs::PermissionsExt;
    let Some(format) = require_format() else {
        return;
    };
    let dir = test_dir("unwritable");
    let ro = dir.join("ro");
    std::fs::create_dir(&ro).expect("ro");
    write_source(
        &dir,
        "main.tex",
        "\\immediate\\openout1=ro/probe.txt\n\\immediate\\write1{denied}\n\\immediate\\closeout1",
    );
    std::fs::set_permissions(&ro, std::fs::Permissions::from_mode(0o555)).expect("chmod");
    let session = session(&format, &dir);
    let mut attempt = session
        .start(CompileRequest {
            source: SourceInput::Disk {
                path: "main.tex".into(),
            },
            job_name: None,
        })
        .expect("start");
    let status = attempt.run();
    attempt.discard();
    std::fs::set_permissions(&ro, std::fs::Permissions::from_mode(0o755)).expect("chmod back");
    assert!(status.exit_failure, "openout must fail like File::create");
    assert!(
        !ro.join("probe.txt").exists(),
        "no durable file may be created after a refused open"
    );
    cleanup(&dir);
}

#[test]
fn late_publication_failure_is_a_typed_partial() {
    let Some(format) = require_format() else {
        return;
    };
    let dir = test_dir("late-fail");
    let session = session(&format, &dir);
    let mut layer = FileLayer::new(
        dir.clone(),
        dir.clone(),
        session.resolver().clone(),
        946_684_800,
    );
    layer.open_log("job.log").expect("log preflight");
    layer.write_log(b"log bytes\n");
    layer.open_output(1, "out.txt").expect("output preflight");
    layer.write_output(1, b"data");
    layer.fail_after_publications(1);
    match layer.commit() {
        Err(CommitError::Partial {
            published,
            target_may_be_partial,
            ..
        }) => {
            assert_eq!(published.len(), 1, "the log was published before failure");
            assert!(!target_may_be_partial, "remaining target is absent");
        }
        other => panic!("expected typed partial publication failure, got {other:?}"),
    }
    assert!(dir.join("job.log").is_file());
    assert!(!dir.join("out.txt").exists());
    cleanup(&dir);
}

#[test]
fn native_valid_long_output_name_is_published() {
    let Some(format) = require_format() else {
        return;
    };
    let dir = test_dir("long-name");
    let session = session(&format, &dir);
    let mut layer = FileLayer::new(
        dir.clone(),
        dir.clone(),
        session.resolver().clone(),
        946_684_800,
    );
    let long = format!("{}.txt", "x".repeat(250));
    layer.open_output(1, &long).expect("open long name");
    layer.write_output(1, b"long-name-data");
    let committed = layer.commit().expect("publish long name");
    assert_eq!(committed.outputs.len(), 1);
    assert_eq!(
        std::fs::read(dir.join(&long)).expect("long output"),
        b"long-name-data"
    );
    cleanup(&dir);
}

#[test]
fn journal_records_local_database_and_negative_lookups() {
    let Some(format) = require_format() else {
        return;
    };
    let dir = test_dir("journal-lookups");
    write_source(
        &dir,
        "main.tex",
        "{\\font\\latefont=cmr10\\latefont A}\\typeout{MISS:[\\pdffilesize{absent.dat}]} page",
    );
    let session = session(&format, &dir);
    let mut attempt = session
        .start(CompileRequest {
            source: SourceInput::Disk {
                path: "main.tex".into(),
            },
            job_name: None,
        })
        .expect("start");
    attempt.run();
    let journal = attempt.journal().events().to_vec();
    attempt.discard();
    let has = |format: pdflatex_rs_kpse::Format, name: &[u8], via: LookupVia| {
        journal.iter().any(|event| match event {
            JournalEvent::Lookup {
                format: found,
                name: found_name,
                outcome: LookupOutcome::Present { via: found_via, .. },
            } => *found == format && found_name == name && *found_via == via,
            _ => false,
        })
    };
    assert!(has(
        pdflatex_rs_kpse::Format::Tex,
        b"main.tex",
        LookupVia::Local
    ));
    assert!(has(
        pdflatex_rs_kpse::Format::Tex,
        b"article.cls",
        LookupVia::Database
    ));
    assert!(has(
        pdflatex_rs_kpse::Format::Map,
        b"pdftex.map",
        LookupVia::Database
    ));
    assert!(journal.iter().any(|event| matches!(
        event,
        JournalEvent::Lookup {
            name,
            outcome: LookupOutcome::Absent,
            ..
        } if name == b"absent.dat"
    )));
    cleanup(&dir);
}

#[test]
fn font_map_type1_encoding_and_vf_reads_are_journaled() {
    let Some(format) = require_format() else {
        return;
    };
    let dir = test_dir("font-journal");
    write_source(
        &dir,
        "main.tex",
        "\\pdfmapline{=cmtt10 CMTT10 \" TeXnANSIEncoding ReEncodeFont \" <q-rm.enc <cmtt10.pfb}\n\
         {\\font\\myfont=cmtt10 at 10pt\\myfont A}",
    );
    let session = session(&format, &dir);
    let mut attempt = session
        .start(CompileRequest {
            source: SourceInput::Disk {
                path: "main.tex".into(),
            },
            job_name: None,
        })
        .expect("start");
    attempt.run();
    let journal = attempt.journal().events().to_vec();
    attempt.discard();
    let lookup = |format: pdflatex_rs_kpse::Format, name: &[u8]| {
        journal.iter().any(|event| match event {
            JournalEvent::Lookup {
                format: found,
                name: found_name,
                ..
            } => *found == format && found_name == name,
            _ => false,
        })
    };
    assert!(
        lookup(pdflatex_rs_kpse::Format::Tfm, b"cmtt10.tfm"),
        "tfm lookup"
    );
    assert!(
        lookup(pdflatex_rs_kpse::Format::Type1, b"cmtt10.pfb"),
        "Type 1 program lookup"
    );
    assert!(
        lookup(pdflatex_rs_kpse::Format::Enc, b"q-rm.enc"),
        "encoding lookup"
    );
    assert!(
        lookup(pdflatex_rs_kpse::Format::Vf, b"cmtt10.vf"),
        "VF probe"
    );
    cleanup(&dir);
}

#[test]
fn attempt_elapsed_time_starts_fresh_and_does_not_expose_uptime() {
    let Some(format) = require_format() else {
        return;
    };
    let dir = test_dir("elapsed");
    write_source(&dir, "main.tex", "\\typeout{ELAPSED:\\the\\pdfelapsedtime}");
    let session = session(&format, &dir);
    // Let the test process itself age a little; the attempt timer must still
    // start at the attempt, not at process or session start.
    std::thread::sleep(std::time::Duration::from_millis(50));
    let result = run_attempt(&session, "main.tex", None);
    assert!(!result.status.exit_failure);
    let log = std::fs::read_to_string(dir.join("main.log")).expect("log");
    let value: i64 = log
        .lines()
        .find_map(|line| line.strip_prefix("ELAPSED:"))
        .expect("elapsed line")
        .trim()
        .parse()
        .expect("numeric elapsed");
    assert_eq!(
        value, 0,
        "the fixed attempt clock must report zero elapsed ticks"
    );
    cleanup(&dir);
    let live_dir = test_dir("elapsed-live");
    write_source(
        &live_dir,
        "main.tex",
        "\\typeout{ELAPSED:\\the\\pdfelapsedtime}",
    );
    let live_session = Session::new(
        &format,
        &live_dir,
        SessionProfile {
            clock: ClockProfile::Live,
            ..profile()
        },
    )
    .expect("live session");
    std::thread::sleep(std::time::Duration::from_millis(50));
    let result = run_attempt(&live_session, "main.tex", None);
    assert!(!result.status.exit_failure);
    let log = std::fs::read_to_string(live_dir.join("main.log")).expect("live log");
    let value: i64 = log
        .lines()
        .find_map(|line| line.strip_prefix("ELAPSED:"))
        .expect("elapsed line")
        .trim()
        .parse()
        .expect("numeric elapsed");
    assert!(
        (1..=65_536 * 60).contains(&value),
        "live elapsed ticks should reflect this attempt, not session/process uptime: {value}"
    );
    cleanup(&live_dir);
}

#[test]
fn hyperref_changed_source_second_pass_matches_clean_baseline() {
    let Some(format) = require_format() else {
        return;
    };
    let fixtures = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs/trial/hyperref-suffix-edit-contract-2026-11-15/fixture");
    let original = fixtures.join("article-original.tex");
    let edited = fixtures.join("article-edited.tex");
    if !original.is_file() || !edited.is_file() {
        return;
    }
    let first_dir = test_dir("hyperref-first");
    let clean_dir = test_dir("hyperref-clean");
    for dir in [&first_dir, &clean_dir] {
        std::fs::copy(&original, dir.join("original.tex")).expect("original");
        std::fs::copy(&edited, dir.join("edited.tex")).expect("edited");
    }
    let original_bytes = std::fs::read(first_dir.join("original.tex")).expect("original bytes");
    let first_session = session(&format, &first_dir);
    let pass1 = run_attempt(&first_session, "original.tex", Some("article"));
    assert!(!pass1.status.exit_failure, "hyperref pass 1 failed");
    let pass1_aux = std::fs::read(first_dir.join("article.aux")).expect("pass1 aux");
    let pass1_out = std::fs::read(first_dir.join("article.out")).expect("pass1 out");
    std::fs::copy(first_dir.join("article.aux"), clean_dir.join("article.aux"))
        .expect("baseline aux");
    std::fs::copy(first_dir.join("article.out"), clean_dir.join("article.out"))
        .expect("baseline out");
    assert_eq!(
        std::fs::read(clean_dir.join("article.aux")).expect("copied aux"),
        pass1_aux,
        "clean pass-2 starts from the exact pass-1 aux"
    );
    assert_eq!(
        std::fs::read(clean_dir.join("article.out")).expect("copied out"),
        pass1_out,
        "clean pass-2 starts from the exact pass-1 out"
    );
    let pass2 = run_attempt(&first_session, "edited.tex", Some("article"));
    assert!(!pass2.status.exit_failure, "session hyperref pass 2 failed");
    let clean_session = session(&format, &clean_dir);
    let clean_pass2 = run_attempt(&clean_session, "edited.tex", Some("article"));
    assert!(
        !clean_pass2.status.exit_failure,
        "clean hyperref pass 2 failed"
    );
    assert_same_files(
        &snapshot_outputs(&clean_dir),
        &snapshot_outputs(&first_dir),
        "changed-source pass 2 vs equivalent clean pass 2",
    );
    assert_eq!(
        std::fs::read(first_dir.join("original.tex")).expect("original after"),
        original_bytes,
        "the session must not rewrite its source files"
    );
    cleanup(&first_dir);
    cleanup(&clean_dir);
}

#[test]
fn missing_file_and_changed_memory_source_are_reobserved_next_attempt() {
    let Some(format) = require_format() else {
        return;
    };
    let dir = test_dir("reobserve");
    write_source(
        &dir,
        "main.tex",
        "\\IfFileExists{late.tex}{\\typeout{LATE:YES}}{\\typeout{LATE:NO}}",
    );
    let session = session(&format, &dir);
    let first = run_attempt(&session, "main.tex", None);
    assert!(!first.status.exit_failure);
    let first_log = std::fs::read_to_string(dir.join("main.log")).expect("first log");
    assert!(first_log.contains("LATE:NO"), "missing file: {first_log}");
    std::fs::write(dir.join("late.tex"), "\\typeout{LATE-INPUT}\n").expect("late file");
    let second = run_attempt(&session, "main.tex", None);
    assert!(!second.status.exit_failure);
    let second_log = std::fs::read_to_string(dir.join("main.log")).expect("second log");
    assert!(
        second_log.contains("LATE:YES"),
        "a file appearing between attempts must be observed: {second_log}"
    );

    let body = article("first memory body");
    let mut attempt = session
        .start(CompileRequest {
            source: SourceInput::Memory {
                logical_path: "memory.tex".into(),
                bytes: body.into_bytes(),
            },
            job_name: Some("memory".into()),
        })
        .expect("first memory");
    attempt.run();
    let first = attempt.commit().expect("first memory commit");
    assert!(!first.status.exit_failure);
    let first_pdf = std::fs::read(dir.join("memory.pdf")).expect("first memory pdf");
    let changed = article("second memory body with different text");
    let mut attempt = session
        .start(CompileRequest {
            source: SourceInput::Memory {
                logical_path: "memory.tex".into(),
                bytes: changed.into_bytes(),
            },
            job_name: Some("memory".into()),
        })
        .expect("second memory");
    attempt.run();
    let second = attempt.commit().expect("second memory commit");
    assert!(!second.status.exit_failure);
    let second_pdf = std::fs::read(dir.join("memory.pdf")).expect("second memory pdf");
    assert_ne!(first_pdf, second_pdf);
    assert!(
        !dir.join("memory.tex").exists(),
        "memory source must not create the disk source"
    );
    cleanup(&dir);
}

#[test]
fn fatal_attempt_cannot_be_committed() {
    let Some(format) = require_format() else {
        return;
    };
    let dir = test_dir("fatal");
    write_source(&dir, "main.tex", "\\pdfdraftmode=1 page");
    let session = session(&format, &dir);
    let mut attempt = session
        .start(CompileRequest {
            source: SourceInput::Disk {
                path: "main.tex".into(),
            },
            job_name: None,
        })
        .expect("start");
    let status = attempt.run();
    assert!(
        status.exit_failure,
        "pdfdraftmode is a fatal PDF backend error"
    );
    assert!(matches!(attempt.commit(), Err(CommitError::FatalAttempt)));
    assert!(
        !dir.join("main.pdf").exists() && !dir.join("main.aux").exists(),
        "a fatal attempt must not publish"
    );
    cleanup(&dir);
}

#[test]
fn device_output_is_explicitly_refused() {
    let Some(format) = require_format() else {
        return;
    };
    let dir = test_dir("device-output");
    write_source(
        &dir,
        "main.tex",
        "\\immediate\\openout1=/dev/null\n\\immediate\\write1{no}\n\\immediate\\closeout1",
    );
    let session = session(&format, &dir);
    let mut attempt = session
        .start(CompileRequest {
            source: SourceInput::Disk {
                path: "main.tex".into(),
            },
            job_name: None,
        })
        .expect("start");
    let status = attempt.run();
    attempt.discard();
    assert!(status.exit_failure, "device output must be refused");
    assert!(!dir.join("main.pdf").exists());
    cleanup(&dir);
}

#[test]
fn relative_texinputs_finds_overlay_and_keeps_relative_display() {
    let Some(format) = require_format() else {
        return;
    };
    let dir = test_dir("relative-texinputs");
    std::fs::create_dir(dir.join("extra")).expect("extra");
    std::fs::write(dir.join("extra/Disk.TEX"), "\\typeout{DISK-EXTRA}\n").expect("disk extra");
    write_source(
        &dir,
        "main.tex",
        "\\immediate\\openout1=extra/Gen.tex\n\
         \\immediate\\write1{GENERATED-CASE}\n\
         \\immediate\\closeout1\n\
         \\input{gen.tex}\n\
         \\input{disk.tex}",
    );
    let texinputs = "extra:$TEXMFDOTDIR:$TEXMF/tex/{$progname,generic,latex,}//";
    let session = Session::new_with_env_overrides(
        &format,
        &dir,
        profile(),
        vec![("TEXINPUTS".into(), texinputs.into())],
    )
    .expect("session");
    let mut attempt = session
        .start(CompileRequest {
            source: SourceInput::Disk {
                path: "main.tex".into(),
            },
            job_name: None,
        })
        .expect("start");
    attempt.run();
    let journal = attempt.journal().events().to_vec();
    let result = attempt.commit().expect("commit");
    assert!(!result.status.exit_failure);
    let log = std::fs::read_to_string(dir.join("main.log")).expect("log");
    assert!(
        log.contains("(./extra/Gen.tex"),
        "relative display for casefold overlay: {log}"
    );
    assert!(
        log.contains("(./extra/Disk.TEX"),
        "relative display for casefold disk search: {log}"
    );
    assert!(
        journal.iter().any(|event| matches!(
            event,
            JournalEvent::Lookup {
                format: pdflatex_rs_kpse::Format::Tex,
                name,
                outcome: LookupOutcome::Present {
                    via: LookupVia::Overlay,
                    ..
                },
            } if name == b"gen.tex"
        )),
        "overlay-created search-path file must resolve through the overlay"
    );
    assert_eq!(
        std::fs::read(dir.join("extra/Gen.tex")).expect("generated"),
        b"GENERATED-CASE\n"
    );
    cleanup(&dir);
}

#[test]
fn existing_writable_outputs_work_in_a_read_only_directory() {
    use std::os::unix::fs::PermissionsExt;
    let Some(format) = require_format() else {
        return;
    };
    let dir = test_dir("readonly-dir");
    write_source(&dir, "main.tex", "read-only directory compile");
    for name in ["main.log", "main.aux", "main.pdf"] {
        std::fs::write(dir.join(name), b"").expect("preexisting output");
        std::fs::set_permissions(dir.join(name), std::fs::Permissions::from_mode(0o644))
            .expect("file mode");
    }
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o555)).expect("dir mode");
    let session = session(&format, &dir);
    let result = run_attempt(&session, "main.tex", None);
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755)).expect("dir mode");
    assert!(
        !result.status.exit_failure,
        "native-valid existing writable outputs were refused"
    );
    assert!(std::fs::metadata(dir.join("main.pdf")).expect("pdf").len() > 0);
    assert!(std::fs::metadata(dir.join("main.log")).expect("log").len() > 0);
    cleanup(&dir);
}

#[test]
fn dangling_symlink_is_written_through_and_preserved() {
    let Some(format) = require_format() else {
        return;
    };
    let dir = test_dir("dangling-symlink");
    std::os::unix::fs::symlink("missing-target.txt", dir.join("link.txt")).expect("symlink");
    write_source(
        &dir,
        "main.tex",
        "\\immediate\\openout1=link.txt\n\\immediate\\write1{through}\n\\immediate\\closeout1",
    );
    let session = session(&format, &dir);
    let result = run_attempt(&session, "main.tex", None);
    assert!(!result.status.exit_failure);
    assert!(
        std::fs::symlink_metadata(dir.join("link.txt"))
            .expect("link")
            .file_type()
            .is_symlink(),
        "commit must not replace the dangling link with a regular file"
    );
    assert_eq!(
        std::fs::read(dir.join("missing-target.txt")).expect("target"),
        b"through\n"
    );
    cleanup(&dir);
}

#[test]
fn open_output_matches_native_bufwriter_visibility() {
    let Some(format) = require_format() else {
        return;
    };
    let dir = test_dir("output-buffer");
    write_source(
        &dir,
        "main.tex",
        "\\immediate\\openout1=probe.txt\n\
         \\immediate\\write1{abc}\n\
         \\typeout{OPEN-SIZE:\\pdffilesize{probe.txt}}\n\
         \\immediate\\openin2=probe.txt\n\
         \\read2 to \\x\n\
         \\immediate\\closein2\n\
         \\typeout{OPEN-READ:[\\x]}\n\
         \\immediate\\closeout1\n\
         \\typeout{CLOSED-SIZE:\\pdffilesize{probe.txt}}\n\
         \\immediate\\openin2=probe.txt\n\
         \\read2 to \\x\n\
         \\immediate\\closein2\n\
         \\typeout{CLOSED-READ:[\\x]}",
    );
    let session = session(&format, &dir);
    let result = run_attempt(&session, "main.tex", None);
    assert!(!result.status.exit_failure);
    let log = std::fs::read_to_string(dir.join("main.log")).expect("log");
    assert!(log.contains("OPEN-SIZE:0"), "open size: {log}");
    assert!(log.contains("OPEN-READ:[\n\n]"), "open read: {log}");
    assert!(log.contains("CLOSED-SIZE:4"), "closed size: {log}");
    assert!(log.contains("CLOSED-READ:[abc ]"), "closed read: {log}");
    cleanup(&dir);
}

#[test]
fn log_and_pdf_hardlink_aliases_are_refused() {
    let Some(format) = require_format() else {
        return;
    };
    let dir = test_dir("log-pdf-hardlink");
    std::fs::write(dir.join("log.txt"), b"log\n").expect("log");
    std::fs::hard_link(dir.join("log.txt"), dir.join("pdf.txt")).expect("pdf hardlink");
    let session = session(&format, &dir);
    let mut layer = FileLayer::new(
        dir.clone(),
        dir.clone(),
        session.resolver().clone(),
        946_684_800,
    );
    layer.open_log("log.txt").expect("log open");
    match layer.publish_pdf("pdf.txt", b"%PDF") {
        Err(error) => assert_eq!(error.kind(), std::io::ErrorKind::Unsupported),
        Ok(()) => panic!("PDF hardlinked to the log target must be refused"),
    }
    let mut layer = FileLayer::new(
        dir.clone(),
        dir.clone(),
        session.resolver().clone(),
        946_684_800,
    );
    layer.open_output(1, "log.txt").expect("output open");
    match layer.open_log("pdf.txt") {
        Err(error) => assert_eq!(error.kind(), std::io::ErrorKind::Unsupported),
        Ok(()) => panic!("log hardlinked to an output target must be refused"),
    }
    cleanup(&dir);
}

#[test]
fn regular_file_parent_is_not_a_directory() {
    use std::os::unix::fs::PermissionsExt;
    let Some(format) = require_format() else {
        return;
    };
    let dir = test_dir("file-parent");
    std::fs::write(dir.join("out"), b"").expect("parent file");
    std::fs::set_permissions(dir.join("out"), std::fs::Permissions::from_mode(0o755))
        .expect("mode");
    write_source(
        &dir,
        "main.tex",
        "\\immediate\\openout1=out/probe.txt\n\\immediate\\write1{no}\n\\immediate\\closeout1",
    );
    let session = session(&format, &dir);
    let mut attempt = session
        .start(CompileRequest {
            source: SourceInput::Disk {
                path: "main.tex".into(),
            },
            job_name: None,
        })
        .expect("start");
    let status = attempt.run();
    attempt.discard();
    assert!(status.exit_failure, "ENOTDIR must fail at openout");
    assert!(!dir.join("out/probe.txt").exists());
    cleanup(&dir);
}

#[test]
fn review_source_overlay_rejects_all_output_role_aliases() {
    use std::os::unix::fs::symlink;
    let Some(format) = require_format() else {
        return;
    };
    let dir = test_dir("review-source-alias");
    let original = b"durable source must stay unchanged\n";
    std::fs::write(dir.join("main.tex"), original).unwrap();
    symlink("main.tex", dir.join("main.pdf")).unwrap();
    std::fs::hard_link(dir.join("main.tex"), dir.join("hard.tex")).unwrap();
    let session = session(&format, &dir);
    for name in ["main.tex", "main.pdf", "hard.tex"] {
        for role in 0..3 {
            let mut layer = FileLayer::new(
                dir.clone(),
                dir.clone(),
                session.resolver().clone(),
                946_684_800,
            );
            layer.install_source(Path::new("main.tex"), article("unsaved").into_bytes());
            let result = match role {
                0 => layer.open_output(1, name),
                1 => layer.open_log(name),
                _ => layer.publish_pdf(name, b"%PDF-not-source"),
            };
            assert_eq!(
                result.unwrap_err().kind(),
                std::io::ErrorKind::Unsupported,
                "{name}, role {role}"
            );
            assert!(layer.commit().unwrap().published().is_empty());
            assert_eq!(std::fs::read(dir.join("main.tex")).unwrap(), original);
        }
    }
    cleanup(&dir);
}

#[test]
fn review_memory_pdf_alias_failure_preserves_source_and_next_compile() {
    use std::os::unix::fs::symlink;
    let Some(format) = require_format() else {
        return;
    };
    let dir = test_dir("review-memory-pdf");
    let original = b"disk source remains untouched\n";
    std::fs::write(dir.join("main.tex"), original).unwrap();
    symlink("main.tex", dir.join("main.pdf")).unwrap();
    let session = session(&format, &dir);
    let request = || CompileRequest {
        source: SourceInput::Memory {
            logical_path: "main".into(),
            bytes: article("Healthy after refused publication.").into_bytes(),
        },
        job_name: None,
    };
    let mut failed = session.start(request()).unwrap();
    assert!(failed.run().exit_failure);
    assert!(matches!(failed.commit(), Err(CommitError::FatalAttempt)));
    assert_eq!(std::fs::read(dir.join("main.tex")).unwrap(), original);
    assert!(!dir.join("main.log").exists() && !dir.join("main.aux").exists());
    std::fs::remove_file(dir.join("main.pdf")).unwrap();
    let mut healthy = session.start(request()).unwrap();
    assert!(!healthy.run().exit_failure);
    healthy.commit().unwrap();
    let expected = snapshot_outputs(&dir);
    assert_has_outputs(&expected, "main");
    for (name, _) in &expected {
        std::fs::remove_file(dir.join(name)).unwrap();
    }
    let fresh = super::Session::new(&format, &dir, profile()).unwrap();
    let mut clean = fresh.start(request()).unwrap();
    assert!(!clean.run().exit_failure);
    clean.commit().unwrap();
    assert_same_files(
        &expected,
        &snapshot_outputs(&dir),
        "healthy after PDF/source refusal",
    );
    assert_eq!(std::fs::read(dir.join("main.tex")).unwrap(), original);
    cleanup(&dir);
}

#[test]
fn review_absent_target_parent_retarget_refuses_before_publication() {
    use std::os::unix::fs::symlink;
    let Some(format) = require_format() else {
        return;
    };
    for link_depth in 0..=2 {
        let final_link = link_depth != 0;
        let dir = test_dir("review-parent-retarget");
        std::fs::create_dir(dir.join("old")).unwrap();
        std::fs::create_dir(dir.join("new")).unwrap();
        symlink("old", dir.join("hop")).unwrap();
        if link_depth == 1 {
            symlink("hop/missing.txt", dir.join("link.txt")).unwrap();
        } else if link_depth == 2 {
            symlink("hop/missing.txt", dir.join("inner.txt")).unwrap();
            symlink("inner.txt", dir.join("link.txt")).unwrap();
        }
        let name = if final_link {
            "link.txt"
        } else {
            "hop/missing.txt"
        };
        let session = session(&format, &dir);
        let layer = || {
            FileLayer::new(
                dir.clone(),
                dir.clone(),
                session.resolver().clone(),
                946_684_800,
            )
        };
        let mut attempt = layer();
        attempt.open_log("job.log").unwrap();
        attempt.write_log(b"staged log\n");
        attempt.open_output(1, name).unwrap();
        attempt.write_output(1, b"through\n");
        attempt.close_output(1);
        std::fs::remove_file(dir.join("hop")).unwrap();
        symlink("new", dir.join("hop")).unwrap();
        assert!(matches!(
            attempt.commit(),
            Err(CommitError::Preflight { .. })
        ));
        assert!(!dir.join("job.log").exists());
        assert!(!dir.join("old/missing.txt").exists());
        assert!(!dir.join("new/missing.txt").exists());
        // A new attempt sees the new parent normally; the refusal is not a
        // blanket rejection of dangling links or parent symlinks.
        let mut healthy = layer();
        healthy.open_output(1, name).unwrap();
        healthy.write_output(1, b"through\n");
        healthy.close_output(1);
        healthy.commit().unwrap();
        assert_eq!(
            std::fs::read(dir.join("new/missing.txt")).unwrap(),
            b"through\n"
        );
        assert!(!dir.join("old/missing.txt").exists());
        cleanup(&dir);
    }
}

#[test]
fn review_utf8_byte_lookup_preserves_search_suffix_precedence() {
    let Some(format) = require_format() else {
        return;
    };
    let dir = test_dir("review-byte-lookup");
    std::fs::create_dir(dir.join("extra")).unwrap();
    std::fs::write(dir.join("choice.tex"), b"LOCAL\n").unwrap();
    std::fs::write(dir.join("extra/choice.tex"), b"SEARCH\n").unwrap();
    let session = Session::new_with_env_overrides(
        &format,
        &dir,
        profile(),
        vec![(
            "TEXINPUTS".into(),
            "extra:$TEXMFDOTDIR:$TEXMF/tex/{$progname,generic,latex,}//".into(),
        )],
    )
    .unwrap();
    let mut layer = FileLayer::new(
        dir.clone(),
        dir.clone(),
        session.resolver().clone(),
        946_684_800,
    );
    let (found, _) = layer
        .find_file_bytes(b"choice", pdflatex_rs_kpse::Format::Tex)
        .unwrap();
    assert_eq!(
        layer.read_file(&found, ReadMode::Whole).unwrap(),
        b"SEARCH\n"
    );
    // Exact local names still precede configured search, as in native Host.
    std::fs::write(dir.join("choice"), b"EXACT\n").unwrap();
    let (found, _) = layer
        .find_file_bytes(b"choice", pdflatex_rs_kpse::Format::Tex)
        .unwrap();
    assert_eq!(
        layer.read_file(&found, ReadMode::Whole).unwrap(),
        b"EXACT\n"
    );
    // Byte-only local suffix handling remains available without lossy decoding.
    use std::os::unix::ffi::OsStrExt;
    std::fs::write(
        dir.join(std::ffi::OsStr::from_bytes(b"byte-\xff.tex")),
        b"BYTES\n",
    )
    .unwrap();
    let (found, _) = layer
        .find_file_bytes(b"byte-\xff", pdflatex_rs_kpse::Format::Tex)
        .unwrap();
    assert_eq!(
        layer.read_file(&found, ReadMode::Whole).unwrap(),
        b"BYTES\n"
    );
    cleanup(&dir);
}

#[test]
fn review_explicit_casefold_finds_unpublished_overlay() {
    let Some(format) = require_format() else {
        return;
    };
    let dir = test_dir("review-explicit-casefold");
    std::fs::create_dir(dir.join("extra")).unwrap();
    let session = session(&format, &dir);
    let mut layer = FileLayer::new(
        dir.clone(),
        dir.clone(),
        session.resolver().clone(),
        946_684_800,
    );
    layer.open_output(1, "extra/Gen.tex").unwrap();
    layer.write_output(1, b"GENERATED\n");
    layer.close_output(1);
    let parent = format!(
        "../{}/extra/gen.tex",
        dir.file_name().unwrap().to_str().unwrap()
    );
    let absolute = dir.join("extra/gen.tex");
    for name in [
        "./extra/gen.tex",
        parent.as_str(),
        absolute.to_str().unwrap(),
    ] {
        let (found, display) = layer
            .find_file_bytes(name.as_bytes(), pdflatex_rs_kpse::Format::Tex)
            .unwrap_or_else(|| panic!("missing {name}"));
        assert_eq!(
            layer.read_file(&found, ReadMode::Whole).unwrap(),
            b"GENERATED\n"
        );
        assert!(display.ends_with("extra/Gen.tex"), "{display}");
    }
    assert!(
        !dir.join("extra/Gen.tex").exists(),
        "lookup must not publish"
    );
    cleanup(&dir);
}

#[test]
fn review_non_utf8_environment_returns_typed_errors() {
    use std::os::unix::ffi::OsStringExt;
    let Some(format) = format_path() else {
        return;
    };
    if let Ok(case) = std::env::var("LRS_SESSION_REVIEW_ENV_CHILD") {
        let dir = test_dir("review-os-env-child");
        let result = if case == "override" {
            Session::new_with_env_overrides(
                &format,
                &dir,
                profile(),
                vec![("SOURCE_DATE_EPOCH".into(), "946684800".into())],
            )
        } else if case == "override_other" {
            Session::new_with_env_overrides(
                &format,
                &dir,
                profile(),
                vec![("LRS_UNRELATED_BYTES".into(), String::new())],
            )
        } else if case == "duplicate_tz" {
            Session::new_with_env_overrides(
                &format,
                &dir,
                profile(),
                vec![("TZ".into(), "UTC".into()), ("TZ".into(), "PST8PDT".into())],
            )
        } else {
            Session::new(&format, &dir, profile())
        };
        match case.as_str() {
            "epoch" => assert!(matches!(
                result,
                Err(SessionError::Startup(
                    StartupError::InvalidSourceDateEpoch { .. }
                ))
            )),
            "value" | "name" | "duplicate_tz" => {
                assert!(matches!(result, Err(SessionError::Unsupported(_))))
            }
            "override" | "override_other" => assert!(
                result.is_ok(),
                "an explicit valid override supersedes the old raw value"
            ),
            _ => panic!("unknown environment child"),
        }
        cleanup(&dir);
        return;
    }
    for case in [
        "epoch",
        "value",
        "name",
        "override",
        "override_other",
        "duplicate_tz",
    ] {
        let mut command = std::process::Command::new(std::env::current_exe().unwrap());
        command
            .args([
                "--exact",
                "session::tests::review_non_utf8_environment_returns_typed_errors",
                "--nocapture",
            ])
            .env("LRS_SESSION_REVIEW_ENV_CHILD", case)
            .env("LRS_SESSION_FORMAT", &format);
        if case == "epoch" || case == "override" {
            command.env(
                "SOURCE_DATE_EPOCH",
                std::ffi::OsString::from_vec(vec![0xff]),
            );
        } else if case == "value" || case == "override_other" {
            command.env(
                "LRS_UNRELATED_BYTES",
                std::ffi::OsString::from_vec(vec![0xff]),
            );
        } else if case == "duplicate_tz" {
            command.env("TZ", "UTC");
        } else {
            command.env(
                std::ffi::OsString::from_vec(b"LRS_NAME_\xff".to_vec()),
                "value",
            );
        }
        let out = command.output().unwrap();
        assert!(
            out.status.success(),
            "{case}: {}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
    }
}

#[test]
fn review_replaced_parent_directory_refuses_before_publication() {
    let Some(format) = require_format() else {
        return;
    };
    let dir = test_dir("review-parent-replace");
    std::fs::create_dir(dir.join("out")).unwrap();
    let session = session(&format, &dir);
    let layer = || {
        FileLayer::new(
            dir.clone(),
            dir.clone(),
            session.resolver().clone(),
            946_684_800,
        )
    };
    let mut attempt = layer();
    attempt.open_log("job.log").unwrap();
    attempt.write_log(b"must remain staged\n");
    attempt.open_output(1, "out/data.txt").unwrap();
    attempt.write_output(1, b"data\n");
    attempt.close_output(1);
    std::fs::rename(dir.join("out"), dir.join("moved")).unwrap();
    std::fs::create_dir(dir.join("out")).unwrap();
    assert!(matches!(
        attempt.commit(),
        Err(CommitError::Preflight { .. })
    ));
    assert!(!dir.join("job.log").exists());
    assert!(!dir.join("out/data.txt").exists());
    assert!(!dir.join("moved/data.txt").exists());
    let mut healthy = layer();
    healthy.open_output(1, "out/data.txt").unwrap();
    healthy.write_output(1, b"data\n");
    healthy.close_output(1);
    healthy.commit().unwrap();
    assert_eq!(std::fs::read(dir.join("out/data.txt")).unwrap(), b"data\n");
    cleanup(&dir);
}

#[test]
fn find_file_preserves_overlay_symlinks_hardlinks_and_casefold_after_fast_path() {
    let dir = test_dir("overlay-lookup-edge-cases");
    let sub = dir.join("sub");
    std::fs::create_dir_all(&sub).unwrap();
    std::fs::write(dir.join("disk.tex"), b"disk\n").unwrap();
    #[cfg(unix)]
    {
        std::fs::hard_link(dir.join("disk.tex"), dir.join("disk_hard.tex")).unwrap();
        std::os::unix::fs::symlink(&sub, dir.join("sublink")).unwrap();
        std::os::unix::fs::symlink(sub.join("MemOnly.AUX"), dir.join("dangling_mem.aux")).unwrap();
        std::os::unix::fs::symlink(sub.join("MemOnly.AUX"), sub.join("sub_dangling.aux")).unwrap();
    }

    let resolver = std::sync::Arc::new(
        pdflatex_rs_kpse::Kpse::with_env_at(
            "pdflatex",
            &dir,
            vec![
                ("TEXINPUTS".to_string(), ".:sub//:".to_string()),
                ("texmf_casefold_search".to_string(), "1".to_string()),
            ],
            &dir,
        )
        .unwrap(),
    );
    let mut layer = FileLayer::new(dir.clone(), dir.clone(), resolver, 946_684_800);
    // Stage both a disk-backed source overlay and an output-only memory file.
    layer.install_source(Path::new("disk.tex"), b"overlay-disk\n".to_vec());
    layer.open_output(1, "sub/MemOnly.AUX").unwrap();
    layer.write_output(1, b"mem-only\n");
    layer.close_output(1);

    // Unrelated miss stays absent.
    assert!(layer.find_file("definitely_missing_xyz", pdflatex_rs_kpse::Format::Tex).is_none());

    // Exact memory-only overlay hit (local and through symlinked parent).
    assert!(layer.find_file("sub/MemOnly.AUX", pdflatex_rs_kpse::Format::Tex).is_some());
    #[cfg(unix)]
    {
        assert!(layer.find_file("sublink/MemOnly.AUX", pdflatex_rs_kpse::Format::Tex).is_some());
        // Dangling symlink pointing to memory-only overlay file resolves as overlay.
        assert!(layer.find_file("dangling_mem.aux", pdflatex_rs_kpse::Format::Tex).is_some());
        assert_eq!(
            layer.read_file(Path::new("dangling_mem.aux"), ReadMode::Whole),
            Some(b"mem-only\n".to_vec())
        );
        // Subdir dangling symlink also resolves via explicit path / disk search.
        assert!(layer.find_file("./sub/sub_dangling.aux", pdflatex_rs_kpse::Format::Tex).is_some());
        // Hardlink to an overlaid disk file still sees the overlay bytes.
        assert!(layer.find_file("disk_hard.tex", pdflatex_rs_kpse::Format::Tex).is_some());
        assert_eq!(
            layer.read_file(Path::new("disk_hard.tex"), ReadMode::Whole),
            Some(b"overlay-disk\n".to_vec())
        );
        for spelling in ["disk_hard.tex/.", "disk_hard.tex/./.", "disk_hard.tex/"] {
            assert!(
                layer.find_file(spelling, pdflatex_rs_kpse::Format::Tex).is_some(),
                "lost overlaid hardlink at {spelling}"
            );
        }
        // Casefold & exact match on memory-only overlay file through recursive sub// disk search & symlinked parent.
        assert!(layer.find_file("MemOnly.AUX", pdflatex_rs_kpse::Format::Tex).is_some());
        assert!(layer.find_file("memonly.aux", pdflatex_rs_kpse::Format::Tex).is_some());
        assert!(layer.find_file("sub/memonly.aux", pdflatex_rs_kpse::Format::Tex).is_some());
        assert!(layer.find_file("sublink/memonly.aux", pdflatex_rs_kpse::Format::Tex).is_some());
    }
    cleanup(&dir);
}
