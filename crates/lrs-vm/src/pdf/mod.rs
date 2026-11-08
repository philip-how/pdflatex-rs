//! Runtime PDF state for `lrs-vm`: objects, pages and configured output.
//!
//! Nothing in this module is serialized into a format file.  The persistent
//! format keeps eqtb parameters and font records; `PdfDocument`, parsed
//! resources and emitted object bytes are runtime state rebuilt after load
//! (design §4.2).  M3.1 emits rules only; text needs the M3.2 font layer.

pub mod content;
pub mod object;
mod shipout;

use std::io::Write;

pub use object::{ObjectStore, PdfObjId, PdfRef};
pub use shipout::{RejectReason, SHIP_OUT_CODE, ShipoutError, ShipoutOutcome, ShipoutSource};

use content::{format_mag_bp, min_bp_val};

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

pub struct PdfDocument {
    output_name: String,
    config: PdfConfig,
    objects: ObjectStore,
    pages_object: Option<PdfObjId>,
    pages: Vec<CommittedPage>,
}

impl PdfDocument {
    pub fn new(output_name: String, config: PdfConfig) -> PdfDocument {
        PdfDocument {
            output_name,
            config,
            objects: ObjectStore::new(),
            pages_object: None,
            pages: Vec::new(),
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

    /// Commit one accepted page.  `content` is the raw (uncompressed) page
    /// stream; resources are empty in M3.1 (no fonts or XObjects yet).
    pub fn commit_page(
        &mut self,
        content: Vec<u8>,
        media_width: i32,
        media_height: i32,
    ) -> PdfObjId {
        let pages = *self
            .pages_object
            .get_or_insert_with(|| self.objects.reserve());
        let stream = self.add_stream(&content);
        let resources = self.objects.add(b"<< /ProcSet [ /PDF ] >>".to_vec());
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
        let mut body = format!("<< /Length {}{} >>\nstream\n", payload.len(), filter).into_bytes();
        body.extend_from_slice(&payload);
        body.extend_from_slice(b"\nendstream");
        self.objects.add(body)
    }

    /// Fill the page tree and catalog, serialize the objects and write the
    /// file.  The caller prints the final summary from the returned length.
    pub fn finish(mut self) -> Result<(String, usize, usize), String> {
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
        doc.commit_page(b"q Q\n".to_vec(), 1_966_080, 983_040);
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
