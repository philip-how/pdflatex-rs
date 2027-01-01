//! Crate-private tests for the session snapshot core.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use super::snapshot::{deep_clone_fonts, RunUntil, SnapshotBoundary, SnapshotError};
use super::*;

static NEXT_DIR: AtomicU64 = AtomicU64::new(0);

const FIXTURE_A: &str = "docs/trial/unread-suffix-snapshot-2026-11-16/fixture/case-a";
const FIXTURE_B: &str = "docs/trial/unread-suffix-snapshot-2026-11-16/fixture/case-b";

pub(crate) fn format_path() -> Option<PathBuf> {
    crate::test_format_path::format_path("LRS_SESSION_FORMAT")
}

fn require_format() -> Option<PathBuf> {
    if pdflatex_rs_kpse::default_selfdir().is_none() {
        eprintln!("skipping snapshot test: no TeX installation/selfdir");
        return None;
    }
    let path = format_path();
    if path.is_none() {
        eprintln!("skipping snapshot test: set LRS_SESSION_FORMAT to a current .lfmt");
    }
    path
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

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("workspace root")
        .to_path_buf()
}

pub(crate) fn scratch(tag: &str) -> PathBuf {
    let n = NEXT_DIR.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("lrs-snapshot-{tag}-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("scratch");
    dir
}

pub(crate) fn open_session(format: &Path, dir: &Path) -> Session {
    Session::new(format, dir, fixed_profile()).expect("session")
}

pub(crate) fn start(session: &Session, source: &str, job: &str) -> CompileAttempt {
    session
        .start(CompileRequest {
            source: SourceInput::Disk {
                path: source.to_string(),
            },
            job_name: Some(job.to_string()),
        })
        .expect("attempt")
}

pub(crate) fn mtime_ns(path: &Path) -> i128 {
    let modified = std::fs::metadata(path)
        .expect("metadata")
        .modified()
        .expect("mtime");
    match modified.duration_since(UNIX_EPOCH) {
        Ok(duration) => duration.as_nanos() as i128,
        Err(error) => -(error.duration().as_nanos() as i128),
    }
}

pub(crate) fn atime_mtime(path: &Path) -> (SystemTime, SystemTime) {
    let meta = std::fs::metadata(path).expect("metadata");
    (
        meta.accessed().unwrap_or(UNIX_EPOCH),
        meta.modified().expect("mtime"),
    )
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct FileRecord {
    rel: String,
    len: u64,
    mtime_ns: i128,
    sha256: [u8; 32],
    ino: u64,
    nlink: u64,
}

pub(crate) fn record_files(root: &Path) -> Vec<FileRecord> {
    use std::os::unix::fs::MetadataExt;
    fn walk(root: &Path, dir: &Path, out: &mut Vec<FileRecord>) {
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
                let bytes = std::fs::read(&path).expect("read file");
                let meta = std::fs::metadata(&path).expect("metadata");
                out.push(FileRecord {
                    rel: path
                        .strip_prefix(root)
                        .expect("under root")
                        .to_string_lossy()
                        .into_owned(),
                    len: bytes.len() as u64,
                    mtime_ns: mtime_ns(&path),
                    sha256: crate::checkpoint::sha256(&bytes),
                    ino: meta.ino(),
                    nlink: meta.nlink(),
                });
            }
        }
    }
    let mut out = Vec::new();
    walk(root, root, &mut out);
    out.sort_by(|a, b| a.rel.cmp(&b.rel));
    out
}

/// Inventory equality excluding the deliberately edited main source.
pub(crate) fn same_nonmain(a: &[FileRecord], b: &[FileRecord]) -> bool {
    let key = |records: &[FileRecord]| {
        records
            .iter()
            .filter(|record| record.rel != "main.tex")
            .cloned()
            .collect::<Vec<_>>()
    };
    key(a) == key(b)
}

pub(crate) fn verify_inventory(expected: &[FileRecord], root: &Path, context: &str) {
    assert_eq!(
        expected,
        record_files(root),
        "{context}: immutable baseline copy differs (bytes/metadata)"
    );
}

pub(crate) fn copy_file_preserving(src: &Path, dest: &Path) {
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent).expect("mkdir");
    }
    std::fs::copy(src, dest).expect("copy");
    let (accessed, modified) = atime_mtime(src);
    let file = std::fs::OpenOptions::new()
        .write(true)
        .open(dest)
        .expect("open copy");
    file.set_times(
        std::fs::FileTimes::new()
            .set_accessed(accessed)
            .set_modified(modified),
    )
    .expect("preserve metadata");
}

pub(crate) fn copy_tree_preserving(src: &Path, dest: &Path) {
    std::fs::create_dir_all(dest).expect("mkdir");
    let mut entries: Vec<_> = std::fs::read_dir(src)
        .expect("read tree")
        .map(|entry| entry.expect("entry"))
        .collect();
    entries.sort_by_key(|entry| entry.file_name());
    for entry in entries {
        let path = entry.path();
        let target = dest.join(entry.file_name());
        if entry.file_type().expect("type").is_dir() {
            copy_tree_preserving(&path, &target);
        } else if entry.file_type().expect("type").is_file() {
            copy_file_preserving(&path, &target);
        }
    }
}

pub(crate) fn artifacts(attempt: &mut CompileAttempt) -> Vec<(String, Vec<u8>)> {
    attempt
        .vm
        .host
        .attempt
        .as_mut()
        .expect("session attempt host")
        .layer
        .artifact_bytes()
}

pub(crate) fn terminal(attempt: &CompileAttempt) -> Vec<u8> {
    attempt.terminal_bytes().unwrap_or_default().to_vec()
}

pub(crate) fn assert_same_artifacts(
    expected: &[(String, Vec<u8>)],
    actual: &[(String, Vec<u8>)],
    context: &str,
) {
    assert_eq!(
        expected.iter().map(|(n, _)| n).collect::<Vec<_>>(),
        actual.iter().map(|(n, _)| n).collect::<Vec<_>>(),
        "{context}: artifact name set changed"
    );
    for ((name, a), (_, b)) in expected.iter().zip(actual) {
        if a != b {
            let at = a.iter().zip(b).position(|(x, y)| x != y);
            panic!(
                "{context}: {name} differs (expected {} bytes, actual {} bytes, first diff {at:?})",
                a.len(),
                b.len()
            );
        }
    }
}

pub(crate) fn assert_artifacts_have_prefix(
    prefix: &[(String, Vec<u8>)],
    full: &[(String, Vec<u8>)],
    context: &str,
) {
    for (name, bytes) in prefix {
        let (_, final_bytes) = full
            .iter()
            .find(|(candidate, _)| candidate == name)
            .unwrap_or_else(|| panic!("{context}: missing final artifact {name}"));
        assert!(
            final_bytes.starts_with(bytes),
            "{context}: {name} prefix ({} bytes) is not a prefix of final ({} bytes)",
            bytes.len(),
            final_bytes.len()
        );
    }
}

pub(crate) fn note_refusal(category: &str) {
    if let Some(out) = evidence_dir() {
        record(&out.join("refusals.tsv"), &format!("{category}\trefused"));
    }
}

fn evidence_dir() -> Option<PathBuf> {
    let out = PathBuf::from(std::env::var_os("LRS_SNAPSHOT_OUT")?);
    std::fs::create_dir_all(&out).expect("evidence dir");
    Some(out)
}

