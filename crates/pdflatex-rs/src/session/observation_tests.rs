//! Focused P0 producer tests for the opt-in observation ledger.
//!
//! These tests exercise the live `FileLayer` central seams directly, plus one
//! real paused-session capture to prove the ledger is cloned with the
//! snapshot.  They deliberately do not implement or call an edit-admission
//! API, and they do not run a corpus, format build or performance campaign.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use pdflatex_rs_kpse::{Format, Kpse};

use super::io::{FileLayer, LookupVia, ReadMode};
use super::observation::{
    translated_lines_sha256, LocalBaselineCaps, LocalBaselineFingerprint, LocalKind, Observation,
    ObservationPolicy, ObservationUnavailable, OutputEvent, ReadPhase, SourceOrigin,
};
use super::snapshot::{RunUntil, SnapshotBoundary};
use super::{ClockProfile, CompileRequest, Session, SessionProfile, SourceInput};

static NEXT_DIR: AtomicU64 = AtomicU64::new(0);

const FORMAT: &str =
    "/home/philip/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt";

fn scratch(tag: &str) -> PathBuf {
    let n = NEXT_DIR.fetch_add(1, Ordering::Relaxed);
    let dir =
        std::env::temp_dir().join(format!("lrs-observation-{tag}-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("scratch");
    dir
}

fn cleanup(dir: &Path) {
    let _ = std::fs::remove_dir_all(dir);
}

struct ResolverFixture {
    dir: PathBuf,
    env: Vec<(String, String)>,
}

impl ResolverFixture {
    fn new(dir: &Path, db: bool) -> ResolverFixture {
        let cnf_dir = dir.join("cnf");
        let bin_dir = dir.join("bin");
        let db_root = dir.join("texmf");
        std::fs::create_dir_all(&cnf_dir).unwrap();
        std::fs::create_dir_all(&bin_dir).unwrap();
        std::fs::create_dir_all(&db_root).unwrap();
        std::fs::create_dir_all(dir.join("tree")).unwrap();
        let texinputs = format!(".:{}/tree//", dir.display());
        std::fs::write(
            cnf_dir.join("texmf.cnf"),
            format!(
                "TEXMFDBS = {{!!{}}}\nTEXINPUTS = {}\ntexmf_casefold_search = 1\n",
                db_root.display(),
                texinputs
            ),
        )
        .unwrap();
        if db {
            std::fs::write(
                db_root.join("ls-R"),
                "% ls-R\n./:\n.:\n./tex:\n./tex/latex:\n./tex/latex/local:\ndbonly.tex\n",
            )
            .unwrap();
            std::fs::write(db_root.join("aliases"), "dbonly.tex dbonly.sty\n").unwrap();
        }
        let env = vec![
            ("HOME".to_string(), dir.display().to_string()),
            ("TEXMFCNF".to_string(), cnf_dir.display().to_string()),
            ("TEXMFDBS".to_string(), format!("!!{}", db_root.display())),
            ("TEXINPUTS".to_string(), texinputs),
        ];
        ResolverFixture {
            dir: dir.to_path_buf(),
            env,
        }
    }

    fn tracked(&self) -> Kpse {
        Kpse::with_env_at_tracked(
            "pdflatex",
            self.dir.join("bin"),
            self.env.clone(),
            &self.dir,
        )
        .unwrap()
    }

    fn env_map(&self) -> HashMap<String, String> {
        self.env.iter().cloned().collect()
    }
}

fn layer_at(dir: &Path, observation: ObservationPolicy) -> (FileLayer, Arc<Kpse>) {
    let fixture = ResolverFixture::new(dir, false);
    let resolver = Arc::new(fixture.tracked());
    let layer = FileLayer::with_policy(
        dir.to_path_buf(),
        dir.to_path_buf(),
        Arc::clone(&resolver),
        946_684_800,
        observation,
    );
    (layer, resolver)
}

fn xord() -> [u8; 256] {
    std::array::from_fn(|i| i as u8)
}

fn observations(layer: &FileLayer) -> super::observation::LedgerEntries<'_> {
    layer.ledger().entries()
}

fn reads(layer: &FileLayer) -> Vec<&Observation> {
    observations(layer)
        .iter()
        .filter(|event| matches!(event, Observation::Read { .. }))
        .collect()
}

fn source_opens(layer: &FileLayer) -> Vec<&Observation> {
    observations(layer)
        .iter()
        .filter(|event| matches!(event, Observation::SourceOpen { .. }))
        .collect()
}

#[test]
fn default_disabled_producers_record_nothing() {
    let dir = scratch("disabled");
    std::fs::write(dir.join("main.tex"), b"\\typeout{off}\n").unwrap();
    let (mut layer, _resolver) = layer_at(&dir, ObservationPolicy::Disabled);
    assert!(!layer.ledger().enabled());
    let _ = layer.find_file("main.tex", Format::Tex);
    let (raw, lines) = layer.read_source_lines(Path::new("main.tex"), &xord());
    let _ = layer.read_file(Path::new("main.tex"), ReadMode::Whole);
    layer.install_source(Path::new("memory.tex"), b"overlay\n".to_vec());
    let (overlay, overlay_lines) = layer.read_source_lines(Path::new("memory.tex"), &xord());
    layer.note_source_open(0, Path::new("main.tex"), &raw, &lines, &xord());
    layer.note_source_open(
        1,
        Path::new("memory.tex"),
        &overlay,
        &overlay_lines,
        &xord(),
    );
    layer.open_output(0, "out.txt").unwrap();
    layer.write_output(0, b"data");
    layer.close_output(0);
    assert!(layer.ledger().entries().is_empty());
    assert_eq!(layer.ledger().hashed_bytes(), 0);
    assert_eq!(
        layer.ledger().unavailable(),
        Some(&ObservationUnavailable::Disabled)
    );
    assert!(!layer.ledger().edit_admission_available());
    cleanup(&dir);
}

#[test]
fn lookup_records_positive_absence_origin_and_casefold_identity() {
    let dir = scratch("lookup");
    std::fs::write(dir.join("present.tex"), b"present\n").unwrap();
    std::fs::write(dir.join("CaseName.tex"), b"case\n").unwrap();
    let (mut layer, _resolver) = layer_at(&dir, ObservationPolicy::Enabled);

    let present = layer
        .find_file("present.tex", Format::Tex)
        .expect("present");
    assert_eq!(present.0, PathBuf::from("present.tex"));
    let missing = layer.find_file("missing.tex", Format::Tex);
    assert!(missing.is_none());
    let casefold = layer
        .find_file("casename.tex", Format::Tex)
        .expect("casefold lookup");
    assert!(casefold.0.to_string_lossy().ends_with("CaseName.tex"));

    let events = observations(&layer);
    let lookups: Vec<_> = events
        .iter()
        .filter_map(|event| match event {
            Observation::Lookup {
                request,
                origin,
                target,
                absence,
                ..
            } => Some((request.clone(), *origin, target.clone(), *absence)),
            _ => None,
        })
        .collect();
    assert_eq!(lookups.len(), 3);
    assert_eq!(lookups[0].0, b"present.tex");
    assert_eq!(lookups[0].1, Some(LookupVia::Local));
    assert!(!lookups[0].3);
    assert_eq!(
        lookups[0].2.as_ref().unwrap().id,
        std::fs::canonicalize(dir.join("present.tex")).unwrap()
    );
    assert!(lookups[1].3);
    assert_eq!(lookups[1].1, None);
    assert!(lookups[1].2.is_none());
    assert_eq!(lookups[2].1, Some(LookupVia::Disk));
    assert_eq!(
        lookups[2]
            .2
            .as_ref()
            .unwrap()
            .id
            .file_name()
            .unwrap()
            .to_string_lossy(),
        "CaseName.tex"
    );
    cleanup(&dir);
}

#[test]
fn source_receipt_uses_actual_returned_bytes_for_disk_and_overlay() {
    let dir = scratch("source");
    let raw = b"first line \r\nsecond\n";
    std::fs::write(dir.join("disk.tex"), raw).unwrap();
    std::fs::write(dir.join("memory.tex"), b"disk bytes\n").unwrap();
    let (mut layer, _resolver) = layer_at(&dir, ObservationPolicy::Enabled);
    layer.install_source(Path::new("memory.tex"), b"overlay bytes\n".to_vec());

    let (disk_raw, disk_lines) = layer.read_source_lines(Path::new("disk.tex"), &xord());
    assert_eq!(disk_raw, raw);
    layer.note_source_open(0, Path::new("disk.tex"), &disk_raw, &disk_lines, &xord());
    let (memory_raw, memory_lines) = layer.read_source_lines(Path::new("memory.tex"), &xord());
    assert_eq!(memory_raw, b"overlay bytes\n");
    layer.note_source_open(
        1,
        Path::new("memory.tex"),
        &memory_raw,
        &memory_lines,
        &xord(),
    );

    let opens = source_opens(&layer);
    assert_eq!(opens.len(), 2);
    match opens[0] {
        Observation::SourceOpen {
            file_index,
            origin,
            raw_sha256,
            line_count,
            translated_lines_sha256: lines_sha,
            xord_sha256,
            ..
        } => {
            assert_eq!(*file_index, 0);
            assert_eq!(*origin, SourceOrigin::Disk);
            assert_eq!(*raw_sha256, crate::checkpoint::sha256(raw));
            assert_eq!(*line_count, 2);
            assert_eq!(*lines_sha, translated_lines_sha256(&disk_lines));
            assert_eq!(*xord_sha256, crate::checkpoint::sha256(&xord()));
        }
        other => panic!("unexpected source receipt {other:?}"),
    }
    match opens[1] {
        Observation::SourceOpen {
            file_index,
            origin,
            raw_sha256,
            ..
        } => {
            assert_eq!(*file_index, 1);
            assert_eq!(*origin, SourceOrigin::SourceOverlay);
            assert_eq!(*raw_sha256, crate::checkpoint::sha256(b"overlay bytes\n"));
            assert_ne!(*raw_sha256, crate::checkpoint::sha256(b"disk bytes\n"));
        }
        other => panic!("unexpected source receipt {other:?}"),
    }
    cleanup(&dir);
}

#[test]
fn identity_line_facts_match_split_lines_and_framed_digest_edges() {
    fn oracle(raw: &[u8]) -> (usize, [u8; 32]) {
        let identity: [u8; 256] = std::array::from_fn(|i| i as u8);
        let lines = crate::host::split_lines(raw, true, &identity);
        (lines.len(), translated_lines_sha256(&lines))
    }
    let edges: &[&[u8]] = &[
        b"",
        b"\n",
        b"\n\n",
        b"\r\n",
        b"\r",
        b"a",
        b"a\n",
        b"a\r\n",
        b"a\r",
        b"a \n",
        b"a  \n",
        b"a \r\n",
        b"a\r \n",
        b" \r\n",
        b"\r \n",
        b"\r\r\n",
        b"  ",
        b"   \n",
        b"a\tb\n",
        b"\x00\x01\xff\n",
        b"\xef\xbb\xbfbom\n",
        b"line\r\nlast",
        b"line\rlast",
        b"last\r",
        b"last \r",
        b"\n\r\n \n\t\n",
    ];
    for raw in edges {
        assert_eq!(
            super::observation::identity_lines_count_and_sha256(raw),
            oracle(raw),
            "edge {raw:?}"
        );
    }
    assert_eq!(
        super::observation::identity_lines_count_and_sha256(b""),
        (1, crate::checkpoint::sha256(&0u64.to_le_bytes())),
        "empty input is one blank line, never zero"
    );
}

#[test]
fn identity_line_facts_match_all_short_byte_combinations() {
    fn oracle(raw: &[u8]) -> (usize, [u8; 32]) {
        let identity: [u8; 256] = std::array::from_fn(|i| i as u8);
        let lines = crate::host::split_lines(raw, true, &identity);
        (lines.len(), translated_lines_sha256(&lines))
    }
    let alphabet = [b'\n', b'\r', b' ', b'a', b'\t', 0x00, 0xff];
    let mut buf = Vec::new();
    for len in 0..=3 {
        let total = alphabet.len().pow(len as u32);
        for mut code in 0..total {
            buf.clear();
            for _ in 0..len {
                buf.push(alphabet[code % alphabet.len()]);
                code /= alphabet.len();
            }
            assert_eq!(
                super::observation::identity_lines_count_and_sha256(&buf),
                oracle(&buf),
                "combination {buf:?}"
            );
        }
    }
    let small = [b'\n', b'\r', b' ', b'a'];
    for code in 0..small.len().pow(4) {
        let mut code = code;
        buf.clear();
        for _ in 0..4 {
            buf.push(small[code % small.len()]);
            code /= small.len();
        }
        assert_eq!(
            super::observation::identity_lines_count_and_sha256(&buf),
            oracle(&buf),
            "combination {buf:?}"
        );
    }
}

#[test]
fn identity_line_facts_match_deterministic_arbitrary_buffers() {
    fn oracle(raw: &[u8]) -> (usize, [u8; 32]) {
        let identity: [u8; 256] = std::array::from_fn(|i| i as u8);
        let lines = crate::host::split_lines(raw, true, &identity);
        (lines.len(), translated_lines_sha256(&lines))
    }
    let mut state = 0x9e37_79b9_7f4a_7c15u64;
    let mut next = || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state
    };
    let alphabet = [b'\n', b'\r', b' ', b'a', b'Z', b'\t', 0x00, 0x80, 0xff];
    for case in 0..1024 {
        let len = (next() as usize) % 258;
        let mut raw = Vec::with_capacity(len);
        for _ in 0..len {
            raw.push(alphabet[(next() as usize) % alphabet.len()]);
        }
        assert_eq!(
            super::observation::identity_lines_count_and_sha256(&raw),
            oracle(&raw),
            "arbitrary case {case} {raw:?}"
        );
    }
}

