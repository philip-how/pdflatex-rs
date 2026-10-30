//! Image loading and intrinsic sizing.

use lrs_tex::{Document, Inline};
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;

pub type ImageId = u64;

#[derive(Clone, Debug, Hash, PartialEq, Eq)]
pub struct ImageKey {
    pub path: String,
    pub page: u16,
    pub trim: [i32; 4],
}

#[derive(Clone, Debug)]
pub enum ImageData {
    Jpeg {
        data: Arc<[u8]>,
        width: u32,
        height: u32,
        components: u8,
        /// Pixels per inch from the file header (72 when unknown).
        dpi: f64,
    },
    Raster {
        rgb: Arc<[u8]>,
        alpha: Option<Arc<[u8]>>,
        width: u32,
        height: u32,
        /// Pixels per inch from the file header (72 when unknown).
        dpi: f64,
    },
    /// A vector PDF page, embedded as a Form XObject by the PDF writer.
    Pdf {
        doc: Rc<lopdf::Document>,
        source_path: String,
        page: usize,
        width: f64,
        height: f64,
        /// Full source page size in big points.
        full_width: f64,
        full_height: f64,
        /// Crop in big points: left, bottom, right, top.
        trim: [f64; 4],
    },
    /// An unsupported image: its intrinsic size is known but the artwork is not
    /// decoded.
    Placeholder { width: f64, height: f64 },
}

impl ImageData {
    pub fn size(&self) -> (u32, u32) {
        match self {
            ImageData::Jpeg { width, height, .. } => (*width, *height),
            ImageData::Raster { width, height, .. } => (*width, *height),
            ImageData::Pdf { width, height, .. } | ImageData::Placeholder { width, height } => {
                (*width as u32, *height as u32)
            }
        }
    }
    pub fn natural_size_pt(&self) -> (f64, f64) {
        if let ImageData::Pdf { width, height, .. } | ImageData::Placeholder { width, height } =
            self
        {
            return (*width, *height);
        }
        let (w, h, dpi) = match self {
            ImageData::Jpeg {
                width, height, dpi, ..
            }
            | ImageData::Raster {
                width, height, dpi, ..
            } => (*width, *height, *dpi),
            _ => return (0.0, 0.0),
        };
        let dpi = if dpi > 1.0 { dpi } else { 72.0 };
        (w as f64 * 72.0 / dpi, h as f64 * 72.0 / dpi)
    }
}

#[derive(Clone, Debug)]
pub struct ImageEntry {
    pub id: ImageId,
    pub data: Rc<ImageData>,
}

#[derive(Default)]
pub struct ImageStore {
    base: PathBuf,
    by_path: HashMap<ImageKey, ImageEntry>,
    by_id: HashMap<ImageId, Rc<ImageData>>,
    search: Vec<PathBuf>,
    cache: RefCell<HashMap<(PathBuf, u16, [i32; 4]), (u64, u64, ImageEntry)>>,
}

impl ImageStore {
    pub fn new(base: impl Into<PathBuf>) -> Self {
        Self {
            base: base.into(),
            by_path: HashMap::new(),
            by_id: HashMap::new(),
            search: Vec::new(),
            cache: RefCell::new(HashMap::new()),
        }
    }

    pub fn set_base(&mut self, base: impl Into<PathBuf>) {
        let base = base.into();
        if base != self.base {
            self.base = base;
            self.by_path.clear();
            self.search.clear();
        }
    }

    pub fn add_search_path(&mut self, path: &str) {
        let p = Path::new(path);
        let p = if p.is_absolute() {
            p.to_path_buf()
        } else {
            self.base.join(p)
        };
        if !self.search.contains(&p) {
            self.search.push(p);
        }
    }

    pub fn get_spec(&self, path: &str, page: u16, trim: [i32; 4]) -> Option<&ImageEntry> {
        self.by_path.get(&ImageKey {
            path: path.to_string(),
            page,
            trim,
        })
    }

