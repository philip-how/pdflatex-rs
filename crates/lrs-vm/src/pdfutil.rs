//! pdfTeX utility conversions (`pdftexdir/utils.c`, `lib/texmfmp.c`).
//!
//! These are the string and file functions behind `\pdfescapestring` and
//! friends.  File lookup goes through the host's kpathsea resolver, so the
//! search order and default suffixes are pdfTeX's.

use std::path::PathBuf;

use crate::host::Host;
use crate::pdfstate::PdfState;

pub const PDFTEX_VERSION: i32 = 140;
pub const PDFTEX_REVISION: &str = "29";
pub const PDFTEX_BANNER: &str =
    "This is pdfTeX, Version 3.141592653-2.6-1.40.29 (TeX Live 2026) kpathsea version 6.4.2";

/// `escapestring` (`utils.c`): a PDF literal string body.
pub fn escape_string(input: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(input.len());
    for &ch in input {
        if ch < b'!' || ch > b'~' {
            out.push(b'\\');
            out.push(b'0' + (ch >> 6));
            out.push(b'0' + ((ch >> 3) & 7));
            out.push(b'0' + (ch & 7));
        } else {
            if ch == b'(' || ch == b')' || ch == b'\\' {
                out.push(b'\\');
            }
            out.push(ch);
        }
    }
    out
}

/// `escapename` (`utils.c`): a PDF name body (without the leading slash).
pub fn escape_name(input: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(input.len());
    for &ch in input {
        if (1..=32).contains(&ch) || ch >= 127 {
            out.push(b'#');
            out.extend_from_slice(format!("{:02X}", ch).as_bytes());
            continue;
        }
        match ch {
            0 => {}
            35 | 37 | 40 | 41 | 47 | 60 | 62 | 91 | 93 | 123 | 125 => {
                out.push(b'#');
                out.extend_from_slice(format!("{:02X}", ch).as_bytes());
            }
            _ => out.push(ch),
        }
    }
    out
}

/// `escapehex` (`utils.c`).
pub fn escape_hex(input: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(input.len() * 2);
    for &ch in input {
        out.extend_from_slice(format!("{:02X}", ch).as_bytes());
    }
    out
}

/// `unescapehex` (`utils.c`): invalid digits are ignored, an odd final nibble
/// becomes the high half of the last byte.
pub fn unescape_hex(input: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(input.len() / 2);
    let mut high: Option<u8> = None;
    for &ch in input {
        let v = match ch {
            b'0'..=b'9' => ch - b'0',
            b'A'..=b'F' => ch - b'A' + 10,
            b'a'..=b'f' => ch - b'a' + 10,
            _ => continue,
        };
        match high.take() {
            None => high = Some(v << 4),
            Some(h) => out.push(h + v),
        }
    }
    if let Some(h) = high {
        out.push(h);
    }
    out
}

// ---------------------------------------------------------------------
// MD5 (RFC 1321), as used by pdfTeX's `getmd5sum`.
// ---------------------------------------------------------------------

const S: [u32; 64] = [
    7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 5, 9, 14, 20, 5, 9, 14, 20, 5, 9,
    14, 20, 5, 9, 14, 20, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 6, 10, 15,
    21, 6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21,
];

const K: [u32; 64] = [
    0xd76aa478, 0xe8c7b756, 0x242070db, 0xc1bdceee, 0xf57c0faf, 0x4787c62a, 0xa8304613, 0xfd469501,
    0x698098d8, 0x8b44f7af, 0xffff5bb1, 0x895cd7be, 0x6b901122, 0xfd987193, 0xa679438e, 0x49b40821,
    0xf61e2562, 0xc040b340, 0x265e5a51, 0xe9b6c7aa, 0xd62f105d, 0x02441453, 0xd8a1e681, 0xe7d3fbc8,
    0x21e1cde6, 0xc33707d6, 0xf4d50d87, 0x455a14ed, 0xa9e3e905, 0xfcefa3f8, 0x676f02d9, 0x8d2a4c8a,
    0xfffa3942, 0x8771f681, 0x6d9d6122, 0xfde5380c, 0xa4beea44, 0x4bdecfa9, 0xf6bb4b60, 0xbebfbc70,
    0x289b7ec6, 0xeaa127fa, 0xd4ef3085, 0x04881d05, 0xd9d4d039, 0xe6db99e5, 0x1fa27cf8, 0xc4ac5665,
    0xf4292244, 0x432aff97, 0xab9423a7, 0xfc93a039, 0x655b59c3, 0x8f0ccc92, 0xffeff47d, 0x85845dd1,
    0x6fa87e4f, 0xfe2ce6e0, 0xa3014314, 0x4e0811a1, 0xf7537e82, 0xbd3af235, 0x2ad7d2bb, 0xeb86d391,
];

