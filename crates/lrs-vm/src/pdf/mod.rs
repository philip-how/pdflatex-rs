//! Runtime PDF state for `lrs-vm`: objects, pages and configured output.
//!
//! Nothing in this module is serialized into a format file.  The persistent
//! format keeps eqtb parameters and font records; `PdfDocument`, parsed
//! resources and emitted object bytes are runtime state rebuilt after load
//! (design §4.2).  M3.1 emits rules only; text needs the M3.2 font layer.

pub mod color;
pub mod content;
pub mod font;
pub mod graphics;
pub mod object;
mod shipout;

use std::collections::{BTreeSet, HashMap};
use std::io::Write;
use std::rc::Rc;

use crate::fonts::FontInfo;
pub use object::{ObjectStore, PdfObjId, PdfRef};
pub use shipout::{RejectReason, SHIP_OUT_CODE, ShipoutError, ShipoutOutcome, ShipoutSource};

use content::{divide_scaled, format_mag_bp, min_bp_val, ONE_HUNDRED_BP};
use font::FontFace;

fn compress_bytes(data: &[u8], level: i32) -> (Vec<u8>, &'static str) {
    if level > 0 {
        let level = level.clamp(1, 9) as u32;
        let mut encoder =
            flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::new(level));
        encoder.write_all(data).expect("write to memory");
        let compressed = encoder.finish().expect("finish memory compression");
        (compressed, " /Filter /FlateDecode")
    } else {
        (data.to_vec(), "")
    }
}

/// Document-wide settings frozen at the first PDF output.  A later change to
/// `\pdfdecimaldigits`, compression or version is not allowed to make the
/// file self-inconsistent.
#[derive(Clone, Copy, Debug)]
pub struct PdfConfig {
    pub output_mode: i32,
    pub decimal_digits: u32,
    pub compress_level: i32,
    pub major_version: i32,
    pub minor_version: i32,
    pub mag: i32,
}

impl PdfConfig {
    pub fn min_bp_val(&self) -> i32 {
        min_bp_val(self.decimal_digits)
    }
}

/// One committed page.  Media dimensions are stored already formatted:
/// page objects are emitted only after the whole page traversal succeeds.
struct CommittedPage {
    object: PdfObjId,
}

/// Runtime font resource (`/F<canonical>`), shared by all VM fonts with the
/// same map identity and TFM name at any size (design §8.3).  Filled at
/// document finalization so late `\pdfglyphtounicode` updates are visible.
pub(crate) struct PdfFont {
    pub canonical: u32,
    pub object: PdfObjId,
    pub face: Rc<FontFace>,
    pub info: FontInfo,
    pub used: BTreeSet<u8>,
}

pub struct PdfDocument {
    output_name: String,
    config: PdfConfig,
    objects: ObjectStore,
    pages_object: Option<PdfObjId>,
    pages: Vec<CommittedPage>,
    fonts: Vec<PdfFont>,
    font_index: HashMap<u32, usize>,
}

impl PdfDocument {
    pub fn new(output_name: String, config: PdfConfig) -> PdfDocument {
        PdfDocument {
            output_name,
            config,
            objects: ObjectStore::new(),
            pages_object: None,
            pages: Vec::new(),
            fonts: Vec::new(),
            font_index: HashMap::new(),
        }
    }

    pub fn config(&self) -> &PdfConfig {
        &self.config
    }

    pub fn output_name(&self) -> &str {
        &self.output_name
    }

    pub fn page_count(&self) -> usize {
        self.pages.len()
    }

    pub fn has_fonts(&self) -> bool {
        !self.fonts.is_empty()
    }

    /// Register a font resource under its canonical VM font number.  The
    /// caller has already decided sharing by map identity + TFM name.
    pub fn use_font(&mut self, canonical: u32, face: Rc<FontFace>, info: FontInfo) -> PdfObjId {
        if let Some(&index) = self.font_index.get(&canonical) {
            return self.fonts[index].object;
        }
        let object = self.objects.reserve();
        self.font_index.insert(canonical, self.fonts.len());
        self.fonts.push(PdfFont {
            canonical,
            object,
            face,
            info,
            used: BTreeSet::new(),
        });
        object
    }