    pub fn data(&self, id: ImageId) -> Option<&Rc<ImageData>> {
        self.by_id.get(&id)
    }

    pub fn pdf_pages(&self, path: &str) -> Vec<u32> {
        let mut pages: Vec<u32> = self
            .by_path
            .keys()
            .filter(|k| k.path == path && k.trim == [0; 4])
            .map(|k| k.page as u32)
            .collect();
        pages.sort_unstable();
        pages.dedup();
        pages
    }

    pub fn ensure_pdf_pages(&mut self, path: &str, first: u32, last: Option<u32>) {
        let Some(resolved) = self.resolve(path) else {
            return;
        };
        let Ok(bytes) = std::fs::read(&resolved) else {
            return;
        };
        let Ok(doc) = lopdf::Document::load_mem(&bytes) else {
            return;
        };
        let total = doc.get_pages().len() as u32;
        let end = last.unwrap_or(total).min(total);
        for page in first.max(1)..=end {
            let key = ImageKey {
                path: path.to_string(),
                page: page as u16,
                trim: [0; 4],
            };
            if let Some(entry) = self.load(&key) {
                self.by_id.insert(entry.id, entry.data.clone());
                self.by_path.insert(key, entry);
            }
        }
    }

    pub fn fingerprint(&self) -> u64 {
        let mut entries: Vec<_> = self
            .by_path
            .iter()
            .map(|(k, e)| (k.path.clone(), k.page, k.trim, e.id))
            .collect();
        entries.sort();
        lrs_tex::hash(&entries)
    }

    /// Load every image referenced by the document.  Missing or undecodable
    /// files remain absent and are rendered as labelled placeholders.
    pub fn sync(&mut self, doc: &Document) {
        let mut paths = Vec::new();
        collect_images_in_blocks(&doc.blocks, &mut paths);
        collect_images(&doc.meta.title, &mut paths);
        collect_images(&doc.meta.author, &mut paths);
        collect_images(&doc.meta.date, &mut paths);
        for foot in &doc.footnotes {
            collect_images_in_blocks(&foot.blocks, &mut paths);
        }
        let mut includes = Vec::new();
        collect_includes_in_blocks(&doc.blocks, &mut includes);
        for (path, first, last) in includes {
            self.ensure_pdf_pages(&path, first, last);
        }
        for key in paths {
            match self.load(&key) {
                Some(entry) => {
                    self.by_id.insert(entry.id, entry.data.clone());
                    self.by_path.insert(key, entry);
                }
                None => {
                    self.by_path.remove(&key);
                }
            }
        }
    }

    fn resolve(&self, path: &str) -> Option<PathBuf> {
        let p = Path::new(path);
        let mut dirs = vec![self.base.clone()];
        dirs.extend(self.search.iter().cloned());
        let is_eps = p
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.eq_ignore_ascii_case("eps") || e.eq_ignore_ascii_case("ps"))
            .unwrap_or(false);
        let candidates = if p.is_absolute() {
            vec![p.to_path_buf()]
        } else if is_eps {
            // The harness pre-converts EPS with epstopdf; pdfLaTeX's
            // epstopdf package picks up the generated PDF.  Prefer those
            // over the unreadable PostScript original.
            let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or("");
            let mut c = Vec::new();
            for d in &dirs {
                c.push(d.join(format!("{stem}-eps-converted-to.pdf")));
                c.push(d.join(p.with_extension("pdf")));
                c.push(d.join(p));
            }
            c
        } else if p.extension().is_some() {
            dirs.iter().map(|d| d.join(p)).collect()
        } else {
            let mut c = Vec::new();
            for d in &dirs {
                c.push(d.join(format!("{path}.png")));
                c.push(d.join(format!("{path}.jpg")));
                c.push(d.join(format!("{path}.jpeg")));
                c.push(d.join(format!("{path}.pdf")));
                c.push(d.join(format!("{path}.eps")));
                c.push(d.join(p));
            }
            c
        };
        candidates.into_iter().find(|c| c.is_file())
    }

    fn load(&self, key: &ImageKey) -> Option<ImageEntry> {
        let resolved = self.resolve(&key.path)?;
        let meta = std::fs::metadata(&resolved).ok()?;
        let len = meta.len();
        let mtime = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0);
        let cache_key = (resolved.clone(), key.page, key.trim);
        if let Some((m, l, entry)) = self.cache.borrow().get(&cache_key) {
            if *m == mtime && *l == len {
                return Some(entry.clone());
            }
        }
        let bytes = std::fs::read(&resolved).ok()?;
        let id = lrs_tex::hash(&(key.path.as_str(), &bytes, key.page, key.trim));
        let data = decode(&bytes, key.page, key.trim, &key.path)?;
        let entry = ImageEntry {
            id,
            data: Rc::new(data),
        };
        self.cache
            .borrow_mut()
            .insert(cache_key, (mtime, len, entry.clone()));
        Some(entry)
    }
}