fn record(path: &Path, line: &str) {
    use std::io::Write as _;
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .expect("evidence file");
    file.write_all(format!("{line}\n").as_bytes())
        .expect("evidence write");
}

fn union_digest(files: &[(String, Vec<u8>)]) -> [u8; 32] {
    let mut framed = Vec::new();
    for (name, bytes) in files {
        framed.extend_from_slice(name.as_bytes());
        framed.push(0);
        framed.extend_from_slice(&crate::checkpoint::sha256(bytes));
        framed.push(b'\n');
    }
    crate::checkpoint::sha256(&framed)
}

pub(crate) fn evidence_artifacts(
    out: &Path,
    tag: &str,
    boundary: SnapshotBoundary,
    variant: &str,
    files: &[(String, Vec<u8>)],
) {
    let dir = out
        .join("artifacts")
        .join(tag)
        .join(format!("{boundary:?}"))
        .join(variant);
    std::fs::create_dir_all(&dir).expect("artifact dir");
    for (name, bytes) in files {
        std::fs::write(dir.join(name), bytes).expect("artifact");
        record(
            &out.join("artifacts.tsv"),
            &format!(
                "{tag}\t{boundary:?}\t{variant}\t{name}\t{}\t{}",
                bytes.len(),
                hex(&crate::checkpoint::sha256(bytes))
            ),
        );
    }
    record(
        &out.join("exactness.tsv"),
        &format!(
            "{tag}\t{boundary:?}\t{variant}\t{}\t{}",
            files.iter().map(|(_, bytes)| bytes.len()).sum::<usize>(),
            hex(&union_digest(files))
        ),
    );
}

pub(crate) fn evidence_terminal(
    out: &Path,
    tag: &str,
    boundary: SnapshotBoundary,
    variant: &str,
    bytes: &[u8],
) {
    let dir = out.join("terminal").join(tag).join(format!("{boundary:?}"));
    std::fs::create_dir_all(&dir).expect("terminal dir");
    std::fs::write(dir.join(format!("{variant}.bin")), bytes).expect("terminal bytes");
    record(
        &out.join("terminal.tsv"),
        &format!(
            "{tag}\t{boundary:?}\t{variant}\t{}\t{}",
            bytes.len(),
            hex(&crate::checkpoint::sha256(bytes))
        ),
    );
}

fn hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        out.push_str(&format!("{byte:02x}"));
    }
    out
}

fn record_baseline(out: &Path, tag: &str, boundary: SnapshotBoundary, records: &[FileRecord]) {
    for record in records {
        record_to(
            &out.join("baselines.tsv"),
            &format!(
                "{tag}\t{boundary:?}\t{}\t{}\t{}\t{}",
                record.rel,
                record.len,
                record.mtime_ns,
                hex(&record.sha256)
            ),
        );
    }
}

fn record_to(path: &Path, line: &str) {
    record(path, line);
}

pub(crate) fn clean_run(dir: &Path, source: &str, job: &str) -> (Vec<(String, Vec<u8>)>, Vec<u8>) {
    let session = open_session(&PathBuf::from(format_path().expect("format")), dir);
    let mut attempt = start(&session, source, job);
    let status = attempt.try_run().expect("clean run");
    assert!(!status.exit_failure, "clean run reported failure");
    (artifacts(&mut attempt), terminal(&attempt))
}

pub(crate) fn pause_run(
    dir: &Path,
    source: &str,
    job: &str,
    boundary: SnapshotBoundary,
) -> (Session, CompileAttempt) {
    let session = open_session(&PathBuf::from(format_path().expect("format")), dir);
    let mut attempt = start(&session, source, job);
    match attempt.try_run_until(boundary).expect("run until") {
        RunUntil::Paused(status) => assert!(!status.exit_failure),
        RunUntil::Finished(status) => panic!(
            "boundary {boundary:?} not reached before completion (pages={})",
            status.pages
        ),
    }
    (session, attempt)
}

pub(crate) fn plain_source() -> Vec<u8> {
    b"\\documentclass{article}\n\\begin{document}\n\
      First page text with a retained label.\\label{plain:first}\n\\newpage\n\
      Second page text.\\label{plain:second}\n\\end{document}\n"
        .to_vec()
}

pub(crate) fn prepare_plain(root: &Path) -> PathBuf {
    let dir = root.join("baseline");
    std::fs::create_dir_all(&dir).expect("baseline");
    std::fs::write(dir.join("main.tex"), plain_source()).expect("source");
    // One genuine pass creates the aux/out baseline consumed by pass 2; the
    // measured attempt is a fresh copy of this exact directory.
    let session = open_session(&PathBuf::from(format_path().expect("format")), &dir);
    let mut attempt = start(&session, "main.tex", "main");
    assert!(!attempt.try_run().expect("pass 1").exit_failure);
    attempt.commit().expect("pass 1 commit");
    dir
}

pub(crate) fn fixture_a() -> PathBuf {
    repo_root().join(FIXTURE_A)
}

pub(crate) fn fixture_b() -> PathBuf {
    repo_root().join(FIXTURE_B)
}

pub(crate) fn prepare_case_a(root: &Path) -> PathBuf {
    let dir = root.join("baseline");
    std::fs::create_dir_all(&dir).expect("baseline");
    let fixture = fixture_a();
    for name in [
        "main.tex",
        "gray8.png",
        "rgb.jpg",
        "imported.pdf",
        "lrsproof.sty",
    ] {
        copy_file_preserving(&fixture.join(name), &dir.join(name));
    }
    let session = open_session(&PathBuf::from(format_path().expect("format")), &dir);
    let mut attempt = start(&session, "main.tex", "main");
    assert!(!attempt.try_run().expect("pass 1").exit_failure);
    attempt.commit().expect("pass 1 commit");
    assert!(!std::fs::read(dir.join("main.aux")).expect("aux").is_empty());
    assert!(!std::fs::read(dir.join("main.out")).expect("out").is_empty());
    dir
}

pub(crate) fn prepare_case_b(root: &Path) -> PathBuf {
    let dir = root.join("baseline");
    std::fs::create_dir_all(&dir).expect("baseline");
    let fixture = fixture_b();
    for name in ["main.tex", "main.aux"] {
        copy_file_preserving(&fixture.join(name), &dir.join(name));
    }
    dir
}

/// One exact continuation row from a frozen template.  Every attempt reads a
/// fresh metadata-identical copy; the template is verified unchanged.
pub(crate) fn assert_pdf_contract(
    files: &[(String, Vec<u8>)],
    expected_pages: usize,
    min_images: usize,
    require_annots: bool,
) {
    let (_, pdf) = files
        .iter()
        .find(|(name, _)| name.ends_with(".pdf"))
        .expect("PDF artifact");
    let doc = lopdf::Document::load_mem(pdf).expect("parse actual PDF");
    let pages = doc.get_pages();
    assert_eq!(pages.len(), expected_pages, "PDF page count");
    let mut images = 0;
    let mut annots = 0;
    for object in doc.objects.values() {
        if let lopdf::Object::Stream(stream) = object {
            if stream
                .dict
                .get(b"Subtype")
                .and_then(lopdf::Object::as_name)
                .is_ok_and(|name| name == b"Image")
            {
                images += 1;
            }
        }
        if let lopdf::Object::Dictionary(dict) = object {
            if dict
                .get(b"Type")
                .and_then(lopdf::Object::as_name)
                .is_ok_and(|name| name == b"Annot")
            {
                annots += 1;
            }
        }
    }
    assert!(
        images >= min_images,
        "PDF image objects {images} < {min_images}"
    );
    if require_annots {
        assert!(annots >= 1, "PDF annotation objects missing");
        let link = doc.objects.values().any(|object| {
            matches!(object, lopdf::Object::Dictionary(dict)
                if dict.get(b"Subtype").and_then(lopdf::Object::as_name).is_ok_and(|name| name == b"Link"))
        });
        assert!(link, "PDF link annotation missing");
    }
}

