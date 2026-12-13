//! Genuine Type 1 subsetting for PDF font programs.
//!
//! This ports the source policy and program rewriting of `writet1.c`:
//!
//! - `t1_subset_ascii_part`: drop `/UniqueID`, rewrite `/Encoding` from the
//!   used glyph-name set intersected with the program's builtin encoding, and
//!   prefix `/FontName` with the computed subset tag.
//! - `t1_read_subrs` / `t1_subset_charstrings`: parse the eexec-encrypted
//!   `/Subrs` and `/CharStrings` dictionaries with `RD`/`ND` or `-|`/`|-`
//!   tokens.
//! - `cs_mark`: decrypt each used CharString, follow `callsubr` dependencies
//!   and `seac` base/accent glyphs, tolerate the `callothersubr`/`pop` hint
//!   stack convention, and add seac components to the `/CharSet` set.
//! - `t1_flush_cs`: keep only used CharStrings, keep subrs `0..subr_max`
//!   while replacing unused subrs by an encrypted `return`, and rewrite the
//!   two dictionary counts.
//! - `t1_start_eexec` / `t1_stop_eexec`: re-encrypt the whole private part
//!   with the fixed seed and four zero pad bytes, stopping at
//!   `mark currentfile closefile`.
//! - `make_subset_tag` (`utils.c`): the six-letter MD5-derived tag over the
//!   sorted top-level glyph set and the program FontName.
//!
//! The caller owns used-glyph collection.  The set passed here is the
//! top-level encoding-name set (source `fd->gl_tree` before `cs_mark`);
//! `SubsetProgram::charset` additionally contains seac components, exactly
//! the set printed in `/CharSet` by `writefont.c`.

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet, HashSet};

use md5::{Digest, Md5};
use memchr::{memchr2, memchr2_iter, memmem, memrchr2};

use super::font::STANDARD_ENCODING;

const NOTDEF: &[u8] = b".notdef";
const T1_C1: u16 = 52_845;
const T1_C2: u16 = 22_719;
const EEXEC_SEED: u16 = 55_665;
const CHARSTRING_SEED: u16 = 4_330;

const CS_1BYTE_MAX: usize = 32;
const CS_DOTSECTION: usize = CS_1BYTE_MAX;
const CS_VSTEM3: usize = CS_1BYTE_MAX + 1;
const CS_HSTEM3: usize = CS_1BYTE_MAX + 2;
const CS_SEAC: usize = CS_1BYTE_MAX + 6;
const CS_SBW: usize = CS_1BYTE_MAX + 7;
const CS_DIV: usize = CS_1BYTE_MAX + 12;
const CS_CALLOTHERSUBR: usize = CS_1BYTE_MAX + 16;
const CS_POP: usize = CS_1BYTE_MAX + 17;
const CS_SETCURRENTPOINT: usize = CS_1BYTE_MAX + 33;
const CS_MAX: usize = CS_SETCURRENTPOINT + 1;

/// Result of rewriting one subsetted Type 1 program.
#[derive(Clone, Debug)]
pub struct SubsetProgram {
    pub program: Vec<u8>,
    pub len1: u32,
    pub len2: u32,
    pub len3: u32,
    /// Glyph names for `/CharSet`: top-level used names plus seac components.
    pub charset: BTreeSet<Vec<u8>>,
    pub warnings: Vec<String>,
}

fn cdecrypt(cipher: u8, cr: &mut u16) -> u8 {
    let plain = cipher ^ (*cr >> 8) as u8;
    *cr = (cipher as u16)
        .wrapping_add(*cr)
        .wrapping_mul(T1_C1)
        .wrapping_add(T1_C2);
    plain
}

fn cencrypt(plain: u8, cr: &mut u16) -> u8 {
    let cipher = plain ^ (*cr >> 8) as u8;
    *cr = (cipher as u16)
        .wrapping_add(*cr)
        .wrapping_mul(T1_C1)
        .wrapping_add(T1_C2);
    cipher
}

fn decrypt(data: &[u8], seed: u16) -> Vec<u8> {
    let mut cr = seed;
    data.iter().map(|&byte| cdecrypt(byte, &mut cr)).collect()
}

/// Decrypt the Private dictionary, including its four eexec pad bytes.
pub(super) fn decrypt_eexec(data: &[u8]) -> Vec<u8> {
    decrypt(data, EEXEC_SEED)
}

fn encrypt(data: &[u8], seed: u16) -> Vec<u8> {
    let mut cr = seed;
    data.iter().map(|&byte| cencrypt(byte, &mut cr)).collect()
}

/// `make_subset_tag` (`utils.c:107`): MD5 over the sorted glyph names, each
/// followed by a space, then the FontName and the collision counter.  On
/// x86 the counter is a little-endian 32-bit zero word.
pub fn make_subset_tag(
    glyphs: &BTreeSet<Vec<u8>>,
    fontname: &[u8],
    used_tags: &mut HashSet<String>,
) -> String {
    for collision in 0u32..100 {
        let mut hasher = Md5::new();
        for glyph in glyphs {
            hasher.update(glyph);
            hasher.update(b" ");
        }
        hasher.update(fontname);
        hasher.update(collision.to_le_bytes());
        let digest = hasher.finalize();
        let mut values = [0i32; 6];
        values[0] = digest[..13].iter().map(|&b| b as i32).sum();
        for i in 1..6 {
            values[i] = values[i - 1] - digest[i - 1] as i32 + digest[(i + 12) % 16] as i32;
        }
        let tag: String = values
            .iter()
            .map(|value| char::from(b'A' + (value.rem_euclid(26) as u8)))
            .collect();
        if used_tags.insert(tag.clone()) {
            return tag;
        }
    }
    unreachable!("make_subset_tag collision loop is bounded to 100 rounds")
}

/// Rewrite one included Type 1 program.  `program` is the PFB clear +
/// encrypted concatenation; `len1` separates them.  `builtin` is the
/// program's own encoding (not a map `.enc`).  When `slant` or `extend` is
/// non-zero, `/FontName`, `/FontMatrix`, and `/ItalicAngle` are transformed
/// to match pdfTeX `writet1.c`.
#[allow(clippy::too_many_arguments)]
pub fn subset_program(
    program: &[u8],
    len1: u32,
    len2: u32,
    builtin: &[Option<Vec<u8>>; 256],
    builtin_is_standard: bool,
    top_level: &BTreeSet<Vec<u8>>,
    all_glyphs: bool,
    tag: &str,
    slant: i32,
    extend: i32,
) -> Result<SubsetProgram, String> {
    let len1 = len1 as usize;
    let len2 = len2 as usize;
    if len2 == 0 || len1 + len2 > program.len() {
        return Err("subsetting a Type 1 program without eexec data is unsupported".into());
    }
    let clear = &program[..len1];
    let private = decrypt_eexec(&program[len1..len1 + len2]);
    subset_decrypted_program(
        clear,
        &private,
        builtin,
        builtin_is_standard,
        top_level,
        all_glyphs,
        tag,
        slant,
        extend,
    )
}

#[allow(clippy::too_many_arguments)]
pub(super) fn subset_decrypted_program(
    clear: &[u8],
    private: &[u8],
    builtin: &[Option<Vec<u8>>; 256],
    builtin_is_standard: bool,
    top_level: &BTreeSet<Vec<u8>>,
    all_glyphs: bool,
    tag: &str,
    slant: i32,
    extend: i32,
) -> Result<SubsetProgram, String> {
    if private.is_empty() {
        return Err("subsetting a Type 1 program without eexec data is unsupported".into());
    }
    let fontname =
        parse_font_name(clear).ok_or_else(|| "Type 1 program has no /FontName".to_string())?;
    let mut warnings = Vec::new();
    let clear_out = rewrite_clear(
        clear,
        fontname,
        tag,
        slant,
        extend,
        builtin,
        builtin_is_standard,
        top_level,
    )?;

    if private.len() < 4 {
        return Err("truncated Type 1 eexec data".into());
    }
    let mut charset = top_level.clone();
    let private_out = rewrite_private(
        &private[4..],
        top_level,
        all_glyphs,
        &mut charset,
        &mut warnings,
    )?;

    let mut plaintext = vec![0u8; 4];
    plaintext.extend_from_slice(&private_out);
    let encrypted_out = encrypt(&plaintext, EEXEC_SEED);

    let mut out = clear_out;
    let new_len1 = out.len() as u32;
    out.extend_from_slice(&encrypted_out);
    Ok(SubsetProgram {
        program: out,
        len1: new_len1,
        len2: encrypted_out.len() as u32,
        len3: 0,
        charset,
        warnings,
    })
}

