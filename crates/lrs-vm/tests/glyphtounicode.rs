//! M3.0: `\pdfglyphtounicode` is format state, not a Host cache.
//!
//! These tests use the public `Vm` API to dump a real `.lfmt` through
//! `store_fmt_file` and reload it through `load_format`, then inspect the
//! restored table.  The live primitive/scanner behavior is covered by the
//! trace suite; this test covers persistence of every value variant and
//! exact-byte keys.

use std::fs;
use std::path::PathBuf;

use lrs_vm::cmd::BATCH_MODE;
use lrs_vm::tounicode::{GlyphToUnicode, GlyphUnicodeValue};
use lrs_vm::Vm;

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "lrs-vm-glyphtounicode-{tag}-{}",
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
fn real_format_dump_and_reload_preserves_every_map_variant() {
    let dir = temp_dir("dump");
    let base = dir.join("mapfmt");
    let name = base.to_string_lossy().into_owned();
    let expected = build_map();

    let mut vm = Vm::new(BATCH_MODE, true);
    vm.job_name = name.clone();
    vm.pdf.glyph_to_unicode = expected.clone();
    vm.store_fmt_file();

    let path = PathBuf::from(format!("{name}.lfmt"));
    assert!(path.is_file(), "format file was not written at {path:?}");
    let bytes = fs::read(&path).expect("read format");
    assert_eq!(&bytes[..8], b"LRSFMT01");
    assert_eq!(
        u32::from_le_bytes(bytes[8..12].try_into().unwrap()),
        14,
        "M3.0 persistent map must use format schema 14"
    );

    let mut loaded = Vm::new(BATCH_MODE, true);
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

    let mut vm = Vm::new(BATCH_MODE, true);
    vm.job_name = name.clone();
    assert_eq!(vm.pdf.glyph_to_unicode.define(b"A", b"0041"), None);
    vm.store_fmt_file();

    let mut loaded = Vm::new(BATCH_MODE, true);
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
    assert!(loaded
        .pdf
        .glyph_to_unicode
        .define(b"A", b"110000")
        .is_some());
    assert_eq!(
        loaded.pdf.glyph_to_unicode.get(b"A"),
        Some(&GlyphUnicodeValue::Undefined)
    );

    let _ = fs::remove_dir_all(&dir);
}
