//! Focused correctness, owner-continuation, fail-closed refusal, and paired
//! release performance tests for paused-owner one-page preview export.

use std::collections::BTreeMap;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::time::Instant;

use super::snapshot::{
    deep_clone_vm, RunUntil, SessionSnapshot, ShippedPageTarget, SnapshotBoundary,
};
use super::snapshot_tests::{
    copy_tree_preserving, format_path, record_files, scratch, terminal, verify_inventory,
};
use super::*;
use crate::eqtb::{
    PDF_COMPRESS_LEVEL_CODE, PDF_DRAFTMODE_CODE, PDF_MINOR_VERSION_CODE, PDF_OUTPUT_CODE,
};
use crate::pdf::font::FontCache;
use crate::pdf::{baseline_export_one_page_preview_bytes, ObjectStore, PdfObjId, PdfObjectKind};

const EMBEDDED_SOURCE: &str = "\\documentclass{article}\n\
\\pdfcompresslevel=0\n\
\\pdfobjcompresslevel=0\n\
\\font\\ec=ecrm1000 at 10pt\n\
\\begin{document}\n\
\\ec Embedded page two.\n\
\\end{document}\n";

pub(super) const ARTICLE_SOURCE: &str = "\\documentclass{article}\n\
\\pdfcompresslevel=0\n\
\\pdfobjcompresslevel=0\n\
\\pdfgentounicode=1\n\
\\pdfglyphtounicode{A}{0041}\n\
\\pdfglyphtounicode{B}{0042}\n\
\\pdfglyphtounicode{a}{0061}\n\
\\font\\ec=ecrm1000 at 10pt\n\
\\begin{document}\n\
\\section{Page one}\\label{sec:one}\n\
\\ec Page one text A B a.\n\
\\newpage\n\
\\section{Selected page two}\n\
\\ec Selected page two text A B a. Ref \\ref{sec:one}.\n\
\\par\\medskip\n\
\\pdfximage width 3cm height 2cm {loom.png}\\pdfrefximage\\pdflastximage\n\
\\par\n\
\\pdfximage width 4cm height 2cm {embedded.pdf}\\pdfrefximage\\pdflastximage\n\
\\newpage\n\
\\section{Page three}\n\
\\ec Page three text. No preview.\n\
\\end{document}\n";

pub(super) const ORIGINAL_MARKER: &str = "Selected page two text A B a.";
pub(super) const EDITED_MARKERS: [&str; 9] = [
    "Selected page two EDITED1 text A B a.",
    "Selected page two EDITED2 text A B a.",
    "Selected page two EDITED3 text A B a.",
    "Selected page two EDITED4 text A B a.",
    "Selected page two EDITED5 text A B a.",
    "Selected page two EDITED6 text A B a.",
    "Selected page two EDITED7 text A B a.",
    "Selected page two EDITED8 text A B a.",
    "Selected page two EDITED9 text A B a.",
];

pub(super) const EXPECTED_PAIR1_PREVIEW_SHA256: &str =
    "45af5f69f0553e0d34826a3cd2b0d15bf84d1a02a55706f73fa118b8ae1e3106";
pub(super) const PDFTOPPM: &str = "/usr/bin/pdftoppm";

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("workspace root")
        .to_path_buf()
}

pub(super) fn require_format() -> Option<PathBuf> {
    if pdflatex_rs_kpse::default_selfdir().is_none() {
        eprintln!("skipping preview test: TeX selfdir missing");
        return None;
    }
    let path = format_path();
    if path.is_none() {
        eprintln!("skipping preview test: genuine format missing");
    }
    path
}