fn exact_row(
    template: &Path,
    tag: &str,
    source: &str,
    job: &str,
    boundary: SnapshotBoundary,
    expected_pages: i32,
    check_state: impl Fn(&crate::Vm),
) {
    let inventory = record_files(template);
    if let Some(out) = evidence_dir() {
        record_baseline(&out, tag, boundary, &inventory);
        let retained = out.join("baselines").join(tag);
        if !retained.exists() {
            copy_tree_preserving(template, &retained);
        }
    }
    let oracle_root = scratch("oracle");
    let oracle_dir = oracle_root.join("run");
    copy_tree_preserving(template, &oracle_dir);
    let (expected, expected_terminal) = clean_run(&oracle_dir, source, job);
    let (min_images, require_annots) = if tag == "hyperref" {
        (2, true)
    } else {
        (0, false)
    };
    assert_pdf_contract(
        &expected,
        expected_pages as usize,
        min_images,
        require_annots,
    );
    if let Some(out) = evidence_dir() {
        evidence_artifacts(&out, tag, boundary, "oracle", &expected);
        evidence_terminal(&out, tag, boundary, "oracle", &expected_terminal);
    }

    let run_root = scratch("row");
    let run_dir = run_root.join("run");
    copy_tree_preserving(template, &run_dir);
    let before = record_files(&run_dir);
    let (session, mut paused) = pause_run(&run_dir, source, job, boundary);
    assert_eq!(paused.phase(), AttemptPhase::Paused, "{boundary:?}");
    let snapshot = paused.snapshot().expect("capture snapshot");
    assert_eq!(snapshot.boundary(), boundary);
    check_state(snapshot.captured_vm());

    // The captured pending token and every cursor are the live paused state,
    // not a re-derived or startup-replayed position.
    {
        let live = paused.vm();
        let captured = snapshot.captured_vm();
        assert_eq!(
            captured.cur_tok, live.cur_tok,
            "{boundary:?}: pending token"
        );
        assert_eq!(captured.cur_cmd, live.cur_cmd, "{boundary:?}: pending cmd");
        assert_eq!(captured.cur_chr, live.cur_chr, "{boundary:?}: pending chr");
        assert_eq!(captured.buffer, live.buffer, "{boundary:?}: input buffer");
        assert_eq!(
            captured.cur_input().loc,
            live.cur_input().loc,
            "{boundary:?}: current input cursor"
        );
        assert_eq!(
            captured.input_stack.len(),
            live.input_stack.len(),
            "{boundary:?}: input depth"
        );
        assert_eq!(
            captured
                .files
                .iter()
                .map(|f| (f.name.clone(), f.next))
                .collect::<Vec<_>>(),
            live.files
                .iter()
                .map(|f| (f.name.clone(), f.next))
                .collect::<Vec<_>>(),
            "{boundary:?}: file cursors"
        );
        assert_eq!(
            captured.align_state, live.align_state,
            "{boundary:?}: align state"
        );
        assert_eq!(
            captured.scanner_status, live.scanner_status,
            "{boundary:?}: scanner status"
        );
        assert_eq!(
            captured.long_state, live.long_state,
            "{boundary:?}: long state"
        );
        assert_eq!(
            captured.warning_index, live.warning_index,
            "{boundary:?}: warning index"
        );
        assert_eq!(
            captured.name_in_progress, live.name_in_progress,
            "{boundary:?}: name-in-progress"
        );
        assert_eq!(
            captured.cur_order, live.cur_order,
            "{boundary:?}: cur order"
        );
        assert_eq!(captured.radix, live.radix, "{boundary:?}: radix");
        assert_eq!(
            captured.param_stack.len(),
            live.param_stack.len(),
            "{boundary:?}: parameter stack"
        );
        assert_eq!(
            captured.pstack.len(),
            live.pstack.len(),
            "{boundary:?}: pstack"
        );
        assert_eq!(
            captured.disc_stack, live.disc_stack,
            "{boundary:?}: disc stack"
        );
        assert_eq!(captured.eqno, live.eqno, "{boundary:?}: eqno stack");
        assert_eq!(
            captured.scan_toks_head, live.scan_toks_head,
            "{boundary:?}: scan_toks head"
        );
        assert_eq!(
            captured.align_stack.len(),
            live.align_stack.len(),
            "{boundary:?}: alignment stack"
        );
        assert_eq!(
            captured.box_specs, live.box_specs,
            "{boundary:?}: box specs"
        );
        assert_eq!(
            format!("{:?}", captured.cur_val),
            format!("{:?}", live.cur_val),
            "{boundary:?}: scanner value"
        );
    }

    // Prefix branch: flushing the branch's buffers must not alter meaning; the
    // captured bytes must be a byte prefix of the completed output.
    let mut prefix_branch = snapshot.instantiate(&session).expect("prefix branch");
    let prefix = artifacts(&mut prefix_branch);
    prefix_branch.try_continue().expect("prefix continue");
    let prefix_full = artifacts(&mut prefix_branch);
    assert_same_artifacts(&expected, &prefix_full, "prefix branch");
    assert_artifacts_have_prefix(&prefix, &prefix_full, "prefix branch");
    if let Some(out) = evidence_dir() {
        evidence_artifacts(&out, tag, boundary, "resumed-prefix", &prefix_full);
    }

    // Same paused attempt continues exactly once.
    paused.try_continue().expect("same-owner continue");
    assert_eq!(paused.phase(), AttemptPhase::Finished, "{boundary:?}");
    assert_eq!(paused.status().pages, expected_pages, "{boundary:?}");
    let same_artifacts = artifacts(&mut paused);
    assert_same_artifacts(&expected, &same_artifacts, "same owner");
    assert_eq!(terminal(&paused), expected_terminal, "same-owner terminal");
    if let Some(out) = evidence_dir() {
        evidence_artifacts(&out, tag, boundary, "same-owner", &same_artifacts);
        evidence_terminal(&out, tag, boundary, "same-owner", &terminal(&paused));
    }

    // Two independent instantiations from one immutable snapshot.
    let mut branch_a = snapshot.instantiate(&session).expect("branch A");
    branch_a.try_continue().expect("branch A continue");
    let a_artifacts = artifacts(&mut branch_a);
    assert_same_artifacts(&expected, &a_artifacts, "branch A");
    assert_eq!(terminal(&branch_a), expected_terminal, "branch A terminal");
    if let Some(out) = evidence_dir() {
        evidence_artifacts(&out, tag, boundary, "branch-a", &a_artifacts);
        evidence_terminal(&out, tag, boundary, "branch-a", &terminal(&branch_a));
    }

    let mut branch_b = snapshot.instantiate(&session).expect("branch B");
    branch_b.try_continue().expect("branch B continue");
    let b_artifacts = artifacts(&mut branch_b);
    assert_same_artifacts(&expected, &b_artifacts, "branch B");
    assert_eq!(terminal(&branch_b), expected_terminal, "branch B terminal");
    if let Some(out) = evidence_dir() {
        evidence_artifacts(&out, tag, boundary, "branch-b", &b_artifacts);
        evidence_terminal(&out, tag, boundary, "branch-b", &terminal(&branch_b));
    }

    // A branch dropped before continuation cannot affect a later one.
    let dropped = snapshot.instantiate(&session).expect("dropped branch");
    drop(dropped);
    let mut after_drop = snapshot.instantiate(&session).expect("after drop");
    after_drop.try_continue().expect("after drop continue");
    assert_same_artifacts(&expected, &artifacts(&mut after_drop), "after drop");

    assert_eq!(
        before,
        record_files(&run_dir),
        "{boundary:?}: uncommitted run changed durable inputs"
    );
    verify_inventory(&inventory, template, &format!("{boundary:?}: template"));
}

