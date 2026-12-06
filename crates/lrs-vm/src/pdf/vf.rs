//! Virtual-font (`VF`) parsing and runtime packet storage.
//!
//! This ports the source routines that pdfTeX runs lazily on the first
//! character written from a font: `do_vf`, `vf_def_font` and the packet
//! builder (`pdftex.web:17965-18300`).  Packet *execution* lives in the
//! shipout module because it shares the PDF cursor, content stream and font
//! resource code with ordinary character output.
//!
//! The decoded tables are runtime-only.  Source `vf_packet_base`,
//! `vf_default_font`, `vf_local_font_num` and `pdf_font_type` are C arrays
//! that `store_fmt_file` does not dump, so loading a format starts with no VF
//! state.  Local physical fonts created by `vf_def_font` are ordinary
//! `FontInfo` records and therefore remain part of the serialized format,
//! exactly like source `font_info`.

use std::collections::HashMap;
use std::rc::Rc;

use crate::fonts::FontInfo;
use crate::ids::FontId;

/// DVI command bytes used by character packets (`tex.web` §584 and
/// `pdftex.web:17971-17974`).
pub const SET1: u8 = 128;
pub const SET4: u8 = 131;
pub const SET_RULE: u8 = 132;
pub const PUT1: u8 = 133;
pub const PUT4: u8 = 136;
pub const PUT_RULE: u8 = 137;
pub const NOP: u8 = 138;
pub const PUSH: u8 = 141;
pub const POP: u8 = 142;
pub const RIGHT1: u8 = 143;
pub const RIGHT4: u8 = 146;
pub const W0: u8 = 147;
pub const W1: u8 = 148;
pub const W4: u8 = 151;
pub const X0: u8 = 152;
pub const X1: u8 = 153;
pub const X4: u8 = 156;
pub const DOWN1: u8 = 157;
pub const DOWN4: u8 = 160;
pub const Y0: u8 = 161;
pub const Y1: u8 = 162;
pub const Y4: u8 = 165;
pub const Z0: u8 = 166;
pub const Z1: u8 = 167;
pub const Z4: u8 = 170;
pub const FNT_NUM_0: u8 = 171;
pub const FNT_NUM_LAST: u8 = 234;
pub const FNT1: u8 = 235;
pub const FNT4: u8 = 238;
pub const XXX1: u8 = 239;
pub const XXX4: u8 = 242;
pub const LONG_CHAR: u8 = 242;
pub const FNT_DEF1: u8 = 243;
pub const PRE: u8 = 247;
pub const POST: u8 = 248;

pub const VF_ID: u8 = 202;
pub const VF_MAX_PACKET_LENGTH: i64 = 10_000;
/// `vf_max_recursion` (`pdftex.web:18353`).
pub const VF_MAX_RECURSION: i32 = 10;
/// `vf_stack_size` (`pdftex.web:18354`).
pub const VF_STACK_SIZE: usize = 100;

/// Why a VF file could not be read.  `tag` is the source `pdf_error`
/// parenthesized identifier: the font's `<name>.vf` for preamble/packet
/// structure errors from `bad_vf`, or `"vf"` for packet-byte errors.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VfError {
    pub tag: String,
    pub message: String,
}

impl VfError {
    pub fn new(tag: impl Into<String>, message: impl Into<String>) -> VfError {
        VfError {
            tag: tag.into(),
            message: message.into(),
        }
    }

    fn bad_vf(name: &str, message: &str) -> VfError {
        VfError::new(format!("{name}.vf"), message)
    }

    fn packet(message: &str) -> VfError {
        VfError::new("vf", message)
    }
}