fn collect_includes_in_blocks(
    blocks: &[lrs_tex::Block],
    out: &mut Vec<(String, u32, Option<u32>)>,
) {
    for block in blocks {
        match block {
            lrs_tex::Block::IncludePdf {
                path,
                first_page,
                last_page,
                ..
            } => {
                if !out
                    .iter()
                    .any(|(p, f, l)| p == path && *f == *first_page && *l == *last_page)
                {
                    out.push((path.clone(), *first_page, *last_page));
                }
            }
            lrs_tex::Block::List(l) => {
                for item in &l.items {
                    collect_includes_in_blocks(&item.blocks, out);
                }
            }
            lrs_tex::Block::Quote(v)
            | lrs_tex::Block::Abstract(v)
            | lrs_tex::Block::Aligned { blocks: v, .. } => collect_includes_in_blocks(v, out),
            lrs_tex::Block::Theorem(t) => collect_includes_in_blocks(&t.body, out),
            lrs_tex::Block::Figure(f) => collect_includes_in_blocks(&f.content, out),
            lrs_tex::Block::Table(t) => {
                for row in &t.rows {
                    for cell in &row.cells {
                        collect_includes_in_blocks(&cell.blocks, out);
                    }
                }
            }
            _ => {}
        }
    }
}

fn collect_images(inlines: &[Inline], out: &mut Vec<ImageKey>) {
    for inline in inlines {
        match inline {
            Inline::Image {
                path, page, trim, ..
            } => {
                let key = ImageKey {
                    path: path.clone(),
                    page: *page,
                    trim: *trim,
                };
                if !out.contains(&key) {
                    out.push(key);
                }
            }
            Inline::Link { children, .. }
            | Inline::HBox(children)
            | Inline::Superscript(children)
            | Inline::Subscript(children) => collect_images(children, out),
            _ => {}
        }
    }
}

fn collect_images_in_blocks(blocks: &[lrs_tex::Block], out: &mut Vec<ImageKey>) {
    for block in blocks {
        match block {
            lrs_tex::Block::Paragraph(p) => collect_images(&p.inlines, out),
            lrs_tex::Block::Heading(h) => collect_images(&h.title, out),
            lrs_tex::Block::List(l) => {
                for item in &l.items {
                    if let Some(label) = &item.label {
                        collect_images(label, out);
                    }
                    collect_images_in_blocks(&item.blocks, out);
                }
            }
            lrs_tex::Block::Quote(v) | lrs_tex::Block::Abstract(v) => {
                collect_images_in_blocks(v, out)
            }
            lrs_tex::Block::Aligned { blocks, .. } => collect_images_in_blocks(blocks, out),
            lrs_tex::Block::Theorem(t) => {
                if let Some(title) = &t.title {
                    collect_images(title, out);
                }
                collect_images_in_blocks(&t.body, out);
            }
            lrs_tex::Block::Figure(f) => {
                collect_images(&f.caption, out);
                collect_images_in_blocks(&f.content, out);
            }
            lrs_tex::Block::Table(t) => {
                collect_images(&t.caption, out);
                for row in &t.rows {
                    for cell in &row.cells {
                        collect_images_in_blocks(&cell.blocks, out);
                    }
                }
            }
            lrs_tex::Block::Cover { .. } => {
                for path in ["AC_atlaslogo.pdf", "compasslogo.pdf"] {
                    let key = ImageKey {
                        path: path.to_string(),
                        page: 1,
                        trim: [0; 4],
                    };
                    if !out.contains(&key) {
                        out.push(key);
                    }
                }
            }
            lrs_tex::Block::Bibliography { entries, .. } => {
                for e in entries {
                    collect_images(&e.label, out);
                    collect_images_in_blocks(&e.body, out);
                }
            }
            _ => {}
        }
    }
}