#[test]
fn identity_line_facts_distinguish_behaviour_that_trimming_normalises() {
    let (count_a, sha_a) = super::observation::identity_lines_count_and_sha256(b"a \n");
    let (count_b, sha_b) = super::observation::identity_lines_count_and_sha256(b"a\n");
    assert_eq!((count_a, sha_a), (count_b, sha_b), "trailing space trims");
    assert_ne!(
        crate::checkpoint::sha256(b"a \n"),
        crate::checkpoint::sha256(b"a\n"),
        "the raw check still distinguishes normalised-equal bytes"
    );
    let (count_c, sha_c) = super::observation::identity_lines_count_and_sha256(b"a\t\n");
    assert_ne!((count_a, sha_a), (count_c, sha_c), "tab is not a space");
    let (count_d, sha_d) = super::observation::identity_lines_count_and_sha256(b"a\r\n");
    assert_eq!(
        (count_a, sha_a),
        (count_d, sha_d),
        "terminated CR is removed before trimming"
    );
    let (count_e, sha_e) = super::observation::identity_lines_count_and_sha256(b"a\r \n");
    assert_eq!(count_e, 2, "CR ends line 1 and space+LF ends line 2");
    assert_ne!(
        (count_a, sha_a),
        (count_e, sha_e),
        "a CR followed by space+LF splits into two lines"
    );
    assert_eq!(
        super::observation::identity_lines_count_and_sha256(b"\r"),
        super::observation::identity_lines_count_and_sha256(b"\r\n"),
        "standalone CR and CRLF both terminate one blank line"
    );
    assert_eq!(
        super::observation::identity_lines_count_and_sha256(b"\r"),
        super::observation::identity_lines_count_and_sha256(b"\n"),
        "standalone CR and LF both terminate one blank line"
    );
    assert_ne!(
        crate::checkpoint::sha256(b"\r"),
        crate::checkpoint::sha256(b"\r\n"),
        "the raw digest still distinguishes CR from CRLF"
    );
    assert_eq!(
        super::observation::identity_lines_count_and_sha256(b"\r\r").0,
        2,
        "two standalone CRs are two blank lines"
    );
    assert_eq!(
        super::observation::identity_lines_count_and_sha256(b"\n\r").0,
        2,
        "LF followed by CR is two blank lines"
    );
    assert_eq!(
        super::observation::identity_lines_count_and_sha256(b"a\r\r\n").0,
        2,
        "CR followed by CRLF is two lines"
    );
}