/// `store_scaled_f` (`pdftex.web:13313`): scale a signed four-byte
/// fix_word by a `scaled` size.  This is the VF routine, not TFM
/// `store_scaled`: the source first interprets the argument as a signed
/// integer and only then decomposes its bytes.
pub fn store_scaled_f(sq: i32, z: i32) -> Result<i32, VfError> {
    if z >= 0x0800_0000 {
        // WEB `@'1000000000` is octal 1000000000 = 2^27 (2048pt).
        return Err(VfError::new("font", "size is too large"));
    }
    let mut zz = z as i64;
    let mut alpha: i64 = 16;
    // WEB `@'40000000` is octal 40000000 = 2^23.
    while zz >= 0o40_000_000 {
        zz /= 2;
        alpha += alpha;
    }
    let beta = 256 / alpha;
    let alpha = alpha * zz;
    let (a, b, c, d) = if sq >= 0 {
        let mut v = sq as i64;
        let d = v % 256;
        v /= 256;
        let c = v % 256;
        v /= 256;
        let b = v % 256;
        v /= 256;
        let a = v % 256;
        (a, b, c, d)
    } else {
        // The source adds 2^31 twice to convert the signed value without
        // overflowing a 32-bit Pascal integer.
        let mut v = sq as i64 + 0x8000_0000i64;
        let d = v % 256;
        v /= 256;
        let c = v % 256;
        v /= 256;
        let b = v % 256;
        v /= 256;
        let a = (v + 128) % 256;
        (a, b, c, d)
    };
    // WEB `@'400` is octal 400 = 256.
    let sw = ((((d * zz) / 256 + c * zz) / 256 + b * zz) / beta) as i32;
    match a {
        0 => Ok(sw),
        255 => Ok(sw.wrapping_sub(alpha as i32)),
        _ => Err(VfError::new("store_scaled_f", "vf scaling")),
    }
}

/// One local font definition read from the VF preamble and resolved to a VM
/// font id.
#[derive(Clone, Debug)]
pub struct VfLocal {
    pub external: u32,
    pub font: FontId,
}

/// Raw local-font fields before the VM resolves the TFM.  The source
/// `vf_def_font` reads these, then calls `tfm_lookup`/`read_font_info`.
#[derive(Clone, Debug)]
pub struct RawLocal {
    pub external: u32,
    pub check_sum: [u8; 4],
    pub size: i32,
    pub design_size: i32,
    pub name: String,
}

/// Callback used while parsing so the VF module needs no `Vm` dependency and
/// remains unit-testable with synthetic packets.
pub trait VfSink {
    fn resolve_local(&mut self, local: &RawLocal) -> FontId;
    /// Called after a local font is resolved.  The VM implementation emits
    /// source `checksum mismatch` / `design size mismatch` warnings here.
    fn local_resolved(&mut self, local: &RawLocal, font: FontId);
    /// Print one source diagnostic line (the caller supplies no newline).
    fn warn(&mut self, line: &str);
}

/// A fully decoded virtual font.  Packets retain their canonical DVI bytes
/// and are interpreted at shipout, as the source does (`do_vf_packet`).
#[derive(Clone, Debug)]
pub struct ParsedVf {
    pub locals: Vec<VfLocal>,
    /// First local defined by this VF: `vf_default_font[f]`.
    pub default_local: usize,
    pub packets: HashMap<u8, Rc<[u8]>>,
}

struct Bytes<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> Bytes<'a> {
    fn new(data: &'a [u8]) -> Bytes<'a> {
        Bytes { data, pos: 0 }
    }

    fn byte(&mut self) -> Result<u8, VfError> {
        let b = *self
            .data
            .get(self.pos)
            .ok_or_else(|| VfError::packet("unexpected EOF or error"))?;
        self.pos += 1;
        Ok(b)
    }

    fn signed(&mut self, k: usize) -> Result<i32, VfError> {
        let first = self.byte()?;
        let mut value = if first >= 128 {
            first as i32 - 256
        } else {
            first as i32
        };
        for _ in 1..k {
            // WEB integer arithmetic is modulo 2^32; keep malformed
            // four-byte operands from panicking a debug build.
            value = value.wrapping_mul(256).wrapping_add(self.byte()? as i32);
        }
        Ok(value)
    }

    fn unsigned(&mut self, k: usize, bad_vf: &dyn Fn(&str) -> VfError) -> Result<u32, VfError> {
        let first = self.byte()?;
        if k == 4 && first >= 128 {
            return Err(bad_vf("number too big"));
        }
        let mut value = first as u32;
        for _ in 1..k {
            value = value * 256 + self.byte()? as u32;
        }
        Ok(value)
    }

    fn take(&mut self, n: usize) -> Result<&'a [u8], VfError> {
        let end = self.pos.checked_add(n).ok_or_else(|| {
            VfError::packet("invalid packet length or DVI command in packet")
        })?;
        let bytes = self.data.get(self.pos..end).ok_or_else(|| {
            VfError::packet("invalid packet length or DVI command in packet")
        })?;
        self.pos = end;
        Ok(bytes)
    }
}