fn decode(bytes: &[u8], page: u16, trim: [i32; 4], path: &str) -> Option<ImageData> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        return decode_png(bytes, trim);
    }
    if bytes.starts_with(&[0xff, 0xd8]) {
        return decode_jpeg(bytes, trim);
    }
    if bytes.starts_with(b"%PDF") {
        return decode_pdf(bytes, page as usize, trim, path);
    }
    None
}

fn decode_pdf(bytes: &[u8], page: usize, trim: [i32; 4], path: &str) -> Option<ImageData> {
    use lopdf::Document;
    let doc = Rc::new(Document::load_mem(bytes).ok()?);
    let pages = doc.get_pages();
    let page_id = *pages.get(&(page.max(1) as u32))?;
    let (full_width, full_height) = pdf_page_size(&doc, page_id)?;
    let trim = [
        trim[0] as f64 / 100.0,
        trim[1] as f64 / 100.0,
        trim[2] as f64 / 100.0,
        trim[3] as f64 / 100.0,
    ];
    let w = (full_width - trim[0] - trim[2]).max(1.0);
    let h = (full_height - trim[1] - trim[3]).max(1.0);
    // pdfTeX's \pdfrefximage reports natural sizes on a 65781.598sp/bp
    // grid (slightly below the nominal 65781.76); using the nominal factor
    // shifts every included glyph by ~0.001pt.
    const PDF_BP_SP: f64 = 65781.598 / 65536.0;
    Some(ImageData::Pdf {
        doc,
        source_path: path.to_string(),
        page: page.max(1),
        width: w * PDF_BP_SP,
        height: h * PDF_BP_SP,
        full_width,
        full_height,
        trim,
    })
}

pub fn pdf_page_size(doc: &lopdf::Document, page_id: lopdf::ObjectId) -> Option<(f64, f64)> {
    let bbox = inherited_box(doc, page_id, b"CropBox")
        .or_else(|| inherited_box(doc, page_id, b"MediaBox"))?;
    let (w, h) = ((bbox[2] - bbox[0]).abs(), (bbox[3] - bbox[1]).abs());
    if w <= 0.0 || h <= 0.0 {
        return None;
    }
    Some((w, h))
}

pub fn inherited_box(
    doc: &lopdf::Document,
    page_id: lopdf::ObjectId,
    key: &[u8],
) -> Option<[f64; 4]> {
    let mut id = page_id;
    for _ in 0..32 {
        let dict = doc.get_dictionary(id).ok()?;
        if let Ok(obj) = dict.get(key) {
            let obj = doc.dereference(obj).map(|(_, o)| o).ok()?;
            if let Ok(array) = obj.as_array() {
                if array.len() >= 4 {
                    let n: Vec<f64> = array
                        .iter()
                        .take(4)
                        .filter_map(|o| match o {
                            lopdf::Object::Integer(i) => Some(*i as f64),
                            lopdf::Object::Real(f) => Some(*f as f64),
                            _ => None,
                        })
                        .collect();
                    if n.len() == 4 {
                        return Some([n[0], n[1], n[2], n[3]]);
                    }
                }
            }
        }
        let parent = dict.get(b"Parent").ok()?.as_reference().ok()?;
        id = parent;
    }
    None
}