#[test]
fn same_length_and_mtime_rewrite_changes_content_hash() {
    let dir = scratch("rewrite");
    let path = dir.join("data.bin");
    std::fs::write(&path, b"AAAA").unwrap();
    let modified = std::fs::metadata(&path).unwrap().modified().unwrap();
    let (mut layer, _resolver) = layer_at(&dir, ObservationPolicy::Enabled);
    let _ = layer.find_file("data.bin", Format::Tex);
    assert_eq!(
        layer.read_file(Path::new("data.bin"), ReadMode::Whole),
        Some(b"AAAA".to_vec())
    );
    let (len_before, mtime_before) = layer.file_metadata(Path::new("data.bin")).unwrap();

    std::fs::write(&path, b"BBBB").unwrap();
    let file = std::fs::OpenOptions::new().write(true).open(&path).unwrap();
    file.set_times(
        std::fs::FileTimes::new()
            .set_modified(modified)
            .set_accessed(modified),
    )
    .unwrap();
    drop(file);
    let (len_after, mtime_after) = layer.file_metadata(Path::new("data.bin")).unwrap();
    assert_eq!(len_before, len_after);
    assert_eq!(mtime_before, mtime_after);
    assert_eq!(
        layer.read_file(Path::new("data.bin"), ReadMode::Whole),
        Some(b"BBBB".to_vec())
    );

    let read_hashes: Vec<_> = reads(&layer)
        .into_iter()
        .filter_map(|event| match event {
            Observation::Read {
                result_sha256,
                whole_sha256,
                phase,
                ..
            } => Some((*result_sha256, *whole_sha256, *phase)),
            _ => None,
        })
        .collect();
    assert_eq!(read_hashes.len(), 2);
    assert_eq!(read_hashes[0].0, crate::checkpoint::sha256(b"AAAA"));
    assert_eq!(read_hashes[1].0, crate::checkpoint::sha256(b"BBBB"));
    assert_ne!(read_hashes[0].0, read_hashes[1].0);
    assert_eq!(read_hashes[0].2, ReadPhase::ExternalInputBaseline);
    assert_eq!(read_hashes[1].2, ReadPhase::ExternalInputBaseline);
    cleanup(&dir);
}

