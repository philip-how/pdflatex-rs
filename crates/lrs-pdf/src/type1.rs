//! Minimal Adobe Font Metrics (AFM) and Type 1 PFB support for the Latin
//! Modern text faces.  pdfLaTeX embeds these Type 1 programs; using the same
//! outlines and AFM advances is required for pixel- and metric-exact PDFs.

use std::collections::HashMap;

/// T1 (Cork) encoding glyph names, slots 0..=127.  Ligature slots and the
/// quote slots are the ones that differ from ASCII.
pub const T1_NAMES: [&str; 256] = [
    "grave",
    "acute",
    "circumflex",
    "tilde",
    "dieresis",
    "hungarumlaut",
    "ring",
    "caron",
    "breve",
    "macron",
    "dotaccent",
    "cedilla",
    "ogonek",
    "quotesinglbase",
    "guilsinglleft",
    "guilsinglright",
    "quotedblleft",
    "quotedblright",
    "quotedblbase",
    "guillemotleft",
    "guillemotright",
    "endash",
    "emdash",
    "cwm",
    "perthousandzero",
    "dotlessi",
    "dotlessj",
    "ff",
    "fi",
    "fl",
    "ffi",
    "ffl",
    "visiblespace",
    "exclam",
    "quotedbl",
    "numbersign",
    "dollar",
    "percent",
    "ampersand",
    "quoteright",
    "parenleft",
    "parenright",
    "asterisk",
    "plus",
    "comma",
    "hyphen",
    "period",
    "slash",
    "zero",
    "one",
    "two",
    "three",
    "four",
    "five",
    "six",
    "seven",
    "eight",
    "nine",
    "colon",
    "semicolon",
    "less",
    "equal",
    "greater",
    "question",
    "at",
    "A",
    "B",
    "C",
    "D",
    "E",
    "F",
    "G",
    "H",
    "I",
    "J",
    "K",
    "L",
    "M",
    "N",
    "O",
    "P",
    "Q",
    "R",
    "S",
    "T",
    "U",
    "V",
    "W",
    "X",
    "Y",
    "Z",
    "bracketleft",
    "backslash",
    "bracketright",
    "asciicircum",
    "underscore",
    "quoteleft",
    "a",
    "b",
    "c",
    "d",
    "e",
    "f",
    "g",
    "h",
    "i",
    "j",
    "k",
    "l",
    "m",
    "n",
    "o",
    "p",
    "q",
    "r",
    "s",
    "t",
    "u",
    "v",
    "w",
    "x",
    "y",
    "z",
    "braceleft",
    "bar",
    "braceright",
    "asciitilde",
    "hyphen",
    "Abreve",
    "Aogonek",
    "Cacute",
    "Ccaron",
    "Dcaron",
    "Ecaron",
    "Eogonek",
    "Gbreve",
    "Lacute",
    "Lcaron",
    "Lslash",
    "Nacute",
    "Ncaron",
    "Eng",
    "Ohungarumlaut",
    "Racute",
    "Rcaron",
    "Sacute",
    "Scaron",
    "Scedilla",
    "Tcaron",
    "Tcedilla",
    "Uhungarumlaut",
    "Uring",
    "Ydieresis",
    "Zacute",
    "Zcaron",
    "Zdotaccent",
    "IJ",
    "Idotaccent",
    "dcroat",
    "section",
    "abreve",
    "aogonek",
    "cacute",
    "ccaron",
    "dcaron",
    "ecaron",
    "eogonek",
    "gbreve",
    "lacute",
    "lcaron",
    "lslash",
    "nacute",
    "ncaron",
    "eng",
    "ohungarumlaut",
    "racute",
    "rcaron",
    "sacute",
    "scaron",
    "scedilla",
    "tcaron",
    "tcedilla",
    "uhungarumlaut",
    "uring",
    "ydieresis",
    "zacute",
    "zcaron",
    "zdotaccent",
    "ij",
    "exclamdown",
    "questiondown",
    "sterling",
    "Agrave",
    "Aacute",
    "Acircumflex",
    "Atilde",
    "Adieresis",
    "Aring",
    "AE",
    "Ccedilla",
    "Egrave",
    "Eacute",
    "Ecircumflex",
    "Edieresis",
    "Igrave",
    "Iacute",
    "Icircumflex",
    "Idieresis",
    "Eth",
    "Ntilde",
    "Ograve",
    "Oacute",
    "Ocircumflex",
    "Otilde",
    "Odieresis",
    "OE",
    "Oslash",
    "Ugrave",
    "Uacute",
    "Ucircumflex",
    "Udieresis",
    "Yacute",
    "Thorn",
    "Germandbls",
    "agrave",
    "aacute",
    "acircumflex",
    "atilde",
    "adieresis",
    "aring",
    "ae",
    "ccedilla",
    "egrave",
    "eacute",
    "ecircumflex",
    "edieresis",
    "igrave",
    "iacute",
    "icircumflex",
    "idieresis",
    "eth",
    "ntilde",
    "ograve",
    "oacute",
    "ocircumflex",
    "otilde",
    "odieresis",
    "oe",
    "oslash",
    "ugrave",
    "uacute",
    "ucircumflex",
    "udieresis",
    "yacute",
    "thorn",
    "germandbls",
];