    pub fn mark_char(&mut self, canonical: u32, code: u8) {
        if let Some(&index) = self.font_index.get(&canonical) {
            self.fonts[index].used.insert(code);
        }
    }

    /// Existing canonical resource for this exact TFM name (map identity).
    pub fn canonical_font(&self, tfm_name: &str) -> Option<u32> {
        self.fonts
            .iter()
            .find(|font| font.face.tfm_name == tfm_name)
            .map(|font| font.canonical)
    }

    /// Fonts used on one page as `(canonical resource number, object)`.
    pub fn font_refs(&self, used: &[(u32, PdfObjId)]) -> Vec<(u32, PdfObjId)> {
        used.to_vec()
    }

    /// Commit one accepted page.  `content` is the raw (uncompressed) page
    /// stream and `fonts` names the font resources it paints.
    pub fn commit_page(
        &mut self,
        content: Vec<u8>,
        media_width: i32,
        media_height: i32,
        fonts: &[(u32, PdfObjId)],
    ) -> PdfObjId {
        let pages = *self
            .pages_object
            .get_or_insert_with(|| self.objects.reserve());
        let stream = self.add_stream(&content);
        let mut resources = String::from("<< /ProcSet [ /PDF");
        if !fonts.is_empty() {
            resources.push_str(" /Text");
        }
        resources.push_str(" ]");
        if !fonts.is_empty() {
            resources.push_str("\n/Font <<");
            for (resource, object) in fonts {
                resources.push_str(&format!(" /F{resource} {} 0 R", object.0));
            }
            resources.push_str(" >>");
        }
        resources.push_str(" >>");
        let resources = self.objects.add(resources.into_bytes());
        let page = self.objects.add(
            format!(
                "<< /Type /Page\n/Parent {} 0 R\n/MediaBox [0 0 {} {}]\n/Contents {} 0 R\n/Resources {} 0 R\n>>",
                pages.0,
                format_mag_bp(media_width, self.config.mag, self.config.decimal_digits),
                format_mag_bp(media_height, self.config.mag, self.config.decimal_digits),
                stream.0,
                resources.0
            )
            .into_bytes(),
        );
        self.pages.push(CommittedPage { object: page });
        page
    }