fn check_plain_state(vm: &crate::Vm) {
    assert_eq!(vm.total_pages, 0);
    let main_idx = vm
        .input_stack
        .iter()
        .rposition(|level| {
            matches!(level.name, crate::InputName::File(0))
                && level.state != crate::LexState::TokenList
        })
        .expect("active main file frame at EndPreamble");
    assert!(
        vm.input_stack[main_idx + 1..].iter().all(|level| {
            level.state == crate::LexState::TokenList && level.loc >= level.token_list_len()
        }),
        "EndPreamble must pause on File(0) or exhausted token-list frames directly above it"
    );
    // `\begin{document}` is line 2 of `plain_source()`; body line 3 must remain unread.
    assert_eq!(vm.files[0].next, 2);
}

fn check_case_a_end(vm: &crate::Vm) {
    assert_eq!(vm.total_pages, 0);
    assert!(
        vm.pdf_image_data.len() >= 2,
        "image bytes: {}",
        vm.pdf_image_data.len()
    );
    assert!(vm.pdf_imports.open_count() >= 1, "open imports");
    assert!(vm.pdf_image_data.values().map(Vec::len).sum::<usize>() > 10_000);
    assert_eq!(vm.pdf_doc.as_ref().map_or(0, |doc| doc.page_count()), 0);
}

fn check_case_a_page(vm: &crate::Vm) {
    assert!(vm.total_pages >= 1);
    assert!(
        vm.pdf_image_data.len() >= 2,
        "image bytes: {}",
        vm.pdf_image_data.len()
    );
    assert!(vm.pdf_imports.open_count() >= 1, "open imports");
    assert_eq!(vm.pdf_doc.as_ref().map_or(0, |doc| doc.page_count()), 1);
}

fn check_case_b(vm: &crate::Vm) {
    assert!(vm.eqtb.meanings.len() > 30_000);
    assert!(vm
        .state
        .files
        .iter()
        .any(|f| f.display.ends_with("main.aux")));
}