/// Transform a non-subsetted (`<<`) Type 1 program's clear header in place for
/// `SlantFont`/`ExtendFont`, leaving `/FontName`, `/UniqueID`, and the
/// encrypted `eexec` bytes intact (matching pdfTeX `writet1.c`).
pub fn transform_full_program(
    program: &[u8],
    len1: u32,
    len2: u32,
    slant: i32,
    extend: i32,
) -> (Vec<u8>, u32, u32, u32) {
    let len1_usize = (len1 as usize).min(program.len());
    let clear = &program[..len1_usize];
    let rest = &program[len1_usize..];
    let mut out = Vec::with_capacity(program.len() + 32);
    let mut start = 0usize;
    while start < clear.len() {
        let end = newline_after(clear, start);
        let raw_line = &clear[start..end];
        let rewritten = rewrite_transform_keys(raw_line, slant, extend);
        out.extend_from_slice(&rewritten);
        start = end;
    }
    let new_len1 = out.len() as u32;
    out.extend_from_slice(rest);
    (out, new_len1, len2, 0)
}

fn parse_font_name(clear: &[u8]) -> Option<&[u8]> {
    for line in lines(clear) {
        let line = trim(line);
        if let Some(rest) = line.strip_prefix(b"/FontName") {
            let rest = trim(rest);
            let name = rest.strip_prefix(b"/").unwrap_or(rest);
            let end = name
                .iter()
                .position(|&b| b.is_ascii_whitespace())
                .unwrap_or(name.len());
            if end > 0 {
                return Some(&name[..end]);
            }
        }
    }
    None
}

fn lines(data: &[u8]) -> impl Iterator<Item = &[u8]> {
    let mut start = 0;
    memchr2_iter(b'\n', b'\r', data)
        .chain(std::iter::once(data.len()))
        .map(move |end| {
            let line = &data[start..end];
            start = end + 1;
            line
        })
}

fn trim(mut bytes: &[u8]) -> &[u8] {
    while bytes.first().is_some_and(|b| b.is_ascii_whitespace()) {
        bytes = &bytes[1..];
    }
    while bytes.last().is_some_and(|b| b.is_ascii_whitespace()) {
        bytes = &bytes[..bytes.len() - 1];
    }
    bytes
}

fn line_content(line: &[u8]) -> &[u8] {
    let line = line.strip_suffix(b"\n").unwrap_or(line);
    line.strip_suffix(b"\r").unwrap_or(line)
}

fn skip_unique_id(line: &[u8]) -> bool {
    let content = line_content(line);
    content.starts_with(b"/UniqueID") && content.ends_with(b"def")
}

/// `append_char_to_buf`/`append_eol` normalisation (`ptexmac.h:86`): every
/// input line read by `t1_getline` drops leading spaces, collapses runs of
/// spaces, converts tabs to spaces, removes one trailing space before the
/// newline, and skips blank lines.  `t1_getline` also turns CR into LF, so CR,
/// CRLF and LF all terminate a line.  Both the clear and decrypted private
/// streams pass through this reader.
fn normalize_line(raw: &[u8]) -> Option<Cow<'_, [u8]>> {
    let content = normalize_segment(line_content(raw), Some(b' '), true);
    if content.is_empty() {
        return None;
    }
    if matches!(content, Cow::Borrowed(_))
        && raw.len() == content.len() + 1
        && raw.last() == Some(&b'\n')
    {
        return Some(Cow::Borrowed(raw));
    }
    let mut out = content.into_owned();
    out.push(b'\n');
    Some(Cow::Owned(out))
}

/// Position just after the line terminator at `pos`, matching `t1_getline`'s
/// `c == 10` break after `append_char_to_buf` rewrites CR to LF.  A CRLF pair
/// is one terminator; the LF of the pair would otherwise only produce the
/// blank line that `t1_getline` restarts on.
fn newline_after(data: &[u8], pos: usize) -> usize {
    let Some(offset) = memchr2(b'\n', b'\r', &data[pos..]) else {
        return data.len();
    };
    let end = pos + offset + 1;
    end + usize::from(data[end - 1] == b'\r' && data.get(end) == Some(&b'\n'))
}

fn normalized_lines(data: &[u8]) -> impl Iterator<Item = Cow<'_, [u8]>> {
    let mut start = 0;
    std::iter::from_fn(move || {
        if start == data.len() {
            return None;
        }
        let end = newline_after(data, start);
        let raw = &data[start..end];
        start = end;
        Some(raw)
    })
    .filter_map(normalize_line)
}

/// Rewrite the decimal dictionary size in one normalised header line.
fn header_with_count(header: &[u8], key: &[u8], count: usize) -> Result<Vec<u8>, String> {
    let key_at = find(header, key).ok_or_else(|| {
        format!(
            "Type 1 {} header does not contain the key",
            String::from_utf8_lossy(key)
        )
    })?;
    let mut pos = key_at + key.len();
    while pos < header.len() && header[pos] == b' ' {
        pos += 1;
    }
    let digits = pos;
    while pos < header.len() && header[pos].is_ascii_digit() {
        pos += 1;
    }
    let mut out = Vec::with_capacity(header.len() + 4);
    out.extend_from_slice(&header[..digits]);
    out.extend_from_slice(count.to_string().as_bytes());
    out.extend_from_slice(&header[pos..]);
    Ok(out)
}

/// `t1_subset_ascii_part`: rewrite `/Encoding`, drop `/UniqueID`, prefix and
/// suffix the program `/FontName`, transform `/FontMatrix` and `/ItalicAngle`,
/// and stop after the `currentfile eexec` line.
#[allow(clippy::too_many_arguments)]
fn rewrite_clear(
    clear: &[u8],
    fontname: &[u8],
    tag: &str,
    slant: i32,
    extend: i32,
    builtin: &[Option<Vec<u8>>; 256],
    builtin_is_standard: bool,
    top_level: &BTreeSet<Vec<u8>>,
) -> Result<Vec<u8>, String> {
    let mut lines = normalized_lines(clear);
    let mut out = Vec::with_capacity(clear.len());
    let encoding = loop {
        let Some(line) = lines.next() else {
            return Err("Type 1 program has no /Encoding".into());
        };
        if line.starts_with(b"/Encoding") {
            break line;
        }
        if !skip_unique_id(&line) {
            let rewritten = rewrite_font_name(&line, fontname, tag, slant, extend);
            let rewritten = rewrite_transform_keys(&rewritten, slant, extend);
            out.extend_from_slice(&rewritten);
        }
    };

    // Consume the original encoding through its terminating `def` line.
    let standard_line = contains(&encoding, b"StandardEncoding");
    if !trim(line_content(&encoding)).ends_with(b"def") {
        for line in lines.by_ref() {
            if trim(line_content(&line)).ends_with(b"def") {
                break;
            }
        }
    }
    if builtin_is_standard || standard_line {
        out.extend_from_slice(b"/Encoding StandardEncoding def\n");
    } else {
        out.extend_from_slice(b"/Encoding 256 array\n");
        out.extend_from_slice(b"0 1 255 {1 index exch /.notdef put} for\n");
        let mut codes: BTreeMap<&[u8], usize> = BTreeMap::new();
        for (code, name) in builtin.iter().enumerate() {
            if let Some(name) = name.as_deref() {
                codes.entry(name).or_insert(code);
            }
        }
        let mut emitted = 0usize;
        for glyph in top_level {
            if let Some(&code) = codes.get(glyph.as_slice()) {
                out.extend_from_slice(format!("dup {code} /").as_bytes());
                out.extend_from_slice(glyph);
                out.extend_from_slice(b" put\n");
                emitted += 1;
            }
        }
        if emitted == 0 {
            out.extend_from_slice(b"dup 0 /.notdef put\n");
        }
        out.extend_from_slice(b"readonly def\n");
    }

    // Copy the remaining clear text through the eexec marker.
    for line in lines {
        if !skip_unique_id(&line) {
            let rewritten = rewrite_font_name(&line, fontname, tag, slant, extend);
            let rewritten = rewrite_transform_keys(&rewritten, slant, extend);
            out.extend_from_slice(&rewritten);
        }
        if contains(&line, b"currentfile eexec") {
            return Ok(out);
        }
    }
    Err("Type 1 program has no eexec marker".into())
}

fn rewrite_font_name<'a>(
    line: &'a [u8],
    fontname: &[u8],
    tag: &str,
    slant: i32,
    extend: i32,
) -> Cow<'a, [u8]> {
    if !trim(line).starts_with(b"/FontName") {
        return Cow::Borrowed(line);
    }
    let Some(key) = find(line, b"/FontName") else {
        return Cow::Borrowed(line);
    };
    let after = key + b"/FontName".len();
    let Some(slash_rel) = line[after..].iter().position(|&b| b == b'/') else {
        return Cow::Borrowed(line);
    };
    let slash = after + slash_rel;
    // Ignore a program /FontName that does not carry the source name; the
    // source scan overwrites fd->fontname with it, but the accepted pinned
    // fonts all agree with the map name.
    if !line[slash + 1..].starts_with(fontname) {
        return Cow::Borrowed(line);
    }
    let name_end = slash + 1 + fontname.len();
    let mut out = Vec::with_capacity(line.len() + 32);
    out.extend_from_slice(&line[..slash + 1]);
    out.extend_from_slice(tag.as_bytes());
    out.push(b'+');
    out.extend_from_slice(fontname);
    if slant != 0 {
        out.extend_from_slice(format!("-Slant_{slant}").as_bytes());
    }
    if extend != 0 {
        out.extend_from_slice(format!("-Extend_{extend}").as_bytes());
    }
    out.extend_from_slice(&line[name_end..]);
    Cow::Owned(out)
}