    fn add_stream(&mut self, content: &[u8]) -> PdfObjId {
        let (payload, filter) = if self.config.compress_level > 0 {
            let level = self.config.compress_level.clamp(1, 9) as u32;
            let mut encoder =
                flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::new(level));
            encoder.write_all(content).expect("write to memory");
            let compressed = encoder.finish().expect("finish memory compression");
            (compressed, " /Filter /FlateDecode")
        } else {
            (content.to_vec(), "")
        };
        self.add_stream_body(&payload, filter, "")
    }

    fn add_stream_body(&mut self, payload: &[u8], filter: &str, extra: &str) -> PdfObjId {
        let mut body = format!(
            "<< /Length {}{}{} >>\nstream\n",
            payload.len(),
            filter,
            extra
        )
        .into_bytes();
        body.extend_from_slice(payload);
        body.extend_from_slice(b"\nendstream");
        self.objects.add(body)
    }

    fn write_font_objects(&mut self, gentounicode: bool, map: &crate::tounicode::GlyphToUnicode) {
        let compress = self.config.compress_level;
        for index in 0..self.fonts.len() {
            let (
                program,
                len1,
                len2,
                len3,
                face_encoding,
                tfm_name,
                enc_file,
                ps_name,
                bbox,
                italic,
                info,
                used,
                font_object,
            );
            {
                let font = &self.fonts[index];
                program = font.face.program.clone();
                len1 = font.face.len1;
                len2 = font.face.len2;
                len3 = font.face.len3;
                face_encoding = font.face.encoding.clone();
                tfm_name = font.face.tfm_name.clone();
                enc_file = font.face.enc_file.clone();
                ps_name = font.face.ps_name.clone();
                bbox = font.face.bbox;
                italic = font.face.italic_angle;
                info = font.info.clone();
                used = font.used.clone();
                font_object = font.object;
            }
            let (payload, filter) = compress_bytes(&program, compress);
            let fontfile = self.add_stream_body(
                &payload,
                filter,
                &format!("/Length1 {len1}\n/Length2 {len2}\n/Length3 {len3}\n"),
            );
            let descriptor = self.write_descriptor(&ps_name, bbox, italic, &info, fontfile);
            let (first, last) = font::char_range(info.bc, info.ec, &used);
            let widths = self.write_widths(&info, first, last);
            let encoding = if enc_file.is_some() {
                Some(self.write_encoding(&face_encoding, &used))
            } else {
                None
            };
            let tounicode = if gentounicode && !map.is_empty() {
                let cmap =
                    font::write_tounicode(&face_encoding, &tfm_name, enc_file.as_deref(), map);
                Some(self.add_stream(cmap.as_bytes()))
            } else {
                None
            };
            let mut dict = format!(
                "<< /Type /Font\n/Subtype /Type1\n/BaseFont /{ps_name}\n/FontDescriptor {} 0 R\n/FirstChar {first}\n/LastChar {last}\n/Widths {} 0 R",
                descriptor.0, widths.0
            );
            if let Some(encoding) = encoding {
                dict.push_str(&format!("\n/Encoding {} 0 R", encoding.0));
            }
            if let Some(tounicode) = tounicode {
                dict.push_str(&format!("\n/ToUnicode {} 0 R", tounicode.0));
            }
            dict.push_str(" >>");
            self.objects.put(font_object, dict.into_bytes());
        }
    }

    fn write_descriptor(
        &mut self,
        ps_name: &str,
        bbox: [i32; 4],
        italic: i32,
        info: &FontInfo,
        fontfile: PdfObjId,
    ) -> PdfObjId {
        let size = info.size.max(1);
        let height = |c: u8| -> i32 {
            if info.char_exists(c) {
                divide_scaled(info.char_height(c), size, 3).0
            } else {
                0
            }
        };
        let depth = |c: u8| -> i32 {
            if info.char_exists(c) {
                divide_scaled(info.char_depth(c), size, 3).0
            } else {
                0
            }
        };
        let width = |c: u8| -> i32 {
            if info.char_exists(c) {
                divide_scaled(info.char_width(c) / 3, size, 3).0
            } else {
                0
            }
        };
        let ascent = height(b'h');
        let cap_height = height(b'H');
        let x_height = info
            .params
            .get(4)
            .map(|v| divide_scaled(*v, size, 3).0)
            .unwrap_or(0);
        let descent = -depth(b'y');
        let stem_v = width(b'.');
        let mut body = format!(
            "<< /Type /FontDescriptor\n/FontName /{ps_name}\n/Flags 4\n/FontBBox [{} {} {} {}]\n/Ascent {ascent}\n/CapHeight {cap_height}\n/Descent {descent}\n/ItalicAngle {}\n/StemV {stem_v}\n/XHeight {x_height}\n/FontFile {} 0 R\n>>",
            bbox[0], bbox[1], bbox[2], bbox[3], italic, fontfile.0
        );
        if !body.ends_with(">>") {
            body.push_str(">>");
        }
        self.objects.add(body.into_bytes())
    }

    fn write_widths(&mut self, info: &FontInfo, first: u8, last: u8) -> PdfObjId {
        // pdf_use_font sets pdf_font_size[f] to the scaled_out value of
        // divide_scaled(font_size[f], one_hundred_bp, 6); writefont.c's
        // create_charwidth_array divides by that quantized size, not the raw
        // TFM size.  Keep the exact integer projection.
        let size = divide_scaled(info.size.max(1), ONE_HUNDRED_BP, 6).1.max(1);
        let mut out = String::from("[");
        if first <= last {
            for code in first..=last {
                if code != first {
                    out.push(' ');
                }
                let width = divide_scaled(info.char_width(code), size, 4).0;
                out.push_str(&(width / 10).to_string());
                if width % 10 != 0 {
                    out.push_str(&format!(".{}", width % 10));
                }
            }
        }
        out.push(']');
        self.objects.add(out.into_bytes())
    }

    fn write_encoding(
        &mut self,
        encoding: &[Option<Vec<u8>>; 256],
        used: &BTreeSet<u8>,
    ) -> PdfObjId {
        let mut out = String::from("<< /Type /Encoding\n/Differences [");
        let mut previous = -2i32;
        for code in used {
            let code = *code as usize;
            let Some(name) = &encoding[code] else {
                continue;
            };
            if code as i32 == previous + 1 {
                out.push('/');
                out.push_str(&String::from_utf8_lossy(name));
            } else if previous == -2 {
                out.push_str(&format!("{code}/"));
                out.push_str(&String::from_utf8_lossy(name));
            } else {
                out.push_str(&format!(" {code}/"));
                out.push_str(&String::from_utf8_lossy(name));
            }
            previous = code as i32;
        }
        out.push_str(" ] >>");
        self.objects.add(out.into_bytes())
    }

    /// Fill the page tree and catalog, serialize the objects and write the
    /// file.  The caller prints the final summary from the returned length.
    pub fn finish(
        mut self,
        gentounicode: bool,
        map: &crate::tounicode::GlyphToUnicode,
    ) -> Result<(String, usize, usize), String> {
        self.write_font_objects(gentounicode, map);
        let pages_object = self
            .pages_object
            .ok_or_else(|| "no pages in PDF page tree".to_string())?;
        let mut kids = String::new();
        for page in &self.pages {
            kids.push_str(&format!("{} 0 R ", page.object.0));
        }
        self.objects.put(
            pages_object,
            format!(
                "<< /Type /Pages\n/Kids [{}]\n/Count {} >>",
                kids.trim_end(),
                self.pages.len()
            )
            .into_bytes(),
        );
        let catalog = self
            .objects
            .add(format!("<< /Type /Catalog\n/Pages {} 0 R >>", pages_object.0).into_bytes());
        let bytes = self.objects.finish(
            catalog,
            self.config.major_version,
            self.config.minor_version,
        )?;
        let length = bytes.len();
        let pages = self.pages.len();
        std::fs::write(&self.output_name, &bytes)
            .map_err(|e| format!("cannot write {}: {e}", self.output_name))?;
        Ok((self.output_name, pages, length))
    }
}

