//! pdfTeX's `GlyphToUnicode` table (`pdftexdir/tounicode.c`).
//!
//! `deftounicode` (tounicode.c:61-131) is an immediate, global map update.
//! Keys are the exact bytes of the first argument; they are never normalised
//! or lower-cased, and font-qualified names such as `tfm:cmr10/A` are
//! ordinary keys.  The value has three shapes, matching the C representation
//! in `glyph_unicode_entry`:
//!
//! - `Numeric(u32)` for one all-uppercase-hex token in `[0, 0x10FFFF]`,
//!   including surrogate code points.  ToUnicode emission later turns this
//!   into UTF-16BE (`utf16be_str`, tounicode.c:171-188): `1F600` becomes
//!   `D83D DE00`.
//! - `RawHex(Vec<u8>)` for a value containing an ASCII space.  The stored
//!   bytes are the exact uppercase hex digits with every space removed.
//!   They are *not* Unicode scalar values or UTF-16 code units: pdfTeX
//!   writes them verbatim between `<` and `>`, so `1F600 0041` is the
//!   nine-digit string `1F6000041`.
//! - `Undefined` for a syntactically valid numeric value above U+10FFFF.
//!   The entry is still present (and replaces an earlier value), exactly as
//!   `deftounicode` sets `UNI_UNDEF` after its range warning.
//!
//! Invalid input (empty name, `.notdef`, empty value, lower-case or other
//! non-hex bytes) warns and leaves the previous entry untouched.  The table
//! is global across groups and is serialized in the format snapshot.

use std::collections::BTreeMap;
use std::sync::Arc;

/// One `glyph_unicode_entry` value (tounicode.c:20-24, 110-128).
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum GlyphUnicodeValue {
    /// `code >= 0`: a numeric Unicode value; emission is UTF-16BE.
    Numeric(u32),
    /// `UNI_STRING`: exact uppercase hexadecimal digits with spaces removed.
    /// The digit count may be odd (`1 2` stores `12`).
    RawHex(#[serde(deserialize_with = "crate::snapshot::de_byte_vec")] Vec<u8>),
    /// `UNI_UNDEF`: the numeric value was above `0x10FFFF`.
    Undefined,
}

/// Warning produced while parsing one `\pdfglyphtounicode` assignment.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GlyphMapWarning {
    /// `deftounicode`'s `ToUnicode: invalid parameter(s)` warning.
    Invalid { name: Vec<u8>, value: Vec<u8> },
    /// `deftounicode`'s `ToUnicode: value out of range` warning.
    OutOfRange { value: u64 },
}

impl GlyphMapWarning {
    /// The exact bytes of pdfTeX's warning body (after `pdfTeX warning:
    /// <progname>: `).  `tounicode.c:91,122`.
    pub fn message(&self) -> Vec<u8> {
        match self {
            GlyphMapWarning::Invalid { name, value } => {
                let mut out = b"ToUnicode: invalid parameter(s): `".to_vec();
                out.extend_from_slice(name);
                out.extend_from_slice(b"' => `");
                out.extend_from_slice(value);
                out.push(b'\'');
                out
            }
            GlyphMapWarning::OutOfRange { value } => {
                format!("ToUnicode: value out of range [0,10FFFF]: {value:X}").into_bytes()
            }
        }
    }
}

fn de_glyph_entries<'de, D>(
    deserializer: D,
) -> Result<BTreeMap<Vec<u8>, GlyphUnicodeValue>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    struct EntriesVisitor;
    impl<'de> serde::de::Visitor<'de> for EntriesVisitor {
        type Value = BTreeMap<Vec<u8>, GlyphUnicodeValue>;

        fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str("a map of glyph names to unicode values")
        }

        fn visit_map<A: serde::de::MapAccess<'de>>(
            self,
            mut map: A,
        ) -> Result<Self::Value, A::Error> {
            // The serializer writes these in key order. Collect first so
            // BTreeMap can build bulk nodes from the sorted entries.
            let mut entries = Vec::new();
            while let Some((crate::snapshot::BulkByteVec(k), v)) = map.next_entry()? {
                entries.push((k, v));
            }
            Ok(entries.into_iter().collect())
        }
    }
    deserializer.deserialize_map(EntriesVisitor)
}

