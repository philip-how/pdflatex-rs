//! Bounded TeX PK bitmap font decoder and pdfTeX-compatible Type 3 PDF writer
//! (`writet3.c`).
//!
//! Pre-generated PK files are resolved through `lrs-kpse` (`Format::Pk`) without
//! spawning `mktexpk` or expanding shell-escape policy.  Parsing validates the
//! preamble and packet structure up front while keeping raw packet slices;
//! individual glyph bitmaps are decoded only for characters actually emitted,
//! subject to explicit file-size, glyph-dimension, and total-bitmap budgets.

use std::collections::BTreeSet;

use crate::fonts::FontInfo;
use crate::pdf::content::{ONE_HUNDRED_BP, divide_scaled, round_xn_over_d};
use crate::pdf::font::char_range;
use crate::pdf::object::{ObjectStore, PdfObjId, PdfObjectKind};

const PK_PRE: u8 = 247;
const PK_ID: u8 = 89;
const PK_XXX1: u8 = 240;
const PK_XXX4: u8 = 243;
const PK_YYY: u8 = 244;
const PK_POST: u8 = 245;
const PK_NO_OP: u8 = 246;

/// Hard cap on the raw PK file size accepted for decoding (16 MiB).
pub const MAX_PK_FILE_BYTES: usize = 16 * 1024 * 1024;
/// Hard cap on any single PK glyph width or height in pixels.
pub const MAX_PK_GLYPH_DIM: u32 = 4096;
/// Hard cap on total decoded 1-bit raster bytes emitted for one Type 3 font.
pub const MAX_PK_TOTAL_BITMAP_BYTES: usize = 16 * 1024 * 1024;
/// Maximum consecutive zero nybbles in `pk_packed_num` (prevents u32 overflow).
const MAX_PK_PACKED_ZERO_RUN: usize = 7;

/// Parsed header and packet slice for one character inside a PK file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PkGlyphPacket {
    pub width: u32,
    pub height: u32,
    pub hoff: i32,
    pub voff: i32,
    pub dyn_f: u8,
    pub black_first: bool,
    pub body_start: usize,
    pub body_end: usize,
}

/// Validated PK bitmap program ready for on-demand Type 3 glyph emission.
#[derive(Clone, Debug)]
pub struct PkFont {
    pub pk_resolution: u32,
    pub dpi: u32,
    pub lookup_name: String,
    raw: Vec<u8>,
    glyphs: Box<[Option<PkGlyphPacket>; 256]>,
}

/// `pdftex.web` `<Initialize variables for PDF output>`: clamp `\pdfpkresolution`
/// to `72..=8000` (so INITEX's default `0` becomes `72`, while `pdflatex` keeps `600`).
pub fn effective_pk_resolution(raw_pk_resolution: i32) -> u32 {
    if raw_pk_resolution < 72 {
        72
    } else if raw_pk_resolution > 8000 {
        8000
    } else {
        raw_pk_resolution as u32
    }
}

/// `get_pk_res` (`pdftex.web` / `writet3.c`): target PK filename DPI from
/// `fixed_pk_resolution`, font scaled/design size, and `\mag`.
pub fn pk_lookup_dpi(pk_resolution: u32, font_size: i32, font_dsize: i32, mag: i32) -> u32 {
    let base = pk_resolution as i32;
    let dsize = font_dsize.max(1);
    let size = font_size.max(1);
    let scaled = round_xn_over_d(base, size, dsize);
    let with_mag = if mag > 0 && mag != 1000 {
        round_xn_over_d(scaled, mag, 1000)
    } else {
        scaled
    };
    with_mag.max(1) as u32
}