#[test]
fn read_phase_distinguishes_external_input_and_owned_output_without_dedup() {
    let dir = scratch("phase");
    std::fs::write(dir.join("job.aux"), b"same bytes").unwrap();
    let (mut layer, _resolver) = layer_at(&dir, ObservationPolicy::Enabled);
    let _ = layer.find_file("job.aux", Format::Tex);
    assert_eq!(
        layer.read_file(Path::new("job.aux"), ReadMode::Whole),
        Some(b"same bytes".to_vec())
    );
    layer.open_output(0, "job.aux").unwrap();
    layer.write_output(0, b"same bytes");
    layer.close_output(0);
    assert_eq!(
        layer.read_file(Path::new("job.aux"), ReadMode::Whole),
        Some(b"same bytes".to_vec())
    );

    let read_phases: Vec<_> = reads(&layer)
        .into_iter()
        .filter_map(|event| match event {
            Observation::Read {
                seq,
                result_sha256,
                phase,
                ..
            } => Some((*seq, *result_sha256, *phase)),
            _ => None,
        })
        .collect();
    assert_eq!(read_phases.len(), 2);
    assert_eq!(read_phases[0].1, read_phases[1].1);
    assert_eq!(read_phases[0].2, ReadPhase::ExternalInputBaseline);
    assert!(matches!(
        read_phases[1].2,
        ReadPhase::OwnedOutput { generation } if generation >= 2
    ));
    assert_ne!(read_phases[0].0, read_phases[1].0);
    let versions: Vec<_> = observations(&layer)
        .iter()
        .filter_map(|event| match event {
            Observation::OutputVersion {
                event,
                generation,
                bytes_sha256,
                len,
                ..
            } => Some((*event, *generation, *bytes_sha256, *len)),
            _ => None,
        })
        .collect();
    assert!(versions
        .iter()
        .any(|(event, _, _, _)| *event == OutputEvent::Closed));
    let closed = versions
        .iter()
        .find(|(event, _, _, _)| *event == OutputEvent::Closed)
        .unwrap();
    assert!(closed.1 >= 2);
    assert_eq!(closed.2, Some(crate::checkpoint::sha256(b"same bytes")));
    assert_eq!(closed.3, 10);
    cleanup(&dir);
}

#[test]
fn raw_digest_and_range_reads_bind_result_and_whole_hashes() {
    let dir = scratch("raw");
    let data = b"0123456789";
    std::fs::write(dir.join("raw.bin"), data).unwrap();
    let (mut layer, _resolver) = layer_at(&dir, ObservationPolicy::Enabled);
    let _ = layer.find_file("raw.bin", Format::Tex);
    assert_eq!(
        layer.read_file(Path::new("raw.bin"), ReadMode::Digest),
        Some(data.to_vec())
    );
    assert_eq!(
        layer.read_range(Path::new("raw.bin"), 2, 3),
        Some(b"234".to_vec())
    );
    let observed: Vec<_> = reads(&layer)
        .into_iter()
        .filter_map(|event| match event {
            Observation::Read {
                mode,
                result_sha256,
                whole_sha256,
                ..
            } => Some((*mode, *result_sha256, *whole_sha256)),
            _ => None,
        })
        .collect();
    assert_eq!(observed.len(), 2);
    assert_eq!(observed[0].0, ReadMode::Digest);
    assert_eq!(observed[0].1, crate::checkpoint::sha256(data));
    assert_eq!(observed[0].2, crate::checkpoint::sha256(data));
    assert_eq!(
        observed[1].0,
        ReadMode::Range {
            offset: 2,
            requested: 3,
            returned: 3
        }
    );
    assert_eq!(observed[1].1, crate::checkpoint::sha256(b"234"));
    assert_eq!(observed[1].2, crate::checkpoint::sha256(data));
    cleanup(&dir);
}

#[test]
fn missing_raw_lookup_records_true_absence_without_read_receipt() {
    let dir = scratch("missing");
    let (mut layer, _resolver) = layer_at(&dir, ObservationPolicy::Enabled);
    assert!(layer.find_file("absent.bin", Format::Tex).is_none());
    assert!(layer
        .read_file(Path::new("absent.bin"), ReadMode::Digest)
        .is_none());
    let events = observations(&layer);
    assert!(events.iter().any(|event| matches!(
        event,
        Observation::Lookup {
            absence: true,
            target: None,
            origin: None,
            ..
        }
    )));
    assert!(reads(&layer).is_empty());
    cleanup(&dir);
}