#[test]
fn snapshot_plain_two_page_both_boundaries() {
    if require_format().is_none() {
        return;
    }
    let root = scratch("plain");
    let template = prepare_plain(&root);
    exact_row(
        &template,
        "plain",
        "main.tex",
        "main",
        SnapshotBoundary::EndPreamble,
        2,
        check_plain_state,
    );
    exact_row(
        &template,
        "plain",
        "main.tex",
        "main",
        SnapshotBoundary::AfterFirstShipout,
        2,
        |_| {},
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn snapshot_hyperref_image_import_pass2() {
    if require_format().is_none() || std::env::var_os("LRS_SNAPSHOT_PROOF").is_none() {
        eprintln!("skipping heavy hyperref snapshot proof (set LRS_SNAPSHOT_PROOF=1)");
        return;
    }
    let root = scratch("hyperref");
    let template = prepare_case_a(&root);
    exact_row(
        &template,
        "hyperref",
        "main.tex",
        "main",
        SnapshotBoundary::EndPreamble,
        2,
        check_case_a_end,
    );
    exact_row(
        &template,
        "hyperref",
        "main.tex",
        "main",
        SnapshotBoundary::AfterFirstShipout,
        2,
        check_case_a_page,
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn snapshot_arxiv_02010_warm_aux() {
    if require_format().is_none() || std::env::var_os("LRS_SNAPSHOT_PROOF").is_none() {
        eprintln!("skipping heavy 02010 snapshot proof (set LRS_SNAPSHOT_PROOF=1)");
        return;
    }
    let root = scratch("02010");
    let template = prepare_case_b(&root);
    exact_row(
        &template,
        "02010",
        "main.tex",
        "main",
        SnapshotBoundary::EndPreamble,
        27,
        check_case_b,
    );
    exact_row(
        &template,
        "02010",
        "main.tex",
        "main",
        SnapshotBoundary::AfterFirstShipout,
        27,
        check_case_b,
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn snapshot_branch_mutation_does_not_touch_snapshot_or_later_branch() {
    if require_format().is_none() || std::env::var_os("LRS_SNAPSHOT_PROOF").is_none() {
        eprintln!("skipping heavy branch-isolation proof (set LRS_SNAPSHOT_PROOF=1)");
        return;
    }
    let root = scratch("isolation");
    let template = prepare_case_a(&root);
    let oracle_root = scratch("isolation-oracle");
    let oracle_dir = oracle_root.join("run");
    copy_tree_preserving(&template, &oracle_dir);
    let (expected, expected_terminal) = clean_run(&oracle_dir, "main.tex", "main");

    let run_dir = root.join("run");
    copy_tree_preserving(&template, &run_dir);
    let (session, mut paused) = pause_run(
        &run_dir,
        "main.tex",
        "main",
        SnapshotBoundary::AfterFirstShipout,
    );
    let snapshot = paused.snapshot().expect("snapshot");
    let before = snapshot.fingerprint();

    let mut branch = snapshot.instantiate(&session).expect("branch");
    {
        let vm = branch.vm_mut();
        let image = vm
            .state
            .pdf_image_data
            .values_mut()
            .next()
            .expect("nonempty image bytes");
        image.push(0xAA);
        vm.state.pdf_imports.clear_for_test();
        let font = vm
            .state
            .fonts
            .iter_mut()
            .find(|font| font.char_info.len() > 0 && font.name != "nullfont")
            .expect("real font");
        font.char_info.with_mut(0, |info| info.width_index ^= 0x55);
        vm.buffer.push(0xBB);
        vm.reswitch = !vm.reswitch;
    }
    drop(branch);

    assert_eq!(
        before,
        snapshot.fingerprint(),
        "snapshot changed after branch mutation"
    );

    let mut later = snapshot.instantiate(&session).expect("later branch");
    later.try_continue().expect("later continue");
    assert_same_artifacts(&expected, &artifacts(&mut later), "later branch");
    assert_eq!(terminal(&later), expected_terminal, "later terminal");
    let _ = std::fs::remove_dir_all(&root);
    let _ = std::fs::remove_dir_all(&oracle_root);
}

#[test]
fn snapshot_preserves_shared_char_store_aliases_and_isolates_branches() {
    use crate::fonts::{CharInfo, FontInfo};

    let base = FontInfo::null();
    let mut expanded = base.clone();
    expanded.char_info = base.char_info.shared();
    base.char_info.set(
        65,
        CharInfo {
            width_index: 7,
            ..Default::default()
        },
    );
    let independent = FontInfo::null();
    let source = vec![base, expanded, independent];

    let first = deep_clone_fonts(&source);
    assert_eq!(first.len(), 3);
    assert_eq!(
        first[0].char_info.identity(),
        first[1].char_info.identity(),
        "source char_base alias must survive capture"
    );
    assert_ne!(
        first[0].char_info.identity(),
        first[2].char_info.identity(),
        "independent TFM stores must stay distinct"
    );
    assert_ne!(
        first[0].char_info.identity(),
        source[0].char_info.identity(),
        "snapshot must own fresh stores"
    );
    assert_eq!(first[0].char_info.get(65).width_index, 7);

    // Aliases within one captured branch see each other ...
    first[0].char_info.set(
        66,
        CharInfo {
            width_index: 9,
            ..Default::default()
        },
    );
    assert_eq!(first[1].char_info.get(66).width_index, 9);
    // ... but not the source or an independent store.
    assert_eq!(source[0].char_info.get(66).width_index, 0);
    assert_eq!(first[2].char_info.get(66).width_index, 0);

    // A second snapshot from the same source is independent of the first.
    let second = deep_clone_fonts(&source);
    assert_ne!(
        first[0].char_info.identity(),
        second[0].char_info.identity()
    );
    second[0].char_info.set(
        67,
        CharInfo {
            width_index: 11,
            ..Default::default()
        },
    );
    assert_eq!(first[0].char_info.get(67).width_index, 0);

    // Two branches from an already captured font set keep the alias relation
    // within each branch and remain isolated from each other and the snapshot.
    let branch_a = deep_clone_fonts(&first);
    let branch_b = deep_clone_fonts(&first);
    assert_eq!(
        branch_a[0].char_info.identity(),
        branch_a[1].char_info.identity()
    );
    assert_eq!(
        branch_b[0].char_info.identity(),
        branch_b[1].char_info.identity()
    );
    assert_ne!(
        branch_a[0].char_info.identity(),
        branch_b[0].char_info.identity()
    );
    branch_a[0].char_info.set(
        68,
        CharInfo {
            width_index: 13,
            ..Default::default()
        },
    );
    assert_eq!(branch_a[1].char_info.get(68).width_index, 13);
    assert_eq!(branch_b[1].char_info.get(68).width_index, 0);
    assert_eq!(first[0].char_info.get(68).width_index, 0);
}

#[test]
fn snapshot_lifecycle_and_typed_refusals() {
    let format = match require_format() {
        Some(format) => format,
        None => return,
    };
    let root = scratch("lifecycle");
    let template = prepare_plain(&root);

    // Commit before any run is forbidden.
    let dir = root.join("prepared");
    copy_tree_preserving(&template, &dir);
    let session = open_session(&format, &dir);
    let prepared = start(&session, "main.tex", "main");
    assert!(matches!(prepared.commit(), Err(CommitError::NotFinished)));
    note_refusal("commit-before-run");

    // Run twice is forbidden; snapshot/continue before pause are forbidden.
    let dir = root.join("twice");
    copy_tree_preserving(&template, &dir);
    let session = open_session(&format, &dir);
    let mut attempt = start(&session, "main.tex", "main");
    attempt.try_run().expect("first run");
    assert_eq!(attempt.try_run(), Err(AttemptError::AlreadyFinished));
    note_refusal("run-after-finish");
    assert_eq!(attempt.try_continue(), Err(AttemptError::NotPaused));
    assert!(matches!(attempt.snapshot(), Err(SnapshotError::NotPaused)));
    note_refusal("snapshot-not-paused");

    let dir = root.join("unpaused");
    copy_tree_preserving(&template, &dir);
    let session = open_session(&format, &dir);
    let mut attempt = start(&session, "main.tex", "main");
    assert_eq!(attempt.try_continue(), Err(AttemptError::NotPaused));
    assert!(matches!(attempt.snapshot(), Err(SnapshotError::NotPaused)));
    note_refusal("snapshot-not-paused");

    // Refused capture leaves the same paused attempt usable and exact.
    let dir = root.join("refused");
    copy_tree_preserving(&template, &dir);
    let inventory = record_files(&dir);
    let oracle_root = scratch("refused-oracle");
    let oracle_dir = oracle_root.join("run");
    copy_tree_preserving(&template, &oracle_dir);
    let (expected, expected_terminal) = clean_run(&oracle_dir, "main.tex", "main");
    let (_session, mut attempt) =
        pause_run(&dir, "main.tex", "main", SnapshotBoundary::EndPreamble);
    attempt.vm_mut().loaded_checkpoint_tracking = crate::LoadedCheckpointTracking::Enabled;
    assert!(matches!(
        attempt.snapshot(),
        Err(SnapshotError::Unsupported(reason)) if reason.contains("checkpoint")
    ));
    note_refusal("active-checkpoint-guard");
    attempt.vm_mut().loaded_checkpoint_tracking = crate::LoadedCheckpointTracking::Disabled;
    attempt.vm_mut().host.open_in.insert(
        0,
        crate::host::ReadStream {
            lines: Vec::new(),
            next: 0,
        },
    );
    assert!(matches!(
        attempt.snapshot(),
        Err(SnapshotError::Unsupported(reason)) if reason.contains("native")
    ));
    note_refusal("native-handle");
    attempt.vm_mut().host.open_in.clear();
    attempt.vm_mut().done = true;
    assert!(matches!(
        attempt.snapshot(),
        Err(SnapshotError::Unsupported(reason)) if reason.contains("live paused")
    ));
    note_refusal("fatal-or-done-state");
    attempt.vm_mut().done = false;
    let snapshot = attempt.snapshot().expect("capture after refusal cleanup");
    assert_eq!(snapshot.boundary(), SnapshotBoundary::EndPreamble);
    attempt.try_continue().expect("same owner after refusals");
    assert_same_artifacts(&expected, &artifacts(&mut attempt), "refused capture owner");
    assert_eq!(terminal(&attempt), expected_terminal);
    assert_eq!(
        inventory,
        record_files(&dir),
        "refusals changed durable inputs"
    );

    // A different session identity/baseline cannot restore the snapshot.
    let other_dir = root.join("other-session");
    copy_tree_preserving(&template, &other_dir);
    let other = open_session(&format, &other_dir);
    assert!(matches!(
        snapshot.instantiate(&other),
        Err(SnapshotError::DifferentSession)
    ));
    note_refusal("different-session");

    // Live clock and forwarded terminal are refused; a finished attempt
    // cannot be snapshotted.
    let dir = root.join("live");
    copy_tree_preserving(&template, &dir);
    let live = Session::new(
        &format,
        &dir,
        SessionProfile {
            clock: ClockProfile::Live,
            ..fixed_profile()
        },
    )
    .expect("live session");
    let mut live_attempt = start(&live, "main.tex", "main");
    assert!(matches!(
        live_attempt
            .try_run_until(SnapshotBoundary::AfterFirstShipout)
            .expect("live pause"),
        RunUntil::Paused(_)
    ));
    assert!(matches!(
        live_attempt.snapshot(),
        Err(SnapshotError::Unsupported(reason)) if reason.contains("fixed-clock")
    ));
    note_refusal("live-clock");
    live_attempt.try_continue().expect("live continue");

    let dir = root.join("forward");
    copy_tree_preserving(&template, &dir);
    let forward = Session::new(
        &format,
        &dir,
        SessionProfile {
            terminal: TerminalPolicy::Forward,
            ..fixed_profile()
        },
    )
    .expect("forward session");
    let mut forward_attempt = start(&forward, "main.tex", "main");
    assert!(matches!(
        forward_attempt
            .try_run_until(SnapshotBoundary::AfterFirstShipout)
            .expect("forward pause"),
        RunUntil::Paused(_)
    ));
    assert!(matches!(
        forward_attempt.snapshot(),
        Err(SnapshotError::Unsupported(reason)) if reason.contains("terminal")
    ));
    note_refusal("forward-terminal");
    forward_attempt.try_continue().expect("forward continue");

    let dir = root.join("finished");
    copy_tree_preserving(&template, &dir);
    let session = open_session(&format, &dir);
    let mut finished = start(&session, "main.tex", "main");
    finished.try_run().expect("finish");
    assert!(matches!(finished.snapshot(), Err(SnapshotError::NotPaused)));

    // A fatal attempt can never be committed; a finished one can.
    let dir = root.join("fatal");
    std::fs::create_dir_all(&dir).expect("fatal dir");
    let session = open_session(&format, &dir);
    let mut fatal = start(&session, "missing-source.tex", "main");
    fatal.try_run().expect("fatal run");
    assert_eq!(fatal.phase(), AttemptPhase::Fatal);
    assert!(matches!(fatal.commit(), Err(CommitError::FatalAttempt)));
    note_refusal("commit-fatal");

    let dir = root.join("commit");
    copy_tree_preserving(&template, &dir);
    let session = open_session(&format, &dir);
    let mut complete = start(&session, "main.tex", "main");
    complete.try_run().expect("complete run");
    let status = complete.status();
    let committed = complete.commit().expect("finished commit");
    assert_eq!(committed.status.pages, status.pages);
    let _ = std::fs::remove_dir_all(&root);
    let _ = std::fs::remove_dir_all(&oracle_root);
}

#[test]
fn snapshot_commit_trial_publishes_exact_finished_bytes_after_uncommitted_checks() {
    if require_format().is_none() {
        return;
    }
    let root = scratch("commit-trial");
    let template = prepare_plain(&root);
    let oracle_root = scratch("commit-oracle");
    let oracle_dir = oracle_root.join("run");
    copy_tree_preserving(&template, &oracle_dir);
    let (expected, expected_terminal) = clean_run(&oracle_dir, "main.tex", "main");

    let run_dir = root.join("run");
    copy_tree_preserving(&template, &run_dir);
    let before = record_files(&run_dir);
    let (session, mut attempt) = pause_run(
        &run_dir,
        "main.tex",
        "main",
        SnapshotBoundary::AfterFirstShipout,
    );
    let snapshot = attempt.snapshot().expect("snapshot");
    let mut branch = snapshot.instantiate(&session).expect("branch");
    assert_eq!(branch.status().pages, attempt.status().pages);
    assert_eq!(branch.status().exit_failure, attempt.status().exit_failure);
    branch.try_continue().expect("branch continue");
    assert_eq!(terminal(&branch), expected_terminal);
    drop(branch);
    assert_eq!(
        before,
        record_files(&run_dir),
        "branch changed durable inputs"
    );

    attempt.try_continue().expect("continue");
    assert_eq!(
        before,
        record_files(&run_dir),
        "finalization published before commit"
    );
    let committed = attempt.commit().expect("commit");
    for (name, bytes) in &expected {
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
            .unwrap_or_else(|| panic!("missing published artifact {name}"));
        assert_eq!(
            std::fs::read(&published.path).expect("read published"),
            *bytes,
            "published {name}"
        );
    }
    let _ = std::fs::remove_dir_all(&root);
    let _ = std::fs::remove_dir_all(&oracle_root);
}

#[test]
fn snapshot_shared_file_lines_mid_input_empty_file_and_branch_isolation() {
    if require_format().is_none() {
        return;
    }
    let root = scratch("shared-file-lines");
    let template = root.join("template");
    std::fs::create_dir_all(&template).expect("template dir");
    std::fs::write(template.join("empty.tex"), b"").expect("write empty");
    std::fs::write(
        template.join("helper.tex"),
        b"\\newcommand{\\helperWord}{HELPER-OK}\n",
    )
    .expect("write helper");
    std::fs::write(
        template.join("chapter.tex"),
        concat!(
            "Chapter page one with \\helperWord.\n",
            "\\newpage\n",
            "Chapter page two continues after snapshot pause.\n",
            "Second line after pause.\n",
        ),
    )
    .expect("write chapter");
    std::fs::write(
        template.join("late.tex"),
        b"Late included file opened after snapshot branch.\n",
    )
    .expect("write late");
    std::fs::write(
        template.join("main.tex"),
        concat!(
            "\\documentclass{article}\n",
            "\\input{empty.tex}\n",
            "\\input{helper.tex}\n",
            "\\begin{document}\n",
            "\\input{chapter.tex}\n",
            "\\newpage\n",
            "\\input{late.tex}\n",
            "\\end{document}\n",
        ),
    )
    .expect("write main");

    let oracle_dir = root.join("oracle");
    copy_tree_preserving(&template, &oracle_dir);
    let (expected, expected_terminal) = clean_run(&oracle_dir, "main.tex", "main");

    let run_dir = root.join("run");
    copy_tree_preserving(&template, &run_dir);
    let (session, mut attempt) = pause_run(
        &run_dir,
        "main.tex",
        "main",
        SnapshotBoundary::AfterFirstShipout,
    );
    let mut snapshot = attempt.snapshot().expect("snapshot");

    let snap_vm = snapshot.captured_vm();
    let snap_shared = snap_vm
        .state
        .shared_file_lines
        .as_ref()
        .expect("non-main files must be frozen into shared_file_lines");
    assert!(!snap_vm.files[0].lines.is_empty(), "main source stays inline");
    assert!(snap_vm.files.len() > 3, "expected empty, helper, chapter files");
    assert_eq!(snap_shared.len(), snap_vm.files.len() - 1);
    for fid in 1..snap_vm.files.len() {
        assert!(
            snap_vm.files[fid].lines.is_empty(),
            "non-main file {fid} ({}) lines should be moved to shared_file_lines",
            snap_vm.files[fid].display
        );
    }
    let chapter_fid = snap_vm
        .files
        .iter()
        .position(|f| f.display.ends_with("chapter.tex"))
        .expect("chapter.tex opened before pause");
    assert!(
        snap_vm.files[chapter_fid].next < snap_vm.state.file_lines(chapter_fid).len(),
        "chapter.tex should still have unread lines at AfterFirstShipout"
    );
    let empty_fid = snap_vm
        .files
        .iter()
        .position(|f| f.display.ends_with("empty.tex"))
        .expect("empty.tex opened before pause");
    assert_eq!(snap_vm.state.file_lines(empty_fid), &[Vec::<u8>::new()]);

    // Branch A & Branch B share the exact Arc slice and remain isolated.
    let mut branch_a = snapshot.instantiate(&session).expect("branch A");
    let mut branch_b = snapshot.instantiate(&session).expect("branch B");
    let ptr_a = branch_a
        .vm()
        .state
        .shared_file_lines
        .as_ref()
        .expect("branch A shared");
    let ptr_b = branch_b
        .vm()
        .state
        .shared_file_lines
        .as_ref()
        .expect("branch B shared");
    assert!(std::sync::Arc::ptr_eq(snap_shared, ptr_a));
    assert!(std::sync::Arc::ptr_eq(snap_shared, ptr_b));

    let main_lines_before = snap_vm.files[0].lines.len();
    branch_b.vm_mut().files[0].lines.push(b"% branch B edit".to_vec());
    assert_eq!(snapshot.captured_vm().files[0].lines.len(), main_lines_before);
    assert_eq!(branch_a.vm().files[0].lines.len(), main_lines_before);
    branch_b.discard();

    // Branch A reads remaining lines of chapter.tex from shared storage and opens late.tex.
    let status_a = branch_a.try_continue().expect("continue branch A");
    assert_eq!(status_a.pages, 3);
    assert!(
        branch_a
            .vm()
            .files
            .iter()
            .any(|f| f.display.ends_with("late.tex")),
        "branch A should open late.tex after shared prefix"
    );
    assert_eq!(terminal(&branch_a), expected_terminal);
    let outputs_a = artifacts(&mut branch_a);
    assert_same_artifacts(&expected, &outputs_a, "shared branch A");
    branch_a.discard();

    // Unshared parity: materializing shared_file_lines yields identical outputs.
    snapshot.unshare_file_lines_for_test();
    assert!(snapshot.captured_vm().state.shared_file_lines.is_none());
    let mut branch_unshared = snapshot.instantiate(&session).expect("unshared branch");
    let status_u = branch_unshared.try_continue().expect("continue unshared");
    assert_eq!(status_u, status_a);
    assert_eq!(terminal(&branch_unshared), expected_terminal);
    let outputs_u = artifacts(&mut branch_unshared);
    assert_same_artifacts(&outputs_a, &outputs_u, "unshared vs shared branch");
    branch_unshared.discard();

    attempt.discard();
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn state_freeze_shared_files_reuses_arcs_across_generations() {
    let mut state = crate::State::new(crate::BATCH_MODE, true);
    state.files.push(crate::FileData {
        name: "main".into(),
        display: "main.tex".into(),
        lines: vec![b"main0".to_vec()],
        next: 0,
    });
    state.files.push(crate::FileData {
        name: "a".into(),
        display: "a.sty".into(),
        lines: vec![b"a0".to_vec(), b"a1".to_vec()],
        next: 2,
    });
    state.files.push(crate::FileData {
        name: "empty".into(),
        display: "empty.tex".into(),
        lines: Vec::new(),
        next: 0,
    });

    state.freeze_shared_files();
    let gen1 = std::sync::Arc::clone(state.shared_file_lines.as_ref().expect("gen1"));
    assert_eq!(gen1.len(), 2);

    // Re-freezing with no new files is an O(1) no-op keeping the exact outer Arc.
    state.freeze_shared_files();
    let gen1_again = std::sync::Arc::clone(state.shared_file_lines.as_ref().expect("gen1_again"));
    assert!(std::sync::Arc::ptr_eq(&gen1, &gen1_again));

    // Appending a new non-main file preserves earlier inner Arc pointers.
    state.files.push(crate::FileData {
        name: "b".into(),
        display: "b.tex".into(),
        lines: vec![b"b0".to_vec()],
        next: 0,
    });
    assert_eq!(state.file_lines(3), &[b"b0".to_vec()]);
    state.freeze_shared_files();
    let gen2 = std::sync::Arc::clone(state.shared_file_lines.as_ref().expect("gen2"));
    assert_eq!(gen2.len(), 3);
    assert!(std::sync::Arc::ptr_eq(&gen1[0], &gen2[0]));
    assert!(std::sync::Arc::ptr_eq(&gen1[1], &gen2[1]));
    assert!(state.files[3].lines.is_empty());
    assert_eq!(state.file_lines(0), &[b"main0".to_vec()]);
    assert_eq!(state.file_lines(1), &[b"a0".to_vec(), b"a1".to_vec()]);
    assert!(state.file_lines(2).is_empty());
    assert_eq!(state.file_lines(3), &[b"b0".to_vec()]);

    state.materialize_shared_files();
    assert!(state.shared_file_lines.is_none());
    assert_eq!(state.files[1].lines, vec![b"a0".to_vec(), b"a1".to_vec()]);
    assert!(state.files[2].lines.is_empty());
    assert_eq!(state.files[3].lines, vec![b"b0".to_vec()]);
}

#[test]
fn end_preamble_aux_display_matcher_matches_reference_predicate() {
    let jobs = [
        "main",
        "paper-1",
        "a.b",
        "aux",
        "dir/main",
        "a/b/c",
        "/abs/main",
        "./main",
        "../rel/main",
        "",
    ];
    let displays = [
        "main.aux",
        "./main.aux",
        "/tmp/dir/main.aux",
        "sub/dir/main.aux",
        "othermain.aux",
        "x_main.aux",
        "main.aux.bak",
        "main.tex",
        ".aux",
        "/.aux",
        "paper-1.aux",
        "./paper-1.aux",
        "a.b.aux",
        "/x/a.b.aux",
        "aux.aux",
        "/aux.aux",
        "notaux.aux",
        "dir/main.aux",
        "./dir/main.aux",
        "/abs/dir/main.aux",
        "otherdir/main.aux",
        "a/b/c.aux",
        "sub/a/b/c.aux",
        "/sub/a/b/c.aux",
        "xa/b/c.aux",
        "/abs/main.aux",
        "//abs/main.aux",
        "x/abs/main.aux",
        "x//abs/main.aux",
        "foo/./main.aux",
        "x./main.aux",
        "../rel/main.aux",
        "/work/../rel/main.aux",
        "x../rel/main.aux",
        "",
    ];
    for job in jobs {
        let aux_name = format!("{job}.aux");
        let slash_aux = format!("/{aux_name}");
        for display in displays {
            let expected =
                !job.is_empty() && (display == aux_name || display.ends_with(&slash_aux));
            assert_eq!(
                super::snapshot::matches_aux_display(display, job),
                expected,
                "mismatch for display={display:?} job={job:?}"
            );
        }
    }
}

#[test]
fn sibling_checkpoints_share_frozen_prefix_isolate_mutations_and_leave_refusals_untouched() {
    let Some(format) = require_format() else {
        return;
    };
    let root = scratch("sibling-prefix-sharing");
    let template = root.join("template");
    std::fs::create_dir_all(&template).expect("template");
    std::fs::write(
        template.join("helper.tex"),
        "\\def\\helperMacro{HELPER}\n",
    )
    .expect("helper");
    std::fs::write(
        template.join("late.tex"),
        "Late chapter body.\n",
    )
    .expect("late");
    std::fs::write(
        template.join("main.tex"),
        concat!(
            "\\documentclass{article}\n",
            "\\input{helper.tex}\n",
            "\\begin{document}\n",
            "Page one \\helperMacro.\n",
            "\\clearpage\n",
            "\\def\\pageTwoOnlyMacro{P2}\\pageTwoOnlyMacro\\ \\input{late.tex}\n",
            "\\clearpage\n",
            "Page three end.\n",
            "\\end{document}\n",
        ),
    )
    .expect("main");

    // Seed warm aux once so EndPreamble is reached cleanly.
    let seed_dir = root.join("seed");
    copy_tree_preserving(&template, &seed_dir);
    let seed_session = open_session(&format, &seed_dir);
    let mut seed = start(&seed_session, "main.tex", "main");
    let status = seed.run();
    assert!(!status.exit_failure, "seed run failed");
    seed.commit().expect("seed commit");
    std::fs::copy(seed_dir.join("main.aux"), template.join("main.aux")).expect("copy aux");

    let oracle_dir = root.join("oracle");
    copy_tree_preserving(&template, &oracle_dir);
    let (expected, expected_terminal) = clean_run(&oracle_dir, "main.tex", "main");

    let run_dir = root.join("run");
    copy_tree_preserving(&template, &run_dir);
    let mut profile = fixed_profile();
    profile.observation = super::observation::ObservationPolicy::Enabled;
    let session = Session::new(&format, &run_dir, profile).expect("session");
    let mut attempt = start(&session, "main.tex", "main");

    // Refusal before pause must leave the attempt completely untouched.
    assert!(matches!(attempt.snapshot(), Err(SnapshotError::NotPaused)));
    assert!(attempt.vm().state.shared_file_lines.is_none());

    match attempt
        .try_run_until(SnapshotBoundary::EndPreamble)
        .expect("run to EndPreamble")
    {
        RunUntil::Paused(status) => assert_eq!(status.pages, 0),
        RunUntil::Finished(status) => panic!("finished before EndPreamble: {status:?}"),
    }

    // Refusal while paused (loaded-checkpoint tracking active) must not freeze
    // the attempt's shared prefix.
    let pre_refusal_cs = attempt.vm().state.eqtb.cs.shared_base_ptr();
    attempt.vm_mut().loaded_checkpoint_tracking =
        crate::LoadedCheckpointTracking::Enabled;
    assert!(matches!(
        attempt.snapshot(),
        Err(SnapshotError::Unsupported(_))
    ));
    assert_eq!(attempt.vm().state.eqtb.cs.shared_base_ptr(), pre_refusal_cs);
    assert!(attempt.vm().state.shared_file_lines.is_none());
    assert_eq!(
        attempt
            .vm()
            .host
            .observation_ledger()
            .expect("ledger")
            .shared_prefix_len_for_test(),
        0
    );
    attempt.vm_mut().loaded_checkpoint_tracking =
        crate::LoadedCheckpointTracking::Disabled;

    // First checkpoint: freezes the live attempt in-place before cloning.
    let snap_pre = attempt.snapshot().expect("EndPreamble snapshot");
    let pre_cs_ptr = snap_pre
        .captured_vm()
        .state
        .eqtb
        .cs
        .shared_base_ptr()
        .expect("packed cs base");
    assert!(snap_pre.captured_vm().state.eqtb.cs.is_packed_base());
    assert_eq!(
        attempt.vm().state.eqtb.cs.shared_base_ptr(),
        Some(pre_cs_ptr),
        "live attempt must share the frozen CsBase with its checkpoint"
    );
    let pre_files = snap_pre
        .captured_vm()
        .state
        .shared_file_lines
        .as_ref()
        .expect("shared non-main file lines");
    let attempt_files = attempt
        .vm()
        .state
        .shared_file_lines
        .as_ref()
        .expect("attempt shared file lines");
    assert!(std::sync::Arc::ptr_eq(pre_files, attempt_files));
    assert!(
        attempt
            .vm()
            .host
            .observation_ledger()
            .expect("attempt ledger")
            .local_baseline()
            .is_none(),
        "live attempt must keep local_baseline unset"
    );
    assert!(
        snap_pre
            .captured_vm()
            .host
            .observation_ledger()
            .expect("snap_pre ledger")
            .local_baseline()
            .is_some(),
        "snapshot must capture its own local_baseline"
    );
    assert!(
        snap_pre
            .captured_vm()
            .host
            .observation_ledger()
            .expect("snap_pre ledger")
            .shares_prefix_with_for_test(
                attempt
                    .vm()
                    .host
                    .observation_ledger()
                    .expect("attempt ledger")
            ),
        "live attempt and EndPreamble snapshot must share ObservationLedger prefix"
    );

    // Continue the live attempt to page 1 and page 2 (which defines
    // `\pageTwoOnlyMacro` and opens a new `\input{late.tex}` file).
    let p1_target = super::snapshot::ShippedPageTarget::new(1).unwrap();
    match attempt.try_continue_until(p1_target).expect("continue to p1") {
        RunUntil::Paused(status) => assert_eq!(status.pages, 1),
        RunUntil::Finished(status) => panic!("finished before p1: {status:?}"),
    }
    let snap_p1 = attempt.snapshot().expect("p1 snapshot");

    let p2_target = super::snapshot::ShippedPageTarget::new(2).unwrap();
    match attempt.try_continue_until(p2_target).expect("continue to p2") {
        RunUntil::Paused(status) => assert_eq!(status.pages, 2),
        RunUntil::Finished(status) => panic!("finished before p2: {status:?}"),
    }
    let snap_p2 = attempt.snapshot().expect("p2 snapshot");

    // All three sibling checkpoints share the same packed CsBase and earlier
    // non-main file-line Arcs, while new files/CSes remain strictly isolated.
    assert_eq!(
        snap_p1.captured_vm().state.eqtb.cs.shared_base_ptr(),
        Some(pre_cs_ptr)
    );
    assert_eq!(
        snap_p2.captured_vm().state.eqtb.cs.shared_base_ptr(),
        Some(pre_cs_ptr)
    );
    assert!(snap_pre
        .captured_vm()
        .state
        .eqtb
        .lookup(b"pageTwoOnlyMacro")
        .is_none());
    assert!(snap_p1
        .captured_vm()
        .state
        .eqtb
        .lookup(b"pageTwoOnlyMacro")
        .is_none());
    assert!(snap_p2
        .captured_vm()
        .state
        .eqtb
        .lookup(b"pageTwoOnlyMacro")
        .is_some());

    let p2_files = snap_p2
        .captured_vm()
        .state
        .shared_file_lines
        .as_ref()
        .expect("p2 shared files");
    assert!(p2_files.len() > pre_files.len(), "late.tex opened on page 2");
    for idx in 0..pre_files.len() {
        assert!(
            std::sync::Arc::ptr_eq(&pre_files[idx], &p2_files[idx]),
            "non-main file slot {idx} must be shared across sibling checkpoints"
        );
    }

    // Continuing independent branches from snap_pre, snap_p1, snap_p2 and the
    // live attempt must all produce byte-identical outputs matching the clean
    // reference run.
    let pre_fp_before = snap_pre.fingerprint();
    for (label, snap) in [("pre", &snap_pre), ("p1", &snap_p1), ("p2", &snap_p2)] {
        let mut branch = snap.instantiate(&session).expect("instantiate branch");
        branch.try_continue().expect("continue branch");
        assert_eq!(terminal(&branch), expected_terminal, "terminal mismatch from {label}");
        let branch_outputs = artifacts(&mut branch);
        assert_same_artifacts(&expected, &branch_outputs, label);
        branch.discard();
    }
    assert_eq!(snap_pre.fingerprint(), pre_fp_before);

    attempt.try_continue().expect("continue live attempt");
    assert_eq!(terminal(&attempt), expected_terminal);
    let live_outputs = artifacts(&mut attempt);
    assert_same_artifacts(&expected, &live_outputs, "live attempt");
    attempt.commit().expect("commit live attempt");

    let _ = std::fs::remove_dir_all(&root);
}