impl PkFont {
    /// Validate a PK byte stream and index all 8-bit glyph packets (`0..=255`).
    pub fn parse(
        raw: Vec<u8>,
        pk_resolution: u32,
        dpi: u32,
        lookup_name: String,
    ) -> Result<Self, String> {
        if raw.len() > MAX_PK_FILE_BYTES {
            return Err(format!(
                "PK file exceeds {} byte limit ({} bytes)",
                MAX_PK_FILE_BYTES,
                raw.len()
            ));
        }
        if raw.len() < 19 || raw[0] != PK_PRE || raw[1] != PK_ID {
            return Err("invalid PK preamble".to_string());
        }
        let comment_len = raw[2] as usize;
        let mut pos = 3usize
            .checked_add(comment_len)
            .and_then(|p| p.checked_add(16))
            .ok_or_else(|| "PK preamble length overflow".to_string())?;
        if pos > raw.len() {
            return Err("truncated PK preamble".to_string());
        }

        let mut glyphs: Box<[Option<PkGlyphPacket>; 256]> = Box::new(std::array::from_fn(|_| None));
        let mut saw_post = false;
        while pos < raw.len() {
            let flag = raw[pos];
            pos += 1;
            if flag == PK_POST {
                saw_post = true;
                break;
            } else if flag == PK_NO_OP {
                continue;
            } else if (PK_XXX1..=PK_XXX4).contains(&flag) {
                let len_bytes = (flag - PK_XXX1 + 1) as usize;
                let special_len = read_be_usize(&raw, &mut pos, len_bytes)?;
                pos = pos
                    .checked_add(special_len)
                    .ok_or_else(|| "PK special length overflow".to_string())?;
                if pos > raw.len() {
                    return Err("truncated PK special".to_string());
                }
            } else if flag == PK_YYY {
                pos = pos
                    .checked_add(4)
                    .ok_or_else(|| "PK numeric special overflow".to_string())?;
                if pos > raw.len() {
                    return Err("truncated PK numeric special".to_string());
                }
            } else if flag >= 240 {
                return Err(format!("invalid PK command byte {flag}"));
            } else {
                let dyn_f = flag >> 4;
                if dyn_f > 14 {
                    return Err(format!("invalid PK dyn_f {dyn_f}"));
                }
                let black_first = (flag & 8) != 0;
                let low = flag & 7;
                let (cc, width, height, hoff, voff, body_start, body_end) = if low == 7 {
                    let pl = read_be_u32(&raw, &mut pos)? as usize;
                    let cc = read_be_u32(&raw, &mut pos)?;
                    let packet_end = pos
                        .checked_add(pl)
                        .ok_or_else(|| "PK long packet length overflow".to_string())?;
                    if pl < 28 || packet_end > raw.len() {
                        return Err("truncated PK long character packet".to_string());
                    }
                    let _tfm = read_be_u32(&raw, &mut pos)?;
                    let _dx = read_be_i32(&raw, &mut pos)?;
                    let _dy = read_be_i32(&raw, &mut pos)?;
                    let width = read_be_u32(&raw, &mut pos)?;
                    let height = read_be_u32(&raw, &mut pos)?;
                    let hoff = read_be_i32(&raw, &mut pos)?;
                    let voff = read_be_i32(&raw, &mut pos)?;
                    let body_start = pos;
                    pos = packet_end;
                    (cc, width, height, hoff, voff, body_start, packet_end)
                } else if low >= 4 {
                    let pl_low = read_be_u16(&raw, &mut pos)? as usize;
                    let pl = (((flag & 3) as usize) << 16) | pl_low;
                    let cc = read_u8(&raw, &mut pos)? as u32;
                    let packet_end = pos
                        .checked_add(pl)
                        .ok_or_else(|| "PK extended packet length overflow".to_string())?;
                    if pl < 13 || packet_end > raw.len() {
                        return Err("truncated PK extended character packet".to_string());
                    }
                    let _tfm = read_be_usize(&raw, &mut pos, 3)?;
                    let _dm = read_be_u16(&raw, &mut pos)?;
                    let width = read_be_u16(&raw, &mut pos)? as u32;
                    let height = read_be_u16(&raw, &mut pos)? as u32;
                    let hoff = read_be_i16(&raw, &mut pos)? as i32;
                    let voff = read_be_i16(&raw, &mut pos)? as i32;
                    let body_start = pos;
                    pos = packet_end;
                    (cc, width, height, hoff, voff, body_start, packet_end)
                } else {
                    let pl_low = read_u8(&raw, &mut pos)? as usize;
                    let pl = (((flag & 3) as usize) << 8) | pl_low;
                    let cc = read_u8(&raw, &mut pos)? as u32;
                    let packet_end = pos
                        .checked_add(pl)
                        .ok_or_else(|| "PK short packet length overflow".to_string())?;
                    if pl < 8 || packet_end > raw.len() {
                        return Err("truncated PK short character packet".to_string());
                    }
                    let _tfm = read_be_usize(&raw, &mut pos, 3)?;
                    let _dm = read_u8(&raw, &mut pos)?;
                    let width = read_u8(&raw, &mut pos)? as u32;
                    let height = read_u8(&raw, &mut pos)? as u32;
                    let hoff = read_i8(&raw, &mut pos)? as i32;
                    let voff = read_i8(&raw, &mut pos)? as i32;
                    let body_start = pos;
                    pos = packet_end;
                    (cc, width, height, hoff, voff, body_start, packet_end)
                };

                if cc <= 255 {
                    if width > MAX_PK_GLYPH_DIM || height > MAX_PK_GLYPH_DIM {
                        return Err(format!(
                            "PK glyph {cc} dimensions {width}x{height} exceed {MAX_PK_GLYPH_DIM}px limit"
                        ));
                    }
                    glyphs[cc as usize] = Some(PkGlyphPacket {
                        width,
                        height,
                        hoff,
                        voff,
                        dyn_f,
                        black_first,
                        body_start,
                        body_end,
                    });
                }
            }
        }
        if !saw_post {
            return Err("PK file missing PK_POST terminator".to_string());
        }
        Ok(PkFont {
            pk_resolution,
            dpi,
            lookup_name,
            raw,
            glyphs,
        })
    }

    pub fn glyph(&self, code: u8) -> Option<&PkGlyphPacket> {
        self.glyphs[code as usize].as_ref()
    }

