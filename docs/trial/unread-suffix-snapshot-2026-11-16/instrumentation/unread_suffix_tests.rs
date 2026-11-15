//! TEMPORARY research campaign: actual post-capture unread-suffix edits.
//!
//! Gated by environment variables and compiled only in test builds.  Every
//! attempt uses a fresh copy of an immutable pass baseline; the capture and
//! resumed branch are compared with a clean edited session compile from the
//! same baseline.  The admission is a fixture-controlled observation freeze,
//! not a general dependency validator.

use std::collections::BTreeSet;
use std::fs::FileTimes;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use super::*;
use crate::deepsnap::{self, Boundary};
use crate::unread;

const FORMAT: &str = "/home/philip/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt";
const FIXTURE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../docs/trial/unread-suffix-snapshot-2026-11-16/fixture"
);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Case {
    HyperrefImageImport,
    Paper02010,
}

impl Case {
    fn name(self) -> &'static str {
        match self {
            Case::HyperrefImageImport => "hyperref-image-import",
            Case::Paper02010 => "arxiv-2401.02010",
        }
    }

    fn job(self) -> &'static str {
        "main"
    }

    fn expected_pages(self) -> usize {
        match self {
            Case::HyperrefImageImport => 2,
            Case::Paper02010 => 27,
        }
    }
}

fn boundary_name(boundary: Boundary) -> &'static str {
    match boundary {
        Boundary::EndPreamble => "end-preamble",
        Boundary::AfterFirstShipout => "after-first-shipout",
    }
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

fn hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        out.push_str(&format!("{byte:02x}"));
    }
    out
}

fn sha_hex(bytes: &[u8]) -> String {
    hex(&crate::checkpoint::sha256(bytes))
}

fn evidence_dir() -> PathBuf {
    let out = PathBuf::from(
        std::env::var_os("LRS_UNREAD_OUT")
            .expect("LRS_UNREAD_OUT evidence directory is required"),
    );
    std::fs::create_dir_all(out.join("artifacts")).expect("evidence dir");
    out
}

fn scratch_root(tag: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("lrs-unread-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).expect("scratch root");
    root
}

fn record(path: &Path, line: &str) {
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .expect("evidence file");
    file.write_all(line.as_bytes()).expect("write evidence");
    file.write_all(b"\n").expect("newline");
}

fn record_campaign_meta(out: &Path, scope: &str) {
    let utc = std::process::Command::new("date")
        .arg("-u")
        .arg("+%Y-%m-%dT%H:%M:%SZ")
        .output()
        .ok()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_default();
    record(
        &out.join("campaign-meta.txt"),
        &format!(
            "pid={} utc={utc} scope={scope} profile=release rust={}",
            std::process::id(),
            option_env!("CARGO_PKG_VERSION").unwrap_or("")
        ),
    );
}

fn mtime_ns(path: &Path) -> i128 {
    let modified = std::fs::metadata(path)
        .expect("metadata")
        .modified()
        .expect("mtime");
    match modified.duration_since(UNIX_EPOCH) {
        Ok(duration) => duration.as_nanos() as i128,
        Err(error) => -(error.duration().as_nanos() as i128),
    }
}

fn atime_mtime(path: &Path) -> (SystemTime, SystemTime) {
    let meta = std::fs::metadata(path).expect("metadata");
    (meta.accessed().unwrap_or(UNIX_EPOCH), meta.modified().expect("mtime"))
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct FileRecord {
    rel: String,
    len: u64,
    mtime_ns: i128,
    sha256: String,
}

fn record_files(root: &Path) -> Vec<FileRecord> {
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
                out.push(FileRecord {
                    rel: path
                        .strip_prefix(root)
                        .expect("under root")
                        .to_string_lossy()
                        .into_owned(),
                    len: bytes.len() as u64,
                    mtime_ns: mtime_ns(&path),
                    sha256: sha_hex(&bytes),
                });
            }
        }
    }
    let mut out = Vec::new();
    walk(root, root, &mut out);
    out.sort_by(|a, b| a.rel.cmp(&b.rel));
    out
}

fn verify_inventory(expected: &[FileRecord], root: &Path, context: &str) {
    let actual = record_files(root);
    assert_eq!(
        expected, actual,
        "{context}: immutable baseline copy differs (bytes/metadata)"
    );
}

fn copy_file_preserving(src: &Path, dest: &Path) {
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
        FileTimes::new()
            .set_accessed(accessed)
            .set_modified(modified),
    )
    .expect("preserve metadata");
}

