//! Native PNG/JPEG image XObjects (`\pdfximage`/`\pdfrefximage`).
//!
//! Source behaviour is pinned `pdftex.web` 1.40.29 (`readimage`,
//! `scan_image`, `scale_image`, `out_image`, `pdf_write_image`) plus the
//! actual C `writeimg.c`/`writepng.c`/`writejpg.c`/`image.h` from the same
//! release.  This module owns the persistent source image table and the
//! byte-level PNG/JPEG readers.  Emitted streams/dictionaries are runtime
//! only and live with the rest of the PDF writer.
//!
//! PDF page import is implemented separately in `pdf::import`; the byte
//! reader here keeps PNG/JPEG metadata and deliberately rejects direct PDF
//! parsing (the page selector and page box are part of the inclusion API).
//! JBIG2 remains a visible boundary.

use serde::{Deserialize, Serialize};

/// Source `cur_file_name` bytes for an image lookup.  `find_input_file`
/// returns the local `./name` form; absolute and parent-relative paths stay
/// unchanged.  Bytes are never decoded through UTF-8.
#[cfg(unix)]
pub fn display_name(path: &std::path::Path) -> Vec<u8> {
    use std::os::unix::ffi::OsStrExt;
    let raw = path.as_os_str().as_bytes();
    if raw.starts_with(b"/") || raw.starts_with(b"../") || raw.starts_with(b"..\\") {
        return raw.to_vec();
    }
    let trimmed = raw.strip_prefix(b"./").unwrap_or(raw);
    let mut out = b"./".to_vec();
    out.extend_from_slice(trimmed);
    out
}

#[cfg(not(unix))]
pub fn display_name(path: &std::path::Path) -> Vec<u8> {
    path.to_string_lossy().into_owned().into_bytes()
}

/// `check_pdfversion`'s image-related `fixed_*` globals.  The first PDF
/// object or `\pdfximage` freezes them; later assignments do not affect an
/// already-read image.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ImageConfig {
    pub major: i32,
    pub minor: i32,
    pub gamma: i32,
    pub image_gamma: i32,
    pub hicolor: bool,
    pub apply_gamma: bool,
    /// `fixed_inclusion_copy_font` frozen by `check_pdfversion`
    /// (`pdftex.web:15491`): 0 enables embedded-font replacement, 1 copies
    /// the source program.  Later parameter changes are ignored, as source.
    pub copy_fonts: bool,
}

/// Source `IMAGE_COLOR_*` ProcSet flags (`image.h`).
pub const IMAGE_COLOR_B: u8 = 1;
pub const IMAGE_COLOR_C: u8 = 2;
pub const IMAGE_COLOR_I: u8 = 4;

/// Source `IMAGE_TYPE_PDF`/`IMAGE_TYPE_PNG`/`IMAGE_TYPE_JPG`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PdfImageKind {
    Pdf,
    Png,
    Jpeg,
}

impl PdfImageKind {
    pub fn source_code(self) -> i32 {
        match self {
            PdfImageKind::Pdf => 1,
            PdfImageKind::Png => 2,
            PdfImageKind::Jpeg => 3,
        }
    }

    pub fn is_pdf(self) -> bool {
        self == PdfImageKind::Pdf
    }
}

/// Source `pdf_image_struct` fields that `dumpimagemeta` persists for a PDF
/// page: page box selector and resolved page number.  Rotation is not dumped
/// by pinned pdfTeX; this port persists it as bounded typed recovery so a
/// reloaded page is placed identically (see `M3-PDF-IMPORT.md`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PdfImageMeta {
    pub page_box: i32,
    pub selected_page: i32,
}

/// The source `image_entry` fields pdfTeX actually dumps
/// (`writeimg.c:dumpimagemeta`).  Runtime file handles, libpng structures,
/// decoded pixels and the JPEG file stream are deliberately absent.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImageEntry {
    /// Exact bytes handed to kpathsea/`fopen`; never a lossy UTF-8 string.
    pub name: Vec<u8>,
    pub kind: PdfImageKind,
    pub color: u8,
    pub width: i32,
    pub height: i32,
    pub x_res: i32,
    pub y_res: i32,
    pub pages: i32,
    pub colorspace_ref: i32,
    pub group_ref: i32,
    /// Source `img_rotate`; `0` for PNG/JPEG.
    pub rotate: i32,
    /// Source `pdf_ptr(img)->orig_x`/`orig_y` in sp (`0` for rasters).
    pub orig_x: i32,
    pub orig_y: i32,
    /// PDF page-selection metadata (`dumpimagemeta`'s `page_box` and
    /// `selected_page`); `None` for PNG/JPEG.
    pub pdf: Option<PdfImageMeta>,
}

/// Persistent image table (`dumpimagemeta`/`undumpimagemeta`) plus the two
/// source counters dumped next to `obj_tab` (`pdftex.web:33248-33254`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImageTable {
    pub entries: Vec<ImageEntry>,
    /// `pdf_ximage_count`.
    pub count: i32,
    /// `pdf_last_ximage` (a PDF object number).
    pub last: i32,
}

/// Live source image table.  Load re-opens every file, matching
/// `undumpimagemeta`, and refreshes the source metadata before use.
#[derive(Clone)]
pub struct ImageStore {
    table: ImageTable,
    /// Warnings produced while reopening PDF images at undump; the caller
    /// prints them with the source `pdftex_warn` file prefix.
    load_warnings: Vec<(Vec<u8>, Vec<u8>)>,
}

impl Default for ImageStore {
    fn default() -> Self {
        ImageStore::new()
    }
}

impl ImageStore {
    pub fn new() -> ImageStore {
        ImageStore {
            table: ImageTable::default(),
            load_warnings: Vec::new(),
        }
    }

    /// `undumpimagemeta` reopens every image and re-reads the metadata.  PDF
    /// pages are re-selected by their dumped page number and page-box code;
    /// the current major/minor/error-level parameters are the live eqtb
    /// values, exactly as the source passes them to `undumpimagemeta`.
    pub fn from_table(
        table: ImageTable,
        major: i32,
        minor: i32,
        errorlevel: i32,
    ) -> Result<
        (
            ImageStore,
            Vec<Vec<u8>>,
            Vec<(Vec<u8>, Option<std::path::PathBuf>, crate::pdf::import::SourceDocument)>,
        ),
        ImageError,
    > {
        let mut bytes = Vec::with_capacity(table.entries.len());
        let mut entries = Vec::with_capacity(table.entries.len());
        let mut load_warnings = Vec::new();
        let mut loaded_sources = Vec::new();
        for mut entry in table.entries {
            let file =
                crate::host::Host::find_file_bytes(&entry.name, pdflatex_rs_kpse::Format::Tex)
                    .ok_or(ImageError::NotFound)?;
            let path = file.0.clone();
            let data = crate::host::Host::read_file(&file.0).ok_or(ImageError::NotFound)?;
            if entry.kind == PdfImageKind::Pdf {
                let pdf = entry.pdf.as_ref().ok_or(ImageError::Corrupt(
                    "PDF image metadata missing from format",
                ))?;
                let source =
                    crate::pdf::import::SourceDocument::open(&data).map_err(import_image_error)?;
                let (info, warnings) = source
                    .page_info(None, pdf.selected_page, pdf.page_box, major, minor)
                    .map_err(import_image_error)?;
                for warning in warnings {
                    if errorlevel > 0 {
                        return Err(import_image_error(warning));
                    }
                    if errorlevel == 0 {
                        load_warnings.push((entry.name.clone(), warning.message()));
                    }
                }
                // `undumpimagemeta` calls `read_pdf_info`, so every dumped
                // PDF row is one find/add occurrence even if the parsed
                // document is reused for the next row of the same file.
                loaded_sources.push((entry.name.clone(), Some(path), source));
                entry.width = info.width;
                entry.height = info.height;
                entry.pages = info.pages;
                entry.orig_x = info.orig_x;
                entry.orig_y = info.orig_y;
                entry.rotate = info.rotate;
                entry.x_res = 0;
                entry.y_res = 0;
                entry.color = 0;
                // `img_group_ref` is a dumped field; undump keeps it (-1
                // before writing, a real group object number after writing).
                // Do not derive it from the reopened page.
            } else {
                let parsed = parse_image(&data, Some(entry.kind))?;
                apply_metadata(&mut entry, &parsed);
            }
            entries.push(entry);
            bytes.push(data);
        }
        Ok((
            ImageStore {
                table: ImageTable {
                    entries,
                    count: table.count,
                    last: table.last,
                },
                load_warnings,
            },
            bytes,
            loaded_sources,
        ))
    }

    pub fn capture_table(&self) -> ImageTable {
        self.table.clone()
    }

    pub fn take_load_warnings(&mut self) -> Vec<(Vec<u8>, Vec<u8>)> {
        std::mem::take(&mut self.load_warnings)
    }

    pub fn count(&self) -> i32 {
        self.table.count
    }

    pub fn last(&self) -> i32 {
        self.table.last
    }

    pub fn set_last(&mut self, object: i32) {
        self.table.last = object;
    }

    /// `incr(pdf_ximage_count)`: the source increments before reading and
    /// appends the entry at the same point; a failed read is fatal, so the
    /// count may only be advanced together with a real entry in this port.
    pub fn push(&mut self, entry: ImageEntry) -> usize {
        self.table.count += 1;
        self.table.entries.push(entry);
        self.table.entries.len() - 1
    }

    pub fn get(&self, index: usize) -> Option<&ImageEntry> {
        self.table.entries.get(index)
    }

    pub fn get_mut(&mut self, index: usize) -> Option<&mut ImageEntry> {
        self.table.entries.get_mut(index)
    }

    pub fn len(&self) -> usize {
        self.table.entries.len()
    }

    /// Explicit color spaces can refer to source PDF objects that are only
    /// written at a later shipout.
    pub(crate) fn has_explicit_color_space(&self) -> bool {
        self.table
            .entries
            .iter()
            .any(|image| image.colorspace_ref != 0)
    }

    /// First shared transparent page-group object recorded by a persisted
    /// alpha PNG.  `undumpimagemeta` restores image metadata but not the C
    /// `transparent_page_group` global; the object itself is in `obj_tab`.
    pub fn transparent_group(&self) -> Option<crate::pdf::PdfObjId> {
        self.table
            .entries
            .iter()
            .find(|entry| entry.group_ref > 0)
            .map(|entry| crate::pdf::PdfObjId(entry.group_ref as u32))
    }

    pub fn is_empty(&self) -> bool {
        self.table.entries.is_empty()
    }
}

/// `scale_image` warnings (`pdf_warning("ext1", ...)`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImageScaleWarning {
    TooLargeResolution,
    TooSmallResolution,
}

