//! Source-font encoding extraction for `\pdfinclusioncopyfonts=0` replacement.
//!
//! Pinned `pdftoepdf.cc` builds a `GfxFont` for the embedded source font and
//! writes a new `/Encoding` object from `Gfx8BitFont::getCharName` via
//! `epdf_write_enc`.  The replacement face itself comes from `pdftex.map`;
//! only the source code -> glyph-name mapping is taken from the PDF.
//!
//! The base encoding priority is Poppler `Gfx8BitFont`: font-dictionary
//! BaseEncoding, then the embedded Type 1/Type 1C program's built-in
//! encoding, then StandardEncoding (WinAnsi for TrueType, which this
//! Type1-only replacement path never receives).  `/Differences` is merged
//! afterwards.

use lopdf::{Dictionary, Object, Stream};

use super::import::{SourceDocument, resolve_in};
use super::source_encoding::{
    CFF_STANDARD_STRINGS, EXPERTENCODING, MACEXPERTENCODING, MACROMANENCODING, STANDARDENCODING,
    WINANSIENCODING, ZAPFDINGBATSENCODING,
};

pub type SourceEncoding = [Option<Vec<u8>>; 256];

/// Effective 8-bit encoding Poppler derives for an embedded Type 1 or Type 1C
/// source font dictionary.
pub fn source_font_encoding(
    source: &SourceDocument,
    font: &Dictionary,
    descriptor: &Dictionary,
) -> SourceEncoding {
    let base_font = font
        .get(b"BaseFont")
        .ok()
        .and_then(|value| resolve_in(&source.doc, value))
        .and_then(|value| value.as_name().ok())
        .map(ToOwned::to_owned);
    let mut encoding = if base_font
        .as_deref()
        .is_some_and(|name| name.ends_with(b"ZapfDingbats"))
    {
        table(&ZAPFDINGBATSENCODING)
    } else {
        let explicit = font
            .get(b"Encoding")
            .ok()
            .and_then(|value| resolve_in(&source.doc, value));
        let mut base = match explicit {
            Some(Object::Name(name)) => encoding_by_name(name),
            Some(Object::Dictionary(dict)) => dict
                .get(b"BaseEncoding")
                .ok()
                .and_then(|value| resolve_in(&source.doc, value))
                .and_then(|value| value.as_name().ok())
                .and_then(encoding_by_name),
            _ => None,
        };
        if base.is_none() {
            base = embedded_encoding(source, descriptor);
        }
        base.unwrap_or_else(|| table(&STANDARDENCODING))
    };

    let Some(Object::Dictionary(dict)) = font
        .get(b"Encoding")
        .ok()
        .and_then(|value| resolve_in(&source.doc, value))
    else {
        return encoding;
    };
    let Ok(Object::Array(differences)) = dict
        .get(b"Differences")
        .map(|value| resolve_in(&source.doc, value).unwrap_or(value))
    else {
        return encoding;
    };
    let mut code: i32 = 0;
    for item in differences {
        let item = resolve_in(&source.doc, item).unwrap_or(item);
        match item {
            Object::Integer(value) => code = *value as i32,
            Object::Name(name) => {
                if (0..256).contains(&code) {
                    encoding[code as usize] = if name == b".notdef" {
                        None
                    } else {
                        Some(name.clone())
                    };
                    code += 1;
                }
            }
            _ => {}
        }
    }
    encoding
}

fn encoding_by_name(name: &[u8]) -> Option<SourceEncoding> {
    match name {
        b"StandardEncoding" => Some(table(&STANDARDENCODING)),
        b"MacRomanEncoding" => Some(table(&MACROMANENCODING)),
        b"MacExpertEncoding" => Some(table(&MACEXPERTENCODING)),
        b"WinAnsiEncoding" => Some(table(&WINANSIENCODING)),
        _ => None,
    }
}

fn table(names: &[Option<&str>; 256]) -> SourceEncoding {
    std::array::from_fn(|code| {
        names[code]
            .filter(|name| *name != ".notdef")
            .map(|name| name.as_bytes().to_vec())
    })
}