fn decode_png(bytes: &[u8], trim: [i32; 4]) -> Option<ImageData> {
    use png::{ColorType, Transformations};
    let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    decoder.set_transformations(Transformations::EXPAND | Transformations::STRIP_16);
    let mut reader = decoder.read_info().ok()?;
    let mut buf = vec![0u8; reader.output_buffer_size()?];
    let info = reader.next_frame(&mut buf).ok()?;
    let (w, h) = (info.width, info.height);
    let data = &buf[..info.buffer_size()];
    let (rgb, alpha) = match info.color_type {
        ColorType::Rgb => (data.to_vec(), None),
        ColorType::Rgba => {
            let mut rgb = Vec::with_capacity(data.len() / 4 * 3);
            let mut a = Vec::with_capacity(data.len() / 4);
            for px in data.chunks_exact(4) {
                rgb.extend_from_slice(&px[..3]);
                a.push(px[3]);
            }
            (rgb, Some(a))
        }
        ColorType::Grayscale => {
            let mut rgb = Vec::with_capacity(data.len() * 3);
            for v in data {
                rgb.extend_from_slice(&[*v, *v, *v]);
            }
            (rgb, None)
        }
        ColorType::GrayscaleAlpha => {
            let mut rgb = Vec::with_capacity(data.len() / 2 * 3);
            let mut a = Vec::with_capacity(data.len() / 2);
            for px in data.chunks_exact(2) {
                rgb.extend_from_slice(&[px[0], px[0], px[0]]);
                a.push(px[1]);
            }
            (rgb, Some(a))
        }
        ColorType::Indexed => return None,
    };
    let (rgb, alpha, w, h) = crop_raster(rgb, alpha, w, h, trim);
    Some(ImageData::Raster {
        rgb: Arc::from(rgb),
        alpha: alpha.map(Arc::from),
        width: w,
        height: h,
        dpi: png_dpi(bytes),
    })
}

fn crop_raster(
    rgb: Vec<u8>,
    alpha: Option<Vec<u8>>,
    width: u32,
    height: u32,
    trim: [i32; 4],
) -> (Vec<u8>, Option<Vec<u8>>, u32, u32) {
    if trim == [0, 0, 0, 0] || width == 0 || height == 0 {
        return (rgb, alpha, width, height);
    }
    let left = (trim[0] as f64 / 100.0).round().max(0.0) as u32;
    let bottom = (trim[1] as f64 / 100.0).round().max(0.0) as u32;
    let right = (trim[2] as f64 / 100.0).round().max(0.0) as u32;
    let top = (trim[3] as f64 / 100.0).round().max(0.0) as u32;
    let x0 = left.min(width.saturating_sub(1));
    let x1 = width.saturating_sub(right).max(x0 + 1).min(width);
    let y0 = top.min(height.saturating_sub(1));
    let y1 = height.saturating_sub(bottom).max(y0 + 1).min(height);
    let nw = x1 - x0;
    let nh = y1 - y0;
    if nw == width && nh == height {
        return (rgb, alpha, width, height);
    }
    let mut out = Vec::with_capacity((nw * nh * 3) as usize);
    let mut out_a = alpha
        .as_ref()
        .map(|_| Vec::with_capacity((nw * nh) as usize));
    for y in y0..y1 {
        let start = ((y * width + x0) * 3) as usize;
        let end = start + (nw * 3) as usize;
        out.extend_from_slice(&rgb[start..end]);
        if let (Some(src), Some(dst)) = (&alpha, &mut out_a) {
            let a0 = (y * width + x0) as usize;
            dst.extend_from_slice(&src[a0..a0 + nw as usize]);
        }
    }
    (out, out_a, nw, nh)
}