/// `scale_image(n)` (`pdftex.web:34470-34572`) for raster images.  Inputs are
/// the scanned `<rule spec>` words with `NULL_FLAG` meaning "running"; the
/// result is the source `obj_ximage_width/height/depth` triple.
pub fn scale_image(
    width: i32,
    height: i32,
    depth: i32,
    parsed: &ParsedImage,
    default_res: i32,
) -> Result<((i32, i32, i32), Vec<ImageScaleWarning>), ImageError> {
    let mut warnings = Vec::new();
    // `scale_image` swaps x/y for PDF pages rotated by 90/270; raster images
    // keep their natural dimensions.
    let (x, y) =
        if parsed.kind == PdfImageKind::Pdf && (parsed.rotate == 90 || parsed.rotate == 270) {
            (parsed.height, parsed.width)
        } else {
            (parsed.width, parsed.height)
        };
    let mut xr = parsed.x_res;
    let mut yr = parsed.y_res;
    if xr > 65535 || yr > 65535 {
        xr = 0;
        yr = 0;
        warnings.push(ImageScaleWarning::TooLargeResolution);
    }
    if x <= 0 || y <= 0 || xr < 0 || yr < 0 {
        return Err(ImageError::Corrupt("invalid image dimensions"));
    }
    if (xr != 0 || yr != 0) && ((x / 226 >= xr) || (y / 226 >= yr)) {
        xr = 0;
        yr = 0;
        warnings.push(ImageScaleWarning::TooSmallResolution);
    }
    let running = |v: i32| v == crate::nodes::NULL_FLAG;
    let mut w = 0i32;
    let mut h = 0i32;
    if parsed.kind == PdfImageKind::Pdf {
        // PDF pages carry their natural size in sp; no pixel resolution.
        w = x;
        h = y;
    } else if running(width) && running(height) {
        let mut xr = xr;
        let mut yr = yr;
        let default_res = default_res.clamp(0, 65535);
        if default_res > 0 && (xr == 0 || yr == 0) {
            xr = default_res;
            yr = default_res;
        }
        if xr > 0 && yr > 0 {
            w = crate::arith::ext_xn_over_d(473_628_672, x, 100 * xr);
            h = crate::arith::ext_xn_over_d(473_628_672, y, 100 * yr);
        } else {
            w = crate::arith::ext_xn_over_d(473_628_672, x, 7200);
            h = crate::arith::ext_xn_over_d(473_628_672, y, 7200);
        }
    }
    let (mut ow, mut oh, mut od) = (width, height, depth);
    if running(width) && running(height) && running(depth) {
        ow = w;
        oh = h;
        od = 0;
    } else if running(width) {
        if running(height) {
            ow = crate::arith::ext_xn_over_d(h, x, y);
            oh = h - od;
        } else if running(depth) {
            ow = crate::arith::ext_xn_over_d(oh, x, y);
            od = 0;
        } else {
            ow = crate::arith::ext_xn_over_d(oh + od, x, y);
        }
    } else if running(height) && running(depth) {
        oh = crate::arith::ext_xn_over_d(ow, y, x);
        od = 0;
    } else if running(height) {
        oh = crate::arith::ext_xn_over_d(ow, y, x) - od;
    } else if running(depth) {
        od = 0;
    }
    Ok(((ow, oh, od), warnings))
}