fn rewrite_transform_keys(line: &[u8], slant: i32, extend: i32) -> Cow<'_, [u8]> {
    if slant == 0 && extend == 0 {
        return Cow::Borrowed(line);
    }
    let trimmed = trim(line);
    if trimmed.starts_with(b"/FontMatrix") {
        return Cow::Owned(rewrite_font_matrix(line, slant, extend));
    }
    if slant != 0 && trimmed.starts_with(b"/ItalicAngle") {
        return Cow::Owned(rewrite_italic_angle(line, slant));
    }
    Cow::Borrowed(line)
}

/// `t1_modify_fm` (`writet1.c`): right-multiply the 6-element Type 1
/// `/FontMatrix` by the slant matrix and then the extend matrix, formatting
/// each element with C `%g` followed by a space.
fn rewrite_font_matrix(line: &[u8], slant: i32, extend: i32) -> Vec<u8> {
    let Some(key) = find(line, b"/FontMatrix") else {
        return line.to_vec();
    };
    let after_key = key + b"/FontMatrix".len();
    let Some((open_rel, close_byte)) = line[after_key..]
        .iter()
        .enumerate()
        .find_map(|(i, &b)| match b {
            b'[' => Some((i, b']')),
            b'{' => Some((i, b'}')),
            _ => None,
        })
    else {
        return line.to_vec();
    };
    let open = after_key + open_rel;
    let Some(close_rel) = line[open + 1..].iter().position(|&b| b == close_byte) else {
        return line.to_vec();
    };
    let close = open + 1 + close_rel;
    let Ok(inner) = std::str::from_utf8(&line[open + 1..close]) else {
        return line.to_vec();
    };
    let mut a: Vec<f64> = inner
        .split_ascii_whitespace()
        .filter_map(|tok| tok.parse::<f64>().ok())
        .collect();
    if a.len() != 6 {
        return line.to_vec();
    }
    if slant != 0 {
        let s = slant as f64 / 1000.0;
        a[0] += a[1] * s;
        a[2] += a[3] * s;
        a[4] += a[5] * s;
    }
    if extend != 0 {
        let e = extend as f64 / 1000.0;
        a[0] *= e;
        a[2] *= e;
        a[4] *= e;
    }
    let mut out = Vec::with_capacity(line.len() + 32);
    out.extend_from_slice(&line[..=open]);
    for val in a {
        out.extend_from_slice(format_c_g(val).as_bytes());
        out.push(b' ');
    }
    out.extend_from_slice(&line[close..]);
    out
}

/// `t1_modify_italic` (`writet1.c`): subtract `atan(slant/1000) * 180 / pi`
/// from the Type 1 `/ItalicAngle` and format with C `%g`.
fn rewrite_italic_angle(line: &[u8], slant: i32) -> Vec<u8> {
    let Some(key) = find(line, b"/ItalicAngle") else {
        return line.to_vec();
    };
    let mut num_start = key + b"/ItalicAngle".len();
    while num_start < line.len() && matches!(line[num_start], b' ' | b'\t') {
        num_start += 1;
    }
    let mut num_end = num_start;
    while num_end < line.len()
        && (line[num_end].is_ascii_digit()
            || matches!(line[num_end], b'.' | b'-' | b'+' | b'e' | b'E'))
    {
        num_end += 1;
    }
    let Ok(num_str) = std::str::from_utf8(&line[num_start..num_end]) else {
        return line.to_vec();
    };
    let Ok(orig) = num_str.parse::<f64>() else {
        return line.to_vec();
    };
    let new_angle = orig - (slant as f64 / 1000.0).atan().to_degrees();
    let mut out = Vec::with_capacity(line.len() + 16);
    out.extend_from_slice(&line[..num_start]);
    out.extend_from_slice(format_c_g(new_angle).as_bytes());
    out.extend_from_slice(&line[num_end..]);
    out
}

/// Format an `f64` identically to ISO C `printf("%g", value)` (`%.6g`).
pub(crate) fn format_c_g(value: f64) -> String {
    let neg = value.is_sign_negative();
    let abs = value.abs();
    if abs == 0.0 {
        return if neg {
            "-0".to_string()
        } else {
            "0".to_string()
        };
    }
    let sci = format!("{abs:.5e}");
    let (mantissa, exp_str) = sci.split_once('e').expect("scientific format");
    let exp: i32 = exp_str.parse().expect("exponent");
    let digits: String = mantissa.chars().filter(|&c| c != '.').collect();
    debug_assert_eq!(digits.len(), 6);
    let mut out = String::with_capacity(16);
    if neg {
        out.push('-');
    }
    if !(-4..6).contains(&exp) {
        let trimmed = digits.trim_end_matches('0');
        out.push_str(&trimmed[..1]);
        if trimmed.len() > 1 {
            out.push('.');
            out.push_str(&trimmed[1..]);
        }
        out.push('e');
        if exp < 0 {
            out.push('-');
        } else {
            out.push('+');
        }
        let abs_exp = exp.unsigned_abs();
        if abs_exp < 10 {
            out.push('0');
        }
        out.push_str(&abs_exp.to_string());
    } else if exp >= 0 {
        let split = (exp + 1) as usize;
        out.push_str(&digits[..split]);
        let frac = digits[split..].trim_end_matches('0');
        if !frac.is_empty() {
            out.push('.');
            out.push_str(frac);
        }
    } else {
        out.push_str("0.");
        for _ in 0..(-exp - 1) {
            out.push('0');
        }
        out.push_str(digits.trim_end_matches('0'));
    }
    out
}

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    find(haystack, needle).is_some()
}

fn find(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    memmem::find(haystack, needle)
}

#[derive(Clone, Debug, Default)]
struct CsEntry<'a> {
    name: &'a [u8],
    /// Two-byte token plus surrounding spaces, e.g. ` RD `.
    token_prefix: Cow<'a, [u8]>,
    /// Encrypted CharString bytes (`cslen` bytes).
    data: Cow<'a, [u8]>,
    /// Bytes after the data through the end of the line, e.g. ` NP`.
    token_suffix: Cow<'a, [u8]>,
    used: bool,
    valid: bool,
}

#[derive(Clone, Debug)]
struct CsSection<'a> {
    /// Normalised header line, including `/Subrs` or `/CharStrings`.
    header: Cow<'a, [u8]>,
    entries: Vec<CsEntry<'a>>,
    /// Byte position immediately after the last entry line.
    after_entries: usize,
    start: usize,
}

fn parse_cs_section<'a>(
    data: &'a [u8],
    key: &[u8],
    require_line_start: bool,
) -> Result<CsSection<'a>, String> {
    let start = if require_line_start {
        let mut pos = 0;
        while pos < data.len() && !data[pos..].starts_with(key) {
            pos = newline_after(data, pos);
        }
        (pos < data.len()).then_some(pos)
    } else {
        // The key contains no line breaks.  Find its first occurrence and
        // recover that line's beginning without scanning the binary Subrs.
        find(data, key).map(|pos| memrchr2(b'\n', b'\r', &data[..pos]).map_or(0, |i| i + 1))
    }
    .ok_or_else(|| format!("Type 1 program has no {}", String::from_utf8_lossy(key)))?;
    let newline = newline_after(data, start);
    let header = normalize_line(&data[start..newline])
        .ok_or_else(|| "Type 1 dictionary header is empty".to_string())?;
    if header_with_count(&header, key, 0)? == header.as_ref() {
        return Err(format!(
            "Type 1 {} header has no dictionary size",
            String::from_utf8_lossy(key)
        ));
    }

    // cs_store indexes subr_tab by the declared array index, not file order.
    // Uninitialized array slots remain invalid (t1_read_subrs).
    let mut entries = if key == b"/Subrs" {
        let count = header[key.len()..]
            .split(|b| b.is_ascii_whitespace())
            .find(|part| !part.is_empty())
            .and_then(|part| std::str::from_utf8(part).ok())
            .and_then(|part| part.parse::<usize>().ok())
            .ok_or_else(|| "invalid Type 1 Subrs array size".to_string())?;
        vec![CsEntry::default(); count]
    } else {
        Vec::new()
    };
    let mut pos = newline;
    loop {
        let line_end = newline_after(data, pos);
        let line = &data[pos..line_end];
        let entry_ok = if key == b"/Subrs" {
            line.starts_with(b"dup ")
        } else {
            line.starts_with(b"/")
        };
        if !entry_ok {
            break;
        }
        let (index, entry, next) = parse_cs_entry(data, pos)?;
        if let Some(index) = index {
            let slot = entries
                .get_mut(index)
                .ok_or_else(|| format!("Subrs entry index out of range ({index})"))?;
            *slot = entry;
        } else {
            entries.push(entry);
        }
        pos = next;
    }
    Ok(CsSection {
        header,
        entries,
        after_entries: pos,
        start,
    })
}

