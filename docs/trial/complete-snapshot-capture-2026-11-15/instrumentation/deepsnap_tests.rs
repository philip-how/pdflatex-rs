//! TEMPORARY research probe tests.  Compiled only in test builds and gated by
//! environment variables so the ordinary suite neither runs nor needs the
//! retained format/corpus.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use super::*;
use crate::deepsnap::{self, Boundary};

static NEXT_DIR: AtomicU64 = AtomicU64::new(0);

fn test_dir(tag: &str) -> PathBuf {
    let n = NEXT_DIR.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("lrs-{tag}-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("test dir");
    dir
}

const AUX_SUFFIXES: &[&str] = &[
    ".aux", ".bbl", ".bcf", ".idx", ".ind", ".lof", ".lot", ".nav", ".out", ".snm", ".toc",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Case {
    Plain,
    Hyperref,
    Paper02010,
}

impl Case {
    fn name(self) -> &'static str {
        match self {
            Case::Plain => "plain-article",
            Case::Hyperref => "hyperref-second-pass",
            Case::Paper02010 => "arxiv-2401.02010",
        }
    }

    fn from_env(value: &str) -> Option<Case> {
        match value {
            "plain" => Some(Case::Plain),
            "hyperref" => Some(Case::Hyperref),
            "02010" => Some(Case::Paper02010),
            _ => None,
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

fn home() -> PathBuf {
    PathBuf::from(std::env::var_os("HOME").expect("HOME"))
}

fn prepared_case_dir(case: Case) -> PathBuf {
    let dir = test_dir(&format!("deepsnap-{}", case.name()));
    match case {
        Case::Plain => {
            // An existing (empty) main aux makes the genuine begin-document
            // `\@input{\jobname.aux}` happen, as in the reviewed E1 marker.
            // The plain case deliberately has no cross-reference advancement;
            // hyperref supplies the nontrivial aux/out case.
            std::fs::write(dir.join("plain.aux"), "").expect("plain aux seed");
            std::fs::write(
                dir.join("plain.tex"),
                "\\documentclass{article}\n\
                 \\begin{document}\n\
                 \\section{One}\n\
                 Plain first page with a short paragraph and \\textbf{bold} text.\n\
                 \\newpage\n\
                 \\section{Two}\n\
                 Second page survives the first-shipout boundary.\n\
                 \\end{document}\n",
            )
            .expect("plain source");
        }
        Case::Hyperref => {
            let fixtures = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../../docs/trial/hyperref-suffix-edit-contract-2026-11-15/fixture");
            std::fs::copy(fixtures.join("article-original.tex"), dir.join("original.tex"))
                .expect("original");
            std::fs::copy(fixtures.join("article-edited.tex"), dir.join("edited.tex"))
                .expect("edited");
        }
        Case::Paper02010 => {
            let corpus = home()
                .join(".cache/latex-rs-build-tmp/corpus-current-108-readiness-2026-11-13/cases");
            let seeds = home().join(".cache/latex-rs-incremental-foundation-2026-11-15/seed");
            let prepared = corpus.join("arxiv-2401.02010/prepared");
            let seed = seeds.join("arxiv-2401.02010");
            assert!(prepared.is_dir(), "missing prepared 02010 tree");
            assert!(seed.is_dir(), "missing retained 02010 seed");
            copy_tree(&prepared, &dir);
            for entry in std::fs::read_dir(&seed).expect("seed") {
                let entry = entry.expect("seed entry");
                if !entry.file_type().expect("type").is_file() {
                    continue;
                }
                let name = entry.file_name();
                let keep = Path::new(&name)
                    .extension()
                    .and_then(|ext| ext.to_str())
                    .map(|ext| AUX_SUFFIXES.contains(&format!(".{ext}").as_str()))
                    .unwrap_or(false);
                if keep {
                    std::fs::copy(entry.path(), dir.join(name)).expect("seed copy");
                }
            }
        }
    }
    dir
}

/// Prepare the case and, for hyperref, produce genuine pass-1 aux/out.
fn prepare(case: Case) -> (PathBuf, Session, String, String) {
    let dir = prepared_case_dir(case);
    let format = PathBuf::from(
        "/home/philip/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt",
    );
    let session = Session::new(&format, &dir, fixed_profile()).expect("session");
    match case {
        Case::Plain => (dir, session, "plain.tex".into(), "plain".into()),
        Case::Paper02010 => (dir, session, "main.tex".into(), "main".into()),
        Case::Hyperref => {
            let mut attempt = session
                .start(CompileRequest {
                    source: SourceInput::Disk {
                        path: "original.tex".into(),
                    },
                    job_name: Some("article".into()),
                })
                .expect("pass1 start");
            attempt.run();
            assert!(!attempt.status().exit_failure, "hyperref pass 1 failed");
            attempt.commit().expect("pass1 commit");
            let aux = std::fs::read(dir.join("article.aux")).expect("pass1 aux");
            let out = std::fs::read(dir.join("article.out")).expect("pass1 out");
            assert!(!aux.is_empty() && !out.is_empty(), "pass1 aux/out must be nonempty");
            (dir, session, "edited.tex".into(), "article".into())
        }
    }
}

fn start(session: &Session, source: &str, job: &str) -> CompileAttempt {
    session
        .start(CompileRequest {
            source: SourceInput::Disk {
                path: source.to_string(),
            },
            job_name: Some(job.to_string()),
        })
        .expect("start attempt")
}

fn artifacts(attempt: &mut CompileAttempt) -> Vec<(String, Vec<u8>)> {    attempt
        .vm
        .host
        .attempt
        .as_mut()
        .expect("session attempt host")
        .layer
        .artifact_bytes()
}

fn snapshot_boundary_summary(vm: &Vm) -> String {
    vm.host
        .attempt
        .as_ref()
        .expect("session host")
        .layer
        .boundary_summary()
}

fn snapshot_terminal_bytes(vm: &Vm) -> usize {
    vm.host
        .attempt
        .as_ref()
        .expect("session host")
        .terminal
        .len()
}

fn attempt_terminal(attempt: &CompileAttempt) -> Vec<u8> {
    attempt.terminal_bytes().unwrap_or_default().to_vec()
}

fn require_capture(attempt: &CompileAttempt, boundary: Boundary) -> deepsnap::Captured {    match deepsnap::take() {
        Some(captured) => captured,
        None => panic!(
            "no capture at {}: job={:?} pages={} input={:?} files={:?}",
            boundary_name(boundary),
            attempt.vm.job_name,
            attempt.vm.total_pages,
            attempt
                .vm
                .input_stack
                .iter()
                .map(|level| format!("{:?}", level.name))
                .collect::<Vec<_>>(),
            attempt
                .vm
                .files
                .iter()
                .map(|file| format!("{} / {} {}/{}", file.name, file.display, file.next, file.lines.len()))
                .collect::<Vec<_>>()
        ),
    }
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
    baseline: &[(String, Vec<u8>)],
    branch: &[(String, Vec<u8>)],
    context: &str,
) {
    assert_eq!(
        baseline.iter().map(|(n, _)| n).collect::<Vec<_>>(),
        branch.iter().map(|(n, _)| n).collect::<Vec<_>>(),
        "artifact name set changed: {context}"
    );
    for ((name, a), (_, b)) in baseline.iter().zip(branch) {
        if a != b {
            let at = a.iter().zip(b).position(|(x, y)| x != y);
            panic!(
                "{context}: {name} differs (baseline {} bytes, branch {} bytes, first diff {at:?})",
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
        files.iter().any(|(name, bytes)| name.ends_with(".aux") && !bytes.is_empty()),
        "{context}: empty aux"
    );
}

struct Resumed {
    attempt: CompileAttempt,
    instantiate_ms: f64,
    continuation_ms: f64,
}

fn resume(snapshot: &Vm, source: &str) -> Resumed {
    let start = Instant::now();
    let vm = deepsnap::deep_clone_vm(snapshot).expect("instantiate snapshot");
    let instantiate_ms = start.elapsed().as_secs_f64() * 1000.0;
    let mut attempt = CompileAttempt {
        vm,
        source_arg: source.to_string(),
        prepared: Instant::now(),
        setup: Duration::ZERO,
        run_time: None,
        status: AttemptStatus::default(),
    };
    let continuation = Instant::now();
    // The capture is taken after the loop's token-fetch/reswitch step, so
    // `cur_tok`/`cur_cmd`/`cur_chr`/`cur_cs` already hold the next token.
    // Resuming at the loop top must dispatch that pending token instead of
    // fetching a second one.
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
        continuation_ms,
    }
}

fn pdf_summary(bytes: &[u8]) -> String {
    let Ok(doc) = lopdf::Document::load_mem(bytes) else {
        return "unparseable".into();
    };
    let pages = doc.get_pages().len();
    let mut outlines = 0usize;
    let mut annots = 0usize;
    let mut fonts = 0usize;
    let catalog = doc.catalog().ok();
    if let Some(catalog) = catalog {
        if let Ok(lopdf::Object::Reference(id)) = catalog.get(b"Outlines") {
            let mut next = Some(*id);
            let mut guard = 0;
            while let Some(id) = next {
                guard += 1;
                if guard > 512 {
                    break;
                }
                let Ok(dict) = doc.get_dictionary(id) else {
                    break;
                };
                outlines += 1;
                next = match dict.get(b"Next") {
                    Ok(lopdf::Object::Reference(next)) => Some(*next),
                    _ => None,
                };
            }
        }
    }
    for (_, page_id) in doc.get_pages() {
        let Ok(page) = doc.get_dictionary(page_id) else {
            continue;
        };
        if let Ok(lopdf::Object::Array(array)) = page.get(b"Annots") {
            annots += array.len();
        }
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
        "pages={pages};outlines={outlines};annots={annots};fonts={fonts}"
    )
}

fn record(path: &Path, line: &str) {
    use std::io::Write;
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .expect("evidence file");
    file.write_all(line.as_bytes()).expect("write evidence");
    file.write_all(b"\n").expect("newline");
}

fn timing_campaign() {
    let out = PathBuf::from(
        std::env::var_os("LRS_DEEPSNAP_OUT").expect("LRS_DEEPSNAP_OUT evidence dir"),
    );
    std::fs::create_dir_all(&out).expect("evidence dir");
    let tsv = out.join("timing.tsv");
    let commit_tsv = out.join("commit.tsv");
    let meta = out.join("campaign-meta.txt");
    record(
        &commit_tsv,
        "case\tboundary\tprior_unchanged\tpublished_exact\tcommitted_log\tcommitted_pdf\tdigest",
    );
    record(
        &meta,
        &format!(
            "pid={} utc={} rust={} profile=release case=all boundaries=2 reps=5 warmups=2",
            std::process::id(),
            std::process::Command::new("date")
                .arg("-u")
                .arg("+%Y-%m-%dT%H:%M:%SZ")
                .output()
                .ok()
                .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
                .unwrap_or_default(),
            option_env!("CARGO_PKG_VERSION").unwrap_or("")
        ),
    );
    record(
        &tsv,
        "case\tboundary\trep\tcapture_ms\tinstantiate_ms\tcontinuation_ms\trss_before_kb\trss_after_kb\thwm_after_kb\tartifacts\tdigest\texact_a\texact_b\tfingerprint_stable\tpdf_summary\tboundary_stats\tpages_at_boundary\tobject_slots\tterminal_at_boundary\tterminal_bytes\taux_bytes\tout_bytes",
    );
    for case in [Case::Plain, Case::Hyperref, Case::Paper02010] {
        let (dir, session, source, job) = prepare(case);
        for boundary in [Boundary::EndPreamble, Boundary::AfterFirstShipout] {
            for rep in 0..7 {
                let mut attempt = start(&session, &source, &job);
                deepsnap::begin(boundary);
                attempt.run();
                let captured = require_capture(&attempt, boundary);
                let snapshot = captured.vm.expect("complete typed capture");
                let boundary_stats = snapshot_boundary_summary(&snapshot);
                let pages_at_boundary = snapshot
                    .pdf_doc
                    .as_ref()
                    .map_or(0, |doc| doc.page_count());
                let object_slots = snapshot.state.pdf_objects.slot_count();
                let terminal_at_boundary = snapshot_terminal_bytes(&snapshot);
                let baseline = artifacts(&mut attempt);
                let baseline_terminal = attempt_terminal(&attempt);
                assert_healthy(&baseline, &format!("{} {}", case.name(), boundary_name(boundary)));
                if rep < 2 {
                    attempt.discard();
                    continue;
                }
                let fp_before = deepsnap::fingerprint(&snapshot);
                let mut branch_a = resume(&snapshot, &source);
                let a = artifacts(&mut branch_a.attempt);
                assert_same_artifacts(&baseline, &a, "branch A");
                assert_healthy(&a, "branch A");
                assert_eq!(
                    baseline_terminal,
                    attempt_terminal(&branch_a.attempt),
                    "branch A terminal bytes"
                );
                let fp_after_a = deepsnap::fingerprint(&snapshot);
                assert_eq!(fp_before, fp_after_a, "branch A changed retained snapshot");
                let mut mutated = deepsnap::deep_clone_vm(&snapshot).expect("mutation clone");
                mutated.assign_int_reg(0, 424_242, true);
                mutated.state.job_name.push_str("-mutated");
                drop(mutated);
                let fp_after_mutation = deepsnap::fingerprint(&snapshot);
                assert_eq!(
                    fp_before, fp_after_mutation,
                    "mutating one branch changed retained snapshot"
                );
                let mut branch_b = resume(&snapshot, &source);
                let b = artifacts(&mut branch_b.attempt);
                assert_same_artifacts(&baseline, &b, "branch B");
                assert_healthy(&b, "branch B");
                assert_eq!(
                    baseline_terminal,
                    attempt_terminal(&branch_b.attempt),
                    "branch B terminal bytes"
                );
                let terminal_bytes = baseline_terminal.len();
                let aux_bytes = baseline
                    .iter()
                    .find(|(name, _)| name.ends_with(".aux"))
                    .map_or(0, |(_, bytes)| bytes.len());
                let out_bytes = baseline
                    .iter()
                    .find(|(name, _)| name.ends_with(".out"))
                    .map_or(0, |(_, bytes)| bytes.len());
                let pdf = baseline
                    .iter()
                    .find(|(name, _)| name.ends_with(".pdf"))
                    .map(|(_, bytes)| bytes.as_slice())
                    .expect("pdf");
                let summary = pdf_summary(pdf);
                record(
                    &tsv,
                    &format!(
                        "{}\t{}\t{}\t{:.3}\t{:.3}\t{:.3}\t{}\t{}\t{}\t{}\t{}\ttrue\ttrue\ttrue\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
                        case.name(),
                        boundary_name(boundary),
                        rep,
                        captured.capture_ms,
                        branch_a.instantiate_ms,
                        branch_a.continuation_ms,
                        captured.rss_before_kb,
                        captured.rss_after_kb,
                        captured.hwm_after_kb,
                        baseline.len(),
                        artifact_digest(&baseline),
                        summary,
                        boundary_stats,
                        pages_at_boundary,
                        object_slots,
                        terminal_at_boundary,
                        terminal_bytes,
                        aux_bytes,
                        out_bytes
                    ),
                );
                branch_a.attempt.discard();
                branch_b.attempt.discard();
                attempt.discard();
            }
            // One additional branch is committed and compared byte-for-byte
            // with the uncommitted baseline and the prior pass-1 artifacts.
            let before = snapshot_outputs(&dir);
            let mut attempt = start(&session, &source, &job);
            deepsnap::begin(boundary);
            attempt.run();
            let captured = require_capture(&attempt, boundary);
            let snapshot = captured.vm.expect("complete typed capture");
            let baseline = artifacts(&mut attempt);
            let prior = snapshot_outputs(&dir);
            assert_eq!(before, prior, "uncommitted attempts changed prior artifacts");
            let mut branch = resume(&snapshot, &source);
            let branch_bytes = artifacts(&mut branch.attempt);
            assert_same_artifacts(&baseline, &branch_bytes, "commit branch");
            let layer = branch
                .attempt
                .vm
                .host
                .attempt
                .as_ref()
                .expect("host")
                .layer
                .clone();
            let committed = layer.commit().expect("commit branch clone");
            assert!(committed.log.is_some() && committed.pdf.is_some());
            let mut published = Vec::new();
            for entry in std::fs::read_dir(&dir).expect("published dir") {
                let entry = entry.expect("entry");
                if !entry.file_type().expect("type").is_file() {
                    continue;
                }
                let name = entry.file_name().to_string_lossy().into_owned();
                if baseline.iter().any(|(artifact, _)| artifact == &name) {
                    published.push((
                        name,
                        std::fs::read(entry.path()).expect("published bytes"),
                    ));
                }
            }
            published.sort_by(|a, b| a.0.cmp(&b.0));
            assert_same_artifacts(&baseline, &published, "published branch");
            record(
                &commit_tsv,
                &format!(
                    "{}\t{}\ttrue\ttrue\t{}\t{}\t{}",
                    case.name(),
                    boundary_name(boundary),
                    committed.log.as_ref().map_or(0, |file| file.bytes),
                    committed.pdf.as_ref().map_or(0, |file| file.bytes),
                    artifact_digest(&baseline)
                ),
            );
            branch.attempt.discard();
            attempt.discard();
        }
    }
}

fn memory_probe() {
    let out = PathBuf::from(
        std::env::var_os("LRS_DEEPSNAP_OUT").expect("LRS_DEEPSNAP_OUT evidence dir"),
    );
    std::fs::create_dir_all(&out).expect("evidence dir");
    let tsv = out.join("memory.tsv");
    record(
        &tsv,
        "case\tboundary\trun\tphase\tsnapshots\tms\trss_kb\thwm_kb",
    );
    let case = Case::from_env(
        &std::env::var("LRS_DEEPSNAP_MEMORY_CASE").expect("LRS_DEEPSNAP_MEMORY_CASE"),
    )
    .expect("known case");
    let boundary = match std::env::var("LRS_DEEPSNAP_MEMORY_BOUNDARY")
        .expect("LRS_DEEPSNAP_MEMORY_BOUNDARY")
        .as_str()
    {
        "end-preamble" => Boundary::EndPreamble,
        "after-first-shipout" => Boundary::AfterFirstShipout,
        other => panic!("unknown boundary {other}"),
    };
    let run = std::env::var("LRS_DEEPSNAP_MEMORY_RUN").unwrap_or_else(|_| "0".into());
    let (_dir, session, source, job) = prepare(case);
    let mut attempt = start(&session, &source, &job);
    deepsnap::begin(boundary);
    attempt.run();
    let captured = require_capture(&attempt, boundary);
    let snapshot = captured.vm.expect("complete typed capture");
    let (rss_snapshot, hwm_snapshot) = deepsnap::rss_kb();
    record(
        &tsv,
        &format!(
            "{}\t{}\t{}\tcapture-boundary\t1\t{:.3}\t{}\t{}",
            case.name(),
            boundary_name(boundary),
            run,
            captured.capture_ms,
            captured.rss_before_kb,
            captured.hwm_after_kb
        ),
    );
    record(
        &tsv,
        &format!(
            "{}\t{}\t{}\tcapture-boundary-after\t1\t0\t{}\t{}",
            case.name(),
            boundary_name(boundary),
            run,
            captured.rss_after_kb,
            captured.hwm_after_kb
        ),
    );
    record(
        &tsv,
        &format!(
            "{}\t{}\t{}\tcapture-after-run\t1\t0\t{}\t{}",
            case.name(),
            boundary_name(boundary),
            run,
            rss_snapshot,
            hwm_snapshot
        ),
    );
    let mut _baseline = artifacts(&mut attempt);
    drop(attempt);
    let (rss_after_drop, hwm_after_drop) = deepsnap::rss_kb();
    record(
        &tsv,
        &format!(
            "{}\t{}\t{}\tafter-baseline-drop\t1\t0\t{}\t{}",
            case.name(),
            boundary_name(boundary),
            run,
            rss_after_drop,
            hwm_after_drop
        ),
    );
    let mut retained: Vec<Vm> = Vec::new();
    for target in [1usize, 2, 3, 4, 5, 8] {
        while retained.len() < target {
            let start = Instant::now();
            retained.push(deepsnap::deep_clone_vm(&snapshot).expect("retained clone"));
            let ms = start.elapsed().as_secs_f64() * 1000.0;
            let (rss, hwm) = deepsnap::rss_kb();
            record(
                &tsv,
                &format!(
                    "{}\t{}\t{}\textra-snapshot\t{}\t{:.3}\t{}\t{}",
                    case.name(),
                    boundary_name(boundary),
                    run,
                    retained.len(),
                    ms,
                    rss,
                    hwm
                ),
            );
        }
        let (rss, hwm) = deepsnap::rss_kb();
        record(
            &tsv,
            &format!(
                "{}\t{}\t{}\tretained-total\t{}\t0\t{}\t{}",
                case.name(),
                boundary_name(boundary),
                run,
                retained.len(),
                rss,
                hwm
            ),
        );
    }
}

fn owner_cost_campaign() {
    let out = PathBuf::from(
        std::env::var_os("LRS_DEEPSNAP_OUT").expect("LRS_DEEPSNAP_OUT evidence dir"),
    );
    std::fs::create_dir_all(&out).expect("evidence dir");
    let tsv = out.join("owner-costs.tsv");
    record(
        &tsv,
        "case\tboundary\tphase\trep\tgroup\tms",
    );
    for case in [Case::Hyperref, Case::Paper02010] {
        let (_dir, session, source, job) = prepare(case);
        let mut attempt = start(&session, &source, &job);
        deepsnap::begin(Boundary::AfterFirstShipout);
        attempt.run();
        let captured = require_capture(&attempt, Boundary::AfterFirstShipout);
        let snapshot = captured.vm.expect("complete typed capture");
        for sample in 0u32..7 {
            let phase = if sample < 2 { "warmup" } else { "measured" };
            let rep = sample.saturating_sub(2).to_string();
            for (group, ms) in deepsnap::owner_clone_sample(&snapshot) {
                record(
                    &tsv,
                    &format!(
                        "{}\t{}\t{}\t{}\t{}\t{:.3}",
                        case.name(),
                        boundary_name(Boundary::AfterFirstShipout),
                        phase,
                        rep,
                        group,
                        ms
                    ),
                );
            }
            let start = Instant::now();
            let total = deepsnap::deep_clone_vm(&snapshot).expect("total clone");
            let total_ms = start.elapsed().as_secs_f64() * 1000.0;
            drop(total);
            record(
                &tsv,
                &format!(
                    "{}\t{}\t{}\t{}\tTOTAL\t{:.3}",
                    case.name(),
                    boundary_name(Boundary::AfterFirstShipout),
                    phase,
                    rep,
                    total_ms
                ),
            );
        }
        attempt.discard();
    }
}

fn snapshot_outputs(dir: &Path) -> Vec<(String, Vec<u8>)> {
    let mut out = Vec::new();
    for entry in std::fs::read_dir(dir).expect("read dir") {
        let entry = entry.expect("entry");
        if entry.file_type().expect("type").is_file() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.ends_with(".tex") {
                continue;
            }
            out.push((name, std::fs::read(entry.path()).expect("file")));
        }
    }
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}

#[test]
fn deepsnap_timing_and_exactness() {
    if std::env::var_os("LRS_DEEPSNAP_TIMING").is_none() {
        eprintln!("skipping gated complete-snapshot timing campaign");
        return;
    }
    timing_campaign();
}

#[test]
fn deepsnap_memory() {
    if std::env::var_os("LRS_DEEPSNAP_MEMORY_CASE").is_none() {
        eprintln!("skipping gated complete-snapshot memory probe");
        return;
    }
    memory_probe();
}

#[test]
fn deepsnap_owner_costs() {
    if std::env::var_os("LRS_DEEPSNAP_OWNER_COSTS").is_none() {
        eprintln!("skipping gated complete-snapshot owner-cost probe");
        return;
    }
    owner_cost_campaign();
}
