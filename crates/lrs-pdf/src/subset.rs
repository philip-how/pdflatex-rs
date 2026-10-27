//! A small TrueType subsetter for PDF embedding.
//!
//! Glyph ids are kept unchanged (Identity-H / CIDToGIDMap Identity), which
//! makes the subsetter simple and robust: unused `glyf` entries become empty,
//! composite glyph dependencies are retained, and all metrics tables stay
//! valid.

use std::collections::BTreeSet;

const KEEP_TABLES: &[&[u8; 4]] = &[
    b"OS/2", b"cmap", b"cvt ", b"fpgm", b"gasp", b"glyf", b"head", b"hhea", b"hmtx",
    b"loca", b"maxp", b"name", b"post", b"prep",
];

pub fn subset_font(data: &[u8], used: &BTreeSet<u16>) -> Option<Vec<u8>> {
    if data.len() < 12 {
        return None;
    }
    let num_tables = be_u16(data, 4)? as usize;
    let mut tables: Vec<TableRecord> = Vec::new();
    for i in 0..num_tables {
        let off = 12 + i * 16;
        let tag = &data[off..off + 4];
        let checksum = be_u32(data, off + 4)?;
        let offset = be_u32(data, off + 8)? as usize;
        let length = be_u32(data, off + 12)? as usize;
        if offset.checked_add(length)? > data.len() {
            return None;
        }
        tables.push(TableRecord {
            tag: [tag[0], tag[1], tag[2], tag[3]],
            checksum,
            offset,
            length,
        });
    }
    let head = tables.iter().find(|t| &t.tag == b"head")?;
    let maxp = tables.iter().find(|t| &t.tag == b"maxp")?;
    let loca = tables.iter().find(|t| &t.tag == b"loca")?;
    let glyf = tables.iter().find(|t| &t.tag == b"glyf")?;
    let hhea = tables.iter().find(|t| &t.tag == b"hhea")?;
    let hmtx = tables.iter().find(|t| &t.tag == b"hmtx")?;
    let num_glyphs = be_u16(data, maxp.offset + 4)? as usize;
    let index_to_loc = be_i16(data, head.offset + 50)?;
    let loca_offset = |gid: usize| -> Option<usize> {
        if index_to_loc == 0 {
            Some(be_u16(data, loca.offset + gid * 2)? as usize * 2)
        } else {
            Some(be_u32(data, loca.offset + gid * 4)? as usize)
        }
    };
    let mut used = used.clone();
    used.insert(0);
    // Include composite components.
    let mut queue: Vec<u16> = used.iter().copied().collect();
    while let Some(gid) = queue.pop() {
        let gid = gid as usize;
        if gid >= num_glyphs {
            continue;
        }
        let start = loca_offset(gid)?;
        let end = loca_offset(gid + 1)?;
        if end <= start {
            continue;
        }
        let glyph = data.get(glyf.offset + start..glyf.offset + end)?;
        if glyph.len() < 10 || be_i16(glyph, 0)? >= 0 {
            continue;
        }
        let mut pos = 10usize;
        loop {
            if pos + 4 > glyph.len() {
                break;
            }
            let flags = be_u16(glyph, pos)?;
            let comp = be_u16(glyph, pos + 2)?;
            if used.insert(comp) {
                queue.push(comp);
            }
            pos += 4;
            pos += if flags & 0x0001 != 0 { 4 } else { 2 };
            if flags & 0x0008 != 0 {
                pos += 2;
            } else if flags & 0x0040 != 0 {
                pos += 4;
            } else if flags & 0x0080 != 0 {
                pos += 8;
            }
            if flags & 0x0020 == 0 {
                break;
            }
        }
    }
    let mut glyf_out = Vec::new();
    let mut loca_out: Vec<u32> = Vec::with_capacity(num_glyphs + 1);
    for gid in 0..num_glyphs {
        loca_out.push(glyf_out.len() as u32);
        if used.contains(&(gid as u16)) {
            let start = loca_offset(gid)?;
            let end = loca_offset(gid + 1)?;
            if end > start {
                let glyph = data.get(glyf.offset + start..glyf.offset + end)?;
                glyf_out.extend_from_slice(glyph);
            }
            while glyf_out.len() % 4 != 0 {
                glyf_out.push(0);
            }
        }
    }
    loca_out.push(glyf_out.len() as u32);
    let short_loca = glyf_out.len() < 0x20000;
    let mut loca_data = Vec::with_capacity(loca_out.len() * if short_loca { 2 } else { 4 });
    for off in &loca_out {
        if short_loca {
            loca_data.extend_from_slice(&((*off / 2) as u16).to_be_bytes());
        } else {
            loca_data.extend_from_slice(&off.to_be_bytes());
        }
    }
    // Rebuild the tables we keep.
    let mut out_tables: Vec<([u8; 4], Vec<u8>)> = Vec::new();
    for t in &tables {
        if !KEEP_TABLES.iter().any(|tag| *tag == &t.tag) {
            continue;
        }
        let mut bytes = data[t.offset..t.offset + t.length].to_vec();
        if &t.tag == b"head" {
            if bytes.len() < 54 {
                return None;
            }
            // checksumAdjustment = 0 while computing checksums.
            bytes[8..12].fill(0);
            bytes[50..52].copy_from_slice(&(if short_loca { 0i16 } else { 1i16 }).to_be_bytes());
        } else if &t.tag == b"loca" {
            bytes = loca_data.clone();
        } else if &t.tag == b"glyf" {
            bytes = glyf_out.clone();
        }
        out_tables.push((t.tag, bytes));
    }
    // Ensure required tables exist even if the source had unusual contents.
    if !out_tables.iter().any(|t| &t.0 == b"hmtx") {
        out_tables.push((*b"hmtx", data[hmtx.offset..hmtx.offset + hmtx.length].to_vec()));
    }
    out_tables.sort_by(|a, b| a.0.cmp(&b.0));
    let n = out_tables.len() as u16;
    let entry_selector = (15 - n.leading_zeros()) as u16;
    let search_range = (1u16 << entry_selector) * 16;
    let range_shift = n * 16 - search_range;
    let header_len = 12 + n as usize * 16;
    let mut offsets = Vec::with_capacity(out_tables.len());
    let mut cursor = header_len;
    for (_, bytes) in &out_tables {
        cursor = (cursor + 3) & !3;
        offsets.push(cursor);
        cursor += bytes.len();
    }
    let total_len = (cursor + 3) & !3;
    let mut font = vec![0u8; total_len];
    font[0..4].copy_from_slice(&0x0001_0000u32.to_be_bytes());
    font[4..6].copy_from_slice(&n.to_be_bytes());
    font[6..8].copy_from_slice(&search_range.to_be_bytes());
    font[8..10].copy_from_slice(&entry_selector.to_be_bytes());
    font[10..12].copy_from_slice(&range_shift.to_be_bytes());
    for (i, ((tag, bytes), off)) in out_tables.iter().zip(offsets.iter()).enumerate() {
        let rec = 12 + i * 16;
        font[rec..rec + 4].copy_from_slice(tag);
        font[rec + 4..rec + 8].copy_from_slice(&checksum(bytes).to_be_bytes());
        font[rec + 8..rec + 12].copy_from_slice(&(*off as u32).to_be_bytes());
        font[rec + 12..rec + 16].copy_from_slice(&(bytes.len() as u32).to_be_bytes());
        font[*off..*off + bytes.len()].copy_from_slice(bytes);
    }
    let head_offset = out_tables
        .iter()
        .position(|(tag, _)| tag == b"head")
        .map(|i| offsets[i]);
    let adjustment = 0xB1B0_AFBAu32.wrapping_sub(checksum(&font));
    if let Some(off) = head_offset {
        font[off + 8..off + 12].copy_from_slice(&adjustment.to_be_bytes());
    }
    Some(font)
}