pub fn t1_name(code: u8) -> Option<&'static str> {
    T1_NAMES.get(code as usize).copied()
}

#[derive(Clone, Debug)]
pub struct Afm {
    pub font_name: String,
    pub bbox: [f64; 4],
    pub ascender: f64,
    pub descender: f64,
    pub cap_height: f64,
    pub italic_angle: f64,
    pub fixed_pitch: bool,
    pub widths: HashMap<String, f64>,
}

impl Afm {
    pub fn parse(bytes: &[u8]) -> Option<Afm> {
        let text = std::str::from_utf8(bytes).ok()?;
        let mut font_name = String::new();
        let mut bbox = [0.0; 4];
        let mut ascender = 0.0;
        let mut descender = 0.0;
        let mut cap_height = 0.0;
        let mut italic_angle = 0.0;
        let mut fixed_pitch = false;
        let mut widths = HashMap::new();
        for line in text.lines() {
            let line = line.trim();
            if let Some(rest) = line.strip_prefix("FontName ") {
                font_name = rest.trim().to_string();
            } else if let Some(rest) = line.strip_prefix("FontBBox ") {
                let mut it = rest.split_whitespace().filter_map(|v| v.parse().ok());
                bbox = [it.next()?, it.next()?, it.next()?, it.next()?];
            } else if let Some(rest) = line.strip_prefix("Ascender ") {
                ascender = rest.trim().parse().unwrap_or(0.0);
            } else if let Some(rest) = line.strip_prefix("Descender ") {
                descender = rest.trim().parse().unwrap_or(0.0);
            } else if let Some(rest) = line.strip_prefix("CapHeight ") {
                cap_height = rest.trim().parse().unwrap_or(0.0);
            } else if let Some(rest) = line.strip_prefix("ItalicAngle ") {
                italic_angle = rest.trim().parse().unwrap_or(0.0);
            } else if let Some(rest) = line.strip_prefix("IsFixedPitch ") {
                fixed_pitch = rest.trim() == "true";
            } else if line.starts_with("C ") {
                let mut width = None;
                let mut name = None;
                for field in line.split(';') {
                    let field = field.trim();
                    if let Some(v) = field.strip_prefix("WX ") {
                        width = v.trim().parse::<f64>().ok();
                    } else if let Some(v) = field.strip_prefix("N ") {
                        name = Some(v.trim().to_string());
                    }
                }
                if let (Some(w), Some(n)) = (width, name) {
                    widths.insert(n, w);
                }
            }
        }
        if font_name.is_empty() {
            return None;
        }
        Some(Afm {
            font_name,
            bbox,
            ascender,
            descender,
            cap_height,
            italic_angle,
            fixed_pitch,
            widths,
        })
    }

