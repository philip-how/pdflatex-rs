//! M3.0: `\pdfglyphtounicode` is format state, not a Host cache.
//!
//! These tests use the public `Vm` API to dump a real `.lfmt` through
//! `store_fmt_file` and reload it through `load_format`, then inspect the
//! restored table.  The live primitive/scanner behavior is covered by the
//! trace suite; this test covers persistence of every value variant and
//! exact-byte keys.

#[path = "support/real_format.rs"]
mod real_format;

use std::fs;
use std::path::PathBuf;

use pdflatex_rs::Vm;
use pdflatex_rs::cmd::BATCH_MODE;
use pdflatex_rs::tounicode::{GlyphToUnicode, GlyphUnicodeValue};

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "pdflatex-rs-glyphtounicode-{tag}-{}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("temp dir");
    dir
}

fn build_map() -> GlyphToUnicode {
    let mut map = GlyphToUnicode::new();
    assert_eq!(map.define(b"A", b"1F600"), None);
    assert_eq!(map.define(b"raw", b"1F600 0041"), None);
    assert!(map.define(b"undefined", b"110000").is_some());
    // The real map has font-qualified keys; keep one here as well.
    assert_eq!(map.define(b"tfm:cmr10/A", b"0041"), None);
    // Exact non-UTF-8 byte key.
    assert_eq!(map.define(b"byte\x80key", b"0042"), None);
    map
}

