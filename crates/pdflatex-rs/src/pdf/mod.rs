//! Runtime PDF state for `pdflatex-rs`: pages, font resources and configured
//! output.  Object numbers and raw `\pdfobj` definitions live in the
//! serialized `State.pdf_objects` table (schema 27); committed page bodies,
//! font faces and emitted bytes remain runtime-only.

pub mod color;
pub mod content;
pub mod font;
pub mod font_attr;
pub mod graphics;
pub mod image;
pub mod import;
pub mod link;
pub mod meta;
pub mod object;
pub mod pk;
mod shipout;
mod source_encoding;
pub mod sourcefont;
pub mod type1subset;
pub mod vf;
pub(crate) mod worker;

use std::borrow::Cow;
use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;

use zlib_rs::{Deflate, DeflateFlush, Status};

use crate::fonts::FontInfo;
pub use image::{ImageStore, PdfImageKind};
pub use object::{ObjectStore, PdfObjId, PdfObjectKind, PdfRef, RawObjectDef};
pub use shipout::{RejectReason, SHIP_OUT_CODE, ShipoutError, ShipoutOutcome, ShipoutSource};

use content::{ONE_HUNDRED_BP, divide_scaled, format_mag_bp, min_bp_val};
use font::FontFace;

pub(crate) fn compress_bytes(data: &[u8], level: i32) -> (Vec<u8>, &'static str) {
    if level <= 0 {
        return (data.to_vec(), "");
    }
    (
        deflate_bytes(data, level).expect("compress PDF stream"),
        "/Filter /FlateDecode",
    )
}

fn deflate_bytes(data: &[u8], level: i32) -> Result<Vec<u8>, String> {
    // pdfTeX's writezip.c uses deflateInit(level): a zlib wrapper, a 15-bit
    // window, memory level 8, and the default strategy.
    let mut deflate = Deflate::new(level.clamp(1, 9), true, 15);
    let mut compressed = Vec::with_capacity((data.len() / 8).clamp(64, 65_536));
    let mut buffer = [0; 32_768]; // writezip.c's ZIP_BUF_SIZE

    // The PDF output buffer feeds Z_NO_FLUSH until the end of the stream.
    let mut chunks = data.chunks(16_384); // pdftex.web's pdf_op_buf_size
    let last = chunks.next_back().unwrap_or_default();
    let inputs = chunks
        .map(|chunk| (chunk, DeflateFlush::NoFlush))
        .chain([(last, DeflateFlush::Finish)]);
    for (mut input, flush) in inputs {
        loop {
            let previous_in = deflate.total_in();
            let previous_out = deflate.total_out();
            let status = deflate
                .compress(input, &mut buffer, flush)
                .map_err(|error| format!("PDF stream compression failed: {error:?}"))?;
            let consumed = (deflate.total_in() - previous_in) as usize;
            let written = (deflate.total_out() - previous_out) as usize;
            input = &input[consumed..];
            compressed.extend_from_slice(&buffer[..written]);
            if status == Status::StreamEnd || (flush == DeflateFlush::NoFlush && input.is_empty()) {
                break;
            }
            if consumed == 0 && written == 0 {
                return Err("PDF stream compression made no progress".into());
            }
        }
    }
    Ok(compressed)
}

/// Form XObject streams write their dictionary fields (`/Type`, `/Subtype`,
/// `/BBox`, ...) before `pdf_begin_stream`'s `/Length`/`/Filter`.
pub(crate) fn stream_body_with_header(payload: &[u8], filter: &str, header: &[u8]) -> Vec<u8> {
    let mut body = Vec::with_capacity(header.len() + filter.len() + payload.len() + 48);
    body.extend_from_slice(b"<<\n");
    body.extend_from_slice(header);
    body.extend_from_slice(format!("/Length {}\n", payload.len()).as_bytes());
    if !filter.is_empty() {
        body.extend_from_slice(filter.as_bytes());
        body.push(b'\n');
    }
    body.extend_from_slice(b">>\nstream\n");
    body.extend_from_slice(payload);
    body.extend_from_slice(b"\nendstream");
    body
}

/// Document-wide settings frozen at the first PDF output.  A later change to
/// `\pdfdecimaldigits`, compression or version is not allowed to make the
/// file self-inconsistent.
#[derive(Clone, Copy, Debug)]
pub struct PdfConfig {
    pub output_mode: i32,
    pub decimal_digits: u32,
    pub compress_level: i32,
    /// `fixed_pdf_objcompresslevel`: 0..=3, already downgraded to 0 when the
    /// fixed PDF version is below 1.5 (`pdftex.web:15489-15500`).
    pub objcompress_level: i32,
    pub major_version: i32,
    pub minor_version: i32,
    pub mag: i32,
}

impl PdfConfig {
    pub fn min_bp_val(&self) -> i32 {
        min_bp_val(self.decimal_digits)
    }
}

/// Crate-private serialized view of the configured document shell.
///
/// This belongs to the private pre-first-shipout checkpoint profile: committed
/// pages and font resources are deliberately not representable, because the
/// accepted subset must have none.  It is not a format DTO, a public API or a
/// PDF transaction.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) struct PdfDocumentSnapshot {
    pub output_name: String,
    pub output_mode: i32,
    pub decimal_digits: u32,
    pub compress_level: i32,
    pub objcompress_level: i32,
    pub major_version: i32,
    pub minor_version: i32,
    pub mag: i32,
    pub digits_frozen: bool,
    pub page_settings_frozen: bool,
}

impl PdfDocument {
    /// Capture the configured pre-first-shipout shell, refusing any committed
    /// page/font owner or already-frozen shipout settings / PK resolution
    /// (which cannot be represented without extending the snapshot encoding).
    /// The caller validates the output-name/job binding before publishing.
    pub(crate) fn capture_shell_snapshot(&self) -> Result<PdfDocumentSnapshot, String> {
        if !self.pages.is_empty()
            || !self.pages_objects.is_empty()
            || self.current_pages.is_some()
            || self.pages_created_for.is_some()
            || !self.fonts.is_empty()
            || !self.font_index.is_empty()
            || self.digits_frozen
            || self.page_settings_frozen
            || self.pk_resolution != 0
        {
            return Err(format!(
                "PDF document has pages={} pages_objects={} current_pages={:?} \
                 pages_created_for={:?} fonts={} font_index={} digits_frozen={} \
                 page_settings_frozen={} pk_resolution={}",
                self.pages.len(),
                self.pages_objects.len(),
                self.current_pages,
                self.pages_created_for,
                self.fonts.len(),
                self.font_index.len(),
                self.digits_frozen,
                self.page_settings_frozen,
                self.pk_resolution,
            ));
        }
        Ok(PdfDocumentSnapshot {
            output_name: self.output_name.clone(),
            output_mode: self.config.output_mode,
            decimal_digits: self.config.decimal_digits,
            compress_level: self.config.compress_level,
            objcompress_level: self.config.objcompress_level,
            major_version: self.config.major_version,
            minor_version: self.config.minor_version,
            mag: self.config.mag,
            digits_frozen: self.digits_frozen,
            page_settings_frozen: self.page_settings_frozen,
        })
    }

    /// Rebuild an empty shell from a validated snapshot.  The caller has
    /// already checked the output-name/job binding; the field ranges and the
    /// frozen-flag order are checked here.
    pub(crate) fn from_shell_snapshot(
        snapshot: PdfDocumentSnapshot,
    ) -> Result<PdfDocument, String> {
        let PdfDocumentSnapshot {
            output_name,
            output_mode,
            decimal_digits,
            compress_level,
            objcompress_level,
            major_version,
            minor_version,
            mag,
            digits_frozen,
            page_settings_frozen,
        } = snapshot;
        if output_name.is_empty() || output_name.contains('\0') || output_name.contains('/') {
            return Err(format!(
                "PDF output name {output_name:?} is not a simple file name"
            ));
        }
        if output_mode <= 0 {
            return Err(format!("PDF output mode {output_mode} is disabled"));
        }
        if decimal_digits > 4 {
            return Err(format!(
                "PDF decimal digits {decimal_digits} is outside 0..=4"
            ));
        }
        if !(0..=9).contains(&compress_level) {
            return Err(format!(
                "PDF compression level {compress_level} is outside 0..=9"
            ));
        }
        if !(0..=3).contains(&objcompress_level) {
            return Err(format!(
                "PDF object compression level {objcompress_level} is outside 0..=3"
            ));
        }
        if major_version < 1 {
            return Err(format!("PDF major version {major_version} is below 1"));
        }
        if !(0..=9).contains(&minor_version) {
            return Err(format!(
                "PDF minor version {minor_version} is outside 0..=9"
            ));
        }
        if mag <= 0 {
            return Err(format!("PDF magnification {mag} is not positive"));
        }
        if page_settings_frozen && !digits_frozen {
            return Err("PDF page settings are frozen without freezing decimal digits".to_string());
        }
        if digits_frozen || page_settings_frozen {
            return Err(
                "PDF document snapshot has frozen shipout settings without a serialized PK resolution"
                    .to_string(),
            );
        }
        Ok(PdfDocument {
            output_name,
            config: PdfConfig {
                output_mode,
                decimal_digits,
                compress_level,
                objcompress_level,
                major_version,
                minor_version,
                mag,
            },
            digits_frozen,
            page_settings_frozen,
            pk_resolution: 0,
            pages: Vec::new(),
            pages_objects: Vec::new(),
            current_pages: None,
            pages_created_for: None,
            fonts: Vec::new(),
            font_index: HashMap::new(),
        })
    }
}