fn parse_cs_entry(
    data: &[u8],
    start: usize,
) -> Result<(Option<usize>, CsEntry<'_>, usize), String> {
    let mut pos = start;
    if data.get(pos) != Some(&b'/') && !data[pos..].starts_with(b"dup ") {
        return Err("invalid CharString entry".into());
    }
    if data[pos..].starts_with(b"dup ") {
        pos += 4;
        while pos < data.len() && data[pos].is_ascii_whitespace() {
            pos += 1;
        }
        let index_start = pos;
        while pos < data.len() && data[pos].is_ascii_digit() {
            pos += 1;
        }
        let index = std::str::from_utf8(&data[index_start..pos])
            .ok()
            .and_then(|digits| digits.parse::<usize>().ok())
            .ok_or_else(|| "invalid Subrs entry index".to_string())?;
        while pos < data.len() && data[pos] == b' ' {
            pos += 1;
        }
        let (entry, next) = parse_entry_rest(data, pos, b"<subr>")?;
        Ok((Some(index), entry, next))
    } else {
        pos += 1;
        let name_start = pos;
        while pos < data.len() && !data[pos].is_ascii_whitespace() && data[pos] != b'/' {
            pos += 1;
        }
        let name = &data[name_start..pos];
        let (entry, next) = parse_entry_rest(data, pos, name)?;
        Ok((None, entry, next))
    }
}

/// Normalise a non-newline segment with `append_char_to_buf`'s collapsing,
/// using the preceding line byte for the "previous was space" test.
fn normalize_segment(
    bytes: &[u8],
    previous: Option<u8>,
    trim_trailing: bool,
) -> Cow<'_, [u8]> {
    let bytes = if trim_trailing {
        let end = bytes
            .iter()
            .rposition(|&byte| byte != b' ' && byte != b'\t')
            .map_or(0, |index| index + 1);
        &bytes[..end]
    } else {
        bytes
    };
    if !bytes.contains(&b'\t')
        && !bytes.windows(2).any(|pair| pair == b"  ")
        && !(previous == Some(b' ') && bytes.first() == Some(&b' '))
    {
        return Cow::Borrowed(bytes);
    }
    let mut out = Vec::with_capacity(bytes.len());
    let mut last = previous;
    for &byte in bytes {
        let byte = if byte == b'\t' { b' ' } else { byte };
        if byte == b' ' && last == Some(b' ') {
            continue;
        }
        out.push(byte);
        last = Some(byte);
    }
    Cow::Owned(out)
}

fn parse_entry_rest<'a>(
    data: &'a [u8],
    mut pos: usize,
    name: &'a [u8],
) -> Result<(CsEntry<'a>, usize), String> {
    while pos < data.len() && data[pos].is_ascii_whitespace() {
        pos += 1;
    }
    let len_start = pos;
    while pos < data.len() && data[pos].is_ascii_digit() {
        pos += 1;
    }
    if pos == len_start {
        return Err("CharString entry has no length".into());
    }
    let cslen: usize = std::str::from_utf8(&data[len_start..pos])
        .map_err(|_| "invalid CharString length")?
        .parse()
        .map_err(|_| "invalid CharString length")?;
    let token_prefix_start = pos;
    // ` RD ` / ` -| `: two bytes plus the surrounding spaces.
    while pos < data.len() && data[pos] == b' ' {
        pos += 1;
    }
    let token_start = pos;
    while pos < data.len() && !data[pos].is_ascii_whitespace() && pos - token_start < 2 {
        pos += 1;
    }
    if pos - token_start != 2 {
        return Err("CharString entry has no RD/ND token".into());
    }
    // `t1_getline` sets `cs_start` immediately after the single space that
    // completes the ` RD `/` -| ` suffix, then reads exactly `cslen` bytes
    // through `t1_getbyte`.  The next byte starts the encrypted CharString
    // even when it is itself whitespace, so consume only the separator.
    match data.get(pos) {
        Some(b' ') | Some(b'\t') => pos += 1,
        _ => return Err("CharString entry has no RD/ND separator".into()),
    }
    let token_prefix = normalize_segment(&data[token_prefix_start..pos], Some(b'0'), false);
    let Some(data_end) = pos.checked_add(cslen) else {
        return Err("CharString length is out of range".into());
    };
    if data_end > data.len() {
        return Err("truncated CharString data".into());
    }
    let encrypted = &data[pos..data_end];
    pos = data_end;
    let suffix_start = pos;
    while pos < data.len() && data[pos] != b'\n' && data[pos] != b'\r' {
        pos += 1;
    }
    let previous = encrypted.last().copied();
    let token_suffix = normalize_segment(&data[suffix_start..pos], previous, true);
    if pos < data.len() {
        if data[pos] == b'\r' && data.get(pos + 1) == Some(&b'\n') {
            pos += 2;
        } else {
            pos += 1;
        }
    }
    Ok((
        CsEntry {
            name,
            token_prefix,
            data: Cow::Borrowed(encrypted),
            token_suffix,
            used: false,
            valid: true,
        },
        pos,
    ))
}

fn rewrite_private(
    private: &[u8],
    top_level: &BTreeSet<Vec<u8>>,
    all_glyphs: bool,
    charset: &mut BTreeSet<Vec<u8>>,
    warnings: &mut Vec<String>,
) -> Result<Vec<u8>, String> {
    let mut subrs = parse_cs_section(private, b"/Subrs", true).ok();
    let mut charstrings = parse_cs_section(private, b"/CharStrings", false)?;

    // Prefix through the region before /Subrs (or /CharStrings).
    let prefix_end = subrs.as_ref().map_or(charstrings.start, |s| s.start);
    let mut out = Vec::with_capacity(private.len());
    for line in normalized_lines(&private[..prefix_end]) {
        if !skip_unique_id(&line) {
            out.extend_from_slice(&line);
        }
    }

    let len_iv = scan_len_iv(private).unwrap_or(4);
    if len_iv < 0 {
        return Err("negative Type 1 /lenIV is unsupported".into());
    }
    let mut subsetter = Subsetter::new(
        subrs
            .as_mut()
            .map(|section| std::mem::take(&mut section.entries))
            .unwrap_or_default(),
        std::mem::take(&mut charstrings.entries),
        len_iv,
    );
    subsetter.run(top_level, all_glyphs)?;
    charset.extend(subsetter.charset.iter().cloned());
    warnings.extend(subsetter.warnings.iter().cloned());

    if let Some(section) = &subrs {
        let subr_entries = &subsetter.subrs;
        let subr_max = subr_entries
            .iter()
            .rposition(|entry| entry.used)
            .map(|index| index as i32)
            .unwrap_or(-1);
        let pair = subr_entries
            .iter()
            .find(|entry| entry.valid)
            .map(|entry| (&entry.token_prefix, &entry.token_suffix))
            .ok_or_else(|| "Type 1 /Subrs dictionary is empty".to_string())?;
        let count = (subr_max + 1) as usize;
        out.extend_from_slice(&header_with_count(&section.header, b"/Subrs", count)?);
        let return_data = return_charstring(len_iv);
        for (index, entry) in subr_entries.iter().enumerate().take(count) {
            if entry.used {
                out.extend_from_slice(format!("dup {index} {}", entry.data.len()).as_bytes());
                out.extend_from_slice(&entry.token_prefix);
                out.extend_from_slice(&entry.data);
                out.extend_from_slice(&entry.token_suffix);
                out.push(b'\n');
            } else {
                out.extend_from_slice(format!("dup {index} {}", return_data.len()).as_bytes());
                out.extend_from_slice(pair.0);
                out.extend_from_slice(&return_data);
                // The source prints ` %s` for the second token on the same
                // logical line (the first `t1_putline` has no newline yet).
                let suffix = pair.1.iter().skip_while(|&&b| b == b' ');
                out.push(b' ');
                out.extend(suffix.copied());
                out.push(b'\n');
            }
        }
        // Source `subr_array_end`: bytes between the Subrs entries and the
        // CharStrings header (the scan stops at the header line).
        for line in normalized_lines(&private[section.after_entries..charstrings.start]) {
            out.extend_from_slice(&line);
        }
    }

    // CharStrings.
    let entries = &subsetter.charstrings;
    let used_count = entries.iter().filter(|entry| entry.used).count();
    out.extend_from_slice(&header_with_count(
        &charstrings.header,
        b"/CharStrings",
        used_count,
    )?);
    for entry in entries.iter().filter(|entry| entry.used) {
        out.push(b'/');
        out.extend_from_slice(entry.name);
        out.extend_from_slice(format!(" {}", entry.data.len()).as_bytes());
        out.extend_from_slice(&entry.token_prefix);
        out.extend_from_slice(&entry.data);
        out.extend_from_slice(&entry.token_suffix);
        out.push(b'\n');
    }
    // Source `cs_dict_end` is the first non-entry line after CharStrings
    // (normally `end end`).
    let cs_tail_end = newline_after(private, charstrings.after_entries);
    for line in normalized_lines(&private[charstrings.after_entries..cs_tail_end]) {
        out.extend_from_slice(&line);
    }

    // Trailer through `mark currentfile closefile`.
    let mut pos = cs_tail_end;
    let mut found_end = false;
    while pos < private.len() {
        let end = newline_after(private, pos);
        let raw = &private[pos..end];
        pos = end;
        let Some(line) = normalize_line(raw) else {
            continue;
        };
        out.extend_from_slice(&line);
        if contains(&line, b"mark currentfile closefile") {
            found_end = true;
            break;
        }
    }
    if !found_end {
        return Err("Type 1 eexec data has no closefile marker".into());
    }
    Ok(out)
}