#[test]
fn warning_terminal_history_invocation_and_truncation_match_pdftex() {
    use std::process::Command;
    let dir = temp_dir("warnings");
    fs::copy(
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/trace/prelude.tex"),
        dir.join("prelude.tex"),
    )
    .unwrap();
    fs::write(
        dir.join("warn.tex"),
        "\\input prelude\n\\pdfglyphtounicode{A}{Z}\\end\n",
    )
    .unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_pdflatex-rs"))
        .current_dir(&dir)
        .args([
            "-ini",
            "-etex",
            "-interaction=nonstopmode",
            "-progname=latex",
            "warn.tex",
        ])
        .output()
        .unwrap();
    assert!(out.status.success());
    let terminal = String::from_utf8_lossy(&out.stdout);
    assert!(terminal.contains("pdfTeX warning: pdftex:"), "{terminal}");
    assert!(!terminal.contains("see the transcript file"), "{terminal}");
    assert!(!terminal.contains("pdfTeX warning: latex:"), "{terminal}");
    fs::write(
        dir.join("long.tex"),
        format!(
            "\\input prelude\n\\pdfglyphtounicode{{A}}{{{}}}\\end\n",
            "Z".repeat(1100)
        ),
    )
    .unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_pdflatex-rs"))
        .current_dir(&dir)
        .args(["-ini", "-etex", "-interaction=nonstopmode", "long.tex"])
        .output()
        .unwrap();
    assert!(out.status.success());
    let log = fs::read(dir.join("long.log")).unwrap();
    assert_eq!(log.iter().filter(|&&b| b == b'Z').count(), 982);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn print_cs_and_sprint_cs_distinguish_the_null_sentinel() {
    let mut vm = Vm::new(BATCH_MODE, true).expect("test startup environment");
    vm.selector = pdflatex_rs::NEW_STRING;
    vm.print_cs(pdflatex_rs::ids::CsId::NONE);
    assert_eq!(vm.string_buf, b"\\IMPOSSIBLE.");
    vm.string_buf.clear();
    vm.sprint_cs(pdflatex_rs::ids::CsId::NONE);
    assert_eq!(vm.string_buf, b"???");
}

#[test]
fn real_format_dump_and_reload_preserves_every_map_variant() {
    let dir = temp_dir("dump");
    let base = dir.join("mapfmt");
    let name = base.to_string_lossy().into_owned();
    let expected = build_map();

    let mut vm = Vm::new(BATCH_MODE, true).expect("test startup environment");
    vm.job_name = name.clone();
    vm.pdf.glyph_to_unicode = expected.clone();
    vm.store_fmt_file();

    let path = PathBuf::from(format!("{name}.lfmt"));
    assert!(path.is_file(), "format file was not written at {path:?}");
    let bytes = fs::read(&path).expect("read format");
    assert_eq!(&bytes[..8], b"LRSFMT01");
    assert_eq!(
        u32::from_le_bytes(bytes[8..12].try_into().unwrap()),
        34,
        "combined persistent map must use format schema 34"
    );

    let mut loaded = Vm::new(BATCH_MODE, true).expect("test startup environment");
    loaded.load_format(&name).expect("reload format");
    assert_eq!(loaded.pdf.glyph_to_unicode, expected);
    assert_eq!(
        loaded.pdf.glyph_to_unicode.get(b"A"),
        Some(&GlyphUnicodeValue::Numeric(0x1F600))
    );
    assert_eq!(
        loaded.pdf.glyph_to_unicode.get(b"raw"),
        Some(&GlyphUnicodeValue::RawHex(b"1F6000041".to_vec()))
    );
    assert_eq!(
        loaded.pdf.glyph_to_unicode.get(b"undefined"),
        Some(&GlyphUnicodeValue::Undefined)
    );
    assert_eq!(
        loaded.pdf.glyph_to_unicode.get(b"tfm:cmr10/A"),
        Some(&GlyphUnicodeValue::Numeric(0x41))
    );
    assert_eq!(
        loaded.pdf.glyph_to_unicode.get(b"byte\x80key"),
        Some(&GlyphUnicodeValue::Numeric(0x42))
    );
    assert_eq!(loaded.pdf.glyph_to_unicode.len(), 5);

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn reloaded_format_can_define_and_replace_entries() {
    let dir = temp_dir("mutate");
    let base = dir.join("mapfmt");
    let name = base.to_string_lossy().into_owned();

    let mut vm = Vm::new(BATCH_MODE, true).expect("test startup environment");
    vm.job_name = name.clone();
    assert_eq!(vm.pdf.glyph_to_unicode.define(b"A", b"0041"), None);
    vm.store_fmt_file();

    let mut loaded = Vm::new(BATCH_MODE, true).expect("test startup environment");
    loaded.load_format(&name).expect("reload format");
    assert_eq!(
        loaded.pdf.glyph_to_unicode.get(b"A"),
        Some(&GlyphUnicodeValue::Numeric(0x41))
    );
    assert_eq!(loaded.pdf.glyph_to_unicode.define(b"A", b"0042"), None);
    assert_eq!(
        loaded.pdf.glyph_to_unicode.get(b"A"),
        Some(&GlyphUnicodeValue::Numeric(0x42))
    );
    // Out-of-range still replaces with Undefined after a reload.
    assert!(
        loaded
            .pdf
            .glyph_to_unicode
            .define(b"A", b"110000")
            .is_some()
    );
    assert_eq!(
        loaded.pdf.glyph_to_unicode.get(b"A"),
        Some(&GlyphUnicodeValue::Undefined)
    );

    let _ = fs::remove_dir_all(&dir);
}

#[test]
#[ignore = "requires LRS_REAL_FORMAT pointing at a fresh pdflatex.lfmt"]
fn real_pdflatex_format_preserves_glyph_map_and_resets_object_runtime() {
    let path = real_format::path();
    let mut vm = Vm::new(BATCH_MODE, true).expect("test startup environment");
    vm.load_format(&path).expect("load real pdflatex format");
    assert_eq!(
        vm.pdf.glyph_to_unicode.len(),
        5617,
        "real format glyph map changed"
    );
    let mut numeric = 0;
    let mut raw_hex = 0;
    let mut undefined = 0;
    let mut qualified = 0;
    for (name, value) in vm.pdf.glyph_to_unicode.entries() {
        match value {
            GlyphUnicodeValue::Numeric(_) => numeric += 1,
            GlyphUnicodeValue::RawHex(_) => raw_hex += 1,
            GlyphUnicodeValue::Undefined => undefined += 1,
        }
        if name.starts_with(b"tfm:") {
            qualified += 1;
        }
    }
    assert_eq!((numeric, raw_hex, undefined), (5404, 213, 0));
    assert_eq!(qualified, 953);
    // The real format contains no user PDF objects; runtime counters and
    // emitted state start fresh, while the persistent table itself is intact.
    assert!(vm.state.pdf_objects.is_empty());
    assert_eq!(vm.state.pdf_objects.last_obj(), 0);
    assert!(vm.state.pdf_images.is_empty());
    assert_eq!(vm.state.pdf_images.count(), 0);
    assert_eq!(vm.state.pdf_images.last(), 0);
}