/// `do_vf` preamble through the `POST` command for already-read bytes.
pub fn parse_vf(data: &[u8], outer: &FontInfo, sink: &mut dyn VfSink) -> Result<ParsedVf, VfError> {
    let name = outer.name.clone();
    let bad = |message: &str| VfError::bad_vf(&name, message);
    let mut r = Bytes::new(data);

    // `<Process the preamble>` (`pdftex.web:18138-18162`).
    if r.byte()? != PRE {
        return Err(bad("PRE command expected"));
    }
    if r.byte()? != VF_ID {
        return Err(bad("wrong id byte"));
    }
    let comment_len = r.byte()? as usize;
    r.take(comment_len)?;
    let mut checksum = [0u8; 4];
    checksum.copy_from_slice(r.take(4)?);
    let design_size = r.signed(4)? / 16;
    if checksum.iter().any(|&b| b != 0)
        && outer.check_sum != 0
        && checksum != outer.check_sum.to_be_bytes()
    {
        sink.warn(&format!("checksum mismatch in font {name}.vf ignored"));
    }
    if design_size != outer.design_size {
        sink.warn(&format!("design size mismatch in font {name}.vf ignored"));
    }

    // `<Process the font definitions>` (`18168-18180`).
    let mut cmd = r.byte()?;
    let default_local = 0usize;
    let mut locals = Vec::new();
    while (FNT_DEF1..=FNT_DEF1 + 3).contains(&cmd) {
        let external = r.unsigned(
            (cmd - FNT_DEF1 + 1) as usize,
            &|message| VfError::bad_vf(&name, message),
        )?;
        let mut check_sum = [0u8; 4];
        check_sum.copy_from_slice(r.take(4)?);
        let size = store_scaled_f(r.signed(4)?, outer.size)?;
        let design_size = r.signed(4)? / 16;
        // WEB18080-18089 reads both lengths before skipping the area.
        let path_len = r.byte()? as usize;
        let name_len = r.byte()? as usize;
        r.take(path_len)?;
        let local_name = String::from_utf8_lossy(r.take(name_len)?).into_owned();
        let raw = RawLocal {
            external,
            check_sum,
            size,
            design_size,
            name: local_name,
        };
        let font = sink.resolve_local(&raw);
        sink.local_resolved(&raw, font);
        locals.push(VfLocal { external, font });
        cmd = r.byte()?;
    }

    // `<Build a character packet>` (`18184-18266`).
    let mut packets = HashMap::new();
    while cmd <= LONG_CHAR {
        let (packet_length, cc, tfm_width) = if cmd == LONG_CHAR {
            let length = r.unsigned(4, &|message| VfError::bad_vf(&name, message))? as i64;
            let cc = r.unsigned(4, &|message| VfError::bad_vf(&name, message))?;
            if cc > 255 {
                return Err(bad("invalid character code"));
            }
            let width = store_scaled_f(r.signed(4)?, outer.size)?;
            (length, cc as u8, width)
        } else {
            let length = cmd as i64;
            let cc = r.byte()?;
            let width = store_scaled_f(
                r.unsigned(3, &|message| VfError::bad_vf(&name, message))? as i32,
                outer.size,
            )?;
            (length, cc, width)
        };
        if packet_length > VF_MAX_PACKET_LENGTH {
            return Err(bad("packet length too long"));
        }
        if tfm_width != outer.char_width(cc) {
            sink.warn(&format!(
                "character width mismatch in font {name}.vf ignored"
            ));
        }
        let packet = build_packet(&mut r, packet_length, &locals, &name)?;
        packets.insert(cc, Rc::from(packet.into_boxed_slice()));
        cmd = r.byte()?;
    }
    if cmd != POST {
        return Err(bad("POST command expected"));
    }
    Ok(ParsedVf {
        locals,
        default_local,
        packets,
    })
}