fn embedded_encoding(source: &SourceDocument, descriptor: &Dictionary) -> Option<SourceEncoding> {
    if let Some(stream) = descriptor
        .get(b"FontFile")
        .ok()
        .and_then(|value| resolve_in(&source.doc, value))
        .and_then(|value| value.as_stream().ok())
    {
        let program = source.decode_stream(stream).ok()?;
        return super::font::builtin_type1_encoding(&program);
    }
    let stream = descriptor
        .get(b"FontFile3")
        .ok()
        .and_then(|value| resolve_in(&source.doc, value))
        .and_then(|value| value.as_stream().ok())?;
    let program = source.decode_stream(stream).ok()?;
    let mut encoding = type1c_encoding(&program)?;
    // Poppler fills Type 1C built-in encoding gaps from StandardEncoding so
    // `seac` accent composition remains available.
    let standard = table(&STANDARDENCODING);
    for code in 0..256 {
        if encoding[code].is_none() {
            encoding[code] = standard[code].clone();
        }
    }
    Some(encoding)
}

// ---------------------------------------------------------------------------
// Minimal CFF / Type 1C reader: just Top DICT offsets, charset SIDs and the
// Encoding table.  The replacement program always comes from pdftex.map, so
// outlines, Private dicts and subroutines are irrelevant here.

struct CffIndex<'a> {
    objects: Vec<&'a [u8]>,
    end: usize,
}

fn read_index(data: &[u8], pos: usize) -> Option<CffIndex<'_>> {
    let count = u16::from_be_bytes([*data.get(pos)?, *data.get(pos + 1)?]) as usize;
    if count == 0 {
        return Some(CffIndex {
            objects: Vec::new(),
            end: pos + 2,
        });
    }
    let off_size = *data.get(pos + 2)? as usize;
    if !(1..=4).contains(&off_size) {
        return None;
    }
    let offsets_start = pos + 3;
    let data_start = offsets_start.checked_add((count + 1).checked_mul(off_size)?)?;
    let mut offsets = Vec::with_capacity(count + 1);
    for i in 0..=count {
        let start = offsets_start + i * off_size;
        let mut value = 0usize;
        for j in 0..off_size {
            value = (value << 8) | *data.get(start + j)? as usize;
        }
        offsets.push(value);
    }
    let first = *offsets.first()?;
    if first != 1 {
        return None;
    }
    let end = data_start.checked_add(offsets.last()? - 1)?;
    if end > data.len() {
        return None;
    }
    let mut objects = Vec::with_capacity(count);
    for i in 0..count {
        let start = data_start + offsets[i] - 1;
        let stop = data_start + offsets[i + 1] - 1;
        if start > stop || stop > data.len() {
            return None;
        }
        objects.push(&data[start..stop]);
    }
    Some(CffIndex { objects, end })
}

#[derive(Default)]
struct TopDict {
    charset: usize,
    encoding: usize,
    char_strings: usize,
    has_cid: bool,
}

