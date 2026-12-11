//! Real Beamer/PGF transparency fixtures.
//!
//! These tests need a genuine format built by this engine and a pinned
//! pdfLaTeX oracle.  They are ignored in normal runs; invoke explicitly:
//!
//! ```text
//! LRS_REAL_FORMAT=/path/pdflatex.lfmt \
//! cargo test -p pdflatex-rs --test beamer -- --ignored --nocapture
//! ```
//!
//! `scripts/pdf-verify.py` checks page count, MediaBox, decompressed content
//! streams and the 144 dpi raster; `pdf-fonts.py` checks font identity,
//! encodings, widths and ToUnicode.  The source deliberately sets
//! `\pdfobjcompresslevel=0` before `\documentclass` so the pinned pdfTeX
//! oracle and pdflatex-rs agree on source object numbers.  The pilot case uses
//! pdfTeX's default object streams, where PGF's `/pgfsmask<object-number>`
//! names are compression-dependent aliases; see
//! `docs/trial/M3-BEAMER-TRANSPARENCY.md`.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("repository root")
}

fn run_checker(script: &str, ours: &Path, oracle: &Path) {
    let out = Command::new("python3")
        .arg(repo_root().join("scripts").join(script))
        .arg(ours)
        .arg(oracle)
        .output()
        .expect("run checker");
    assert!(
        out.status.success(),
        "{script} failed:\n{}\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
}

/// The source query strings are the contract: PGF names the mask from the
/// form object number and installs it once per fading, not once per use.
const EXPECTED_INSTALLS: [&str; 6] = [
    "BEAMER-MASK-INSTALL name=beamer@belowframetitlemask before=21",
    "BEAMER-MASK-INSTALL name=beamer@belowframetitlemask after=22",
    "BEAMER-MASK-INSTALL name=bmb@shadowmask307.28987pt30.81497pt before=33",
    "BEAMER-MASK-INSTALL name=bmb@shadowmask307.28987pt30.81497pt after=34",
    "BEAMER-MASK-INSTALL name=myfade before=34",
    "BEAMER-MASK-INSTALL name=myfade after=66",
];

#[test]
#[ignore = "requires LRS_REAL_FORMAT and the committed default-compression beamer oracle"]
fn real_beamer_default_object_streams_keep_mask_object_numbers() {
    let format = std::env::var("LRS_REAL_FORMAT").expect("set LRS_REAL_FORMAT");
    let dir = std::env::temp_dir().join(format!("lrs-beamer-objstm-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("create fixture dir");
    fs::copy(
        repo_root().join("crates/pdflatex-rs/tests/beamer/pgf-transparency-title-default.tex"),
        dir.join("pgf-transparency-title-default.tex"),
    )
    .expect("copy beamer fixture");

    let out = Command::new(env!("CARGO_BIN_EXE_pdflatex-rs"))
        .current_dir(&dir)
        .args([
            &format!("-fmt={format}"),
            "-interaction=nonstopmode",
            "pgf-transparency-title-default.tex",
        ])
        .output()
        .expect("run pdflatex-rs");
    let log = fs::read_to_string(dir.join("pgf-transparency-title-default.log"))
        .expect("beamer fixture log");
    assert!(
        out.status.success()
            && !log.contains("Emergency stop")
            && !log.lines().any(|l| l.starts_with('!')),
        "default beamer fixture failed:\n{}\n{log}",
        String::from_utf8_lossy(&out.stderr)
    );
    let installs: Vec<&str> = log
        .lines()
        .filter(|line| line.starts_with("BEAMER-MASK-INSTALL"))
        .collect();
    assert_eq!(
        installs.as_slice(),
        [
            "BEAMER-MASK-INSTALL name=beamer@belowframetitlemask before=22",
            "BEAMER-MASK-INSTALL name=beamer@belowframetitlemask after=23",
            "BEAMER-MASK-INSTALL name=bmb@shadowmask307.28987pt30.81497pt before=34",
            "BEAMER-MASK-INSTALL name=bmb@shadowmask307.28987pt30.81497pt after=35",
            "BEAMER-MASK-INSTALL name=myfade before=35",
            "BEAMER-MASK-INSTALL name=myfade after=67",
        ],
        "object-stream mask object numbers differ:\n{log}"
    );

    let pdf = dir.join("pgf-transparency-title-default.pdf");
    let oracle = repo_root()
        .join("crates/pdflatex-rs/tests/beamer/oracle/pgf-transparency-title-default.pdf");
    run_checker("pdf-verify.py", &pdf, &oracle);
    run_checker("pdf-fonts.py", &pdf, &oracle);
    let aux = fs::read(dir.join("pgf-transparency-title-default.aux"))
        .expect("beamer fixture aux");
    let oracle_aux = fs::read(
        repo_root()
            .join("crates/pdflatex-rs/tests/beamer/oracle/pgf-transparency-title-default.aux"),
    )
    .expect("read beamer oracle aux");
    assert_eq!(aux, oracle_aux, "beamer auxiliary file differs");

    let facts = Command::new("python3")
        .args([
            "-c",
            r#"
import pikepdf, sys
pdf = pikepdf.open(sys.argv[1])
assert any(
    isinstance(obj, pikepdf.Stream) and obj.get('/Type') == '/ObjStm'
    for obj in (pdf.get_object((i, 0)) for i in range(1, int(pdf.trailer.Size)))
)
streams = " ".join(
    pdf.get_object(page.objgen).get('/Contents').read_bytes().decode('latin1')
    for page in pdf.pages
)
for name in ('/pgfsmask23', '/pgfsmask35', '/pgfsmask67'):
    assert name + ' gs' in streams, (name, streams)
for number in (23, 35, 67):
    obj = pdf.get_object((number, 0))
    assert isinstance(obj, pikepdf.Stream), number
    assert str(obj.get('/Subtype')) == '/Form', number
    group = obj.get('/Group')
    assert str(group.get('/S')) == '/Transparency', number
    assert str(group.get('/CS')) == '/DeviceGray', number
print("default object-stream masks", 23, 35, 67)
"#,
            pdf.to_str().unwrap(),
        ])
        .output()
        .expect("inspect default beamer PDF");
    assert!(
        facts.status.success(),
        "default beamer PDF inspection failed:\n{}\n{}",
        String::from_utf8_lossy(&facts.stdout),
        String::from_utf8_lossy(&facts.stderr)
    );
}
#[test]
#[ignore = "requires LRS_REAL_FORMAT and the committed beamer transparency oracle"]
fn real_beamer_title_transparency_mask_lifecycle_is_source_exact() {
    let format = std::env::var("LRS_REAL_FORMAT").expect("set LRS_REAL_FORMAT");
    let dir = std::env::temp_dir().join(format!("lrs-beamer-pgf-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("create fixture dir");
    fs::copy(
        repo_root().join("crates/pdflatex-rs/tests/beamer/pgf-transparency-title.tex"),
        dir.join("pgf-transparency-title.tex"),
    )
    .expect("copy beamer fixture");

    let out = Command::new(env!("CARGO_BIN_EXE_pdflatex-rs"))
        .current_dir(&dir)
        .args([
            &format!("-fmt={format}"),
            "-interaction=nonstopmode",
            "pgf-transparency-title.tex",
        ])
        .output()
        .expect("run pdflatex-rs");
    let log =
        fs::read_to_string(dir.join("pgf-transparency-title.log")).expect("beamer fixture log");
    assert!(
        out.status.success()
            && !log.contains("Emergency stop")
            && !log.lines().any(|l| l.starts_with('!')),
        "beamer fixture failed:\n{}\n{log}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(
        log.contains("Output written on pgf-transparency-title.pdf (2 pages,"),
        "beamer fixture did not write two pages:\n{log}"
    );
    let installs: Vec<&str> = log
        .lines()
        .filter(|line| line.starts_with("BEAMER-MASK-INSTALL"))
        .collect();
    assert_eq!(
        installs.as_slice(),
        EXPECTED_INSTALLS,
        "PGF mask installation/query sequence differs:\n{log}"
    );

    let pdf = dir.join("pgf-transparency-title.pdf");
    let oracle =
        repo_root().join("crates/pdflatex-rs/tests/beamer/oracle/pgf-transparency-title.pdf");
    run_checker("pdf-verify.py", &pdf, &oracle);
    run_checker("pdf-fonts.py", &pdf, &oracle);
    let aux = fs::read(dir.join("pgf-transparency-title.aux")).expect("beamer fixture aux");
    let oracle_aux = fs::read(
        repo_root().join("crates/pdflatex-rs/tests/beamer/oracle/pgf-transparency-title.aux"),
    )
    .expect("read beamer oracle aux");
    assert_eq!(aux, oracle_aux, "beamer auxiliary file differs");

    let facts = Command::new("python3")
        .args([
            "-c",
            r#"
import fitz, sys
doc = fitz.open(sys.argv[1])
print("pages", doc.page_count)
for index in range(doc.page_count):
    stream = doc[index].read_contents().decode("latin1")
    print("page", index, "mask66", stream.count("/pgfsmask66 gs"),
          "mask22", stream.count("/pgfsmask22 gs"))
for number in (22, 34, 66):
    body = " ".join(doc.xref_object(number).split())
    assert "/Group << /S /Transparency /CS /DeviceGray >>" in body, body
    assert "/Type /XObject" in body and "/Subtype /Form" in body, body
    kind, value = doc.xref_get_key(number, "Resources")
    assert kind == "xref", (number, kind, value)
    resources = " ".join(doc.xref_object(int(value.split()[0])).split())
    print("form", number, "xobject", "/XObject" in resources)
print("done")
"#,
        ])
        .arg(&pdf)
        .output()
        .expect("inspect beamer PDF");
    assert!(
        facts.status.success(),
        "beamer PDF inspection failed:\n{}",
        String::from_utf8_lossy(&facts.stderr)
    );
    let facts = String::from_utf8_lossy(&facts.stdout);
    assert!(
        facts.contains("page 1 mask66 2 mask22 1"),
        "adjacent fading reuse is not visible on page 2:\n{facts}"
    );
    assert!(
        facts.contains("form 66 xobject True"),
        "the reused fading mask has no nested form:\n{facts}"
    );
    let _ = fs::remove_dir_all(dir);
}