    /// Decode one glyph packet into PDF row-padded 1-bit-per-pixel MSB-first
    /// bitmap bytes (`1` = black pixel, top row first), enforcing glyph and
    /// cumulative font bitmap budgets.
    pub fn decode_glyph_raster(
        &self,
        glyph: &PkGlyphPacket,
        total_bytes: &mut usize,
    ) -> Result<Vec<u8>, String> {
        if glyph.width == 0 || glyph.height == 0 {
            return Ok(Vec::new());
        }
        if glyph.width > MAX_PK_GLYPH_DIM || glyph.height > MAX_PK_GLYPH_DIM {
            return Err(format!(
                "PK glyph dimensions {}x{} exceed {}px limit",
                glyph.width, glyph.height, MAX_PK_GLYPH_DIM
            ));
        }
        let width = glyph.width as usize;
        let height = glyph.height as usize;
        let row_bytes = width.div_ceil(8);
        let needed = row_bytes
            .checked_mul(height)
            .ok_or_else(|| "PK bitmap size overflow".to_string())?;
        let next_total = total_bytes
            .checked_add(needed)
            .ok_or_else(|| "PK total bitmap budget overflow".to_string())?;
        if next_total > MAX_PK_TOTAL_BITMAP_BYTES {
            return Err(format!(
                "PK decoded bitmap total exceeds {MAX_PK_TOTAL_BITMAP_BYTES} byte limit"
            ));
        }
        *total_bytes = next_total;

        let body = &self.raw[glyph.body_start..glyph.body_end];
        if glyph.dyn_f == 14 {
            return decode_uncompressed_raster(body, width, height, row_bytes, needed);
        }
        decode_rle_raster(body, width, height, row_bytes, needed, glyph.dyn_f, glyph.black_first)
    }
}

fn decode_uncompressed_raster(
    body: &[u8],
    width: usize,
    height: usize,
    row_bytes: usize,
    needed: usize,
) -> Result<Vec<u8>, String> {
    let total_bits = width
        .checked_mul(height)
        .ok_or_else(|| "PK uncompressed bit count overflow".to_string())?;
    let required_bytes = total_bits.div_ceil(8);
    if body.len() < required_bytes {
        return Err("truncated uncompressed PK glyph raster".to_string());
    }
    let mut out = vec![0u8; needed];
    let mut bit_idx = 0usize;
    for row in 0..height {
        let dst = &mut out[row * row_bytes..(row + 1) * row_bytes];
        for col in 0..width {
            if (body[bit_idx >> 3] >> (7 - (bit_idx & 7))) & 1 != 0 {
                dst[col >> 3] |= 1 << (7 - (col & 7));
            }
            bit_idx += 1;
        }
    }
    Ok(out)
}

struct NybbleReader<'a> {
    bytes: &'a [u8],
    nyb_pos: usize,
}

impl<'a> NybbleReader<'a> {
    fn new(bytes: &'a [u8]) -> Self {
        NybbleReader { bytes, nyb_pos: 0 }
    }

    fn next(&mut self) -> Result<u8, String> {
        let byte_idx = self.nyb_pos >> 1;
        let Some(&b) = self.bytes.get(byte_idx) else {
            return Err("unexpected end of PK RLE nybble stream".to_string());
        };
        let v = if (self.nyb_pos & 1) == 0 {
            b >> 4
        } else {
            b & 0x0f
        };
        self.nyb_pos += 1;
        Ok(v)
    }
}

enum PackedToken {
    Run(usize),
    Repeat(usize),
}

fn read_packed_token(
    reader: &mut NybbleReader<'_>,
    dyn_f: u8,
    allow_repeat: bool,
) -> Result<PackedToken, String> {
    let i = reader.next()?;
    if i == 0 {
        let mut zeros = 0usize;
        let mut first_nonzero = 0u8;
        while first_nonzero == 0 {
            zeros += 1;
            if zeros > MAX_PK_PACKED_ZERO_RUN {
                return Err("PK RLE packed number exceeds zero-run limit".to_string());
            }
            first_nonzero = reader.next()?;
        }
        let mut val = first_nonzero as u64;
        for _ in 0..zeros {
            val = (val << 4) | (reader.next()? as u64);
        }
        let base = (13 - dyn_f as u64) * 16 + (dyn_f as u64);
        let run = val
            .checked_sub(15)
            .and_then(|v| v.checked_add(base))
            .ok_or_else(|| "PK RLE large run length out of range".to_string())?;
        let run = usize::try_from(run).map_err(|_| "PK RLE run length overflow".to_string())?;
        Ok(PackedToken::Run(run))
    } else if i <= dyn_f {
        Ok(PackedToken::Run(i as usize))
    } else if i < 14 {
        let j = reader.next()?;
        let run = ((i - dyn_f - 1) as usize) * 16 + (j as usize) + (dyn_f as usize) + 1;
        Ok(PackedToken::Run(run))
    } else if !allow_repeat {
        Err("nested PK RLE repeat count".to_string())
    } else if i == 14 {
        match read_packed_token(reader, dyn_f, false)? {
            PackedToken::Run(rep) => Ok(PackedToken::Repeat(rep)),
            PackedToken::Repeat(_) => Err("nested PK RLE repeat count".to_string()),
        }
    } else {
        Ok(PackedToken::Repeat(1))
    }
}