/// Outcome of reading a native image file.
#[derive(Clone, Debug)]
pub struct ParsedImage {
    pub kind: PdfImageKind,
    pub width: i32,
    pub height: i32,
    pub x_res: i32,
    pub y_res: i32,
    pub color: u8,
    pub pages: i32,
    /// Selected PDF page rotation (`0` for PNG/JPEG).
    pub rotate: i32,
    /// PDF page `orig_x`/`orig_y` in sp (`0` for PNG/JPEG).
    pub orig_x: i32,
    pub orig_y: i32,
    /// Selected PDF page has `/Group` (false for PNG/JPEG).
    pub has_page_group: bool,
    /// PDF page-box selector and selected page (for persistence).
    pub pdf: Option<PdfImageMeta>,
    /// PNG bit depth / JPEG bits per component (`imagecolordepth`).
    pub colordepth: i32,
    /// Explicit alpha channel (`png_get_color_type` 4/6); tRNS alone does not
    /// allocate the transparent page group in `read_png_info`.
    pub has_alpha_channel: bool,
    pub png: Option<PngInfo>,
    pub jpeg: Option<JpegInfo>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ImageError {
    NotFound,
    ReadingFailed,
    UnknownType,
    /// Source-recognised but intentionally not implemented in this slice.
    UnsupportedPdf,
    UnsupportedJbig2,
    Corrupt(&'static str),
    Unsupported(&'static str),
    /// A typed `read_pdf_info`/`write_epdf` error with source bytes.
    Import(Vec<u8>),
}

impl ImageError {
    pub fn message(&self) -> &'static str {
        match self {
            ImageError::NotFound => "cannot find image file",
            ImageError::ReadingFailed => "reading image file failed",
            ImageError::UnknownType => "unknown type of image",
            ImageError::UnsupportedPdf => "PDF page needs page selection metadata",
            ImageError::UnsupportedJbig2 => {
                "JBIG2 image inclusion is not implemented in this image-only slice"
            }
            ImageError::Corrupt(what) => what,
            ImageError::Unsupported(what) => what,
            ImageError::Import(_) => "PDF inclusion failed",
        }
    }

    pub fn message_bytes(&self) -> Vec<u8> {
        match self {
            ImageError::Import(bytes) => bytes.clone(),
            other => other.message().as_bytes().to_vec(),
        }
    }
}

fn import_image_error(error: crate::pdf::import::ImportError) -> ImageError {
    ImageError::Import(error.message())
}

fn apply_metadata(entry: &mut ImageEntry, parsed: &ParsedImage) {
    entry.width = parsed.width;
    entry.height = parsed.height;
    entry.x_res = parsed.x_res;
    entry.y_res = parsed.y_res;
    entry.color = parsed.color;
    entry.pages = parsed.pages;
}

/// Source `checktypebyheader`/`checktypebyextension` + `readimage`.
/// The expected kind is used by format load; a mismatching replacement file
/// is a typed failure rather than a silent reinterpretation.
pub fn parse_image(data: &[u8], expected: Option<PdfImageKind>) -> Result<ParsedImage, ImageError> {
    parse_image_inner(data, expected, expected)
}

/// Initial inclusion detects the header before consulting the suffix.
pub fn parse_initial_image(
    data: &[u8],
    fallback: Option<PdfImageKind>,
) -> Result<ParsedImage, ImageError> {
    parse_image_inner(data, None, fallback)
}

fn parse_image_inner(
    data: &[u8],
    expected: Option<PdfImageKind>,
    fallback: Option<PdfImageKind>,
) -> Result<ParsedImage, ImageError> {
    if data.len() < 8 {
        return Err(ImageError::ReadingFailed);
    }
    let mut kind = None;
    if data.starts_with(b"\xFF\xD8") {
        kind = Some(PdfImageKind::Jpeg);
    } else if data.starts_with(b"\x89PNG\r\n\x1A\n") {
        kind = Some(PdfImageKind::Png);
    } else if data.starts_with(b"\x97\x4A\x42\x32\x0D\x0A\x1A\x0A") {
        return Err(ImageError::UnsupportedJbig2);
    } else if data.starts_with(b"%PDF-1.") {
        return Err(ImageError::UnsupportedPdf);
    }
    let kind = match kind {
        Some(kind) => {
            if let Some(expected) = expected {
                if expected != kind {
                    return Err(ImageError::Corrupt("image type changed in the image file"));
                }
            }
            kind
        }
        // `checktypebyextension` runs only when the header matched nothing.
        None => fallback.ok_or(ImageError::UnknownType)?,
    };
    match kind {
        PdfImageKind::Png => parse_png(data),
        PdfImageKind::Jpeg => parse_jpeg(data),
        PdfImageKind::Pdf => Err(ImageError::UnsupportedPdf),
    }
}

// ---------------------------------------------------------------------------
// JPEG (`writejpg.c`)
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct JpegInfo {
    pub width: u16,
    pub height: u16,
    pub bits_per_component: u8,
    /// 1 gray, 3 RGB/YCbCr, 4 CMYK.
    pub color_space: u8,
    pub length: usize,
    pub progressive: bool,
}

fn be16(data: &[u8], pos: usize) -> Option<u16> {
    Some(u16::from_be_bytes([*data.get(pos)?, *data.get(pos + 1)?]))
}

fn be32(data: &[u8], pos: usize) -> Option<u32> {
    Some(u32::from_be_bytes([
        *data.get(pos)?,
        *data.get(pos + 1)?,
        *data.get(pos + 2)?,
        *data.get(pos + 3)?,
    ]))
}

fn parse_jpeg(data: &[u8]) -> Result<ParsedImage, ImageError> {
    if data.len() < 2 || data[0] != 0xFF || data[1] != 0xD8 {
        return Err(ImageError::Corrupt(
            "reading JPEG image failed (no JPEG header found)",
        ));
    }
    let mut x_res = 0;
    let mut y_res = 0;
    let mut pos = 2usize;
    let marker = be16(data, pos).ok_or(ImageError::ReadingFailed)?;
    pos += 2;
    if marker == 0xFFE0 {
        // JFIF.  The length and identifier are read exactly like read_jpg_info.
        let _length = be16(data, pos).ok_or(ImageError::ReadingFailed)?;
        pos += 2;
        let id = data.get(pos..pos + 5).ok_or(ImageError::ReadingFailed)?;
        if id == b"JFIF\0" {
            pos += 5;
            pos += 2; // version
            let units = *data.get(pos).ok_or(ImageError::ReadingFailed)?;
            pos += 1;
            let x = be16(data, pos).ok_or(ImageError::ReadingFailed)? as i32;
            pos += 2;
            let y = be16(data, pos).ok_or(ImageError::ReadingFailed)? as i32;
            match units {
                1 => {
                    x_res = x;
                    y_res = y;
                }
                2 => {
                    x_res = (x * 254) / 100;
                    y_res = (y * 254) / 100;
                }
                _ => {
                    x_res = 0;
                    y_res = 0;
                }
            }
            if x_res == 0 && y_res != 0 {
                x_res = y_res;
            }
            if y_res == 0 && x_res != 0 {
                y_res = x_res;
            }
        }
    } else if marker == 0xFFE1 {
        // Exif APP1.  read_APP1_Exif parses only the resolution tags.
        let length = be16(data, pos).ok_or(ImageError::ReadingFailed)? as usize;
        pos += 2;
        if length > 5 {
            let sig = data.get(pos..pos + 5).ok_or(ImageError::ReadingFailed)?;
            if sig == b"Exif\0" {
                // read_APP1_Exif initialises 72x72 and only changes the
                // resolution when the corresponding rational tag is present;
                // it returns (xres*res_unit, yres*res_unit) as ints.
                let (x, y) = exif_resolution_ints(&data[pos + 5..], length - 7);
                x_res = x;
                y_res = y;
            }
        }
    }

    // Scan markers for the first supported SOF.  This mirrors read_jpg_info's
    // loop and its source diagnostics.
    let mut scan = 0usize;
    loop {
        if scan + 1 >= data.len() {
            return Err(ImageError::Corrupt(
                "reading JPEG image failed (premature file end)",
            ));
        }
        if data[scan] != 0xFF {
            return Err(ImageError::Corrupt(
                "reading JPEG image failed (no marker found)",
            ));
        }
        let code = data[scan + 1];
        scan += 2;
        match code {
            0xC5 | 0xC6 | 0xC7 | 0xC9 | 0xCA | 0xCB | 0xCD | 0xCE | 0xCF => {
                return Err(ImageError::Unsupported("unsupported type of compression"));
            }
            0xC0 | 0xC1 | 0xC2 | 0xC3 => {
                let length = be16(data, scan).ok_or(ImageError::ReadingFailed)? as usize;
                if length < 2 {
                    return Err(ImageError::Corrupt("reading JPEG image failed"));
                }
                let body = scan + 2;
                let bits = *data.get(body).ok_or(ImageError::ReadingFailed)?;
                let height = be16(data, body + 1).ok_or(ImageError::ReadingFailed)?;
                let width = be16(data, body + 3).ok_or(ImageError::ReadingFailed)?;
                let components = *data.get(body + 5).ok_or(ImageError::ReadingFailed)?;
                let color = match components {
                    1 => IMAGE_COLOR_B,
                    3 | 4 => IMAGE_COLOR_C,
                    other => {
                        return Err(ImageError::Unsupported(match other {
                            0 => "Unsupported color space 0",
                            2 => "Unsupported color space 2",
                            _ => "Unsupported color space",
                        }));
                    }
                };
                return Ok(ParsedImage {
                    kind: PdfImageKind::Jpeg,
                    width: width as i32,
                    height: height as i32,
                    x_res,
                    y_res,
                    color,
                    pages: 1,
                    rotate: 0,
                    orig_x: 0,
                    orig_y: 0,
                    has_page_group: false,
                    pdf: None,
                    colordepth: bits as i32,
                    has_alpha_channel: false,
                    png: None,
                    jpeg: Some(JpegInfo {
                        width,
                        height,
                        bits_per_component: bits,
                        color_space: components,
                        length: data.len(),
                        progressive: code == 0xC2,
                    }),
                });
            }
            0xD8 | 0xD9 | 0x01 | 0xD0..=0xD7 => {}
            _ => {
                let length = be16(data, scan).ok_or(ImageError::ReadingFailed)? as usize;
                if length < 2 || scan + length > data.len() {
                    return Err(ImageError::Corrupt(
                        "reading JPEG image failed (premature file end)",
                    ));
                }
                scan += length;
            }
        }
    }
}

/// C `read_APP1_Exif` returns integer resolutions after applying the unit.
/// The source parser initialises x/y to 72 and unit to 1 and only overwrites
/// a value when its rational tag is seen.
fn exif_resolution_ints(data: &[u8], length: usize) -> (i32, i32) {
    let mut xres = 72.0f64;
    let mut yres = 72.0f64;
    let mut res_unit = 1.0f64;
    let end = length.min(data.len());
    let mut p = 0usize;
    while p < end && data[p] == 0 {
        p += 1;
    }
    if p + 8 > end {
        return (0, 0);
    }
    let big = match (data[p], data[p + 1]) {
        (b'M', b'M') => true,
        (b'I', b'I') => false,
        _ => return (0, 0),
    };
    let tiff = p;
    // `II`/`MM` byte-order mark, then the TIFF magic.
    p += 2;
    let read = |p: &mut usize, n: usize, big: bool| -> Option<u32> {
        if *p + n > end {
            return None;
        }
        let bytes = &data[*p..*p + n];
        *p += n;
        let mut v: u32 = 0;
        if big {
            for &b in bytes {
                v = (v << 8) | b as u32;
            }
        } else {
            for &b in bytes.iter().rev() {
                v = (v << 8) | b as u32;
            }
        }
        Some(v)
    };
    let Some(magic) = read(&mut p, 2, big) else {
        return (0, 0);
    };
    if magic != 42 {
        return (0, 0);
    }
    let Some(offset) = read(&mut p, 4, big) else {
        return (0, 0);
    };
    p = tiff + offset as usize;
    let Some(fields) = read(&mut p, 2, big) else {
        return (0, 0);
    };
    for _ in 0..fields {
        if p + 12 > end {
            break;
        }
        let tag = read(&mut p, 2, big).unwrap_or(0);
        let kind = read(&mut p, 2, big).unwrap_or(0);
        let _count = read(&mut p, 4, big).unwrap_or(0);
        let mut value = 0u32;
        let mut num = 0u32;
        let mut den = 0u32;
        match kind {
            1 | 7 => {
                value = read(&mut p, 1, big).unwrap_or(0);
                p += 3;
            }
            3 => {
                value = read(&mut p, 2, big).unwrap_or(0);
                p += 2;
            }
            4 | 9 => value = read(&mut p, 4, big).unwrap_or(0),
            5 | 10 => {
                let off = read(&mut p, 4, big).unwrap_or(0) as usize;
                let mut rp = tiff + off;
                num = read(&mut rp, 4, big).unwrap_or(0);
                den = read(&mut rp, 4, big).unwrap_or(0);
            }
            _ => p += 4,
        }
        match tag {
            282 => {
                if den != 0 {
                    xres = num as f64 / den as f64;
                }
            }
            283 => {
                if den != 0 {
                    yres = num as f64 / den as f64;
                }
            }
            296 => match value {
                2 => res_unit = 1.0,
                3 => res_unit = 2.54,
                _ => {}
            },
            _ => {}
        }
    }
    ((xres * res_unit) as i32, (yres * res_unit) as i32)
}

// ---------------------------------------------------------------------------
// PNG (`writepng.c`)
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PngInfo {
    pub width: u32,
    pub height: u32,
    pub bit_depth: u8,
    pub color_type: u8,
    pub interlace: u8,
    pub palette: Vec<[u8; 3]>,
    pub trns: Option<Vec<u8>>,
    pub idat: Vec<u8>,
    pub has_gama: bool,
    pub gamma_fixed: u32,
    /// cHRM/iCCP/sBIT/sRGB/bKGD/hIST/sPLT presence (copy blockers).
    pub forbidden_chunks: bool,
    pub has_phys: bool,
    pub phys_unit: u8,
    pub x_pixels_per_meter: u32,
    pub y_pixels_per_meter: u32,
}

fn png_error(what: &'static str) -> ImageError {
    ImageError::Corrupt(what)
}

fn parse_png(data: &[u8]) -> Result<ParsedImage, ImageError> {
    if !data.starts_with(b"\x89PNG\r\n\x1A\n") {
        return Err(png_error("libpng: internal error"));
    }
    let mut info = PngInfo {
        width: 0,
        height: 0,
        bit_depth: 0,
        color_type: 0,
        interlace: 0,
        palette: Vec::new(),
        trns: None,
        idat: Vec::new(),
        has_gama: false,
        gamma_fixed: 0,
        forbidden_chunks: false,
        has_phys: false,
        phys_unit: 0,
        x_pixels_per_meter: 0,
        y_pixels_per_meter: 0,
    };
    let mut pos = 8usize;
    let mut seen_ihdr = false;
    let mut idat_state = 0u8; // 0 before, 1 inside contiguous IDAT, 2 after
    while pos + 8 <= data.len() {
        let len = be32(data, pos).ok_or(png_error("libpng: internal error"))? as usize;
        let kind = &data[pos + 4..pos + 8];
        pos += 8;
        if pos + len + 4 > data.len() {
            return Err(png_error("libpng: internal error"));
        }
        let body = &data[pos..pos + len];
        let stored_crc = be32(data, pos + len).ok_or(png_error("libpng: internal error"))?;
        // libpng treats a bad CRC on a critical chunk as fatal but only warns
        // for ancillary chunks (critical chunk type bytes are uppercase).
        if kind[0].is_ascii_uppercase() {
            let mut crc = flate2::Crc::new();
            crc.update(kind);
            crc.update(body);
            if crc.sum() != stored_crc {
                return Err(png_error("libpng: internal error"));
            }
        }
        match kind {
            b"IHDR" => {
                if seen_ihdr || len != 13 {
                    return Err(png_error("libpng: internal error"));
                }
                seen_ihdr = true;
                info.width = be32(body, 0).ok_or(png_error("libpng: internal error"))?;
                info.height = be32(body, 4).ok_or(png_error("libpng: internal error"))?;
                info.bit_depth = body[8];
                info.color_type = body[9];
                if body[10] != 0 || body[11] != 0 {
                    return Err(png_error("libpng: internal error"));
                }
                info.interlace = body[12];
                if info.interlace > 1 {
                    return Err(png_error("libpng: internal error"));
                }
            }
            b"PLTE" => {
                if len % 3 != 0 {
                    return Err(png_error("libpng: internal error"));
                }
                info.palette = body.chunks_exact(3).map(|c| [c[0], c[1], c[2]]).collect();
            }
            b"tRNS" => info.trns = Some(body.to_vec()),
            b"pHYs" => {
                if len >= 9 {
                    info.has_phys = true;
                    info.x_pixels_per_meter =
                        be32(body, 0).ok_or(png_error("libpng: internal error"))?;
                    info.y_pixels_per_meter =
                        be32(body, 4).ok_or(png_error("libpng: internal error"))?;
                    info.phys_unit = body[8];
                }
            }
            b"gAMA" => {
                if len >= 4 {
                    info.has_gama = true;
                    info.gamma_fixed = be32(body, 0).ok_or(png_error("libpng: internal error"))?;
                }
            }
            b"IDAT" => {
                if idat_state == 2 {
                    return Err(png_error("writepng: IDAT chunk sequence broken"));
                }
                idat_state = 1;
                info.idat.extend_from_slice(body);
            }
            b"cHRM" | b"iCCP" | b"sBIT" | b"sRGB" | b"bKGD" | b"hIST" | b"sPLT" => {
                info.forbidden_chunks = true;
            }
            b"IEND" => break,
            _ => {}
        }
        pos += len + 4;
    }
    if !seen_ihdr || info.width == 0 || info.height == 0 || info.idat.is_empty() {
        return Err(png_error("libpng: internal error"));
    }
    let (channels, has_alpha) = match info.color_type {
        0 => (1, false),
        2 => (3, false),
        3 => (1, false),
        4 => (2, true),
        6 => (4, true),
        _ => return Err(png_error("libpng: internal error")),
    };
    let valid_depth = match info.color_type {
        0 => matches!(info.bit_depth, 1 | 2 | 4 | 8 | 16),
        3 => matches!(info.bit_depth, 1 | 2 | 4 | 8),
        2 | 4 | 6 => matches!(info.bit_depth, 8 | 16),
        _ => false,
    };
    if !valid_depth {
        return Err(png_error("libpng: internal error"));
    }
    if info.color_type == 3 && info.palette.is_empty() {
        return Err(png_error("libpng: internal error"));
    }
    let color = match info.color_type {
        3 => IMAGE_COLOR_C | IMAGE_COLOR_I,
        0 | 4 => IMAGE_COLOR_B,
        2 | 6 => IMAGE_COLOR_C,
        _ => unreachable!(),
    };
    let _ = channels;
    // libpng's `png_get_x_pixels_per_meter` only reports values when the
    // pHYs unit is metres; unit 0 (unknown) yields zero.
    let x_res = if info.has_phys && info.phys_unit == 1 {
        png_resolution(info.x_pixels_per_meter)
    } else {
        0
    };
    let y_res = if info.has_phys && info.phys_unit == 1 {
        png_resolution(info.y_pixels_per_meter)
    } else {
        0
    };
    let width = info.width as i32;
    let height = info.height as i32;
    let colordepth = info.bit_depth as i32;
    Ok(ParsedImage {
        kind: PdfImageKind::Png,
        width,
        height,
        x_res,
        y_res,
        color,
        pages: 1,
        rotate: 0,
        orig_x: 0,
        orig_y: 0,
        has_page_group: false,
        pdf: None,
        colordepth,
        has_alpha_channel: has_alpha,
        png: Some(info),
        jpeg: None,
    })
}

/// `round(0.0254 * pixels_per_meter)` (read_png_info).
fn png_resolution(ppm: u32) -> i32 {
    ((ppm as u64 * 254 + 5000) / 10000) as i32
}

/// Fully decoded PNG samples.  Palette pixels carry their index; all other
/// types carry interleaved channel samples at the source bit depth.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PngSamples {
    pub width: u32,
    pub height: u32,
    pub bit_depth: u8,
    pub color_type: u8,
    pub channels: usize,
    pub samples: Vec<u16>,
}

impl PngSamples {
    pub fn pixel(&self, x: u32, y: u32) -> &[u16] {
        let index = ((y as usize) * self.width as usize + x as usize) * self.channels;
        &self.samples[index..index + self.channels]
    }
}

const ADAM7: [(usize, usize, usize, usize); 7] = [
    (0, 0, 8, 8),
    (4, 0, 8, 8),
    (0, 4, 4, 8),
    (2, 0, 4, 4),
    (0, 2, 2, 4),
    (1, 0, 2, 2),
    (0, 1, 1, 2),
];

fn try_grow_capped(vec: &mut Vec<u8>, needed: usize, max_total: usize) -> Result<(), ImageError> {
    if vec.capacity() - vec.len() >= needed {
        return Ok(());
    }
    let min_total = vec
        .len()
        .checked_add(needed)
        .ok_or(png_error("libpng: internal error"))?;
    let next_cap = if vec.capacity() == 0 {
        65_536
    } else {
        vec.capacity().saturating_mul(2)
    };
    let target = next_cap.max(min_total).min(max_total.max(min_total));
    let additional = target - vec.len();
    if vec.try_reserve_exact(additional).is_ok() {
        return Ok(());
    }
    vec.try_reserve_exact(needed)
        .map_err(|_| png_error("libpng: internal error"))
}

struct ZlibStream<'a> {
    inflate: zlib_rs::Inflate,
    input: &'a [u8],
    finished: bool,
}