fn parse_top_dict(data: &[u8]) -> TopDict {
    let mut top = TopDict::default();
    let mut stack: Vec<f64> = Vec::new();
    let mut i = 0usize;
    while i < data.len() {
        let b0 = data[i];
        i += 1;
        match b0 {
            0..=21 => {
                let op = if b0 == 12 {
                    let escape = *data.get(i).unwrap_or(&0);
                    i += 1;
                    0x0c00 | escape as u16
                } else {
                    b0 as u16
                };
                match op {
                    15 => {
                        if let Some(value) = stack.last() {
                            top.charset = *value as usize;
                        }
                    }
                    16 => {
                        if let Some(value) = stack.last() {
                            top.encoding = *value as usize;
                        }
                    }
                    17 => {
                        if let Some(value) = stack.last() {
                            top.char_strings = *value as usize;
                        }
                    }
                    0x0c1e => top.has_cid = true,
                    _ => {}
                }
                stack.clear();
            }
            28 => {
                if i + 2 <= data.len() {
                    stack.push(i16::from_be_bytes([data[i], data[i + 1]]) as f64);
                    i += 2;
                }
            }
            29 => {
                if i + 4 <= data.len() {
                    stack.push(
                        i32::from_be_bytes([data[i], data[i + 1], data[i + 2], data[i + 3]]) as f64,
                    );
                    i += 4;
                }
            }
            30 => {
                let mut text = String::new();
                let mut complete = false;
                'real: while i < data.len() {
                    let byte = data[i];
                    i += 1;
                    for nibble in [byte >> 4, byte & 0x0f] {
                        match nibble {
                            0..=9 => text.push(char::from(b'0' + nibble)),
                            0xa => text.push('.'),
                            0xb => text.push('E'),
                            0xc => text.push_str("E-"),
                            0xd => {}
                            0xe => text.push('-'),
                            15 => {
                                complete = true;
                                break 'real;
                            }
                            _ => {}
                        }
                    }
                }
                if complete {
                    stack.push(text.parse().unwrap_or(0.0));
                }
            }
            32..=246 => stack.push((b0 as f64) - 139.0),
            247..=250 => {
                if let Some(b1) = data.get(i) {
                    stack.push((b0 as f64 - 247.0) * 256.0 + *b1 as f64 + 108.0);
                    i += 1;
                }
            }
            251..=254 => {
                if let Some(b1) = data.get(i) {
                    stack.push(-(b0 as f64 - 251.0) * 256.0 - *b1 as f64 - 108.0);
                    i += 1;
                }
            }
            255 => {
                if i + 4 <= data.len() {
                    let value =
                        i32::from_be_bytes([data[i], data[i + 1], data[i + 2], data[i + 3]]);
                    stack.push(value as f64 / 65_536.0);
                    i += 4;
                }
            }
            _ => {}
        }
    }
    top
}

fn parse_charset(data: &[u8], offset: usize, glyph_count: usize) -> Option<Vec<usize>> {
    let mut sids = vec![0usize; glyph_count];
    if offset == 0 {
        for (gid, sid) in sids.iter_mut().enumerate().take(229) {
            *sid = gid;
        }
        return Some(sids);
    }
    if offset == 1 {
        for (gid, sid) in sids
            .iter_mut()
            .enumerate()
            .take(super::source_encoding::FOFITYPE1CEXPERTCHARSET.len())
        {
            *sid = super::source_encoding::FOFITYPE1CEXPERTCHARSET[gid] as usize;
        }
        return Some(sids);
    }
    if offset == 2 {
        for (gid, sid) in sids
            .iter_mut()
            .enumerate()
            .take(super::source_encoding::FOFITYPE1CEXPERTSUBSETCHARSET.len())
        {
            *sid = super::source_encoding::FOFITYPE1CEXPERTSUBSETCHARSET[gid] as usize;
        }
        return Some(sids);
    }
    if glyph_count <= 1 {
        return Some(sids);
    }
    let mut gid = 1usize;
    match *data.get(offset)? {
        0 => {
            while gid < glyph_count {
                let sid = u16::from_be_bytes([
                    *data.get(offset + 1 + gid * 2 - 2)?,
                    *data.get(offset + 1 + gid * 2 - 1)?,
                ]) as usize;
                sids[gid] = sid;
                gid += 1;
            }
        }
        1 | 2 => {
            let format = data[offset];
            let mut pos = offset + 1;
            while gid < glyph_count {
                let first = u16::from_be_bytes([*data.get(pos)?, *data.get(pos + 1)?]) as usize;
                pos += 2;
                let left = if format == 1 {
                    let value = *data.get(pos)? as usize;
                    pos += 1;
                    value
                } else {
                    let value = u16::from_be_bytes([*data.get(pos)?, *data.get(pos + 1)?]) as usize;
                    pos += 2;
                    value
                };
                for i in 0..=left {
                    if gid >= glyph_count {
                        break;
                    }
                    sids[gid] = first + i;
                    gid += 1;
                }
            }
        }
        _ => return None,
    }
    Some(sids)
}