fn decode_rle_raster(
    body: &[u8],
    width: usize,
    height: usize,
    row_bytes: usize,
    needed: usize,
    dyn_f: u8,
    black_first: bool,
) -> Result<Vec<u8>, String> {
    let mut reader = NybbleReader::new(body);
    let mut out = Vec::with_capacity(needed);
    let mut row_buf = vec![0u8; row_bytes];
    let mut is_black = black_first;
    let mut row_idx = 0usize;
    let mut col = 0usize;
    let mut repeat: Option<usize> = None;

    while row_idx < height {
        match read_packed_token(&mut reader, dyn_f, true)? {
            PackedToken::Repeat(rep) => {
                if repeat.is_some() {
                    return Err("duplicate PK RLE repeat count on one row".to_string());
                }
                if rep > height - row_idx - 1 {
                    return Err("PK RLE repeat count exceeds glyph height".to_string());
                }
                repeat = Some(rep);
            }
            PackedToken::Run(mut count) => {
                while count > 0 {
                    if row_idx >= height {
                        return Err("PK RLE run overflows glyph height".to_string());
                    }
                    let take = count.min(width - col);
                    if is_black {
                        for x in col..col + take {
                            row_buf[x >> 3] |= 1 << (7 - (x & 7));
                        }
                    }
                    col += take;
                    count -= take;
                    if col == width {
                        let copies = 1 + repeat.take().unwrap_or(0);
                        if copies > height - row_idx {
                            return Err("PK RLE row copies exceed glyph height".to_string());
                        }
                        for _ in 0..copies {
                            out.extend_from_slice(&row_buf);
                        }
                        row_idx += copies;
                        col = 0;
                        row_buf.fill(0);
                    }
                }
                is_black = !is_black;
            }
        }
    }
    if col != 0 || out.len() != needed {
        return Err("PK RLE raster ended with incomplete row".to_string());
    }
    Ok(out)
}

/// `writet3.c` Type 3 `/FontMatrix` scale in `10^-5` units (`pk_scale_factor`).
///
/// The content stream paints this font at `sz_bp = pdf_print_bp(font_size)` bp
/// inside the page's `\mag/1000` magnification CTM, while one PK bitmap pixel
/// has physical width `72 / pk_resolution` bp (so in unmagnified page space it
/// spans `72 / (pk_resolution * mag / 1000)` bp).
pub(crate) fn pk_font_matrix_scale(
    font_size: i32,
    pk_resolution: u32,
    mag: i32,
    decimal_digits: u32,
) -> i32 {
    let sz_bp_scaled = divide_scaled(font_size.max(1), ONE_HUNDRED_BP, decimal_digits + 2).0;
    if sz_bp_scaled <= 0 {
        return 1;
    }
    let sz_bp = sz_bp_scaled as f64 / 10f64.powi(decimal_digits as i32);
    let mag_scale = if mag > 0 && mag != 1000 {
        mag as f64 / 1000.0
    } else {
        1.0
    };
    let scale = (72.0 / (pk_resolution.max(1) as f64 * mag_scale)) / sz_bp;
    (scale * 100_000.0).round().max(1.0) as i32
}

/// `writet3.c` glyph advance width in `10^-2` Type 3 font-space units
/// (divided by the rounded `/FontMatrix` scale).
pub(crate) fn glyph_t3_width_centi(char_width: i32, font_size: i32, fm_milli100: i32) -> i64 {
    let frac = char_width as f64 / font_size.max(1) as f64;
    let scale = fm_milli100.max(1) as f64 / 100_000.0;
    ((frac / scale) * 100.0).round() as i64
}

/// Format fixed-point integer `m * 10^-d`, stripping trailing fractional zeros
/// and optionally omitting the leading `0` for `0 < |x| < 1` (matching pdfTeX's
/// `[ .01004 0 0 .01004 0 0 ]` and `59.6`).
pub(crate) fn format_t3_real(m: i64, d: u32, omit_leading_zero: bool) -> String {
    if m == 0 {
        return "0".to_string();
    }
    let neg = m < 0;
    let abs = m.unsigned_abs();
    let scale = 10u64.pow(d);
    let whole = abs / scale;
    let frac = abs % scale;
    let mut out = String::new();
    if neg {
        out.push('-');
    }
    if whole > 0 || !omit_leading_zero {
        out.push_str(&whole.to_string());
    }
    if frac > 0 && d > 0 {
        out.push('.');
        let mut digits = format!("{frac:0width$}", width = d as usize);
        while digits.ends_with('0') {
            digits.pop();
        }
        out.push_str(&digits);
    }
    out
}