pub fn md5(input: &[u8]) -> [u8; 16] {
    let mut msg = input.to_vec();
    let bit_len = (input.len() as u64).wrapping_mul(8);
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_le_bytes());
    let mut a0: u32 = 0x67452301;
    let mut b0: u32 = 0xefcdab89;
    let mut c0: u32 = 0x98badcfe;
    let mut d0: u32 = 0x10325476;
    for chunk in msg.chunks_exact(64) {
        let mut m = [0u32; 16];
        for (i, word) in m.iter_mut().enumerate() {
            *word = u32::from_le_bytes([
                chunk[i * 4],
                chunk[i * 4 + 1],
                chunk[i * 4 + 2],
                chunk[i * 4 + 3],
            ]);
        }
        let (mut a, mut b, mut c, mut d) = (a0, b0, c0, d0);
        for i in 0..64 {
            let (f, g) = match i {
                0..=15 => ((b & c) | (!b & d), i),
                16..=31 => ((d & b) | (!d & c), (5 * i + 1) % 16),
                32..=47 => (b ^ c ^ d, (3 * i + 5) % 16),
                _ => (c ^ (b | !d), (7 * i) % 16),
            };
            let f2 = f.wrapping_add(a).wrapping_add(K[i]).wrapping_add(m[g]);
            a = d;
            d = c;
            c = b;
            b = b.wrapping_add(f2.rotate_left(S[i]));
        }
        a0 = a0.wrapping_add(a);
        b0 = b0.wrapping_add(b);
        c0 = c0.wrapping_add(c);
        d0 = d0.wrapping_add(d);
    }
    let mut out = [0u8; 16];
    out[..4].copy_from_slice(&a0.to_le_bytes());
    out[4..8].copy_from_slice(&b0.to_le_bytes());
    out[8..12].copy_from_slice(&c0.to_le_bytes());
    out[12..].copy_from_slice(&d0.to_le_bytes());
    out
}

pub fn md5_hex(input: &[u8]) -> Vec<u8> {
    escape_hex(&md5(input))
}

// ---------------------------------------------------------------------
// Dates (`makepdftime` in lib/texmfmp.c).
// ---------------------------------------------------------------------

/// `makepdftime` (`lib/texmfmp.c`): `D:YYYYmmddHHMMSS` plus the local or
/// UTC timezone suffix.  `localtime_r`/`gmtime_r` are used exactly like the
/// C routine so DST and half-hour zones come out identically.
pub fn pdf_date(epoch: i64, utc: bool) -> String {
    let t = epoch as libc::time_t;
    let mut lt: libc::tm = unsafe { std::mem::zeroed() };
    let mut gt: libc::tm = unsafe { std::mem::zeroed() };
    unsafe {
        if utc {
            libc::gmtime_r(&t, &mut lt);
        } else {
            libc::localtime_r(&t, &mut lt);
        }
        libc::gmtime_r(&t, &mut gt);
    }
    let year = lt.tm_year + 1900;
    let month = lt.tm_mon + 1;
    let day = lt.tm_mday;
    let hour = lt.tm_hour;
    let minute = lt.tm_min;
    let mut second = lt.tm_sec;
    if second >= 60 {
        second = 59;
    }
    let mut s = format!(
        "D:{:04}{:02}{:02}{:02}{:02}{:02}",
        year, month, day, hour, minute, second
    );
    let mut off = 60 * (lt.tm_hour - gt.tm_hour) + lt.tm_min - gt.tm_min;
    if lt.tm_year != gt.tm_year {
        off += if lt.tm_year > gt.tm_year { 1440 } else { -1440 };
    } else if lt.tm_yday != gt.tm_yday {
        off += if lt.tm_yday > gt.tm_yday { 1440 } else { -1440 };
    }
    if off == 0 {
        s.push('Z');
    } else {
        let off_hours = off / 60;
        let off_mins = (off - off_hours * 60).abs();
        s.push_str(&format!("{:+03}'{:02}'", off_hours, off_mins));
    }
    s
}

pub fn creation_date(state: &PdfState, host: &Host) -> String {
    // texmfmp.c initstarttime(): SOURCE_DATE_EPOCH forces UTC.
    pdf_date(state.start_epoch, host.source_date_epoch().is_some())
}

pub fn file_mod_date(state: &PdfState, host: &Host, path: &PathBuf) -> String {
    let mtime = Host::file_metadata(path)
        .and_then(|(_, modified)| modified)
        .unwrap_or(state.start_epoch);
    let use_utc = host.use_utc_file_dates();
    pdf_date(mtime, use_utc)
}

/// Session-aware `\pdffilemoddate`: the attempt view supplies metadata.
pub(crate) fn file_mod_date_observed(
    host: &mut Host,
    path: &PathBuf,
    fallback_epoch: i64,
) -> String {
    let mtime = host
        .file_metadata_io(path)
        .and_then(|(_, modified)| modified)
        .unwrap_or(fallback_epoch);
    let use_utc = host.use_utc_file_dates();
    pdf_date(mtime, use_utc)
}

// ---------------------------------------------------------------------
// File utilities (`find_input_file`, `getfilesize`, `getfiledump`, ...).
// ---------------------------------------------------------------------

pub fn find_input(name: &str) -> Option<PathBuf> {
    let cleaned: String = name.chars().filter(|&c| c != '"').collect();
    Host::find_file(&cleaned, lrs_kpse::Format::Tex).map(|(p, _)| p)
}