impl<'a> ZlibStream<'a> {
    fn new(input: &'a [u8]) -> Self {
        Self {
            inflate: zlib_rs::Inflate::new(true, 15),
            input,
            finished: false,
        }
    }

    fn read_exact(&mut self, dst: &mut [u8]) -> Result<(), ImageError> {
        let mut filled = 0;
        while filled < dst.len() {
            if self.finished {
                return Err(png_error("libpng: internal error"));
            }
            let prev_in = self.inflate.total_in();
            let prev_out = self.inflate.total_out();
            let status = self
                .inflate
                .decompress(
                    self.input,
                    &mut dst[filled..],
                    zlib_rs::InflateFlush::NoFlush,
                )
                .map_err(|_| png_error("libpng: internal error"))?;
            let consumed = (self.inflate.total_in() - prev_in) as usize;
            let written = (self.inflate.total_out() - prev_out) as usize;
            self.input = &self.input[consumed..];
            filled += written;
            match status {
                zlib_rs::Status::StreamEnd => {
                    self.finished = true;
                    if filled < dst.len() {
                        return Err(png_error("libpng: internal error"));
                    }
                }
                zlib_rs::Status::Ok | zlib_rs::Status::BufError => {
                    if consumed == 0 && written == 0 {
                        return Err(png_error("libpng: internal error"));
                    }
                }
            }
        }
        Ok(())
    }

    /// Inflate exactly `target` bytes into `dst`, growing fallibly in bounded
    /// chunks so a malformed huge header paired with a truncated IDAT fails
    /// before reserving `target` bytes.
    fn read_exact_growing(&mut self, dst: &mut Vec<u8>, target: usize) -> Result<(), ImageError> {
        const STEP: usize = 65_536;
        dst.clear();
        let mut filled = 0usize;
        while filled < target {
            let chunk = (target - filled).min(STEP);
            try_grow_capped(dst, chunk, target)?;
            dst.resize(filled + chunk, 0);
            self.read_exact(&mut dst[filled..filled + chunk])?;
            filled += chunk;
        }
        Ok(())
    }

    /// Drain any remaining bytes and verify the zlib Adler-32 trailer (`StreamEnd`).
    fn finish(mut self) -> Result<(), ImageError> {
        if self.finished {
            return Ok(());
        }
        let mut scratch = [0u8; 4096];
        loop {
            let prev_in = self.inflate.total_in();
            let prev_out = self.inflate.total_out();
            let status = self
                .inflate
                .decompress(self.input, &mut scratch, zlib_rs::InflateFlush::NoFlush)
                .map_err(|_| png_error("libpng: internal error"))?;
            let consumed = (self.inflate.total_in() - prev_in) as usize;
            let written = (self.inflate.total_out() - prev_out) as usize;
            self.input = &self.input[consumed..];
            match status {
                zlib_rs::Status::StreamEnd => return Ok(()),
                zlib_rs::Status::Ok | zlib_rs::Status::BufError => {
                    if consumed == 0 && written == 0 {
                        return Err(png_error("libpng: internal error"));
                    }
                }
            }
        }
    }
}

pub fn decode_png(info: &PngInfo) -> Result<PngSamples, ImageError> {
    let mut zlib = flate2::read::ZlibDecoder::new(info.idat.as_slice());
    let mut raw = Vec::new();
    use std::io::Read;
    zlib.read_to_end(&mut raw)
        .map_err(|_| png_error("libpng: internal error"))?;
    let channels = match info.color_type {
        0 | 3 => 1,
        2 => 3,
        4 => 2,
        6 => 4,
        _ => return Err(png_error("libpng: internal error")),
    };
    let mut samples = vec![0u16; info.width as usize * info.height as usize * channels];
    let passes: &[(usize, usize, usize, usize)] = if info.interlace == 0 {
        &[(0, 0, 1, 1)]
    } else {
        &ADAM7
    };
    let mut pos = 0usize;
    for &(x0, y0, dx, dy) in passes {
        let pass_w = if info.width as usize > x0 {
            (info.width as usize - x0 + dx - 1) / dx
        } else {
            0
        };
        let pass_h = if info.height as usize > y0 {
            (info.height as usize - y0 + dy - 1) / dy
        } else {
            0
        };
        if pass_w == 0 || pass_h == 0 {
            continue;
        }
        let bits_per_pixel = channels * info.bit_depth as usize;
        let row_bytes = (pass_w * bits_per_pixel + 7) / 8;
        let bpp = ((bits_per_pixel + 7) / 8).max(1);
        let mut prev = vec![0u8; row_bytes];
        for py in 0..pass_h {
            let filter = *raw.get(pos).ok_or(png_error("libpng: internal error"))?;
            pos += 1;
            let mut row = raw
                .get(pos..pos + row_bytes)
                .ok_or(png_error("libpng: internal error"))?
                .to_vec();
            pos += row_bytes;
            unfilter_row(filter, &mut row, &prev, bpp)?;
            for px in 0..pass_w {
                let x = x0 + px * dx;
                let y = y0 + py * dy;
                let dst = (y * info.width as usize + x) * channels;
                for c in 0..channels {
                    samples[dst + c] = sample_at(&row, px, c, channels, info.bit_depth)?;
                }
            }
            prev = row;
        }
    }
    Ok(PngSamples {
        width: info.width,
        height: info.height,
        bit_depth: info.bit_depth,
        color_type: info.color_type,
        channels,
        samples,
    })
}

fn sample_at(
    row: &[u8],
    x: usize,
    channel: usize,
    channels: usize,
    bit_depth: u8,
) -> Result<u16, ImageError> {
    match bit_depth {
        16 => {
            let i = (x * channels + channel) * 2;
            let hi = *row.get(i).ok_or(png_error("libpng: internal error"))?;
            let lo = *row.get(i + 1).ok_or(png_error("libpng: internal error"))?;
            Ok(u16::from_be_bytes([hi, lo]))
        }
        8 => Ok(*row
            .get(x * channels + channel)
            .ok_or(png_error("libpng: internal error"))? as u16),
        depth => {
            if channel != 0 {
                return Ok(0);
            }
            let bit = x * depth as usize;
            let byte = *row
                .get(bit / 8)
                .ok_or(png_error("libpng: internal error"))?;
            let shift = 8 - depth as usize - (bit % 8);
            Ok((byte >> shift) as u16 & ((1u16 << depth) - 1))
        }
    }
}

fn unfilter_row(filter: u8, row: &mut [u8], prev: &[u8], bpp: usize) -> Result<(), ImageError> {
    match filter {
        0 => {}
        1 => {
            for i in bpp..row.len() {
                row[i] = row[i].wrapping_add(row[i - bpp]);
            }
        }
        2 => {
            for i in 0..row.len() {
                row[i] = row[i].wrapping_add(prev[i]);
            }
        }
        3 => {
            for i in 0..row.len() {
                let left = if i >= bpp { row[i - bpp] as u16 } else { 0 };
                let up = prev[i] as u16;
                row[i] = row[i].wrapping_add(((left + up) / 2) as u8);
            }
        }
        4 => {
            for i in 0..row.len() {
                let left = if i >= bpp { row[i - bpp] } else { 0 };
                let up = prev[i];
                let up_left = if i >= bpp { prev[i - bpp] } else { 0 };
                row[i] = row[i].wrapping_add(paeth(left, up, up_left));
            }
        }
        _ => return Err(png_error("libpng: internal error")),
    }
    Ok(())
}

/// Branchless Paeth predictor (`i16` range `-510..=765` never overflows).
/// Proven identical to the PNG spec `|b - c|, |a - c|, |a + b - 2c|` tie-breaking
/// order `a -> b -> c` across all 16,777,216 `(a, b, c)` byte triples.
#[inline(always)]
fn paeth_i16(a: i16, b: i16, c: i16) -> u8 {
    let thresh = c * 3 - (a + b);
    let lo = a.min(b);
    let hi = a.max(b);
    let t0 = if hi <= thresh { lo } else { c };
    (if thresh <= lo { hi } else { t0 }) as u8
}

#[inline(always)]
fn paeth(a: u8, b: u8, c: u8) -> u8 {
    paeth_i16(a as i16, b as i16, c as i16)
}

#[inline(always)]
fn avg_u8(a: u8, b: u8) -> u8 {
    (a & b) + ((a ^ b) >> 1)
}

fn unfilter_first_row_8bit(filter: u8, row: &mut [u8], bpp: usize) -> Result<(), ImageError> {
    match filter {
        0 | 2 => {}
        // With an all-zero previous row, paeth(a, 0, 0) == a, so Paeth reduces to Sub.
        1 | 4 => match bpp {
            4 => {
                if row.len() >= 4 {
                    let mut p = [row[0], row[1], row[2], row[3]];
                    for px in row[4..].chunks_exact_mut(4) {
                        for k in 0..4 {
                            p[k] = px[k].wrapping_add(p[k]);
                        }
                        px.copy_from_slice(&p);
                    }
                }
            }
            3 => {
                if row.len() >= 3 {
                    let mut p = [row[0], row[1], row[2]];
                    for px in row[3..].chunks_exact_mut(3) {
                        for k in 0..3 {
                            p[k] = px[k].wrapping_add(p[k]);
                        }
                        px.copy_from_slice(&p);
                    }
                }
            }
            _ => {
                for i in bpp..row.len() {
                    row[i] = row[i].wrapping_add(row[i - bpp]);
                }
            }
        },
        3 => {
            for i in bpp..row.len() {
                row[i] = row[i].wrapping_add(row[i - bpp] >> 1);
            }
        }
        _ => return Err(png_error("libpng: internal error")),
    }
    Ok(())
}