#[derive(Clone, Debug)]
struct PackedGlyphEntry {
    start: u32,
    len: u32,
    value: GlyphUnicodeValue,
}

#[derive(Clone, Debug)]
struct PackedGlyphToUnicode {
    key_bytes: Vec<u8>,
    entries: Vec<PackedGlyphEntry>,
}

impl PackedGlyphToUnicode {
    #[inline]
    fn key_slice(&self, entry: &PackedGlyphEntry) -> &[u8] {
        let s = entry.start as usize;
        &self.key_bytes[s..s + entry.len as usize]
    }

    fn get(&self, name: &[u8]) -> Option<&GlyphUnicodeValue> {
        let idx = self
            .entries
            .binary_search_by(|e| self.key_slice(e).cmp(name))
            .ok()?;
        Some(&self.entries[idx].value)
    }

    fn has_prefix(&self, prefix: &[u8]) -> bool {
        let idx = self.entries.partition_point(|e| self.key_slice(e) < prefix);
        self.entries
            .get(idx)
            .is_some_and(|e| self.key_slice(e).starts_with(prefix))
    }

    fn to_btree(&self) -> BTreeMap<Vec<u8>, GlyphUnicodeValue> {
        self.entries
            .iter()
            .map(|e| (self.key_slice(e).to_vec(), e.value.clone()))
            .collect()
    }
}

#[derive(Clone, Debug)]
enum GlyphStorage {
    Owned(BTreeMap<Vec<u8>, GlyphUnicodeValue>),
    Packed(Arc<PackedGlyphToUnicode>),
}

/// The global glyph-name to Unicode table (`glyph_unicode_tree`).
#[derive(Clone, Debug)]
pub struct GlyphToUnicode {
    storage: GlyphStorage,
}

impl Default for GlyphToUnicode {
    fn default() -> Self {
        Self {
            storage: GlyphStorage::Owned(BTreeMap::new()),
        }
    }
}

impl PartialEq for GlyphToUnicode {
    fn eq(&self, other: &Self) -> bool {
        self.len() == other.len() && self.entries().eq(other.entries())
    }
}

impl Eq for GlyphToUnicode {}

impl serde::Serialize for GlyphToUnicode {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeMap;
        let mut map = serializer.serialize_map(Some(self.len()))?;
        for (k, v) in self.entries() {
            map.serialize_entry(k, v)?;
        }
        map.end()
    }
}

impl<'de> serde::Deserialize<'de> for GlyphToUnicode {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        de_glyph_entries(deserializer).map(|entries| Self {
            storage: GlyphStorage::Owned(entries),
        })
    }
}

enum GlyphEntriesIter<'a> {
    Owned(std::collections::btree_map::Iter<'a, Vec<u8>, GlyphUnicodeValue>),
    Packed {
        key_bytes: &'a [u8],
        iter: std::slice::Iter<'a, PackedGlyphEntry>,
    },
}

impl<'a> Iterator for GlyphEntriesIter<'a> {
    type Item = (&'a [u8], &'a GlyphUnicodeValue);

    #[inline]
    fn next(&mut self) -> Option<Self::Item> {
        match self {
            GlyphEntriesIter::Owned(it) => it.next().map(|(k, v)| (k.as_slice(), v)),
            GlyphEntriesIter::Packed { key_bytes, iter } => iter.next().map(|e| {
                let s = e.start as usize;
                (&key_bytes[s..s + e.len as usize], &e.value)
            }),
        }
    }
}

impl GlyphToUnicode {
    pub fn new() -> Self {
        Self::default()
    }