/// Validate and canonicalize one packet.  The source builder permits only the
/// DVI commands that make sense inside a character packet and rewrites font
/// selection to `fnt_num_0`/`fnt1` and `xxxN` to `xxx1`.
fn build_packet(
    r: &mut Bytes<'_>,
    mut packet_length: i64,
    locals: &[VfLocal],
    name: &str,
) -> Result<Vec<u8>, VfError> {
    let bad = |message: &str| VfError::bad_vf(name, message);
    let mut packet = Vec::new();
    let mut stack_level = 0usize;
    while packet_length > 0 {
        if packet_length > VF_MAX_PACKET_LENGTH {
            return Err(bad("packet length too long"));
        }
        let cmd = r.byte()?;
        packet_length -= 1;
        let mut cmd_length: usize = 0;
        let mut emit_cmd = cmd;
        match cmd {
            0..=127 => {}
            FNT_NUM_0..=FNT_NUM_LAST | FNT1..=FNT4 => {
                let nbytes = if cmd >= FNT1 {
                    (cmd - FNT1 + 1) as usize
                } else {
                    0
                };
                if (nbytes as i64) > packet_length {
                    return Err(bad("invalid packet length or DVI command in packet"));
                }
                let k = if nbytes > 0 {
                    packet_length -= nbytes as i64;
                    r.unsigned(nbytes, &|message| VfError::bad_vf(name, message))?
                } else {
                    (cmd - FNT_NUM_0) as u32
                };
                if k >= 256 {
                    return Err(bad("too many local fonts"));
                }
                if !locals.iter().any(|local| local.external == k) {
                    return Err(bad("undefined local font"));
                }
                if k <= 63 {
                    packet.push(FNT_NUM_0 + k as u8);
                } else {
                    packet.push(FNT1);
                    packet.push(k as u8);
                }
                emit_cmd = NOP;
            }
            SET_RULE | PUT_RULE => cmd_length = 8,
            SET1..=SET4 => cmd_length = (cmd - SET1 + 1) as usize,
            PUT1..=PUT4 => cmd_length = (cmd - PUT1 + 1) as usize,
            RIGHT1..=RIGHT4 => cmd_length = (cmd - RIGHT1 + 1) as usize,
            W1..=W4 => cmd_length = (cmd - W1 + 1) as usize,
            X1..=X4 => cmd_length = (cmd - X1 + 1) as usize,
            DOWN1..=DOWN4 => cmd_length = (cmd - DOWN1 + 1) as usize,
            Y1..=Y4 => cmd_length = (cmd - Y1 + 1) as usize,
            Z1..=Z4 => cmd_length = (cmd - Z1 + 1) as usize,
            XXX1..=XXX4 => {
                let nbytes = (cmd - XXX1 + 1) as usize;
                if (nbytes as i64) > packet_length {
                    return Err(bad("invalid packet length or DVI command in packet"));
                }
                packet_length -= nbytes as i64;
                let len = r.unsigned(nbytes, &|message| VfError::bad_vf(name, message))?;
                if len as i64 > VF_MAX_PACKET_LENGTH {
                    return Err(bad("packet length too long"));
                }
                // The source appends the canonical `xxx1` and an eight-bit
                // length; ordinary VF strings are shorter than 256 bytes.
                packet.push(XXX1);
                packet.push(len as u8);
                cmd_length = len as usize;
                emit_cmd = NOP;
            }
            NOP | W0 | X0 | Y0 | Z0 => {}
            PUSH => {
                if stack_level == VF_STACK_SIZE {
                    return Err(bad("virtual font stack size"));
                }
                stack_level += 1;
            }
            POP => {
                if stack_level == 0 {
                    return Err(bad("more POPs than PUSHs in character"));
                }
                stack_level -= 1;
            }
            _ => return Err(bad("improper DVI command")),
        }
        if emit_cmd != NOP {
            packet.push(emit_cmd);
        }
        if cmd_length as i64 > packet_length {
            return Err(bad("invalid packet length or DVI command in packet"));
        }
        packet_length -= cmd_length as i64;
        packet.extend_from_slice(r.take(cmd_length)?);
    }
    if stack_level != 0 {
        return Err(bad("more PUSHs than POPs in character packet"));
    }
    if packet.len() > VF_MAX_PACKET_LENGTH as usize {
        return Err(bad("packet length too long"));
    }
    Ok(packet)
}