fn unfilter_row_8bit(
    filter: u8,
    row: &mut [u8],
    prev: &[u8],
    bpp: usize,
) -> Result<(), ImageError> {
    match filter {
        0 => {}
        1 => match bpp {
            4 => {
                if row.len() >= 4 {
                    let mut p = [row[0], row[1], row[2], row[3]];
                    for px in row[4..].chunks_exact_mut(4) {
                        for k in 0..4 {
                            p[k] = px[k].wrapping_add(p[k]);
                        }
                        px.copy_from_slice(&p);
                    }
                }
            }
            3 => {
                if row.len() >= 3 {
                    let mut p = [row[0], row[1], row[2]];
                    for px in row[3..].chunks_exact_mut(3) {
                        for k in 0..3 {
                            p[k] = px[k].wrapping_add(p[k]);
                        }
                        px.copy_from_slice(&p);
                    }
                }
            }
            _ => {
                for i in bpp..row.len() {
                    row[i] = row[i].wrapping_add(row[i - bpp]);
                }
            }
        },
        2 => {
            for (r, &p) in row.iter_mut().zip(prev.iter()) {
                *r = r.wrapping_add(p);
            }
        }
        3 => match bpp {
            4 => {
                if row.len() >= 4 && prev.len() >= row.len() {
                    let mut p = [
                        row[0].wrapping_add(prev[0] >> 1),
                        row[1].wrapping_add(prev[1] >> 1),
                        row[2].wrapping_add(prev[2] >> 1),
                        row[3].wrapping_add(prev[3] >> 1),
                    ];
                    row[..4].copy_from_slice(&p);
                    for (px, up) in row[4..].chunks_exact_mut(4).zip(prev[4..].chunks_exact(4)) {
                        for k in 0..4 {
                            p[k] = px[k].wrapping_add(avg_u8(p[k], up[k]));
                        }
                        px.copy_from_slice(&p);
                    }
                }
            }
            3 => {
                if row.len() >= 3 && prev.len() >= row.len() {
                    let mut p = [
                        row[0].wrapping_add(prev[0] >> 1),
                        row[1].wrapping_add(prev[1] >> 1),
                        row[2].wrapping_add(prev[2] >> 1),
                    ];
                    row[..3].copy_from_slice(&p);
                    for (px, up) in row[3..].chunks_exact_mut(3).zip(prev[3..].chunks_exact(3)) {
                        for k in 0..3 {
                            p[k] = px[k].wrapping_add(avg_u8(p[k], up[k]));
                        }
                        px.copy_from_slice(&p);
                    }
                }
            }
            _ => {
                for i in 0..bpp.min(row.len()) {
                    row[i] = row[i].wrapping_add(prev[i] >> 1);
                }
                for i in bpp..row.len() {
                    row[i] = row[i].wrapping_add(avg_u8(row[i - bpp], prev[i]));
                }
            }
        },
        4 => match bpp {
            4 => {
                if row.len() >= 4 && prev.len() >= row.len() {
                    let mut a = [
                        row[0].wrapping_add(prev[0]),
                        row[1].wrapping_add(prev[1]),
                        row[2].wrapping_add(prev[2]),
                        row[3].wrapping_add(prev[3]),
                    ];
                    row[..4].copy_from_slice(&a);
                    let mut c = [prev[0], prev[1], prev[2], prev[3]];
                    for (px, up) in row[4..].chunks_exact_mut(4).zip(prev[4..].chunks_exact(4)) {
                        let b = [up[0], up[1], up[2], up[3]];
                        let mut next = [0u8; 4];
                        for k in 0..4 {
                            next[k] = px[k]
                                .wrapping_add(paeth_i16(a[k] as i16, b[k] as i16, c[k] as i16));
                        }
                        px.copy_from_slice(&next);
                        a = next;
                        c = b;
                    }
                }
            }
            3 => {
                if row.len() >= 3 && prev.len() >= row.len() {
                    let mut a = [
                        row[0].wrapping_add(prev[0]),
                        row[1].wrapping_add(prev[1]),
                        row[2].wrapping_add(prev[2]),
                        0,
                    ];
                    row[..3].copy_from_slice(&a[..3]);
                    let mut c = [prev[0], prev[1], prev[2], 0];
                    for (px, up) in row[3..].chunks_exact_mut(3).zip(prev[3..].chunks_exact(3)) {
                        let b = [up[0], up[1], up[2], 0];
                        let s = [px[0], px[1], px[2], 0];
                        let mut next = [0u8; 4];
                        for k in 0..4 {
                            next[k] = s[k]
                                .wrapping_add(paeth_i16(a[k] as i16, b[k] as i16, c[k] as i16));
                        }
                        px.copy_from_slice(&next[..3]);
                        a = next;
                        c = b;
                    }
                }
            }
            _ => {
                for i in 0..bpp.min(row.len()) {
                    row[i] = row[i].wrapping_add(prev[i]);
                }
                for i in bpp..row.len() {
                    row[i] = row[i].wrapping_add(paeth(row[i - bpp], prev[i], prev[i - bpp]));
                }
            }
        },
        _ => return Err(png_error("libpng: internal error")),
    }
    Ok(())
}

#[inline]
fn split_rgba_row(row: &[u8], dst_rgb: &mut [u8], dst_a: &mut [u8]) {
    let mut src = row.chunks_exact(16);
    let mut rgb = dst_rgb.chunks_exact_mut(12);
    let mut alpha = dst_a.chunks_exact_mut(4);
    for ((s, d), m) in (&mut src).zip(&mut rgb).zip(&mut alpha) {
        d[0] = s[0];
        d[1] = s[1];
        d[2] = s[2];
        d[3] = s[4];
        d[4] = s[5];
        d[5] = s[6];
        d[6] = s[8];
        d[7] = s[9];
        d[8] = s[10];
        d[9] = s[12];
        d[10] = s[13];
        d[11] = s[14];
        m[0] = s[3];
        m[1] = s[7];
        m[2] = s[11];
        m[3] = s[15];
    }
    for ((s, d), m) in src
        .remainder()
        .chunks_exact(4)
        .zip(rgb.into_remainder().chunks_exact_mut(3))
        .zip(alpha.into_remainder().iter_mut())
    {
        d[0] = s[0];
        d[1] = s[1];
        d[2] = s[2];
        *m = s[3];
    }
}

#[inline]
fn split_rgba_rgb_only(row: &[u8], dst_rgb: &mut [u8]) {
    let mut src = row.chunks_exact(16);
    let mut rgb = dst_rgb.chunks_exact_mut(12);
    for (s, d) in (&mut src).zip(&mut rgb) {
        d[0] = s[0];
        d[1] = s[1];
        d[2] = s[2];
        d[3] = s[4];
        d[4] = s[5];
        d[5] = s[6];
        d[6] = s[8];
        d[7] = s[9];
        d[8] = s[10];
        d[9] = s[12];
        d[10] = s[13];
        d[11] = s[14];
    }
    for (s, d) in src
        .remainder()
        .chunks_exact(4)
        .zip(rgb.into_remainder().chunks_exact_mut(3))
    {
        d[0] = s[0];
        d[1] = s[1];
        d[2] = s[2];
    }
}

#[inline]
fn split_ga_row(row: &[u8], dst_g: &mut [u8], dst_a: &mut [u8]) {
    let mut src = row.chunks_exact(8);
    let mut gray = dst_g.chunks_exact_mut(4);
    let mut alpha = dst_a.chunks_exact_mut(4);
    for ((s, g), m) in (&mut src).zip(&mut gray).zip(&mut alpha) {
        g[0] = s[0];
        g[1] = s[2];
        g[2] = s[4];
        g[3] = s[6];
        m[0] = s[1];
        m[1] = s[3];
        m[2] = s[5];
        m[3] = s[7];
    }
    for ((s, g), m) in src
        .remainder()
        .chunks_exact(2)
        .zip(gray.into_remainder().iter_mut())
        .zip(alpha.into_remainder().iter_mut())
    {
        *g = s[0];
        *m = s[1];
    }
}

#[inline]
fn split_ga_gray_only(row: &[u8], dst_g: &mut [u8]) {
    let mut src = row.chunks_exact(8);
    let mut gray = dst_g.chunks_exact_mut(4);
    for (s, g) in (&mut src).zip(&mut gray) {
        g[0] = s[0];
        g[1] = s[2];
        g[2] = s[4];
        g[3] = s[6];
    }
    for (s, g) in src
        .remainder()
        .chunks_exact(2)
        .zip(gray.into_remainder().iter_mut())
    {
        *g = s[0];
    }
}

#[inline]
fn append_rgba_row(row: &[u8], data: &mut Vec<u8>, smask: &mut Vec<u8>) {
    let mut rgb_buf = [0u8; 256 * 3];
    let mut a_buf = [0u8; 256];
    let mut chunks = row.chunks_exact(256 * 4);
    for chunk in &mut chunks {
        split_rgba_row(chunk, &mut rgb_buf, &mut a_buf);
        data.extend_from_slice(&rgb_buf);
        smask.extend_from_slice(&a_buf);
    }
    let rem = chunks.remainder();
    if !rem.is_empty() {
        let rem_px = rem.len() / 4;
        split_rgba_row(rem, &mut rgb_buf[..rem_px * 3], &mut a_buf[..rem_px]);
        data.extend_from_slice(&rgb_buf[..rem_px * 3]);
        smask.extend_from_slice(&a_buf[..rem_px]);
    }
}

#[inline]
fn append_rgba_rgb_only(row: &[u8], data: &mut Vec<u8>) {
    let mut rgb_buf = [0u8; 256 * 3];
    let mut chunks = row.chunks_exact(256 * 4);
    for chunk in &mut chunks {
        split_rgba_rgb_only(chunk, &mut rgb_buf);
        data.extend_from_slice(&rgb_buf);
    }
    let rem = chunks.remainder();
    if !rem.is_empty() {
        let rem_px = rem.len() / 4;
        split_rgba_rgb_only(rem, &mut rgb_buf[..rem_px * 3]);
        data.extend_from_slice(&rgb_buf[..rem_px * 3]);
    }
}

#[inline]
fn append_ga_row(row: &[u8], data: &mut Vec<u8>, smask: &mut Vec<u8>) {
    let mut g_buf = [0u8; 256];
    let mut a_buf = [0u8; 256];
    let mut chunks = row.chunks_exact(256 * 2);
    for chunk in &mut chunks {
        split_ga_row(chunk, &mut g_buf, &mut a_buf);
        data.extend_from_slice(&g_buf);
        smask.extend_from_slice(&a_buf);
    }
    let rem = chunks.remainder();
    if !rem.is_empty() {
        let rem_px = rem.len() / 2;
        split_ga_row(rem, &mut g_buf[..rem_px], &mut a_buf[..rem_px]);
        data.extend_from_slice(&g_buf[..rem_px]);
        smask.extend_from_slice(&a_buf[..rem_px]);
    }
}

#[inline]
fn append_ga_gray_only(row: &[u8], data: &mut Vec<u8>) {
    let mut g_buf = [0u8; 256];
    let mut chunks = row.chunks_exact(256 * 2);
    for chunk in &mut chunks {
        split_ga_gray_only(chunk, &mut g_buf);
        data.extend_from_slice(&g_buf);
    }
    let rem = chunks.remainder();
    if !rem.is_empty() {
        let rem_px = rem.len() / 2;
        split_ga_gray_only(rem, &mut g_buf[..rem_px]);
        data.extend_from_slice(&g_buf[..rem_px]);
    }
}