/// One committed page.  The parent is the source-created Pages object
/// (`pdftex.web:19408-19422`).
#[derive(Clone)]
struct CommittedPage {
    object: PdfObjId,
    parent: PdfObjId,
    stream: PdfObjId,
    resources: PdfObjId,
    has_custom_attrs: bool,
    /// True only when this page's emitted `/Page` and `/Resources` dictionaries
    /// carry no raw user tokens (`\pdfpageattr`, `\pdfpageresources`), no
    /// `/Group`, no `/Annots`, and no `/XObject` (forms or images).
    reachable_fonts_only: bool,
    /// True only when `reachable_fonts_only` holds and every literal written
    /// to this page's content stream is strictly DeviceGray `g`/`G` in `[0, 1]`.
    monochrome_only: bool,
    /// Typed `(canonical, font_object)` pairs written into this page's
    /// `/Resources /Font` dictionary when `reachable_fonts_only` holds.
    fonts: Box<[(u32, PdfObjId)]>,
}

/// Selected committed page identity for crate-private one-page preview export.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PreviewPageSelection {
    pub(crate) page_number: usize,
    pub(crate) page_object: PdfObjId,
    pub(crate) parent_object: PdfObjId,
    pub(crate) stream_object: PdfObjId,
    pub(crate) resources_object: PdfObjId,
    pub(crate) has_custom_attrs: bool,
    pub(crate) reachable_fonts_only: bool,
    pub(crate) monochrome_only: bool,
    pub(crate) page_fonts: Vec<(u32, PdfObjId)>,
}

/// The object numbers reserved at the start of one accepted page
/// (`<Initialize variables as pdf_ship_out begins>`): resources, Page, then
/// the content stream.
pub(crate) struct PageBuild {
    pub resources: PdfObjId,
    pub page: PdfObjId,
    pub stream: PdfObjId,
}

/// Compact 256-bit set of character codes marked used on a [`PdfFont`].
/// Replaces per-character `BTreeSet<u8>` insertions on the shipout hot path
/// while materializing the exact same sorted set during font finalization.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct CharBitmap([u64; 4]);

impl CharBitmap {
    #[inline]
    pub(crate) fn insert(&mut self, code: u8) {
        self.0[(code >> 6) as usize] |= 1u64 << (code & 63);
    }

    pub(crate) fn extend_btree_set(&self, dst: &mut BTreeSet<u8>) {
        for (word_idx, &word) in self.0.iter().enumerate() {
            let mut bits = word;
            while bits != 0 {
                let tz = bits.trailing_zeros() as usize;
                dst.insert(((word_idx << 6) | tz) as u8);
                bits &= bits - 1;
            }
        }
    }

    pub(crate) fn to_btree_set(&self) -> BTreeSet<u8> {
        let mut set = BTreeSet::new();
        self.extend_btree_set(&mut set);
        set
    }
}

/// Runtime font resource (`/F<canonical>`), shared by all VM fonts with the
/// same map identity and TFM name at any size (design §8.3).  Filled at
/// document finalization so late `\pdfglyphtounicode` updates are visible.
#[derive(Clone)]
pub(crate) struct PdfFont {
    pub canonical: u32,
    pub object: PdfObjId,
    pub face: Arc<FontFace>,
    pub info: FontInfo,
    /// `\fontdimen5` frozen when the resource was first used.  The
    /// descriptor's `/XHeight` fallback uses this metric, which lives in the
    /// font's persistent parameter table rather than `FontInfo`.
    pub x_height: i32,
    pub used: CharBitmap,
}

#[derive(Clone)]
pub struct PdfDocument {
    output_name: String,
    config: PdfConfig,
    /// `fixed_decimal_digits` is frozen at the first PDF output, which may be
    /// an immediate form or object as well as a page.
    digits_frozen: bool,
    page_settings_frozen: bool,
    pk_resolution: u32,
    pages: Vec<CommittedPage>,
    pages_objects: Vec<PdfObjId>,
    current_pages: Option<PdfObjId>,
    pages_created_for: Option<i32>,
    fonts: Vec<PdfFont>,
    font_index: HashMap<u32, usize>,
}

/// Serialized final PDF.  Publication is the caller's responsibility so the
/// ordinary CLI can write directly while a session attempt writes into its
/// transactional overlay.
pub struct FinishedPdf {
    pub output_name: String,
    pub pages: usize,
    pub bytes: Vec<u8>,
}