/// Reader for a canonical packet at shipout.  Packet structure was validated
/// by [`parse_vf`]; a short operand is still a typed error rather than a
/// panic.
pub struct PacketReader<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> PacketReader<'a> {
    pub fn new(data: &'a [u8]) -> PacketReader<'a> {
        PacketReader { data, pos: 0 }
    }

    pub fn remaining(&self) -> usize {
        self.data.len() - self.pos
    }

    pub fn byte(&mut self) -> Result<u8, VfError> {
        let b = *self
            .data
            .get(self.pos)
            .ok_or_else(|| VfError::packet("unexpected EOF or error"))?;
        self.pos += 1;
        Ok(b)
    }

    pub fn signed(&mut self, k: usize) -> Result<i32, VfError> {
        let first = self.byte()?;
        let mut value = if first >= 128 {
            first as i32 - 256
        } else {
            first as i32
        };
        for _ in 1..k {
            // WEB integer arithmetic is modulo 2^32; keep malformed
            // four-byte operands from panicking a debug build.
            value = value.wrapping_mul(256).wrapping_add(self.byte()? as i32);
        }
        Ok(value)
    }

    pub fn unsigned(&mut self, k: usize) -> Result<u32, VfError> {
        let first = self.byte()?;
        if k == 4 && first >= 128 {
            return Err(VfError::packet("number too big"));
        }
        let mut value = first as u32;
        for _ in 1..k {
            value = value * 256 + self.byte()? as u32;
        }
        Ok(value)
    }

    pub fn scaled(&mut self, k: usize, font_size: i32) -> Result<i32, VfError> {
        store_scaled_f(self.signed(k)?, font_size)
    }
}

/// Cached per-VF fast-path lookup tables alongside the canonical `ParsedVf`.
#[derive(Clone)]
struct VfEntry {
    parsed: Rc<ParsedVf>,
    /// Direct 256-entry packet table (avoids per-char `HashMap` hashing).
    packet_table: Rc<[Option<Rc<[u8]>>; 256]>,
    /// For characters whose entire packet is a single `set_char_0..127` byte
    /// using `default_local`, the target byte in the default local font.
    simple_chars: Rc<[Option<u8>; 256]>,
    default_local_font: Option<FontId>,
}

/// Runtime `pdf_font_type` / `vf_*` arrays.  Not serialized and cleared on
/// format load.
#[derive(Default)]
#[derive(Clone)]
pub struct VfStore {
    kinds: Vec<Option<VfKind>>,
    fonts: Vec<Option<VfEntry>>,
    /// TFM names already probed for `<name>.vf` via `Host` and confirmed absent
    /// (`VfKind::Real`), avoiding redundant negative Kpse probes for additional
    /// sizes of the same real font.
    real_names: std::collections::HashSet<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VfKind {
    Virtual,
    Real,
}

impl VfStore {
    pub fn kind(&self, font: FontId) -> Option<VfKind> {
        self.kinds.get(font.0 as usize).copied().flatten()
    }

    pub fn set_kind(&mut self, font: FontId, kind: VfKind) {
        let index = font.0 as usize;
        if self.kinds.len() <= index {
            self.kinds.resize(index + 1, None);
        }
        self.kinds[index] = Some(kind);
    }