fn clean_request(name: &str) -> String {
    name.chars().filter(|&c| c != '"').collect()
}

pub(crate) fn find_input_io(host: &mut Host, name: &str) -> Option<PathBuf> {
    let cleaned = clean_request(name);
    host.find_file_io(&cleaned, lrs_kpse::Format::Tex)
        .map(|(path, _)| path)
}

pub fn file_size(name: &str) -> Option<u64> {
    let path = find_input(name)?;
    Host::file_metadata(&path).map(|(len, _)| len)
}

/// Same lookup/read as [`file_size`], also returning the exact resolved path
/// so the loaded checkpoint profile can revalidate the observation.
pub(crate) fn file_size_observed(name: &str) -> (Option<PathBuf>, Option<u64>) {
    let path = find_input(name);
    let size = path
        .as_ref()
        .and_then(|path| Host::file_metadata(path))
        .map(|(len, _)| len);
    (path, size)
}

pub(crate) fn file_size_observed_io(host: &mut Host, name: &str) -> (Option<PathBuf>, Option<u64>) {
    let path = find_input_io(host, name);
    let size = path
        .as_ref()
        .and_then(|path| host.file_metadata_io(path))
        .map(|(len, _)| len);
    (path, size)
}

pub fn file_dump(name: &str, offset: usize, length: usize) -> Option<Vec<u8>> {
    if length == 0 {
        return Some(Vec::new());
    }
    let path = find_input(name)?;
    let data = Host::read_file(&path)?;
    let start = offset.min(data.len());
    let end = start.saturating_add(length).min(data.len());
    Some(escape_hex(&data[start..end]))
}

pub(crate) fn file_dump_io(
    host: &mut Host,
    name: &str,
    offset: usize,
    length: usize,
) -> (Option<PathBuf>, Option<Vec<u8>>) {
    if length == 0 {
        return (None, Some(Vec::new()));
    }
    let path = find_input_io(host, name);
    let dump = path.as_ref().and_then(|path| {
        host.read_file_range_io(path, offset, length)
            .map(|data| escape_hex(&data))
    });
    (path, dump)
}

/// Same as [`file_dump`] for a nonempty range, also returning the resolved
/// path for checkpoint observation revalidation.
pub(crate) fn file_dump_observed(
    name: &str,
    offset: usize,
    length: usize,
) -> (Option<PathBuf>, Option<Vec<u8>>) {
    let path = find_input(name);
    let dump = path.as_ref().and_then(|path| {
        let data = Host::read_file(path)?;
        let start = offset.min(data.len());
        let end = start.saturating_add(length).min(data.len());
        Some(escape_hex(&data[start..end]))
    });
    (path, dump)
}

pub fn md5_file(name: &str) -> Option<Vec<u8>> {
    let path = find_input(name)?;
    let data = Host::read_file(&path)?;
    Some(md5_hex(&data))
}

pub(crate) fn md5_file_io(host: &mut Host, name: &str) -> (Option<PathBuf>, Option<Vec<u8>>) {
    let path = find_input_io(host, name);
    let digest = path.as_ref().and_then(|path| {
        host.read_file_io(path, crate::session::ReadMode::Digest)
            .map(|data| md5_hex(&data))
    });
    (path, digest)
}

/// Same as [`md5_file`], also returning the resolved path for checkpoint
/// observation revalidation.
pub(crate) fn md5_file_observed(name: &str) -> (Option<PathBuf>, Option<Vec<u8>>) {
    let path = find_input(name);
    let digest = path
        .as_ref()
        .and_then(|path| Host::read_file(path))
        .map(|data| md5_hex(&data));
    (path, digest)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn md5_matches_rfc_1321_vectors() {
        assert_eq!(
            String::from_utf8(md5_hex(b"")).unwrap(),
            "D41D8CD98F00B204E9800998ECF8427E"
        );
        assert_eq!(
            String::from_utf8(md5_hex(b"abc")).unwrap(),
            "900150983CD24FB0D6963F7D28E17F72"
        );
        assert_eq!(
            String::from_utf8(md5_hex(b"The quick brown fox jumps over the lazy dog")).unwrap(),
            "9E107D9D372BB6826BD81D3542A419D6"
        );
    }

    #[test]
    fn pdf_dates_are_utc_under_source_date_epoch() {
        assert_eq!(pdf_date(0, true), "D:19700101000000Z");
        assert_eq!(pdf_date(1_234_567_890, true), "D:20090213233130Z");
    }

    #[test]
    fn escape_functions_match_pdftex() {
        assert_eq!(escape_string(b"a(b)c\\d"), b"a\\(b\\)c\\\\d".to_vec());
        assert_eq!(escape_string(b"\x01\x7f"), b"\\001\\177".to_vec());
        assert_eq!(escape_name(b"a b(c)#d/e"), b"a#20b#28c#29#23d#2Fe".to_vec());
        assert_eq!(escape_hex(b"abc"), b"616263".to_vec());
        assert_eq!(unescape_hex(b"4142434"), b"ABC\x40".to_vec());
        assert_eq!(unescape_hex(b"zz41zz42"), b"AB".to_vec());
    }
}