/// Direct 8-bit non-interlaced non-palette non-tRNS PNG decode + channel split.
/// Streams zlib-rs inflation in cache-resident row batches, unfilters in place,
/// and grows output color/SMask buffers fallibly in proportion to decoded rows
/// rather than trusting raw header dimensions up front.
fn png_output_8bit_direct(info: &PngInfo, version_alpha: bool) -> Result<PngOutput, ImageError> {
    let channels: usize = match info.color_type {
        0 => 1,
        2 => 3,
        4 => 2,
        6 => 4,
        _ => return Err(png_error("libpng: internal error")),
    };
    let width = info.width as usize;
    let height = info.height as usize;
    if width == 0 || height == 0 {
        return Err(png_error("libpng: internal error"));
    }
    let pixels = width
        .checked_mul(height)
        .ok_or(png_error("libpng: internal error"))?;
    let row_bytes = width
        .checked_mul(channels)
        .ok_or(png_error("libpng: internal error"))?;
    let stride = row_bytes
        .checked_add(1)
        .ok_or(png_error("libpng: internal error"))?;
    let _expected = stride
        .checked_mul(height)
        .ok_or(png_error("libpng: internal error"))?;

    let has_color = matches!(info.color_type, 2 | 6);
    let alpha_out = matches!(info.color_type, 4 | 6) && version_alpha;
    let color_channels = if has_color { 3 } else { 1 };
    let row_color_bytes = width
        .checked_mul(color_channels)
        .ok_or(png_error("libpng: internal error"))?;
    let data_len = pixels
        .checked_mul(color_channels)
        .ok_or(png_error("libpng: internal error"))?;

    // Target ~64 KiB batches so inflate, unfilter, and channel split stay L1/L2-hot
    // while keeping peak memory free of a full-image inflated buffer.
    const TARGET_BATCH_BYTES: usize = 65_536;
    let batch_rows = (TARGET_BATCH_BYTES / stride).clamp(1, height);
    let first_rows = batch_rows.min(height);
    let mut stream = ZlibStream::new(info.idat.as_slice());
    let mut batch_buf = Vec::new();
    stream.read_exact_growing(&mut batch_buf, first_rows * stride)?;

    let mut data = Vec::new();
    let mut smask = Vec::new();
    let mut prev_row = Vec::new();

    let mut y = 0usize;
    let mut rows_in_batch = first_rows;
    loop {
        // Unfilter the batch in place first so invalid filter bytes reject before
        // growing output buffers.
        for b in 0..rows_in_batch {
            let cur_start = b * stride;
            let filter = batch_buf[cur_start];
            if y + b == 0 {
                let row = &mut batch_buf[cur_start + 1..cur_start + stride];
                unfilter_first_row_8bit(filter, row, channels)?;
            } else if b == 0 {
                let row = &mut batch_buf[cur_start + 1..cur_start + stride];
                unfilter_row_8bit(filter, row, &prev_row, channels)?;
            } else {
                let (before, rest) = batch_buf.split_at_mut(cur_start);
                let prev = &before[(b - 1) * stride + 1..b * stride];
                let row = &mut rest[1..stride];
                unfilter_row_8bit(filter, row, prev, channels)?;
            }
        }

        try_grow_capped(&mut data, rows_in_batch * row_color_bytes, data_len)?;
        if alpha_out {
            try_grow_capped(&mut smask, rows_in_batch * width, pixels)?;
        }

        for b in 0..rows_in_batch {
            let cur_start = b * stride;
            let row = &batch_buf[cur_start + 1..cur_start + stride];
            match info.color_type {
                6 => {
                    if alpha_out {
                        append_rgba_row(row, &mut data, &mut smask);
                    } else {
                        append_rgba_rgb_only(row, &mut data);
                    }
                }
                4 => {
                    if alpha_out {
                        append_ga_row(row, &mut data, &mut smask);
                    } else {
                        append_ga_gray_only(row, &mut data);
                    }
                }
                2 | 0 => {
                    data.extend_from_slice(row);
                }
                _ => unreachable!(),
            }
        }
        y += rows_in_batch;

        if y == height {
            break;
        }
        let last_start = (rows_in_batch - 1) * stride + 1;
        let last_row = &batch_buf[last_start..last_start + row_bytes];
        if prev_row.is_empty() {
            prev_row
                .try_reserve_exact(row_bytes)
                .map_err(|_| png_error("libpng: internal error"))?;
            prev_row.extend_from_slice(last_row);
        } else {
            prev_row.copy_from_slice(last_row);
        }
        rows_in_batch = batch_rows.min(height - y);
        stream.read_exact(&mut batch_buf[..rows_in_batch * stride])?;
    }

    stream.finish()?;

    Ok(PngOutput {
        width: info.width,
        height: info.height,
        bits_per_component: 8,
        colorspace: if has_color {
            PngColorSpace::Rgb
        } else {
            PngColorSpace::Gray
        },
        data,
        smask: if alpha_out { Some(smask) } else { None },
        needs_group: alpha_out,
    })
}

pub struct PngOptions {
    pub major: i32,
    pub minor: i32,
    pub hicolor: bool,
    pub apply_gamma: bool,
}

/// Whether `copy_png` can preserve the IDAT stream verbatim.
pub fn png_copy_allowed(info: &PngInfo, options: &PngOptions) -> bool {
    if options.apply_gamma || info.trns.is_some() {
        return false;
    }
    if !(options.major > 1 || options.minor > 1) {
        return false;
    }
    if info.interlace != 0 {
        return false;
    }
    if info.color_type != 0 && info.color_type != 2 {
        return false;
    }
    if info.bit_depth == 16 && !options.hicolor {
        return false;
    }
    if info.has_gama && info.gamma_fixed != 100_000 {
        return false;
    }
    if info.forbidden_chunks {
        return false;
    }
    true
}

pub struct PngCopy {
    pub idat: Vec<u8>,
    pub columns: u32,
    pub colors: u8,
    pub bits_per_component: u8,
}