    pub(crate) fn read_format(
        reader: &mut crate::dump::SliceBincodeReader<'_>,
    ) -> bincode::Result<Self> {
        let count = reader.sequence_len(12)?;
        if count == 0 {
            return Ok(Self::default());
        }
        let mut buf = reader.remaining();
        let start_len = buf.len();

        #[inline(always)]
        fn take<'a>(buf: &mut &'a [u8], n: usize) -> bincode::Result<&'a [u8]> {
            if n > buf.len() {
                return Err(Box::new(bincode::ErrorKind::Io(std::io::Error::from(
                    std::io::ErrorKind::UnexpectedEof,
                ))));
            }
            let (head, tail) = buf.split_at(n);
            *buf = tail;
            Ok(head)
        }

        #[inline(always)]
        fn read_u32(buf: &mut &[u8]) -> bincode::Result<u32> {
            Ok(u32::from_le_bytes(take(buf, 4)?.try_into().unwrap()))
        }

        #[inline(always)]
        fn read_u64(buf: &mut &[u8]) -> bincode::Result<u64> {
            Ok(u64::from_le_bytes(take(buf, 8)?.try_into().unwrap()))
        }

        let mut key_bytes = Vec::with_capacity(count.saturating_mul(10));
        let mut entries: Vec<PackedGlyphEntry> = Vec::with_capacity(count);
        let mut sorted = true;

        for _ in 0..count {
            let klen = usize::try_from(read_u64(&mut buf)?)
                .map_err(|_| Box::new(bincode::ErrorKind::SizeLimit))?;
            let kslice = take(&mut buf, klen)?;
            let start = key_bytes.len();
            if klen > u32::MAX as usize - start {
                return Err(Box::new(bincode::ErrorKind::Custom(
                    "glyph_to_unicode key table overflow".to_string(),
                )));
            }
            if sorted {
                if let Some(prev) = entries.last() {
                    let ps = prev.start as usize;
                    if &key_bytes[ps..ps + prev.len as usize] >= kslice {
                        sorted = false;
                    }
                }
            }
            key_bytes.extend_from_slice(kslice);
            let tag = read_u32(&mut buf)?;
            let value = match tag {
                0 => GlyphUnicodeValue::Numeric(read_u32(&mut buf)?),
                1 => {
                    let vlen = usize::try_from(read_u64(&mut buf)?)
                        .map_err(|_| Box::new(bincode::ErrorKind::SizeLimit))?;
                    GlyphUnicodeValue::RawHex(take(&mut buf, vlen)?.to_vec())
                }
                2 => GlyphUnicodeValue::Undefined,
                other => {
                    return Err(Box::new(bincode::ErrorKind::Custom(format!(
                        "invalid GlyphUnicodeValue tag {other}"
                    ))));
                }
            };
            entries.push(PackedGlyphEntry {
                start: start as u32,
                len: klen as u32,
                value,
            });
        }
        let consumed = start_len - buf.len();
        let _ = reader.take_slice(consumed)?;

        if sorted {
            Ok(Self {
                storage: GlyphStorage::Packed(Arc::new(PackedGlyphToUnicode {
                    key_bytes,
                    entries,
                })),
            })
        } else {
            let mut map = BTreeMap::new();
            for e in entries {
                let s = e.start as usize;
                map.insert(key_bytes[s..s + e.len as usize].to_vec(), e.value);
            }
            Ok(Self {
                storage: GlyphStorage::Owned(map),
            })
        }
    }

    fn entries_mut(&mut self) -> &mut BTreeMap<Vec<u8>, GlyphUnicodeValue> {
        if let GlyphStorage::Packed(packed) = &self.storage {
            let map = packed.to_btree();
            self.storage = GlyphStorage::Owned(map);
        }
        match &mut self.storage {
            GlyphStorage::Owned(map) => map,
            GlyphStorage::Packed(_) => unreachable!(),
        }
    }

    pub fn len(&self) -> usize {
        match &self.storage {
            GlyphStorage::Owned(m) => m.len(),
            GlyphStorage::Packed(p) => p.entries.len(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Exact-byte lookup.  The future font writer applies its own
    /// `tfm:<font>/<glyph>`, suffix-stripping and `uniXXXX` fallbacks; this
    /// API deliberately only exposes the stored keys.
    pub fn get(&self, name: &[u8]) -> Option<&GlyphUnicodeValue> {
        match &self.storage {
            GlyphStorage::Owned(m) => m.get(name),
            GlyphStorage::Packed(p) => p.get(name),
        }
    }

    pub(crate) fn has_prefix(&self, prefix: &[u8]) -> bool {
        use std::ops::Bound::{Included, Unbounded};

        match &self.storage {
            GlyphStorage::Owned(m) => m
                .range::<[u8], _>((Included(prefix), Unbounded))
                .next()
                .is_some_and(|(name, _)| name.starts_with(prefix)),
            GlyphStorage::Packed(p) => p.has_prefix(prefix),
        }
    }

    /// All entries in exact-byte key order.
    pub fn entries(&self) -> impl Iterator<Item = (&[u8], &GlyphUnicodeValue)> {
        match &self.storage {
            GlyphStorage::Owned(m) => GlyphEntriesIter::Owned(m.iter()),
            GlyphStorage::Packed(p) => GlyphEntriesIter::Packed {
                key_bytes: &p.key_bytes,
                iter: p.entries.iter(),
            },
        }
    }

    /// `deftounicode` (tounicode.c:61-131).  Returns the warning pdfTeX
    /// prints, if any.  Invalid input does not modify the table; an
    /// out-of-range numeric value replaces the old entry with `Undefined`.
    pub fn define(&mut self, name: &[u8], value: &[u8]) -> Option<GlyphMapWarning> {
        // makecstring()/strlen(): C strings stop at the first NUL byte.
        let name = c_string(name);
        let value = c_string(value);

        // tounicode.c:75-79: skip leading spaces and trim trailing spaces
        // for the validity scan only.  The warning still prints `p` (after
        // leading spaces) up to the C string's NUL, including trailing
        // spaces.
        let mut start = 0;
        while value.get(start) == Some(&b' ') {
            start += 1;
        }
        let p = &value[start..];
        let mut l = p.len();
        while l > 0 && p[l - 1] == b' ' {
            l -= 1;
        }

        // tounicode.c:80-88: only upper-case A-F and digits are hex; an
        // internal space makes this a raw string; anything else is invalid.
        let mut valid_unistr = 1u8;
        for &b in &p[..l] {
            if b == b' ' {
                valid_unistr = 2;
            } else if !is_xdigit(b) {
                valid_unistr = 0;
                break;
            }
        }

        // tounicode.c:89-93.  Empty name, `.notdef`, empty value and
        // malformed value all warn and leave the old entry intact.
        if l == 0 || valid_unistr == 0 || name.is_empty() || name == b".notdef" {
            return Some(GlyphMapWarning::Invalid {
                name: name.to_vec(),
                value: p.to_vec(),
            });
        }

        if valid_unistr == 2 {
            // tounicode.c:110-117: copy p to buf2 ignoring every space.
            let raw: Vec<u8> = p.iter().copied().filter(|&b| b != b' ').collect();
            self.entries_mut()
                .insert(name.to_vec(), GlyphUnicodeValue::RawHex(raw));
            return None;
        }

        // tounicode.c:118-128: sscanf("%lX").  glibc saturates an
        // overflowing unsigned long at ULONG_MAX; the warning prints that
        // saturated value, so use the same 64-bit ceiling here.
        let numeric = parse_hex_saturating(&p[..l]);
        if numeric > 0x10FFFF {
            self.entries_mut()
                .insert(name.to_vec(), GlyphUnicodeValue::Undefined);
            Some(GlyphMapWarning::OutOfRange { value: numeric })
        } else {
            self.entries_mut()
                .insert(name.to_vec(), GlyphUnicodeValue::Numeric(numeric as u32));
            None
        }
    }
}

fn c_string(bytes: &[u8]) -> &[u8] {
    match bytes.iter().position(|&b| b == 0) {
        Some(end) => &bytes[..end],
        None => bytes,
    }
}

fn is_xdigit(b: u8) -> bool {
    b.is_ascii_digit() || (b'A'..=b'F').contains(&b)
}

fn parse_hex_saturating(digits: &[u8]) -> u64 {
    let mut value = 0u64;
    for &b in digits {
        let digit = match b {
            b'0'..=b'9' => b - b'0',
            b'A'..=b'F' => b - b'A' + 10,
            _ => unreachable!("validated as an upper-case hex digit"),
        } as u64;
        value = value
            .checked_mul(16)
            .and_then(|v| v.checked_add(digit))
            .unwrap_or(u64::MAX);
    }
    value
}

#[cfg(test)]
mod tests {
    use super::*;

    fn defined(map: &GlyphToUnicode, name: &[u8]) -> GlyphUnicodeValue {
        map.get(name).cloned().expect("entry")
    }

    #[test]
    fn numeric_values_match_pdftex() {
        let mut map = GlyphToUnicode::new();
        assert_eq!(map.define(b"A", b"0041"), None);
        assert_eq!(defined(&map, b"A"), GlyphUnicodeValue::Numeric(0x41));
        assert_eq!(map.define(b"smile", b"1F600"), None);
        assert_eq!(defined(&map, b"smile"), GlyphUnicodeValue::Numeric(0x1F600));
        // A single surrogate is accepted as a numeric value; the writer
        // later emits it as <D800>.
        assert_eq!(map.define(b"surrogate", b"D800"), None);
        assert_eq!(
            defined(&map, b"surrogate"),
            GlyphUnicodeValue::Numeric(0xD800)
        );
        // Leading zeroes and arbitrarily many digits are still one numeric
        // token; trailing spaces are trimmed for the scan.
        assert_eq!(map.define(b"long", b"00000000000000000000041"), None);
        assert_eq!(defined(&map, b"long"), GlyphUnicodeValue::Numeric(0x41));
        assert_eq!(map.define(b"space", b" 0041 "), None);
        assert_eq!(defined(&map, b"space"), GlyphUnicodeValue::Numeric(0x41));
    }

    #[test]
    fn raw_hex_is_the_exact_digit_string_not_utf16_units() {
        let mut map = GlyphToUnicode::new();
        assert_eq!(map.define(b"A", b"0041 00"), None);
        assert_eq!(
            defined(&map, b"A"),
            GlyphUnicodeValue::RawHex(b"004100".to_vec())
        );
        assert_eq!(map.define(b"B", b"1F600 0041"), None);
        assert_eq!(
            defined(&map, b"B"),
            GlyphUnicodeValue::RawHex(b"1F6000041".to_vec())
        );
        assert_eq!(map.define(b"C", b"1 2"), None);
        assert_eq!(
            defined(&map, b"C"),
            GlyphUnicodeValue::RawHex(b"12".to_vec())
        );
        assert_eq!(map.define(b"D", b"0041  0042"), None);
        assert_eq!(
            defined(&map, b"D"),
            GlyphUnicodeValue::RawHex(b"00410042".to_vec())
        );
        // The oracle's cmex file uses surrogate-pair-looking raw strings.
        assert_eq!(map.define(b"Digamma", b"D875 DFCB"), None);
        assert_eq!(
            defined(&map, b"Digamma"),
            GlyphUnicodeValue::RawHex(b"D875DFCB".to_vec())
        );
    }

    #[test]
    fn invalid_values_warn_and_preserve_the_previous_entry() {
        let mut map = GlyphToUnicode::new();
        assert_eq!(map.define(b"A", b"0041"), None);
        let warning = map.define(b"A", b"abcd").expect("lower-case warning");
        assert_eq!(
            warning,
            GlyphMapWarning::Invalid {
                name: b"A".to_vec(),
                value: b"abcd".to_vec()
            }
        );
        assert_eq!(defined(&map, b"A"), GlyphUnicodeValue::Numeric(0x41));
        assert!(map.define(b"A", b"").is_some());
        assert_eq!(defined(&map, b"A"), GlyphUnicodeValue::Numeric(0x41));
        assert!(map.define(b"A", b"ZZZZ").is_some());
        assert_eq!(defined(&map, b"A"), GlyphUnicodeValue::Numeric(0x41));
        // A tab is not the ASCII space that selects a raw string.
        assert!(map.define(b"A", b"0041\t0042").is_some());
        assert_eq!(defined(&map, b"A"), GlyphUnicodeValue::Numeric(0x41));
    }

    #[test]
    fn invalid_warning_keeps_leading_trimmed_and_trailing_spaces() {
        let mut map = GlyphToUnicode::new();
        let warning = map.define(b"A", b"  abcd  ").expect("warning");
        assert_eq!(
            warning,
            GlyphMapWarning::Invalid {
                name: b"A".to_vec(),
                value: b"abcd  ".to_vec()
            }
        );
        assert_eq!(
            warning.message(),
            b"ToUnicode: invalid parameter(s): `A' => `abcd  '".to_vec()
        );
        let warning = map.define(b"A", b"  ").expect("warning");
        assert_eq!(
            warning,
            GlyphMapWarning::Invalid {
                name: b"A".to_vec(),
                value: Vec::new()
            }
        );
    }

    #[test]
    fn empty_and_notdef_names_are_rejected_without_an_entry() {
        let mut map = GlyphToUnicode::new();
        assert!(map.define(b"", b"0041").is_some());
        assert!(map.define(b".notdef", b"0041").is_some());
        assert!(map.is_empty());
    }

    #[test]
    fn out_of_range_replaces_the_old_entry_with_undefined() {
        let mut map = GlyphToUnicode::new();
        assert_eq!(map.define(b"A", b"0042"), None);
        let warning = map.define(b"A", b"110000").expect("range warning");
        assert_eq!(warning, GlyphMapWarning::OutOfRange { value: 0x110000 });
        assert_eq!(
            warning.message(),
            b"ToUnicode: value out of range [0,10FFFF]: 110000".to_vec()
        );
        assert_eq!(defined(&map, b"A"), GlyphUnicodeValue::Undefined);
        // Leading zeroes do not change the warning value.
        assert_eq!(
            map.define(b"B", b"00000110000"),
            Some(GlyphMapWarning::OutOfRange { value: 0x110000 })
        );
        assert_eq!(defined(&map, b"B"), GlyphUnicodeValue::Undefined);
        // An overflowing unsigned long saturates like glibc sscanf("%lX").
        assert_eq!(
            map.define(b"C", b"FFFFFFFFFFFFFFFFF"),
            Some(GlyphMapWarning::OutOfRange { value: u64::MAX })
        );
        assert_eq!(defined(&map, b"C"), GlyphUnicodeValue::Undefined);
        // A later valid value replaces Undefined again.
        assert_eq!(map.define(b"A", b"0043"), None);
        assert_eq!(defined(&map, b"A"), GlyphUnicodeValue::Numeric(0x43));
    }

    #[test]
    fn names_are_exact_bytes_and_duplicates_replace() {
        let mut map = GlyphToUnicode::new();
        assert_eq!(map.define(b"tfm:cmr10/A", b"0041"), None);
        assert_eq!(map.define(b"tfm:cmr10/A", b"0042"), None);
        assert_eq!(
            defined(&map, b"tfm:cmr10/A"),
            GlyphUnicodeValue::Numeric(0x42)
        );
        // Trailing/embedded bytes are part of the key.
        assert_eq!(map.define(b"A", b"0042"), None);
        assert_eq!(map.define(b"A ", b"0043"), None);
        assert_eq!(map.define(b"A\x80", b"0044"), None);
        assert_eq!(defined(&map, b"A"), GlyphUnicodeValue::Numeric(0x42));
        assert_eq!(defined(&map, b"A "), GlyphUnicodeValue::Numeric(0x43));
        assert_eq!(defined(&map, b"A\x80"), GlyphUnicodeValue::Numeric(0x44));
        assert_eq!(map.len(), 4);
        // makecstring() truncates at NUL; a NUL after the first byte is not
        // part of the C key or value.
        assert_eq!(map.define(b"B\0tail", b"0045\0tail"), None);
        assert_eq!(defined(&map, b"B"), GlyphUnicodeValue::Numeric(0x45));
    }

    #[test]
    fn dto_round_trip_covers_every_value_variant() {
        let mut map = GlyphToUnicode::new();
        let _ = map.define(b"numeric", b"1F600");
        let _ = map.define(b"raw", b"0041 00");
        let _ = map.define(b"undefined", b"110000");
        let _ = map.define(b"tfm:cmr10/A", b"0042");

        let bytes = bincode::serialize(&map).expect("serialize");
        let restored: GlyphToUnicode = bincode::deserialize(&bytes).expect("deserialize");
        assert_eq!(restored, map);

        // Exhaustive on purpose: adding a fourth value variant must make
        // this test fail rather than silently skip it.
        for (name, value) in restored.entries() {
            match value {
                GlyphUnicodeValue::Numeric(code) => {
                    if name == b"numeric" {
                        assert_eq!(*code, 0x1F600);
                    } else if name == b"tfm:cmr10/A" {
                        assert_eq!(*code, 0x42);
                    } else {
                        panic!("unexpected numeric key {name:?}");
                    }
                }
                GlyphUnicodeValue::RawHex(digits) => {
                    assert_eq!(name, b"raw");
                    assert_eq!(digits, b"004100");
                }
                GlyphUnicodeValue::Undefined => assert_eq!(name, b"undefined"),
            }
        }
    }
}