fn decode_jpeg(bytes: &[u8], trim: [i32; 4]) -> Option<ImageData> {
    use jpeg_decoder::PixelFormat;
    let mut decoder = jpeg_decoder::Decoder::new(std::io::Cursor::new(bytes));
    decoder.read_info().ok()?;
    let info = decoder.info()?;
    let components = match info.pixel_format {
        PixelFormat::L8 | PixelFormat::L16 => 1,
        PixelFormat::RGB24 => 3,
        PixelFormat::CMYK32 => 4,
    };
    if trim == [0, 0, 0, 0] {
        // Keep the original DCT stream; PDF supports it directly.
        return Some(ImageData::Jpeg {
            data: Arc::from(bytes.to_vec()),
            width: info.width as u32,
            height: info.height as u32,
            components,
            dpi: jpeg_dpi(bytes),
        });
    }
    if components == 4 {
        return None;
    }
    let pixels = decoder.decode().ok()?;
    let mut rgb = Vec::with_capacity(info.width as usize * info.height as usize * 3);
    if components == 1 {
        if matches!(info.pixel_format, PixelFormat::L16) {
            for px in pixels.chunks_exact(2) {
                rgb.extend_from_slice(&[px[0], px[0], px[0]]);
            }
        } else {
            for v in &pixels {
                rgb.extend_from_slice(&[*v, *v, *v]);
            }
        }
    } else {
        rgb = pixels;
    }
    let (rgb, alpha, w, h) = crop_raster(rgb, None, info.width as u32, info.height as u32, trim);
    Some(ImageData::Raster {
        rgb: Arc::from(rgb),
        alpha: alpha.map(Arc::from),
        width: w,
        height: h,
        dpi: jpeg_dpi(bytes),
    })
}

fn png_dpi(bytes: &[u8]) -> f64 {
    let mut i = 8usize;
    while i + 12 <= bytes.len() {
        let len = u32::from_be_bytes([bytes[i], bytes[i + 1], bytes[i + 2], bytes[i + 3]]) as usize;
        let kind = &bytes[i + 4..i + 8];
        if kind == b"pHYs" && i + 8 + 9 <= bytes.len() {
            let x = u32::from_be_bytes([bytes[i + 8], bytes[i + 9], bytes[i + 10], bytes[i + 11]])
                as f64;
            let unit = bytes[i + 16];
            if unit == 1 && x > 0.0 {
                return x * 0.0254;
            }
        }
        if kind == b"IDAT" || kind == b"IEND" {
            break;
        }
        i += 12 + len;
    }
    72.0
}

fn jpeg_dpi(bytes: &[u8]) -> f64 {
    if bytes.len() < 18 || bytes[0] != 0xFF || bytes[1] != 0xD8 {
        return 72.0;
    }
    let mut i = 2usize;
    while i + 4 <= bytes.len() {
        if bytes[i] != 0xFF {
            break;
        }
        let marker = bytes[i + 1];
        if marker == 0xD8 || marker == 0x01 || (0xD0..=0xD7).contains(&marker) {
            i += 2;
            continue;
        }
        let len = u16::from_be_bytes([bytes[i + 2], bytes[i + 3]]) as usize;
        if marker == 0xE0 && i + 4 + 12 <= bytes.len() && &bytes[i + 4..i + 9] == b"JFIF\0" {
            let units = bytes[i + 11];
            let x = u16::from_be_bytes([bytes[i + 12], bytes[i + 13]]) as f64;
            if x > 0.0 {
                return match units {
                    1 => x,
                    2 => x * 2.54,
                    _ => 72.0,
                };
            }
        }
        if marker == 0xDA {
            break;
        }
        i += 2 + len;
    }
    72.0
}

pub fn collect_document_images(doc: &Document) -> Vec<ImageKey> {
    let mut out = Vec::new();
    collect_images_in_blocks(&doc.blocks, &mut out);
    for foot in &doc.footnotes {
        collect_images_in_blocks(&foot.blocks, &mut out);
    }
    out
}