fn scan_len_iv(private: &[u8]) -> Option<i32> {
    for line in lines(private) {
        let line = trim(line);
        if let Some(rest) = line.strip_prefix(b"/lenIV") {
            let value = String::from_utf8_lossy(rest);
            return value
                .split_whitespace()
                .next()
                .and_then(|value| value.parse::<i32>().ok());
        }
    }
    None
}

fn return_charstring(len_iv: i32) -> Vec<u8> {
    let mut plaintext = vec![0u8; len_iv.max(0) as usize];
    plaintext.push(11); // CS_RETURN
    encrypt(&plaintext, CHARSTRING_SEED)
}

#[derive(Clone, Copy)]
struct CcEntry {
    nargs: i32,
    bottom: bool,
    clear: bool,
    valid: bool,
}

fn set_cc(table: &mut [CcEntry; CS_MAX], index: usize, bottom: bool, nargs: i32, clear: bool) {
    table[index] = CcEntry {
        nargs,
        bottom,
        clear,
        valid: true,
    };
}

fn cc_table() -> [CcEntry; CS_MAX] {
    let empty = CcEntry {
        nargs: 0,
        bottom: false,
        clear: false,
        valid: false,
    };
    let mut table = [empty; CS_MAX];
    set_cc(&mut table, 1, true, 2, true); // hstem
    set_cc(&mut table, 3, true, 2, true); // vstem
    set_cc(&mut table, 4, true, 1, true); // vmoveto
    set_cc(&mut table, 5, true, 2, true); // rlineto
    set_cc(&mut table, 6, true, 1, true); // hlineto
    set_cc(&mut table, 7, true, 1, true); // vlineto
    set_cc(&mut table, 8, true, 6, true); // rrcurveto
    set_cc(&mut table, 9, false, 0, true); // closepath
    set_cc(&mut table, 10, false, 1, false); // callsubr
    set_cc(&mut table, 11, false, 0, false); // return
    set_cc(&mut table, 13, true, 2, true); // hsbw
    set_cc(&mut table, 14, false, 0, true); // endchar
    set_cc(&mut table, 21, true, 2, true); // rmoveto
    set_cc(&mut table, 22, true, 1, true); // hmoveto
    set_cc(&mut table, 30, true, 4, true); // vhcurveto
    set_cc(&mut table, 31, true, 4, true); // hvcurveto
    set_cc(&mut table, CS_DOTSECTION, false, 0, true);
    set_cc(&mut table, CS_VSTEM3, true, 6, true);
    set_cc(&mut table, CS_HSTEM3, true, 6, true);
    set_cc(&mut table, CS_SEAC, true, 5, true);
    set_cc(&mut table, CS_SBW, true, 4, true);
    set_cc(&mut table, CS_DIV, false, 2, false);
    set_cc(&mut table, CS_CALLOTHERSUBR, false, 0, false);
    set_cc(&mut table, CS_POP, false, 0, false);
    set_cc(&mut table, CS_SETCURRENTPOINT, true, 2, true);
    table
}

fn standard_glyph_name(code: i32) -> Option<&'static [u8]> {
    if (0..256).contains(&code) {
        Some(STANDARD_ENCODING[code as usize].as_bytes())
    } else {
        None
    }
}

struct Subsetter<'a> {
    subrs: Vec<CsEntry<'a>>,
    charstrings: Vec<CsEntry<'a>>,
    len_iv: i32,
    table: [CcEntry; CS_MAX],
    last_other_subr3: i32,
    stack: Vec<i32>,
    charset: BTreeSet<Vec<u8>>,
    warnings: Vec<String>,
}

impl<'a> Subsetter<'a> {
    fn new(subrs: Vec<CsEntry<'a>>, charstrings: Vec<CsEntry<'a>>, len_iv: i32) -> Self {
        Subsetter {
            subrs,
            charstrings,
            len_iv,
            table: cc_table(),
            last_other_subr3: 3,
            stack: Vec::new(),
            charset: BTreeSet::new(),
            warnings: Vec::new(),
        }
    }

    fn run(&mut self, top_level: &BTreeSet<Vec<u8>>, all_glyphs: bool) -> Result<(), String> {
        if all_glyphs {
            for entry in &mut self.charstrings {
                entry.used = entry.valid;
            }
            for entry in &mut self.subrs {
                entry.used = entry.valid;
            }
            return Ok(());
        }
        // The source marks the first four subrs without parsing.
        for entry in self.subrs.iter_mut().take(4) {
            entry.used = true;
        }
        self.mark_glyph(NOTDEF)?;
        for name in top_level {
            self.mark_glyph(name)?;
        }
        Ok(())
    }

    fn mark_glyph(&mut self, name: &[u8]) -> Result<(), String> {
        let Some(index) = self.charstrings.iter().position(|entry| entry.name == name) else {
            self.warnings.push(format!(
                "glyph `{}' undefined",
                String::from_utf8_lossy(name)
            ));
            return Ok(());
        };
        if !self.charstrings[index].valid || self.charstrings[index].used {
            return Ok(());
        }
        self.charstrings[index].used = true;
        self.decode(false, index)
    }

    fn mark_subr(&mut self, index: usize) -> Result<(), String> {
        if index >= self.subrs.len() {
            return Err(format!("Subrs entry index out of range ({index})"));
        }
        if !self.subrs[index].valid {
            return Err(format!("cannot call invalid Subr ({index})"));
        }
        self.subrs[index].used = true;
        self.decode(true, index)
    }

    fn decode(&mut self, is_subr: bool, index: usize) -> Result<(), String> {
        let data = if is_subr {
            &self.subrs[index].data
        } else {
            &self.charstrings[index].data
        };
        let plain = decrypt(data, CHARSTRING_SEED);
        if plain.len() < self.len_iv as usize {
            return Err("Type 1 CharString shorter than /lenIV".into());
        }
        let mut data = &plain[self.len_iv as usize..];
        let mut last_cmd = 0usize;
        let result = self.decode_bytes(&mut data, &mut last_cmd);
        if result.is_err() {
            if is_subr {
                self.subrs[index].valid = false;
                self.subrs[index].used = false;
            } else {
                self.charstrings[index].valid = false;
                self.charstrings[index].used = false;
            }
            self.stack.clear();
            return result;
        }
        if is_subr && last_cmd != 11 {
            self.warnings
                .push("last command in subr is not a RETURN; adding it".to_string());
            append_return(&mut self.subrs[index])?;
        }
        Ok(())
    }