fn glyph_name(sid: usize, strings: &CffIndex<'_>) -> Option<Vec<u8>> {
    if sid < CFF_STANDARD_STRINGS.len() {
        return CFF_STANDARD_STRINGS[sid].map(|name| name.as_bytes().to_vec());
    }
    strings
        .objects
        .get(sid - CFF_STANDARD_STRINGS.len())
        .map(|name| name.to_vec())
}

fn type1c_encoding(program: &[u8]) -> Option<SourceEncoding> {
    let header_size = *program.get(2)? as usize;
    let names = read_index(program, header_size)?;
    let top_dicts = read_index(program, names.end)?;
    let strings = read_index(program, top_dicts.end)?;
    let top_data = *top_dicts.objects.first()?;
    let top = parse_top_dict(top_data);
    if top.has_cid {
        return None;
    }
    let char_strings = read_index(program, top.char_strings)?;
    let glyph_count = char_strings.objects.len();
    let charset = parse_charset(program, top.charset, glyph_count)?;

    if top.encoding == 0 {
        return Some(table(&STANDARDENCODING));
    }
    if top.encoding == 1 {
        return Some(table(&EXPERTENCODING));
    }
    let mut encoding: SourceEncoding = std::array::from_fn(|_| None);
    let mut pos = top.encoding;
    let format = *program.get(pos)?;
    pos += 1;
    if format & 0x7f == 0 {
        let count = 1 + *program.get(pos)? as usize;
        pos += 1;
        for gid in 1..count.min(glyph_count).min(charset.len()) {
            let code = *program.get(pos)? as usize;
            pos += 1;
            if code < 256 {
                encoding[code] = glyph_name(*charset.get(gid)?, &strings);
            }
        }
    } else if format & 0x7f == 1 {
        let ranges = *program.get(pos)? as usize;
        pos += 1;
        let mut gid = 1usize;
        for _ in 0..ranges {
            let mut code = *program.get(pos)? as usize;
            let left = *program.get(pos + 1)? as usize;
            pos += 2;
            for _ in 0..=left {
                if gid < glyph_count && gid < charset.len() {
                    if code < 256 {
                        encoding[code] = glyph_name(charset[gid], &strings);
                    }
                    gid += 1;
                    code += 1;
                }
            }
        }
    }
    if format & 0x80 != 0 {
        let supplements = *program.get(pos)? as usize;
        pos += 1;
        for _ in 0..supplements {
            let code = *program.get(pos)? as usize;
            let sid = u16::from_be_bytes([*program.get(pos + 1)?, *program.get(pos + 2)?]) as usize;
            pos += 3;
            if code < 256 {
                encoding[code] = glyph_name(sid, &strings);
            }
        }
    }
    Some(encoding)
}

/// Build the source `epdf_write_enc` body from effective glyph names.
pub fn encoding_differences(encoding: &SourceEncoding) -> Vec<u8> {
    let mut out = b"<< /Type /Encoding\n/Differences [".to_vec();
    let mut previous = -2i32;
    for (code, name) in encoding.iter().enumerate() {
        let Some(name) = name else {
            continue;
        };
        if code as i32 == previous + 1 {
            out.push(b'/');
            out.extend_from_slice(name);
        } else if previous == -2 {
            out.extend_from_slice(format!("{code}/").as_bytes());
            out.extend_from_slice(name);
        } else {
            out.extend_from_slice(format!(" {code}/").as_bytes());
            out.extend_from_slice(name);
        }
        previous = code as i32;
    }
    out.extend_from_slice(b" ] >>");
    out
}

/// Decode a `/FontFile` stream for descriptor metrics when the source font is
/// Type 1; the object graph copy keeps the original stream bytes elsewhere.
pub fn decode_font_file(source: &SourceDocument, descriptor: &Dictionary) -> Option<Vec<u8>> {
    let stream: &Stream = descriptor
        .get(b"FontFile")
        .ok()
        .and_then(|value| resolve_in(&source.doc, value))
        .and_then(|value| value.as_stream().ok())?;
    source.decode_stream(stream).ok()
}