/// Emit one PK bitmap font as a PDF `/Subtype /Type3` font dictionary plus its
/// CharProcs streams, `/Widths` array, `/Encoding` differences, and `/CharProcs`
/// dictionary (`writet3.c`).
#[allow(clippy::too_many_arguments)]
pub(crate) fn write_type3_font(
    objects: &mut ObjectStore,
    font_object: PdfObjId,
    canonical: u32,
    info: &FontInfo,
    pk: &PkFont,
    used: &BTreeSet<u8>,
    mag: i32,
    decimal_digits: u32,
    compress: i32,
    font_attr: Option<&[u8]>,
) -> Result<(), String> {
    let fm_milli100 = pk_font_matrix_scale(info.size, pk.pk_resolution, mag, decimal_digits);
    let fm_str = format_t3_real(fm_milli100 as i64, 5, true);

    let (first, last) = char_range(info.bc, info.ec, used);
    let mut char_procs: Vec<(u8, PdfObjId)> = Vec::with_capacity(used.len());
    let mut glyph_widths: [Option<i64>; 256] = [None; 256];
    let mut total_bitmap_bytes = 0usize;

    let mut has_bbox = false;
    let mut min_llx = 0i32;
    let mut min_lly = 0i32;
    let mut max_urx = 0i32;
    let mut max_ury = 0i32;

    for &code in used {
        let Some(packet) = pk.glyph(code) else {
            return Err(format!(
                "PK font {} is missing glyph {code}",
                pk.lookup_name
            ));
        };
        let char_w = if info.char_exists(code) {
            info.char_width(code)
        } else {
            0
        };
        let w_centi = glyph_t3_width_centi(char_w, info.size, fm_milli100);
        glyph_widths[code as usize] = Some(w_centi);
        let w_str = format_t3_real(w_centi, 2, false);

        let (llx, lly, urx, ury, raw_stream) = if packet.width > 0 && packet.height > 0 {
            let raster = pk.decode_glyph_raster(packet, &mut total_bitmap_bytes)?;
            let llx = -packet.hoff;
            let lly = packet.voff - (packet.height as i32) + 1;
            let urx = (packet.width as i32) - packet.hoff + 1;
            let ury = packet.voff + 1;
            let mut stream = format!(
                "{w_str} 0 {llx} {lly} {urx} {ury} d1\n\
                 q\n\
                 {} 0 0 {} {llx} {lly} cm\n\
                 BI\n\
                 /W {}\n\
                 /H {}\n\
                 /IM true\n\
                 /BPC 1\n\
                 /D [1 0]\n\
                 ID ",
                packet.width, packet.height, packet.width, packet.height
            )
            .into_bytes();
            stream.extend_from_slice(&raster);
            stream.extend_from_slice(b"\nEI\nQ\n");
            (llx, lly, urx, ury, stream)
        } else {
            let urx = if w_centi > 0 {
                ((w_centi + 99) / 100) as i32
            } else {
                0
            };
            let stream = format!("{w_str} 0 0 0 {urx} 1 d1\n").into_bytes();
            (0, 0, urx, 1, stream)
        };

        if !has_bbox {
            min_llx = llx;
            min_lly = lly;
            max_urx = urx;
            max_ury = ury;
            has_bbox = true;
        } else {
            min_llx = min_llx.min(llx);
            min_lly = min_lly.min(lly);
            max_urx = max_urx.max(urx);
            max_ury = max_ury.max(ury);
        }

        let stream_body = if compress > 0 {
            let (payload, filter) = crate::pdf::compress_bytes(&raw_stream, compress);
            crate::pdf::stream_body_with_header(&payload, filter, b"")
        } else {
            crate::pdf::stream_body_with_header(&raw_stream, "", b"")
        };
        let proc_obj = objects.add(PdfObjectKind::Other, stream_body);
        char_procs.push((code, proc_obj));
    }

    let mut widths_body = b"[".to_vec();
    for code in first..=last {
        widths_body.push(b' ');
        match glyph_widths[code as usize] {
            Some(w_centi) => widths_body.extend_from_slice(format_t3_real(w_centi, 2, false).as_bytes()),
            None => widths_body.push(b'0'),
        }
    }
    widths_body.extend_from_slice(b" ]");
    let widths_obj = objects.add_level(PdfObjectKind::Other, widths_body, 1);

    let mut enc_body = b"<< /Type /Encoding\n/Differences [".to_vec();
    let mut prev_used = false;
    let mut started = false;
    for code in first..=last {
        let is_used = glyph_widths[code as usize].is_some();
        if is_used {
            if !started || !prev_used {
                enc_body.extend_from_slice(format!(" {code}").as_bytes());
            }
            enc_body.extend_from_slice(format!(" /a{code}").as_bytes());
            prev_used = true;
            started = true;
        } else if prev_used {
            enc_body.extend_from_slice(format!(" {code} /.notdef").as_bytes());
            prev_used = false;
        }
    }
    enc_body.extend_from_slice(b" ]\n>>");
    let enc_obj = objects.add_level(PdfObjectKind::Other, enc_body, 1);

    let mut cp_body = b"<<".to_vec();
    for &(code, proc_obj) in &char_procs {
        cp_body.extend_from_slice(format!("\n/a{code} {} 0 R", proc_obj.0).as_bytes());
    }
    cp_body.extend_from_slice(b"\n>>");
    let cp_obj = objects.add_level(PdfObjectKind::Other, cp_body, 1);

    let mut dict = format!(
        "<< /Type /Font\n\
         /Subtype /Type3\n\
         /Name /F{canonical}\n\
         /FontMatrix [ {fm_str} 0 0 {fm_str} 0 0 ]\n\
         /FontBBox [ {min_llx} {min_lly} {max_urx} {max_ury} ]\n\
         /Resources << /ProcSet [ /PDF /ImageB ] >>\n\
         /FirstChar {first}\n\
         /LastChar {last}\n\
         /Widths {} 0 R\n\
         /Encoding {} 0 R\n\
         /CharProcs {} 0 R",
        widths_obj.0, enc_obj.0, cp_obj.0
    )
    .into_bytes();
    if let Some(attr) = font_attr {
        dict.push(b'\n');
        dict.extend_from_slice(attr);
        dict.push(b'\n');
    }
    dict.extend_from_slice(b"\n>>");
    objects.put_level(font_object, dict, 1);
    Ok(())
}