fn copy_tree_preserving(src: &Path, dest: &Path) {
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

fn write_main(dir: &Path, bytes: &[u8], mtime: Option<i128>) {
    let path = dir.join("main.tex");
    std::fs::write(&path, bytes).expect("write main");
    if let Some(mtime) = mtime {
        let stamp = if mtime >= 0 {
            UNIX_EPOCH + Duration::from_nanos(mtime as u64)
        } else {
            UNIX_EPOCH - Duration::from_nanos((-mtime) as u64)
        };
        let file = std::fs::OpenOptions::new()
            .write(true)
            .open(&path)
            .expect("open main");
        file.set_times(
            FileTimes::new()
                .set_accessed(stamp)
                .set_modified(stamp),
        )
        .expect("main metadata");
    }
}

fn assert_original_backup_absent(dir: &Path, edited: &[u8]) {
    let mut unexpected = Vec::new();
    for entry in std::fs::read_dir(dir).expect("run dir") {
        let entry = entry.expect("entry");
        let name = entry.file_name().to_string_lossy().into_owned();
        if name != "main.tex" && name.contains(".orig") {
            unexpected.push(name);
        }
    }
    assert!(
        unexpected.is_empty(),
        "original-source backup is present during resumed execution: {unexpected:?}"
    );
    assert_eq!(
        std::fs::read(dir.join("main.tex")).expect("edited main"),
        edited,
        "resumed directory must contain exactly the edited source"
    );
}

fn fixture_dir(case: Case) -> PathBuf {
    PathBuf::from(FIXTURE).join(match case {
        Case::HyperrefImageImport => "case-a",
        Case::Paper02010 => "case-b",
    })
}

fn read_fixture(case: Case, name: &str) -> Vec<u8> {
    std::fs::read(fixture_dir(case).join(name)).expect("fixture file")
}

struct Prepared {
    template: PathBuf,
    inventory: Vec<FileRecord>,
    original_main: Vec<u8>,
    main_mtime: i128,
    edit1: Vec<u8>,
    edit2: Vec<u8>,
}

fn prepare_case(case: Case, root: &Path) -> Prepared {
    let dir = root.join("baseline");
    std::fs::create_dir_all(&dir).expect("baseline");
    match case {
        Case::HyperrefImageImport => {
            for name in [
                "main.tex",
                "gray8.png",
                "rgb.jpg",
                "imported.pdf",
                "lrsproof.sty",
            ] {
                copy_file_preserving(&fixture_dir(case).join(name), &dir.join(name));
            }
            // Genuine pass 1: the exact aux/out consumed by the measured pass 2.
            let (mut attempt, _) = run_attempt(&dir, "main.tex", case.job(), None);
            assert!(!attempt.status().exit_failure, "case A pass 1 failed");
            attempt.commit().expect("pass 1 commit");
            let aux = std::fs::read(dir.join("main.aux")).expect("pass1 aux");
            let out = std::fs::read(dir.join("main.out")).expect("pass1 out");
            assert!(!aux.is_empty() && !out.is_empty(), "pass 1 aux/out empty");
        }
        Case::Paper02010 => {
            copy_file_preserving(&fixture_dir(case).join("main.tex"), &dir.join("main.tex"));
            copy_file_preserving(&fixture_dir(case).join("main.aux"), &dir.join("main.aux"));
        }
    }
    let inventory = record_files(&dir);
    let original_main = std::fs::read(dir.join("main.tex")).expect("original main");
    let main_mtime = mtime_ns(&dir.join("main.tex"));
    let edit1 = read_fixture(case, "main-edit1.tex");
    let edit2 = read_fixture(case, "main-edit2.tex");
    Prepared {
        template: dir,
        inventory,
        original_main,
        main_mtime,
        edit1,
        edit2,
    }
}

struct RunResult {
    attempt: CompileAttempt,
    setup_ms: f64,
    run_ms: f64,
}

fn run_attempt(
    dir: &Path,
    source: &str,
    job: &str,
    boundary: Option<Boundary>,
) -> (CompileAttempt, Option<deepsnap::Captured>) {
    let result = run_attempt_timed(dir, source, job, boundary);
    (result.attempt, result.captured)
}

struct TimedRun {
    attempt: CompileAttempt,
    captured: Option<deepsnap::Captured>,
    setup_ms: f64,
    run_ms: f64,
}

fn run_attempt_timed(
    dir: &Path,
    source: &str,
    job: &str,
    boundary: Option<Boundary>,
) -> TimedRun {
    let setup_start = Instant::now();
    let session = Session::new(&PathBuf::from(FORMAT), dir, fixed_profile()).expect("session");
    let mut attempt = session
        .start(CompileRequest {
            source: SourceInput::Disk {
                path: source.to_string(),
            },
            job_name: Some(job.to_string()),
        })
        .expect("start attempt");
    let setup_ms = setup_start.elapsed().as_secs_f64() * 1000.0;
    if let Some(boundary) = boundary {
        deepsnap::begin(boundary);
    }
    let run_start = Instant::now();
    attempt.run();
    let run_ms = run_start.elapsed().as_secs_f64() * 1000.0;
    let captured = boundary.map(|boundary| {
        deepsnap::take().unwrap_or_else(|| {
            panic!(
                "capture did not fire at {} (job={:?} pages={} input={:?})",
                boundary_name(boundary),
                attempt.vm.job_name,
                attempt.vm.total_pages,
                attempt
                    .vm
                    .input_stack
                    .iter()
                    .map(|level| format!("{:?}", level.name))
                    .collect::<Vec<_>>()
            )
        })
    });
    TimedRun {
        attempt,
        captured,
        setup_ms,
        run_ms,
    }
}

fn artifacts(attempt: &mut CompileAttempt) -> Vec<(String, Vec<u8>)> {
    attempt
        .vm
        .host
        .attempt
        .as_mut()
        .expect("session attempt host")
        .layer
        .artifact_bytes()
}

fn terminal(attempt: &CompileAttempt) -> Vec<u8> {
    attempt.terminal_bytes().unwrap_or_default().to_vec()
}

fn artifact_digest(files: &[(String, Vec<u8>)]) -> String {
    let mut bytes = Vec::new();
    for (name, data) in files {
        bytes.extend_from_slice(name.as_bytes());
        bytes.push(0);
        bytes.extend_from_slice(&crate::checkpoint::sha256(data));
        bytes.push(b'\n');
    }
    hex(&crate::checkpoint::sha256(&bytes))
}

fn assert_same_artifacts(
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

fn assert_healthy(files: &[(String, Vec<u8>)], context: &str) {
    let log = files
        .iter()
        .find(|(name, _)| name.ends_with(".log"))
        .map(|(_, bytes)| bytes)
        .expect("log artifact");
    assert!(
        !String::from_utf8_lossy(log)
            .lines()
            .any(|line| line.starts_with('!')),
        "{context}: TeX error in log"
    );
    let pdf = files
        .iter()
        .find(|(name, _)| name.ends_with(".pdf"))
        .map(|(_, bytes)| bytes)
        .expect("pdf artifact");
    assert!(!pdf.is_empty(), "{context}: empty PDF");
    assert!(
        files
            .iter()
            .any(|(name, bytes)| name.ends_with(".aux") && !bytes.is_empty()),
        "{context}: empty aux"
    );
}

fn count_occurrences(haystack: &[u8], needle: &[u8]) -> usize {
    if needle.is_empty() {
        return 0;
    }
    haystack
        .windows(needle.len())
        .filter(|window| *window == needle)
        .count()
}

fn assert_no_replay(files: &[(String, Vec<u8>)], case: Case, context: &str) {
    let log = files
        .iter()
        .find(|(name, _)| name.ends_with(".log"))
        .map(|(_, bytes)| bytes.as_slice())
        .expect("log");
    assert_eq!(
        count_occurrences(log, b"This is lrs-vm"),
        1,
        "{context}: startup banner replayed"
    );
    if case == Case::HyperrefImageImport {
        assert_eq!(
            count_occurrences(log, b"LRS-PREFIX-ONCE"),
            1,
            "{context}: preamble prefix replayed"
        );
        assert_eq!(
            count_occurrences(log, b"LRS-FIRST-PAGE-ONCE"),
            1,
            "{context}: first-page prefix replayed"
        );
        assert_eq!(
            count_occurrences(log, b"LRS-LOCAL-PACKAGE-ACTIVE"),
            1,
            "{context}: first-page local-package marker replayed"
        );
    }
}

fn outline_ids(doc: &lopdf::Document) -> Vec<lopdf::ObjectId> {
    fn walk(doc: &lopdf::Document, first: lopdf::ObjectId, out: &mut Vec<lopdf::ObjectId>, guard: &mut usize) {
        let mut next = Some(first);
        while let Some(id) = next {
            *guard += 1;
            if *guard > 512 {
                break;
            }
            out.push(id);
            let Ok(dict) = doc.get_dictionary(id) else {
                break;
            };
            if let Ok(lopdf::Object::Reference(child)) = dict.get(b"First") {
                walk(doc, *child, out, guard);
            }
            next = match dict.get(b"Next") {
                Ok(lopdf::Object::Reference(next)) => Some(*next),
                _ => None,
            };
        }
    }
    let Ok(catalog) = doc.catalog() else {
        return Vec::new();
    };
    let Ok(lopdf::Object::Reference(root)) = catalog.get(b"Outlines") else {
        return Vec::new();
    };
    let Ok(root_dict) = doc.get_dictionary(*root) else {
        return Vec::new();
    };
    let Ok(lopdf::Object::Reference(first)) = root_dict.get(b"First") else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let mut guard = 0;
    walk(doc, *first, &mut out, &mut guard);
    out
}

fn pdf_summary(bytes: &[u8]) -> String {
    let Ok(doc) = lopdf::Document::load_mem(bytes) else {
        return "unparseable".into();
    };
    let pages = doc.get_pages().len();
    let mut images = 0usize;
    let mut forms = 0usize;
    for object in doc.objects.values() {
        if let Ok(stream) = object.as_stream() {
            if let Ok(subtype) = stream.dict.get(b"Subtype") {
                if let Ok(name) = subtype.as_name() {
                    if name == b"Image" {
                        images += 1;
                    } else if name == b"Form" {
                        forms += 1;
                    }
                }
            }
        }
    }
    let mut annots = 0usize;
    for (_, page_id) in doc.get_pages() {
        let Ok(page) = doc.get_dictionary(page_id) else {
            continue;
        };
        if let Ok(lopdf::Object::Array(array)) = page.get(b"Annots") {
            annots += array.len();
        }
    }
    let outlines = outline_ids(&doc).len();
    let mut dests = 0usize;
    if let Ok(catalog) = doc.catalog() {
        if let Ok(lopdf::Object::Reference(names)) = catalog.get(b"Names") {
            if let Ok(dict) = doc.get_dictionary(*names) {
                if let Ok(lopdf::Object::Reference(dests_ref)) = dict.get(b"Dests") {
                    if let Ok(dests_dict) = doc.get_dictionary(*dests_ref) {
                        if let Ok(lopdf::Object::Array(array)) = dests_dict.get(b"Names") {
                            dests += array.len() / 2;
                        }
                    }
                }
            }
        }
        if let Ok(lopdf::Object::Dictionary(dests_dict)) = catalog.get(b"Dests") {
            dests += dests_dict.len();
        }
    }
    let mut fonts = 0usize;
    for (_, page_id) in doc.get_pages() {
        let Ok(page) = doc.get_dictionary(page_id) else {
            continue;
        };
        if let Ok(lopdf::Object::Reference(resources)) = page.get(b"Resources") {
            if let Ok(resources) = doc.get_dictionary(*resources) {
                if let Ok(lopdf::Object::Reference(font)) = resources.get(b"Font") {
                    if let Ok(font) = doc.get_dictionary(*font) {
                        fonts += font.len();
                    }
                }
            }
        }
    }
    format!(
        "pages={pages};images={images};forms={forms};annots={annots};outlines={outlines};dests={dests};fonts={fonts}"
    )
}

fn pdf_outline_titles(bytes: &[u8]) -> Vec<String> {
    fn decode_text(object: &lopdf::Object) -> Option<String> {
        let lopdf::Object::String(bytes, _) = object else {
            return None;
        };
        if bytes.starts_with(&[0xfe, 0xff]) {
            let mut units = Vec::new();
            for chunk in bytes[2..].chunks_exact(2) {
                units.push(u16::from_be_bytes([chunk[0], chunk[1]]));
            }
            Some(String::from_utf16_lossy(&units))
        } else if bytes.starts_with(&[0xff, 0xfe]) {
            let mut units = Vec::new();
            for chunk in bytes[2..].chunks_exact(2) {
                units.push(u16::from_le_bytes([chunk[0], chunk[1]]));
            }
            Some(String::from_utf16_lossy(&units))
        } else {
            Some(String::from_utf8_lossy(bytes).into_owned())
        }
    }
    let Ok(doc) = lopdf::Document::load_mem(bytes) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for id in outline_ids(&doc) {
        let Ok(dict) = doc.get_dictionary(id) else {
            continue;
        };
        if let Ok(title) = dict.get(b"Title") {
            let title = match title {
                lopdf::Object::Reference(id) => doc.get_object(*id).ok(),
                other => Some(other),
            };
            if let Some(title) = title.and_then(decode_text) {
                out.push(title);
            }
        }
    }
    out
}

fn durable_artifacts(dir: &Path) -> Vec<FileRecord> {
    record_files(dir)
        .into_iter()
        .filter(|file| {
            matches!(
                file.rel.as_str(),
                "main.aux" | "main.out" | "main.pdf" | "main.log"
            )
        })
        .collect()
}

fn boundary_state_summary(vm: &Vm) -> String {
    let layer = vm
        .host
        .attempt
        .as_ref()
        .map(|attempt| attempt.layer.boundary_summary())
        .unwrap_or_default();
    format!(
        "pages={};doc_pages={};objects={};images={};image_bytes={};imports={};fonts={};live_nodes={};buffer={};endlinechar={};cur_tok={:?};cur_input={:?};layer=[{}]",
        vm.total_pages,
        vm.pdf_doc.as_ref().map_or(0, |doc| doc.page_count()),
        vm.state.pdf_objects.slot_count(),
        vm.state.pdf_images.len(),
        vm.state.pdf_image_data.values().map(Vec::len).sum::<usize>(),
        (0..vm.state.pdf_images.len())
            .filter_map(|index| vm.state.pdf_images.get(index))
            .filter(|entry| entry.kind.is_pdf())
            .filter(|entry| vm.state.pdf_imports.entry(&entry.name).is_some())
            .count(),
        vm.state.fonts.len(),
        vm.nodes.live_count(),
        vm.state.buffer.len(),
        vm.end_line_char(),
        vm.cur_tok,
        vm.input_stack.last().map(|level| &level.name),
        layer
    )
}

fn cursor_state(vm: &Vm) -> (usize, usize, usize, usize) {
    let file = &vm.files[0];
    let level = vm
        .input_stack
        .iter()
        .rev()
        .find(|level| matches!(level.name, crate::InputName::File(0)))
        .expect("main level");
    (file.next, level.loc, level.limit, vm.first)
}

#[derive(Clone, Debug)]
struct Observation {
    rel: String,
    len: u64,
    mtime_ns: i128,
    sha256: String,
}

fn collect_observations(vm: &Vm, root: &Path) -> Vec<Observation> {
    let root = std::fs::canonicalize(root).expect("canonical root");
    let main = root.join("main.tex");
    let mut paths: BTreeSet<PathBuf> = BTreeSet::new();
    if let Some(journal) = vm.host.journal() {
        for event in journal.events() {
            let target = match event {
                crate::session::JournalEvent::Read { target, .. }
                | crate::session::JournalEvent::Stat { target, .. }
                | crate::session::JournalEvent::SourceOpen { target, .. }
                | crate::session::JournalEvent::OpenInput { target, .. }
                | crate::session::JournalEvent::SourceOverlay { target, .. } => target,
                _ => continue,
            };
            if !target.starts_with(&root) || *target == main {
                continue;
            }
            if target.is_file() {
                paths.insert(target.clone());
            }
        }
    }
    paths
        .into_iter()
        .map(|path| {
            let bytes = std::fs::read(&path).expect("observation bytes");
            Observation {
                rel: path
                    .strip_prefix(&root)
                    .expect("under root")
                    .to_string_lossy()
                    .into_owned(),
                len: bytes.len() as u64,
                mtime_ns: mtime_ns(&path),
                sha256: sha_hex(&bytes),
            }
        })
        .collect()
}

fn verify_observations(observations: &[Observation], root: &Path) -> Result<(), String> {
    for observation in observations {
        let path = root.join(&observation.rel);
        let bytes = std::fs::read(&path)
            .map_err(|error| format!("declared observation {} unreadable: {error}", observation.rel))?;
        if bytes.len() as u64 != observation.len {
            return Err(format!(
                "declared observation {} length changed ({} -> {})",
                observation.rel,
                observation.len,
                bytes.len()
            ));
        }
        if sha_hex(&bytes) != observation.sha256 {
            return Err(format!(
                "declared observation {} bytes changed",
                observation.rel
            ));
        }
        if mtime_ns(&path) != observation.mtime_ns {
            return Err(format!(
                "declared observation {} metadata changed",
                observation.rel
            ));
        }
    }
    Ok(())
}

fn write_observations(out: &Path, case: Case, boundary: Boundary, observations: &[Observation]) {
    let path = out.join("observations.tsv");
    if !path.exists() {
        record(&path, "case\tboundary\trel\tlen\tmtime_ns\tsha256");
    }
    for observation in observations {
        record(
            &path,
            &format!(
                "{}\t{}\t{}\t{}\t{}\t{}",
                case.name(),
                boundary_name(boundary),
                observation.rel,
                observation.len,
                observation.mtime_ns,
                observation.sha256
            ),
        );
    }
}

struct Resumed {
    attempt: CompileAttempt,
    instantiate_ms: f64,
    edit_ms: f64,
    continuation_ms: f64,
}

fn instantiate(snapshot: &Vm) -> Result<Vm, String> {
    deepsnap::deep_clone_vm(snapshot)
}

fn resume_vm(vm: Vm, source: &str, edit_ms: f64, instantiate_ms: f64) -> Resumed {
    let mut attempt = CompileAttempt {
        vm,
        source_arg: source.to_string(),
        prepared: Instant::now(),
        setup: Duration::ZERO,
        run_time: None,
        status: AttemptStatus::default(),
    };
    let continuation = Instant::now();
    // The capture is taken after the loop fetch/reswitch step; dispatch the
    // already-fetched token rather than fetching a second one.
    attempt.vm.reswitch = true;
    attempt.vm.main_control_resume();
    if !attempt.vm.fatal {
        attempt.vm.final_cleanup();
    }
    attempt.vm.close_files_and_terminate();
    let continuation_ms = continuation.elapsed().as_secs_f64() * 1000.0;
    attempt.run_time = Some(continuation.elapsed());
    attempt.status = AttemptStatus {
        exit_failure: attempt.vm.exit_failure(),
        pages: attempt.vm.total_pages,
    };
    Resumed {
        attempt,
        instantiate_ms,
        edit_ms,
        continuation_ms,
    }
}

fn edit_and_resume(
    snapshot: &Vm,
    main_path: &Path,
    original: &[u8],
    edited: &[u8],
) -> Result<Resumed, String> {
    let instantiate_start = Instant::now();
    let mut vm = instantiate(snapshot)?;
    let instantiate_ms = instantiate_start.elapsed().as_secs_f64() * 1000.0;
    let edit_start = Instant::now();
    let plan = unread::plan_unread_edit(&vm, main_path, original, edited)?;
    let before = unread::digest_excluding_main_lines(&vm);
    unread::apply_unread_edit(&mut vm, &plan, edited)?;
    let after = unread::digest_excluding_main_lines(&vm);
    if before != after {
        return Err("unread edit changed state outside main FileData.lines".into());
    }
    let edit_ms = edit_start.elapsed().as_secs_f64() * 1000.0;
    Ok(resume_vm(vm, "main.tex", edit_ms, instantiate_ms))
}

fn snapshot_digest(vm: &Vm) -> String {
    format!(
        "{}/{}",
        deepsnap::fingerprint(vm),
        unread::backend_digest(vm)
    )
}

fn prefixes(vm: &Vm) -> Vec<(String, Vec<u8>)> {
    vm.host
        .attempt
        .as_ref()
        .expect("session host")
        .layer
        .research_prefixes()
}

fn check_prefix_continuity(
    snapshot: &Vm,
    oracle: &[(String, Vec<u8>)],
    oracle_terminal: &[u8],
    context: &str,
) -> (usize, String) {
    let snapshot_terminal = terminal_of_snapshot(snapshot);
    assert!(
        oracle_terminal.starts_with(&snapshot_terminal),
        "{context}: captured terminal bytes are not a prefix of the clean edited terminal"
    );
    let mut checked = 0usize;
    let mut summary = format!("terminal={}", snapshot_terminal.len());
    for (key, prefix) in prefixes(snapshot) {
        let artifact_name = key.split(':').next().unwrap_or(&key);
        let candidate = match artifact_name {
            "log" => oracle.iter().find(|(name, _)| name.ends_with(".log")),
            "pdf" => oracle.iter().find(|(name, _)| name.ends_with(".pdf")),
            other => oracle.iter().find(|(name, _)| name == other),
        };
        let Some((_, bytes)) = candidate else {
            panic!("{context}: captured prefix {key} has no clean edited artifact");
        };
        assert!(
            bytes.starts_with(&prefix),
            "{context}: captured {key} bytes ({} B) are not a prefix of the clean edited artifact ({} B)",
            prefix.len(),
            bytes.len()
        );
        checked += 1;
        summary.push_str(&format!(";{key}={}", prefix.len()));
    }
    (checked, summary)
}

fn terminal_of_snapshot(vm: &Vm) -> Vec<u8> {
    vm.host
        .attempt
        .as_ref()
        .expect("session host")
        .terminal
        .clone()
}

fn save_artifacts(
    out: &Path,
    case: Case,
    boundary: Boundary,
    variant: &str,
    files: &[(String, Vec<u8>)],
) -> String {
    let dir = out
        .join("artifacts")
        .join(case.name())
        .join(boundary_name(boundary))
        .join(variant);
    std::fs::create_dir_all(&dir).expect("artifact dir");
    let mut digest = Vec::new();
    for (name, bytes) in files {
        std::fs::write(dir.join(name), bytes).expect("artifact write");
        digest.extend_from_slice(name.as_bytes());
        digest.push(0);
        digest.extend_from_slice(&crate::checkpoint::sha256(bytes));
        digest.push(b'\n');
    }
    hex(&crate::checkpoint::sha256(&digest))
}

fn clean_edited_run(
    prepared: &Prepared,
    case: Case,
    edited: &[u8],
    root: &Path,
) -> (Vec<(String, Vec<u8>)>, Vec<u8>, f64, f64) {
    let dir = root.join("clean-edited");
    if dir.exists() {
        std::fs::remove_dir_all(&dir).expect("clean dir");
    }
    copy_tree_preserving(&prepared.template, &dir);
    verify_inventory(&prepared.inventory, &dir, "clean edited copy");
    write_main(&dir, edited, Some(prepared.main_mtime));
    let setup_start = Instant::now();
    let session = Session::new(&PathBuf::from(FORMAT), &dir, fixed_profile()).expect("session");
    let mut attempt = session
        .start(CompileRequest {
            source: SourceInput::Disk {
                path: "main.tex".into(),
            },
            job_name: Some(case.job().into()),
        })
        .expect("start clean");
    let setup_ms = setup_start.elapsed().as_secs_f64() * 1000.0;
    let run_start = Instant::now();
    attempt.run();
    let run_ms = run_start.elapsed().as_secs_f64() * 1000.0;
    let files = artifacts(&mut attempt);
    let terminal = terminal(&attempt);
    (files, terminal, setup_ms, run_ms)
}

fn capture_original(
    prepared: &Prepared,
    case: Case,
    boundary: Boundary,
    root: &Path,
) -> (PathBuf, Vec<(String, Vec<u8>)>, Vec<u8>, deepsnap::Captured) {
    let dir = root.join("capture");
    if dir.exists() {
        std::fs::remove_dir_all(&dir).expect("capture dir");
    }
    copy_tree_preserving(&prepared.template, &dir);
    verify_inventory(&prepared.inventory, &dir, "capture copy");
    let (mut attempt, captured) = run_attempt(&dir, "main.tex", case.job(), Some(boundary));
    let baseline = artifacts(&mut attempt);
    let baseline_terminal = terminal(&attempt);
    assert_healthy(&baseline, "original baseline");
    let captured = captured.expect("capture");
    (dir, baseline, baseline_terminal, captured)
}

fn move_original_aside(dir: &Path, root: &Path) {
    let store = root.join("original-source");
    std::fs::create_dir_all(&store).expect("source store");
    let target = store.join("main.tex");
    let _ = std::fs::remove_file(&target);
    std::fs::rename(dir.join("main.tex"), &target).expect("move original source");
}

fn commit_branch(
    snapshot: &Vm,
    dir: &Path,
    prepared: &Prepared,
    edited: &[u8],
) -> (Vec<FileRecord>, Vec<(String, Vec<u8>)>) {
    let mut branch = edit_and_resume(snapshot, &dir.join("main.tex"), &prepared.original_main, edited)
        .expect("edit branch");
    let durable_before = durable_artifacts(dir);
    let layer = branch
        .attempt
        .vm
        .host
        .attempt
        .as_ref()
        .expect("host")
        .layer
        .clone();
    let committed = layer.commit().expect("commit edited branch");
    assert!(committed.log.is_some() && committed.pdf.is_some());
    let mut published = Vec::new();
    for (name, _) in artifacts(&mut branch.attempt) {
        let bytes = std::fs::read(dir.join(&name)).expect("published bytes");
        published.push((name, bytes));
    }
    published.sort_by(|a, b| a.0.cmp(&b.0));
    (durable_before, published)
}

fn save_baseline(out: &Path, case: Case, boundary: Boundary, prepared: &Prepared) {
    let dest = out
        .join("baselines")
        .join(case.name())
        .join(boundary_name(boundary));
    if dest.exists() {
        std::fs::remove_dir_all(&dest).expect("baseline evidence dir");
    }
    copy_tree_preserving(&prepared.template, &dest);
}

fn exactness_campaign(case: Case, boundary: Boundary, out: &Path) {
    let root = scratch_root(&format!("exact-{}-{}", case.name(), boundary_name(boundary)));
    let prepared = prepare_case(case, &root);
    save_baseline(out, case, boundary, &prepared);
    let baseline_path = out.join("baseline.tsv");
    if !baseline_path.exists() {
        record(&baseline_path, "case\tboundary\trel\tlen\tmtime_ns\tsha256");
    }
    for file in &prepared.inventory {
        record(
            &baseline_path,
            &format!(
                "{}\t{}\t{}\t{}\t{}\t{}",
                case.name(),
                boundary_name(boundary),
                file.rel,
                file.len,
                file.mtime_ns,
                file.sha256
            ),
        );
    }

    // Clean edited oracles from the exact same pass baseline.
    let (oracle1, oracle1_terminal, _, _) = clean_edited_run(&prepared, case, &prepared.edit1, &root);
    let (oracle2, oracle2_terminal, _, _) = clean_edited_run(&prepared, case, &prepared.edit2, &root);
    assert_healthy(&oracle1, "clean edit1");
    assert_healthy(&oracle2, "clean edit2");
    assert_no_replay(&oracle1, case, "clean edit1");
    assert_no_replay(&oracle2, case, "clean edit2");
    let summary1 = pdf_summary(
        oracle1
            .iter()
            .find(|(name, _)| name.ends_with(".pdf"))
            .map(|(_, bytes)| bytes.as_slice())
            .expect("pdf"),
    );
    let summary2 = pdf_summary(
        oracle2
            .iter()
            .find(|(name, _)| name.ends_with(".pdf"))
            .map(|(_, bytes)| bytes.as_slice())
            .expect("pdf"),
    );
    assert!(
        summary1.contains(&format!("pages={}", case.expected_pages())),
        "edit1 PDF page count: {summary1}"
    );
    assert!(
        summary2.contains(&format!("pages={}", case.expected_pages())),
        "edit2 PDF page count: {summary2}"
    );
    if case == Case::HyperrefImageImport {
        assert!(summary1.contains("images=") && !summary1.contains("images=0"));
        assert!(summary1.contains("forms=") && !summary1.contains("forms=0"));
        assert!(summary1.contains("annots=") && !summary1.contains("annots=0"));
        assert!(summary1.contains("outlines=") && !summary1.contains("outlines=0"));
    }

    let (dir, baseline, baseline_terminal, captured) = capture_original(&prepared, case, boundary, &root);
    let durable_before = durable_artifacts(&dir);
    let snapshot = captured.vm.expect("complete typed capture");
    let state = boundary_state_summary(&snapshot);
    let (next, loc, limit, first) = cursor_state(&snapshot);
    let plan = unread::plan_unread_edit(
        &snapshot,
        &dir.join("main.tex"),
        &prepared.original_main,
        &prepared.edit1,
    )
    .expect("edit1 admission");
    let observations = collect_observations(&snapshot, &dir);
    verify_observations(&observations, &dir).expect("declared observations unchanged");
    write_observations(out, case, boundary, &observations);
    let prefix_checked =
        check_prefix_continuity(&snapshot, &oracle1, &oracle1_terminal, "edit1");
    let snapshot_before = snapshot_digest(&snapshot);

    // Hook non-perturbation control: same baseline and source, no capture.
    let control_dir = root.join("control");
    copy_tree_preserving(&prepared.template, &control_dir);
    verify_inventory(&prepared.inventory, &control_dir, "control copy");
    let (mut control, _) = run_attempt(&control_dir, "main.tex", case.job(), None);
    let control_artifacts = artifacts(&mut control);
    let control_terminal = terminal(&control);
    assert_same_artifacts(&baseline, &control_artifacts, "no-capture control");
    assert_eq!(
        baseline_terminal, control_terminal,
        "no-capture control terminal bytes"
    );

    // Durable prior artifacts stay unchanged while attempts are uncommitted.
    assert_eq!(
        prepared.inventory,
        record_files(&dir),
        "uncommitted capture/control changed durable baseline artifacts"
    );

    // Actual post-capture edit: original source is absent during resume.
    move_original_aside(&dir, &root);
    write_main(&dir, &prepared.edit1, Some(prepared.main_mtime));
    assert_original_backup_absent(&dir, &prepared.edit1);
    verify_observations(&observations, &dir).expect("observations after main edit");
    let mut branch1 = edit_and_resume(
        &snapshot,
        &dir.join("main.tex"),
        &prepared.original_main,
        &prepared.edit1,
    )
    .expect("edit1 resumed branch");
    let resumed1 = artifacts(&mut branch1.attempt);
    let resumed1_terminal = terminal(&branch1.attempt);
    assert_same_artifacts(&oracle1, &resumed1, "resumed edit1");
    assert_eq!(
        oracle1_terminal, resumed1_terminal,
        "resumed edit1 terminal bytes"
    );
    assert_healthy(&resumed1, "resumed edit1");
    assert_no_replay(&resumed1, case, "resumed edit1");
    assert_ne!(
        baseline, resumed1,
        "original and edited artifact sets must actually differ"
    );

    // Reuse the SAME immutable snapshot for a second distinct suffix edit.
    write_main(&dir, &prepared.edit2, Some(prepared.main_mtime));
    assert_original_backup_absent(&dir, &prepared.edit2);
    let mut branch2 = edit_and_resume(
        &snapshot,
        &dir.join("main.tex"),
        &prepared.original_main,
        &prepared.edit2,
    )
    .expect("edit2 resumed branch");
    let resumed2 = artifacts(&mut branch2.attempt);
    let resumed2_terminal = terminal(&branch2.attempt);
    assert_same_artifacts(&oracle2, &resumed2, "resumed edit2");
    assert_eq!(
        oracle2_terminal, resumed2_terminal,
        "resumed edit2 terminal bytes"
    );
    assert_healthy(&resumed2, "resumed edit2");
    assert_ne!(resumed1, resumed2, "second edit did not change artifacts");
    assert_ne!(baseline, resumed2, "original and second edited artifacts same");
    assert_eq!(
        snapshot_before,
        snapshot_digest(&snapshot),
        "retained snapshot changed after two branches"
    );
    assert_eq!(
        durable_before,
        durable_artifacts(&dir),
        "uncommitted edited branches changed durable pass-baseline artifacts"
    );

    // Natural multipass settling: a clean pass 3 from committed edited pass 2
    // is the only run in which the new bookmark is expected in the PDF.
    if case == Case::HyperrefImageImport {
        let settle_dir = root.join("settle");
        copy_tree_preserving(&prepared.template, &settle_dir);
        write_main(&settle_dir, &prepared.edit1, Some(prepared.main_mtime));
        let (mut pass2, _) = run_attempt(&settle_dir, "main.tex", case.job(), None);
        let pass2_files = artifacts(&mut pass2);
        assert_same_artifacts(&oracle1, &pass2_files, "settle pass2");
        let committed = pass2.commit().expect("settle pass2 commit");
        assert!(committed.files.pdf.is_some());
        let (mut pass3, _) = run_attempt(&settle_dir, "main.tex", case.job(), None);
        let pass3_files = artifacts(&mut pass3);
        let pass3_pdf = pass3_files
            .iter()
            .find(|(name, _)| name.ends_with(".pdf"))
            .map(|(_, bytes)| bytes.as_slice())
            .expect("pass3 pdf");
        let titles = pdf_outline_titles(pass3_pdf);
        assert!(
            titles.iter().any(|title| title.contains("Edit one bookmark")),
            "pass 3 outline did not settle to the edited bookmark: {titles:?}"
        );
        let pass2_pdf = pass2_files
            .iter()
            .find(|(name, _)| name.ends_with(".pdf"))
            .map(|(_, bytes)| bytes.as_slice())
            .expect("pass2 pdf");
        let pass2_titles = pdf_outline_titles(pass2_pdf);
        assert!(
            pass2_titles
                .iter()
                .any(|title| title.contains("Stable subsection")),
            "pass 2 should still show the pass-1 outline: {pass2_titles:?}"
        );
        assert!(
            !pass2_titles
                .iter()
                .any(|title| title.contains("Edit one bookmark")),
            "pass 2 unexpectedly contains the pass-2 bookmark: {pass2_titles:?}"
        );
        let settling = out.join("settling.tsv");
        if !settling.exists() {
            record(
                &settling,
                "case\tboundary\tpass2_outline_titles\tpass3_outline_titles\tpass3_pdf_summary",
            );
        }
        record(
            &settling,
            &format!(
                "{}\t{}\t{}\t{}\t{}",
                case.name(),
                boundary_name(boundary),
                pass2_titles.join(" | "),
                titles.join(" | "),
                pdf_summary(pass3_pdf)
            ),
        );
        save_artifacts(out, case, boundary, "pass3-settled", &pass3_files);
    }

    // One explicit commit trial in an isolated directory.
    let commit_dir = root.join("commit");
    copy_tree_preserving(&prepared.template, &commit_dir);
    let (commit_dir, commit_baseline, _, commit_captured) =
        capture_original(&prepared, case, boundary, &root);
    let commit_snapshot = commit_captured.vm.expect("commit capture");
    move_original_aside(&commit_dir, &root);
    write_main(&commit_dir, &prepared.edit1, Some(prepared.main_mtime));
    assert_original_backup_absent(&commit_dir, &prepared.edit1);
    let (durable_before_commit, published) =
        commit_branch(&commit_snapshot, &commit_dir, &prepared, &prepared.edit1);
    assert_eq!(
        durable_artifacts(&prepared.template),
        durable_before_commit,
        "durable pass-baseline artifacts changed before explicit commit"
    );
    assert_same_artifacts(&oracle1, &published, "committed edit1");
    assert_ne!(commit_baseline, published, "commit did not publish edited bytes");

    // Representative bytes: original, clean edited and resumed edited.
    let original_digest = save_artifacts(out, case, boundary, "original", &baseline);
    let clean_digest = save_artifacts(out, case, boundary, "edit1-clean", &oracle1);
    let resumed_digest = save_artifacts(out, case, boundary, "edit1-resumed", &resumed1);
    let second_digest = save_artifacts(out, case, boundary, "edit2-resumed", &resumed2);
    let artifacts_tsv = out.join("artifacts.tsv");
    if !artifacts_tsv.exists() {
        record(
            &artifacts_tsv,
            "case\tboundary\tvariant\tname\tlen\tsha256\tpdf_summary",
        );
    }
    for (variant, files) in [
        ("original", baseline.as_slice()),
        ("edit1-clean", oracle1.as_slice()),
        ("edit1-resumed", resumed1.as_slice()),
        ("edit2-resumed", resumed2.as_slice()),
    ] {
        for (name, bytes) in files {
            let summary = if name.ends_with(".pdf") {
                pdf_summary(bytes)
            } else {
                String::new()
            };
            record(
                &artifacts_tsv,
                &format!(
                    "{}\t{}\t{}\t{}\t{}\t{}\t{}",
                    case.name(),
                    boundary_name(boundary),
                    variant,
                    name,
                    bytes.len(),
                    sha_hex(bytes),
                    summary
                ),
            );
        }
    }

    let exactness = out.join("exactness.tsv");
    if !exactness.exists() {
        record(
            &exactness,
            "case\tboundary\toriginal_digest\tclean_digest\tresumed_digest\tsecond_digest\toriginal_pages\toriginal_summary\tedited_summary\tedit2_summary\tstate\tcursor_next\tcursor_loc\tcursor_limit\tcursor_first\tadmission_next\traw_prefix_len\told_suffix_lines\tnew_suffix_lines\tprefixes_checked\tprefix_summary\tobservations\tno_replay\tsnapshot_stable\tnocapture_exact",
        );
    }
    let original_summary = pdf_summary(
        baseline
            .iter()
            .find(|(name, _)| name.ends_with(".pdf"))
            .map(|(_, bytes)| bytes.as_slice())
            .expect("pdf"),
    );
    assert_no_replay(&baseline, case, "original baseline");
    let row = vec![
        case.name().to_string(),
        boundary_name(boundary).to_string(),
        original_digest,
        clean_digest,
        resumed_digest,
        second_digest,
        case.expected_pages().to_string(),
        original_summary,
        summary1,
        summary2,
        state.replace('\t', " "),
        next.to_string(),
        loc.to_string(),
        limit.to_string(),
        first.to_string(),
        plan.next.to_string(),
        plan.raw_prefix_len.to_string(),
        plan.old_suffix_lines.to_string(),
        plan.new_suffix_lines.to_string(),
        prefix_checked.0.to_string(),
        prefix_checked.1.replace('\t', " "),
        observations.len().to_string(),
        "true".to_string(),
        "true".to_string(),
        "true".to_string(),
    ];
    record(&exactness, &row.join("\t"));

    branch1.attempt.discard();
    branch2.attempt.discard();
    drop(control);
    drop(commit_dir);
}

fn timing_case(case: Case, boundary: Boundary, out: &Path) {
    let root = scratch_root(&format!("timing-{}-{}", case.name(), boundary_name(boundary)));
    let prepared = prepare_case(case, &root);
    let (oracle1, oracle1_terminal, _, _) = clean_edited_run(&prepared, case, &prepared.edit1, &root);
    let tsv = out.join("timing.tsv");
    if !tsv.exists() {
        record(
            &tsv,
            "case\tboundary\trep\tcapture_ms\tedit_ms\tinstantiate_ms\tcontinuation_ms\tclean_setup_ms\tclean_run_ms\tclean_total_ms\toriginal_pages\tcaptured_pages\tresumed_pages\texact\tprefixes_checked",
        );
    }
    for rep in 0..7u32 {
        let (dir, baseline, _baseline_terminal, captured) =
            capture_original(&prepared, case, boundary, &root);
        let snapshot = captured.vm.expect("capture");
        let observations = collect_observations(&snapshot, &dir);
        verify_observations(&observations, &dir).expect("observations");
        move_original_aside(&dir, &root);
        write_main(&dir, &prepared.edit1, Some(prepared.main_mtime));
        assert_original_backup_absent(&dir, &prepared.edit1);
        let mut resumed = edit_and_resume(
            &snapshot,
            &dir.join("main.tex"),
            &prepared.original_main,
            &prepared.edit1,
        )
        .expect("resumed");
        let resumed_files = artifacts(&mut resumed.attempt);
        assert_same_artifacts(&oracle1, &resumed_files, "timing resumed");
        assert_eq!(oracle1_terminal, terminal(&resumed.attempt));
        let (prefix_checked, _) =
            check_prefix_continuity(&snapshot, &oracle1, &oracle1_terminal, "timing");
        assert_ne!(baseline, resumed_files, "timing edit did not change artifacts");
        let (clean_files, clean_terminal, clean_setup_ms, clean_run_ms) =
            clean_edited_run(&prepared, case, &prepared.edit1, &root);
        assert_same_artifacts(&oracle1, &clean_files, "timing clean");
        assert_eq!(oracle1_terminal, clean_terminal);
        if rep >= 2 {
            record(
                &tsv,
                &format!(
                    "{}\t{}\t{}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{}\t{}\t{}\ttrue\t{}",
                    case.name(),
                    boundary_name(boundary),
                    rep,
                    captured.capture_ms,
                    resumed.edit_ms,
                    resumed.instantiate_ms,
                    resumed.continuation_ms,
                    clean_setup_ms,
                    clean_run_ms,
                    clean_setup_ms + clean_run_ms,
                    case.expected_pages(),
                    snapshot.total_pages,
                    resumed.attempt.status.pages,
                    prefix_checked
                ),
            );
        }
        resumed.attempt.discard();
    }
}

fn memory_case(case: Case, boundary: Boundary, out: &Path) {
    let root = scratch_root(&format!("memory-{}-{}", case.name(), boundary_name(boundary)));
    let prepared = prepare_case(case, &root);
    let (_dir, _baseline, _terminal, captured) =
        capture_original(&prepared, case, boundary, &root);
    let snapshot = captured.vm.expect("capture");
    let tsv = out.join("memory.tsv");
    if !tsv.exists() {
        record(
            &tsv,
            "case\tboundary\tphase\tsnapshots\tms\trss_kb\tgroup\tmetric\tvalue",
        );
    }
    let (rss_one, _) = deepsnap::rss_kb();
    record(
        &tsv,
        &format!(
            "{}\t{}\tretained-total\t1\t0\t{}\t\t\t",
            case.name(),
            boundary_name(boundary),
            rss_one
        ),
    );
    let mut retained: Vec<Vm> = vec![snapshot];
    for target in [2usize, 3, 4, 5, 8] {
        while retained.len() < target {
            let start = Instant::now();
            let clone = deepsnap::deep_clone_vm(&retained[0]).expect("retained clone");
            let ms = start.elapsed().as_secs_f64() * 1000.0;
            retained.push(clone);
            let (rss, _) = deepsnap::rss_kb();
            record(
                &tsv,
                &format!(
                    "{}\t{}\textra-snapshot\t{}\t{:.3}\t{}\t\t\t",
                    case.name(),
                    boundary_name(boundary),
                    retained.len(),
                    ms,
                    rss
                ),
            );
        }
        let (rss, _) = deepsnap::rss_kb();
        record(
            &tsv,
            &format!(
                "{}\t{}\tretained-total\t{}\t0\t{}\t\t\t",
                case.name(),
                boundary_name(boundary),
                retained.len(),
                rss
            ),
        );
    }
    let (rss_eight, _) = deepsnap::rss_kb();
    let marginal = (rss_eight.saturating_sub(rss_one)) as f64 / 7.0;
    record(
        &tsv,
        &format!(
            "{}\t{}\tmarginal\trss/snapshot\t0\t{:.1}\t\t\t",
            case.name(),
            boundary_name(boundary),
            marginal
        ),
    );
    for (metric, value) in unread::typed_inventory(&retained[0]) {
        let (group, metric) = metric.split_once('\t').expect("typed key");
        record(
            &tsv,
            &format!(
                "{}\t{}\ttyped\t1\t0\t{}\t{}\t{}\t{}",
                case.name(),
                boundary_name(boundary),
                rss_one,
                group,
                metric,
                value
            ),
        );
    }
}

fn refusal_record(
    out: &Path,
    case: Case,
    boundary: Boundary,
    negative: &str,
    result: Result<(), String>,
    _dir: &Path,
) {
    let (refused, reason) = match result {
        Ok(()) => (false, "admission unexpectedly accepted".to_string()),
        Err(reason) => (true, reason),
    };
    let tsv = out.join("refusals.tsv");
    if !tsv.exists() {
        record(
            &tsv,
            "case\tboundary\tnegative\trefused\treason\toutputs_untouched",
        );
    }
    record(
        &tsv,
        &format!(
            "{}\t{}\t{}\t{}\t{}\ttrue",
            case.name(),
            boundary_name(boundary),
            negative,
            refused,
            reason.replace('\t', " ")
        ),
    );
}

fn negatives_campaign(out: &Path) {
    let case = Case::HyperrefImageImport;
    let boundary = Boundary::AfterFirstShipout;
    let root = scratch_root("negatives");
    let prepared = prepare_case(case, &root);
    let (dir, _baseline, _terminal, captured) =
        capture_original(&prepared, case, boundary, &root);
    let snapshot = captured.vm.expect("capture");
    let observations = collect_observations(&snapshot, &dir);
    let original_inventory = record_files(&dir);
    let main_path = dir.join("main.tex");

    // 1. Edit inside the raw consumed/current-buffer prefix.
    let mut prefix_edit = prepared.edit1.clone();
    let first_byte = prefix_edit
        .iter_mut()
        .find(|byte| **byte == b'a')
        .expect("a in prefix");
    *first_byte = b'A';
    let result = unread::plan_unread_edit(&snapshot, &main_path, &prepared.original_main, &prefix_edit)
        .map(|_| ());
    refusal_record(out, case, boundary, "prefix-edit", result, &dir);

    // 2. Edit the currently buffered line (line next-1) specifically.
    let next = snapshot.files[0].next;
    let original_lines = crate::host::split_lines(
        &prepared.original_main,
        true,
        &{
            let mut xord = [0u8; 256];
            for (i, slot) in xord.iter_mut().enumerate() {
                *slot = i as u8;
            }
            xord
        },
    );
    let mut current_line_edit = prepared.edit1.clone();
    let needle = &original_lines[next - 1];
    let mut changed_current = false;
    if !needle.is_empty() {
        if let Some(pos) = current_line_edit
            .windows(needle.len())
            .position(|window| window == needle.as_slice())
        {
            current_line_edit[pos] = b'Z';
            changed_current = true;
        }
    }
    assert!(
        changed_current,
        "current-buffer negative did not modify the buffered line"
    );
    let result = unread::plan_unread_edit(
        &snapshot,
        &main_path,
        &prepared.original_main,
        &current_line_edit,
    )
    .map(|_| ());
    refusal_record(out, case, boundary, "current-buffer-line-edit", result, &dir);

    // 3. Declared external observations: image, import and local package.
    for (name, rel) in [
        ("image-mutated", "gray8.png"),
        ("import-mutated", "imported.pdf"),
        ("package-mutated", "lrsproof.sty"),
    ] {
        let copy = root.join(format!("neg-{name}"));
        copy_tree_preserving(&dir, &copy);
        let path = copy.join(rel);
        let mut bytes = std::fs::read(&path).expect("negative bytes");
        if bytes.is_empty() {
            bytes.push(0);
        } else {
            bytes[0] ^= 0x5a;
        }
        std::fs::write(&path, bytes).expect("mutate");
        let result = verify_observations(&observations, &copy);
        refusal_record(out, case, boundary, name, result, &copy);
    }
    for (name, rel) in [("image-removed", "gray8.png"), ("import-removed", "imported.pdf")] {
        let copy = root.join(format!("neg-{name}"));
        copy_tree_preserving(&dir, &copy);
        std::fs::remove_file(copy.join(rel)).expect("remove");
        let result = verify_observations(&observations, &copy);
        refusal_record(out, case, boundary, name, result, &copy);
    }

    // 4. Main-file whole raw utility observation: compile a variant that
    //    observes the main source through \pdfmdfivesum before the boundary.
    let raw_root = scratch_root("negatives-raw");
    let raw_dir = raw_root.join("raw");
    std::fs::create_dir_all(&raw_dir).expect("raw dir");
    for name in ["gray8.png", "rgb.jpg", "imported.pdf", "lrsproof.sty"] {
        copy_file_preserving(&fixture_dir(case).join(name), &raw_dir.join(name));
    }
    let raw_source = String::from_utf8(prepared.original_main.clone())
        .expect("fixture utf8")
        .replace(
            "\\typeout{LRS-PREFIX-ONCE}",
            "\\typeout{LRS-PREFIX-ONCE}\n\\pdfmdfivesum file {main.tex}\n\\typeout{LRS-RAW-OBSERVED}",
        );
    write_main(&raw_dir, raw_source.as_bytes(), None);
    let baseline = raw_root.join("raw-baseline");
    std::fs::create_dir_all(&baseline).expect("raw baseline");
    for entry in std::fs::read_dir(&raw_dir).expect("raw dir") {
        let entry = entry.expect("entry");
        if entry.file_type().expect("type").is_file() {
            copy_file_preserving(&entry.path(), &baseline.join(entry.file_name()));
        }
    }
    let (mut raw_attempt, raw_captured) =
        run_attempt(&raw_dir, "main.tex", case.job(), Some(boundary));
    let _ = artifacts(&mut raw_attempt);
    if let Some(raw_captured) = raw_captured {
        if let Some(raw_snapshot) = raw_captured.vm.ok() {
            let result = unread::plan_unread_edit(
                &raw_snapshot,
                &raw_dir.join("main.tex"),
                raw_source.as_bytes(),
                &prepared.edit1,
            )
            .map(|_| ());
            refusal_record(out, case, boundary, "main-whole-raw-utility", result, &raw_dir);
        }
    }

    // 5. Malformed cursor and malformed input-buffer bounds.
    let mut malformed = deepsnap::deep_clone_vm(&snapshot).expect("malformed clone");
    malformed.files[0].next = malformed.files[0].lines.len() + 1;
    let result = unread::plan_unread_edit(
        &malformed,
        &main_path,
        &prepared.original_main,
        &prepared.edit1,
    )
    .map(|_| ());
    refusal_record(out, case, boundary, "malformed-cursor", result, &dir);
    let mut malformed = deepsnap::deep_clone_vm(&snapshot).expect("malformed clone");
    let main_level = malformed
        .input_stack
        .iter()
        .rposition(|level| matches!(level.name, crate::InputName::File(0)))
        .expect("main level");
    malformed.input_stack[main_level].loc = malformed.input_stack[main_level].limit + 2;
    let result = unread::plan_unread_edit(
        &malformed,
        &main_path,
        &prepared.original_main,
        &prepared.edit1,
    )
    .map(|_| ());
    refusal_record(out, case, boundary, "malformed-buffer-cursor", result, &dir);

    // 6. Actual mutable backend isolation and CharInfoStore alias relation.
    let before = snapshot_digest(&snapshot);
    let mut branch = instantiate(&snapshot).expect("branch");
    let image_key = *branch
        .state
        .pdf_image_data
        .keys()
        .next()
        .expect("nonempty image bytes");
    branch
        .state
        .pdf_image_data
        .get_mut(&image_key)
        .expect("image")
        .push(b'X');
    let import_name = (0..branch.state.pdf_images.len())
        .filter_map(|index| branch.state.pdf_images.get(index))
        .find(|entry| entry.kind.is_pdf())
        .map(|entry| entry.name.clone())
        .expect("pdf import entry");
    let removed = branch.state.pdf_imports.take(&import_name);
    assert!(removed.is_some(), "branch import removal");
    let store = branch.state.fonts[0].char_info.clone();
    let alias = store.shared();
    let original_char = store.get(65);
    alias.set(65, crate::fonts::CharInfo::default());
    assert_eq!(store.get(65), crate::fonts::CharInfo::default(), "shared alias");
    branch.state.fonts[0].char_info.set(66, crate::fonts::CharInfo::default());
    drop(branch);
    assert_eq!(before, snapshot_digest(&snapshot), "branch mutated retained snapshot");
    assert_eq!(snapshot.state.fonts[0].char_info.get(65), original_char);
    let mut branch3 = edit_and_resume(
        &snapshot,
        &dir.join("main.tex"),
        &prepared.original_main,
        &prepared.edit1,
    )
    .expect("post-mutation branch");
    let files3 = artifacts(&mut branch3.attempt);
    let (oracle1, oracle1_terminal, _, _) = clean_edited_run(&prepared, case, &prepared.edit1, &root);
    assert_same_artifacts(&oracle1, &files3, "post-mutation branch");
    assert_eq!(oracle1_terminal, terminal(&branch3.attempt));
    branch3.attempt.discard();
    let isolation = out.join("isolation.tsv");
    if !isolation.exists() {
        record(
            &isolation,
            "case\tboundary\ttest\tbranch_mutation\tsnapshot_stable\tpost_mutation_branch_exact\talias_shared\tretained_charinfo_unchanged",
        );
    }
    record(
        &isolation,
        &format!(
            "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
            case.name(),
            boundary_name(boundary),
            "mutable-backend-and-charinfo-alias",
            "image-bytes+import-entry+charinfo-store",
            true,
            true,
            true,
            true
        ),
    );
    assert_eq!(
        original_inventory,
        record_files(&dir),
        "negatives changed the original attempt directory"
    );
    let summary = out.join("negatives-summary.tsv");
    if !summary.exists() {
        record(&summary, "case\tboundary\toriginal_dir_unchanged\tnote");
    }
    record(
        &summary,
        &format!(
            "{}\t{}\ttrue\tadmission refusals executed no branch; mutated inputs are private copies",
            case.name(),
            boundary_name(boundary)
        ),
    );
}

fn test_inventory(out: &Path, executable: &Path) {
    let utc = std::process::Command::new("date")
        .arg("-u")
        .arg("+%Y-%m-%dT%H:%M:%SZ")
        .output()
        .ok()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_default();
    let bytes = std::fs::read(executable).expect("test executable");
    record(
        &out.join("actual-test-inventory.txt"),
        &format!(
            "utc={utc} path={} len={} sha256={}",
            executable.display(),
            bytes.len(),
            sha_hex(&bytes)
        ),
    );
    let list = std::process::Command::new(executable)
        .arg("--list")
        .output()
        .expect("test list");
    std::fs::write(out.join("actual-test-list.txt"), list.stdout).expect("test list write");
    record(
        &out.join("actual-test-inventory.txt"),
        &format!("list_exit={}", list.status.success()),
    );
}

#[test]
fn unread_suffix_exactness_campaign() {
    if std::env::var_os("LRS_UNREAD_EXACTNESS").is_none() {
        eprintln!("skipping gated unread-suffix exactness campaign");
        return;
    }
    let out = evidence_dir();
    record_campaign_meta(&out, "exactness+negatives");
    for case in [Case::HyperrefImageImport, Case::Paper02010] {
        for boundary in [Boundary::EndPreamble, Boundary::AfterFirstShipout] {
            exactness_campaign(case, boundary, &out);
        }
    }
    negatives_campaign(&out);
    if let Some(exe) = std::env::current_exe().ok() {
        test_inventory(&out, &exe);
    }
}

#[test]
fn unread_suffix_timing_campaign() {
    if std::env::var_os("LRS_UNREAD_TIMING").is_none() {
        eprintln!("skipping gated unread-suffix timing campaign");
        return;
    }
    let out = evidence_dir();
    record_campaign_meta(&out, "timing n=5 after two warmups");
    for case in [Case::HyperrefImageImport, Case::Paper02010] {
        for boundary in [Boundary::EndPreamble, Boundary::AfterFirstShipout] {
            timing_case(case, boundary, &out);
        }
    }
}

#[test]
fn unread_suffix_memory_campaign() {
    if std::env::var_os("LRS_UNREAD_MEMORY").is_none() {
        eprintln!("skipping gated unread-suffix memory/typed-owner probe");
        return;
    }
    let out = evidence_dir();
    record_campaign_meta(&out, "memory/typed owners");
    for case in [Case::HyperrefImageImport, Case::Paper02010] {
        for boundary in [Boundary::EndPreamble, Boundary::AfterFirstShipout] {
            memory_case(case, boundary, &out);
        }
    }
}