    pub fn width(&self, glyph: &str) -> f64 {
        self.widths.get(glyph).copied().unwrap_or(0.0)
    }
}

/// Split a PFB into its clear-text and encrypted portions.
pub fn pfb_parts(bytes: &[u8]) -> Option<(Vec<u8>, u32, u32, u32)> {
    let mut data = Vec::new();
    let mut len1 = 0u32;
    let mut len2 = 0u32;
    let mut len3 = 0u32;
    let mut i = 0usize;
    while i + 6 <= bytes.len() {
        if bytes[i] != 0x80 {
            return None;
        }
        let kind = bytes[i + 1];
        let len =
            u32::from_le_bytes([bytes[i + 2], bytes[i + 3], bytes[i + 4], bytes[i + 5]]) as usize;
        i += 6;
        if i + len > bytes.len() {
            return None;
        }
        let chunk = &bytes[i..i + len];
        data.extend_from_slice(chunk);
        match kind {
            1 => len1 += len as u32,
            2 => len2 += len as u32,
            3 => len3 += len as u32,
            _ => return None,
        }
        i += len;
    }
    if data.is_empty() {
        return None;
    }
    Some((data, len1, len2, len3))
}

#[derive(Clone, Debug)]
pub struct Type1Font {
    pub afm: Afm,
    pub program: Vec<u8>,
    pub len1: u32,
    pub len2: u32,
    pub len3: u32,
}

impl Type1Font {
    pub fn load(pfb: &[u8], afm: &[u8]) -> Option<Type1Font> {
        let afm = Afm::parse(afm)?;
        let (program, len1, len2, len3) = pfb_parts(pfb)?;
        Some(Type1Font {
            afm,
            program,
            len1,
            len2,
            len3,
        })
    }

    pub fn width(&self, code: u8) -> f64 {
        t1_name(code)
            .map(|name| self.afm.width(name))
            .unwrap_or(0.0)
    }

    /// Rebuild the PFB with an Encoding array that names only `codes`.
    /// pdfTeX subsets the program's encoding together with the glyphs; the
    /// encoding affects how consumers resolve characters such as space.
    pub fn with_encoding(
        &self,
        codes: &std::collections::BTreeSet<u8>,
    ) -> (Vec<u8>, u32, u32, u32) {
        let len1 = self.len1 as usize;
        let len2 = self.len2 as usize;
        if len1 > self.program.len() || len1 + len2 > self.program.len() {
            return (self.program.clone(), self.len1, self.len2, self.len3);
        }
        let mut clear = self.program[..len1].to_vec();
        let binary = &self.program[len1..len1 + len2];
        let trailing = &self.program[len1 + len2..];
        if let Some(start) = find_bytes(&clear, b"/Encoding 256 array") {
            if let Some(rel_end) = find_bytes(&clear[start..], b"readonly def") {
                let end = start + rel_end + b"readonly def".len();
                let mut enc = String::from("/Encoding 256 array\n");
                enc.push_str("0 1 255 {1 index exch /.notdef put} for\n");
                for code in codes {
                    if let Some(name) = t1_name(*code) {
                        enc.push_str(&format!("dup {code}/{name} put\n"));
                    }
                }
                enc.push_str("readonly def");
                clear.splice(start..end, enc.bytes());
            }
        }
        let new_len1 = clear.len() as u32;
        let new_len2 = binary.len() as u32;
        let new_len3 = trailing.len() as u32;
        // A PDF /FontFile stream is the concatenated Type 1 program, not the
        // PFB wrapper with its 0x80 segment headers.
        let mut out = Vec::with_capacity(clear.len() + binary.len() + trailing.len());
        out.extend_from_slice(&clear);
        out.extend_from_slice(binary);
        out.extend_from_slice(trailing);
        (out, new_len1, new_len2, new_len3)
    }
}

fn find_bytes(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack
        .windows(needle.len())
        .position(|window| window == needle)
}