#[test]
fn open_input_records_stream_target_and_nested_source_association() {
    let dir = scratch("nested");
    std::fs::create_dir_all(dir.join("nested")).unwrap();
    std::fs::write(dir.join("main.tex"), b"main\n").unwrap();
    std::fs::write(dir.join("nested/chapter.tex"), b"one\ntwo\n").unwrap();
    let (mut layer, _resolver) = layer_at(&dir, ObservationPolicy::Enabled);
    let (raw, lines) = layer.read_source_lines(Path::new("main.tex"), &xord());
    layer.note_source_open(0, Path::new("main.tex"), &raw, &lines, &xord());
    let _ = layer.find_file("nested/chapter.tex", Format::Tex);
    assert!(layer.open_input(3, Path::new("nested/chapter.tex"), &xord()));

    let events = observations(&layer);
    let source = events
        .iter()
        .find_map(|event| match event {
            Observation::SourceOpen {
                file_index,
                target,
                origin,
                ..
            } => Some((*file_index, target.clone(), *origin)),
            _ => None,
        })
        .expect("source receipt");
    assert_eq!(source.0, 0);
    assert_eq!(source.2, SourceOrigin::Disk);
    let input = events
        .iter()
        .find_map(|event| match event {
            Observation::OpenInput {
                stream,
                target,
                bytes_sha256,
                lines,
                ..
            } => Some((*stream, target.clone(), *bytes_sha256, *lines)),
            _ => None,
        })
        .expect("open-input receipt");
    assert_eq!(input.0, 3);
    assert_eq!(input.2, crate::checkpoint::sha256(b"one\ntwo\n"));
    assert_eq!(input.3, 2);
    assert_eq!(
        input.1.id,
        source.1.id.parent().unwrap().join("nested/chapter.tex")
    );
    cleanup(&dir);
}

#[test]
fn resolver_baseline_binds_actual_config_and_database_bytes() {
    let dir = scratch("resolver");
    let fixture = ResolverFixture::new(&dir, true);
    let resolver = fixture.tracked();
    let baseline =
        super::ResolverBaselineIdentity::capture(&resolver.source_provenance(), &fixture.env_map())
            .expect("tracked provenance");
    assert_eq!(baseline.config_files.len(), 1);
    assert!(baseline
        .config_files
        .iter()
        .all(|file| file.path.ends_with("texmf.cnf")));
    assert_eq!(baseline.databases.len(), 1);
    assert!(baseline.databases[0].loaded);
    assert!(baseline.databases[0].ls_r_sha256.is_some());
    assert!(baseline.databases[0].aliases_sha256.is_some());
    assert!(baseline.casefold);
    assert!(baseline.try_std_extension_first);
    assert_ne!(baseline.digest, [0; 32]);

    let again = ResolverFixture::new(&dir, true);
    let same = super::ResolverBaselineIdentity::capture(
        &again.tracked().source_provenance(),
        &again.env_map(),
    )
    .unwrap();
    assert_eq!(same.digest, baseline.digest);

    std::fs::write(
        dir.join("cnf/texmf.cnf"),
        format!(
            "TEXMFDBS = {{!!{}}}\nTEXINPUTS = .\ntexmf_casefold_search = 0\n",
            dir.join("texmf").display()
        ),
    )
    .unwrap();
    let changed = super::ResolverBaselineIdentity::capture(
        &fixture.tracked().source_provenance(),
        &fixture.env_map(),
    )
    .unwrap();
    assert_ne!(changed.digest, baseline.digest);
    assert!(!changed.casefold);
    cleanup(&dir);
}

#[test]
fn fresh_memo_view_shares_immutable_baseline_and_sees_new_local_file() {
    let dir = scratch("fresh");
    let fixture = ResolverFixture::new(&dir, false);
    let resolver = fixture.tracked();
    assert!(resolver.find("late.tex", Format::Tex).is_none());
    std::fs::write(dir.join("tree/late.tex"), b"late\n").unwrap();
    let fresh = resolver.fresh_memo_view();
    assert!(resolver.shares_immutable_baseline(&fresh));
    assert!(fresh.find("late.tex", Format::Tex).is_some());
    let original = resolver.source_provenance();
    let shared = fresh.source_provenance();
    assert_eq!(original.config_files.len(), shared.config_files.len());
    assert_eq!(original.config_files[0].bytes, shared.config_files[0].bytes);
    let baseline_a =
        super::ResolverBaselineIdentity::capture(&original, &fixture.env_map()).unwrap();
    let baseline_b = super::ResolverBaselineIdentity::capture(&shared, &fixture.env_map()).unwrap();
    assert_eq!(baseline_a.digest, baseline_b.digest);
    cleanup(&dir);
}

#[test]
fn local_baseline_same_bytes_different_target_are_distinct() {
    let dir = scratch("local-distinct");
    std::fs::create_dir_all(dir.join("a")).unwrap();
    std::fs::create_dir_all(dir.join("b")).unwrap();
    std::fs::write(dir.join("a/same.bin"), b"identical").unwrap();
    std::fs::write(dir.join("b/same.bin"), b"identical").unwrap();
    let baseline = LocalBaselineFingerprint::capture(
        &[dir.clone()],
        LocalBaselineCaps {
            max_entries: 100,
            max_hashed_bytes: 1024,
        },
    );
    assert!(baseline.edit_available());
    let files: Vec<_> = baseline
        .entries
        .iter()
        .filter(|entry| entry.kind == LocalKind::Regular)
        .collect();
    assert_eq!(files.len(), 2);
    assert_eq!(files[0].sha256, files[1].sha256);
    assert_ne!(files[0].rel_path, files[1].rel_path);
    assert_ne!(files[0].inode, files[1].inode);
    assert_eq!(files[0].root, files[1].root);
    cleanup(&dir);
}