    fn decode_bytes(&mut self, data: &mut &[u8], last_cmd: &mut usize) -> Result<(), String> {
        while !data.is_empty() {
            let byte = data[0];
            *data = &data[1..];
            if byte >= 32 {
                let value = if byte <= 246 {
                    byte as i32 - 139
                } else if byte <= 250 {
                    let next = *data
                        .first()
                        .ok_or_else(|| "truncated Type 1 CharString number".to_string())?
                        as i32;
                    *data = &data[1..];
                    ((byte as i32 - 247) << 8) + 108 + next
                } else if byte <= 254 {
                    let next = *data
                        .first()
                        .ok_or_else(|| "truncated Type 1 CharString number".to_string())?
                        as i32;
                    *data = &data[1..];
                    -((byte as i32 - 251) << 8) - 108 - next
                } else {
                    if data.len() < 4 {
                        return Err("truncated Type 1 CharString number".into());
                    }
                    let value = i32::from_be_bytes([data[0], data[1], data[2], data[3]]);
                    *data = &data[4..];
                    value
                };
                self.stack.push(value);
                continue;
            }
            let mut command = byte as usize;
            if command == 12 {
                let escape = *data
                    .first()
                    .ok_or_else(|| "truncated Type 1 escape command".to_string())?;
                *data = &data[1..];
                command = escape as usize + CS_1BYTE_MAX;
            }
            if command >= CS_MAX {
                return Err(format!("CharString command out of range: {command}"));
            }
            let cc = self.table[command];
            if !cc.valid {
                return Err(format!("CharString command not valid: {command}"));
            }
            if cc.bottom && self.stack.len() != cc.nargs as usize {
                return Err(format!(
                    "CharString stack has {} entries, command {command} needs {}",
                    self.stack.len(),
                    cc.nargs
                ));
            }
            *last_cmd = command;
            match command {
                10 => {
                    let index = self.stack.pop().unwrap_or(-1);
                    if index < 0 {
                        return Err(format!("Subrs entry index out of range ({index})"));
                    }
                    self.mark_subr(index as usize)?;
                }
                CS_DIV => {
                    if self.stack.len() < 2 {
                        return Err("CharString div stack underflow".into());
                    }
                    self.stack.truncate(self.stack.len() - 2);
                    self.stack.push(0);
                }
                CS_CALLOTHERSUBR => {
                    let top = *self.stack.last().unwrap_or(&0);
                    if top == 3 {
                        if self.stack.len() < 3 {
                            return Err("CharString callothersubr stack underflow".into());
                        }
                        self.last_other_subr3 = self.stack[self.stack.len() - 3];
                    }
                    if self.stack.len() < 2 {
                        return Err("CharString callothersubr stack underflow".into());
                    }
                    let pop = self.stack[self.stack.len() - 2] + 2;
                    if pop < 0 || self.stack.len() < pop as usize {
                        return Err("CharString callothersubr stack underflow".into());
                    }
                    self.stack.truncate(self.stack.len() - pop as usize);
                }
                CS_POP => self.stack.push(self.last_other_subr3),
                CS_SEAC => {
                    if self.stack.len() < 5 {
                        return Err("CharString seac stack underflow".into());
                    }
                    let base = self.stack[3];
                    let accent = self.stack[4];
                    self.stack.clear();
                    for code in [base, accent] {
                        let name = standard_glyph_name(code)
                            .ok_or_else(|| format!("CharString seac code out of range ({code})"))?;
                        self.mark_glyph(name)?;
                        self.charset.insert(name.to_vec());
                    }
                }
                _ => {
                    if cc.clear {
                        self.stack.clear();
                    }
                }
            }
        }
        Ok(())
    }
}