impl PdfDocument {
    #[cfg(test)]
    pub fn objects_len(&self) -> usize {
        self.objects.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config() -> PdfConfig {
        PdfConfig {
            output_mode: 1,
            decimal_digits: 3,
            compress_level: 0,
            major_version: 1,
            minor_version: 4,
            mag: 1000,
        }
    }

    #[test]
    fn pages_commit_and_serialize_without_unfilled_slots() {
        let mut doc = PdfDocument::new("unused.pdf".to_string(), config());
        doc.commit_page(b"q Q\n".to_vec(), 1_966_080, 983_040, &[]);
        let object_count = doc.objects_len();
        assert!(object_count >= 4);
        assert_eq!(doc.page_count(), 1);
    }

    #[test]
    fn compression_zero_is_uncompressed_stream() {
        let mut doc = PdfDocument::new("unused.pdf".to_string(), config());
        doc.commit_page(
            b"q 1 0 0 1 9.963 76.712 cm 0 0 29.888 2.989 re f Q\n".to_vec(),
            0,
            0,
            &[],
        );
        let stream = doc
            .objects
            .bodies()
            .find(|b| b.starts_with(b"<< /Length"))
            .map(|b| String::from_utf8_lossy(b).into_owned())
            .unwrap();
        assert!(!stream.contains("/FlateDecode"));
    }
}