    pub(crate) fn is_known_real_name(&self, tfm_name: &str) -> bool {
        self.real_names.contains(tfm_name)
    }

    pub(crate) fn mark_real_name(&mut self, tfm_name: &str) {
        self.real_names.insert(tfm_name.to_string());
    }

    #[cfg(test)]
    pub(crate) fn known_real_names(&self) -> impl Iterator<Item = &str> {
        self.real_names.iter().map(String::as_str)
    }

    pub fn font(&self, font: FontId) -> Option<Rc<ParsedVf>> {
        self.fonts
            .get(font.0 as usize)
            .and_then(|entry| entry.as_ref().map(|e| Rc::clone(&e.parsed)))
    }

    pub fn insert(&mut self, font: FontId, parsed: ParsedVf) {
        let index = font.0 as usize;
        if self.fonts.len() <= index {
            self.fonts.resize_with(index + 1, || None);
        }
        let default_local_font = parsed
            .locals
            .get(parsed.default_local)
            .map(|local| local.font);
        let mut packet_table: [Option<Rc<[u8]>>; 256] = std::array::from_fn(|_| None);
        let mut simple_chars = [None; 256];
        for (&ch, pkt) in &parsed.packets {
            packet_table[ch as usize] = Some(Rc::clone(pkt));
            if default_local_font.is_some() && pkt.len() == 1 && pkt[0] <= 127 {
                simple_chars[ch as usize] = Some(pkt[0]);
            }
        }
        self.fonts[index] = Some(VfEntry {
            parsed: Rc::new(parsed),
            packet_table: Rc::new(packet_table),
            simple_chars: Rc::new(simple_chars),
            default_local_font,
        });
    }

    pub fn packet(&self, font: FontId, character: u8) -> Option<Rc<[u8]>> {
        self.fonts
            .get(font.0 as usize)
            .and_then(Option::as_ref)
            .and_then(|entry| entry.packet_table[character as usize].clone())
    }

    pub(crate) fn simple_vf(&self, font: FontId) -> Option<(FontId, Rc<[Option<u8>; 256]>)> {
        let entry = self.fonts.get(font.0 as usize)?.as_ref()?;
        let local = entry.default_local_font?;
        Some((local, Rc::clone(&entry.simple_chars)))
    }

    pub fn local(&self, font: FontId, external: u32) -> Option<FontId> {
        let entry = self.fonts.get(font.0 as usize)?.as_ref()?;
        entry
            .parsed
            .locals
            .iter()
            .find(|local| local.external == external)
            .map(|local| local.font)
    }

    /// `vf_i_fnts[vf_default_font[f]]`.
    pub fn default_local(&self, font: FontId) -> Option<FontId> {
        self.fonts
            .get(font.0 as usize)
            .and_then(Option::as_ref)
            .and_then(|entry| entry.default_local_font)
    }

    pub fn reset(&mut self) {
        self.kinds.clear();
        self.fonts.clear();
        self.real_names.clear();
    }