pub(super) fn hex_sha256(bytes: &[u8]) -> String {
    let digest = crate::checkpoint::sha256(bytes);
    let mut out = String::with_capacity(64);
    for byte in digest {
        use std::fmt::Write as _;
        let _ = write!(out, "{byte:02x}");
    }
    out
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

fn continuity_profile() -> SessionProfile {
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

pub(super) fn disk_request() -> CompileRequest {
    CompileRequest {
        source: SourceInput::Disk {
            path: "main.tex".to_string(),
        },
        job_name: Some("main".to_string()),
    }
}

pub(super) fn build_article_template(format: &Path, root: &Path) -> PathBuf {
    let embedded_dir = root.join("embedded");
    std::fs::create_dir_all(&embedded_dir).expect("embedded dir");
    std::fs::write(embedded_dir.join("embedded.tex"), EMBEDDED_SOURCE).expect("embedded tex");
    let embedded_session =
        Session::new(format, &embedded_dir, plain_profile()).expect("embedded session");
    let mut embedded_attempt = embedded_session
        .start(CompileRequest {
            source: SourceInput::Disk {
                path: "embedded.tex".to_string(),
            },
            job_name: Some("embedded".to_string()),
        })
        .expect("embedded attempt");
    let status = embedded_attempt.try_run().expect("embedded run");
    assert!(!status.exit_failure && status.pages == 1);
    let committed = embedded_attempt.commit().expect("embedded commit");
    let embedded_pdf = committed.files.pdf.expect("embedded pdf").path;

    let template = root.join("warm-template");
    std::fs::create_dir_all(&template).expect("template dir");
    std::fs::write(template.join("main.tex"), ARTICLE_SOURCE).expect("article tex");
    let loom = repo_root().join("legacy/examples/assets/loom.png");
    assert!(loom.is_file(), "missing loom.png at {}", loom.display());
    std::fs::copy(&loom, template.join("loom.png")).expect("copy loom.png");
    std::fs::copy(&embedded_pdf, template.join("embedded.pdf")).expect("copy embedded.pdf");

    // Two declared warm passes to settle aux cleanly.
    let session = Session::new(format, &template, plain_profile()).expect("warm session");
    let mut prev_aux: Option<Vec<u8>> = None;
    for pass in 1..=2 {
        let mut attempt = session.start(disk_request()).expect("warm attempt");
        let status = attempt.try_run().expect("warm run");
        assert!(!status.exit_failure, "warm pass {pass} failed");
        assert_eq!(status.pages, 3, "warm pass {pass} pages");
        attempt.commit().expect("warm commit");
        let aux = std::fs::read(template.join("main.aux")).expect("warm aux");
        if let Some(prev) = &prev_aux {
            assert_eq!(prev, &aux, "warm aux did not stabilize");
        }
        prev_aux = Some(aux);
    }
    let _ = std::fs::remove_file(template.join("main.pdf"));
    let _ = std::fs::remove_file(template.join("main.log"));
    template
}

pub(super) struct CleanOracle {
    pub(super) status: AttemptStatus,
    pub(super) terminal: Vec<u8>,
    pub(super) published: BTreeMap<String, Vec<u8>>,
    pub(super) pdf_bytes: Vec<u8>,
}

pub(super) fn run_clean_oracle(format: &Path, template_or_live_dir: &Path, root: &Path, tag: &str) -> CleanOracle {
    let dir = root.join(format!("oracle-{tag}"));
    copy_tree_preserving(template_or_live_dir, &dir);
    let session = Session::new(format, &dir, plain_profile()).expect("oracle session");
    let mut attempt = session.start(disk_request()).expect("oracle attempt");
    let status = attempt.try_run().expect("oracle run");
    let term = terminal(&attempt);
    let committed = attempt.commit().expect("oracle commit");
    let mut published = BTreeMap::new();
    for file in committed.files.published() {
        let name = file
            .path
            .file_name()
            .expect("oracle filename")
            .to_string_lossy()
            .into_owned();
        let bytes = std::fs::read(&file.path).expect("read oracle file");
        published.insert(name, bytes);
    }
    let pdf_bytes = published.get("main.pdf").expect("oracle main.pdf").clone();
    CleanOracle {
        status,
        terminal: term,
        published,
        pdf_bytes,
    }
}

pub(super) fn assert_committed_matches_oracle(
    committed: &CommittedAttempt,
    candidate_terminal: &[u8],
    oracle: &CleanOracle,
    label: &str,
) {
    assert_eq!(committed.status, oracle.status, "{label}: status mismatch");
    assert_eq!(
        candidate_terminal,
        oracle.terminal.as_slice(),
        "{label}: terminal mismatch"
    );
    let mut candidate_files = BTreeMap::new();
    for file in committed.files.published() {
        let name = file
            .path
            .file_name()
            .expect("candidate filename")
            .to_string_lossy()
            .into_owned();
        let bytes = std::fs::read(&file.path).expect("read candidate file");
        candidate_files.insert(name, bytes);
    }
    assert_eq!(
        candidate_files.keys().collect::<Vec<_>>(),
        oracle.published.keys().collect::<Vec<_>>(),
        "{label}: published file name union mismatch"
    );
    for (name, expected) in &oracle.published {
        assert_eq!(
            candidate_files.get(name).expect("candidate file"),
            expected,
            "{label}: durable bytes mismatch for {name}"
        );
    }
}

pub(super) struct WarmContinuityChain {
    pub(super) run_dir: PathBuf,
    pub(super) session: Session,
    pub(super) capture: SessionSnapshot,
    pub(super) capture_id: Arc<()>,
}

pub(super) fn start_warm_continuity_chain(
    format: &Path,
    template: &Path,
    root: &Path,
    name: &str,
) -> WarmContinuityChain {
    let run_dir = root.join(name);
    copy_tree_preserving(template, &run_dir);
    let session = Session::new(format, &run_dir, continuity_profile()).expect("continuity session");
    let mut p0 = session.start(disk_request()).expect("p0 attempt");
    match p0
        .try_run_until(SnapshotBoundary::EndPreamble)
        .expect("p0 pause")
    {
        RunUntil::Paused(status) => assert_eq!(status.pages, 0),
        RunUntil::Finished(status) => panic!("p0 finished before EndPreamble: {status:?}"),
    }
    let capture = p0.snapshot().expect("capture EndPreamble checkpoint");
    let capture_id = Arc::clone(&capture.capture_id);
    let p0_status = p0.try_continue().expect("p0 continue");
    assert!(!p0_status.exit_failure && p0_status.pages == 3);
    let p0_commit = p0.commit().expect("p0 commit");
    assert_eq!(p0_commit.continuity_head, Some(1));
    WarmContinuityChain {
        run_dir,
        session,
        capture,
        capture_id,
    }
}

fn baseline_staged_deep_clone_preview(attempt: &mut CompileAttempt) -> Result<Vec<u8>, String> {
    let staged = attempt
        .snapshot_staged_replacement()
        .map_err(|e| format!("staged capture failed: {e}"))?;
    let mut export_clone = deep_clone_vm(staged.captured_vm())?;
    let bytes = baseline_export_one_page_preview_bytes(&mut export_clone)?;
    drop(export_clone);
    drop(staged);
    Ok(bytes)
}

fn baseline_ordinary_snapshot_preview(attempt: &mut CompileAttempt) -> Result<Vec<u8>, String> {
    let snap = attempt
        .snapshot()
        .map_err(|e| format!("ordinary snapshot failed: {e}"))?;
    let mut export_clone = deep_clone_vm(snap.captured_vm())?;
    let bytes = baseline_export_one_page_preview_bytes(&mut export_clone)?;
    drop(export_clone);
    drop(snap);
    Ok(bytes)
}

fn parse_p6_rgba(ppm: &[u8]) -> Result<(u32, u32, Vec<u8>), String> {
    let mut i = 0usize;
    if !ppm.starts_with(b"P6") {
        return Err("not a P6 PPM stream".into());
    }
    i += 2;
    let skip_ws_and_comments = |data: &[u8], pos: &mut usize| {
        while *pos < data.len() {
            match data[*pos] {
                b' ' | b'\t' | b'\r' | b'\n' => *pos += 1,
                b'#' => {
                    while *pos < data.len() && data[*pos] != b'\n' {
                        *pos += 1;
                    }
                }
                _ => break,
            }
        }
    };
    let read_u32 = |data: &[u8], pos: &mut usize| -> Result<u32, String> {
        skip_ws_and_comments(data, pos);
        let start = *pos;
        while *pos < data.len() && data[*pos].is_ascii_digit() {
            *pos += 1;
        }
        if *pos == start {
            return Err("missing P6 integer".into());
        }
        std::str::from_utf8(&data[start..*pos])
            .map_err(|e| e.to_string())?
            .parse::<u32>()
            .map_err(|e| e.to_string())
    };
    let width = read_u32(ppm, &mut i)?;
    let height = read_u32(ppm, &mut i)?;
    let maxval = read_u32(ppm, &mut i)?;
    if maxval != 255 {
        return Err(format!("unexpected P6 maxval {maxval}"));
    }
    if i >= ppm.len() || !matches!(ppm[i], b' ' | b'\t' | b'\r' | b'\n') {
        return Err("missing single whitespace separator before P6 payload".into());
    }
    i += 1;
    let pixels = (width as usize)
        .checked_mul(height as usize)
        .ok_or("pixel count overflow")?;
    let expected_rgb = pixels.checked_mul(3).ok_or("rgb len overflow")?;
    let payload = &ppm[i..];
    if payload.len() != expected_rgb {
        return Err(format!(
            "P6 payload len {} != expected {}",
            payload.len(),
            expected_rgb
        ));
    }
    let mut rgba = Vec::with_capacity(pixels * 4);
    for chunk in payload.chunks_exact(3) {
        rgba.extend_from_slice(&[chunk[0], chunk[1], chunk[2], 255]);
    }
    Ok((width, height, rgba))
}

pub(super) fn render_preview_pdf_p6_rgba(pdf_path: &Path) -> (u32, u32, Vec<u8>) {
    let output = Command::new(PDFTOPPM)
        .args(["-r", "150", "-f", "1", "-l", "1", "-singlefile"])
        .arg(pdf_path)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .expect("spawn pdftoppm");
    assert!(
        output.status.success(),
        "pdftoppm failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    parse_p6_rgba(&output.stdout).expect("parse P6 RGBA")
}

pub(super) fn write_preview_file_synced(path: &Path, bytes: &[u8]) {
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .expect("create preview file");
    file.write_all(bytes).expect("write preview file");
    file.sync_all().expect("sync preview file");
}

pub(super) fn median_u128(values: &[u128]) -> u128 {
    let mut sorted = values.to_vec();
    sorted.sort_unstable();
    let mid = sorted.len() / 2;
    if sorted.len() % 2 == 1 {
        sorted[mid]
    } else {
        (sorted[mid - 1] + sorted[mid]) / 2
    }
}

#[test]
fn font_cache_and_object_store_partial_clones_isolate_owner() {
    let mut objects = ObjectStore::new();
    let page = objects.reserve(PdfObjectKind::Page);
    let pages = objects.reserve(PdfObjectKind::Pages);
    let dest = objects.get_or_create_named_dest(b"sec:one".to_vec());
    objects.put_level(page, b"<< /Type /Page >>".to_vec(), 1);
    assert_eq!(objects.dest_names().len(), 1);

    let mut preview_objects = objects.clone_for_preview_finalization();
    assert!(
        preview_objects.dest_names().is_empty(),
        "preview object store must omit named destinations"
    );
    assert_eq!(
        preview_objects.object_body(page).as_deref(),
        Some(b"<< /Type /Page >>".as_slice())
    );
    assert!(!preview_objects.object_used(pages));
    assert!(!preview_objects.object_used(dest));

    // Mutate only the preview copy.
    preview_objects.put_level(pages, b"<< /Type /Pages /Count 1 >>".to_vec(), 1);
    let extra = preview_objects.add(PdfObjectKind::Other, b"<< /Type /Catalog >>".to_vec());
    assert!(preview_objects.object_used(extra));

    // Live owner stays completely untouched.
    assert!(!objects.object_used(pages));
    assert!(objects.object_body(pages).is_none());
    assert_eq!(objects.slot_count(), 3);
    assert_eq!(objects.dest_names().len(), 1);

    let cache = FontCache::default();
    let preview_cache = cache.clone_for_finalization();
    assert!(cache.is_pristine());
    assert!(preview_cache.is_pristine());
}

#[test]
fn paused_owner_preview_matches_baseline_bytes_and_owner_commits_exact_oracle() {
    let Some(format) = require_format() else {
        return;
    };
    let root = scratch("preview-direct-exact");
    let template = build_article_template(&format, &root);
    let chain = start_warm_continuity_chain(&format, &template, &root, "run");

    let edited_source = ARTICLE_SOURCE.replace(ORIGINAL_MARKER, EDITED_MARKERS[0]);
    std::fs::write(chain.run_dir.join("main.tex"), &edited_source).expect("write edit1");
    let oracle = run_clean_oracle(&format, &chain.run_dir, &root, "edit1");

    chain
        .session
        .request_source_revision(&disk_request())
        .expect("request edit1");
    let admission = chain
        .capture
        .admit_main_suffix_edit(&chain.session, EditedInput::Disk)
        .expect("admit edit1");
    assert!(Arc::ptr_eq(&admission.snapshot_id, &chain.capture_id));
    let mut owner = chain
        .capture
        .instantiate_edited(admission)
        .expect("instantiate edit1");
    match owner
        .try_continue_until(ShippedPageTarget::new(2).expect("target 2"))
        .expect("pause at page 2")
    {
        RunUntil::Paused(status) => assert_eq!(status.pages, 2),
        RunUntil::Finished(status) => panic!("finished early: {status:?}"),
    }

    // Record owner and disk state before preview export.
    let pre_snap = owner.snapshot_staged_replacement().expect("pre staged");
    let pre_fp = pre_snap.fingerprint();
    let pre_journal_len = owner.journal().events().len();
    let pre_status = owner.status();
    let pre_files = record_files(&chain.run_dir);
    let pre_counters = (
        chain.session.continuity_head(),
        chain.session.continuity_request_epoch(),
        chain.session.continuity_generation(),
    );
    assert_eq!(pre_counters, (Some(1), Some(2), Some(0)));

    // Direct paused-owner preview export (twice, verifying determinism & non-mutation).
    let preview1 = owner
        .export_last_shipped_page_preview()
        .expect("direct preview 1");
    let preview2 = owner
        .export_last_shipped_page_preview()
        .expect("direct preview 2");
    assert_eq!(preview1, preview2, "direct preview must be deterministic");
    assert_eq!(preview1.page_number, 2);
    assert_eq!(preview1.continuity_request_epoch, Some(2));
    assert_eq!(preview1.continuity_head, Some(1));
    assert_eq!(preview1.continuity_generation, Some(0));

    // Exact byte equality with the proven staged-capture + deep-clone baseline
    // and with the retained historical pair-1 preview SHA-256.
    let baseline_bytes =
        baseline_staged_deep_clone_preview(&mut owner).expect("baseline preview export");
    assert_eq!(
        preview1.bytes, baseline_bytes,
        "direct paused-owner preview bytes must match baseline exporter bit-for-bit"
    );
    assert_eq!(
        hex_sha256(&preview1.bytes),
        EXPECTED_PAIR1_PREVIEW_SHA256,
        "pair-1 preview PDF SHA-256 should match historical accepted baseline"
    );

    // Owner, continuity counters, journal, and disk files must remain completely untouched.
    assert_eq!(owner.phase(), AttemptPhase::Paused);
    assert_eq!(owner.status(), pre_status);
    assert_eq!(owner.journal().events().len(), pre_journal_len);
    assert_eq!(
        (
            chain.session.continuity_head(),
            chain.session.continuity_request_epoch(),
            chain.session.continuity_generation(),
        ),
        pre_counters,
        "preview export must never stage, promote, or publish"
    );
    verify_inventory(&pre_files, &chain.run_dir, "disk untouched by preview");
    let post_snap = owner.snapshot_staged_replacement().expect("post staged");
    assert_eq!(post_snap.fingerprint(), pre_fp, "owner VM state mutated");

    // Continue and commit the SAME owner and compare against independent clean oracle.
    let final_status = owner.try_continue().expect("continue after preview");
    assert!(!final_status.exit_failure && final_status.pages == 3);
    let cand_terminal = terminal(&owner);
    let committed = owner.commit().expect("commit after preview");
    assert_eq!(committed.continuity_head, Some(2));
    assert!(committed.continuity_seal.is_some());
    assert_eq!(chain.session.continuity_head(), Some(2));
    assert_eq!(chain.session.continuity_generation(), Some(0));
    assert_committed_matches_oracle(&committed, &cand_terminal, &oracle, "edit1 after preview");

    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn paused_owner_preview_supports_ordinary_session_object_streams_and_multi_pages_nodes() {
    let Some(format) = require_format() else {
        return;
    };
    let root = scratch("preview-objstm-page7");
    let run_dir = root.join("run");
    std::fs::create_dir_all(&run_dir).expect("run dir");
    let mut source = String::from(
        "\\documentclass{article}\n\
         \\pdfminorversion=5\n\
         \\pdfobjcompresslevel=2\n\
         \\pdfcompresslevel=9\n\
         \\begin{document}\n",
    );
    for p in 1..=8 {
        source.push_str(&format!("Page {p} body text."));
        if p < 8 {
            source.push_str("\\newpage\n");
        }
    }
    source.push_str("\n\\end{document}\n");
    std::fs::write(run_dir.join("main.tex"), &source).expect("write 8-page source");
    let oracle = run_clean_oracle(&format, &run_dir, &root, "page8-clean");

    let session = Session::new(&format, &run_dir, plain_profile()).expect("plain session");
    let mut attempt = session.start(disk_request()).expect("attempt");
    match attempt
        .try_run_until(SnapshotBoundary::after_shipped_pages(7).expect("target 7"))
        .expect("pause at page 7")
    {
        RunUntil::Paused(status) => assert_eq!(status.pages, 7),
        RunUntil::Finished(status) => panic!("finished early: {status:?}"),
    }

    let preview = attempt
        .export_last_shipped_page_preview()
        .expect("direct preview page 7 with objstm");
    assert_eq!(preview.page_number, 7);
    assert_eq!(preview.continuity_request_epoch, None);
    assert_eq!(preview.continuity_head, None);
    assert_eq!(preview.continuity_generation, None);
    assert!(preview.bytes.starts_with(b"%PDF-1.5\n"));

    let exact = attempt
        .export_last_shipped_page_preview_exact()
        .expect("exact preview page 7 with objstm");
    let baseline =
        baseline_ordinary_snapshot_preview(&mut attempt).expect("baseline preview page 7");
    assert_eq!(
        exact.bytes, baseline,
        "exact objstm page-7 preview bytes must match baseline bit-for-bit"
    );
    assert!(
        Path::new(PDFTOPPM).is_file(),
        "pdftoppm missing at {PDFTOPPM}"
    );
    let preview_pdf = root.join("objstm-page7-preview.pdf");
    let baseline_pdf = root.join("objstm-page7-baseline.pdf");
    std::fs::write(&preview_pdf, &preview.bytes).expect("write page 7 preview pdf");
    std::fs::write(&baseline_pdf, &baseline).expect("write page 7 baseline pdf");
    assert_eq!(
        render_preview_pdf_p6_rgba(&preview_pdf),
        render_preview_pdf_p6_rgba(&baseline_pdf),
        "objstm page-7 reachable preview must render pixel-exact to baseline"
    );

    let status = attempt.try_continue().expect("continue to page 8");
    assert!(!status.exit_failure && status.pages == 8);
    let cand_terminal = terminal(&attempt);
    let committed = attempt.commit().expect("commit 8-page doc");
    assert_committed_matches_oracle(&committed, &cand_terminal, &oracle, "objstm 8-page");

    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn paused_owner_preview_skips_unreachable_prefix_fonts_and_falls_back_on_unsupported_shapes() {
    let Some(format) = require_format() else {
        return;
    };
    assert!(Path::new(PDFTOPPM).is_file(), "pdftoppm missing at {PDFTOPPM}");
    let root = scratch("preview-reachable-fast-path");
    let run_dir = root.join("run");
    std::fs::create_dir_all(&run_dir).expect("run dir");
    let source = "\\documentclass{article}\n\
\\pdfminorversion=5\n\
\\pdfobjcompresslevel=2\n\
\\pdfcompresslevel=9\n\
\\pdfgentounicode=1\n\
\\pdfglyphtounicode{A}{0041}\n\
\\font\\pbf=cmbx12 at 12pt\n\
\\font\\pit=cmti10 at 10pt\n\
\\font\\psy=cmsy10 at 10pt\n\
\\begin{document}\n\
\\immediate\\pdfobj{(UNREACHABLE_PREFIX_OBJ_SENTINEL)}\n\
{\\pbf Prefix Bold Title} {\\pit Prefix Italic Text} {\\psy \\char0\\char1\\char2}\n\
\\newpage\n\
Page two plain Roman text A 12345.\n\
\\newpage\n\
\\pdfpageresources{/LrsCustomPreviewRes 1}\n\
Page three with custom page resources.\n\
\\newpage\n\
\\pdfpageresources{}\n\
\\setbox0=\\hbox{Form XObject box}\\pdfxform0\n\
Page four with form: \\pdfrefxform\\pdflastxform.\n\
\\end{document}\n";
    std::fs::write(run_dir.join("main.tex"), source).expect("write multi-page source");
    let oracle = run_clean_oracle(&format, &run_dir, &root, "reachable-clean");

    let session = Session::new(&format, &run_dir, plain_profile()).expect("session");
    let mut attempt = session.start(disk_request()).expect("attempt");

    // Page 2: closed native-font-only page -> reachable fast path skips page-1
    // prefix objects, prefix-only fonts, and object streams while rendering pixel-exact.
    match attempt
        .try_run_until(SnapshotBoundary::after_shipped_pages(2).expect("target 2"))
        .expect("pause page 2")
    {
        RunUntil::Paused(status) => assert_eq!(status.pages, 2),
        RunUntil::Finished(status) => panic!("finished early at page 2: {status:?}"),
    }
    let pre_snap = attempt.snapshot().expect("pre page-2 snap");
    let pre_fp = pre_snap.fingerprint();
    let p2_fast = attempt
        .export_last_shipped_page_preview()
        .expect("page 2 fast preview");
    let p2_fast_repeat = attempt
        .export_last_shipped_page_preview()
        .expect("page 2 fast preview repeat");
    assert_eq!(p2_fast, p2_fast_repeat, "reachable preview must be deterministic");
    assert!(p2_fast.bytes.starts_with(b"%PDF-1.5\n"));

    let p2_exact = attempt
        .export_last_shipped_page_preview_exact()
        .expect("page 2 exact preview");
    assert!(
        p2_fast.bytes.len() < p2_exact.bytes.len(),
        "reachable preview ({} B) must be smaller than exact full-store preview ({} B)",
        p2_fast.bytes.len(),
        p2_exact.bytes.len()
    );
    let contains = |haystack: &[u8], needle: &[u8]| {
        haystack.windows(needle.len()).any(|w| w == needle)
    };
    assert!(
        !contains(&p2_fast.bytes, b"/Type /ObjStm"),
        "reachable fast path should emit conventional xref without /ObjStm"
    );
    assert!(
        contains(&p2_exact.bytes, b"/Type /ObjStm"),
        "exact path should retain /ObjStm for PDF 1.5 with objcompresslevel=2"
    );
    for forbidden in [
        b"CMBX12".as_slice(),
        b"CMTI10".as_slice(),
        b"CMSY10".as_slice(),
        b"UNREACHABLE_PREFIX_OBJ_SENTINEL".as_slice(),
    ] {
        assert!(
            !contains(&p2_fast.bytes, forbidden),
            "reachable fast path must not serialize unreachable prefix data {:?}",
            String::from_utf8_lossy(forbidden)
        );
    }
    assert!(
        contains(&p2_fast.bytes, b"CMR10"),
        "reachable fast path must keep page-2 font CMR10"
    );

    let p2_fast_pdf = root.join("p2-fast.pdf");
    let p2_exact_pdf = root.join("p2-exact.pdf");
    std::fs::write(&p2_fast_pdf, &p2_fast.bytes).expect("write p2 fast pdf");
    std::fs::write(&p2_exact_pdf, &p2_exact.bytes).expect("write p2 exact pdf");
    assert_eq!(
        render_preview_pdf_p6_rgba(&p2_fast_pdf),
        render_preview_pdf_p6_rgba(&p2_exact_pdf),
        "page 2 reachable preview must render pixel-exact to exact preview"
    );
    let post_snap = attempt.snapshot().expect("post page-2 snap");
    assert_eq!(
        post_snap.fingerprint(),
        pre_fp,
        "reachable preview must not mutate live owner"
    );

    // Page 3: custom \pdfpageresources -> falls back cleanly to exact preview path.
    match attempt
        .try_continue_until(ShippedPageTarget::new(3).unwrap())
        .expect("pause page 3")
    {
        RunUntil::Paused(status) => assert_eq!(status.pages, 3),
        RunUntil::Finished(status) => panic!("finished early at page 3: {status:?}"),
    }
    let p3_preview = attempt
        .export_last_shipped_page_preview()
        .expect("page 3 preview");
    let p3_exact = attempt
        .export_last_shipped_page_preview_exact()
        .expect("page 3 exact preview");
    assert_eq!(
        p3_preview.bytes, p3_exact.bytes,
        "page 3 with custom \\pdfpageresources must use exact fallback path"
    );

    // Page 4: Form XObject -> falls back cleanly to exact preview path.
    match attempt
        .try_continue_until(ShippedPageTarget::new(4).unwrap())
        .expect("pause page 4")
    {
        RunUntil::Paused(status) => assert_eq!(status.pages, 4),
        RunUntil::Finished(status) => panic!("finished early at page 4: {status:?}"),
    }
    let p4_preview = attempt
        .export_last_shipped_page_preview()
        .expect("page 4 preview");
    let p4_exact = attempt
        .export_last_shipped_page_preview_exact()
        .expect("page 4 exact preview");
    assert_eq!(
        p4_preview.bytes, p4_exact.bytes,
        "page 4 with Form XObject must use exact fallback path"
    );

    // Same owner continues and commits bit-for-bit identical to clean oracle.
    let final_status = attempt.try_continue().expect("continue after previews");
    assert!(!final_status.exit_failure && final_status.pages == 4);
    let cand_terminal = terminal(&attempt);
    let committed = attempt.commit().expect("commit 4-page doc");
    assert_committed_matches_oracle(&committed, &cand_terminal, &oracle, "reachable 4-page");

    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn paused_owner_preview_handles_alias_font_attrs_without_mutating_owner() {
    let Some(format) = require_format() else {
        return;
    };
    let root = scratch("preview-font-attr");
    let run_dir = root.join("run");
    std::fs::create_dir_all(&run_dir).expect("run dir");
    let source = "\\documentclass{article}\n\
\\pdfcompresslevel=0\n\
\\pdfobjcompresslevel=0\n\
\\font\\fa=cmr10 at 10pt\n\
\\font\\fb=cmr10 at 12pt\n\
\\pdffontattr\\fb{/PreviewAliasAttr (yes)}\n\
\\begin{document}\n\
{\\fa First} {\\fb Second}\\newpage\n\
Page two.\n\
\\end{document}\n";
    std::fs::write(run_dir.join("main.tex"), source).expect("write fontattr source");
    let oracle = run_clean_oracle(&format, &run_dir, &root, "fontattr-clean");

    let session = Session::new(&format, &run_dir, plain_profile()).expect("session");
    let mut attempt = session.start(disk_request()).expect("attempt");
    match attempt
        .try_run_until(SnapshotBoundary::AfterFirstShipout)
        .expect("pause page 1")
    {
        RunUntil::Paused(status) => assert_eq!(status.pages, 1),
        RunUntil::Finished(status) => panic!("finished early: {status:?}"),
    }

    let rep_id = crate::ids::FontId(
        attempt
            .vm()
            .pdf_doc
            .as_ref()
            .expect("pdf_doc")
            .canonical_font("cmr10")
            .expect("cmr10 canonical"),
    );
    assert!(
        attempt.vm().pdf_font_attrs.attr(rep_id).is_none(),
        "representative should not yet have merged attr before finalization"
    );

    let preview = attempt
        .export_last_shipped_page_preview()
        .expect("preview with alias font attr");
    assert!(
        preview
            .bytes
            .windows(b"/PreviewAliasAttr (yes)".len())
            .any(|w| w == b"/PreviewAliasAttr (yes)"),
        "preview PDF must include merged alias font attr"
    );
    assert!(
        attempt.vm().pdf_font_attrs.attr(rep_id).is_none(),
        "preview export must not mutate live owner's pdf_font_attrs"
    );

    let status = attempt.try_continue().expect("continue");
    assert!(!status.exit_failure && status.pages == 2);
    let cand_terminal = terminal(&attempt);
    let committed = attempt.commit().expect("commit");
    assert_committed_matches_oracle(&committed, &cand_terminal, &oracle, "fontattr");

    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn preview_refuses_non_paused_and_non_live_states() {
    let Some(format) = require_format() else {
        return;
    };
    let root = scratch("preview-non-paused");
    let run_dir = root.join("run");
    std::fs::create_dir_all(&run_dir).expect("run dir");
    std::fs::write(
        run_dir.join("main.tex"),
        "\\documentclass{article}\n\\begin{document}\nPage one.\\newpage\nPage two.\\end{document}\n",
    )
    .expect("write source");
    std::fs::write(run_dir.join("main.aux"), b"").expect("seed aux for EndPreamble");

    let session = Session::new(&format, &run_dir, plain_profile()).expect("session");
    let mut attempt = session.start(disk_request()).expect("attempt");

    // Prepared -> NotPaused
    assert_eq!(
        attempt.export_last_shipped_page_preview(),
        Err(PreviewExportError::NotPaused)
    );

    // Paused at EndPreamble (0 pages) -> NoCommittedPage
    match attempt
        .try_run_until(SnapshotBoundary::EndPreamble)
        .expect("pause EndPreamble")
    {
        RunUntil::Paused(status) => assert_eq!(status.pages, 0),
        RunUntil::Finished(_) => panic!("expected EndPreamble pause"),
    }
    assert_eq!(
        attempt.export_last_shipped_page_preview(),
        Err(PreviewExportError::NoCommittedPage)
    );

    // Pause after page 1, then test non-live VM flags and loaded-checkpoint guard.
    match attempt
        .try_continue_until(ShippedPageTarget::new(1).expect("target 1"))
        .expect("pause page 1")
    {
        RunUntil::Paused(status) => assert_eq!(status.pages, 1),
        RunUntil::Finished(_) => panic!("expected page 1 pause"),
    }

    attempt.vm_mut().done = true;
    assert!(matches!(
        attempt.export_last_shipped_page_preview(),
        Err(PreviewExportError::NotLive(_))
    ));
    attempt.vm_mut().done = false;

    attempt.vm_mut().fatal = true;
    assert!(matches!(
        attempt.export_last_shipped_page_preview(),
        Err(PreviewExportError::NotLive(_))
    ));
    attempt.vm_mut().fatal = false;

    attempt.vm_mut().pdf_aborted = true;
    assert!(matches!(
        attempt.export_last_shipped_page_preview(),
        Err(PreviewExportError::NotLive(_))
    ));
    attempt.vm_mut().pdf_aborted = false;

    attempt.vm_mut().loaded_checkpoint_tracking = crate::LoadedCheckpointTracking::Enabled;
    assert!(matches!(
        attempt.export_last_shipped_page_preview(),
        Err(PreviewExportError::Unsupported(_))
    ));
    attempt.vm_mut().loaded_checkpoint_tracking = crate::LoadedCheckpointTracking::Disabled;

    // Restoring flags succeeds, then finishing makes preview refuse with NotPaused.
    assert!(attempt.export_last_shipped_page_preview().is_ok());
    let _ = attempt.try_continue().expect("finish");
    assert_eq!(
        attempt.export_last_shipped_page_preview(),
        Err(PreviewExportError::NotPaused)
    );

    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn preview_refuses_stale_continuity_ticket_and_preserves_commit_guard() {
    let Some(format) = require_format() else {
        return;
    };
    let root = scratch("preview-stale-continuity");
    let template = build_article_template(&format, &root);
    let chain = start_warm_continuity_chain(&format, &template, &root, "run");

    let edited_source = ARTICLE_SOURCE.replace(ORIGINAL_MARKER, EDITED_MARKERS[0]);
    std::fs::write(chain.run_dir.join("main.tex"), &edited_source).expect("write edit1");
    chain
        .session
        .request_source_revision(&disk_request())
        .expect("request edit1");
    let admission = chain
        .capture
        .admit_main_suffix_edit(&chain.session, EditedInput::Disk)
        .expect("admit edit1");
    let mut owner = chain
        .capture
        .instantiate_edited(admission)
        .expect("instantiate edit1");
    match owner
        .try_continue_until(ShippedPageTarget::new(2).expect("target 2"))
        .expect("pause page 2")
    {
        RunUntil::Paused(status) => assert_eq!(status.pages, 2),
        RunUntil::Finished(_) => panic!("expected page 2 pause"),
    }

    // Current ticket succeeds.
    assert!(owner.export_last_shipped_page_preview().is_ok());

    // Case 1: Superseding source request invalidates preview AND existing commit guard.
    chain
        .session
        .request_source_revision(&disk_request())
        .expect("superseding request");
    assert!(matches!(
        owner.export_last_shipped_page_preview(),
        Err(PreviewExportError::Continuity(
            ContinuityError::StaleSourceRequest {
                expected: 3,
                actual: 2
            }
        ))
    ));
    let pre_commit_files = record_files(&chain.run_dir);
    let _ = owner.try_continue().expect("continue stale owner");
    assert!(
        matches!(owner.commit(), Err(CommitError::ContinuityNotReady { .. })),
        "existing stale commit guard must still refuse before durable writes"
    );
    verify_inventory(
        &pre_commit_files,
        &chain.run_dir,
        "stale commit guard wrote nothing",
    );

    // Case 2..4: Fresh owner on current epoch 3, then test stale generation, stale head, Unknown.
    let admission2 = chain
        .capture
        .admit_main_suffix_edit(&chain.session, EditedInput::Disk)
        .expect("admit edit1 epoch3");
    let mut owner2 = chain
        .capture
        .instantiate_edited(admission2)
        .expect("instantiate edit1 epoch3");
    match owner2
        .try_continue_until(ShippedPageTarget::new(2).expect("target 2"))
        .expect("pause page 2")
    {
        RunUntil::Paused(status) => assert_eq!(status.pages, 2),
        RunUntil::Finished(_) => panic!("expected page 2 pause"),
    }
    assert!(owner2.export_last_shipped_page_preview().is_ok());

    let continuity_handle = chain
        .session
        .continuity_owner()
        .expect("continuity handle")
        .clone();

    // Stale head
    continuity_handle.borrow_mut().set_head_for_test(9);
    assert!(matches!(
        owner2.export_last_shipped_page_preview(),
        Err(PreviewExportError::Continuity(
            ContinuityError::StalePublicationHead {
                expected: 9,
                actual: 1
            }
        ))
    ));
    continuity_handle.borrow_mut().set_head_for_test(1);

    // Stale generation
    continuity_handle
        .borrow_mut()
        .advance_generation_for_test(1)
        .expect("advance gen");
    assert!(matches!(
        owner2.export_last_shipped_page_preview(),
        Err(PreviewExportError::Continuity(
            ContinuityError::StaleGeneration {
                expected: 1,
                actual: 0
            }
        ))
    ));

    // Unknown owner
    continuity_handle
        .borrow_mut()
        .mark_unknown("injected unknown state");
    assert!(matches!(
        owner2.export_last_shipped_page_preview(),
        Err(PreviewExportError::Continuity(ContinuityError::Unknown(_)))
    ));

    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn preview_refuses_inherited_pages_attr_and_custom_catalog_semantics() {
    let Some(format) = require_format() else {
        return;
    };
    let cases = [
        ("pagesattr", "\\pdfpagesattr={/Rotate 90}\n"),
        ("catalog-ocg", "\\pdfcatalog{/OCProperties << /OCGs [] >>}\n"),
        ("catalog-output-intents", "\\pdfcatalog{/OutputIntents []}\n"),
        ("catalog-acroform", "\\pdfcatalog{/AcroForm 1 0 R}\n"),
        ("catalog-pagelabels", "\\pdfcatalog{/PageLabels << /Nums [0 << /S /D >>] >>}\n"),
        ("catalog-viewerprefs", "\\pdfcatalog{/ViewerPreferences << /HideToolbar true >>}\n"),
        ("catalog-custom-key", "\\pdfcatalog{/PageMode /UseOutlines /CustomKey 1}\n"),
        ("catalog-dup-pagemode", "\\pdfcatalog{/PageMode /UseNone /PageMode /UseOutlines}\n"),
        ("catalog-useoc", "\\pdfcatalog{/PageMode /UseOC}\n"),
        ("catalog-pages-collision", "\\pdfcatalog{/Pages 1 0 R}\n"),
        ("catalog-cs-token", "\\pdfcatalog{\\noexpand\\relax /PageMode /UseOutlines}\n"),
        ("names", "\\pdfnames{/EmbeddedFiles 1 0 R}\n"),
        ("trailer", "\\pdftrailer{/CustomKey (x)}\n"),
    ];
    for (tag, directive) in cases {
        let root = scratch(&format!("preview-sem-{tag}"));
        let run_dir = root.join("run");
        std::fs::create_dir_all(&run_dir).expect("run dir");
        let source = format!(
            "\\documentclass{{article}}\n\
             \\pdfcompresslevel=0\n\
             \\pdfobjcompresslevel=0\n\
             {directive}\
             \\begin{{document}}\n\
             Page one.\\newpage\n\
             Page two.\n\
             \\end{{document}}\n"
        );
        std::fs::write(run_dir.join("main.tex"), &source).expect("write source");
        let oracle = run_clean_oracle(&format, &run_dir, &root, tag);

        let session = Session::new(&format, &run_dir, plain_profile()).expect("session");
        let mut attempt = session.start(disk_request()).expect("attempt");
        match attempt
            .try_run_until(SnapshotBoundary::AfterFirstShipout)
            .expect("pause page 1")
        {
            RunUntil::Paused(status) => assert_eq!(status.pages, 1),
            RunUntil::Finished(_) => panic!("{tag}: expected page 1 pause"),
        }

        let err = attempt
            .export_last_shipped_page_preview()
            .expect_err(&format!("{tag}: must fail closed"));
        assert!(
            matches!(err, PreviewExportError::UnsupportedSemantics(_)),
            "{tag}: expected UnsupportedSemantics, got {err:?}"
        );

        // Refusal leaves owner untouched and exact on continuation & commit.
        let status = attempt.try_continue().expect("continue after refusal");
        assert!(!status.exit_failure && status.pages == 2);
        let cand_terminal = terminal(&attempt);
        let committed = attempt.commit().expect("commit after refusal");
        assert_committed_matches_oracle(&committed, &cand_terminal, &oracle, tag);

        let _ = std::fs::remove_dir_all(&root);
    }
}

#[test]
fn preview_allows_explicit_color_space_used_only_on_a_later_page() {
    let Some(format) = require_format() else {
        return;
    };
    let root = scratch("preview-later-image");
    std::fs::create_dir_all(&root).unwrap();
    std::fs::copy(
        repo_root().join("crates/pdflatex-rs/tests/pdf/assets/gray8.png"),
        root.join("gray8.png"),
    )
    .unwrap();
    std::fs::write(
        root.join("main.tex"),
        r"\documentclass{article}
\begin{document}
Plain page one.\newpage
\immediate\pdfobj{/DeviceGray}
\pdfximage colorspace \pdflastobj {gray8.png}
\leavevmode\pdfrefximage\pdflastximage
\end{document}",
    )
    .unwrap();
    let session = Session::new(&format, &root, plain_profile()).unwrap();
    let mut attempt = session.start(disk_request()).unwrap();
    assert!(matches!(
        attempt.try_run_until(SnapshotBoundary::AfterFirstShipout),
        Ok(RunUntil::Paused(_))
    ));
    attempt.export_last_shipped_page_preview().unwrap();
    let status = attempt.try_continue().unwrap();
    assert!(!status.exit_failure && status.pages == 2);
    assert!(attempt.completed_preview_semantics_error().is_none());
    attempt.discard();
}

#[test]
fn preview_refuses_image_color_space_written_on_later_page() {
    let Some(format) = require_format() else {
        return;
    };
    let root = scratch("preview-late-color-space");
    let run_dir = root.join("run");
    std::fs::create_dir_all(&run_dir).expect("run dir");
    std::fs::copy(
        repo_root().join("crates/pdflatex-rs/tests/pdf/assets/gray8.png"),
        run_dir.join("gray8.png"),
    )
    .expect("copy grayscale image");
    std::fs::write(
        run_dir.join("main.tex"),
        r"\documentclass{article}
\pdfcompresslevel=0
\pdfobjcompresslevel=0
\begin{document}
\pdfobj reserveobjnum
\edef\previewcolorspace{\the\pdflastobj}
\pdfobj useobjnum \previewcolorspace {[/Indexed /DeviceRGB 1 <FF00000000FF>]}
\pdfximage width 20pt height 20pt colorspace \previewcolorspace {gray8.png}
\leavevmode\pdfrefximage\pdflastximage
\newpage
\leavevmode\pdfrefobj\previewcolorspace Second page.
\end{document}
",
    )
    .expect("write source");
    let oracle = run_clean_oracle(&format, &run_dir, &root, "late-color-space");
    let session = Session::new(&format, &run_dir, plain_profile()).expect("session");
    let mut attempt = session.start(disk_request()).expect("attempt");
    assert!(matches!(
        attempt.try_run_until(SnapshotBoundary::AfterFirstShipout),
        Ok(RunUntil::Paused(status)) if status.pages == 1 && !status.exit_failure
    ));
    let image = attempt
        .vm
        .state
        .pdf_images
        .get(0)
        .expect("registered image");
    assert!(image.colorspace_ref > 0);
    assert!(
        !attempt
            .vm
            .state
            .pdf_objects
            .raw_is_written(image.colorspace_ref)
    );
    assert!(matches!(
        attempt.export_last_shipped_page_preview(),
        Err(PreviewExportError::UnsupportedSemantics(reason)) if reason.contains("color-space")
    ));
    let status = attempt.try_continue().expect("continue after refusal");
    assert!(!status.exit_failure && status.pages == 2);
    let cand_terminal = terminal(&attempt);
    let committed = attempt.commit().expect("commit after refusal");
    assert_committed_matches_oracle(&committed, &cand_terminal, &oracle, "late-color-space");
}

#[test]
fn preview_refuses_unsupported_output_modes_and_non_frozen_pages() {
    let Some(format) = require_format() else {
        return;
    };
    let root = scratch("preview-modes-nonfrozen");

    // 1. DVI mode (\pdfoutput=0) -> UnsupportedOutputMode
    let dvi_dir = root.join("dvi");
    std::fs::create_dir_all(&dvi_dir).expect("dvi dir");
    std::fs::write(
        dvi_dir.join("main.tex"),
        "\\documentclass{article}\n\\pdfoutput=0\n\\begin{document}\nPage one.\\newpage\nPage two.\\end{document}\n",
    )
    .expect("write dvi tex");
    std::fs::write(dvi_dir.join("main.aux"), b"").expect("seed dvi aux");
    let dvi_session = Session::new(&format, &dvi_dir, plain_profile()).expect("dvi session");
    let mut dvi_attempt = dvi_session.start(disk_request()).expect("dvi attempt");
    match dvi_attempt
        .try_run_until(SnapshotBoundary::EndPreamble)
        .expect("dvi pause")
    {
        RunUntil::Paused(status) => assert_eq!(status.pages, 0),
        RunUntil::Finished(_) => panic!("expected dvi EndPreamble pause"),
    }
    assert!(matches!(
        dvi_attempt.export_last_shipped_page_preview(),
        Err(PreviewExportError::UnsupportedOutputMode(_))
    ));

    // 2. Normal PDF paused at page 1: test mutated output mode / draft / version / compress /
    //    in-flight flags / begun-but-bodyless object / conflicting font attr.
    let pdf_dir = root.join("pdf");
    std::fs::create_dir_all(&pdf_dir).expect("pdf dir");
    std::fs::write(
        pdf_dir.join("main.tex"),
        "\\documentclass{article}\n\
         \\font\\fa=cmr10 at 10pt\n\
         \\font\\fb=cmr10 at 12pt\n\
         \\begin{document}\n\
         {\\fa One} {\\fb Two}\\newpage\n\
         Page two.\n\
         \\end{document}\n",
    )
    .expect("write pdf tex");
    let pdf_session = Session::new(&format, &pdf_dir, plain_profile()).expect("pdf session");
    let mut attempt = pdf_session.start(disk_request()).expect("pdf attempt");
    match attempt
        .try_run_until(SnapshotBoundary::AfterFirstShipout)
        .expect("pdf pause")
    {
        RunUntil::Paused(status) => assert_eq!(status.pages, 1),
        RunUntil::Finished(_) => panic!("expected pdf pause"),
    }
    assert!(attempt.export_last_shipped_page_preview().is_ok());

    // Mutated \pdfoutput (both 0 and changed positive mode)
    let orig_output = attempt.vm().eqtb.int_par(PDF_OUTPUT_CODE);
    attempt.vm_mut().assign_int_par(PDF_OUTPUT_CODE, 0, true);
    assert!(matches!(
        attempt.export_last_shipped_page_preview(),
        Err(PreviewExportError::UnsupportedOutputMode(_))
    ));
    attempt.vm_mut().assign_int_par(PDF_OUTPUT_CODE, 2, true);
    assert!(matches!(
        attempt.export_last_shipped_page_preview(),
        Err(PreviewExportError::UnsupportedOutputMode(_))
    ));
    attempt
        .vm_mut()
        .assign_int_par(PDF_OUTPUT_CODE, orig_output, true);

    // Non-zero \pdfdraftmode
    attempt.vm_mut().assign_int_par(PDF_DRAFTMODE_CODE, 1, true);
    assert!(matches!(
        attempt.export_last_shipped_page_preview(),
        Err(PreviewExportError::UnsupportedOutputMode(_))
    ));
    attempt.vm_mut().assign_int_par(PDF_DRAFTMODE_CODE, 0, true);

    // Mutated \pdfminorversion
    let orig_minor = attempt.vm().eqtb.int_par(PDF_MINOR_VERSION_CODE);
    attempt
        .vm_mut()
        .assign_int_par(PDF_MINOR_VERSION_CODE, orig_minor + 1, true);
    assert!(matches!(
        attempt.export_last_shipped_page_preview(),
        Err(PreviewExportError::UnsupportedOutputMode(_))
    ));
    attempt
        .vm_mut()
        .assign_int_par(PDF_MINOR_VERSION_CODE, orig_minor, true);

    // Out-of-range \pdfcompresslevel
    let orig_compress = attempt.vm().eqtb.int_par(PDF_COMPRESS_LEVEL_CODE);
    attempt
        .vm_mut()
        .assign_int_par(PDF_COMPRESS_LEVEL_CODE, 10, true);
    assert!(matches!(
        attempt.export_last_shipped_page_preview(),
        Err(PreviewExportError::UnsupportedOutputMode(_))
    ));
    attempt
        .vm_mut()
        .assign_int_par(PDF_COMPRESS_LEVEL_CODE, orig_compress, true);

    // In-flight form / pending object / page-count mismatch -> NonFrozenPage
    attempt.vm_mut().total_pages += 1;
    assert!(matches!(
        attempt.export_last_shipped_page_preview(),
        Err(PreviewExportError::NonFrozenPage(_))
    ));
    attempt.vm_mut().total_pages -= 1;

    attempt.vm_mut().pdf_pending_objects.push(1);
    assert!(matches!(
        attempt.export_last_shipped_page_preview(),
        Err(PreviewExportError::NonFrozenPage(_))
    ));
    attempt.vm_mut().pdf_pending_objects.clear();

    attempt.vm_mut().pdf_form_active.push(PdfObjId(1));
    assert!(matches!(
        attempt.export_last_shipped_page_preview(),
        Err(PreviewExportError::NonFrozenPage(_))
    ));
    attempt.vm_mut().pdf_form_active.clear();

    // Non-frozen page settings (shell initialized via \immediate\pdfobj before any page shipout).
    let unfrozen_dir = root.join("unfrozen");
    std::fs::create_dir_all(&unfrozen_dir).expect("unfrozen dir");
    std::fs::write(
        unfrozen_dir.join("main.tex"),
        "\\documentclass{article}\n\\immediate\\pdfobj{(hello)}\n\\begin{document}\nPage one.\\end{document}\n",
    )
    .expect("write unfrozen tex");
    std::fs::write(unfrozen_dir.join("main.aux"), b"").expect("seed unfrozen aux");
    let unfrozen_session =
        Session::new(&format, &unfrozen_dir, plain_profile()).expect("unfrozen session");
    let mut unfrozen_attempt = unfrozen_session
        .start(disk_request())
        .expect("unfrozen attempt");
    match unfrozen_attempt
        .try_run_until(SnapshotBoundary::EndPreamble)
        .expect("unfrozen pause")
    {
        RunUntil::Paused(status) => assert_eq!(status.pages, 0),
        RunUntil::Finished(_) => panic!("expected EndPreamble pause"),
    }
    assert!(unfrozen_attempt.vm().pdf_doc.is_some());
    assert!(
        !unfrozen_attempt
            .vm()
            .pdf_doc
            .as_ref()
            .unwrap()
            .page_settings_frozen()
    );
    assert!(matches!(
        unfrozen_attempt.export_last_shipped_page_preview(),
        Err(PreviewExportError::NonFrozenPage(_))
    ));

    // Conflicting \pdffontattr between canonical and alias -> UnsupportedSemantics
    let rep_id = crate::ids::FontId(
        attempt
            .vm()
            .pdf_doc
            .as_ref()
            .expect("pdf_doc")
            .canonical_font("cmr10")
            .expect("cmr10 canonical"),
    );
    let alias_id = (1..attempt.vm().fonts.len())
        .map(|i| crate::ids::FontId(i as u32))
        .find(|&id| {
            id != rep_id
                && attempt.vm().font(id).name == "cmr10"
                && attempt
                    .vm()
                    .font_expand
                    .get(id)
                    .is_some_and(|info| info.used)
        })
        .expect("cmr10 alias");
    attempt
        .vm_mut()
        .pdf_font_attrs
        .set_attr(rep_id, b"/Foo (a)".to_vec());
    attempt
        .vm_mut()
        .pdf_font_attrs
        .set_attr(alias_id, b"/Foo (b)".to_vec());
    assert!(matches!(
        attempt.export_last_shipped_page_preview(),
        Err(PreviewExportError::UnsupportedSemantics(_))
    ));
    attempt.vm_mut().pdf_font_attrs.reset();

    // Begun-but-bodyless used object -> Finalization error (fails closed!)
    let dangling = attempt
        .vm_mut()
        .state
        .pdf_objects
        .reserve(PdfObjectKind::Other);
    attempt.vm_mut().state.pdf_objects.begin_object(dangling, 0);
    assert!(matches!(
        attempt.export_last_shipped_page_preview(),
        Err(PreviewExportError::Finalization(_))
    ));

    let _ = std::fs::remove_dir_all(&root);
}

struct PairedArmResult {
    wall_ns: u128,
    prerender_ns: u128,
    export_mem_ns: u128,
    staged_capture_ns: u128,
    extra_clone_ns: u128,
    finalize_drop_ns: u128,
    file_sync_ns: u128,
    render_parse_ns: u128,
    preview_bytes: Vec<u8>,
    rgba: Vec<u8>,
    owner: CompileAttempt,
}

fn run_paired_arm(
    chain: &WarmContinuityChain,
    edited_source: &str,
    preview_pdf: &Path,
    use_direct: bool,
) -> PairedArmResult {
    let wall = Instant::now();
    std::fs::write(chain.run_dir.join("main.tex"), edited_source).expect("write edit");
    chain
        .session
        .request_source_revision(&disk_request())
        .expect("request edit");
    let admission = chain
        .capture
        .admit_main_suffix_edit(&chain.session, EditedInput::Disk)
        .expect("admit edit");
    let mut owner = chain
        .capture
        .instantiate_edited(admission)
        .expect("instantiate edit");
    match owner
        .try_continue_until(ShippedPageTarget::new(2).expect("target 2"))
        .expect("continue to page 2")
    {
        RunUntil::Paused(status) => assert_eq!(status.pages, 2),
        RunUntil::Finished(status) => panic!("finished early: {status:?}"),
    }

    let t_export_start = Instant::now();
    let (preview_bytes, staged_capture_ns, extra_clone_ns, finalize_drop_ns) = if use_direct {
        let preview = owner
            .export_last_shipped_page_preview()
            .expect("direct paused-owner preview");
        assert_eq!(preview.page_number, 2);
        let dt = t_export_start.elapsed().as_nanos();
        (preview.bytes, 0, 0, dt)
    } else {
        let staged = owner
            .snapshot_staged_replacement()
            .expect("baseline staged capture");
        let t_after_staged = Instant::now();
        let mut export_clone =
            deep_clone_vm(staged.captured_vm()).expect("baseline deep_clone_vm");
        let t_after_clone = Instant::now();
        let bytes =
            baseline_export_one_page_preview_bytes(&mut export_clone).expect("baseline finalize");
        drop(export_clone);
        drop(staged);
        let t_after_finalize = Instant::now();
        (
            bytes,
            t_after_staged.duration_since(t_export_start).as_nanos(),
            t_after_clone.duration_since(t_after_staged).as_nanos(),
            t_after_finalize.duration_since(t_after_clone).as_nanos(),
        )
    };
    let t_after_export_mem = Instant::now();
    let export_mem_ns = t_after_export_mem.duration_since(t_export_start).as_nanos();

    // Identical file write + fsync and identical P6 stdout render + RGBA decode in both arms.
    write_preview_file_synced(preview_pdf, &preview_bytes);
    let t_after_file_sync = Instant::now();
    let prerender_ns = t_after_file_sync.duration_since(wall).as_nanos();
    let file_sync_ns = t_after_file_sync
        .duration_since(t_after_export_mem)
        .as_nanos();

    let (width, height, rgba) = render_preview_pdf_p6_rgba(preview_pdf);
    let t_end = Instant::now();
    assert_eq!((width, height), (1241, 1754), "unexpected raster geometry");

    PairedArmResult {
        wall_ns: t_end.duration_since(wall).as_nanos(),
        prerender_ns,
        export_mem_ns,
        staged_capture_ns,
        extra_clone_ns,
        finalize_drop_ns,
        file_sync_ns,
        render_parse_ns: t_end.duration_since(t_after_file_sync).as_nanos(),
        preview_bytes,
        rgba,
        owner,
    }
}

/// Bounded paired release performance comparison on the accepted three-page
/// `article` fixture and nine live edits (`EDITED1`..`EDITED9`):
/// Arm A = proven baseline (`snapshot_staged_replacement` + `deep_clone_vm` + finalize)
/// Arm B = new direct paused-owner preview (`export_last_shipped_page_preview`)
/// Both arms perform identical preview file sync and identical `pdftoppm` P6 RGBA render.
#[test]
#[ignore]
fn paired_release_preview_export_vs_staged_deep_clone_perf() {
    let Some(format) = require_format() else {
        return;
    };
    assert!(
        Path::new(PDFTOPPM).is_file(),
        "pdftoppm missing at {PDFTOPPM}"
    );
    let root = scratch("preview-paired-perf");
    let template = build_article_template(&format, &root);
    let chain_a = start_warm_continuity_chain(&format, &template, &root, "run-a");
    let chain_b = start_warm_continuity_chain(&format, &template, &root, "run-b");
    let preview_dir = root.join("previews");
    std::fs::create_dir_all(&preview_dir).expect("previews dir");

    println!(
        "pair\tedit\trole\torder\t\
         a_export_mem_ms\tb_export_mem_ms\tmem_save_ms\t\
         a_staged_ms\ta_clone_ms\ta_fin_drop_ms\t\
         a_prerender_ms\tb_prerender_ms\tprerender_save_ms\t\
         a_wall_ms\tb_wall_ms\twall_save_ms\t\
         a_sync_ms\tb_sync_ms\ta_raster_ms\tb_raster_ms\t\
         pdf_eq\trgba_eq"
    );

    let mut a_mem_m = Vec::new();
    let mut b_mem_m = Vec::new();
    let mut mem_save_m = Vec::new();
    let mut a_pre_m = Vec::new();
    let mut b_pre_m = Vec::new();
    let mut pre_save_m = Vec::new();
    let mut a_wall_m = Vec::new();
    let mut b_wall_m = Vec::new();
    let mut wall_save_m = Vec::new();
    let mut a_staged_m = Vec::new();
    let mut a_clone_m = Vec::new();
    let mut a_findrop_m = Vec::new();

    for (idx, marker) in EDITED_MARKERS.iter().enumerate() {
        let pair = idx + 1;
        let measured = pair >= 3;
        let role = if measured { "measured" } else { "warmup" };
        let a_first = pair % 2 == 1;
        let order = if a_first { "A_then_B" } else { "B_then_A" };
        let edited_source = ARTICLE_SOURCE.replace(ORIGINAL_MARKER, marker);

        let pdf_a = preview_dir.join(format!("pair-{pair:02}-a.pdf"));
        let pdf_b = preview_dir.join(format!("pair-{pair:02}-b.pdf"));

        let (arm_a, arm_b) = if a_first {
            let a = run_paired_arm(&chain_a, &edited_source, &pdf_a, false);
            let b = run_paired_arm(&chain_b, &edited_source, &pdf_b, true);
            (a, b)
        } else {
            let b = run_paired_arm(&chain_b, &edited_source, &pdf_b, true);
            let a = run_paired_arm(&chain_a, &edited_source, &pdf_a, false);
            (a, b)
        };

        let pdf_eq = arm_a.preview_bytes == arm_b.preview_bytes;
        let rgba_eq = arm_a.rgba == arm_b.rgba;
        assert!(pdf_eq, "pair {pair}: preview PDF bytes diverged");
        assert!(rgba_eq, "pair {pair}: rendered RGBA pixels diverged");

        // Independent clean oracle and same-owner continuation + commit on BOTH arms.
        let oracle_a = run_clean_oracle(&format, &chain_a.run_dir, &root, &format!("p{pair}-a"));
        let oracle_b = run_clean_oracle(&format, &chain_b.run_dir, &root, &format!("p{pair}-b"));

        let mut owner_a = arm_a.owner;
        let status_a = owner_a.try_continue().expect("arm A continue");
        assert!(!status_a.exit_failure && status_a.pages == 3);
        let term_a = terminal(&owner_a);
        let commit_a = owner_a.commit().expect("arm A commit");
        assert_eq!(commit_a.continuity_head, Some((pair + 1) as u64));
        assert_committed_matches_oracle(&commit_a, &term_a, &oracle_a, &format!("pair {pair} A"));

        let mut owner_b = arm_b.owner;
        let status_b = owner_b.try_continue().expect("arm B continue");
        assert!(!status_b.exit_failure && status_b.pages == 3);
        let term_b = terminal(&owner_b);
        let commit_b = owner_b.commit().expect("arm B commit");
        assert_eq!(commit_b.continuity_head, Some((pair + 1) as u64));
        assert_committed_matches_oracle(&commit_b, &term_b, &oracle_b, &format!("pair {pair} B"));
        assert_eq!(oracle_a.pdf_bytes, oracle_b.pdf_bytes);

        let ms = |ns: u128| ns as f64 / 1_000_000.0;
        let mem_save = arm_a.export_mem_ns as i128 - arm_b.export_mem_ns as i128;
        let pre_save = arm_a.prerender_ns as i128 - arm_b.prerender_ns as i128;
        let wall_save = arm_a.wall_ns as i128 - arm_b.wall_ns as i128;

        println!(
            "{pair}\tEDITED{pair}\t{role}\t{order}\t\
             {:.3}\t{:.3}\t{:+.3}\t\
             {:.3}\t{:.3}\t{:.3}\t\
             {:.3}\t{:.3}\t{:+.3}\t\
             {:.3}\t{:.3}\t{:+.3}\t\
             {:.3}\t{:.3}\t{:.3}\t{:.3}\t\
             {pdf_eq}\t{rgba_eq}",
            ms(arm_a.export_mem_ns),
            ms(arm_b.export_mem_ns),
            mem_save as f64 / 1_000_000.0,
            ms(arm_a.staged_capture_ns),
            ms(arm_a.extra_clone_ns),
            ms(arm_a.finalize_drop_ns),
            ms(arm_a.prerender_ns),
            ms(arm_b.prerender_ns),
            pre_save as f64 / 1_000_000.0,
            ms(arm_a.wall_ns),
            ms(arm_b.wall_ns),
            wall_save as f64 / 1_000_000.0,
            ms(arm_a.file_sync_ns),
            ms(arm_b.file_sync_ns),
            ms(arm_a.render_parse_ns),
            ms(arm_b.render_parse_ns),
        );

        if measured {
            a_mem_m.push(arm_a.export_mem_ns);
            b_mem_m.push(arm_b.export_mem_ns);
            mem_save_m.push(mem_save);
            a_staged_m.push(arm_a.staged_capture_ns);
            a_clone_m.push(arm_a.extra_clone_ns);
            a_findrop_m.push(arm_a.finalize_drop_ns);
            a_pre_m.push(arm_a.prerender_ns);
            b_pre_m.push(arm_b.prerender_ns);
            pre_save_m.push(pre_save);
            a_wall_m.push(arm_a.wall_ns);
            b_wall_m.push(arm_b.wall_ns);
            wall_save_m.push(wall_save);
        }
    }

    let median_i128 = |values: &[i128]| -> i128 {
        let mut s = values.to_vec();
        s.sort_unstable();
        s[s.len() / 2]
    };
    let ms = |ns: u128| ns as f64 / 1_000_000.0;
    let msi = |ns: i128| ns as f64 / 1_000_000.0;
    println!(
        "SUMMARY (measured n=7): \
         export_mem A={:.3}ms B={:.3}ms paired_save={:+.3}ms ({:.2}x) [A breakdown: staged={:.3}ms clone={:.3}ms fin+drop={:.3}ms] | \
         prerender A={:.3}ms B={:.3}ms paired_save={:+.3}ms | \
         wall A={:.3}ms B={:.3}ms paired_save={:+.3}ms",
        ms(median_u128(&a_mem_m)),
        ms(median_u128(&b_mem_m)),
        msi(median_i128(&mem_save_m)),
        median_u128(&a_mem_m) as f64 / median_u128(&b_mem_m).max(1) as f64,
        ms(median_u128(&a_staged_m)),
        ms(median_u128(&a_clone_m)),
        ms(median_u128(&a_findrop_m)),
        ms(median_u128(&a_pre_m)),
        ms(median_u128(&b_pre_m)),
        msi(median_i128(&pre_save_m)),
        ms(median_u128(&a_wall_m)),
        ms(median_u128(&b_wall_m)),
        msi(median_i128(&wall_save_m)),
    );

    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn slanted_and_extended_type1_fonts_match_across_preview_full_and_resource_cache() {
    let Some(format) = require_format() else {
        return;
    };
    let root = scratch("preview-slant-extend");
    let source = "\\documentclass{article}\n\
\\pdfcompresslevel=0\n\
\\pdfobjcompresslevel=0\n\
\\usepackage{times}\n\
\\begin{document}\n\
Regular Times text and \\textsl{Slanted Times text}.\n\
\\newpage\n\
Second page \\textsl{Slanted again}.\n\
\\end{document}\n";
    std::fs::write(root.join("main.tex"), source).expect("main.tex");

    let session = Session::new(&format, &root, plain_profile()).expect("session");
    let mut attempt = session.start(disk_request()).expect("start attempt");
    match attempt
        .try_run_until(SnapshotBoundary::AfterFirstShipout)
        .expect("pause page 1")
    {
        RunUntil::Paused(status) => assert_eq!(status.pages, 1),
        RunUntil::Finished(_) => panic!("expected page 1 pause"),
    }

    let reachable = attempt
        .export_last_shipped_page_preview()
        .expect("reachable preview");
    let exact = attempt
        .export_last_shipped_page_preview_exact()
        .expect("exact preview");

    let finish = attempt.try_continue().expect("finish full");
    assert!(!finish.exit_failure && finish.pages == 2);
    let committed = attempt.commit().expect("commit full");
    let full_pdf_path = committed.files.pdf.expect("full pdf").path;
    let full_pdf = std::fs::read(&full_pdf_path).expect("full pdf");

    for (label, pdf) in [
        ("reachable preview", reachable.bytes.as_slice()),
        ("exact preview", exact.bytes.as_slice()),
        ("full pdf", full_pdf.as_slice()),
    ] {
        let text = String::from_utf8_lossy(pdf);
        assert!(
            text.contains("NimbusRomNo9L-Regu-Slant_167"),
            "{label} missing slanted NimbusRomNo9L-Regu-Slant_167"
        );
        assert!(
            text.contains("/FontMatrix [0.001 0 0.000167 0.001 0 0 ]"),
            "{label} missing slanted FontMatrix"
        );
        assert!(
            text.contains("/ItalicAngle -9.4809 def"),
            "{label} missing slanted Type 1 ItalicAngle"
        );
        assert!(
            text.contains("/ItalicAngle -9\n"),
            "{label} missing slanted FontDescriptor ItalicAngle"
        );
        assert!(
            text.contains("NimbusRomNo9L-Regu\n"),
            "{label} missing untransformed NimbusRomNo9L-Regu"
        );
        assert!(
            text.contains("/FontMatrix [0.001 0.0 0.0 0.001 0.0 0.0]"),
            "{label} missing untransformed FontMatrix"
        );
    }

    if Path::new(PDFTOPPM).is_file() {
        let reach_path = root.join("preview-reachable.pdf");
        let exact_path = root.join("preview-exact.pdf");
        std::fs::write(&reach_path, &reachable.bytes).expect("write reachable");
        std::fs::write(&exact_path, &exact.bytes).expect("write exact");
        let r_reach = render_preview_pdf_p6_rgba(&reach_path);
        let r_exact = render_preview_pdf_p6_rgba(&exact_path);
        let r_full = render_preview_pdf_p6_rgba(&full_pdf_path);
        assert_eq!(r_reach, r_exact, "reachable and exact preview rasters must match");
        assert_eq!(r_reach, r_full, "preview and full page 1 rasters must match");
    }

    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn pk_type3_font_matches_across_preview_full_and_observations() {
    let Some(format) = require_format() else {
        return;
    };
    let root = scratch("preview-pk-type3");
    let source = "\\documentclass{article}\n\
\\pdfcompresslevel=0\n\
\\pdfobjcompresslevel=0\n\
\\pdfdecimaldigits=4\n\
\\pdfpkresolution=600\n\
\\pdfmapline{-cmr10}\n\
\\begin{document}\n\
Page one PK text Agyp.\n\
\\newpage\n\
Page two PK text.\n\
\\end{document}\n";
    std::fs::write(root.join("main.tex"), source).expect("main.tex");

    let profile = SessionProfile {
        observation: ObservationPolicy::FieldSensitive,
        ..plain_profile()
    };
    let session = Session::new(&format, &root, profile).expect("session");
    let mut attempt = session.start(disk_request()).expect("start attempt");
    match attempt
        .try_run_until(SnapshotBoundary::AfterFirstShipout)
        .expect("pause page 1")
    {
        RunUntil::Paused(status) => assert_eq!(status.pages, 1),
        RunUntil::Finished(_) => panic!("expected page 1 pause"),
    }

    {
        let entries = attempt
            .observation_ledger()
            .expect("ledger")
            .entries();
        let pk_target_id = entries
            .iter()
            .find_map(|event| match event {
                super::observation::Observation::Lookup {
                    request,
                    format: pdflatex_rs_kpse::Format::Pk,
                    absence: false,
                    target: Some(target),
                    ..
                } if request == b"cmr10.600pk" => Some(target.id.clone()),
                _ => None,
            })
            .expect("PK lookup must be recorded in observation ledger");
        assert!(
            entries.iter().any(|event| matches!(
                event,
                super::observation::Observation::Read {
                    target,
                    mode: super::io::ReadMode::Whole,
                    ..
                } if target.id == pk_target_id
            )),
            "PK whole-file read must be recorded in observation ledger"
        );
    }

    let reachable = attempt
        .export_last_shipped_page_preview()
        .expect("reachable preview");
    let exact = attempt
        .export_last_shipped_page_preview_exact()
        .expect("exact preview");

    assert!(
        !reachable.monochrome_only,
        "Type 3 PK font page must not be marked monochrome_only"
    );
    assert!(
        !exact.monochrome_only,
        "exact preview fallback must keep monochrome_only=false"
    );

    let finish = attempt.try_continue().expect("finish full");
    assert!(!finish.exit_failure && finish.pages == 2);
    let committed = attempt.commit().expect("commit full");
    let full_pdf_path = committed.files.pdf.expect("full pdf").path;
    let full_pdf = std::fs::read(&full_pdf_path).expect("full pdf");

    for (label, pdf) in [
        ("reachable preview", reachable.bytes.as_slice()),
        ("exact preview", exact.bytes.as_slice()),
        ("full pdf", full_pdf.as_slice()),
    ] {
        let text = String::from_utf8_lossy(pdf);
        assert!(text.contains("/Subtype /Type3\n"), "{label} missing Type3 font");
        assert!(
            text.contains("/FontMatrix [ .01205 0 0 .01205 0 0 ]\n"),
            "{label} missing writet3 FontMatrix"
        );
        assert!(
            text.contains("/Resources << /ProcSet [ /PDF /ImageB ] >>\n"),
            "{label} missing ImageB ProcSet"
        );
    }

    if Path::new(PDFTOPPM).is_file() {
        let reach_path = root.join("preview-pk-reachable.pdf");
        let exact_path = root.join("preview-pk-exact.pdf");
        std::fs::write(&reach_path, &reachable.bytes).expect("write reachable");
        std::fs::write(&exact_path, &exact.bytes).expect("write exact");
        let r_reach = render_preview_pdf_p6_rgba(&reach_path);
        let r_exact = render_preview_pdf_p6_rgba(&exact_path);
        let r_full = render_preview_pdf_p6_rgba(&full_pdf_path);
        assert_eq!(r_reach, r_exact, "reachable and exact PK preview rasters must match");
        assert_eq!(r_reach, r_full, "PK preview and full page 1 rasters must match");
    }

    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn reachable_preview_monochrome_flag_preserves_tounicode_and_exact_pixels() {
    let Some(format) = require_format() else {
        return;
    };
    let root = scratch("preview-mono-flag");
    let run_dir = root.join("run");
    std::fs::create_dir_all(&run_dir).expect("create run dir");

    let source = concat!(
        "\\documentclass{article}\n",
        "\\pdfobjcompresslevel=0\n",
        "\\pdfgentounicode=1\n",
        "\\pdfglyphtounicode{A}{0041}\n",
        "\\pdfglyphtounicode{B}{0042}\n",
        "\\begin{document}\n",
        "\\pdfliteral direct {0 g 0 G}Page 1 monochrome DeviceGray text AB.\n",
        "\\pdfliteral direct {0.5 g 0.5 G}\\rule{20pt}{6pt}\\pdfliteral direct {0 g 0 G}\n",
        "\\newpage\n",
        "\\pdfcolorstack0 push {0.8 0.1 0.2 rg}Page 2 colored RGB text AB.\\pdfcolorstack0 pop\n",
        "\\newpage\n",
        "Page 3 back to pure monochrome text AB.\n",
        "\\end{document}\n",
    );
    std::fs::write(run_dir.join("main.tex"), source).expect("write mono/color source");
    let oracle = run_clean_oracle(&format, &run_dir, &root, "mono-color-oracle");

    let session = Session::new(&format, &run_dir, plain_profile()).expect("plain session");
    let mut attempt = session.start(disk_request()).expect("attempt");

    // Page 1: DeviceGray-only literals -> monochrome_only=true, ToUnicode preserved.
    match attempt
        .try_run_until(SnapshotBoundary::after_shipped_pages(1).expect("p1"))
        .expect("pause p1")
    {
        RunUntil::Paused(status) => assert_eq!(status.pages, 1),
        RunUntil::Finished(status) => panic!("finished early p1: {status:?}"),
    }
    let p1_reach = attempt.export_last_shipped_page_preview().expect("p1 reach");
    let p1_exact = attempt.export_last_shipped_page_preview_exact().expect("p1 exact");
    assert!(p1_reach.monochrome_only, "DeviceGray page 1 must be monochrome_only");
    assert!(!p1_exact.monochrome_only, "exact fallback must keep monochrome_only=false");
    assert!(
        String::from_utf8_lossy(&p1_reach.bytes).contains("/ToUnicode"),
        "reachable preview must preserve /ToUnicode CMap"
    );
    assert!(
        String::from_utf8_lossy(&p1_exact.bytes).contains("/ToUnicode"),
        "exact preview must preserve /ToUnicode CMap"
    );

    // Page 2: RGB colorstack literal -> monochrome_only=false.
    match attempt
        .try_continue_until(ShippedPageTarget::new(2).unwrap())
        .expect("pause p2")
    {
        RunUntil::Paused(status) => assert_eq!(status.pages, 2),
        RunUntil::Finished(status) => panic!("finished early p2: {status:?}"),
    }
    let p2_reach = attempt.export_last_shipped_page_preview().expect("p2 reach");
    let p2_exact = attempt.export_last_shipped_page_preview_exact().expect("p2 exact");
    assert!(!p2_reach.monochrome_only, "RGB colored page 2 must not be monochrome_only");

    // Page 3: colorstack popped back to default DeviceGray -> monochrome_only=true again.
    match attempt
        .try_continue_until(ShippedPageTarget::new(3).unwrap())
        .expect("pause p3")
    {
        RunUntil::Paused(status) => assert_eq!(status.pages, 3),
        RunUntil::Finished(status) => panic!("finished early p3: {status:?}"),
    }
    let p3_reach = attempt.export_last_shipped_page_preview().expect("p3 reach");
    let p3_exact = attempt.export_last_shipped_page_preview_exact().expect("p3 exact");
    assert!(p3_reach.monochrome_only, "page 3 after pop must be monochrome_only");

    if Path::new(PDFTOPPM).is_file() {
        for (name, reach, exact) in [
            ("p1", &p1_reach, &p1_exact),
            ("p2", &p2_reach, &p2_exact),
            ("p3", &p3_reach, &p3_exact),
        ] {
            let rp = root.join(format!("{name}-reach.pdf"));
            let ep = root.join(format!("{name}-exact.pdf"));
            std::fs::write(&rp, &reach.bytes).expect("write reach");
            std::fs::write(&ep, &exact.bytes).expect("write exact");
            assert_eq!(
                render_preview_pdf_p6_rgba(&rp),
                render_preview_pdf_p6_rgba(&ep),
                "{name} reachable preview must render bit-for-bit identically to exact"
            );
        }
    }

    let finish = attempt.try_continue().expect("finish 3-page");
    assert!(!finish.exit_failure && finish.pages == 3);
    let cand_terminal = terminal(&attempt);
    let committed = attempt.commit().expect("commit 3-page");
    assert_committed_matches_oracle(&committed, &cand_terminal, &oracle, "mono/color 3-page");

    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn validated_preview_catalog_tokens_admits_only_safe_viewer_entries() {
    use crate::cmd::{LETTER, MAC_PARAM, OTHER_CHAR, SPACER};
    use crate::ids::{CsId, TokenList};
    use crate::token::Token;

    let char_toks = |s: &str| -> TokenList {
        let toks: Vec<Token> = s
            .bytes()
            .map(|b| {
                let cat = if b == b' ' {
                    SPACER
                } else if b.is_ascii_alphabetic() {
                    LETTER
                } else {
                    OTHER_CHAR
                };
                Token::char(cat, b)
            })
            .collect();
        TokenList::new(toks)
    };

    assert_eq!(
        super::preview::validated_preview_catalog_tokens(None).unwrap(),
        None
    );
    assert_eq!(
        super::preview::validated_preview_catalog_tokens(Some(&TokenList::new(Vec::new())))
            .unwrap(),
        None
    );

    let allowed = [
        "/PageMode/UseOutlines",
        "/PageMode /UseNone",
        "/PageMode /UseThumbs",
        "/PageMode /FullScreen",
        "/PageMode /UseAttachments",
        "/PageLayout /SinglePage",
        "/PageLayout/OneColumn",
        "/PageLayout /TwoColumnLeft",
        "/PageLayout /TwoColumnRight",
        "/PageLayout /TwoPageLeft",
        "/PageLayout /TwoPageRight",
        "  /PageMode/UseOutlines /PageLayout /OneColumn \n",
        "/PageLayout /SinglePage /PageMode /UseNone",
        "   ",
    ];
    for s in allowed {
        let toks = char_toks(s);
        let rendered = super::preview::validated_preview_catalog_tokens(Some(&toks))
            .unwrap_or_else(|e| panic!("expected {s:?} to be admitted, got {e:?}"));
        assert_eq!(
            rendered.as_deref(),
            Some(s.as_bytes()),
            "admitted catalog bytes must be preserved verbatim for {s:?}"
        );
    }

    let rejected = [
        "/PageMode /UseOC",
        "/PageMode /CustomMode",
        "/PageLayout /Unknown",
        "/PageMode /UseNone /PageMode /UseOutlines",
        "/PageLayout /SinglePage /PageLayout /OneColumn",
        "/OCProperties << /OCGs [] >>",
        "/OutputIntents []",
        "/AcroForm 1 0 R",
        "/NeedsRendering true",
        "/PageLabels << /Nums [0 << /S /D >>] >>",
        "/ViewerPreferences << /HideToolbar true >>",
        "/Pages 1 0 R",
        "/Type /Catalog",
        "/OpenAction 1 0 R",
        "/PageMode /UseOutlines /Custom 1",
        "/Page#4dode /UseOutlines",
        "/PageMode /UseOutlines % comment",
        "/PageMode (/UseOutlines)",
        "/PageMode 1 0 R",
        "/PageMode",
        "/",
        "garbage",
    ];
    for s in rejected {
        let toks = char_toks(s);
        assert!(
            matches!(
                super::preview::validated_preview_catalog_tokens(Some(&toks)),
                Err(PreviewExportError::UnsupportedSemantics(_))
            ),
            "expected {s:?} to fail closed"
        );
    }

    // Control sequence token, MAC_PARAM token, NUL byte, non-ASCII byte, and oversized list must fail closed.
    let cs_toks = TokenList::new(vec![Token::cs(CsId(1))]);
    assert!(matches!(
        super::preview::validated_preview_catalog_tokens(Some(&cs_toks)),
        Err(PreviewExportError::UnsupportedSemantics(_))
    ));
    let mac_toks = TokenList::new(vec![Token::char(MAC_PARAM, b'#')]);
    assert!(matches!(
        super::preview::validated_preview_catalog_tokens(Some(&mac_toks)),
        Err(PreviewExportError::UnsupportedSemantics(_))
    ));
    let nul_toks = TokenList::new(vec![Token::char(OTHER_CHAR, 0)]);
    assert!(matches!(
        super::preview::validated_preview_catalog_tokens(Some(&nul_toks)),
        Err(PreviewExportError::UnsupportedSemantics(_))
    ));
    let non_ascii = TokenList::new(vec![Token::char(OTHER_CHAR, 0xff)]);
    assert!(matches!(
        super::preview::validated_preview_catalog_tokens(Some(&non_ascii)),
        Err(PreviewExportError::UnsupportedSemantics(_))
    ));
    let oversized = TokenList::new(vec![Token::char(SPACER, b' '); 4097]);
    assert!(matches!(
        super::preview::validated_preview_catalog_tokens(Some(&oversized)),
        Err(PreviewExportError::UnsupportedSemantics(_))
    ));
}

#[test]
fn preview_preserves_safe_viewer_catalog_entries_with_exact_raster_and_durable_oracle() {
    let Some(format) = require_format() else {
        return;
    };
    let cases = [
        (
            "reachable-pagemode",
            "\\pdfcatalog{/PageMode/UseOutlines /PageLayout /SinglePage}\n",
            "Page one plain text.",
            true,
        ),
        (
            "fallback-annot-pagemode",
            "\\pdfcatalog{/PageMode /UseNone}\n",
            "Page one with link \\pdfstartlink attr{/Border[0 0 1]} user{/Subtype/Link/A<</S/URI/URI(https://example.invalid/)>>}here\\pdfendlink.",
            false,
        ),
    ];

    for (tag, catalog_cmd, p1_body, expect_reachable) in cases {
        let root = scratch(&format!("preview-safe-cat-{tag}"));
        let run_dir = root.join("run");
        std::fs::create_dir_all(&run_dir).expect("run dir");
        let source = format!(
            "\\documentclass{{article}}\n\
             \\pdfcompresslevel=0\n\
             \\pdfobjcompresslevel=0\n\
             {catalog_cmd}\
             \\begin{{document}}\n\
             {p1_body}\\newpage\n\
             Page two.\n\
             \\end{{document}}\n"
        );
        std::fs::write(run_dir.join("main.tex"), &source).expect("write source");
        let oracle = run_clean_oracle(&format, &run_dir, &root, tag);

        let session = Session::new(&format, &run_dir, plain_profile()).expect("session");
        let mut attempt = session.start(disk_request()).expect("attempt");
        match attempt
            .try_run_until(SnapshotBoundary::AfterFirstShipout)
            .expect("pause page 1")
        {
            RunUntil::Paused(status) => assert_eq!(status.pages, 1),
            RunUntil::Finished(_) => panic!("{tag}: expected page 1 pause"),
        }

        let reach = attempt
            .export_last_shipped_page_preview()
            .expect("reachable/default preview must succeed");
        let exact = attempt
            .export_last_shipped_page_preview_exact()
            .expect("exact fallback preview must succeed");

        assert_eq!(reach.monochrome_only, expect_reachable, "{tag}: monochrome_only");
        for (label, preview) in [("default", &reach), ("exact", &exact)] {
            let text = String::from_utf8_lossy(&preview.bytes);
            if tag == "reachable-pagemode" {
                assert!(
                    text.contains("/PageMode/UseOutlines /PageLayout /SinglePage"),
                    "{tag}/{label}: exported preview /Catalog must preserve safe catalog bytes verbatim"
                );
            } else {
                assert!(
                    text.contains("/PageMode /UseNone"),
                    "{tag}/{label}: exported preview /Catalog must preserve safe catalog bytes verbatim"
                );
            }
        }

        if Path::new(PDFTOPPM).is_file() {
            let rp = root.join("reach.pdf");
            let ep = root.join("exact.pdf");
            let op = root.join("oracle.pdf");
            std::fs::write(&rp, &reach.bytes).expect("write reach");
            std::fs::write(&ep, &exact.bytes).expect("write exact");
            std::fs::write(&op, &oracle.pdf_bytes).expect("write oracle");
            let ora_rgba = render_preview_pdf_p6_rgba(&op);
            assert_eq!(
                render_preview_pdf_p6_rgba(&rp),
                ora_rgba,
                "{tag}: default preview must match full oracle page 1 pixel-for-pixel"
            );
            assert_eq!(
                render_preview_pdf_p6_rgba(&ep),
                ora_rgba,
                "{tag}: exact preview must match full oracle page 1 pixel-for-pixel"
            );
        }

        let finish = attempt.try_continue().expect("continue after safe catalog preview");
        assert!(!finish.exit_failure && finish.pages == 2);
        let cand_terminal = terminal(&attempt);
        let committed = attempt.commit().expect("commit after safe catalog preview");
        assert_committed_matches_oracle(&committed, &cand_terminal, &oracle, tag);

        let _ = std::fs::remove_dir_all(&root);
    }
}

#[test]
fn validated_completed_catalog_and_openaction_unit_checks() {
    use crate::cmd::{LETTER, OTHER_CHAR, SPACER};
    use crate::ids::TokenList;
    use crate::pdf::object::{ObjectStore, PdfObjectKind};
    use crate::token::Token;

    let char_toks = |s: &str| -> TokenList {
        TokenList::new(
            s.bytes()
                .map(|b| {
                    let cat = if b == b' ' {
                        SPACER
                    } else if b.is_ascii_alphabetic() {
                        LETTER
                    } else {
                        OTHER_CHAR
                    };
                    Token::char(cat, b)
                })
                .collect(),
        )
    };

    for ok_cat in [
        "/PageMode/UseOutlines",
        "/PageMode/UseOutlines/PageLabels<</Nums[0<</S/D>>11<</S/D>>]>>",
        "/PageMode/UseOutlines/PageLabels<</Nums[0<</P<FEFF0031>>>1<</P(A\\(1\\))>>2<</S/r/St 5>>]>>",
        "/PageMode /UseNone /PageLayout /OneColumn",
    ] {
        let toks = char_toks(ok_cat);
        super::preview::validated_completed_catalog_tokens(Some(&toks))
            .unwrap_or_else(|e| panic!("expected completed catalog {ok_cat:?} ok, got {e:?}"));
    }

    for bad_cat in [
        "/PageMode /UseNone /OCProperties << /OCGs [1 0 R] /D << /BaseState /OFF >> >>",
        "/PageMode /UseNone /OutputIntents []",
        "/PageMode /UseNone /AcroForm 1 0 R",
        "/PageMode /UseNone /PageLabels << /Nums [0 1 0 R] >>",
        "/PageMode /UseNone /PageLabels << /Nums [0 << /S /X >>] >>",
        "/PageMode /UseNone /PageLabels << /Nums [0 << /St 0 >>] >>",
        "/PageMode /UseNone /PageLabels << /Nums [0 << /S /D /S /R >>] >>",
        "/PageMode /UseNone /PageLabels << /Nums [] >> /PageLabels << /Nums [] >>",
        "/PageMode /UseNone /PageMode /UseOutlines",
        "/PageMode /UseOC",
    ] {
        let toks = char_toks(bad_cat);
        assert!(
            matches!(
                super::preview::validated_completed_catalog_tokens(Some(&toks)),
                Err(PreviewExportError::UnsupportedSemantics(_))
            ),
            "expected completed catalog {bad_cat:?} to fail closed"
        );
    }

    for ok_oa in [
        "<< /S /GoTo /D [2 0 R /Fit] >>",
        "<< /S /GoTo /D [4 0 R /FitH 700] >>",
        "<< /S /GoTo /D [4 0 R /XYZ null 720.5 null] >>",
        "<< /S /GoTo /D [4 0 R /FitR 0 0 612 792] >>",
        "<< /S /GoTo /D (section.1) >>",
        "<< /S /GoTo /D 9 0 R >>",
    ] {
        let mut store = ObjectStore::new();
        let id = store.add(PdfObjectKind::Other, ok_oa.as_bytes().to_vec());
        super::preview::validate_preview_openaction(&store, id)
            .unwrap_or_else(|e| panic!("expected openaction {ok_oa:?} ok, got {e:?}"));
    }

    for bad_oa in [
        "<< /S /SetOCGState /State [/OFF 1 0 R] >>",
        "<< /S /JavaScript /JS (app.alert(1)) >>",
        "<< /S /Launch /F (sh) >>",
        "<< /S /URI /URI (https://example.invalid/) >>",
        "<< /S /GoToR /F (other.pdf) /D [0 /Fit] >>",
        "<< /S /GoTo /D [2 0 R /Fit] /Next << /S /JavaScript /JS (1) >> >>",
        "<< /S /GoTo /D [2 0 R /CustomFit] >>",
        "<< /S /Named /N /NextPage >>",
    ] {
        let mut store = ObjectStore::new();
        let id = store.add(PdfObjectKind::Other, bad_oa.as_bytes().to_vec());
        assert!(
            matches!(
                super::preview::validate_preview_openaction(&store, id),
                Err(PreviewExportError::UnsupportedSemantics(_))
            ),
            "expected openaction {bad_oa:?} to fail closed"
        );
    }
}

#[test]
fn preview_keeps_catalog_free_properties_colorspace_and_flags_late_tail_semantics() {
    let Some(format) = require_format() else {
        return;
    };

    // 1. Late OCG on page 1 (/Properties + /OC BDC) hidden by page 2 /OCProperties
    // marks requires_tail_verification at pause time AND flags
    // completed_preview_semantics_error after continuation so both complete
    // and --page-only watch refuse before publishing.
    {
        let root = scratch("preview-late-ocg");
        let run_dir = root.join("run");
        std::fs::create_dir_all(&run_dir).expect("run dir");
        let source = "\\documentclass{article}\n\
            \\pdfcompresslevel=0\n\
            \\pdfobjcompresslevel=0\n\
            \\immediate\\pdfobj{<< /Type /OCG /Name (Hidden layer) >>}\n\
            \\edef\\layerobj{\\the\\pdflastobj}\n\
            \\edef\\layerprops{/Properties << /Hidden \\layerobj\\space 0 R >>}\n\
            \\pdfpageresources=\\expandafter{\\layerprops}\n\
            \\pdfcatalog{/PageMode /UseNone}\n\
            \\begin{document}\n\
            Visible before.\n\
            \\pdfliteral direct{/OC /Hidden BDC}\n\
            THIS LINE IS INSIDE A HIDDEN LAYER.\n\
            \\pdfliteral direct{EMC}\n\
            Visible after.\n\
            \\newpage\n\
            \\pdfcatalog{/OCProperties << /OCGs [\\layerobj\\space 0 R] /D << /BaseState /OFF /OFF [\\layerobj\\space 0 R] >> >>}\n\
            Second page.\n\
            \\end{document}\n";
        std::fs::write(run_dir.join("main.tex"), source).expect("write late-ocg");
        let oracle = run_clean_oracle(&format, &run_dir, &root, "late-ocg");
        let session = Session::new(&format, &run_dir, plain_profile()).expect("session");
        let mut attempt = session.start(disk_request()).expect("attempt");
        assert!(matches!(
            attempt.try_run_until(SnapshotBoundary::AfterFirstShipout),
            Ok(RunUntil::Paused(status)) if status.pages == 1
        ));
        let preview = attempt
            .export_last_shipped_page_preview()
            .expect("pause export with safe viewer catalog");
        assert!(
            preview.requires_tail_verification,
            "viewer-catalog preview must require tail verification before publication"
        );
        let status = attempt.try_continue().expect("continue late-ocg");
        assert!(!status.exit_failure && status.pages == 2);
        assert!(
            attempt.completed_preview_semantics_error().is_some(),
            "late /OCProperties must flag completed_preview_semantics_error"
        );
        let cand_terminal = terminal(&attempt);
        let committed = attempt.commit().expect("commit late-ocg");
        assert_committed_matches_oracle(&committed, &cand_terminal, &oracle, "late-ocg");
        let _ = std::fs::remove_dir_all(&root);
    }

    // 2. Catalog-free baseline-supported document using /Properties as a valid
    // ColorSpace resource name must remain supported without lexical rejection
    // and without requiring tail verification.
    {
        let root = scratch("preview-colorspace-properties");
        let run_dir = root.join("run");
        std::fs::create_dir_all(&run_dir).expect("run dir");
        let source = "\\documentclass{article}\n\
            \\pdfpageresources={/ColorSpace << /Properties /DeviceRGB >>}\n\
            \\begin{document}\n\
            Before.\n\
            \\pdfliteral direct{q /Properties cs 1 0 0 sc 300 400 120 20 re f Q}\n\
            After.\n\
            \\newpage\n\
            Second page.\n\
            \\end{document}\n";
        std::fs::write(run_dir.join("main.tex"), source).expect("write cs-props");
        let oracle = run_clean_oracle(&format, &run_dir, &root, "cs-props");
        let session = Session::new(&format, &run_dir, plain_profile()).expect("session");
        let mut attempt = session.start(disk_request()).expect("attempt");
        assert!(matches!(
            attempt.try_run_until(SnapshotBoundary::AfterFirstShipout),
            Ok(RunUntil::Paused(status)) if status.pages == 1
        ));
        let preview = attempt
            .export_last_shipped_page_preview()
            .expect("catalog-free /ColorSpace << /Properties /DeviceRGB >> must stay supported");
        assert!(
            !preview.requires_tail_verification,
            "catalog-free preview must preserve fast page-only path"
        );
        if Path::new("/usr/bin/pdftoppm").is_file() {
            let pp = root.join("preview.pdf");
            let op = root.join("oracle.pdf");
            std::fs::write(&pp, &preview.bytes).expect("write preview");
            std::fs::write(&op, &oracle.pdf_bytes).expect("write oracle");
            assert_eq!(
                render_preview_pdf_p6_rgba(&pp),
                render_preview_pdf_p6_rgba(&op),
                "catalog-free /Properties ColorSpace preview must match oracle page 1 pixel-for-pixel"
            );
        }
        let status = attempt.try_continue().expect("continue cs-props");
        assert!(!status.exit_failure && status.pages == 2);
        assert!(attempt.completed_preview_semantics_error().is_none());
        let cand_terminal = terminal(&attempt);
        let committed = attempt.commit().expect("commit cs-props");
        assert_committed_matches_oracle(&committed, &cand_terminal, &oracle, "cs-props");
        let _ = std::fs::remove_dir_all(&root);
    }

    // 3. Plain page 1 followed by late unsafe semantics on page 2 (\pdfpagesattr or /OCProperties)
    // must require tail verification at pause time and set completed_preview_semantics_error after continuation.
    for (tag, late_cmd) in [
        ("late-pagesattr", "\\pdfpagesattr={/Rotate 90}\n"),
        ("late-catalog-ocg", "\\pdfcatalog{/OCProperties << /OCGs [] >>}\n"),
        ("late-names", "\\pdfnames{/EmbeddedFiles 1 0 R}\n"),
        ("late-trailer", "\\pdftrailer{/Custom (x)}\n"),
    ] {
        let root = scratch(&format!("preview-{tag}"));
        let run_dir = root.join("run");
        std::fs::create_dir_all(&run_dir).expect("run dir");
        let source = format!(
            "\\documentclass{{article}}\n\
             \\pdfcatalog{{/PageMode /UseNone}}\n\
             \\begin{{document}}\n\
             Plain page one.\n\\newpage\n\
             {late_cmd}\
             Page two.\n\
             \\end{{document}}\n"
        );
        std::fs::write(run_dir.join("main.tex"), &source).expect("write late-tail");
        let session = Session::new(&format, &run_dir, plain_profile()).expect("session");
        let mut attempt = session.start(disk_request()).expect("attempt");
        assert!(matches!(
            attempt.try_run_until(SnapshotBoundary::AfterFirstShipout),
            Ok(RunUntil::Paused(status)) if status.pages == 1
        ));
        let preview = attempt.export_last_shipped_page_preview().expect("pause export");
        assert!(
            preview.requires_tail_verification,
            "{tag}: viewer-catalog preview must require tail verification"
        );
        let status = attempt.try_continue().expect("continue late-tail");
        assert!(!status.exit_failure && status.pages == 2);
        assert!(
            attempt.completed_preview_semantics_error().is_some(),
            "{tag}: late tail semantics must flag completed_preview_semantics_error"
        );
        attempt.discard();
        let _ = std::fs::remove_dir_all(&root);
    }

    // 4. Unsafe openaction user (SetOCGState / JavaScript) refused; safe goto page 2 admitted.
    for (tag, cmd, should_ok) in [
        (
            "oa-goto-page2",
            "\\pdfcatalog{/PageMode /UseNone} openaction goto page 2 {/Fit}\n",
            true,
        ),
        (
            "oa-user-js",
            "\\pdfcatalog{/PageMode /UseNone} openaction user{<< /S /JavaScript /JS (1) >>}\n",
            false,
        ),
        (
            "oa-user-ocg",
            "\\pdfcatalog{/PageMode /UseNone} openaction user{<< /S /SetOCGState /State [/OFF 1 0 R] >>}\n",
            false,
        ),
    ] {
        let root = scratch(&format!("preview-{tag}"));
        let run_dir = root.join("run");
        std::fs::create_dir_all(&run_dir).expect("run dir");
        let source = format!(
            "\\documentclass{{article}}\n\
             {cmd}\
             \\begin{{document}}\n\
             Page one.\n\\newpage\n\
             Page two.\n\
             \\end{{document}}\n"
        );
        std::fs::write(run_dir.join("main.tex"), &source).expect("write oa");
        let session = Session::new(&format, &run_dir, plain_profile()).expect("session");
        let mut attempt = session.start(disk_request()).expect("attempt");
        assert!(matches!(
            attempt.try_run_until(SnapshotBoundary::AfterFirstShipout),
            Ok(RunUntil::Paused(status)) if status.pages == 1
        ));
        let res = attempt.export_last_shipped_page_preview();
        if should_ok {
            let preview = res.unwrap_or_else(|e| panic!("{tag}: expected ok, got {e:?}"));
            assert!(preview.requires_tail_verification);
            let status = attempt.try_continue().expect("continue");
            assert!(!status.exit_failure && status.pages == 2);
            assert!(attempt.completed_preview_semantics_error().is_none());
        } else {
            assert!(
                matches!(res, Err(PreviewExportError::UnsupportedSemantics(_))),
                "{tag}: expected UnsupportedSemantics, got {res:?}"
            );
        }
        attempt.discard();
        let _ = std::fs::remove_dir_all(&root);
    }
}