#[derive(Clone, Copy)]
struct TableRecord {
    tag: [u8; 4],
    #[allow(dead_code)]
    checksum: u32,
    offset: usize,
    length: usize,
}

fn checksum(data: &[u8]) -> u32 {
    let mut sum = 0u32;
    let mut chunks = data.chunks_exact(4);
    for c in &mut chunks {
        sum = sum.wrapping_add(u32::from_be_bytes([c[0], c[1], c[2], c[3]]));
    }
    let rem = chunks.remainder();
    if !rem.is_empty() {
        let mut last = [0u8; 4];
        last[..rem.len()].copy_from_slice(rem);
        sum = sum.wrapping_add(u32::from_be_bytes(last));
    }
    sum
}

fn be_u16(data: &[u8], off: usize) -> Option<u16> {
    Some(u16::from_be_bytes([*data.get(off)?, *data.get(off + 1)?]))
}
fn be_i16(data: &[u8], off: usize) -> Option<i16> {
    Some(i16::from_be_bytes([*data.get(off)?, *data.get(off + 1)?]))
}
fn be_u32(data: &[u8], off: usize) -> Option<u32> {
    Some(u32::from_be_bytes([
        *data.get(off)?,
        *data.get(off + 1)?,
        *data.get(off + 2)?,
        *data.get(off + 3)?,
    ]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn subsets_latin_modern() {
        let data = include_bytes!("../../../assets/fonts/lmroman10-regular.ttf");
        let mut used = BTreeSet::new();
        for gid in 1..50u16 {
            used.insert(gid);
        }
        let subset = subset_font(data, &used).expect("subset");
        assert!(subset.len() < data.len());
        let face = ttf_parser::Face::parse(&subset, 0).expect("valid subset");
        assert!(face.number_of_glyphs() > 50);
    }
}