fn read_u8(data: &[u8], pos: &mut usize) -> Result<u8, String> {
    let Some(&b) = data.get(*pos) else {
        return Err("unexpected EOF in PK stream".to_string());
    };
    *pos += 1;
    Ok(b)
}

fn read_i8(data: &[u8], pos: &mut usize) -> Result<i8, String> {
    Ok(read_u8(data, pos)? as i8)
}

fn read_be_u16(data: &[u8], pos: &mut usize) -> Result<u16, String> {
    let end = pos
        .checked_add(2)
        .ok_or_else(|| "PK offset overflow".to_string())?;
    let slice = data
        .get(*pos..end)
        .ok_or_else(|| "unexpected EOF in PK u16".to_string())?;
    *pos = end;
    Ok(u16::from_be_bytes([slice[0], slice[1]]))
}

fn read_be_i16(data: &[u8], pos: &mut usize) -> Result<i16, String> {
    Ok(read_be_u16(data, pos)? as i16)
}

fn read_be_u32(data: &[u8], pos: &mut usize) -> Result<u32, String> {
    let end = pos
        .checked_add(4)
        .ok_or_else(|| "PK offset overflow".to_string())?;
    let slice = data
        .get(*pos..end)
        .ok_or_else(|| "unexpected EOF in PK u32".to_string())?;
    *pos = end;
    Ok(u32::from_be_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

fn read_be_i32(data: &[u8], pos: &mut usize) -> Result<i32, String> {
    Ok(read_be_u32(data, pos)? as i32)
}

fn read_be_usize(data: &[u8], pos: &mut usize, count: usize) -> Result<usize, String> {
    let end = pos
        .checked_add(count)
        .ok_or_else(|| "PK offset overflow".to_string())?;
    let slice = data
        .get(*pos..end)
        .ok_or_else(|| "unexpected EOF in PK integer".to_string())?;
    *pos = end;
    let mut val = 0usize;
    for &b in slice {
        val = (val << 8) | (b as usize);
    }
    Ok(val)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pk_header() -> Vec<u8> {
        let mut out = vec![PK_PRE, PK_ID, 4];
        out.extend_from_slice(b"test");
        out.extend_from_slice(&12_582_912u32.to_be_bytes()); // 12pt design size
        out.extend_from_slice(&0u32.to_be_bytes()); // checksum
        out.extend_from_slice(&544_093u32.to_be_bytes()); // hppp (~600 dpi)
        out.extend_from_slice(&544_093u32.to_be_bytes()); // vppp
        out
    }

    fn push_short_glyph(
        out: &mut Vec<u8>,
        dyn_f: u8,
        black_first: bool,
        cc: u8,
        w: u8,
        h: u8,
        hoff: i8,
        voff: i8,
        body: &[u8],
    ) {
        let pl = 8 + body.len();
        assert!(pl < 1024);
        let flag = (dyn_f << 4) | (if black_first { 8 } else { 0 }) | ((pl >> 8) as u8 & 3);
        out.push(flag);
        out.push((pl & 0xff) as u8);
        out.push(cc);
        out.extend_from_slice(&[0x08, 0x00, 0x00]); // tfm
        out.push(w); // dm
        out.push(w);
        out.push(h);
        out.push(hoff as u8);
        out.push(voff as u8);
        out.extend_from_slice(body);
    }

    fn push_extended_glyph(
        out: &mut Vec<u8>,
        dyn_f: u8,
        black_first: bool,
        cc: u8,
        w: u16,
        h: u16,
        hoff: i16,
        voff: i16,
        body: &[u8],
    ) {
        let pl = 13 + body.len();
        let flag = (dyn_f << 4) | (if black_first { 8 } else { 0 }) | 4 | ((pl >> 16) as u8 & 3);
        out.push(flag);
        out.extend_from_slice(&((pl & 0xffff) as u16).to_be_bytes());
        out.push(cc);
        out.extend_from_slice(&[0x08, 0x00, 0x00]);
        out.extend_from_slice(&w.to_be_bytes());
        out.extend_from_slice(&w.to_be_bytes());
        out.extend_from_slice(&h.to_be_bytes());
        out.extend_from_slice(&hoff.to_be_bytes());
        out.extend_from_slice(&voff.to_be_bytes());
        out.extend_from_slice(body);
    }

    fn push_long_glyph(
        out: &mut Vec<u8>,
        dyn_f: u8,
        black_first: bool,
        cc: u32,
        w: u32,
        h: u32,
        hoff: i32,
        voff: i32,
        body: &[u8],
    ) {
        let pl = (28 + body.len()) as u32;
        let flag = (dyn_f << 4) | (if black_first { 8 } else { 0 }) | 7;
        out.push(flag);
        out.extend_from_slice(&pl.to_be_bytes());
        out.extend_from_slice(&cc.to_be_bytes());
        out.extend_from_slice(&0x0008_0000u32.to_be_bytes()); // tfm
        out.extend_from_slice(&((w as i32) << 16).to_be_bytes()); // dx
        out.extend_from_slice(&0i32.to_be_bytes()); // dy
        out.extend_from_slice(&w.to_be_bytes());
        out.extend_from_slice(&h.to_be_bytes());
        out.extend_from_slice(&hoff.to_be_bytes());
        out.extend_from_slice(&voff.to_be_bytes());
        out.extend_from_slice(body);
    }

    #[test]
    fn decode_rle_uncompressed_extended_long_and_empty_glyphs() {
        let mut raw = pk_header();
        // Specials + no-op before glyphs
        raw.push(PK_NO_OP);
        raw.push(PK_XXX1);
        raw.push(2);
        raw.extend_from_slice(b"hi");
        raw.push(PK_YYY);
        raw.extend_from_slice(&42u32.to_be_bytes());

        // Short RLE glyph 65: 4x3 with black_first=true, dyn_f=12:
        // row 0: 2 black, 2 white, repeat-once (nybble 15) => row 0 & row 1 = 0b1100_0000
        // row 2: 4 black => 0b1111_0000
        // Nybbles: 2, F (repeat 1), 2, 4 -> bytes 0x2F, 0x24
        push_short_glyph(&mut raw, 12, true, 65, 4, 3, -1, 2, &[0x2F, 0x24]);

        // Extended uncompressed glyph 66: 3x2, bits 101 010 -> 0b1010_1000 = 0xA8
        push_extended_glyph(&mut raw, 14, false, 66, 3, 2, 0, 1, &[0xA8]);

        // Long RLE glyph 67: 2x4 using repeat-N (nybble 14, count 2 -> 3 identical rows)
        // row 0..=2: 1 white, 1 black (0b0100_0000); row 3: 2 white (0b0000_0000)
        // black_first=false, dyn_f=12: nybbles E, 2, 1, 1, 2 -> 0xE2, 0x11, 0x20
        push_long_glyph(&mut raw, 12, false, 67, 2, 4, -2, 1, &[0xE2, 0x11, 0x20]);

        // Empty glyph 32 (w=0, h=0)
        push_short_glyph(&mut raw, 14, false, 32, 0, 0, 0, 0, &[]);

        raw.push(PK_POST);
        raw.push(PK_NO_OP);

        let pk = PkFont::parse(raw, 600, 600, "test.600pk".to_string()).expect("valid pk");
        let mut total = 0;

        let g65 = pk.glyph(65).expect("glyph 65");
        assert_eq!(
            pk.decode_glyph_raster(g65, &mut total).unwrap(),
            vec![0b1100_0000, 0b1100_0000, 0b1111_0000]
        );

        let g66 = pk.glyph(66).expect("glyph 66");
        assert_eq!(
            pk.decode_glyph_raster(g66, &mut total).unwrap(),
            vec![0b1010_0000, 0b0100_0000]
        );

        let g67 = pk.glyph(67).expect("glyph 67");
        assert_eq!(
            pk.decode_glyph_raster(g67, &mut total).unwrap(),
            vec![0b0100_0000, 0b0100_0000, 0b0100_0000, 0b0000_0000]
        );

        let g32 = pk.glyph(32).expect("glyph 32");
        assert_eq!(pk.decode_glyph_raster(g32, &mut total).unwrap(), Vec::<u8>::new());
    }

    #[test]
    fn bounded_pk_decoder_rejects_malformed_and_oversized_inputs() {
        // Missing PK_POST
        let no_post = pk_header();
        assert!(PkFont::parse(no_post, 600, 600, "bad.600pk".into()).is_err());

        // Oversized glyph dimension (> MAX_PK_GLYPH_DIM)
        let mut big_dim = pk_header();
        push_long_glyph(&mut big_dim, 14, false, 65, MAX_PK_GLYPH_DIM + 1, 1, 0, 0, &[]);
        big_dim.push(PK_POST);
        assert!(PkFont::parse(big_dim, 600, 600, "big.600pk".into()).is_err());

        // Repeat count overflowing glyph height
        let mut bad_rep = pk_header();
        push_short_glyph(&mut bad_rep, 12, true, 65, 2, 2, 0, 1, &[0xE5, 0x20]);
        bad_rep.push(PK_POST);
        let pk = PkFont::parse(bad_rep, 600, 600, "rep.600pk".into()).unwrap();
        let mut total = 0;
        assert!(pk.decode_glyph_raster(pk.glyph(65).unwrap(), &mut total).is_err());

        // Nested repeat (0xEE)
        let mut nested = pk_header();
        push_short_glyph(&mut nested, 12, true, 65, 2, 2, 0, 1, &[0xEE, 0x12]);
        nested.push(PK_POST);
        let pk = PkFont::parse(nested, 600, 600, "nested.600pk".into()).unwrap();
        let mut total = 0;
        assert!(pk.decode_glyph_raster(pk.glyph(65).unwrap(), &mut total).is_err());

        // Excessive zero run (> MAX_PK_PACKED_ZERO_RUN)
        let mut zeros = pk_header();
        push_short_glyph(
            &mut zeros,
            12,
            true,
            65,
            2,
            2,
            0,
            1,
            &[0x00, 0x00, 0x00, 0x00, 0x11],
        );
        zeros.push(PK_POST);
        let pk = PkFont::parse(zeros, 600, 600, "zeros.600pk".into()).unwrap();
        let mut total = 0;
        assert!(pk.decode_glyph_raster(pk.glyph(65).unwrap(), &mut total).is_err());
    }

    #[test]
    fn type3_font_matrix_and_widths_match_pdftex_writet3() {
        assert_eq!(effective_pk_resolution(0), 72);
        assert_eq!(effective_pk_resolution(600), 600);
        assert_eq!(effective_pk_resolution(99999), 8000);
        assert_eq!(pk_lookup_dpi(600, 786_432, 786_432, 1000), 600);
        assert_eq!(pk_lookup_dpi(600, 786_432, 655_360, 1000), 720);
        assert_eq!(pk_lookup_dpi(600, 655_360, 655_360, 2000), 1200);
        assert_eq!(pk_lookup_dpi(600, 327_680, 655_360, 2000), 600);

        // Pinned pdfTeX writet3.c vectors:
        let fm_ds12 = pk_font_matrix_scale(12 * 65_536, 600, 1000, 4);
        assert_eq!(format_t3_real(fm_ds12 as i64, 5, true), ".01004");
        // dsrom12 '1': 0.598373 * 12pt = 470580 sp -> 59.6
        assert_eq!(
            format_t3_real(glyph_t3_width_centi(470_580, 12 * 65_536, fm_ds12), 2, false),
            "59.6"
        );

        let fm_10_d3 = pk_font_matrix_scale(10 * 65_536, 600, 1000, 3);
        assert_eq!(format_t3_real(fm_10_d3 as i64, 5, true), ".01204");
        assert_eq!(
            format_t3_real(glyph_t3_width_centi(491_521, 10 * 65_536, fm_10_d3), 2, false),
            "62.29"
        );

        let fm_10_d4 = pk_font_matrix_scale(10 * 65_536, 600, 1000, 4);
        assert_eq!(format_t3_real(fm_10_d4 as i64, 5, true), ".01205");
        assert_eq!(
            format_t3_real(glyph_t3_width_centi(491_521, 10 * 65_536, fm_10_d4), 2, false),
            "62.24"
        );

        let fm_10_mag2000 = pk_font_matrix_scale(10 * 65_536, 600, 2000, 4);
        assert_eq!(format_t3_real(fm_10_mag2000 as i64, 5, true), ".00602");

        let fm_11 = pk_font_matrix_scale(11 * 65_536, 600, 1000, 4);
        assert_eq!(format_t3_real(fm_11 as i64, 5, true), ".01095");
        assert_eq!(
            format_t3_real(glyph_t3_width_centi(540_673, 11 * 65_536, fm_11), 2, false),
            "68.49"
        );

        let fm_300 = pk_font_matrix_scale(10 * 65_536, 300, 1000, 4);
        assert_eq!(format_t3_real(fm_300 as i64, 5, true), ".02409");
        assert_eq!(
            format_t3_real(glyph_t3_width_centi(491_521, 10 * 65_536, fm_300), 2, false),
            "31.13"
        );

        let fm_72 = pk_font_matrix_scale(10 * 65_536, 72, 1000, 4);
        assert_eq!(format_t3_real(fm_72 as i64, 5, true), ".10038");
        assert_eq!(
            format_t3_real(glyph_t3_width_centi(491_521, 10 * 65_536, fm_72), 2, false),
            "7.47"
        );
    }

    #[test]
    fn write_type3_font_emits_writet3_dictionary_and_charprocs() {
        let mut raw = pk_header();
        push_short_glyph(&mut raw, 14, false, 49, 4, 2, -6, 1, &[0b1111_1001]);
        push_short_glyph(&mut raw, 14, false, 65, 0, 0, 0, 0, &[]);
        raw.push(PK_POST);
        let pk = PkFont::parse(raw, 600, 600, "dsrom12.600pk".into()).unwrap();

        let mut info = FontInfo::null();
        info.name = "dsrom12".to_string();
        info.size = 12 * 65_536;
        info.design_size = 12 * 65_536;
        info.bc = 49;
        info.ec = 65;
        info.widths = vec![0, 470_580, 640_000];
        let mut entries = vec![crate::fonts::CharInfo::default(); 256];
        entries[49].width_index = 1;
        entries[65].width_index = 2;
        info.char_info = crate::fonts::CharInfoStore::new(entries);

        let mut objects = ObjectStore::new();
        let font_obj = objects.reserve(PdfObjectKind::Font);
        let used: BTreeSet<u8> = [49u8, 65u8].into_iter().collect();
        write_type3_font(&mut objects, font_obj, 128, &info, &pk, &used, 1000, 4, 0, None).unwrap();

        let font_dict = String::from_utf8_lossy(objects.object_body(font_obj).unwrap());
        assert!(font_dict.contains("/Subtype /Type3\n"), "{font_dict}");
        assert!(font_dict.contains("/Name /F128\n"), "{font_dict}");
        assert!(
            font_dict.contains("/FontMatrix [ .01004 0 0 .01004 0 0 ]\n"),
            "{font_dict}"
        );
        assert!(font_dict.contains("/FontBBox [ 0 0 82 2 ]\n"), "{font_dict}");
        assert!(font_dict.contains("/FirstChar 49\n"), "{font_dict}");
        assert!(font_dict.contains("/LastChar 65\n"), "{font_dict}");
    }
}