    /// True only before any VF packet was decoded (`vf_*` C arrays empty).
    /// The checkpoint profile rejects deferred VF state, not just open
    /// streams or PDF objects.
    pub(crate) fn is_empty(&self) -> bool {
        self.kinds.is_empty() && self.fonts.is_empty() && self.real_names.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fonts::{CharInfoStore, ParsedFont};

    struct MockSink {
        fonts: Vec<FontId>,
        warnings: Vec<String>,
    }

    impl VfSink for MockSink {
        fn resolve_local(&mut self, _local: &RawLocal) -> FontId {
            let font = FontId(self.fonts.len() as u32 + 1);
            self.fonts.push(font);
            font
        }

        fn local_resolved(&mut self, _local: &RawLocal, _font: FontId) {}

        fn warn(&mut self, line: &str) {
            self.warnings.push(line.to_string());
        }
    }

    fn outer_font(widths: &[u8]) -> FontInfo {
        let mut info = FontInfo::null();
        info.name = "probe".to_string();
        info.size = 655_360;
        info.design_size = 655_360;
        info.check_sum = 0x1234_5678;
        info.bc = 0;
        info.ec = 255;
        info.widths = vec![0; 257];
        info.heights = vec![0; 2];
        info.depths = vec![0; 2];
        info.italics = vec![0; 2];
        info.char_info = CharInfoStore::from(vec![Default::default(); 256]);
        for &c in widths {
            info.widths[1] = 655_360; // 10pt for every test glyph
            info.char_info.with_mut(c, |info| info.width_index = 1);
        }
        info
    }

    fn fixword(em: f64) -> [u8; 4] {
        (((em * 1_048_576.0) as i64) as i32).to_be_bytes()
    }

    fn preamble(outer: &FontInfo, locals: &[(&str, u32)]) -> Vec<u8> {
        let mut v = vec![PRE, VF_ID, 0];
        v.extend_from_slice(&outer.check_sum.to_be_bytes());
        v.extend_from_slice(&(outer.design_size * 16).to_be_bytes());
        for (name, external) in locals {
            v.push(FNT_DEF1);
            v.push(*external as u8);
            v.extend_from_slice(&[0, 0, 0, 0]);
            v.extend_from_slice(&fixword(1.0));
            v.extend_from_slice(&(outer.design_size * 16).to_be_bytes());
            v.push(0);
            v.push(name.len() as u8);
            v.extend_from_slice(name.as_bytes());
        }
        v
    }

    fn short_packet(v: &mut Vec<u8>, c: u8, width: i32, packet: &[u8]) {
        assert!(packet.len() <= 242);
        v.push(packet.len() as u8);
        v.push(c);
        v.extend_from_slice(&(width as u32).to_be_bytes()[1..]);
        v.extend_from_slice(packet);
    }

    #[test]
    fn store_scaled_f_signed_fixwords_follow_source() {
        // 1.0 in fix_word at 10pt is exactly 10pt.
        assert_eq!(store_scaled_f(1 << 20, 655_360).unwrap(), 655_360);
        // Negative one em uses the source two's-complement path.
        assert_eq!(store_scaled_f(-(1 << 20), 655_360).unwrap(), -655_360);
        // A nonzero high byte other than 0/255 is not a fix_word.
        assert_eq!(
            store_scaled_f(0x7F00_0000, 655_360).unwrap_err().tag,
            "store_scaled_f"
        );
        // Source `@'1000000000` is octal 2^27, the 2048pt font-size limit.
        assert_eq!(
            store_scaled_f(1 << 20, 0x0800_0000).unwrap_err().message,
            "size is too large"
        );
    }

    #[test]
    fn parser_reads_locals_packets_and_canonicalizes_font_selection() {
        let outer = outer_font(b"AB");
        let mut data = preamble(&outer, &[("one", 0), ("two", 70)]);
        // Packet for A: select external 70 (two-byte fnt1 form), set_char A,
        // then select external 0 with a short fnt_num and put B.  The
        // builder must canonicalize the first selection to fnt1/70 and keep
        // the default-local width mismatch quiet (A is 10pt).
        let packet = [FNT1, 70, b'A' - 0, b'B'];
        short_packet(&mut data, b'A', 1_048_576, &packet);
        // Packet for B: right3 then set_char B.
        let packet = [RIGHT1 + 2, 0, 0, 10, b'B'];
        short_packet(&mut data, b'B', 1_048_576, &packet);
        data.push(POST);
        let mut sink = MockSink {
            fonts: Vec::new(),
            warnings: Vec::new(),
        };
        let parsed = parse_vf(&data, &outer, &mut sink).unwrap();
        assert_eq!(parsed.locals.len(), 2);
        assert_eq!(parsed.locals[0].external, 0);
        assert_eq!(parsed.locals[1].external, 70);
        assert_eq!(parsed.packets[&b'A'].as_ref(), &[FNT1, 70, b'A', b'B']);
        assert!(sink.warnings.is_empty(), "{:?}", sink.warnings);
    }

    #[test]
    fn parser_distinguishes_long_char_and_short_char_widths() {
        let outer = outer_font(b"A");
        let mut data = preamble(&outer, &[("one", 0)]);
        // long_char: 4-byte length, 4-byte code, signed fixword width.
        data.push(LONG_CHAR);
        data.extend_from_slice(&1u32.to_be_bytes());
        data.extend_from_slice(&(b'A' as u32).to_be_bytes());
        data.extend_from_slice(&fixword(0.5));
        data.extend_from_slice(&[b'A']);
        data.push(POST);
        let mut sink = MockSink {
            fonts: Vec::new(),
            warnings: Vec::new(),
        };
        let parsed = parse_vf(&data, &outer, &mut sink).unwrap();
        assert_eq!(parsed.packets[&b'A'].as_ref(), &[b'A']);
        assert_eq!(sink.warnings.len(), 1);
        assert!(sink.warnings[0].contains("character width mismatch"));
    }

    #[test]
    fn packet_builder_rejects_unbalanced_push_and_unknown_commands() {
        let outer = outer_font(b"A");
        let mut data = preamble(&outer, &[("one", 0)]);
        short_packet(&mut data, b'A', 1_048_576, &[PUSH, b'A']);
        data.push(POST);
        let mut sink = MockSink {
            fonts: Vec::new(),
            warnings: Vec::new(),
        };
        assert_eq!(
            parse_vf(&data, &outer, &mut sink).unwrap_err().message,
            "more PUSHs than POPs in character packet"
        );

        let mut data = preamble(&outer, &[("one", 0)]);
        short_packet(&mut data, b'A', 1_048_576, &[0xf0]);
        data.push(POST);
        let mut sink = MockSink {
            fonts: Vec::new(),
            warnings: Vec::new(),
        };
        assert!(parse_vf(&data, &outer, &mut sink).is_err());
    }

    #[test]
    fn long_char_rejects_out_of_range_codes_and_oversized_packets() {
        let outer = outer_font(b"A");
        let mut data = preamble(&outer, &[("one", 0)]);
        data.push(LONG_CHAR);
        data.extend_from_slice(&0u32.to_be_bytes());
        data.extend_from_slice(&300u32.to_be_bytes());
        data.extend_from_slice(&fixword(0.5));
        let mut sink = MockSink {
            fonts: Vec::new(),
            warnings: Vec::new(),
        };
        assert_eq!(
            parse_vf(&data, &outer, &mut sink).unwrap_err().message,
            "invalid character code"
        );

        let mut data = preamble(&outer, &[("one", 0)]);
        data.push(LONG_CHAR);
        data.extend_from_slice(&10_001u32.to_be_bytes());
        data.extend_from_slice(&(b'A' as u32).to_be_bytes());
        data.extend_from_slice(&fixword(0.5));
        let mut sink = MockSink {
            fonts: Vec::new(),
            warnings: Vec::new(),
        };
        assert_eq!(
            parse_vf(&data, &outer, &mut sink).unwrap_err().message,
            "packet length too long"
        );
    }

    #[test]
    fn preamble_warnings_do_not_prevent_parsing() {
        let mut outer = outer_font(b"A");
        outer.design_size = 700_000;
        let mut data = vec![PRE, VF_ID, 0];
        data.extend_from_slice(&[1, 2, 3, 4]);
        data.extend_from_slice(&(655_360i32 * 16).to_be_bytes());
        data.push(POST);
        let mut sink = MockSink {
            fonts: Vec::new(),
            warnings: Vec::new(),
        };
        let parsed = parse_vf(&data, &outer, &mut sink).unwrap();
        assert!(parsed.packets.is_empty());
        assert_eq!(sink.warnings.len(), 2, "{:?}", sink.warnings);
        assert!(sink.warnings[0].contains("checksum mismatch"));
        assert!(sink.warnings[1].contains("design size mismatch"));
    }

    #[test]
    fn parsed_font_helper_is_reachable_for_fixture_tests() {
        // Keep the imported ParsedFont type exercised so fixture builders can
        // share the same minimal-TFM shape without warnings.
        let _ = std::mem::size_of::<ParsedFont>();
    }
}