fn append_return(entry: &mut CsEntry<'_>) -> Result<(), String> {
    let mut cr = CHARSTRING_SEED;
    let mut plain = Vec::with_capacity(entry.data.len() + 1);
    for &cipher in entry.data.iter() {
        plain.push(cdecrypt(cipher, &mut cr));
    }
    plain.push(11);
    entry.data = Cow::Owned(encrypt(&plain, CHARSTRING_SEED));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn encrypt_charstring(plain: &[u8], len_iv: usize) -> Vec<u8> {
        let mut data = vec![0u8; len_iv];
        data.extend_from_slice(plain);
        encrypt(&data, CHARSTRING_SEED)
    }

    fn synthetic_program() -> Vec<u8> {
        let mut clear = b"%!PS-AdobeFont-1.0: Test\n/FontName /Test def\n/FontType 1 def\n/FontBBox {0 0 1000 1000} readonly def\n/Encoding 256 array\n0 1 255 {1 index exch /.notdef put} for\ndup 65 /A put\ndup 66 /B put\ndup 67 /C put\nreadonly def\ncurrentfile eexec\n".to_vec();
        let subr0 = encrypt_charstring(&[140, 10, 11], 0); // 1 callsubr return
        let subr1 = encrypt_charstring(&[11], 0);
        let subr2 = encrypt_charstring(&[11], 0);
        let subr3 = encrypt_charstring(&[11], 0);
        let subr4 = encrypt_charstring(&[11], 0);
        let subr5 = encrypt_charstring(&[11], 0);
        let glyph_a = encrypt_charstring(&[139, 139, 139, 205, 206, 12, 6, 14], 0); // seac B C
        let glyph_b = encrypt_charstring(&[139, 10, 14], 0); // 0 callsubr endchar
        let glyph_c = encrypt_charstring(&[11], 0);
        let glyph_notdef = encrypt_charstring(&[11], 0);
        let mut private =
            b"dup\n/Private 8 dict dup begin\n/lenIV 0 def\n/Subrs 6 array\n".to_vec();
        for (index, data) in [&subr0, &subr1, &subr2, &subr3, &subr4, &subr5]
            .into_iter()
            .enumerate()
        {
            private.extend_from_slice(format!("dup {index} {} RD ", data.len()).as_bytes());
            private.extend_from_slice(data);
            private.extend_from_slice(b" NP\n");
        }
        private.extend_from_slice(b"ND\n/CharStrings 4 dict dup begin\n");
        for (name, data) in [
            ("A", &glyph_a),
            ("B", &glyph_b),
            ("C", &glyph_c),
            (".notdef", &glyph_notdef),
        ] {
            private.extend_from_slice(format!("/{name} {} RD ", data.len()).as_bytes());
            private.extend_from_slice(data);
            private.extend_from_slice(b" ND\n");
        }
        private.extend_from_slice(
            b"end end\nreadonly put\nput\ndup/FontName get exch definefont pop\n mark currentfile closefile\n",
        );
        let mut padded = vec![0u8; 4];
        padded.extend_from_slice(&private);
        let encrypted = encrypt(&padded, EEXEC_SEED);
        clear.extend_from_slice(&encrypted);
        clear
    }

    fn used(names: &[&[u8]]) -> BTreeSet<Vec<u8>> {
        names.iter().map(|name| name.to_vec()).collect()
    }

    #[test]
    fn subset_follows_subrs_and_seac_and_rewrites_dictionaries() {
        let program = synthetic_program();
        let len1 = find(&program, b"currentfile eexec").unwrap() + b"currentfile eexec\n".len();
        let mut builtin: [Option<Vec<u8>>; 256] = std::array::from_fn(|_| None);
        builtin[65] = Some(b"A".to_vec());
        builtin[66] = Some(b"B".to_vec());
        builtin[67] = Some(b"C".to_vec());
        let top = used(&[b"A"]);
        let mut tags = HashSet::new();
        let tag = make_subset_tag(&top, b"Test", &mut tags);
        let output = subset_program(
            &program,
            len1 as u32,
            (program.len() - len1) as u32,
            &builtin,
            false,
            &top,
            false,
            &tag,
            0,
            0,
        )
        .unwrap();

        assert_eq!(tag, "UYACKR", "pinned make_subset_tag vector");
        assert_eq!(
            output.charset,
            used(&[b"A", b"B", b"C"]),
            "seac base/accent glyphs join /CharSet"
        );
        let clear_end = output.len1 as usize;
        let clear = &output.program[..clear_end];
        assert!(
            clear
                .windows(tag.len() + 1 + b"Test".len())
                .any(|window| window == format!("{tag}+Test").as_bytes()),
            "program /FontName is tagged"
        );
        assert!(
            clear
                .windows(b"dup 65 /A put".len())
                .any(|window| window == b"dup 65 /A put"),
            "used program /Encoding names the used glyph"
        );
        assert!(
            !clear
                .windows(b"dup 66 /B put".len())
                .any(|window| window == b"dup 66 /B put"),
            "unused encoding names are dropped from the program"
        );

        let mut padded = decrypt(&output.program[clear_end..], EEXEC_SEED);
        padded.drain(..4);
        let private = String::from_utf8_lossy(&padded);
        assert!(private.contains("/Subrs 4 array"), "{private}");
        assert!(
            private.contains("/CharStrings 4 dict dup begin"),
            "{private}"
        );
        assert!(private.contains("\n/A "), "{private}");
        assert!(private.contains("\n/B "), "{private}");
        assert!(private.contains("\n/C "), "{private}");
        assert!(private.contains("\n/.notdef "), "{private}");
    }

    /// PazoMath-style private dictionaries use CR line endings and a
    /// `/CharStrings` header prefixed by `2 index`; `writet1.c` reads both
    /// through `append_char_to_buf`, which turns CR into LF.
    fn synthetic_cr_program() -> Vec<u8> {
        let mut clear = b"%!PS-AdobeFont-1.0: Test\n/FontName /Test def\n/FontType 1 def\n/FontBBox {0 0 1000 1000} readonly def\n/Encoding 256 array\n0 1 255 {1 index exch /.notdef put} for\ndup 65 /A put\ndup 66 /B put\nreadonly def\ncurrentfile eexec\n".to_vec();
        let subr0 = encrypt_charstring(&[11], 0); // return
        let subr1 = encrypt_charstring(&[11], 0);
        let glyph_a = encrypt_charstring(&[139, 10, 14], 0); // 0 callsubr endchar
        let glyph_b = encrypt_charstring(&[14], 0);
        let glyph_notdef = encrypt_charstring(&[14], 0);
        let mut private =
            b"1234dup /Private 4 dict dup begin\r/lenIV 0 def\r/Subrs 2 array\r".to_vec();
        for (index, data) in [&subr0, &subr1].into_iter().enumerate() {
            private.extend_from_slice(format!("dup {index} {} RD ", data.len()).as_bytes());
            private.extend_from_slice(data);
            private.extend_from_slice(b" NP\r");
        }
        private.extend_from_slice(b"ND\r2 index /CharStrings 3 dict dup begin\r");
        for (name, data) in [("A", &glyph_a), ("B", &glyph_b), (".notdef", &glyph_notdef)] {
            private.extend_from_slice(format!("/{name} {} RD ", data.len()).as_bytes());
            private.extend_from_slice(data);
            private.extend_from_slice(b" ND\r");
        }
        private.extend_from_slice(
            b"end\rend\rreadonly put\rput\rdup/FontName get exch definefont pop\rmark currentfile closefile\r",
        );
        clear.extend_from_slice(&encrypt(&private, EEXEC_SEED));
        clear
    }

    #[test]
    fn cr_line_endings_and_prefixed_charstrings_header_subset() {
        let program = synthetic_cr_program();
        let len1 = find(&program, b"currentfile eexec").unwrap() + b"currentfile eexec\n".len();
        let mut builtin: [Option<Vec<u8>>; 256] = std::array::from_fn(|_| None);
        builtin[65] = Some(b"A".to_vec());
        builtin[66] = Some(b"B".to_vec());
        let top = used(&[b"A"]);
        let mut tags = HashSet::new();
        let tag = make_subset_tag(&top, b"Test", &mut tags);
        let output = subset_program(
            &program,
            len1 as u32,
            (program.len() - len1) as u32,
            &builtin,
            false,
            &top,
            false,
            &tag,
            0,
            0,
        )
        .unwrap();
        let mut padded = decrypt(&output.program[output.len1 as usize..], EEXEC_SEED);
        padded.drain(..4);
        let private = String::from_utf8_lossy(&padded);
        assert!(
            private.contains("2 index /CharStrings 2 dict dup begin\n"),
            "prefixed CharStrings header is not preserved with the used count:\n{private}"
        );
        assert!(private.contains("/Subrs 2 array\n"), "{private}");
        assert!(private.contains("\n/A "), "used glyph missing:\n{private}");
        assert!(
            !private.contains("\n/B "),
            "unused glyph was retained:\n{private}"
        );
    }

    #[test]
    fn reordered_subrs_emit_the_same_subset() {
        let program = synthetic_program();
        let len1 = find(&program, b"currentfile eexec").unwrap() + b"currentfile eexec\n".len();
        let private = decrypt(&program[len1..], EEXEC_SEED)[4..].to_vec();
        let section = parse_cs_section(&private, b"/Subrs", true).unwrap();
        let start = newline_after(&private, section.start);
        let mut pos = start;
        let mut records = Vec::new();
        while pos < section.after_entries {
            let (_, _, next) = parse_cs_entry(&private, pos).unwrap();
            records.push(&private[pos..next]);
            pos = next;
        }
        let mut reordered = private[..start].to_vec();
        for record in records.into_iter().rev() {
            reordered.extend_from_slice(record);
        }
        reordered.extend_from_slice(&private[section.after_entries..]);
        let subset = |bytes: &[u8]| {
            rewrite_private(
                bytes,
                &used(&[b"A"]),
                false,
                &mut BTreeSet::new(),
                &mut Vec::new(),
            )
            .unwrap()
        };
        assert_eq!(subset(&private), subset(&reordered));
    }

    #[test]
    fn sparse_subrs_keep_declared_array_indices() {
        let data = encrypt_charstring(&[11], 0);
        let mut private = b"/Subrs 8 array\n".to_vec();
        private.extend_from_slice(format!("dup 7 {} RD ", data.len()).as_bytes());
        private.extend_from_slice(&data);
        private.extend_from_slice(b" NP\nND\n");
        let section = parse_cs_section(&private, b"/Subrs", true).unwrap();
        assert_eq!(section.entries.len(), 8);
        assert!(section.entries[..7].iter().all(|entry| !entry.valid));
        assert!(section.entries[7].valid);
        let mut subsetter = Subsetter::new(section.entries, Vec::new(), 0);
        subsetter.mark_subr(7).unwrap();
        assert!(subsetter.subrs[7].used);
        assert!(subsetter.subrs[..7].iter().all(|entry| !entry.used));
    }

    #[test]
    fn subset_tag_matches_pinned_md5_formula() {
        let mut tags = HashSet::new();
        assert_eq!(
            make_subset_tag(&used(&[b"B", b"A"]), b"Test", &mut tags),
            "FQWHBQ"
        );
        // A repeated glyph set collides; the counter advances.
        assert_ne!(
            make_subset_tag(&used(&[b"A", b"B"]), b"Test", &mut tags),
            "FQWHBQ"
        );
    }

    /// A CharString entry's data starts after exactly one separator byte.
    /// `writet1.c` sets `cs_start` after the space ending the ` RD ` / ` -| `
    /// suffix and reads `cslen` bytes, so a first encrypted byte of `0x20`,
    /// tab, CR or LF is payload, not skippable header whitespace.
    #[test]
    fn charstring_entries_keep_data_leading_whitespace() {
        let cases: [(&[u8], &[u8], &[u8]); 6] = [
            (b"A", b"RD", b"\x20ABC"),
            (b"B", b"-|", b"\x09ABC"),
            (b"C", b"RD", b"\x0d\x0a\x09\x20"),
            (b"D", b"RD", b"\x20"),
            (b"E", b"RD", b""),
            (b"F", b"RD", b"\x20ABC"),
        ];
        let mut private = b"/CharStrings 6 dict dup begin\n".to_vec();
        for (index, (name, token, payload)) in cases.iter().enumerate() {
            private.push(b'/');
            private.extend_from_slice(name);
            private.extend_from_slice(format!(" {} ", payload.len()).as_bytes());
            private.extend_from_slice(token);
            // Case F uses a tab as the one separator byte; the other five
            // use the ordinary space.
            private.push(if index == 5 { b'\t' } else { b' ' });
            private.extend_from_slice(payload);
            private.extend_from_slice(if *token == b"-|" {
                b" |-".as_slice()
            } else {
                b" ND".as_slice()
            });
            private.push(b'\n');
        }
        private.extend_from_slice(b"end\n");

        let section = parse_cs_section(&private, b"/CharStrings", false).unwrap();
        assert_eq!(section.entries.len(), cases.len());
        for (entry, (name, _token, payload)) in section.entries.iter().zip(cases.iter()) {
            assert_eq!(entry.name, *name);
            assert_eq!(
                entry.data,
                *payload,
                "entry {} lost payload bytes after the separator",
                String::from_utf8_lossy(name)
            );
            assert!(entry.valid);
        }
    }

    #[test]
    fn malformed_charstring_entries_are_typed_errors() {
        fn error(private: &[u8]) -> String {
            parse_cs_section(private, b"/CharStrings", false)
                .expect_err("malformed CharString entry parsed")
        }

        assert!(
            error(b"/CharStrings 2 dict dup begin\n/A 9 RD \x20\x21\x22\n")
                .contains("truncated CharString data")
        );
        assert!(error(b"/CharStrings 2 dict dup begin\n/A 4 RD\n").contains("no RD/ND separator"));
        assert!(error(b"/CharStrings 2 dict dup begin\n/A 4 RD\r\n").contains("no RD/ND separator"));
        assert!(error(b"/CharStrings 2 dict dup begin\n/A 4 A\n").contains("no RD/ND token"));
        assert!(
            error(b"/CharStrings 2 dict dup begin\n/A RD \x20\x21\x22\x23\n").contains("no length")
        );
        assert!(
            error(b"/CharStrings 2 dict dup begin\n/A 18446744073709551615 RD \x20\x21\n")
                .contains("CharString length")
        );
        // A zero-length entry is structurally valid: the separator is
        // present, no payload is consumed, and the next entry starts on the
        // following line.
        let zero = parse_cs_section(
            b"/CharStrings 2 dict dup begin\n/A 0 RD \n/B 1 RD \x20\n",
            b"/CharStrings",
            false,
        )
        .unwrap();
        assert_eq!(zero.entries.len(), 2);
        assert!(zero.entries[0].data.is_empty());
        assert_eq!(zero.entries[1].data.as_ref(), b"\x20");
    }

    /// End-to-end: a valid CharString whose first *encrypted* byte is `0x20`
    /// is decoded through the real subsetter for both separator tokens.
    #[test]
    fn subset_preserves_charstrings_encrypted_to_leading_space() {
        // lenIV 0 and a first plaintext byte of 0x30 encrypts to 0x20.
        let plain = [0x30u8, 0x8b, 0x0d, 0x8b, 0x8b, 0x15, 0x0e];
        let encrypted = encrypt_charstring(&plain, 0);
        assert_eq!(encrypted.first(), Some(&0x20));
        let notdef = encrypt_charstring(&[0x0e], 0);

        let mut private =
            b"/Private 4 dict dup begin\n/lenIV 0 def\n/CharStrings 3 dict dup begin\n".to_vec();
        for (name, token, data) in [
            (b"A".as_slice(), b"RD".as_slice(), &encrypted),
            (b"B".as_slice(), b"-|".as_slice(), &encrypted),
            (b".notdef".as_slice(), b"RD".as_slice(), &notdef),
        ] {
            private.push(b'/');
            private.extend_from_slice(name);
            private.extend_from_slice(format!(" {} ", data.len()).as_bytes());
            private.extend_from_slice(token);
            private.push(b' ');
            private.extend_from_slice(data);
            private.extend_from_slice(if token == b"-|" {
                b" |-".as_slice()
            } else {
                b" ND".as_slice()
            });
            private.push(b'\n');
        }
        private.extend_from_slice(
            b"end end\nreadonly put\nput\ndup/FontName get exch definefont pop\n mark currentfile closefile\n",
        );

        let mut program = b"%!PS-AdobeFont-1.0: Test\n/FontName /Test def\n/FontType 1 def\n/FontBBox {0 0 1000 1000} readonly def\n/Encoding 256 array\n0 1 255 {1 index exch /.notdef put} for\ndup 65 /A put\ndup 66 /B put\nreadonly def\ncurrentfile eexec\n".to_vec();
        let mut padded = vec![0u8; 4];
        padded.extend_from_slice(&private);
        let encrypted_program = encrypt(&padded, EEXEC_SEED);
        program.extend_from_slice(&encrypted_program);
        let len1 = find(&program, b"currentfile eexec").unwrap() + b"currentfile eexec\n".len();

        let mut builtin: [Option<Vec<u8>>; 256] = std::array::from_fn(|_| None);
        builtin[65] = Some(b"A".to_vec());
        builtin[66] = Some(b"B".to_vec());
        let top = used(&[b"A", b"B"]);
        let output = subset_program(
            &program,
            len1 as u32,
            (program.len() - len1) as u32,
            &builtin,
            false,
            &top,
            false,
            "UYACKR",
            0,
            0,
        )
        .unwrap();
        assert_eq!(output.charset, used(&[b"A", b"B"]));
        let mut padded = decrypt(&output.program[output.len1 as usize..], EEXEC_SEED);
        padded.drain(..4);
        for (header, token) in [(b"/A 7 RD ".as_slice(), b"RD"), (b"/B 7 -| ", b"-|")] {
            let start = find(&padded, header).unwrap_or_else(|| {
                panic!(
                    "missing {} entry in subset:\n{}",
                    String::from_utf8_lossy(header),
                    String::from_utf8_lossy(&padded)
                )
            });
            let data_start = start + header.len();
            assert_eq!(
                &padded[data_start..data_start + encrypted.len()],
                encrypted.as_slice(),
                "{} payload was shifted",
                String::from_utf8_lossy(token)
            );
        }
    }

    #[test]
    fn whole_glyph_mode_marks_every_charstring_but_keeps_charset_top_level() {
        let program = synthetic_program();
        let len1 = find(&program, b"currentfile eexec").unwrap() + b"currentfile eexec\n".len();
        let mut builtin: [Option<Vec<u8>>; 256] = std::array::from_fn(|_| None);
        builtin[65] = Some(b"A".to_vec());
        let top = used(&[b"A"]);
        let mut tags = HashSet::new();
        let tag = make_subset_tag(&top, b"Test", &mut tags);
        let output = subset_program(
            &program,
            len1 as u32,
            (program.len() - len1) as u32,
            &builtin,
            false,
            &top,
            true,
            &tag,
            0,
            0,
        )
        .unwrap();
        let mut padded = decrypt(&output.program[output.len1 as usize..], EEXEC_SEED);
        padded.drain(..4);
        let private = String::from_utf8_lossy(&padded);
        assert!(private.contains("/Subrs 6 array"), "{private}");
        assert!(
            private.contains("/CharStrings 4 dict dup begin"),
            "{private}"
        );
        assert_eq!(
            output.charset,
            used(&[b"A"]),
            "all_glyphs does not add charstrings to the CharSet name set"
        );
    }

    #[test]
    fn format_c_g_matches_pdftex_printf_g() {
        assert_eq!(format_c_g(0.0), "0");
        assert_eq!(format_c_g(-0.0), "-0");
        assert_eq!(format_c_g(0.001), "0.001");
        assert_eq!(format_c_g(0.000167), "0.000167");
        assert_eq!(format_c_g(1e-6), "1e-06");
        assert_eq!(format_c_g(-45.0), "-45");
        assert_eq!(format_c_g(-9.4809036180), "-9.4809");
        assert_eq!(format_c_g(-0.0572957604), "-0.0572958");
        assert_eq!(format_c_g(0.000151782), "0.000151782");
        assert_eq!(format_c_g(0.000591741), "0.000591741");
        assert_eq!(format_c_g(0.0002004), "0.0002004");
        assert_eq!(format_c_g(-0.0008), "-0.0008");
        assert_eq!(format_c_g(1_000_000.0), "1e+06");
    }

    #[test]
    fn slant_and_extend_rewrite_subset_and_full_clear_headers() {
        let mut clear = b"%!PS-AdobeFont-1.0: Test\n/ItalicAngle -10 def\n/FontName /Test def\n/UniqueID 12345 def\n/FontType 1 def\n/FontMatrix [0.002 0.0001 0.0003 0.004 0.005 0.006] readonly def\n/FontBBox {0 0 1000 1000} readonly def\n/Encoding 256 array\n0 1 255 {1 index exch /.notdef put} for\ndup 65 /A put\nreadonly def\ncurrentfile eexec\n".to_vec();
        let glyph_a = encrypt_charstring(&[14], 0);
        let glyph_notdef = encrypt_charstring(&[14], 0);
        let mut private =
            b"1234dup /Private 4 dict dup begin\n/lenIV 0 def\n/CharStrings 2 dict dup begin\n"
                .to_vec();
        for (name, data) in [("A", &glyph_a), (".notdef", &glyph_notdef)] {
            private.extend_from_slice(format!("/{name} {} RD ", data.len()).as_bytes());
            private.extend_from_slice(data);
            private.extend_from_slice(b" ND\n");
        }
        private.extend_from_slice(
            b"end\nend\nreadonly put\nput\ndup/FontName get exch definefont pop\nmark currentfile closefile\n",
        );
        let len1 = clear.len();
        clear.extend_from_slice(&encrypt(&private, EEXEC_SEED));
        let len2 = clear.len() - len1;

        let mut builtin: [Option<Vec<u8>>; 256] = std::array::from_fn(|_| None);
        builtin[65] = Some(b"A".to_vec());
        let top = used(&[b"A"]);
        let mut tags = HashSet::new();
        let tag = make_subset_tag(&top, b"Test-Slant_200-Extend_1500", &mut tags);
        let output = subset_program(
            &clear,
            len1 as u32,
            len2 as u32,
            &builtin,
            false,
            &top,
            false,
            &tag,
            200,
            1500,
        )
        .unwrap();
        let subset_clear = String::from_utf8_lossy(&output.program[..output.len1 as usize]);
        assert!(
            subset_clear.contains(&format!("/FontName /{tag}+Test-Slant_200-Extend_1500 def\n")),
            "{subset_clear}"
        );
        assert!(
            subset_clear.contains(
                "/FontMatrix [0.00303 0.0001 0.00165 0.004 0.0093 0.006 ] readonly def\n"
            ),
            "{subset_clear}"
        );
        assert!(
            subset_clear.contains("/ItalicAngle -21.3099 def\n"),
            "{subset_clear}"
        );
        assert!(!subset_clear.contains("/UniqueID"), "{subset_clear}");

        // Non-subsetted full inclusion transforms FontMatrix and ItalicAngle
        // while keeping original /FontName, /UniqueID, and encrypted bytes.
        let (full, full_len1, full_len2, full_len3) =
            transform_full_program(&clear, len1 as u32, len2 as u32, 200, 1500);
        assert_eq!(full_len2, len2 as u32);
        assert_eq!(full_len3, 0);
        assert_eq!(&full[full_len1 as usize..], &clear[len1..]);
        let full_clear = String::from_utf8_lossy(&full[..full_len1 as usize]);
        assert!(full_clear.contains("/FontName /Test def\n"), "{full_clear}");
        assert!(full_clear.contains("/UniqueID 12345 def\n"), "{full_clear}");
        assert!(
            full_clear.contains(
                "/FontMatrix [0.00303 0.0001 0.00165 0.004 0.0093 0.006 ] readonly def\n"
            ),
            "{full_clear}"
        );
        assert!(
            full_clear.contains("/ItalicAngle -21.3099 def\n"),
            "{full_clear}"
        );
    }
}