#[test]
fn local_baseline_caps_and_symlink_policy_are_explicit() {
    let dir = scratch("local-caps");
    let outside = std::env::temp_dir().join(format!(
        "lrs-observation-caps-outside-{}-{}",
        std::process::id(),
        NEXT_DIR.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = std::fs::remove_dir_all(&outside);
    std::fs::create_dir_all(&outside).unwrap();
    std::fs::write(outside.join("secret.tex"), b"secret").unwrap();
    std::fs::write(dir.join("a.tex"), b"alpha").unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink(&outside, dir.join("linked")).unwrap();
    let capped = LocalBaselineFingerprint::capture(
        &[dir.clone()],
        LocalBaselineCaps {
            max_entries: 1,
            max_hashed_bytes: 1024,
        },
    );
    assert!(!capped.edit_available());

    let baseline = LocalBaselineFingerprint::capture(
        &[dir.clone()],
        LocalBaselineCaps {
            max_entries: 100,
            max_hashed_bytes: 1024,
        },
    );
    assert!(baseline.edit_available());
    #[cfg(unix)]
    {
        let link = baseline
            .entries
            .iter()
            .find(|entry| entry.rel_path == Path::new("linked"))
            .expect("symlink entry");
        assert_eq!(link.kind, LocalKind::Symlink);
        assert!(!baseline
            .entries
            .iter()
            .any(|entry| entry.rel_path.to_string_lossy().contains("secret.tex")));
    }
    cleanup(&dir);
    cleanup(&outside);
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

fn format_available() -> bool {
    Path::new(FORMAT).is_file()
}

#[test]
fn snapshot_carries_opt_in_ledger_source_receipt_and_local_baseline() {
    if !format_available() {
        eprintln!("skipping observation snapshot test: format missing");
        return;
    }
    let dir = scratch("snapshot");
    std::fs::write(
        dir.join("main.tex"),
        b"\\documentclass{article}\n\\begin{document}\nFirst page.\\label{one}\n\\newpage\nSecond page.\\label{two}\n\\end{document}\n",
    )
    .unwrap();
    let session = Session::new(Path::new(FORMAT), &dir, enabled_profile()).expect("session");
    let mut attempt = session
        .start(CompileRequest {
            source: SourceInput::Disk {
                path: "main.tex".into(),
            },
            job_name: Some("main".into()),
        })
        .expect("attempt");
    match attempt
        .try_run_until(SnapshotBoundary::AfterFirstShipout)
        .expect("pause")
    {
        RunUntil::Paused(_) => {}
        RunUntil::Finished(status) => panic!("job finished before pause: {status:?}"),
    }
    let before = attempt.observation_ledger().expect("ledger");
    assert!(before.enabled());
    assert!(before.resolver_baseline().is_some());
    assert!(before.local_baseline().is_none());
    let before_count = before.entries().len();
    let source = before
        .entries()
        .iter()
        .find_map(|event| match event {
            Observation::SourceOpen {
                file_index,
                target,
                origin,
                raw_sha256,
                ..
            } => Some((*file_index, target.clone(), *origin, *raw_sha256)),
            _ => None,
        })
        .expect("main source receipt");
    assert_eq!(source.0, 0);
    assert_eq!(source.2, SourceOrigin::Disk);
    assert_eq!(
        source.1.id,
        std::fs::canonicalize(dir.join("main.tex")).unwrap()
    );
    assert_eq!(
        source.3,
        crate::checkpoint::sha256(&std::fs::read(dir.join("main.tex")).unwrap())
    );

    let snapshot = attempt.snapshot().expect("snapshot");
    let branch = snapshot.instantiate(&session).expect("instantiate");
    let after = branch.observation_ledger().expect("branch ledger");
    assert_eq!(after.entries().len(), before_count);
    assert!(after.local_baseline().is_some());
    assert!(after
        .local_baseline()
        .is_some_and(|baseline| baseline.edit_available()));
    assert!(after.entries().iter().any(|event| matches!(
        event,
        Observation::SourceOpen {
            file_index: 0,
            origin: SourceOrigin::Disk,
            ..
        }
    )));
    attempt.discard();
    cleanup(&dir);
}

#[test]
fn field_sensitive_size_and_date_probes_record_actual_scalar_results() {
    use super::observation::MetaProbeKind;
    let dir = scratch("field-sensitive-scalar");
    let bytes = b"scalar probe bytes\n";
    std::fs::write(dir.join("data.bin"), bytes).unwrap();
    let (mut layer, _resolver) = layer_at(&dir, ObservationPolicy::FieldSensitive);

    assert_eq!(
        layer.file_size(Path::new("data.bin")),
        Some(bytes.len() as u64)
    );
    let actual_mtime = std::fs::metadata(dir.join("data.bin"))
        .unwrap()
        .modified()
        .unwrap()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64;
    assert_eq!(
        layer.file_mod_date(Path::new("data.bin")),
        Some(Some(actual_mtime))
    );

    let events = observations(&layer);
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, Observation::Stat { .. })),
        "field-sensitive seam must not add a generic Stat: {events:?}"
    );
    let probes: Vec<_> = events
        .iter()
        .filter_map(|event| match event {
            Observation::MetaProbe { probe, .. } => Some(*probe),
            _ => None,
        })
        .collect();
    assert_eq!(
        probes,
        vec![
            MetaProbeKind::Size {
                len: bytes.len() as u64
            },
            MetaProbeKind::ModDate {
                mtime: Some(actual_mtime)
            },
        ]
    );
    assert!(layer.ledger().enabled());
    assert!(layer.ledger().edit_admission_available());
    cleanup(&dir);
}

#[test]
fn field_sensitive_missing_target_records_explicit_failure_shape() {
    use super::observation::MetaProbeKind;
    let dir = scratch("field-sensitive-missing");
    let (mut layer, _resolver) = layer_at(&dir, ObservationPolicy::FieldSensitive);
    // The pdfutil seam calls this only with a resolved target path.  A stat
    // failure there is recorded explicitly, never silently dropped.
    assert_eq!(layer.file_size(Path::new("missing.bin")), None);
    assert_eq!(layer.file_mod_date(Path::new("missing.bin")), None);
    let probes: Vec<_> = observations(&layer)
        .iter()
        .filter_map(|event| match event {
            Observation::MetaProbe { probe, .. } => Some(*probe),
            _ => None,
        })
        .collect();
    assert_eq!(
        probes,
        vec![MetaProbeKind::Unavailable, MetaProbeKind::Unavailable]
    );
    assert!(
        !observations(&layer)
            .iter()
            .any(|event| matches!(event, Observation::Stat { .. })),
        "failure shape must not become a generic Stat"
    );
    cleanup(&dir);
}