pub fn png_copy(info: &PngInfo) -> PngCopy {
    PngCopy {
        idat: info.idat.clone(),
        columns: info.width,
        colors: if info.color_type == 2 { 3 } else { 1 },
        bits_per_component: info.bit_depth,
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct PngOutput {
    pub width: u32,
    pub height: u32,
    pub bits_per_component: u8,
    pub colorspace: PngColorSpace,
    pub data: Vec<u8>,
    pub smask: Option<Vec<u8>>,
    /// Source `last_png_needs_page_group`: an alpha/SMask write path.
    pub needs_group: bool,
}

#[derive(Debug, PartialEq, Eq)]
pub enum PngColorSpace {
    Gray,
    Rgb,
    Indexed { hival: u16, palette: Vec<u8> },
}

/// Re-encode decoded samples exactly as `write_png`'s non-copy paths do:
/// raw unfiltered rows, split alpha into a separate 8-bit SMask.
pub fn png_output(info: &PngInfo, options: &PngOptions) -> Result<PngOutput, ImageError> {
    if options.apply_gamma {
        return Err(ImageError::Unsupported(
            "\\pdfimageapplygamma PNG gamma application is not implemented in this image-only slice",
        ));
    }
    let version_alpha = options.major > 1 || options.minor >= 4;
    if info.bit_depth == 8
        && info.interlace == 0
        && info.trns.is_none()
        && matches!(info.color_type, 0 | 2 | 4 | 6)
    {
        return png_output_8bit_direct(info, version_alpha);
    }
    let samples = decode_png(info)?;
    let trns = info.trns.as_deref();
    let source_has_alpha = matches!(info.color_type, 4 | 6);
    let mut effective_alpha = source_has_alpha;
    if version_alpha == false {
        effective_alpha = false;
    }
    let add_trns_alpha = trns.is_some() && version_alpha;

    let mut out_depth = samples.bit_depth;
    if out_depth == 16 && !options.hicolor {
        out_depth = 8;
    }

    // Palette without transparency keeps packed indices and its own palette.
    if info.color_type == 3 && trns.is_none() {
        let mut data = Vec::with_capacity((info.width as usize * info.height as usize + 7) / 8);
        for y in 0..info.height {
            let mut row = vec![0u8; (info.width as usize * info.bit_depth as usize + 7) / 8];
            for x in 0..info.width {
                let index = samples.pixel(x, y)[0] as u8;
                pack_sample(&mut row, x as usize, info.bit_depth, index as u16);
            }
            data.extend_from_slice(&row);
        }
        let mut palette = Vec::with_capacity(info.palette.len() * 3);
        for entry in &info.palette {
            palette.extend_from_slice(entry);
        }
        return Ok(PngOutput {
            width: info.width,
            height: info.height,
            bits_per_component: info.bit_depth,
            colorspace: PngColorSpace::Indexed {
                hival: (info.palette.len() - 1) as u16,
                palette,
            },
            data,
            smask: None,
            needs_group: false,
        });
    }

    // Palette + tRNS becomes RGBA at 8 bits per component.
    if info.color_type == 3 && trns.is_some() {
        let alphas = trns.unwrap_or_default();
        let mut data = Vec::with_capacity(info.width as usize * info.height as usize * 3);
        let mut smask = Vec::with_capacity(info.width as usize * info.height as usize);
        for y in 0..info.height {
            for x in 0..info.width {
                let index = samples.pixel(x, y)[0] as usize;
                let rgb = info.palette.get(index).copied().unwrap_or([0, 0, 0]);
                data.extend_from_slice(&rgb);
                smask.push(alphas.get(index).copied().unwrap_or(255));
            }
        }
        return Ok(PngOutput {
            width: info.width,
            height: info.height,
            bits_per_component: 8,
            colorspace: PngColorSpace::Rgb,
            data,
            smask: Some(smask),
            needs_group: true,
        });
    }

    let has_color = matches!(info.color_type, 2 | 6);
    let mut data = Vec::new();
    let mut smask = Vec::new();
    let alpha_out = effective_alpha || add_trns_alpha;
    let trns_gray = if info.color_type == 0 {
        trns.and_then(|t| {
            if t.len() >= 2 {
                Some(u16::from_be_bytes([t[0], t[1]]))
            } else {
                None
            }
        })
    } else {
        None
    };
    let trns_rgb = if info.color_type == 2 {
        trns.and_then(|t| {
            if t.len() >= 6 {
                Some((
                    u16::from_be_bytes([t[0], t[1]]),
                    u16::from_be_bytes([t[2], t[3]]),
                    u16::from_be_bytes([t[4], t[5]]),
                ))
            } else {
                None
            }
        })
    } else {
        None
    };
    // libpng expands sub-byte gray+tRNS to 8-bit before adding alpha.
    if info.color_type == 0 && add_trns_alpha && out_depth < 8 {
        out_depth = 8;
    }
    for y in 0..info.height {
        let row_start = data.len();
        for x in 0..info.width {
            let px = samples.pixel(x, y);
            match info.color_type {
                0 => {
                    let gray = px[0];
                    let alpha = match trns_gray {
                        Some(t) if version_alpha && gray == t => 0u8,
                        _ => 255u8,
                    };
                    if out_depth < 8 {
                        data.resize(
                            row_start + (info.width as usize * out_depth as usize + 7) / 8,
                            0,
                        );
                        pack_sample(&mut data[row_start..], x as usize, out_depth, gray);
                    } else {
                        // libpng expands sub-byte gray to 8 bits with full
                        // range scaling when a transformation (tRNS/gamma)
                        // forces the non-copy path.
                        let gray = if samples.bit_depth < 8 && out_depth == 8 {
                            let mask = (1u16 << samples.bit_depth) - 1;
                            gray * 255 / mask
                        } else {
                            gray
                        };
                        write_source_sample(&mut data, gray, samples.bit_depth, out_depth);
                    }
                    if alpha_out {
                        smask.push(alpha);
                    }
                }
                4 => {
                    let gray = px[0];
                    write_source_sample(&mut data, gray, samples.bit_depth, out_depth);
                    if alpha_out {
                        smask.push(alpha_byte(px[1], samples.bit_depth));
                    }
                }
                2 => {
                    let (r, g, b) = (px[0], px[1], px[2]);
                    let alpha = match trns_rgb {
                        Some((tr, tg, tb)) if version_alpha && r == tr && g == tg && b == tb => 0u8,
                        _ => 255u8,
                    };
                    write_source_sample(&mut data, r, samples.bit_depth, out_depth);
                    write_source_sample(&mut data, g, samples.bit_depth, out_depth);
                    write_source_sample(&mut data, b, samples.bit_depth, out_depth);
                    if alpha_out {
                        smask.push(alpha);
                    }
                }
                6 => {
                    write_source_sample(&mut data, px[0], samples.bit_depth, out_depth);
                    write_source_sample(&mut data, px[1], samples.bit_depth, out_depth);
                    write_source_sample(&mut data, px[2], samples.bit_depth, out_depth);
                    if alpha_out {
                        smask.push(alpha_byte(px[3], samples.bit_depth));
                    }
                }
                _ => unreachable!(),
            }
        }
    }
    Ok(PngOutput {
        width: info.width,
        height: info.height,
        bits_per_component: out_depth,
        colorspace: if has_color {
            PngColorSpace::Rgb
        } else {
            PngColorSpace::Gray
        },
        data,
        smask: if alpha_out { Some(smask) } else { None },
        needs_group: alpha_out,
    })
}

fn alpha_byte(value: u16, source_depth: u8) -> u8 {
    if source_depth == 16 {
        (value >> 8) as u8
    } else {
        value as u8
    }
}

fn write_sample(out: &mut Vec<u8>, sample: u16, depth: u8) {
    match depth {
        16 => out.extend_from_slice(&sample.to_be_bytes()),
        8 => out.push(sample as u8),
        d => {
            // Handled by callers that need packed rows; this append form is
            // only used for colour channels at 8/16 bits.
            out.push(sample as u8 & ((1 << d) - 1));
        }
    }
}

fn write_source_sample(out: &mut Vec<u8>, sample: u16, source_depth: u8, out_depth: u8) {
    if source_depth == 16 && out_depth == 8 {
        // libpng `png_set_strip_16` keeps the high byte.
        out.push((sample >> 8) as u8);
    } else {
        write_sample(out, sample, out_depth);
    }
}

fn pack_sample(row: &mut [u8], x: usize, depth: u8, value: u16) {
    match depth {
        8 => row[x] = value as u8,
        16 => {
            row[x * 2] = (value >> 8) as u8;
            row[x * 2 + 1] = value as u8;
        }
        d => {
            let bit = x * d as usize;
            let shift = 8 - d as usize - (bit % 8);
            let mask = ((1u16 << d) - 1) as u8;
            row[bit / 8] &= !(mask << shift);
            row[bit / 8] |= ((value as u8) & mask) << shift;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolution_rounding_matches_png_pixels_per_meter_conversion() {
        assert_eq!(png_resolution(2835), 72);
        assert_eq!(png_resolution(0), 0);
        assert_eq!(png_resolution(10_000), 254);
    }

    #[test]
    fn jpeg_supports_gray_rgb_and_cmyk_component_counts() {
        fn tiny(components: u8) -> Vec<u8> {
            let mut v = vec![0xFF, 0xD8, 0xFF, 0xC0, 0x00, 0x11, 0x08];
            v.extend_from_slice(&[0x00, 0x02, 0x00, 0x03, components]);
            v.extend_from_slice(&[1, 0x11, 0, 2, 0x11, 0, 3, 0x11, 0]);
            v.extend_from_slice(&[0xFF, 0xD9]);
            v
        }
        assert_eq!(parse_jpeg(&tiny(1)).unwrap().color, IMAGE_COLOR_B);
        assert_eq!(parse_jpeg(&tiny(3)).unwrap().color, IMAGE_COLOR_C);
        assert!(parse_jpeg(&tiny(4)).unwrap().jpeg.unwrap().color_space == 4);
        assert!(parse_jpeg(&tiny(2)).is_err());
    }

    #[test]
    fn default_72dpi_scaling_is_72bp_per_inch() {
        let parsed = ParsedImage {
            kind: PdfImageKind::Png,
            width: 400,
            height: 300,
            x_res: 0,
            y_res: 0,
            color: IMAGE_COLOR_B,
            pages: 1,
            rotate: 0,
            orig_x: 0,
            orig_y: 0,
            has_page_group: false,
            pdf: None,
            colordepth: 8,
            has_alpha_channel: false,
            png: None,
            jpeg: None,
        };
        let ((w, h, d), warnings) = scale_image(
            crate::nodes::NULL_FLAG,
            crate::nodes::NULL_FLAG,
            crate::nodes::NULL_FLAG,
            &parsed,
            72,
        )
        .unwrap();
        assert!(warnings.is_empty());
        assert_eq!((w, h, d), (26_312_704, 19_734_528, 0));
    }

    #[test]
    fn truncated_and_unknown_files_are_typed_errors() {
        assert_eq!(
            parse_image(b"", None).unwrap_err(),
            ImageError::ReadingFailed
        );
        assert_eq!(
            parse_image(b"not an image at all", None).unwrap_err(),
            ImageError::UnknownType
        );
    }

    fn zlib_compress(raw: &[u8]) -> Vec<u8> {
        use std::io::Write;
        let mut enc =
            flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
        enc.write_all(raw).unwrap();
        enc.finish().unwrap()
    }

    fn png_chunk(kind: &[u8; 4], body: &[u8], corrupt_crc: bool) -> Vec<u8> {
        let mut out = Vec::with_capacity(body.len() + 12);
        out.extend_from_slice(&(body.len() as u32).to_be_bytes());
        out.extend_from_slice(kind);
        out.extend_from_slice(body);
        let mut crc = flate2::Crc::new();
        crc.update(kind);
        crc.update(body);
        let sum = if corrupt_crc { crc.sum() ^ 1 } else { crc.sum() };
        out.extend_from_slice(&sum.to_be_bytes());
        out
    }

    fn filter_scanline(filter: u8, row: &[u8], prev: &[u8], bpp: usize) -> Vec<u8> {
        let mut out = Vec::with_capacity(row.len() + 1);
        out.push(filter);
        for i in 0..row.len() {
            let x = row[i];
            let a = if i >= bpp { row[i - bpp] } else { 0 };
            let b = prev[i];
            let c = if i >= bpp { prev[i - bpp] } else { 0 };
            let pred = match filter {
                0 => 0,
                1 => a,
                2 => b,
                3 => ((a as u16 + b as u16) >> 1) as u8,
                4 => paeth(a, b, c),
                _ => unreachable!(),
            };
            out.push(x.wrapping_sub(pred));
        }
        out
    }

    fn make_8bit_png_info(
        width: u32,
        height: u32,
        color_type: u8,
        filters: &[u8],
    ) -> (PngInfo, Vec<u8>) {
        let channels = match color_type {
            0 => 1usize,
            2 => 3,
            4 => 2,
            6 => 4,
            _ => unreachable!(),
        };
        let row_bytes = width as usize * channels;
        let mut raw_pixels = Vec::with_capacity(row_bytes * height as usize);
        let mut scanlines = Vec::with_capacity((row_bytes + 1) * height as usize);
        let mut prev = vec![0u8; row_bytes];
        for y in 0..height as usize {
            let mut row = Vec::with_capacity(row_bytes);
            for i in 0..row_bytes {
                // Deterministic high-entropy byte pattern covering wraparound & Paeth ties.
                row.push(((y * 73 + i * 37 + (i ^ y) * 19 + 11) & 0xFF) as u8);
            }
            let f = filters[y % filters.len()];
            scanlines.extend_from_slice(&filter_scanline(f, &row, &prev, channels));
            raw_pixels.extend_from_slice(&row);
            prev = row;
        }
        let info = PngInfo {
            width,
            height,
            bit_depth: 8,
            color_type,
            interlace: 0,
            palette: Vec::new(),
            trns: None,
            idat: zlib_compress(&scanlines),
            has_gama: false,
            gamma_fixed: 0,
            forbidden_chunks: false,
            has_phys: false,
            phys_unit: 0,
            x_pixels_per_meter: 0,
            y_pixels_per_meter: 0,
        };
        (info, raw_pixels)
    }

    #[test]
    fn direct_8bit_png_output_matches_decode_png_across_all_filters_and_types() {
        for &color_type in &[0u8, 2, 4, 6] {
            let channels = match color_type {
                0 => 1usize,
                2 => 3,
                4 => 2,
                6 => 4,
                _ => unreachable!(),
            };
            // Exercise every filter (0..=4) on row 0 as well as subsequent rows,
            // and check width=1 (single-pixel edge case) alongside multi-pixel rows.
            for &(w, h) in &[(1u32, 5u32), (7u32, 6u32)] {
                for first_filter in 0u8..=4 {
                    let filters = [
                        first_filter,
                        (first_filter + 1) % 5,
                        (first_filter + 2) % 5,
                        (first_filter + 3) % 5,
                        (first_filter + 4) % 5,
                    ];
                    let (info, expected_interleaved) = make_8bit_png_info(w, h, color_type, &filters);
                    let decoded = decode_png(&info).expect("general decode_png succeeds");
                    assert_eq!(
                        decoded.samples,
                        expected_interleaved.iter().map(|&b| b as u16).collect::<Vec<_>>()
                    );

                    for &(major, minor) in &[(1, 3), (1, 4), (1, 5)] {
                        let opts = PngOptions {
                            major,
                            minor,
                            hicolor: false,
                            apply_gamma: false,
                        };
                        let out = png_output(&info, &opts).expect("direct 8-bit png_output");
                        let version_alpha = major > 1 || minor >= 4;
                        let expect_alpha = matches!(color_type, 4 | 6) && version_alpha;
                        assert_eq!(out.width, w);
                        assert_eq!(out.height, h);
                        assert_eq!(out.bits_per_component, 8);
                        assert_eq!(out.needs_group, expect_alpha);

                        let mut exp_data = Vec::new();
                        let mut exp_smask = Vec::new();
                        for px in expected_interleaved.chunks_exact(channels) {
                            match color_type {
                                0 | 2 => exp_data.extend_from_slice(px),
                                4 => {
                                    exp_data.push(px[0]);
                                    if expect_alpha {
                                        exp_smask.push(px[1]);
                                    }
                                }
                                6 => {
                                    exp_data.extend_from_slice(&px[..3]);
                                    if expect_alpha {
                                        exp_smask.push(px[3]);
                                    }
                                }
                                _ => unreachable!(),
                            }
                        }
                        assert_eq!(out.data, exp_data);
                        assert_eq!(out.smask, if expect_alpha { Some(exp_smask) } else { None });
                    }
                }
            }
        }
    }

    #[test]
    fn direct_8bit_png_output_rejects_malformed_inputs_and_preserves_trns_fallback() {
        let opts = PngOptions {
            major: 1,
            minor: 5,
            hicolor: false,
            apply_gamma: false,
        };
        // Bad filter byte on row 0 and on row 1.
        for bad_scanlines in [vec![5u8, 1, 2, 3, 4], vec![0u8, 1, 2, 3, 4, 9, 5, 6, 7, 8]] {
            let h = if bad_scanlines.len() == 5 { 1 } else { 2 };
            let info = PngInfo {
                width: 1,
                height: h,
                bit_depth: 8,
                color_type: 6,
                interlace: 0,
                palette: Vec::new(),
                trns: None,
                idat: zlib_compress(&bad_scanlines),
                has_gama: false,
                gamma_fixed: 0,
                forbidden_chunks: false,
                has_phys: false,
                phys_unit: 0,
                x_pixels_per_meter: 0,
                y_pixels_per_meter: 0,
            };
            assert!(png_output(&info, &opts).is_err());
        }

        // Truncated inflated scanline stream.
        let (mut info, _) = make_8bit_png_info(4, 3, 6, &[0]);
        info.idat = zlib_compress(&[0u8; 10]);
        assert!(png_output(&info, &opts).is_err());

        // Corrupt zlib bytes.
        info.idat = vec![0x78, 0x9C, 0xFF, 0x00];
        assert!(png_output(&info, &opts).is_err());

        // 8-bit RGB with tRNS must take the general path and produce an SMask.
        let (mut rgb_trns, raw) = make_8bit_png_info(3, 2, 2, &[0, 4]);
        let (tr, tg, tb) = (raw[0], raw[1], raw[2]);
        rgb_trns.trns = Some(vec![0, tr, 0, tg, 0, tb]);
        let out = png_output(&rgb_trns, &opts).expect("tRNS fallback works");
        assert!(out.needs_group);
        let smask = out.smask.expect("tRNS emits SMask");
        assert_eq!(smask[0], 0);
        assert!(smask[1..].iter().all(|&a| a == 255));
    }

    #[test]
    fn parse_png_validates_critical_crc_and_ignores_ancillary_crc() {
        let mut ihdr = Vec::new();
        ihdr.extend_from_slice(&1u32.to_be_bytes());
        ihdr.extend_from_slice(&1u32.to_be_bytes());
        ihdr.extend_from_slice(&[8, 6, 0, 0, 0]);
        let idat = zlib_compress(&[0, 10, 20, 30, 255]);

        let build = |bad_text: bool, bad_idat: bool| {
            let mut buf = b"\x89PNG\r\n\x1a\n".to_vec();
            buf.extend_from_slice(&png_chunk(b"IHDR", &ihdr, false));
            buf.extend_from_slice(&png_chunk(b"tEXt", b"Key\0Val", bad_text));
            buf.extend_from_slice(&png_chunk(b"IDAT", &idat, bad_idat));
            buf.extend_from_slice(&png_chunk(b"IEND", &[], false));
            buf
        };

        assert!(parse_png(&build(false, false)).is_ok());
        assert!(parse_png(&build(true, false)).is_ok());
        assert!(parse_png(&build(false, true)).is_err());
    }

    #[test]
    fn paeth_and_avg_match_reference_definitions() {
        for a in 0u8..=255 {
            for b in 0u8..=255 {
                assert_eq!(avg_u8(a, b), ((a as u16 + b as u16) >> 1) as u8);
            }
        }
        fn paeth_spec(a: u8, b: u8, c: u8) -> u8 {
            let (ai, bi, ci) = (a as i32, b as i32, c as i32);
            let pa = (bi - ci).abs();
            let pb = (ai - ci).abs();
            let pc = (ai + bi - 2 * ci).abs();
            if pa <= pb && pa <= pc {
                a
            } else if pb <= pc {
                b
            } else {
                c
            }
        }
        let samples: [u8; 24] = [
            0, 1, 2, 3, 15, 16, 31, 32, 63, 64, 85, 126, 127, 128, 129, 170, 191, 192, 223, 224,
            252, 253, 254, 255,
        ];
        for &a in &samples {
            for &b in &samples {
                for &c in &samples {
                    assert_eq!(paeth(a, b, c), paeth_spec(a, b, c), "a={a} b={b} c={c}");
                }
            }
        }
        // Explicit tie-breaking triples where pa == pb, pb == pc, pa == pc, or all equal.
        for &(a, b, c) in &[
            (0, 6, 2),
            (6, 0, 2),
            (0, 6, 4),
            (6, 0, 4),
            (10, 20, 15),
            (20, 10, 15),
            (100, 100, 100),
            (0, 255, 127),
            (255, 0, 128),
        ] {
            assert_eq!(paeth(a, b, c), paeth_spec(a, b, c), "tie a={a} b={b} c={c}");
        }
    }

    #[test]
    fn direct_8bit_png_output_handles_multi_batch_wide_rows_and_remainders() {
        let opts_v15 = PngOptions {
            major: 1,
            minor: 5,
            hicolor: false,
            apply_gamma: false,
        };
        let opts_v13 = PngOptions {
            major: 1,
            minor: 3,
            hicolor: false,
            apply_gamma: false,
        };

        // Cover every 4-pixel unroll remainder (0, 1, 2, 3) across all color types.
        for &color_type in &[0u8, 2, 4, 6] {
            for &w in &[1u32, 2, 3, 4, 5, 17] {
                let (info, _) = make_8bit_png_info(w, 6, color_type, &[4, 1, 2, 3, 0]);
                let decoded = decode_png(&info).expect("decode_png succeeds");
                for opts in [&opts_v15, &opts_v13] {
                    let out = png_output(&info, opts).expect("direct output succeeds");
                    let expect_alpha =
                        matches!(color_type, 4 | 6) && (opts.major > 1 || opts.minor >= 4);
                    let mut exp_data = Vec::new();
                    let mut exp_smask = Vec::new();
                    for y in 0..info.height {
                        for x in 0..info.width {
                            let px = decoded.pixel(x, y);
                            match color_type {
                                0 => exp_data.push(px[0] as u8),
                                2 => {
                                    exp_data.push(px[0] as u8);
                                    exp_data.push(px[1] as u8);
                                    exp_data.push(px[2] as u8);
                                }
                                4 => {
                                    exp_data.push(px[0] as u8);
                                    if expect_alpha {
                                        exp_smask.push(px[1] as u8);
                                    }
                                }
                                6 => {
                                    exp_data.push(px[0] as u8);
                                    exp_data.push(px[1] as u8);
                                    exp_data.push(px[2] as u8);
                                    if expect_alpha {
                                        exp_smask.push(px[3] as u8);
                                    }
                                }
                                _ => unreachable!(),
                            }
                        }
                    }
                    assert_eq!(out.data, exp_data);
                    assert_eq!(out.smask, if expect_alpha { Some(exp_smask) } else { None });
                }
            }
        }

        // Multi-batch image (> 64 KiB inflated) verifying prev_row handoff across batch boundaries.
        for &boundary_filter in &[0u8, 1, 2, 3, 4] {
            let filters = [boundary_filter, 4, 2, 1, 3];
            let (info, _) = make_8bit_png_info(256, 110, 6, &filters);
            let decoded = decode_png(&info).expect("decode multi-batch");
            let out = png_output(&info, &opts_v15).expect("direct multi-batch");
            assert_eq!(out.data.len(), 256 * 110 * 3);
            let smask = out.smask.expect("rgba smask");
            assert_eq!(smask.len(), 256 * 110);
            for y in 0..110u32 {
                for x in 0..256u32 {
                    let px = decoded.pixel(x, y);
                    let idx = (y as usize * 256 + x as usize) * 3;
                    assert_eq!(
                        &out.data[idx..idx + 3],
                        &[px[0] as u8, px[1] as u8, px[2] as u8]
                    );
                    assert_eq!(smask[y as usize * 256 + x as usize], px[3] as u8);
                }
            }
        }

        // Wide single-row image whose stride exceeds the 64 KiB streaming step.
        let (wide_info, _) = make_8bit_png_info(20_000, 1, 6, &[4]);
        let wide_decoded = decode_png(&wide_info).expect("decode wide row");
        let wide_out = png_output(&wide_info, &opts_v15).expect("direct wide row");
        let wide_smask = wide_out.smask.expect("wide smask");
        for x in [0u32, 1, 16_383, 16_384, 19_999] {
            let px = wide_decoded.pixel(x, 0);
            let idx = x as usize * 3;
            assert_eq!(
                &wide_out.data[idx..idx + 3],
                &[px[0] as u8, px[1] as u8, px[2] as u8]
            );
            assert_eq!(wide_smask[x as usize], px[3] as u8);
        }
    }

    #[test]
    fn direct_8bit_png_output_validates_zlib_trailer_and_malformed_headers() {
        let opts = PngOptions {
            major: 1,
            minor: 5,
            hicolor: false,
            apply_gamma: false,
        };
        let (valid, _) = make_8bit_png_info(16, 8, 6, &[4, 2, 1, 3, 0]);
        let baseline = png_output(&valid, &opts).expect("valid png succeeds");

        // Corrupted Adler-32 trailer byte must be rejected even when all scanlines inflated.
        let mut bad_adler = valid.clone();
        *bad_adler.idat.last_mut().unwrap() ^= 0x01;
        assert!(png_output(&bad_adler, &opts).is_err());

        // Truncated Adler-32 trailer must be rejected.
        let mut trunc_trailer = valid.clone();
        trunc_trailer.idat.truncate(trunc_trailer.idat.len() - 2);
        assert!(png_output(&trunc_trailer, &opts).is_err());

        // Empty IDAT and preset-dictionary (FDICT) zlib headers must be rejected.
        let mut empty_idat = valid.clone();
        empty_idat.idat.clear();
        assert!(png_output(&empty_idat, &opts).is_err());

        let mut fdict = valid.clone();
        fdict.idat = vec![0x78, 0xBB, 0x00, 0x00, 0x00, 0x01, 0x03, 0x00];
        assert!(png_output(&fdict, &opts).is_err());

        // Zero dimensions must be rejected cleanly.
        let mut zero_w = valid.clone();
        zero_w.width = 0;
        assert!(png_output(&zero_w, &opts).is_err());
        let mut zero_h = valid.clone();
        zero_h.height = 0;
        assert!(png_output(&zero_h, &opts).is_err());

        // Huge bogus IHDR dimensions paired with tiny OR multi-batch truncated IDATs
        // must fail cleanly with bounded memory rather than allocating the full header size.
        let stride_128 = 128 * 4 + 1;
        let first_batch_rows_128 = 65_536 / stride_128;
        for &(w, h, inflated_len) in &[
            (1_000_000u32, 1_000_000u32, 16usize),
            (100_000_000u32, 1u32, 16usize),
            (128u32, 1_000_000u32, first_batch_rows_128 * stride_128),
            (128u32, 1_000_000u32, first_batch_rows_128 * stride_128 + 1),
            (128u32, 1_000_000u32, (first_batch_rows_128 + 1) * stride_128),
            (128u32, 1_000_000u32, 10 * first_batch_rows_128 * stride_128),
            (1_000_000u32, 128u32, 16usize),
            (i32::MAX as u32, i32::MAX as u32, 16usize),
        ] {
            let mut huge = valid.clone();
            huge.width = w;
            huge.height = h;
            huge.idat = zlib_compress(&vec![0u8; inflated_len]);
            assert!(png_output(&huge, &opts).is_err(), "w={w} h={h} n={inflated_len}");
        }

        // Bad filter byte on the first row of a second streaming batch must be rejected.
        let stride = 256 * 4 + 1;
        let mut scanlines = vec![0u8; stride * 80];
        let batch_rows = (65_536 / stride).clamp(1, 80);
        scanlines[batch_rows * stride] = 7;
        let mut bad_batch2 = valid.clone();
        bad_batch2.width = 256;
        bad_batch2.height = 80;
        bad_batch2.idat = zlib_compress(&scanlines);
        assert!(png_output(&bad_batch2, &opts).is_err());

        // Extra trailing garbage after zlib StreamEnd is ignored (matches libpng/flate2).
        let mut trailing_after_stream = valid.clone();
        trailing_after_stream.idat.extend_from_slice(b"extra-bytes");
        assert_eq!(png_output(&trailing_after_stream, &opts).unwrap(), baseline);

        // Extra decompressed bytes inside a valid zlib stream are drained and checksummed.
        use std::io::Read;
        let mut inflated = Vec::new();
        flate2::read::ZlibDecoder::new(valid.idat.as_slice())
            .read_to_end(&mut inflated)
            .unwrap();
        inflated.extend_from_slice(&[99u8; 32]);
        let mut trailing_inside = valid.clone();
        trailing_inside.idat = zlib_compress(&inflated);
        assert_eq!(png_output(&trailing_inside, &opts).unwrap(), baseline);

        // Intentional stricter rejection on the 8-bit direct path (consistent with
        // stock pdfTeX / zlib): a malformed deflate back-reference before the start
        // of output history (valid CRC/Adler-32, accepted by miniz_oxide) is rejected
        // by zlib-rs on the direct path while the general flate2 fallback path stays
        // unchanged.
        let backreference_idat = vec![0x78, 0x01, 0x63, 0x80, 0x10, 0x00, 0x00, 0x07, 0x00, 0x01];
        let ga8_direct = PngInfo {
            width: 3,
            height: 1,
            bit_depth: 8,
            color_type: 4,
            interlace: 0,
            palette: Vec::new(),
            trns: None,
            idat: backreference_idat.clone(),
            has_gama: false,
            gamma_fixed: 0,
            forbidden_chunks: false,
            has_phys: false,
            phys_unit: 0,
            x_pixels_per_meter: 0,
            y_pixels_per_meter: 0,
        };
        assert!(png_output(&ga8_direct, &opts).is_err());

        let rgb16_fallback = PngInfo {
            width: 1,
            height: 1,
            bit_depth: 16,
            color_type: 2,
            interlace: 0,
            palette: Vec::new(),
            trns: None,
            idat: backreference_idat,
            has_gama: false,
            gamma_fixed: 0,
            forbidden_chunks: false,
            has_phys: false,
            phys_unit: 0,
            x_pixels_per_meter: 0,
            y_pixels_per_meter: 0,
        };
        assert!(png_output(&rgb16_fallback, &opts).is_ok());
    }
}