impl PdfDocument {
    pub fn new(output_name: String, config: PdfConfig) -> PdfDocument {
        PdfDocument {
            output_name,
            config,
            digits_frozen: false,
            page_settings_frozen: false,
            pk_resolution: 0,
            pages: Vec::new(),
            pages_objects: Vec::new(),
            current_pages: None,
            pages_created_for: None,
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

    pub fn page_settings_frozen(&self) -> bool {
        self.page_settings_frozen
    }

    /// `<Initialize variables for PDF output>` fixes `fixed_decimal_digits`,
    /// `\mag`, and `fixed_pk_resolution` at the first `pdf_ship_out`, which may
    /// be an immediate form as well as a page (`pdftex.web:19823-19836`).
    pub fn freeze_output_digits(&mut self, decimal_digits: u32) {
        if !self.digits_frozen {
            self.config.decimal_digits = decimal_digits;
            self.digits_frozen = true;
        }
    }

    pub fn freeze_output_settings(
        &mut self,
        decimal_digits: u32,
        mag: i32,
        pk_resolution: u32,
    ) {
        self.freeze_output_digits(decimal_digits);
        if self.pk_resolution == 0 {
            self.config.mag = mag;
            self.pk_resolution = pk::effective_pk_resolution(pk_resolution as i32);
        }
    }

    pub fn digits_frozen(&self) -> bool {
        self.digits_frozen
    }

    /// First page shipout fixes page-level stream compression after ensuring
    /// first-shipout output settings (`\pdfdecimaldigits`, `\mag`,
    /// `\pdfpkresolution`) are frozen.  An earlier `\immediate\pdfxform`
    /// freezes output settings without freezing page compression, whereas an
    /// earlier `\immediate\pdfobj` starts the PDF without freezing either.
    pub fn freeze_page_settings(
        &mut self,
        decimal_digits: u32,
        compress_level: i32,
        mag: i32,
        pk_resolution: u32,
    ) {
        self.freeze_output_settings(decimal_digits, mag, pk_resolution);
        if !self.page_settings_frozen {
            self.config.compress_level = compress_level;
            self.page_settings_frozen = true;
        }
    }

    pub fn freeze_pk_resolution(&mut self, pk_resolution: u32) {
        if self.pk_resolution == 0 {
            self.pk_resolution = pk::effective_pk_resolution(pk_resolution as i32);
        }
    }

    pub fn pk_resolution_or(&self, fallback: u32) -> u32 {
        if self.pk_resolution != 0 {
            self.pk_resolution
        } else {
            fallback
        }
    }

    /// Reserve the three object numbers allocated before traversal.  Source
    /// order is resources placeholder, Page object, content stream; a Page
    /// object may already exist because an earlier `goto page` referenced it
    /// forward (`get_obj(obj_type_page, total_pages+1, false)`).
    pub(crate) fn begin_page(&mut self, objects: &mut ObjectStore, page_number: i32) -> PageBuild {
        let resources = objects.reserve(PdfObjectKind::Other);
        let page = objects.get_or_create_page(page_number);
        objects.mark_defined(page);
        let stream = objects.reserve(PdfObjectKind::Other);
        // `<Start stream of page/form contents>` writes the content object at
        // the beginning of shipout; record that output point now, even though
        // the bytes are only complete after traversal.
        objects.begin_object(stream, 0);
        PageBuild {
            resources,
            page,
            stream,
        }
    }

    /// `<Generate parent pages object>` (`pdftex.web:19408`): a new Pages
    /// object is created for page 1 and whenever `total_pages mod 6 = 1`.
    /// This runs while the source writes the Page object, before pending
    /// marks, so link actions that allocate forward page/destination objects
    /// see the same object-number sequence.
    pub(crate) fn ensure_pages(&mut self, objects: &mut ObjectStore, total_pages: i32) {
        if self.current_pages.is_none()
            || (total_pages % 6 == 1 && self.pages_created_for != Some(total_pages))
        {
            let pages = objects.reserve(PdfObjectKind::Pages);
            self.pages_objects.push(pages);
            self.current_pages = Some(pages);
            self.pages_created_for = Some(total_pages);
        }
    }

    pub(crate) fn first_page(&self) -> Option<PdfObjId> {
        self.pages.first().map(|page| page.object)
    }

    pub(crate) fn last_committed_page(&self) -> Option<PreviewPageSelection> {
        self.pages.last().map(|page| PreviewPageSelection {
            page_number: self.pages.len(),
            page_object: page.object,
            parent_object: page.parent,
            stream_object: page.stream,
            resources_object: page.resources,
            has_custom_attrs: page.has_custom_attrs,
            reachable_fonts_only: page.reachable_fonts_only,
            monochrome_only: page.monochrome_only,
            page_fonts: page.fonts.to_vec(),
        })
    }

    pub(crate) fn has_pages_object(&self, id: PdfObjId) -> bool {
        self.pages_objects.contains(&id)
    }

    /// Register a font resource under its canonical VM font number.  The
    /// caller has already decided sharing by map identity + TFM name.
    pub fn use_font(
        &mut self,
        objects: &mut ObjectStore,
        canonical: u32,
        face: Arc<FontFace>,
        info: FontInfo,
        x_height: i32,
    ) -> PdfObjId {
        self.use_font_entry(objects, canonical, face, info, x_height).0
    }

    /// Register or look up a font resource, returning `(object, doc_font_index)`.
    pub(crate) fn use_font_entry(
        &mut self,
        objects: &mut ObjectStore,
        canonical: u32,
        face: Arc<FontFace>,
        info: FontInfo,
        x_height: i32,
    ) -> (PdfObjId, usize) {
        if let Some(&index) = self.font_index.get(&canonical) {
            return (self.fonts[index].object, index);
        }
        let object = objects.reserve(PdfObjectKind::Font);
        let index = self.fonts.len();
        self.font_index.insert(canonical, index);
        self.fonts.push(PdfFont {
            canonical,
            object,
            face,
            info,
            x_height,
            used: CharBitmap::default(),
        });
        (object, index)
    }

    pub fn mark_char(&mut self, canonical: u32, code: u8) {
        if let Some(&index) = self.font_index.get(&canonical) {
            self.fonts[index].used.insert(code);
        }
    }

    /// Direct O(1) character marking by stable [`PdfDocument::fonts`] index.
    #[inline]
    pub(crate) fn mark_char_at(&mut self, index: usize, code: u8) {
        self.fonts[index].used.insert(code);
    }

    /// Representative VM font numbers of every registered PDF font resource.
    pub(crate) fn font_canonicals(&self) -> Vec<u32> {
        self.fonts.iter().map(|font| font.canonical).collect()
    }

    /// Existing canonical resource for this exact TFM name (map identity).
    pub fn canonical_font(&self, tfm_name: &str) -> Option<u32> {
        self.font_resource(tfm_name).map(|(canonical, _)| canonical)
    }

    /// Existing canonical resource for a Type 1 font (shared by TFM name) or a
    /// PK Type 3 font (shared only by exact TFM name and scaled size).
    pub(crate) fn canonical_font_for(
        &self,
        tfm_name: &str,
        size: i32,
        is_pk: bool,
    ) -> Option<u32> {
        self.font_resource_entry_for(tfm_name, size, is_pk)
            .map(|(canonical, _, _)| canonical)
    }

    /// Existing resource `(canonical, object)` for this exact TFM name.
    /// Allows a hot-path caller that already has the resource to reuse its
    /// identity without building the full owned [`FontInfo`] snapshot again.
    pub(crate) fn font_resource(&self, tfm_name: &str) -> Option<(u32, PdfObjId)> {
        self.font_resource_entry(tfm_name)
            .map(|(canonical, object, _)| (canonical, object))
    }

    /// Existing resource `(canonical, object, doc_font_index)` for this exact
    /// TFM name.
    pub(crate) fn font_resource_entry(&self, tfm_name: &str) -> Option<(u32, PdfObjId, usize)> {
        self.fonts
            .iter()
            .enumerate()
            .find(|(_, font)| font.face.tfm_name == tfm_name)
            .map(|(index, font)| (font.canonical, font.object, index))
    }

    /// Existing resource `(canonical, object, doc_font_index)`, matching Type 1
    /// fonts across sizes and PK Type 3 fonts only at identical scaled size.
    pub(crate) fn font_resource_entry_for(
        &self,
        tfm_name: &str,
        size: i32,
        is_pk: bool,
    ) -> Option<(u32, PdfObjId, usize)> {
        self.fonts
            .iter()
            .enumerate()
            .find(|(_, font)| {
                font.face.tfm_name == tfm_name
                    && font.face.is_pk() == is_pk
                    && (!is_pk || font.info.size == size)
            })
            .map(|(index, font)| (font.canonical, font.object, index))
    }

    /// Fonts used on one page as `(canonical resource number, object)`.
    pub fn font_refs(&self, used: &[(u32, PdfObjId)]) -> Vec<(u32, PdfObjId)> {
        used.to_vec()
    }

    /// Commit one accepted page.  `content` is the raw (uncompressed) page
    /// stream and `fonts` names the font resources it paints.  `page_attr`
    /// and `page_resources` are the rendered `\pdfpageattr`/`\pdfpageresources`
    /// token lists read at page finalization, exactly when the source reads
    /// them.  `total_pages` is the already-incremented physical page count.
    #[cfg(test)]
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn finish_page(
        &mut self,
        objects: &mut ObjectStore,
        build: PageBuild,
        content: Vec<u8>,
        media_width: i32,
        media_height: i32,
        fonts: &[(u32, PdfObjId)],
        xforms: &[(i32, PdfObjId)],
        images: &[(i32, PdfObjId)],
        image_procset: u8,
        annots: &[PdfObjId],
        mark_bodies: &[(PdfObjId, Vec<u8>)],
        page_attr: Option<&[u8]>,
        page_resources: Option<&[u8]>,
        total_pages: i32,
        page_group: Option<PdfObjId>,
    ) -> Result<PdfObjId, String> {
        self.finish_page_with_pool(
            objects,
            build,
            content,
            media_width,
            media_height,
            fonts,
            xforms,
            images,
            image_procset,
            annots,
            mark_bodies,
            page_attr,
            page_resources,
            total_pages,
            page_group,
            false,
            None,
            None,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn finish_page_with_pool(
        &mut self,
        objects: &mut ObjectStore,
        build: PageBuild,
        content: Vec<u8>,
        media_width: i32,
        media_height: i32,
        fonts: &[(u32, PdfObjId)],
        xforms: &[(i32, PdfObjId)],
        images: &[(i32, PdfObjId)],
        image_procset: u8,
        annots: &[PdfObjId],
        mark_bodies: &[(PdfObjId, Vec<u8>)],
        page_attr: Option<&[u8]>,
        page_resources: Option<&[u8]>,
        total_pages: i32,
        page_group: Option<PdfObjId>,
        content_monochrome_only: bool,
        pool: Option<&worker::PdfWorkPool>,
        resource_cache: Option<&font::PdfResourceCacheHandle>,
    ) -> Result<PdfObjId, String> {
        let body = object::ObjectBody::stream_with_cache(
            Cow::Owned(content),
            Vec::new(),
            self.config.compress_level,
            pool,
            resource_cache,
        )?;
        objects.put_standalone_body(build.stream, body);

        // `pdf_begin_dict(pdf_last_page, 1)` happens before
        // `<Generate parent pages object>` allocates a Pages object
        // (`pdftex.web:19388-19408`).  Shipout normally begins this write
        // already; direct callers get the same allocation point here.
        objects.begin_object(build.page, 1);
        // `<Generate parent pages object>` (`pdftex.web:19408`): a new Pages
        // object is created when `total_pages mod 6 = 1`.  `ensure_pages` is
        // normally called before pending marks; this fallback keeps direct
        // document use consistent.
        self.ensure_pages(objects, total_pages);
        let parent = self.current_pages.expect("created above");

        let mut body = format!(
            "<< /Type /Page\n/Contents {} 0 R\n/Resources {} 0 R\n",
            build.stream.0, build.resources.0
        )
        .into_bytes();
        let has_media = page_attr.is_some_and(|attr| {
            attr.windows(b"/MediaBox".len())
                .any(|window| window == b"/MediaBox")
        });
        if !has_media {
            body.extend_from_slice(
                format!(
                    "/MediaBox [0 0 {} {}]\n",
                    format_mag_bp(media_width, self.config.mag, self.config.decimal_digits),
                    format_mag_bp(media_height, self.config.mag, self.config.decimal_digits)
                )
                .as_bytes(),
            );
        }
        if let Some(attr) = page_attr {
            if !attr.is_empty() {
                // `pdf_print_toks_ln(pdf_page_attr)` (`pdftex.web:19405`)
                // appends the printed token bytes verbatim.
                body.extend_from_slice(attr);
                body.push(b'\n');
            }
        }
        body.extend_from_slice(format!("/Parent {} 0 R\n", parent.0).as_bytes());
        if let Some(group) = page_group {
            // `<Write out page object>` (`pdftex.web:19407`): after Parent.
            body.extend_from_slice(format!("/Group {} 0 R\n", group.0).as_bytes());
        }
        if !annots.is_empty() {
            // `<Generate array of annotations or beads in page>`
            // (`pdftex.web:19423`): general annotations first, then links.
            body.extend_from_slice(b"/Annots [ ");
            for annot in annots {
                body.extend_from_slice(format!("{} 0 R ", annot.0).as_bytes());
            }
            body.truncate(body.len() - 1);
            body.extend_from_slice(b"]\n");
        }
        body.extend_from_slice(b">>");
        // Source order is Page object, pending marks, then the resources
        // dictionary (`pdftex.web:19217-19222`), which matters for the
        // pathological `useobjnum` case that targets one of those objects.
        objects.put_level(build.page, body, 1);
        for (object, mark_body) in mark_bodies {
            objects.put_level(*object, mark_body.clone(), 1);
        }

        // `pdf_print_toks_ln` (`pdftex.web:18729-18745`) splices the raw
        // resource token bytes into the dictionary.  PDF dictionaries are
        // byte sequences: never decode through UTF-8, which would corrupt
        // `^^ff`-style names and NUL/whitespace bytes the source prints.
        let mut resources = b"<<".to_vec();
        if let Some(raw) = page_resources {
            if !raw.is_empty() {
                resources.push(b'\n');
                resources.extend_from_slice(raw);
            }
        }
        if !fonts.is_empty() {
            resources.extend_from_slice(b"\n/Font <<");
            for (resource, object) in fonts {
                resources.extend_from_slice(format!(" /F{resource} {} 0 R", object.0).as_bytes());
            }
            resources.extend_from_slice(b" >>");
        }
        if !xforms.is_empty() || !images.is_empty() {
            resources.extend_from_slice(b"\n/XObject <<");
            for (info, object) in xforms {
                // `<Generate XObject resources>` (`pdftex.web:19345`):
                // `/Fm<obj_info> <object> 0 R`.
                resources.extend_from_slice(format!(" /Fm{info} {} 0 R", object.0).as_bytes());
            }
            for (info, object) in images {
                resources.extend_from_slice(format!(" /Im{info} {} 0 R", object.0).as_bytes());
            }
            resources.extend_from_slice(b" >>");
        }
        resources.extend_from_slice(b"\n/ProcSet [ /PDF");
        if !fonts.is_empty() {
            resources.extend_from_slice(b" /Text");
        }
        if image_procset & crate::pdf::image::IMAGE_COLOR_B != 0 {
            resources.extend_from_slice(b" /ImageB");
        }
        if image_procset & crate::pdf::image::IMAGE_COLOR_C != 0 {
            resources.extend_from_slice(b" /ImageC");
        }
        if image_procset & crate::pdf::image::IMAGE_COLOR_I != 0 {
            resources.extend_from_slice(b" /ImageI");
        }
        resources.extend_from_slice(b" ]\n>>");
        objects.put_level(build.resources, resources, 1);
        let has_custom_attrs = page_attr.is_some_and(|attrs| !attrs.is_empty());
        let has_custom_resources = page_resources.is_some_and(|res| !res.is_empty());
        let reachable_fonts_only = !has_custom_attrs
            && !has_custom_resources
            && xforms.is_empty()
            && images.is_empty()
            && annots.is_empty()
            && page_group.is_none();
        let monochrome_only = reachable_fonts_only && content_monochrome_only;
        let page_fonts = if reachable_fonts_only {
            fonts.to_vec().into_boxed_slice()
        } else {
            Box::new([])
        };
        self.pages.push(CommittedPage {
            object: build.page,
            parent,
            stream: build.stream,
            resources: build.resources,
            has_custom_attrs,
            reachable_fonts_only,
            monochrome_only,
            fonts: page_fonts,
        });
        Ok(build.page)
    }

    #[allow(clippy::too_many_arguments)]
    fn write_font_objects(
        &self,
        objects: &mut ObjectStore,
        gentounicode: bool,
        map: &crate::tounicode::GlyphToUnicode,
        font_cache: &mut font::FontCache,
        font_attrs: &font_attr::FontAttrStore,
        omit_charset: bool,
        resource_cache: Option<&font::PdfResourceCacheHandle>,
        pool: Option<&worker::PdfWorkPool>,
    ) -> Result<(), String> {
        let all_indices: Vec<usize> = (0..self.fonts.len()).collect();
        self.write_font_objects_for(
            &all_indices,
            objects,
            self.config.compress_level,
            gentounicode,
            map,
            font_cache,
            font_attrs,
            omit_charset,
            resource_cache,
            pool,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn write_font_objects_for(
        &self,
        font_indices: &[usize],
        objects: &mut ObjectStore,
        compress: i32,
        gentounicode: bool,
        map: &crate::tounicode::GlyphToUnicode,
        font_cache: &mut font::FontCache,
        font_attrs: &font_attr::FontAttrStore,
        omit_charset: bool,
        resource_cache: Option<&font::PdfResourceCacheHandle>,
        pool: Option<&worker::PdfWorkPool>,
    ) -> Result<(), String> {
        // `create_fontdictionary`/`write_charwidth_array` run in the source
        // `head_tab[obj_type_font]` loop: newest font first.  The optional
        // Encoding object number is allocated before the Widths array, whose
        // body is written immediately.  Programs/descriptors are written only
        // afterwards by `writefontstuff`.  Keeping this order is required for
        // source object numbers and object-stream membership.
        let mut used_sets: Vec<Option<BTreeSet<u8>>> = vec![None; self.fonts.len()];
        let mut enc_used: HashMap<&[u8], BTreeSet<u8>> = HashMap::new();
        let mut type1_indices: Vec<usize> = Vec::with_capacity(font_indices.len());
        for &index in font_indices {
            let font = &self.fonts[index];
            let used = font.used.to_btree_set();
            if !font.face.is_pk() {
                type1_indices.push(index);
                if let Some(enc_file) = font.face.enc_file.as_deref() {
                    enc_used
                        .entry(enc_file)
                        .or_default()
                        .extend(used.iter().copied());
                }
            }
            used_sets[index] = Some(used);
        }
        let mut enc_objects: HashMap<&[u8], PdfObjId> = HashMap::new();
        let mut enc_order: Vec<&[u8]> = Vec::new();
        let mut widths: Vec<Option<PdfObjId>> = vec![None; self.fonts.len()];

        for &index in font_indices.iter().rev() {
            let font = &self.fonts[index];
            let used = used_sets[index].as_ref().expect("materialized above");
            if let Some(pk) = font.face.pk.as_deref() {
                pk::write_type3_font(
                    objects,
                    font.object,
                    font.canonical,
                    &font.info,
                    pk,
                    used,
                    self.config.decimal_digits,
                    compress,
                    font_attrs.attr(crate::ids::FontId(font.canonical)),
                )?;
                continue;
            }
            if let Some(enc_file) = font.face.enc_file.as_deref() {
                if !enc_objects.contains_key(enc_file) {
                    let object = objects.reserve(PdfObjectKind::Other);
                    enc_objects.insert(enc_file, object);
                    enc_order.push(enc_file);
                }
            }
            let (first, last) = font::char_range(font.info.bc, font.info.ec, used);
            widths[index] = Some(Self::write_widths(objects, &font.info, first, last));
        }

        // `create_fontdictionary` marks each used TeX font's encoding names
        // into its descriptor `gl_tree`; imported replacements were marked at
        // import time.  The shared descriptors/programs are written only
        // after every native and imported reference has contributed, so a
        // subset is the union over all users of one source program.
        let mut descriptor_order: Vec<usize> = type1_indices.clone();
        descriptor_order.sort_by(|a, b| {
            let ka = &self.fonts[*a].face.descriptor_key;
            let kb = &self.fonts[*b].face.descriptor_key;
            (ka.program.font_file.as_slice(), ka.slant, ka.extend).cmp(&(
                kb.program.font_file.as_slice(),
                kb.slant,
                kb.extend,
            ))
        });
        for index in descriptor_order {
            let font = &self.fonts[index];
            let used = used_sets[index].as_ref().expect("materialized above");
            font_cache.mark_native_used(
                objects,
                &font.face,
                &font.info,
                font.x_height,
                used,
            );
        }
        font_cache.write_shared_font_objects_with_cache(
            objects,
            compress,
            omit_charset,
            resource_cache,
            pool,
        )?;

        // `write_fontencodings` runs after descriptors and before font
        // dictionaries; the object numbers were reserved above.
        enc_order.sort();
        for &enc_file in &enc_order {
            let object = enc_objects[enc_file];
            let face_encoding = type1_indices
                .iter()
                .map(|&index| &self.fonts[index])
                .find(|font| font.face.enc_file.as_deref() == Some(enc_file))
                .map(|font| &font.face.encoding)
                .expect("encoding came from a font");
            let empty = BTreeSet::new();
            let used_union = enc_used.get(enc_file).unwrap_or(&empty);
            let body = Self::encoding_body(face_encoding, used_union);
            objects.put_level(object, body, 1);
        }

        // `write_fontdictionaries` walks `fo_tree` in TFM-name order.
        let mut font_order = type1_indices;
        font_order.sort_by(|a, b| {
            self.fonts[*a]
                .face
                .tfm_name
                .cmp(&self.fonts[*b].face.tfm_name)
        });

        let tounicode_pool = pool.filter(|p| font_order.len() > 1 || p.is_active());
        for index in font_order {
            let font = &self.fonts[index];
            let face_encoding = &font.face.encoding;
            let tfm_name = &font.face.tfm_name;
            let enc_file = font.face.enc_file.as_deref();
            let info = &font.info;
            let used = used_sets[index].as_ref().expect("materialized above");
            let font_object = font.object;
            let descriptor_key = &font.face.descriptor_key;
            let shared = font_cache
                .shared_font_objects(descriptor_key)
                .ok_or_else(|| format!("missing shared descriptor for {tfm_name}"))?;
            let name = font_cache
                .font_name(descriptor_key)
                .ok_or_else(|| format!("missing font name for {tfm_name}"))?;
            let (first, last) = font::char_range(info.bc, info.ec, used);
            let widths = widths[index].expect("reserved in the width phase");
            let encoding = enc_file.and_then(|file| enc_objects.get(file).copied());
            // writefont.c: `fixedgentounicode > 0 && fo->fd != NULL &&
            // !pdffontnobuiltintounicode[fo->tex_font]`.  The custom
            // `\pdffontattr` string is printed only after this built-in
            // entry, so a custom `/ToUnicode` intentionally wins in readers.
            let tounicode = if gentounicode
                && !map.is_empty()
                && !font_attrs.nobuiltin(crate::ids::FontId(font.canonical))
            {
                let cmap = font::write_tounicode(face_encoding, tfm_name, enc_file, map);
                let body = object::ObjectBody::stream_with_cache(
                    Cow::Owned(cmap.into_bytes()),
                    Vec::new(),
                    compress,
                    tounicode_pool,
                    resource_cache,
                )?;
                let id = objects.reserve(PdfObjectKind::Other);
                objects.put_standalone_body(id, body);
                Some(id)
            } else {
                None
            };
            let mut dict = format!(
                "<< /Type /Font\n/Subtype /Type1\n/BaseFont /{name}\n/FontDescriptor {} 0 R\n/FirstChar {first}\n/LastChar {last}\n/Widths {} 0 R",
                shared.descriptor.0, widths.0
            )
            .into_bytes();
            if let Some(encoding) = encoding {
                dict.extend_from_slice(format!("\n/Encoding {} 0 R", encoding.0).as_bytes());
            }
            if let Some(tounicode) = tounicode {
                dict.extend_from_slice(format!("\n/ToUnicode {} 0 R", tounicode.0).as_bytes());
            }
            if let Some(attr) = font_attrs.attr(crate::ids::FontId(font.canonical)) {
                // `writefont.c`: `pdfprint(pdffontattr[...]); pdf_puts("\n")`
                // immediately before `pdfenddict`.  Attribute bytes are the
                // exact expanded token bytes, never UTF-8 text.
                dict.push(b'\n');
                dict.extend_from_slice(attr);
                dict.push(b'\n');
            }
            dict.extend_from_slice(b" >>");
            objects.put_level(font_object, dict, 1);
        }
        Ok(())
    }

    fn write_widths(objects: &mut ObjectStore, info: &FontInfo, first: u8, last: u8) -> PdfObjId {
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
        objects.add_level(PdfObjectKind::Other, out.into_bytes(), 1)
    }

    fn encoding_body(encoding: &[Option<Vec<u8>>; 256], used: &BTreeSet<u8>) -> Vec<u8> {
        // Glyph names come from `.enc` files as raw bytes.  Append them
        // unchanged instead of decoding through UTF-8.
        let mut out = b"<< /Type /Encoding\n/Differences [".to_vec();
        let mut previous = -2i32;
        for code in used {
            let code = *code as usize;
            let Some(name) = &encoding[code] else {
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

    /// Fill the page tree, outlines, name tree, catalog and Info dictionary,
    /// then serialize the objects.  The caller prints the final summary from
    /// the returned length and publishes the bytes.  `pages_attr` is read at
    /// this document-finalization point, so a late `\pdfpagesattr` applies to
    /// the root Pages object as in pdfTeX.
    #[allow(clippy::too_many_arguments)]
    pub fn finish(
        self,
        objects: &mut ObjectStore,
        gentounicode: bool,
        map: &crate::tounicode::GlyphToUnicode,
        pages_attr: Option<&[u8]>,
        metadata: crate::pdf::meta::PdfMetaRender,
        font_cache: &mut font::FontCache,
        font_attrs: &font_attr::FontAttrStore,
        omit_charset: bool,
    ) -> Result<FinishedPdf, String> {
        self.finish_with_cache(
            objects,
            gentounicode,
            map,
            pages_attr,
            metadata,
            font_cache,
            font_attrs,
            omit_charset,
            None,
            None,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn finish_with_cache(
        self,
        objects: &mut ObjectStore,
        gentounicode: bool,
        map: &crate::tounicode::GlyphToUnicode,
        pages_attr: Option<&[u8]>,
        metadata: crate::pdf::meta::PdfMetaRender,
        font_cache: &mut font::FontCache,
        font_attrs: &font_attr::FontAttrStore,
        omit_charset: bool,
        resource_cache: Option<&font::PdfResourceCacheHandle>,
        pool: Option<&worker::PdfWorkPool>,
    ) -> Result<FinishedPdf, String> {
        let bytes = self.finish_pages(
            &self.pages,
            &self.pages_objects,
            objects,
            gentounicode,
            map,
            pages_attr,
            metadata,
            font_cache,
            font_attrs,
            omit_charset,
            true,
            resource_cache,
            pool,
        )?;
        Ok(FinishedPdf {
            pages: self.pages.len(),
            output_name: self.output_name,
            bytes,
        })
    }

    /// Crate-private reachable-only one-page preview fast path.
    ///
    /// Returns `Ok(Some((bytes, monochrome_only)))` only when `selection` has
    /// provably closed typed dependencies (`reachable_fonts_only`: no custom
    /// page attributes, no custom page resources, no XObjects, no annotations,
    /// no page group), no custom `\pdffontattr` on any page font, and no
    /// pre-existing font descriptor state in the caller. Emits only the
    /// selected page's objects and fonts with conventional xref and
    /// uncompressed preview-only font streams. Unsupported shapes return
    /// `Ok(None)` so the caller uses the exact full-store preview path.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn finish_one_page_preview_reachable(
        &self,
        selection: &PreviewPageSelection,
        live_objects: &ObjectStore,
        gentounicode: bool,
        map: &crate::tounicode::GlyphToUnicode,
        font_attrs: &font_attr::FontAttrStore,
        omit_charset: bool,
        catalog_toks: Option<&[u8]>,
        resource_cache: Option<&font::PdfResourceCacheHandle>,
    ) -> Result<Option<(Vec<u8>, bool)>, String> {
        if !selection.reachable_fonts_only
            || selection.page_number == 0
            || !self.has_pages_object(selection.parent_object)
        {
            return Ok(None);
        }

        let mut font_indices = Vec::with_capacity(selection.page_fonts.len());
        let mut keep_reserved = Vec::with_capacity(1 + selection.page_fonts.len());
        keep_reserved.push(selection.parent_object);
        let mut all_type1_fonts = true;

        for &(canonical, font_obj) in &selection.page_fonts {
            let Some(&index) = self.font_index.get(&canonical) else {
                return Ok(None);
            };
            let font = &self.fonts[index];
            if font.object != font_obj {
                return Ok(None);
            }
            if font_attrs.attr(crate::ids::FontId(canonical)).is_some() {
                return Ok(None);
            }
            if live_objects.object_used(font_obj) || live_objects.has_body(font_obj) {
                return Ok(None);
            }
            if font.face.is_pk() {
                all_type1_fonts = false;
            }
            font_indices.push(index);
        }
        font_indices.sort_unstable();
        font_indices.dedup();
        for &index in &font_indices {
            keep_reserved.push(self.fonts[index].object);
        }

        let keep_bodies = [
            selection.page_object,
            selection.stream_object,
            selection.resources_object,
        ];
        let Ok(mut objects) = live_objects.clone_sparse_for_preview(&keep_bodies, &keep_reserved)
        else {
            return Ok(None);
        };

        let mut font_cache = font::FontCache::default();
        self.write_font_objects_for(
            &font_indices,
            &mut objects,
            0,
            gentounicode,
            map,
            &mut font_cache,
            font_attrs,
            omit_charset,
            resource_cache,
            None,
        )?;

        let pages_body = format!(
            "<< /Type /Pages\n/Count 1\n/Kids [{} 0 R]\n>>",
            selection.page_object.0
        )
        .into_bytes();
        objects.put_level(selection.parent_object, pages_body, 1);

        let mut catalog_body = format!(
            "<< /Type /Catalog\n/Pages {} 0 R\n",
            selection.parent_object.0
        )
        .into_bytes();
        if let Some(toks) = catalog_toks {
            if !toks.is_empty() {
                catalog_body.extend_from_slice(toks);
                catalog_body.push(b'\n');
            }
        }
        catalog_body.extend_from_slice(b">>");
        let catalog = objects.add_level(PdfObjectKind::Other, catalog_body, 1);

        let bytes = objects.finish(
            catalog,
            None,
            None,
            None,
            self.config.major_version,
            self.config.minor_version,
        )?;
        let monochrome_only = selection.monochrome_only && all_type1_fonts;
        Ok(Some((bytes, monochrome_only)))
    }

    /// Finalize one already-committed page into standalone one-page PDF bytes
    /// without mutating `self`.  `objects` and `font_cache` must be preview-
    /// local copies; `map` and `font_attrs` are borrowed immutably.  Outlines,
    /// named destinations, Info and custom names/trailer entries are
    /// suppressed; validated viewer-only `catalog_toks` are emitted verbatim.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn finish_one_page_preview(
        &self,
        selection: &PreviewPageSelection,
        objects: &mut ObjectStore,
        gentounicode: bool,
        map: &crate::tounicode::GlyphToUnicode,
        font_cache: &mut font::FontCache,
        font_attrs: &font_attr::FontAttrStore,
        omit_charset: bool,
        catalog_toks: Option<&[u8]>,
        resource_cache: Option<&font::PdfResourceCacheHandle>,
    ) -> Result<Vec<u8>, String> {
        if selection.page_number == 0 || !self.has_pages_object(selection.parent_object) {
            return Err("preview selection parent Pages object is not registered".to_string());
        }
        let selected = [CommittedPage {
            object: selection.page_object,
            parent: selection.parent_object,
            stream: selection.stream_object,
            resources: selection.resources_object,
            has_custom_attrs: selection.has_custom_attrs,
            reachable_fonts_only: selection.reachable_fonts_only,
            monochrome_only: selection.monochrome_only,
            fonts: Box::new([]),
        }];
        let parents = [selection.parent_object];
        let metadata = meta::PdfMetaRender {
            info_custom: None,
            omit_info: true,
            omit_date: true,
            suppress_ptex: 0,
            ptex_underscore: false,
            creation_date: String::new(),
            catalog_toks: catalog_toks.map(|toks| toks.to_vec()),
            names_toks: None,
            openaction: None,
            outline: None,
            trailer_toks: None,
            trailer_id: None,
        };
        self.finish_pages(
            &selected,
            &parents,
            objects,
            gentounicode,
            map,
            None,
            metadata,
            font_cache,
            font_attrs,
            omit_charset,
            false,
            resource_cache,
            None,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn finish_pages(
        &self,
        pages: &[CommittedPage],
        pages_objects: &[PdfObjId],
        objects: &mut ObjectStore,
        gentounicode: bool,
        map: &crate::tounicode::GlyphToUnicode,
        pages_attr: Option<&[u8]>,
        metadata: crate::pdf::meta::PdfMetaRender,
        font_cache: &mut font::FontCache,
        font_attrs: &font_attr::FontAttrStore,
        omit_charset: bool,
        include_dest_names: bool,
        resource_cache: Option<&font::PdfResourceCacheHandle>,
        pool: Option<&worker::PdfWorkPool>,
    ) -> Result<Vec<u8>, String> {
        self.write_font_objects(
            objects,
            gentounicode,
            map,
            font_cache,
            font_attrs,
            omit_charset,
            resource_cache,
            pool,
        )?;
        let root = Self::build_pages_tree_for(pages, pages_objects, objects, pages_attr)?;

        // `<Output outlines>` (`pdftex.web:19739-19792`): the root outline
        // object is allocated after the pages tree and before the name tree.
        let outlines = metadata
            .outline
            .as_ref()
            .map(|outline| Self::write_outlines(objects, outline));

        let dest_names: Vec<(Vec<u8>, PdfObjId)> = if include_dest_names {
            objects.dest_names().to_vec()
        } else {
            Vec::new()
        };
        let names_tree =
            Self::build_name_tree(objects, &dest_names, metadata.names_toks.as_deref());

        // `<Output the catalog object@>` (`pdftex.web:20307-20324`).  Raw
        // catalog token bytes are spliced verbatim; duplicate keys are the
        // caller's responsibility, exactly as the source documents.
        let mut catalog_body = format!("<< /Type /Catalog\n/Pages {} 0 R\n", root.0).into_bytes();
        if let Some(outlines) = outlines {
            catalog_body.extend_from_slice(format!("/Outlines {} 0 R\n", outlines.0).as_bytes());
        }
        if let Some(names) = names_tree {
            catalog_body.extend_from_slice(format!("/Names {} 0 R\n", names.0).as_bytes());
        }
        if let Some(toks) = metadata.catalog_toks.as_deref() {
            if !toks.is_empty() {
                catalog_body.extend_from_slice(toks);
                catalog_body.push(b'\n');
            }
        }
        if let Some(openaction) = metadata.openaction {
            catalog_body
                .extend_from_slice(format!("/OpenAction {} 0 R\n", openaction.0).as_bytes());
        }
        catalog_body.extend_from_slice(b">>");
        let catalog = objects.add_level(PdfObjectKind::Other, catalog_body, 1);

        // `pdf_print_info` is the last candidate before the xref/object stream
        // (`pdftex.web:19978`).  It allocates the final ordinary object.
        let info = if metadata.omit_info {
            None
        } else {
            let body =
                crate::pdf::meta::info_body(&metadata, crate::pdfutil::PDFTEX_BANNER.as_bytes());
            Some(objects.add_level(PdfObjectKind::Other, body, 3))
        };

        objects.finish_with_pool_and_cache(
            catalog,
            info,
            metadata.trailer_toks.as_deref(),
            metadata.trailer_id.as_deref(),
            self.config.major_version,
            self.config.minor_version,
            pool,
            resource_cache,
        )
    }

    /// `<Output outlines>`/`<Output PDF outline entries>` (`pdftex.web`).
    /// `open_subentries` has already rewritten counts and parent/first/last.
    fn write_outlines(
        objects: &mut ObjectStore,
        outline: &crate::pdf::meta::PreparedOutline,
    ) -> PdfObjId {
        let root = objects.reserve(PdfObjectKind::Other);
        let mut root_body = b"<<\n/Type /Outlines\n".to_vec();
        root_body.extend_from_slice(
            format!(
                "/First {} 0 R\n/Last {} 0 R\n/Count {}\n>>",
                outline.first.0, outline.last.0, outline.count
            )
            .as_bytes(),
        );
        objects.put_level(root, root_body, 1);

        for entry in &outline.entries {
            let mut body = b"<<\n".to_vec();
            body.extend_from_slice(format!("/Title {} 0 R\n", entry.title.0).as_bytes());
            body.extend_from_slice(format!("/A {} 0 R\n", entry.action.0).as_bytes());
            let parent = entry.parent.unwrap_or(root);
            body.extend_from_slice(format!("/Parent {} 0 R\n", parent.0).as_bytes());
            if let Some(prev) = entry.prev {
                body.extend_from_slice(format!("/Prev {} 0 R\n", prev.0).as_bytes());
            }
            if let Some(next) = entry.next {
                body.extend_from_slice(format!("/Next {} 0 R\n", next.0).as_bytes());
            }
            if let Some(first) = entry.first {
                body.extend_from_slice(format!("/First {} 0 R\n", first.0).as_bytes());
            }
            if let Some(last) = entry.last {
                body.extend_from_slice(format!("/Last {} 0 R\n", last.0).as_bytes());
            }
            if entry.count != 0 {
                body.extend_from_slice(format!("/Count {}\n", entry.count).as_bytes());
            }
            if let Some(attr) = entry.attr.as_deref() {
                if !attr.is_empty() {
                    body.extend_from_slice(attr);
                    body.push(b'\n');
                }
            }
            body.extend_from_slice(b">>");
            objects.put_level(entry.object, body, 1);
        }
        root
    }

    /// `<Output name tree>` (`pdftex.web:20213-20303`): sorted leaves hold up
    /// to six names; internal levels group up to six children.  A single leaf
    /// is the root (the source allocates no extra parent in that case).
    /// `names_toks` is the raw `\pdfnames` token bytes; `Some(&[])` still
    /// allocates the source's non-null empty Names dictionary.
    fn build_name_tree(
        objects: &mut ObjectStore,
        dest_names: &[(Vec<u8>, PdfObjId)],
        names_toks: Option<&[u8]>,
    ) -> Option<PdfObjId> {
        if dest_names.is_empty() && names_toks.is_none() {
            return None;
        }
        let mut names = dest_names.to_vec();
        // Port the midpoint-pivot partition and swaps, including decoded ties.
        // An arbitrary stable or unstable library sort changes name references.
        fn sort_dest_names(names: &mut [(Vec<u8>, PdfObjId)], left: isize, right: isize) {
            let (mut i, mut j) = (left, right);
            let pivot = names[((left + right) / 2) as usize].0.clone();
            loop {
                while crate::pdf::link::str_less_str(&names[i as usize].0, &pivot) {
                    i += 1;
                }
                while crate::pdf::link::str_less_str(&pivot, &names[j as usize].0) {
                    j -= 1;
                }
                if i <= j {
                    names.swap(i as usize, j as usize);
                    i += 1;
                    j -= 1;
                }
                if i > j {
                    break;
                }
            }
            if left < j {
                sort_dest_names(names, left, j);
            }
            if i < right {
                sort_dest_names(names, i, right);
            }
        }
        if !names.is_empty() {
            let last = names.len() as isize - 1;
            sort_dest_names(&mut names, 0, last);
        }

        #[derive(Clone)]
        struct NameNode {
            id: PdfObjId,
            first: Vec<u8>,
            last: Vec<u8>,
        }

        let mut level = Vec::new();
        for chunk in names.chunks(6) {
            let id = objects.reserve(PdfObjectKind::Other);
            let mut body = b"<<\n/Names [".to_vec();
            for (name, object) in chunk {
                body.push(b' ');
                crate::pdf::link::push_pdf_string(&mut body, name);
                body.extend_from_slice(format!(" {} 0 R", object.0).as_bytes());
            }
            body.extend_from_slice(b" ]\n/Limits [");
            crate::pdf::link::push_pdf_string(&mut body, &chunk[0].0);
            body.push(b' ');
            crate::pdf::link::push_pdf_string(&mut body, &chunk[chunk.len() - 1].0);
            body.extend_from_slice(b" ]\n>>");
            objects.put_level(id, body, 1);
            level.push(NameNode {
                id,
                first: chunk[0].0.clone(),
                last: chunk[chunk.len() - 1].0.clone(),
            });
        }
        while level.len() > 1 {
            let mut next = Vec::new();
            for chunk in level.chunks(6) {
                let id = objects.reserve(PdfObjectKind::Other);
                let mut body = b"<<\n/Kids [".to_vec();
                for node in chunk {
                    body.extend_from_slice(format!(" {} 0 R", node.id.0).as_bytes());
                }
                body.extend_from_slice(b" ]\n/Limits [");
                crate::pdf::link::push_pdf_string(&mut body, &chunk[0].first);
                body.push(b' ');
                crate::pdf::link::push_pdf_string(&mut body, &chunk[chunk.len() - 1].last);
                body.extend_from_slice(b" ]\n>>");
                objects.put_level(id, body, 1);
                next.push(NameNode {
                    id,
                    first: chunk[0].first.clone(),
                    last: chunk[chunk.len() - 1].last.clone(),
                });
            }
            level = next;
        }
        let dests = level.pop().map(|node| node.id);
        let mut dict = b"<<\n".to_vec();
        if let Some(dests) = dests {
            dict.extend_from_slice(format!("/Dests {} 0 R\n", dests.0).as_bytes());
        }
        if let Some(toks) = names_toks {
            if !toks.is_empty() {
                dict.extend_from_slice(toks);
                dict.push(b'\n');
            }
        }
        dict.extend_from_slice(b">>");
        Some(objects.add_level(PdfObjectKind::Other, dict, 1))
    }

    fn build_pages_tree_for(
        committed_pages: &[CommittedPage],
        pages_objects: &[PdfObjId],
        objects: &mut ObjectStore,
        pages_attr: Option<&[u8]>,
    ) -> Result<PdfObjId, String> {
        #[derive(Clone)]
        enum Tree {
            Leaf {
                id: PdfObjId,
                pages: Vec<PdfObjId>,
                count: usize,
            },
            Branch {
                id: PdfObjId,
                children: Vec<Tree>,
                count: usize,
            },
        }
        impl Tree {
            fn id(&self) -> PdfObjId {
                match self {
                    Tree::Leaf { id, .. } | Tree::Branch { id, .. } => *id,
                }
            }
            fn count(&self) -> usize {
                match self {
                    Tree::Leaf { count, .. } | Tree::Branch { count, .. } => *count,
                }
            }
        }

        let mut level = Vec::new();
        for pages_object in pages_objects {
            let pages: Vec<_> = committed_pages
                .iter()
                .filter(|page| page.parent == *pages_object)
                .map(|page| page.object)
                .collect();
            if !pages.is_empty() {
                level.push(Tree::Leaf {
                    id: *pages_object,
                    count: pages.len(),
                    pages,
                });
            }
        }
        if level.is_empty() {
            return Err("no pages in PDF page tree".to_string());
        }
        while level.len() > 1 {
            let mut next = Vec::new();
            for chunk in level.chunks(6) {
                let id = objects.reserve(PdfObjectKind::Pages);
                let count = chunk.iter().map(Tree::count).sum();
                next.push(Tree::Branch {
                    id,
                    children: chunk.to_vec(),
                    count,
                });
            }
            level = next;
        }
        let root = level.pop().expect("checked non-empty");

        fn fill(
            tree: &Tree,
            parent: Option<PdfObjId>,
            objects: &mut ObjectStore,
            pages_attr: Option<&[u8]>,
            is_root: bool,
        ) -> Result<(), String> {
            let (id, count, kids) = match tree {
                Tree::Leaf { id, pages, count } => (*id, *count, pages.clone()),
                Tree::Branch {
                    id,
                    children,
                    count,
                } => {
                    for child in children {
                        fill(child, Some(*id), objects, pages_attr, false)?;
                    }
                    (*id, *count, children.iter().map(Tree::id).collect())
                }
            };
            let mut body = format!("<< /Type /Pages\n/Count {count}\n/Kids [").into_bytes();
            for (index, kid) in kids.iter().enumerate() {
                if index > 0 {
                    body.push(b' ');
                }
                body.extend_from_slice(format!("{} 0 R", kid.0).as_bytes());
            }
            body.extend_from_slice(b"]\n");
            if let Some(parent) = parent {
                body.extend_from_slice(format!("/Parent {} 0 R\n", parent.0).as_bytes());
            }
            if is_root {
                if let Some(attr) = pages_attr {
                    if !attr.is_empty() {
                        // `pdf_print_toks_ln(pdf_pages_attr)`
                        // (`pdftex.web:20199`): raw token bytes, unchanged.
                        body.extend_from_slice(attr);
                        body.push(b'\n');
                    }
                }
            }
            body.extend_from_slice(b">>");
            objects.put_level(id, body, 1);
            Ok(())
        }

        let root_id = root.id();
        fill(&root, None, objects, pages_attr, true)?;
        Ok(root_id)
    }
}

/// Test-only reference exporter reproducing the historical staged-capture +
/// `deep_clone_vm` one-page preview route (without writing a file).
#[cfg(test)]
pub(crate) fn baseline_export_one_page_preview_bytes(vm: &mut crate::Vm) -> Result<Vec<u8>, String> {
    let mut doc = vm
        .pdf_doc
        .take()
        .ok_or_else(|| "baseline preview export: no PDF document".to_string())?;
    let selected = doc
        .pages
        .last()
        .cloned()
        .ok_or_else(|| "baseline preview export: no committed page".to_string())?;
    doc.pages = vec![selected];
    vm.state.pdf_objects.clear_dest_names_for_preview();
    let gentounicode = vm.eqtb.int_par(crate::eqtb::PDF_GEN_TOUNICODE_CODE) > 0;
    let omit_charset = vm.eqtb.int_par(crate::eqtb::PDF_OMIT_CHARSET_CODE) != 0;
    let map = vm.pdf.glyph_to_unicode.clone();
    let metadata = meta::PdfMetaRender {
        info_custom: None,
        omit_info: true,
        omit_date: true,
        suppress_ptex: 0,
        ptex_underscore: false,
        creation_date: String::new(),
        catalog_toks: None,
        names_toks: None,
        openaction: None,
        outline: None,
        trailer_toks: None,
        trailer_id: None,
    };
    let finished = doc.finish(
        &mut vm.state.pdf_objects,
        gentounicode,
        &map,
        None,
        metadata,
        &mut vm.pdf_font_cache,
        &vm.pdf_font_attrs,
        omit_charset,
    )?;
    if finished.pages != 1 {
        return Err(format!(
            "baseline preview export: expected one page, finalizer reported {}",
            finished.pages
        ));
    }
    Ok(finished.bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config() -> PdfConfig {
        PdfConfig {
            output_mode: 1,
            decimal_digits: 3,
            compress_level: 0,
            objcompress_level: 0,
            major_version: 1,
            minor_version: 4,
            mag: 1000,
        }
    }

    #[test]
    fn pages_commit_and_serialize_without_unfilled_slots() {
        let mut objects = ObjectStore::new();
        let mut doc = PdfDocument::new("unused.pdf".to_string(), config());
        let build = doc.begin_page(&mut objects, 1);
        doc.finish_page(
            &mut objects,
            build,
            b"q Q\n".to_vec(),
            1_966_080,
            983_040,
            &[],
            &[],
            &[],
            0,
            &[],
            &[],
            None,
            None,
            1,
            None,
        )
        .unwrap();
        assert!(objects.len() >= 4);
        assert_eq!(doc.page_count(), 1);
    }

    #[test]
    fn source_allocation_points_and_six_page_tree_nodes() {
        let mut objects = ObjectStore::new();
        let raw = objects.add_raw(RawObjectDef {
            stream: false,
            attr: None,
            file: false,
            data: crate::ids::TokenList::new(
                b"<< /Raw 1 >>"
                    .iter()
                    .copied()
                    .map(crate::token::Token::other)
                    .collect(),
            ),
        });
        assert_eq!(raw.number(), 1);
        let mut doc = PdfDocument::new("unused.pdf".to_string(), config());
        let build = doc.begin_page(&mut objects, 1);
        assert_eq!(build.resources.number(), 2);
        assert_eq!(build.page.number(), 3);
        assert_eq!(build.stream.number(), 4);
        doc.finish_page(
            &mut objects,
            build,
            b"q Q\n".to_vec(),
            1,
            1,
            &[],
            &[],
            &[],
            0,
            &[],
            &[],
            None,
            None,
            1,
            None,
        )
        .unwrap();
        assert_eq!(doc.pages_objects, vec![PdfObjId(5)]);
        let next = objects.add_raw(RawObjectDef {
            stream: false,
            attr: None,
            file: false,
            data: crate::ids::TokenList::new(
                b"<< /Next 2 >>"
                    .iter()
                    .copied()
                    .map(crate::token::Token::other)
                    .collect(),
            ),
        });
        assert_eq!(next.number(), 6);

        // Pages 2..=6 reuse the first Pages object; page 7 allocates a new
        // one, matching `<Generate parent pages object>`.
        for total_pages in 2..=7 {
            let build = doc.begin_page(&mut objects, total_pages);
            doc.finish_page(
                &mut objects,
                build,
                b"q Q\n".to_vec(),
                1,
                1,
                &[],
                &[],
                &[],
                0,
                &[],
                &[],
                None,
                None,
                total_pages,
                None,
            )
            .unwrap();
        }
        assert_eq!(doc.pages_objects.len(), 2);
        assert_eq!(doc.pages_objects[0].number(), 5);
        assert_eq!(doc.pages_objects[1].number(), 25);
    }

    #[test]
    fn compression_zero_is_uncompressed_stream() {
        let mut objects = ObjectStore::new();
        let mut doc = PdfDocument::new("unused.pdf".to_string(), config());
        let build = doc.begin_page(&mut objects, 1);
        doc.finish_page(
            &mut objects,
            build,
            b"q 1 0 0 1 9.963 76.712 cm 0 0 29.888 2.989 re f Q\n".to_vec(),
            0,
            0,
            &[],
            &[],
            &[],
            0,
            &[],
            &[],
            None,
            None,
            1,
            None,
        )
        .unwrap();
        let stream = objects
            .bodies()
            .find(|b| b.starts_with(b"<<\n/Length"))
            .map(|b| String::from_utf8_lossy(&b).into_owned())
            .unwrap();
        assert!(!stream.contains("/FlateDecode"));
    }

    #[test]
    fn first_shipout_output_settings_freeze_mag_and_pk_independently_of_page_settings() {
        let mut doc = PdfDocument::new("unused.pdf".to_string(), config());
        doc.freeze_output_settings(2, 2000, 600);
        assert!(doc.digits_frozen());
        assert!(!doc.page_settings_frozen());
        assert_eq!(doc.config().decimal_digits, 2);
        assert_eq!(doc.config().mag, 2000);
        assert_eq!(doc.pk_resolution_or(300), 600);

        // First page shipout freezes page compression without clobbering the
        // already-frozen output digits, magnification, or PK resolution.
        doc.freeze_page_settings(4, 7, 1000, 300);
        assert!(doc.page_settings_frozen());
        assert_eq!(doc.config().decimal_digits, 2);
        assert_eq!(doc.config().mag, 2000);
        assert_eq!(doc.config().compress_level, 7);
        assert_eq!(doc.pk_resolution_or(72), 600);

        // Even if decimal digits were already frozen before first shipout,
        // `freeze_output_settings` still fixes `\mag` and `\pdfpkresolution`
        // while keeping the previously frozen digits intact.
        let mut prior_digits = PdfDocument::new("unused.pdf".to_string(), config());
        prior_digits.freeze_output_digits(1);
        prior_digits.freeze_output_settings(4, 2000, 600);
        assert_eq!(prior_digits.config().decimal_digits, 1);
        assert_eq!(prior_digits.config().mag, 2000);
        assert_eq!(prior_digits.pk_resolution_or(300), 600);
        prior_digits.freeze_output_settings(4, 1500, 300);
        assert_eq!(prior_digits.config().mag, 2000);
        assert_eq!(prior_digits.pk_resolution_or(72), 600);
    }

    #[test]
    fn shell_snapshot_rejects_frozen_shipout_settings_and_pk_resolution() {
        let unfrozen = PdfDocument::new("article.pdf".to_string(), config());
        let snapshot = unfrozen
            .capture_shell_snapshot()
            .expect("unfrozen pre-first-shipout shell captures");
        let restored = PdfDocument::from_shell_snapshot(snapshot.clone())
            .expect("unfrozen shell snapshot restores");
        assert!(!restored.digits_frozen());
        assert!(!restored.page_settings_frozen());
        assert_eq!(restored.pk_resolution_or(600), 600);

        let mut after_form = PdfDocument::new("article.pdf".to_string(), config());
        after_form.freeze_output_settings(3, 2000, 600);
        let form_err = after_form
            .capture_shell_snapshot()
            .expect_err("post-immediate-form shell must not capture without PK resolution");
        assert!(form_err.contains("digits_frozen=true"), "{form_err}");
        assert!(form_err.contains("pk_resolution=600"), "{form_err}");

        let mut after_rejected_page = PdfDocument::new("article.pdf".to_string(), config());
        after_rejected_page.freeze_page_settings(3, 9, 1000, 600);
        let page_err = after_rejected_page
            .capture_shell_snapshot()
            .expect_err("post-rejected-shipout shell must not capture without PK resolution");
        assert!(page_err.contains("page_settings_frozen=true"), "{page_err}");
        assert!(page_err.contains("pk_resolution=600"), "{page_err}");

        let mut bad_order = snapshot.clone();
        bad_order.page_settings_frozen = true;
        let order_err = PdfDocument::from_shell_snapshot(bad_order)
            .err()
            .expect("invalid freeze order must still report ordering error");
        assert!(order_err.contains("without freezing"), "{order_err}");

        let mut frozen_digits = snapshot.clone();
        frozen_digits.digits_frozen = true;
        let digits_err = PdfDocument::from_shell_snapshot(frozen_digits)
            .err()
            .expect("frozen digits snapshot without PK resolution must be rejected");
        assert!(digits_err.contains("serialized PK resolution"), "{digits_err}");

        let mut frozen_both = snapshot;
        frozen_both.digits_frozen = true;
        frozen_both.page_settings_frozen = true;
        let both_err = PdfDocument::from_shell_snapshot(frozen_both)
            .err()
            .expect("frozen page settings snapshot without PK resolution must be rejected");
        assert!(both_err.contains("serialized PK resolution"), "{both_err}");
    }
}