#[test]
fn field_sensitive_true_lookup_absence_has_only_lookup_receipt() {
    let dir = scratch("field-sensitive-lookup-absence");
    let (mut layer, _resolver) = layer_at(&dir, ObservationPolicy::FieldSensitive);
    assert!(layer.find_file("absent.bin", Format::Tex).is_none());
    let events = observations(&layer);
    assert!(matches!(
        events.to_vec().as_slice(),
        [Observation::Lookup { absence: true, .. }]
    ));
    assert!(!events
        .iter()
        .any(|event| matches!(event, Observation::MetaProbe { .. })));
    cleanup(&dir);
}

#[test]
fn enabled_size_and_date_seams_keep_full_stat_unchanged() {
    let dir = scratch("enabled-stat-unchanged");
    let bytes = b"legacy stat bytes\n";
    std::fs::write(dir.join("data.bin"), bytes).unwrap();
    let (mut layer, _resolver) = layer_at(&dir, ObservationPolicy::Enabled);
    assert_eq!(
        layer.file_size(Path::new("data.bin")),
        Some(bytes.len() as u64)
    );
    assert!(layer.file_mod_date(Path::new("data.bin")).is_some());
    let stats: Vec<_> = observations(&layer)
        .iter()
        .filter_map(|event| match event {
            Observation::Stat {
                len,
                mtime,
                inode,
                nlink,
                phase,
                ..
            } => Some((*len, *mtime, *inode, *nlink, *phase)),
            _ => None,
        })
        .collect();
    assert_eq!(stats.len(), 2);
    assert_eq!(stats[0].0, bytes.len() as u64);
    assert!(stats[0].1.is_some());
    assert!(stats[0].2.is_some());
    assert_eq!(stats[0].3, Some(1));
    assert_eq!(stats[0].4, ReadPhase::ExternalInputBaseline);
    assert_eq!(stats[1].0, bytes.len() as u64);
    assert!(
        !observations(&layer)
            .iter()
            .any(|event| matches!(event, Observation::MetaProbe { .. })),
        "Enabled must keep generic Stat receipts"
    );
    assert!(layer.ledger().edit_admission_available());
    cleanup(&dir);
}

#[test]
fn disabled_size_and_date_seams_record_no_probe_maintenance() {
    let dir = scratch("disabled-scalar");
    let bytes = b"off\n";
    std::fs::write(dir.join("data.bin"), bytes).unwrap();
    let (mut layer, _resolver) = layer_at(&dir, ObservationPolicy::Disabled);
    assert_eq!(
        layer.file_size(Path::new("data.bin")),
        Some(bytes.len() as u64)
    );
    assert!(layer.file_mod_date(Path::new("data.bin")).is_some());
    assert!(observations(&layer).is_empty());
    assert_eq!(layer.ledger().hashed_bytes(), 0);
    cleanup(&dir);
}

#[test]
fn field_sensitive_pdf_import_identity_keeps_full_stat() {
    let dir = scratch("field-sensitive-import-stat");
    let bytes = b"%PDF-1.5\nimport identity\n";
    std::fs::write(dir.join("doc.pdf"), bytes).unwrap();
    let (mut layer, _resolver) = layer_at(&dir, ObservationPolicy::FieldSensitive);
    let identity = layer
        .stat_identity(Path::new("doc.pdf"))
        .expect("import identity");
    assert_eq!(identity.0, bytes.len() as u64);
    let events = observations(&layer);
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, Observation::MetaProbe { .. })),
        "import identity must keep generic Stat"
    );
    let stat = events
        .iter()
        .find_map(|event| match event {
            Observation::Stat {
                len,
                mtime,
                inode,
                nlink,
                phase,
                ..
            } => Some((*len, *mtime, *inode, *nlink, *phase)),
            _ => None,
        })
        .expect("full import stat");
    assert_eq!(stat.0, bytes.len() as u64);
    assert!(stat.1.is_some());
    assert!(stat.2.is_some(), "import keeps inode identity");
    assert_eq!(stat.3, Some(1));
    assert_eq!(stat.4, ReadPhase::ExternalInputBaseline);
    cleanup(&dir);
}

#[test]
fn field_sensitive_scalar_phase_and_single_receipt_for_overlays() {
    use super::observation::MetaProbeKind;
    let dir = scratch("field-sensitive-phase");
    std::fs::write(dir.join("job.aux"), b"disk bytes").unwrap();
    let (mut layer, _resolver) = layer_at(&dir, ObservationPolicy::FieldSensitive);
    layer.install_source(Path::new("mem.tex"), b"overlay".to_vec());
    assert_eq!(layer.file_size(Path::new("mem.tex")), Some(7));
    layer.open_output(0, "job.aux").unwrap();
    layer.write_output(0, b"owned bytes");
    layer.close_output(0);
    assert_eq!(layer.file_size(Path::new("job.aux")), Some(11));

    let probes: Vec<_> = observations(&layer)
        .iter()
        .filter_map(|event| match event {
            Observation::MetaProbe { probe, phase, .. } => Some((*probe, *phase)),
            _ => None,
        })
        .collect();
    assert_eq!(probes.len(), 2, "exactly one receipt per scalar probe");
    assert_eq!(
        probes[0],
        (MetaProbeKind::Size { len: 7 }, ReadPhase::SourceOverlay)
    );
    assert_eq!(probes[1].0, MetaProbeKind::Size { len: 11 });
    assert!(matches!(
        probes[1].1,
        ReadPhase::OwnedOutput { generation } if generation >= 2
    ));
    assert!(
        !observations(&layer)
            .iter()
            .any(|event| matches!(event, Observation::Stat { .. })),
        "no duplicate generic Stat for a scalar probe"
    );
    cleanup(&dir);
}

#[test]
fn field_sensitive_metadata_failure_records_explicit_shape_and_replay_fails_closed() {
    use super::edit::validate_scalar_probe;
    use super::observation::MetaProbeKind;
    use std::os::unix::fs::symlink;
    let dir = scratch("field-sensitive-stat-failure");
    symlink("absent.bin", dir.join("dangling.bin")).unwrap();
    let (mut layer, _resolver) = layer_at(&dir, ObservationPolicy::FieldSensitive);
    assert_eq!(layer.file_size(Path::new("dangling.bin")), None);

    let events = observations(&layer);
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, Observation::Stat { .. })),
        "failure shape must not become a generic Stat"
    );
    let (target, probe) = events
        .iter()
        .find_map(|event| match event {
            Observation::MetaProbe { target, probe, .. } => Some((target, *probe)),
            _ => None,
        })
        .expect("resolved-target metadata failure must be recorded");
    assert_eq!(probe, MetaProbeKind::Unavailable);
    assert_eq!(target.symlink.as_deref(), Some(Path::new("absent.bin")));
    assert!(layer.ledger().edit_admission_available());

    assert_eq!(validate_scalar_probe(target, &probe), Ok(()));
    std::fs::write(dir.join("absent.bin"), b"now present").unwrap();
    let error = validate_scalar_probe(target, &probe).expect_err("recovered metadata must refuse");
    assert_eq!(error.category, "ExternalScalarMetadataRecovered");
    cleanup(&dir);
}

#[test]
fn field_sensitive_scalar_replay_compares_only_actual_selected_field() {
    use super::edit::validate_scalar_probe;
    use super::observation::MetaProbeKind;
    let outside = scratch("field-sensitive-scalar-replay");
    let dir = scratch("field-sensitive-scalar-cwd");
    let path = outside.join("stamp.bin");
    std::fs::write(&path, b"12345678").unwrap();
    let (mut layer, _resolver) = layer_at(&dir, ObservationPolicy::FieldSensitive);
    assert_eq!(layer.file_size(&path), Some(8));
    assert!(layer.file_mod_date(&path).is_some());
    let events: Vec<_> = observations(&layer).to_vec();
    let size = events
        .iter()
        .find_map(|event| match event {
            Observation::MetaProbe {
                target,
                probe: MetaProbeKind::Size { .. },
                ..
            } => Some((target, MetaProbeKind::Size { len: 8 })),
            _ => None,
        })
        .expect("size probe");
    let date = events
        .iter()
        .find_map(|event| match event {
            Observation::MetaProbe {
                target,
                probe: MetaProbeKind::ModDate { mtime },
                ..
            } => Some((target, MetaProbeKind::ModDate { mtime: *mtime })),
            _ => None,
        })
        .expect("date probe");

    // Same length, changed mtime: the size result is unchanged, the date
    // result is not.
    let later = std::time::SystemTime::now() + std::time::Duration::from_secs(3);
    let file = std::fs::OpenOptions::new().write(true).open(&path).unwrap();
    file.set_times(std::fs::FileTimes::new().set_modified(later))
        .unwrap();
    assert_eq!(validate_scalar_probe(size.0, &size.1), Ok(()));
    let error = validate_scalar_probe(date.0, &date.1).expect_err("date change must refuse");
    assert_eq!(error.category, "ExternalScalarDateChanged");

    // Length change refuses the size result even if the mtime moves again.
    std::fs::write(&path, b"1234").unwrap();
    let error = validate_scalar_probe(size.0, &size.1).expect_err("size change must refuse");
    assert_eq!(error.category, "ExternalScalarSizeChanged");
    cleanup(&dir);
    cleanup(&outside);
}

#[test]
fn field_sensitive_scalar_provenance_binds_ancestor_and_leaf_symlinks() {
    use super::edit::validate_scalar_probe;
    use std::os::unix::fs::symlink;
    let dir = scratch("field-sensitive-provenance");
    std::fs::create_dir_all(dir.join("a")).unwrap();
    std::fs::create_dir_all(dir.join("b")).unwrap();
    std::fs::write(dir.join("a/stamp.bin"), b"A").unwrap();
    std::fs::write(dir.join("b/stamp.bin"), b"A").unwrap();
    symlink("a", dir.join("anc")).unwrap();
    let (mut layer, _resolver) = layer_at(&dir, ObservationPolicy::FieldSensitive);
    assert_eq!(layer.file_size(Path::new("anc/stamp.bin")), Some(1));
    let (target, probe) = observations(&layer)
        .iter()
        .find_map(|event| match event {
            Observation::MetaProbe { target, probe, .. } => Some((target.clone(), *probe)),
            _ => None,
        })
        .expect("ancestor-symlink probe");
    assert!(target.symlink.is_none(), "leaf itself is regular");
    assert_eq!(validate_scalar_probe(&target, &probe), Ok(()));

    // Unchanged leaf spelling, retargeted ancestor: same read_link text is
    // absent here, so only fresh canonical resolution can catch this.
    std::fs::remove_file(dir.join("anc")).unwrap();
    symlink("b", dir.join("anc")).unwrap();
    let error =
        validate_scalar_probe(&target, &probe).expect_err("ancestor retarget must refuse");
    assert_eq!(error.category, "ExternalScalarProvenanceChanged");

    // Leaf symlink text change also refuses even with identical bytes/len.
    symlink("a/stamp.bin", dir.join("leaf.bin")).unwrap();
    let (mut layer, _resolver) = layer_at(&dir, ObservationPolicy::FieldSensitive);
    assert_eq!(layer.file_size(Path::new("leaf.bin")), Some(1));
    let (leaf_target, leaf_probe) = observations(&layer)
        .iter()
        .find_map(|event| match event {
            Observation::MetaProbe { target, probe, .. } => Some((target.clone(), *probe)),
            _ => None,
        })
        .expect("leaf-symlink probe");
    assert_eq!(leaf_target.symlink.as_deref(), Some(Path::new("a/stamp.bin")));
    assert_eq!(validate_scalar_probe(&leaf_target, &leaf_probe), Ok(()));
    std::fs::remove_file(dir.join("leaf.bin")).unwrap();
    symlink("b/stamp.bin", dir.join("leaf.bin")).unwrap();
    let error = validate_scalar_probe(&leaf_target, &leaf_probe)
        .expect_err("leaf symlink retarget must refuse");
    assert_eq!(error.category, "ExternalScalarProvenanceChanged");
    cleanup(&dir);
}
