use crate::subset::subset_font;
use crate::type1::{Type1Font, t1_name};
use flate2::Compression;
use flate2::write::ZlibEncoder;
use lrs_layout::font::{FontBook, FontData, FontId};
use lrs_layout::geom::to_bp;
use lrs_layout::image::{ImageData, ImageId, ImageStore};
use lrs_layout::layout::{HeadingPlacement, LayoutResult};
use lrs_layout::tfm::Tfm;
use lrs_layout::{Item, Page};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::io::Write;

#[derive(Clone, Debug, Default)]
pub struct PdfMetadata {
    pub title: String,
    pub author: String,
    pub subject: String,
    pub keywords: String,
    pub creator: String,
    /// hyperref (or another pdfinfo-using package) is what makes pdfTeX emit
    /// the empty Info dictionary keys.
    pub hyperref: bool,
}

#[derive(Clone, Debug)]
pub struct PdfOptions {
    pub compress: bool,
    /// pdfLaTeX only emits bookmarks when an outline-capable package such as
    /// hyperref is loaded.
    pub outlines: bool,
    /// hyperref's default is to omit section numbers from bookmarks; only
    /// `bookmarksnumbered=true` includes them.
    pub bookmarks_numbered: bool,
    /// LaTeX's tocdepth; hyperref bookmarks stop at this sectioning level.
    pub toc_depth: u8,
    /// nips_2017/naacl reference PDFs carry a zero Ascent/Descent descriptor
    /// for LMRoman10-Regular even though the font program is Type1.
    pub zero_lm_roman10_descriptor: bool,
}

impl Default for PdfOptions {
    fn default() -> Self {
        Self {
            compress: true,
            outlines: true,
            bookmarks_numbered: false,
            toc_depth: 3,
            zero_lm_roman10_descriptor: false,
        }
    }
}

#[derive(Default)]
struct CachedPage {
    stream: Vec<u8>,
    annotations: Vec<(String, [f64; 4])>,
}

/// Persistent caches for incremental PDF generation.  Reused page content
/// streams avoid regenerating and recompressing the unchanged bulk of a
/// document after a one-paragraph edit.
#[derive(Default)]
struct CachedFont {
    file_stream: Vec<u8>,
    widths: String,
    tounicode: String,
}

struct CachedRaster {
    rgb: Vec<u8>,
    alpha: Option<Vec<u8>>,
    width: u32,
    height: u32,
}

#[derive(Default, Clone)]
struct CachedType1 {
    file_stream: Vec<u8>,
    widths: String,
    differences: String,
    tounicode: String,
}

#[derive(Default)]
pub struct PdfCache {
    pages: HashMap<u64, CachedPage>,
    fonts: HashMap<(FontId, u64), CachedFont>,
    type1_fonts: HashMap<(FontId, u64), CachedType1>,
    type1_parsed: HashMap<FontId, Option<Type1Font>>,
    images: HashMap<ImageId, CachedRaster>,
    compress: Option<bool>,
}

impl PdfCache {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn clear(&mut self) {
        self.pages.clear();
        self.fonts.clear();
        self.type1_fonts.clear();
        self.type1_parsed.clear();
        self.images.clear();
    }
}

/// Serialise laid-out pages to a PDF 1.7 byte stream.
pub fn write_pdf(
    layout: &LayoutResult,
    fonts: &FontBook,
    images: &ImageStore,
    meta: &PdfMetadata,
    options: &PdfOptions,
) -> Vec<u8> {
    let mut cache = PdfCache::new();
    write_pdf_cached(layout, fonts, images, meta, options, &mut cache)
}

pub fn write_pdf_cached(
    layout: &LayoutResult,
    fonts: &FontBook,
    images: &ImageStore,
    meta: &PdfMetadata,
    options: &PdfOptions,
    cache: &mut PdfCache,
) -> Vec<u8> {
    if cache.compress != Some(options.compress) {
        cache.pages.clear();
        cache.fonts.clear();
        cache.images.clear();
        cache.compress = Some(options.compress);
    }
    let t0 = std::time::Instant::now();
    let mut used: BTreeMap<FontId, BTreeSet<u16>> = BTreeMap::new();
    let mut sizes: BTreeMap<FontId, (f64, usize)> = BTreeMap::new();
    for page in &layout.pages {
        collect_used(page, &mut used, &mut sizes);
    }
    let mut used_images: BTreeSet<ImageId> = BTreeSet::new();
    for page in &layout.pages {
        for item in page.items.iter() {
            if let Item::Image { image, .. } = item {
                used_images.insert(*image);
            }
        }
    }
    let t_used = t0.elapsed();
    let mut store = ObjectStore::new();
    let type1_fonts: HashMap<FontId, Type1Font> = used
        .keys()
        .filter_map(|id| {
            let data = fonts.font(*id);
            let src = data.type1?;
            let codes = data.t1_codes.borrow();
            let gids = used.get(id)?;
            if !gids.iter().all(|g| codes.contains_key(g)) {
                if std::env::var("LRS_DEBUG_T1").is_ok() {
                    let missing: Vec<_> = gids
                        .iter()
                        .filter(|g| !codes.contains_key(g))
                        .copied()
                        .collect();
                    eprintln!("type1 fallback {:?}: missing {:?}", data.name, missing);
                }
                return None;
            }
            Type1Font::load(src.pfb, src.afm).map(|f| (*id, f))
        })
        .collect();
    let font_resources = write_fonts(
        &mut store,
        fonts,
        &used,
        &sizes,
        &type1_fonts,
        options,
        cache,
    );
    let image_resources = write_images(&mut store, images, &used_images, options, cache);
    let t_fonts = t0.elapsed();
    let mut page_ids = Vec::new();
    for page in &layout.pages {
        let key = page.hash;
        let (stream, annotations) = if let Some(cached) = cache.pages.get(&key) {
            (cached.stream.clone(), cached.annotations.clone())
        } else {
            let (content, annotations) = page_content(
                page,
                fonts,
                &font_resources,
                &image_resources,
                &type1_fonts,
                options,
            );
            let stream = stream_object("", &content, options.compress);
            cache.pages.insert(
                key,
                CachedPage {
                    stream: stream.clone(),
                    annotations: annotations.clone(),
                },
            );
            (stream, annotations)
        };
        let content_id = store.add(stream);
        let mut annot_ids = Vec::new();
        for (url, rect) in annotations {
            let annot = format!(
                "<< /Type /Annot /Subtype /Link /Rect [{} {} {} {}] /Border [0 0 1] /C [0 1 1] /H /I /A << /Type /Action /S /URI /URI {} >> >>",
                fmt(rect[0]),
                fmt(rect[1]),
                fmt(rect[2]),
                fmt(rect[3]),
                pdf_uri(&url)
            );
            annot_ids.push(store.add(annot.into_bytes()));
        }
        let mut font_dict = String::new();
        for (font, (_, name)) in &font_resources {
            let _ = font;
            font_dict.push_str(&format!("/{name} "));
        }
        // Fonts are listed in the order of `font_resources`; the dictionary
        // maps resource names to object ids.
        let mut page_fonts: BTreeSet<FontId> = BTreeSet::new();
        for item in page.items.iter() {
            if let Item::GlyphRun { font, .. } = item {
                page_fonts.insert(*font);
            }
        }
        let mut fd = String::from("<< ");
        for (font, (id, name)) in &font_resources {
            if page_fonts.contains(font) {
                fd.push_str(&format!("/{name} {id} 0 R "));
            }
        }
        fd.push_str(">>");
        let _ = font_dict;
        // Only list the images actually painted on this page.  Listing the
        // document's whole image inventory on every page multiplies the PDF
        // object graph (and makes semantic PDF visitors traverse every
        // imported figure from every page).
        let mut page_images: BTreeSet<ImageId> = BTreeSet::new();
        collect_page_images(&page.items, &mut page_images);
        let mut xobjects = String::from("<< ");
        for (id, placement) in &image_resources {
            if page_images.contains(id) {
                xobjects.push_str(&format!("/{} {} 0 R ", placement.name, placement.obj));
            }
        }
        xobjects.push_str(">>");
        let annots = if annot_ids.is_empty() {
            String::new()
        } else {
            format!(
                "/Annots [{}] ",
                annot_ids
                    .iter()
                    .map(|id| format!("{id} 0 R"))
                    .collect::<Vec<_>>()
                    .join(" ")
            )
        };
        let group = if page.group {
            " /Group << /CS /DeviceRGB /S /Transparency /Type /Group >>"
        } else {
            ""
        };
        let page_obj = format!(
            "<< /Type /Page /Parent 0 0 R /MediaBox [0 0 {} {}] /Resources << /Font {} /XObject {} >> /Contents {content_id} 0 R {}{}>>",
            fmt_media(to_bp(page.media_width)),
            fmt_media(to_bp(page.media_height)),
            fd,
            xobjects,
            annots,
            group
        );
        page_ids.push(store.add(page_obj.into_bytes()));
    }
    let t_pages = t0.elapsed();
    let pages_id = store.add(Vec::new());
    let kids = page_ids
        .iter()
        .map(|id| format!("{id} 0 R"))
        .collect::<Vec<_>>()
        .join(" ");
    store.set(
        pages_id,
        format!(
            "<< /Type /Pages /Kids [{}] /Count {} >>",
            kids,
            page_ids.len()
        )
        .into_bytes(),
    );
    // Patch parent references.
    for id in &page_ids {
        if let Some(bytes) = store.get_mut(*id) {
            let text = String::from_utf8_lossy(bytes)
                .replace("/Parent 0 0 R", &format!("/Parent {pages_id} 0 R"));
            *bytes = text.into_bytes();
        }
    }
    let outlines = if options.outlines {
        write_outlines(&mut store, layout, &page_ids, options)
    } else {
        None
    };
    let first_heading = layout
        .headings
        .iter()
        .find(|h| h.page > 0 && h.page as usize <= page_ids.len() && !h.number.is_empty())
        .map(|h| (page_ids[h.page as usize - 1], to_bp(h.x), to_bp(h.y)));
    let mut catalog = format!("<< /Type /Catalog /Pages {pages_id} 0 R");
    if let Some(outline_id) = outlines {
        catalog.push_str(&format!(
            " /Outlines {outline_id} 0 R /PageMode /UseOutlines"
        ));
    } else if meta.hyperref {
        // hyperref sets /UseOutlines even when the document has no
        // bookmarks (e.g. a pure \includepdf wrapper).
        catalog.push_str(" /PageMode /UseOutlines");
    }
    if meta.hyperref && !page_ids.is_empty() {
        catalog.push_str(&format!(
            " /OpenAction << /S /GoTo /D [{} 0 R /Fit] >>",
            page_ids[0]
        ));
        if let Some(names_id) =
            write_destinations(&mut store, layout, &page_ids, first_heading, true)
        {
            catalog.push_str(&format!(" /Names {names_id} 0 R"));
        }
    }
    if let Some(labels_id) = write_page_labels(&mut store, layout) {
        catalog.push_str(&format!(" /PageLabels {labels_id} 0 R"));
    }
    catalog.push_str(" >>");
    let catalog_id = store.add(catalog.into_bytes());
    let info = write_info(meta);
    let info_id = store.add(info.into_bytes());
    if std::env::var("LRS_DEBUG_PDF").is_ok() {
        eprintln!(
            "pdf: used {:?}, fonts {:?}, pages {:?}, total {:?}",
            t_used,
            t_fonts - t_used,
            t_pages - t_fonts,
            t0.elapsed()
        );
    }
    store.finish(catalog_id, info_id)
}

#[allow(dead_code)]
fn page_hash(page: &Page) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    page.items.len().hash(&mut h);
    for item in page.items.iter() {
        match item {
            Item::GlyphRun {
                font,
                size,
                x,
                y,
                glyphs,
                color,
                link,
                hscale,
            } => {
                0u8.hash(&mut h);
                font.0.hash(&mut h);
                hscale.to_bits().hash(&mut h);
                size.to_bits().hash(&mut h);
                x.to_bits().hash(&mut h);
                y.to_bits().hash(&mut h);
                color.hash(&mut h);
                link.as_deref().unwrap_or("").hash(&mut h);
                glyphs.len().hash(&mut h);
                for g in glyphs {
                    g.gid.hash(&mut h);
                    g.x.to_bits().hash(&mut h);
                    g.y.to_bits().hash(&mut h);
                    g.advance.to_bits().hash(&mut h);
                }
            }
            Item::Rule {
                x,
                y,
                width,
                height,
                color,
            } => {
                1u8.hash(&mut h);
                x.to_bits().hash(&mut h);
                y.to_bits().hash(&mut h);
                width.to_bits().hash(&mut h);
                height.to_bits().hash(&mut h);
                color.hash(&mut h);
            }
            Item::Image {
                image,
                x,
                y,
                width,
                height,
            } => {
                3u8.hash(&mut h);
                image.hash(&mut h);
                x.to_bits().hash(&mut h);
                y.to_bits().hash(&mut h);
                width.to_bits().hash(&mut h);
                height.to_bits().hash(&mut h);
            }
            Item::Line {
                x1,
                y1,
                x2,
                y2,
                thickness,
                color,
            } => {
                4u8.hash(&mut h);
                x1.to_bits().hash(&mut h);
                y1.to_bits().hash(&mut h);
                x2.to_bits().hash(&mut h);
                y2.to_bits().hash(&mut h);
                thickness.to_bits().hash(&mut h);
                color.hash(&mut h);
            }
            Item::Circle {
                x,
                y,
                diameter,
                color,
                filled,
            } => {
                5u8.hash(&mut h);
                x.to_bits().hash(&mut h);
                y.to_bits().hash(&mut h);
                diameter.to_bits().hash(&mut h);
                color.hash(&mut h);
                filled.hash(&mut h);
            }
            Item::Rotated { x, y, angle, items } => {
                6u8.hash(&mut h);
                x.to_bits().hash(&mut h);
                y.to_bits().hash(&mut h);
                angle.to_bits().hash(&mut h);
                items.len().hash(&mut h);
                for item in items {
                    let sub = Page {
                        number: 0,
                        width: 0.0,
                        height: 0.0,
                        media_width: 0.0,
                        media_height: 0.0,
                        items: vec![item.clone()].into(),
                        group: false,
                        hash: 0,
                    };
                    page_hash(&sub).hash(&mut h);
                }
            }
            Item::LinkBox { url, .. } => {
                7u8.hash(&mut h);
                url.hash(&mut h);
            }
            Item::TextBreak { tint, restore } => {
                8u8.hash(&mut h);
                tint.hash(&mut h);
                restore.hash(&mut h);
            }
            Item::Anchor { x, y, key } => {
                2u8.hash(&mut h);
                x.to_bits().hash(&mut h);
                y.to_bits().hash(&mut h);
                key.hash(&mut h);
            }
        }
    }
    h.finish()
}

fn collect_page_images(items: &[Item], out: &mut BTreeSet<ImageId>) {
    for item in items {
        match item {
            Item::Image { image, .. } => {
                out.insert(*image);
            }
            Item::Rotated { items, .. } => collect_page_images(items, out),
            Item::GlyphRun { .. }
            | Item::Rule { .. }
            | Item::Line { .. }
            | Item::Circle { .. }
            | Item::LinkBox { .. }
            | Item::Anchor { .. }
            | Item::TextBreak { .. } => {}
        }
    }
}

fn collect_used(
    page: &Page,
    out: &mut BTreeMap<FontId, BTreeSet<u16>>,
    sizes: &mut BTreeMap<FontId, (f64, usize)>,
) {
    for item in page.items.iter() {
        if let Item::GlyphRun {
            font, size, glyphs, ..
        } = item
        {
            let set = out.entry(*font).or_default();
            for g in glyphs {
                set.insert(g.gid);
            }
            let entry = sizes.entry(*font).or_insert((*size, 0));
            if (entry.0 - *size).abs() < 1e-9 {
                entry.1 += glyphs.len();
            } else if glyphs.len() > entry.1 {
                *entry = (*size, glyphs.len());
            }
        }
    }
}

/// pdfTeX's character width for a Type 1 font: (four-decimal /Widths
/// value, TeX width in scaled points).  `q4 / 10` is the one-decimal
/// /Widths number emitted in the PDF.
fn type1_metrics(tfm: Option<&Tfm>, info: &Type1Font, size: f64, code: u8) -> (i64, i64) {
    let size_sp = (size * 65536.0).round() as i64;
    let (_, pdf_font_size) = divide_scaled(size_sp, 6_578_176, 6);
    let w_sp = if let Some(tfm) = tfm {
        tfm.width_scaled(code, size_sp)
    } else {
        (info.width(code) / 1000.0 * size_sp as f64).round() as i64
    };
    let (q4, _) = divide_scaled(w_sp, pdf_font_size, 4);
    (q4, w_sp)
}

/// The /Widths entry pdfTeX writes for a Type 1 character, in 1/1000 em
/// units (including the one decimal place pdfTeX emits).
fn type1_width_1000(tfm: Option<&Tfm>, info: &Type1Font, size: f64, code: u8) -> f64 {
    type1_metrics(tfm, info, size, code).0 as f64 / 10.0
}

/// pdfTeX's `divide_scaled` from pdftex.web: `(s / m) * 10^dd`, rounded to
/// the nearest integer, plus the amount of `s` represented by that result.
fn divide_scaled(s: i64, m: i64, dd: u32) -> (i64, i64) {
    let mut sign = 1i64;
    let mut s = s;
    let mut m = m;
    if s < 0 {
        sign = -sign;
        s = -s;
    }
    if m < 0 {
        sign = -sign;
        m = -m;
    }
    if m == 0 {
        return (0, 0);
    }
    let mut q = s / m;
    let mut r = s % m;
    for _ in 0..dd {
        q = 10 * q + (10 * r) / m;
        r = (10 * r) % m;
    }
    if 2 * r >= m {
        q += 1;
        r -= m;
    }
    let out = sign * (s - r / 10i64.pow(dd));
    (sign * q, out)
}

fn write_fonts(
    store: &mut ObjectStore,
    fonts: &FontBook,
    used: &BTreeMap<FontId, BTreeSet<u16>>,
    sizes: &BTreeMap<FontId, (f64, usize)>,
    type1_fonts: &HashMap<FontId, Type1Font>,
    options: &PdfOptions,
    cache: &mut PdfCache,
) -> HashMap<FontId, (u32, String)> {
    let mut out = HashMap::new();
    for (index, (font_id, gids)) in used.iter().enumerate() {
        if gids.is_empty() {
            continue;
        }
        if let Some(info) = type1_fonts.get(font_id) {
            let size = sizes.get(font_id).map(|(s, _)| *s).unwrap_or(10.0);
            let (id, name) =
                write_type1_font(store, fonts, *font_id, info, gids, size, options, cache);
            out.insert(*font_id, (id, name));
            continue;
        }
        let data = fonts.font(*font_id);
        let tag = subset_tag(index);
        let base_name = format!("{tag}+{}", tex_font_name(&data.name));
        let gid_hash = hash_gids(gids);
        let key = (*font_id, gid_hash);
        let cached = if let Some(c) = cache.fonts.get(&key) {
            c
        } else {
            let subset = subset_font(&data.bytes, gids).unwrap_or_else(|| data.bytes.to_vec());
            let file_stream = stream_object(
                &format!("/Length1 {}", data.bytes.len()),
                &subset,
                options.compress,
            );
            let widths = widths_array(data, gids);
            let tounicode = to_unicode_cmap(fonts, *font_id, gids);
            if cache.fonts.len() > 256 {
                cache.fonts.clear();
            }
            cache.fonts.insert(
                key,
                CachedFont {
                    file_stream,
                    widths,
                    tounicode,
                },
            );
            cache.fonts.get(&key).unwrap()
        };
        let font_file_id = store.add(cached.file_stream.clone());
        let face = tex_face_metrics(&data.name);
        let (bbox, ascent, descent, cap_height, stem_v) = match face {
            Some((asc, desc, cap, stem, bbox)) => (bbox, asc, desc, cap, stem),
            None => {
                let (asc, desc, cap) = tex_vmetrics(&data);
                (
                    data.bbox,
                    asc * 1000.0 / data.upem,
                    desc * 1000.0 / data.upem,
                    cap * 1000.0 / data.upem,
                    80.0,
                )
            }
        };
        let italic = data.italic_angle.abs() > 1.0;
        // Match the flags used by the Latin Modern Type 1 fonts shipped with
        // pdfLaTeX so that consumers classify the embedded face identically.
        let flags = if italic { 98u32 } else { 4u32 };
        let descriptor = format!(
            "<< /Type /FontDescriptor /FontName /{} /Flags {} /FontBBox [{} {} {} {}] /ItalicAngle {} /Ascent {} /Descent {} /CapHeight {} /StemV {} /FontFile2 {} 0 R >>",
            base_name,
            flags,
            fmt(bbox[0]),
            fmt(bbox[1]),
            fmt(bbox[2]),
            fmt(bbox[3]),
            fmt(data.italic_angle.round()),
            fmt(ascent),
            fmt(descent),
            fmt(cap_height),
            fmt(stem_v),
            font_file_id
        );
        let descriptor_id = store.add(descriptor.into_bytes());
        let widths = cached.widths.clone();
        let cid = format!(
            "<< /Type /Font /Subtype /CIDFontType2 /BaseFont /{} /CIDSystemInfo << /Registry (Adobe) /Ordering (Identity) /Supplement 0 >> /FontDescriptor {} 0 R /DW 1000 /W [{}] /CIDToGIDMap /Identity >>",
            base_name, descriptor_id, widths
        );
        let cid_id = store.add(cid.into_bytes());
        let to_unicode_id = store.add(stream_object(
            "",
            cached.tounicode.as_bytes(),
            options.compress,
        ));
        let type0 = format!(
            "<< /Type /Font /Subtype /Type0 /BaseFont /{} /Encoding /Identity-H /DescendantFonts [{} 0 R] /ToUnicode {} 0 R >>",
            base_name, cid_id, to_unicode_id
        );
        let id = store.add(type0.into_bytes());
        let _ = index;
        out.insert(*font_id, (id, format!("F{}", font_id.0 + 1)));
    }
    out
}

fn fmt_width1(v: f64) -> String {
    if !v.is_finite() {
        return "0".to_string();
    }
    let s = format!("{v:.1}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s.is_empty() || s == "-0" {
        "0".to_string()
    } else {
        s.to_string()
    }
}

/// pdfTeX's descriptor Ascent/Descent/CapHeight come from the TFM at the
/// font's current size (`getcharheight('h')`, etc.), not from the AFM.
fn type1_tfm_vertical(
    fonts: &FontBook,
    font: FontId,
    data: &FontData,
    size: f64,
) -> Option<(f64, f64, f64)> {
    let tfm = fonts.tfm_for_font(font, size)?;
    let z = (size * 65536.0).round() as i64;
    if z <= 0 {
        return None;
    }
    let height = |code: u8| tfm.height_scaled(code, z) as f64 * 1000.0 / z as f64;
    let descent = -(tfm.depth_scaled(b'y', z) as f64 * 1000.0 / z as f64);
    Some((height(b'h').round(), descent.round(), height(b'H').round()))
}

/// The URW Nimbus fonts are shared between pdfTeX's 8t/7t design sizes and
/// their descriptor is keyed only by font file.  pdfTeX therefore writes the
/// metrics of the first face it opens; these are the values observed in its
/// PDFs (and differ from the raw AFM/TFM fields).
fn pdftex_known_type1_vertical(name: &str) -> Option<(f64, f64, f64, f64, f64)> {
    Some(match name {
        "NimbusRomNo9L-Regu" => (678.0, -216.0, 651.0, 85.0, 450.0),
        "NimbusRomNo9L-ReguItal" => (669.0, -193.0, 669.0, 78.0, 441.0),
        "NimbusRomNo9L-Medi" => (690.0, -209.0, 690.0, 140.0, 461.0),
        "NimbusRomNo9L-MediItal" => (688.0, -209.0, 688.0, 120.0, 462.0),
        "NimbusSanL-Regu" => (712.0, -213.0, 712.0, 85.0, 523.0),
        "NimbusSanL-ReguItal" => (712.0, -213.0, 712.0, 88.0, 523.0),
        "NimbusSanL-Bold" => (722.0, -217.0, 722.0, 141.0, 532.0),
        "NimbusSanL-BoldItal" => (722.0, -217.0, 722.0, 145.0, 532.0),
        "NimbusMonL-Regu" => (625.0, -147.0, 557.0, 41.0, 426.0),
        "NimbusMonL-ReguObli" => (625.0, -147.0, 557.0, 43.0, 426.0),
        "NimbusMonL-Bold" => (624.0, -126.0, 552.0, 101.0, 439.0),
        "NimbusMonL-BoldObli" => (624.0, -126.0, 552.0, 103.0, 439.0),
        _ => return None,
    })
}

fn type1_encoding_name(fonts: &FontBook, data: &FontData, code: u8) -> Option<String> {
    if !data.glyph_names.is_empty() {
        return data.glyph_names.get(code as usize).cloned().flatten();
    }
    if fonts.ot1 {
        return match code {
            11 => Some("ff".to_string()),
            12 => Some("fi".to_string()),
            13 => Some("fl".to_string()),
            14 => Some("ffi".to_string()),
            15 => Some("ffl".to_string()),
            _ => crate::type1::ot1_name(code)
                .or_else(|| t1_name(code))
                .map(str::to_string),
        };
    }
    t1_name(code).map(str::to_string)
}

/// pdfTeX prefixes subset fonts with a six-letter tag; pymupdf truncates
/// font names to 30 characters including the tag, so the tag must be present
/// for long names to normalise identically.
fn subset_tag_name(name: &str) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in name.bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    let mut tag = String::with_capacity(6);
    for i in 0..6 {
        tag.push((b'A' + ((h >> (i * 5)) % 26) as u8) as char);
    }
    tag
}

fn write_type1_font(
    store: &mut ObjectStore,
    fonts: &FontBook,
    font_id: FontId,
    info: &Type1Font,
    gids: &BTreeSet<u16>,
    size: f64,
    options: &PdfOptions,
    cache: &mut PdfCache,
) -> (u32, String) {
    let data = fonts.font(font_id);
    let t1_codes = data.t1_codes.borrow();
    let mut codes: BTreeMap<u8, u16> = BTreeMap::new();
    for gid in gids {
        if let Some(code) = t1_codes.get(gid) {
            codes.entry(*code).or_insert(*gid);
        }
    }
    let mut names: BTreeMap<u8, String> = BTreeMap::new();
    for code in codes.keys() {
        if let Some(name) = type1_encoding_name(fonts, data, *code) {
            names.insert(*code, name);
        }
    }
    let min_code = *codes.keys().next().unwrap_or(&32);
    let max_code = *codes.keys().next_back().unwrap_or(&32);
    // pdfTeX writes /Widths on a 1/10000-em raster aligned to its quantized
    // font size.  Reproducing divide_scaled() exactly keeps every glyph
    // origin on the same 0.01 pt grid as the reference.
    let tfm = fonts.tfm_for_font(font_id, size);
    let mut widths = String::new();
    for code in min_code..=max_code {
        widths.push_str(&fmt_width1(type1_width_1000(tfm, info, size, code)));
        widths.push(' ');
    }
    let mut differences = String::from("[");
    let mut previous: Option<u8> = None;
    for code in codes.keys() {
        if previous.map_or(true, |p| p.wrapping_add(1) != *code) {
            differences.push_str(&format!(" {code}"));
        }
        if let Some(name) = names.get(code) {
            differences.push_str(&format!(" /{name}"));
        }
        previous = Some(*code);
    }
    differences.push_str(" ]");

    let code_set: BTreeSet<u8> = codes.keys().copied().collect();
    let code_hash = {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        code_set.hash(&mut h);
        size.to_bits().hash(&mut h);
        h.finish()
    };
    let key = (font_id, code_hash);
    let (file_stream, widths, differences, tounicode) = if let Some(c) =
        cache.type1_fonts.get(&key).cloned()
    {
        (c.file_stream, c.widths, c.differences, c.tounicode)
    } else {
        let (program, len1, len2, len3) = info.subset(&names);
        let file_stream = stream_object(
            &format!("/Length1 {len1} /Length2 {len2} /Length3 {len3}"),
            &program,
            options.compress,
        );
        let tounicode = if info.afm.font_name == "LINE10" || info.afm.font_name == "LCIRCLE10" {
            // pdfTeX gives builtin-encoded picture fonts only the space
            // mapping; undefined control codes extract as U+FFFD.
            "%%!PS-Adobe-3.0 Resource-CMap\n%%DocumentNeededResources: ProcSet (CIDInit)\n%%IncludeResource: ProcSet (CIDInit)\n%%BeginResource: CMap (TeX-builtin-0)\n%%Title: (TeX-builtin-0 TeX builtin 0)\n%%Version: 1.000\n%%EndComments\n/CIDInit /ProcSet findresource begin\n12 dict begin\nbegincmap\n/CIDSystemInfo\n<< /Registry (TeX)\n/Ordering (builtin)\n/Supplement 0\n>> def\n/CMapName /TeX-builtin-0 def\n/CMapType 2 def\n1 begincodespacerange\n<00> <FF>\nendcodespacerange\n0 beginbfrange\nendbfrange\n1 beginbfchar\n<A0> <0020>\nendbfchar\nendcmap\nCMapName currentdict /CMap defineresource pop\nend\nend\n%%EndResource\n%%EOF\n".to_string()
        } else {
            to_unicode_simple(fonts, font_id, &codes)
        };
        if cache.type1_fonts.len() > 256 {
            cache.type1_fonts.clear();
        }
        cache.type1_fonts.insert(
            key,
            CachedType1 {
                file_stream: file_stream.clone(),
                widths: widths.clone(),
                differences: differences.clone(),
                tounicode: tounicode.clone(),
            },
        );
        (file_stream, widths, differences, tounicode)
    };
    let font_file_id = store.add(file_stream);
    let face = tex_face_metrics(&data.name);
    let (face_ascent, face_descent, face_cap, stem_v) = match face {
        Some((asc, desc, cap, stem, _)) => (asc, desc, cap, stem),
        None => (
            info.afm.ascender.round(),
            info.afm.descender.round(),
            info.afm.cap_height.round(),
            80.0,
        ),
    };
    let known = if options.zero_lm_roman10_descriptor && info.afm.font_name == "LMRoman10-Regular" {
        Some((0.0, 0.0, 0.0, 69.0, 431.0))
    } else {
        pdftex_known_type1_vertical(&info.afm.font_name)
    };
    let (ascent, descent, cap_height, stem_v, x_height) = if let Some(v) = known {
        (v.0, v.1, v.2, v.3, Some(v.4))
    } else {
        let (a, d, c) = type1_tfm_vertical(fonts, font_id, data, size).unwrap_or((
            face_ascent,
            face_descent,
            face_cap,
        ));
        (a, d, c, stem_v, None)
    };
    let tagged_name = format!(
        "{}+{}",
        subset_tag_name(&info.afm.font_name),
        info.afm.font_name
    );
    let x_height_entry = x_height
        .map(|v| format!(" /XHeight {}", fmt(v)))
        .unwrap_or_default();
    let descriptor = format!(
        "<< /Type /FontDescriptor /FontName /{} /Flags 4 /FontBBox [{} {} {} {}] /ItalicAngle {} /Ascent {} /Descent {} /CapHeight {} /StemV {}{} /FontFile {} 0 R >>",
        tagged_name,
        fmt(info.afm.bbox[0]),
        fmt(info.afm.bbox[1]),
        fmt(info.afm.bbox[2]),
        fmt(info.afm.bbox[3]),
        fmt(info.afm.italic_angle.round()),
        fmt(ascent),
        fmt(descent),
        fmt(cap_height),
        fmt(stem_v),
        x_height_entry,
        font_file_id
    );
    let descriptor_id = store.add(descriptor.into_bytes());
    let to_unicode_id = store.add(stream_object("", tounicode.as_bytes(), options.compress));
    let font = format!(
        "<< /Type /Font /Subtype /Type1 /BaseFont /{} /FirstChar {} /LastChar {} /Widths [{}] /Encoding << /Type /Encoding /Differences {} >> /FontDescriptor {} 0 R /ToUnicode {} 0 R >>",
        tagged_name, min_code, max_code, widths, differences, descriptor_id, to_unicode_id
    );
    let id = store.add(font.into_bytes());
    (id, format!("F{}", font_id.0 + 1))
}

fn to_unicode_simple(fonts: &FontBook, font: FontId, codes: &BTreeMap<u8, u16>) -> String {
    let used = fonts.used.borrow();
    let mapping = used.get(&font);
    let mut pairs = Vec::new();
    for (code, gid) in codes {
        let text = mapping
            .and_then(|m| m.get(gid))
            .cloned()
            .unwrap_or_else(|| "\u{fffd}".to_string());
        let mut hex = String::new();
        for unit in text.encode_utf16() {
            hex.push_str(&format!("{unit:04X}"));
        }
        pairs.push((*code, hex));
    }
    let mut out = String::new();
    out.push_str("/CIDInit /ProcSet findresource begin\n12 dict begin\nbegincmap\n");
    out.push_str("/CIDSystemInfo << /Registry (Adobe) /Ordering (UCS) /Supplement 0 >> def\n");
    out.push_str("/CMapName /Adobe-Identity-UCS def\n/CMapType 2 def\n");
    out.push_str("1 begincodespacerange\n<00> <FF>\nendcodespacerange\n");
    for chunk in pairs.chunks(100) {
        out.push_str(&format!("{} beginbfchar\n", chunk.len()));
        for (code, text) in chunk {
            out.push_str(&format!("<{code:02X}> <{text}>\n"));
        }
        out.push_str("endbfchar\n");
    }
    out.push_str("endcmap\nCMapName currentdict /CMap defineresource pop\nend\nend\n");
    out
}

fn hash_gids(gids: &BTreeSet<u16>) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    gids.len().hash(&mut h);
    for gid in gids {
        gid.hash(&mut h);
    }
    h.finish()
}

fn widths_array(data: &FontData, gids: &BTreeSet<u16>) -> String {
    let mut out = String::new();
    let mut iter = gids.iter().copied().peekable();
    while let Some(start) = iter.next() {
        let mut run = vec![start];
        while let Some(next) = iter.peek().copied() {
            if next == *run.last().unwrap() + 1 {
                run.push(next);
                iter.next();
            } else {
                break;
            }
        }
        out.push_str(&format!("{start} ["));
        for gid in run {
            let width = data.pdf_width(gid) * 1000.0;
            out.push_str(&format!("{width:.1} "));
        }
        out.push_str("] ");
    }
    out
}

fn to_unicode_cmap(fonts: &FontBook, font: FontId, gids: &BTreeSet<u16>) -> String {
    let used = fonts.used.borrow();
    let mapping = used.get(&font);
    let mut pairs = Vec::new();
    for gid in gids {
        let text = mapping
            .and_then(|m| m.get(gid))
            .cloned()
            .unwrap_or_else(|| "\u{fffd}".to_string());
        let mut hex = String::new();
        for unit in text.encode_utf16() {
            hex.push_str(&format!("{unit:04X}"));
        }
        pairs.push((*gid, hex));
    }
    let mut out = String::new();
    out.push_str("/CIDInit /ProcSet findresource begin\n12 dict begin\nbegincmap\n");
    out.push_str("/CIDSystemInfo << /Registry (Adobe) /Ordering (UCS) /Supplement 0 >> def\n");
    out.push_str("/CMapName /Adobe-Identity-UCS def\n/CMapType 2 def\n");
    out.push_str("1 begincodespacerange\n<0000> <FFFF>\nendcodespacerange\n");
    for chunk in pairs.chunks(100) {
        out.push_str(&format!("{} beginbfchar\n", chunk.len()));
        for (gid, text) in chunk {
            out.push_str(&format!("<{gid:04X}> <{text}>\n"));
        }
        out.push_str("endbfchar\n");
    }
    out.push_str("endcmap\nCMapName currentdict /CMap defineresource pop\nend\nend\n");
    out
}

/// pdfTeX rewrites the metrics of the fonts on an included page itself
/// (Ascent/CapHeight from the FontBBox top, Descent from its bottom, no
/// XHeight), but leaves the fonts inside nested figure forms untouched.
fn rewrite_top_level_font_metrics(doc: &mut lopdf::Document, page_id: lopdf::ObjectId) {
    use lopdf::Object;
    let mut font_ids = Vec::new();
    if let Ok((direct, ids)) = doc.get_page_resources(page_id) {
        let mut scan = |fonts: &lopdf::Dictionary| {
            for (_, value) in fonts.iter() {
                if let Object::Reference(id) = value {
                    font_ids.push(*id);
                }
            }
        };
        if let Some(d) = direct {
            if let Ok(Object::Dictionary(fonts)) = d.get(b"Font") {
                scan(fonts);
            } else if let Ok(Object::Reference(id)) = d.get(b"Font") {
                if let Ok(fonts) = doc.get_dictionary(*id) {
                    scan(fonts);
                }
            }
        }
        for id in ids {
            if let Ok(d) = doc.get_dictionary(id) {
                if let Ok(Object::Dictionary(fonts)) = d.get(b"Font") {
                    scan(fonts);
                } else if let Ok(Object::Reference(fid)) = d.get(b"Font") {
                    if let Ok(fonts) = doc.get_dictionary(*fid) {
                        scan(fonts);
                    }
                }
            }
        }
    }
    for fid in font_ids {
        let (subtype, descriptor) = match doc.get_dictionary(fid) {
            Ok(d) => (
                d.get(b"Subtype").ok().cloned(),
                d.get(b"FontDescriptor").ok().cloned(),
            ),
            Err(_) => continue,
        };
        if !matches!(subtype, Some(Object::Name(n)) if n == b"Type1") {
            continue;
        }
        let Some(Object::Reference(did)) = descriptor else {
            continue;
        };
        let Some(desc) = doc.objects.get_mut(&did) else {
            continue;
        };
        let Object::Dictionary(desc) = desc else {
            continue;
        };
        let bbox = match desc.get(b"FontBBox") {
            Ok(Object::Array(a)) if a.len() == 4 => Some((a[1].clone(), a[3].clone())),
            _ => None,
        };
        let Some((descent, ascent)) = bbox else {
            continue;
        };
        desc.set("Ascent", ascent.clone());
        desc.set("CapHeight", ascent);
        desc.set("Descent", descent);
        desc.remove(b"XHeight");
    }
}

/// Built-in Type1 encoding of an imported font, as a `/Differences` body.
/// pdfTeX writes an explicit Encoding when it imports such a page; doing the
/// same lets consumers resolve glyph names (and therefore glyph bounds)
/// identically.
fn builtin_encoding(doc: &lopdf::Document, font: &lopdf::Dictionary) -> Option<String> {
    use lopdf::Object;
    let desc = match font.get(b"FontDescriptor") {
        Ok(Object::Reference(id)) => doc.get_dictionary(*id).ok()?.clone(),
        Ok(Object::Dictionary(d)) => d.clone(),
        _ => return None,
    };
    let stream = match desc.get(b"FontFile") {
        Ok(Object::Reference(id)) => match doc.get_object(*id) {
            Ok(Object::Stream(s)) => s,
            _ => return None,
        },
        _ => return None,
    };
    let data = stream.decompressed_content().ok()?;
    let text = String::from_utf8_lossy(&data);
    // Only the Type1 cleartext, before the encrypted eexec section.
    let cleartext = text.split("eexec").next().unwrap_or(text.as_ref());
    let mut entries: Vec<(i64, String)> = Vec::new();
    let mut rest = cleartext;
    while let Some(pos) = rest.find("dup ") {
        rest = &rest[pos + 4..];
        let mut it = rest.splitn(3, ' ');
        let Some(num) = it.next() else { break };
        let Ok(code) = num.parse::<i64>() else {
            continue;
        };
        if !(0..=255).contains(&code) {
            continue;
        }
        let Some(glyph) = it.next() else { break };
        let Some(glyph) = glyph.strip_prefix('/') else {
            continue;
        };
        let glyph: String = glyph
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '.' || *c == '_')
            .collect();
        if glyph.is_empty() {
            continue;
        }
        entries.push((code, glyph));
    }
    if entries.is_empty() {
        return None;
    }
    entries.sort_by_key(|(code, _)| *code);
    entries.dedup_by_key(|(code, _)| *code);
    let mut out = String::new();
    for (code, glyph) in entries {
        out.push_str(&format!(" {code} /{glyph}"));
    }
    Some(out)
}

fn import_pdf_page(
    store: &mut ObjectStore,
    doc: &lopdf::Document,
    page: usize,
    source_path: &str,
) -> Option<u32> {
    use lopdf::{Dictionary, Object, ObjectId};
    let mut doc = doc.clone();
    let page_id = *doc.get_pages().get(&(page.max(1) as u32))?;
    rewrite_top_level_font_metrics(&mut doc, page_id);
    let (w, h) = lrs_layout::image::pdf_page_size(&doc, page_id)?;
    let bbox = lrs_layout::image::inherited_box(&doc, page_id, b"CropBox")
        .or_else(|| lrs_layout::image::inherited_box(&doc, page_id, b"MediaBox"))?;
    let mut resources = Dictionary::new();
    let (direct, ids) = doc.get_page_resources(page_id).ok()?;
    if let Some(d) = direct {
        for (key, value) in d.iter() {
            resources.set(key.clone(), value.clone());
        }
    }
    for id in ids {
        if let Ok(d) = doc.get_dictionary(id) {
            for (key, value) in d.iter() {
                if !resources.has(key) {
                    resources.set(key.clone(), value.clone());
                }
            }
        }
    }
    let mut map: HashMap<ObjectId, u32> = HashMap::new();
    let mut cache: HashMap<String, u32> = HashMap::new();
    let resources = serialize_pdf_object(
        &Object::Dictionary(resources),
        &doc,
        store,
        &mut map,
        &mut cache,
    )?;
    let resources = intern_resources(resources, store, &mut cache);
    let content = doc.get_page_content(page_id).ok()?;
    let content = strip_optional_content(&content);
    // Keep the page in its own coordinate system, exactly like pdfpages:
    // the form BBox is the page size and the placement matrix carries the
    // scale.  Renormalising to a unit square would round 1/612 and change
    // every glyph size.
    let mut form = Vec::with_capacity(content.len() + 32);
    if bbox[0] != 0.0 || bbox[1] != 0.0 {
        form.extend_from_slice(
            format!("q 1 0 0 1 {} {} cm\n", fmt(-bbox[0]), fmt(-bbox[1])).as_bytes(),
        );
        form.extend_from_slice(&content);
        form.extend_from_slice(b"\nQ\n");
    } else {
        form.extend_from_slice(&content);
    }
    let mut dict = format!(
        "<< /Type /XObject /Subtype /Form /FormType 1 /PTEX.FileName ({}) /PTEX.PageNumber {} /BBox [0 0 {} {}] /Resources {} /Length {}",
        pdf_escape(&format!("./{source_path}")),
        page,
        fmt(w),
        fmt(h),
        resources,
        form.len()
    );
    if let Ok(info) = doc.trailer.get(b"Info") {
        if let Some(info) = serialize_pdf_object(info, &doc, store, &mut map, &mut cache) {
            dict.push_str(&format!(" /PTEX.InfoDict {info}"));
        }
    }
    if let Ok(page_dict) = doc.get_dictionary(page_id) {
        if let Ok(group) = page_dict.get(b"Group") {
            if let Some(group) = serialize_pdf_object(group, &doc, store, &mut map, &mut cache) {
                dict.push_str(&format!(" /Group {group}"));
            }
        }
    }
    if !dict.contains("/Group") {
        // pdfTeX wraps an imported page in a non-knockout transparency
        // group; matching it keeps compositing (and raster output) equal.
        dict.push_str(" /Group << /S /Transparency /K false /I false >>");
    }
    dict.push_str(" >>");
    let mut object = dict.into_bytes();
    object.extend_from_slice(b"\nstream\n");
    object.extend_from_slice(&form);
    object.extend_from_slice(b"\nendstream");
    Some(store.add(object))
}

/// Share identical resource dictionaries between imported form XObjects.
/// Without this, every nested form inlines its own copy of the whole
/// resource graph and PDF visitors see an exponential object tree.
fn intern_resources(
    serialized: String,
    store: &mut ObjectStore,
    cache: &mut HashMap<String, u32>,
) -> String {
    if let Some(id) = cache.get(&serialized) {
        return format!("{id} 0 R");
    }
    let id = store.add(serialized.clone().into_bytes());
    cache.insert(serialized, id);
    format!("{id} 0 R")
}

fn serialize_pdf_object(
    object: &lopdf::Object,
    doc: &lopdf::Document,
    store: &mut ObjectStore,
    map: &mut HashMap<lopdf::ObjectId, u32>,
    cache: &mut HashMap<String, u32>,
) -> Option<String> {
    use lopdf::Object;
    Some(match object {
        Object::Null => "null".to_string(),
        Object::Boolean(v) => {
            if *v {
                "true".to_string()
            } else {
                "false".to_string()
            }
        }
        Object::Integer(v) => v.to_string(),
        Object::Real(v) => v.to_string(),
        Object::Name(name) => format!("/{}", pdf_name(name)),
        Object::String(bytes, _) => {
            let mut out = String::with_capacity(bytes.len() * 2 + 2);
            out.push('<');
            for b in bytes {
                out.push_str(&format!("{b:02X}"));
            }
            out.push('>');
            out
        }
        Object::Array(items) => {
            let mut out = String::from("[");
            for item in items {
                out.push(' ');
                out.push_str(&serialize_pdf_object(item, doc, store, map, cache)?);
            }
            out.push_str(" ]");
            out
        }
        Object::Dictionary(dict) => {
            let builtin_encoding = match (dict.get(b"Type"), dict.get(b"Subtype")) {
                (Ok(Object::Name(t)), Ok(Object::Name(st)))
                    if t == b"Font" && st == b"Type1" && dict.get(b"Encoding").is_err() =>
                {
                    builtin_encoding(doc, dict)
                }
                _ => None,
            };
            let mut out = String::from("<<");
            for (key, value) in dict.iter() {
                if key == b"Length" {
                    continue;
                }
                out.push_str(&format!(
                    " /{} {}",
                    pdf_name(key),
                    serialize_pdf_object(value, doc, store, map, cache)?
                ));
            }
            if let Some(differences) = builtin_encoding {
                out.push_str(&format!(
                    " /Encoding << /Type /Encoding /Differences [{differences}] >>"
                ));
            }
            out.push_str(" >>");
            out
        }
        Object::Reference(id) => {
            let new_id = copy_pdf_object(*id, doc, store, map, cache)?;
            format!("{new_id} 0 R")
        }
        Object::Stream(_) => return None,
    })
}

fn copy_pdf_object(
    id: lopdf::ObjectId,
    doc: &lopdf::Document,
    store: &mut ObjectStore,
    map: &mut HashMap<lopdf::ObjectId, u32>,
    cache: &mut HashMap<String, u32>,
) -> Option<u32> {
    if let Some(new_id) = map.get(&id) {
        return Some(*new_id);
    }
    let new_id = store.reserve();
    map.insert(id, new_id);
    let object = doc.objects.get(&id)?;
    let body = match object {
        lopdf::Object::Stream(stream) => {
            let mut dict = stream.dict.clone();
            dict.remove(b"Length");
            let mut resources_ref = String::new();
            if let Ok(lopdf::Object::Dictionary(resources)) = dict.get(b"Resources") {
                let resources = serialize_pdf_object(
                    &lopdf::Object::Dictionary(resources.clone()),
                    doc,
                    store,
                    map,
                    cache,
                )?;
                let reference = intern_resources(resources, store, cache);
                dict.remove(b"Resources");
                resources_ref = format!(" /Resources {reference}");
            }
            let serialized =
                serialize_pdf_object(&lopdf::Object::Dictionary(dict), doc, store, map, cache)?;
            let mut out = format!(
                "<< {}{} /Length {} >>\nstream\n",
                serialized
                    .trim_start_matches("<<")
                    .trim_end_matches(">>")
                    .trim(),
                resources_ref,
                stream.content.len()
            )
            .into_bytes();
            out.extend_from_slice(&stream.content);
            out.extend_from_slice(b"\nendstream");
            out
        }
        other => serialize_pdf_object(other, doc, store, map, cache)?.into_bytes(),
    };
    store.set(new_id, body);
    Some(new_id)
}

fn content_token_at(data: &[u8], at: usize, token: &[u8]) -> bool {
    if !data[at..].starts_with(token) {
        return false;
    }
    let before_ok = at == 0
        || data[at - 1].is_ascii_whitespace()
        || matches!(
            data[at - 1],
            b'/' | b'[' | b']' | b'<' | b'>' | b'(' | b')' | b'{' | b'}' | b'%'
        );
    let after = at + token.len();
    let after_ok = after >= data.len()
        || data[after].is_ascii_whitespace()
        || matches!(
            data[after],
            b'/' | b'[' | b']' | b'<' | b'>' | b'(' | b')' | b'{' | b'}' | b'%'
        );
    before_ok && after_ok
}

fn find_content_token(data: &[u8], from: usize, token: &[u8]) -> Option<usize> {
    if token.is_empty() || from >= data.len() {
        return None;
    }
    let mut i = from;
    while i + token.len() <= data.len() {
        if data[i] == token[0] && content_token_at(data, i, token) {
            return Some(i);
        }
        i += 1;
    }
    None
}

/// Remove `/OC ... BDC` / `EMC` wrappers from an imported page.  Figure PDFs
/// produced by Illustrator often put all artwork in an optional-content group;
/// when the wrapper is copied without the source catalogue's OCG state some
/// viewers hide the entire figure.
fn strip_optional_content(data: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(data.len());
    let mut i = 0;
    while i < data.len() {
        let Some(start) = find_content_token(data, i, b"/OC") else {
            out.extend_from_slice(&data[i..]);
            break;
        };
        let Some(bdc) = find_content_token(data, start + 3, b"BDC") else {
            out.extend_from_slice(&data[i..]);
            break;
        };
        out.extend_from_slice(&data[i..start]);
        let body = bdc + 3;
        let mut depth = 1usize;
        let mut j = body;
        let mut end_of_group = None;
        while j < data.len() {
            let next_bmc = find_content_token(data, j, b"BMC");
            let next_bdc = find_content_token(data, j, b"BDC");
            let next_emc = find_content_token(data, j, b"EMC");
            let next = [next_bmc, next_bdc, next_emc].into_iter().flatten().min();
            let Some(pos) = next else {
                break;
            };
            if Some(pos) == next_emc {
                depth -= 1;
                if depth == 0 {
                    end_of_group = Some(pos);
                    j = pos + 3;
                    break;
                }
            } else {
                depth += 1;
            }
            j = pos + 3;
        }
        let end_of_group = end_of_group.unwrap_or(j);
        out.extend_from_slice(&data[body..end_of_group]);
        i = if end_of_group < data.len() {
            end_of_group + 3
        } else {
            data.len()
        };
    }
    out
}

fn pdf_name(name: &[u8]) -> String {
    let mut out = String::with_capacity(name.len());
    for &b in name {
        let ok = b.is_ascii_alphanumeric()
            || matches!(
                b,
                b'!' | b'"'
                    | b'$'
                    | b'&'
                    | b'\''
                    | b'*'
                    | b'+'
                    | b','
                    | b'-'
                    | b'.'
                    | b':'
                    | b';'
                    | b'='
                    | b'?'
                    | b'@'
                    | b'^'
                    | b'_'
                    | b'`'
                    | b'|'
                    | b'~'
            );
        if ok {
            out.push(b as char);
        } else {
            out.push_str(&format!("#{b:02X}"));
        }
    }
    out
}

struct ImagePlacement {
    obj: u32,
    name: String,
    full_width: f64,
    full_height: f64,
    trim: [f64; 4],
    pdf: bool,
}

fn write_images(
    store: &mut ObjectStore,
    images: &ImageStore,
    used: &BTreeSet<ImageId>,
    options: &PdfOptions,
    cache: &mut PdfCache,
) -> HashMap<ImageId, ImagePlacement> {
    let mut out = HashMap::new();
    for id in used {
        let Some(data) = images.data(*id) else {
            continue;
        };
        let name = format!("Im{id:x}");
        let mut placement = ImagePlacement {
            obj: 0,
            name: name.clone(),
            full_width: 0.0,
            full_height: 0.0,
            trim: [0.0; 4],
            pdf: false,
        };
        let obj_id = match &**data {
            ImageData::Placeholder { .. } => continue,
            ImageData::Pdf {
                doc,
                page,
                full_width,
                full_height,
                trim,
                source_path,
                ..
            } => {
                let Some(obj) = import_pdf_page(store, doc, *page, source_path) else {
                    continue;
                };
                placement.full_width = *full_width;
                placement.full_height = *full_height;
                placement.trim = *trim;
                placement.pdf = true;
                obj
            }
            ImageData::Jpeg {
                data,
                width,
                height,
                components,
                ..
            } => {
                let cs = match components {
                    1 => "/DeviceGray",
                    4 => "/DeviceCMYK",
                    _ => "/DeviceRGB",
                };
                let dict = format!(
                    "/Type /XObject /Subtype /Image /Width {width} /Height {height} /ColorSpace {cs} /BitsPerComponent 8 /Filter /DCTDecode"
                );
                store.add(stream_object_with_dict(&dict, data))
            }
            ImageData::Raster {
                rgb,
                alpha,
                width,
                height,
                ..
            } => {
                if !cache.images.contains_key(id) {
                    if cache.images.len() > 128 {
                        cache.images.clear();
                    }
                    let rgb = zlib(rgb);
                    let alpha = alpha.as_ref().map(|a| zlib(a));
                    cache.images.insert(
                        *id,
                        CachedRaster {
                            rgb,
                            alpha,
                            width: *width,
                            height: *height,
                        },
                    );
                }
                let cached = cache.images.get(id).unwrap();
                let alpha_id = if let Some(a) = &cached.alpha {
                    let dict = format!(
                        "/Type /XObject /Subtype /Image /Width {} /Height {} /ColorSpace /DeviceGray /BitsPerComponent 8 /Filter /FlateDecode",
                        cached.width, cached.height
                    );
                    Some(store.add(stream_object_with_dict(&dict, a)))
                } else {
                    None
                };
                let mut smask = String::new();
                if let Some(aid) = alpha_id {
                    smask = format!(" /SMask {aid} 0 R");
                }
                let dict = format!(
                    "/Type /XObject /Subtype /Image /Width {} /Height {} /ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /FlateDecode{}",
                    cached.width, cached.height, smask
                );
                store.add(stream_object_with_dict(&dict, &cached.rgb))
            }
        };
        placement.obj = obj_id;
        out.insert(*id, placement);
        let _ = options;
    }
    out
}

fn zlib(data: &[u8]) -> Vec<u8> {
    let mut enc = ZlibEncoder::new(Vec::new(), Compression::fast());
    if enc.write_all(data).is_ok() {
        enc.finish().unwrap_or_else(|_| data.to_vec())
    } else {
        data.to_vec()
    }
}

fn stream_object_with_dict(dict: &str, payload: &[u8]) -> Vec<u8> {
    let mut out = format!("<< {} /Length {} >>\nstream\n", dict, payload.len()).into_bytes();
    out.extend_from_slice(payload);
    out.extend_from_slice(b"\nendstream");
    out
}

fn page_content(
    page: &Page,
    fonts: &FontBook,
    resources: &HashMap<FontId, (u32, String)>,
    image_resources: &HashMap<ImageId, ImagePlacement>,
    type1_fonts: &HashMap<FontId, Type1Font>,
    _options: &PdfOptions,
) -> (Vec<u8>, Vec<(String, [f64; 4])>) {
    struct Group {
        font: FontId,
        size: f64,
        color: u32,
        link: Option<String>,
        x: f64,
        y: f64,
        hscale: f64,
        glyphs: Vec<(f64, u16)>,
    }
    struct TextStream {
        buf: String,
        open: bool,
        font: Option<(FontId, f64)>,
        color: Option<u32>,
        origin_sp: Option<(i64, i64)>,
        pen_sp: Option<(i64, i64)>,
        hscale: Option<f64>,
    }
    fn fmt_milli(q: i64) -> String {
        let sign = if q < 0 { "-" } else { "" };
        let a = q.unsigned_abs();
        let whole = a / 1000;
        let frac = a % 1000;
        if frac == 0 {
            format!("{sign}{whole}")
        } else {
            let mut f = format!("{frac:03}");
            while f.ends_with('0') {
                f.pop();
            }
            format!("{sign}{whole}.{f}")
        }
    }

    /// Emit pdfTeX-style relative Td moves on the 0.001 bp raster.  The
    /// accumulated rasterized origin is what pdfTeX uses for pdf_tj_start_h,
    /// so returning it keeps TJ corrections identical for later lines.
    fn move_text(text: &mut TextStream, x_pt: f64, y_pt: f64) -> (i64, i64) {
        let x_sp = (x_pt * 65536.0).round() as i64;
        let y_sp = (y_pt * 65536.0).round() as i64;
        if std::env::var("LRS_ABS_TM2").is_ok() {
            let (qx, ox) = divide_scaled(x_sp, 6_578_176, 5);
            let (qy, oy) = divide_scaled(y_sp, 6_578_176, 5);
            text.buf
                .push_str(&format!("1 0 0 1 {} {} Tm\n", fmt_milli(qx), fmt_milli(qy)));
            text.origin_sp = Some((ox, oy));
            return (ox, oy);
        }
        let (qx, qy, nx, ny) = if let Some((px, py)) = text.origin_sp {
            let (qx, ox) = divide_scaled(x_sp - px, 6_578_176, 5);
            let (qy, oy) = divide_scaled(y_sp - py, 6_578_176, 5);
            (qx, qy, px + ox, py + oy)
        } else {
            let (qx, ox) = divide_scaled(x_sp, 6_578_176, 5);
            let (qy, oy) = divide_scaled(y_sp, 6_578_176, 5);
            (qx, qy, ox, oy)
        };
        if std::env::var("LRS_DEBUG_TD").is_ok() && (qx.abs() + qy.abs()) > 1000 {
            eprintln!(
                "Td x={} y={} delta=({}, {}) prev={:?}",
                x_pt, y_pt, qx, qy, text.origin_sp
            );
        }
        if text.origin_sp.is_none() || qx != 0 || qy != 0 {
            text.buf
                .push_str(&format!("{} {} Td\n", fmt_milli(qx), fmt_milli(qy)));
            text.origin_sp = Some((nx, ny));
        }
        text.origin_sp.unwrap_or((nx, ny))
    }

    fn flush(
        group: Option<Group>,
        text: &mut TextStream,
        links: &mut Vec<(String, [f64; 4])>,
        fonts: &FontBook,
        resources: &HashMap<FontId, (u32, String)>,
        type1_fonts: &HashMap<FontId, Type1Font>,
    ) {
        let Some(group) = group else { return };
        let Some((_, resource)) = resources.get(&group.font) else {
            return;
        };
        if group.glyphs.is_empty() || group.size <= 0.0 {
            return;
        }
        let data = fonts.font(group.font);
        let type1 = type1_fonts.get(&group.font);
        let tfm = fonts.tfm_for_font(group.font, group.size);
        let advance = |gid: u16| -> f64 {
            if let Some(info) = type1 {
                if let Some(code) = data.t1_codes.borrow().get(&gid) {
                    return type1_width_1000(tfm, info, group.size, *code) * group.size / 1000.0;
                }
            }
            data.pdf_advance(gid, group.size)
        };
        let min_x = group
            .glyphs
            .iter()
            .map(|(x, _)| *x)
            .fold(f64::INFINITY, f64::min);
        let max_x = group
            .glyphs
            .iter()
            .map(|(x, gid)| *x + advance(*gid))
            .fold(f64::NEG_INFINITY, f64::max);
        let _ = (&group.link, min_x, max_x);
        if !text.open {
            text.buf.push_str("BT\n");
            text.open = true;
        }
        if text.font != Some((group.font, group.size)) {
            text.buf
                .push_str(&format!("/{} {} Tf\n", resource, fmt(to_bp(group.size))));
            text.font = Some((group.font, group.size));
        }
        if text.color != Some(group.color) {
            let r = ((group.color >> 16) & 0xff) as f64 / 255.0;
            let g = ((group.color >> 8) & 0xff) as f64 / 255.0;
            let b = (group.color & 0xff) as f64 / 255.0;
            text.buf
                .push_str(&format!("{} {} {} rg\n", fmt(r), fmt(g), fmt(b)));
            text.color = Some(group.color);
        }
        let scaled = (group.hscale - 1.0).abs() > 1e-9;
        let gy_sp = (group.y * 65536.0).round() as i64;
        let start_sp = if scaled {
            // Enter the scaled text space with an absolute matrix, matching
            // pdfTeX's `1.02 0 0 1 x y Tm` for an expanded line.
            let x_sp = (group.x * 65536.0).round() as i64;
            let (qx, ox) = divide_scaled(x_sp, 6_578_176, 5);
            let (qy, oy) = divide_scaled(gy_sp, 6_578_176, 5);
            text.buf.push_str(&format!(
                "{} 0 0 1 {} {} Tm\n",
                fmt(group.hscale),
                fmt_milli(qx),
                fmt_milli(qy)
            ));
            text.origin_sp = Some((ox, oy));
            text.hscale = Some(group.hscale);
            text.pen_sp = Some((ox, oy));
            0
        } else if text.hscale.is_some_and(|h| (h - 1.0).abs() > 1e-9) {
            // Return to an unscaled matrix at this run's page position.
            let x_sp = (group.glyphs[0].0 * 65536.0).round() as i64;
            let (qx, ox) = divide_scaled(x_sp, 6_578_176, 5);
            let (qy, oy) = divide_scaled(gy_sp, 6_578_176, 5);
            text.buf
                .push_str(&format!("1 0 0 1 {} {} Tm\n", fmt_milli(qx), fmt_milli(qy)));
            text.origin_sp = Some((ox, oy));
            text.hscale = Some(1.0);
            text.pen_sp = Some((ox, oy));
            ox
        } else {
            let gx_sp = (group.glyphs[0].0 * 65536.0).round() as i64;
            let line_change = text.pen_sp.map_or(true, |(_, py)| py != gy_sp);
            if line_change {
                let (sx, _) = move_text(text, group.glyphs[0].0, group.y);
                text.pen_sp = Some((sx, gy_sp));
                sx
            } else {
                text.pen_sp.map(|(px, _)| px).unwrap_or(gx_sp)
            }
        };
        let mut tj = String::from("[");
        // pdfTeX groups every run of characters that needs no TJ correction
        // into one PDF string.  pymupdf accumulates the font widths per
        // string in binary floating point, so the grouping itself affects the
        // extracted origins; reproduce it exactly.
        fn flush_hex(tj: &mut String, hex: &mut String) {
            if !hex.is_empty() {
                tj.push('<');
                tj.push_str(hex);
                tj.push('>');
                hex.clear();
            }
        }
        if let Some(info) = type1 {
            // Reproduce pdfTeX's pdf_delta_h bookkeeping: positions are
            // measured in integer scaled points against pdf_font_size, which
            // is quantized independently of the PDF's Tf size.  The small
            // difference is exactly what pdfTeX's TJ corrections absorb.
            let size_sp = (group.size * 65536.0).round() as i64;
            let (_, pdf_font_size) = divide_scaled(size_sp, 6_578_176, 6);
            // The Tm value is printed on a 0.001 bp raster; pdfTeX sets
            // pdf_tj_start_h from the *printed* position, not TeX's exact
            // cur_h.  Use the same rasterization so TJ corrections agree.
            let mut delta_sp = 0i64;
            let mut hex = String::new();
            for (target, gid) in &group.glyphs {
                if let Some(code) = data.t1_codes.borrow().get(gid).copied() {
                    // pdfTeX writes interword spaces as TJ adjustments, never
                    // as glyphs; close the current string at the space and
                    // let the next glyph's correction carry its width.
                    if code == 32 {
                        flush_hex(&mut tj, &mut hex);
                        continue;
                    }
                    let cur_sp = (*target * 65536.0).round() as i64;
                    let d = cur_sp - (start_sp + delta_sp);
                    let (s, s_out) = divide_scaled(d, pdf_font_size, 3);
                    // A line-end hyphen follows the previous glyph's pen;
                    // pdfTeX does not insert a one-unit TJ correction there.
                    if s != 0 && !(code == 45 && s == 1) {
                        flush_hex(&mut tj, &mut hex);
                        tj.push_str(&format!("{} ", -s));
                        delta_sp += s_out;
                    }
                    hex.push_str(&format!("{code:02X}"));
                    let (_, w_sp) = type1_metrics(tfm, info, group.size, code);
                    let (_, w_out) = divide_scaled(w_sp, pdf_font_size, 4);
                    delta_sp += w_out;
                    continue;
                }
                flush_hex(&mut tj, &mut hex);
                tj.push_str(&format!("<{gid:04X}>"));
                delta_sp += ((data.pdf_advance(*gid, group.size) * 65536.0).round()) as i64;
            }
            flush_hex(&mut tj, &mut hex);
            if scaled {
                let origin = text.origin_sp.map(|(x, _)| x).unwrap_or(0);
                let page = origin + (group.hscale * delta_sp as f64).round() as i64;
                text.pen_sp = Some((page, gy_sp));
            } else {
                text.pen_sp = Some((start_sp + delta_sp, gy_sp));
            }
        } else {
            let mut pen = if scaled {
                0.0
            } else {
                start_sp as f64 / 65536.0
            };
            let mut hex = String::new();
            for (target, gid) in &group.glyphs {
                let delta = *target - pen;
                if delta.abs() > 0.002 {
                    let n = (-delta * 1000.0 / group.size).round() as i32;
                    flush_hex(&mut tj, &mut hex);
                    tj.push_str(&format!("{n} "));
                    pen -= n as f64 * group.size / 1000.0;
                }
                hex.push_str(&format!("{gid:04X}"));
                pen += data.pdf_advance(*gid, group.size);
            }
            flush_hex(&mut tj, &mut hex);
            let page_pen = if scaled {
                let origin = text.origin_sp.map(|(x, _)| x).unwrap_or(0);
                origin + (group.hscale * pen * 65536.0).round() as i64
            } else {
                (pen * 65536.0).round() as i64
            };
            text.pen_sp = Some((page_pen, gy_sp));
        }
        tj.push_str("] TJ\n");
        text.buf.push_str(&tj);
    }

    /// Append buffered text operators to the page content without ending the
    /// text object, so operators emitted directly into `content` (pdfTeX's
    /// colour-stack changes) appear in the right place inside `BT`/`ET`.
    fn flush_text_buffer(text: &mut TextStream, content: &mut String) {
        if text.open && !text.buf.is_empty() {
            content.push_str(&text.buf);
            text.buf.clear();
        }
    }

    fn close_text(text: &mut TextStream, content: &mut String) {
        if text.open {
            text.buf.push_str("ET\n");
            content.push_str(&text.buf);
            text.buf.clear();
            text.open = false;
            text.font = None;
            text.color = None;
            text.origin_sp = None;
            text.pen_sp = None;
            text.hscale = None;
        }
    }

    fn emit(
        items: &[Item],
        content: &mut String,
        text: &mut TextStream,
        links: &mut Vec<(String, [f64; 4])>,
        fonts: &FontBook,
        resources: &HashMap<FontId, (u32, String)>,
        image_resources: &HashMap<ImageId, ImagePlacement>,
        type1_fonts: &HashMap<FontId, Type1Font>,
    ) {
        let mut group: Option<Group> = None;
        for item in items.iter() {
            match item {
                Item::GlyphRun {
                    font,
                    size,
                    x,
                    y,
                    glyphs,
                    color,
                    link,
                    hscale,
                } => {
                    let scaled = (*hscale - 1.0).abs() > 1e-9;
                    if scaled {
                        // Keep all words of one expanded line in a single
                        // text-matrix block.  Targets are divided by the
                        // scale so page-space origins stay at the base
                        // positions, while the matrix makes the reported
                        // font size and glyph widths expand.  Keeping the
                        // interword gaps in one TJ stream preserves the
                        // spaces in text extraction.
                        let same = group.as_ref().is_some_and(|g| {
                            g.font == *font
                                && (g.size - *size).abs() < 1e-6
                                && g.color == *color
                                && g.link.as_deref() == link.as_deref()
                                && (g.y - *y).abs() < 0.001
                                && (g.hscale - *hscale).abs() < 1e-9
                        });
                        if !same {
                            flush(group.take(), text, links, fonts, resources, type1_fonts);
                            group = Some(Group {
                                font: *font,
                                size: *size,
                                color: *color,
                                link: link.as_ref().map(|s| s.to_string()),
                                x: *x,
                                y: *y,
                                hscale: *hscale,
                                glyphs: Vec::new(),
                            });
                        }
                        if let Some(g) = &mut group {
                            let inv = 1.0 / *hscale;
                            for glyph in glyphs {
                                g.glyphs.push(((*x + glyph.x - g.x) * inv, glyph.gid));
                            }
                        }
                        continue;
                    }
                    for glyph in glyphs {
                        let target_x = *x + glyph.x;
                        let target_y = *y + glyph.y;
                        let same = group.as_ref().is_some_and(|g| {
                            g.font == *font
                                && (g.size - *size).abs() < 1e-6
                                && g.color == *color
                                && g.link.as_deref() == link.as_deref()
                                && (g.y - target_y).abs() < 0.001
                                && (g.hscale - 1.0).abs() < 1e-9
                        });
                        if !same {
                            flush(group.take(), text, links, fonts, resources, type1_fonts);
                            group = Some(Group {
                                font: *font,
                                size: *size,
                                color: *color,
                                link: link.as_ref().map(|s| s.to_string()),
                                x: *x,
                                y: target_y,
                                hscale: 1.0,
                                glyphs: Vec::new(),
                            });
                        }
                        if let Some(g) = &mut group {
                            g.glyphs.push((target_x, glyph.gid));
                        }
                    }
                }
                Item::Rule {
                    x,
                    y,
                    width,
                    height,
                    color,
                } => {
                    flush(group.take(), text, links, fonts, resources, type1_fonts);
                    close_text(text, content);
                    let r = ((color >> 16) & 0xff) as f64 / 255.0;
                    let g = ((color >> 8) & 0xff) as f64 / 255.0;
                    let b = (color & 0xff) as f64 / 255.0;
                    // pdfTeX draws rules whose narrow dimension is at most
                    // one point as a stroked centre line; thicker rules are
                    // filled rectangles.
                    let thin = width.min(*height);
                    if thin <= 1.0 && *width > 0.0 && *height > 0.0 {
                        let (x1, y1, dx, dy) = if *width >= *height {
                            (*x, *y + *height / 2.0, *width, 0.0)
                        } else {
                            (*x + *width / 2.0, *y, 0.0, *height)
                        };
                        // pdfTeX positions every rule with a translation
                        // matrix and draws the centre line relative to it, so
                        // the PDF consumer adds the rounded origin and length
                        // in exactly the same floating-point order.
                        content.push_str(&format!(
                            "q\n{} {} {} RG\n1 0 0 1 {} {} cm\n[]0 d 0 J {} w 0 0 m {} {} l S\nQ\n",
                            fmt(r),
                            fmt(g),
                            fmt(b),
                            fmt_dim(x1),
                            fmt_dim(y1),
                            fmt_dim(thin),
                            fmt_dim(dx),
                            fmt_dim(dy)
                        ));
                    } else {
                        content.push_str(&format!(
                            "{} {} {} rg\nq\n1 0 0 1 {} {} cm\n0 0 {} {} re f\nQ\n",
                            fmt(r),
                            fmt(g),
                            fmt(b),
                            fmt_dim(*x),
                            fmt_dim(*y),
                            fmt_dim(*width),
                            fmt_dim(*height)
                        ));
                    }
                }
                Item::Image {
                    image,
                    x,
                    y,
                    width,
                    height,
                } => {
                    close_text(text, content);
                    flush(group.take(), text, links, fonts, resources, type1_fonts);
                    if let Some(p) = image_resources.get(image) {
                        let w = to_bp(*width);
                        let h = to_bp(*height);
                        let x = to_bp(*x);
                        let y = to_bp(*y);
                        if p.pdf {
                            let avail_w = (p.full_width - p.trim[0] - p.trim[2]).max(1.0);
                            let avail_h = (p.full_height - p.trim[1] - p.trim[3]).max(1.0);
                            let sx = w / avail_w;
                            let sy = h / avail_h;
                            let draw_x = x - p.trim[0] * sx;
                            let draw_y = y - p.trim[1] * sy;
                            // pdfpages writes its scale through a five-digit
                            // decimal, so the form is drawn with exactly the
                            // same matrix (e.g. 0.97313).  An unscaled full
                            // page needs no clip path; pdfpages emits none,
                            // and an extra `re W n` shows up as a vector
                            // path difference.
                            if p.trim == [0.0; 4] {
                                content.push_str(&format!(
                                    "q {:.5} 0 0 {:.5} {} {} cm /{} Do Q\n",
                                    sx,
                                    sy,
                                    fmt(draw_x),
                                    fmt(draw_y),
                                    p.name
                                ));
                            } else {
                                content.push_str(&format!(
                                    "q {} {} {} {} re W n q {:.5} 0 0 {:.5} {} {} cm /{} Do Q Q\n",
                                    fmt(x),
                                    fmt(y),
                                    fmt(w),
                                    fmt(h),
                                    sx,
                                    sy,
                                    fmt(draw_x),
                                    fmt(draw_y),
                                    p.name
                                ));
                            }
                        } else {
                            content.push_str(&format!(
                                "q {} 0 0 {} {} {} cm /{} Do Q\n",
                                fmt(w),
                                fmt(h),
                                fmt(x),
                                fmt(y),
                                p.name
                            ));
                        }
                    }
                }
                Item::Line {
                    x1,
                    y1,
                    x2,
                    y2,
                    thickness,
                    color,
                } => {
                    flush(group.take(), text, links, fonts, resources, type1_fonts);
                    close_text(text, content);
                    let r = ((color >> 16) & 0xff) as f64 / 255.0;
                    let g = ((color >> 8) & 0xff) as f64 / 255.0;
                    let b = (color & 0xff) as f64 / 255.0;
                    content.push_str(&format!(
                        "q\n{} {} {} RG\n1 0 0 1 {} {} cm\n[]0 d 0 J {} w 0 0 m {} {} l S\nQ\n",
                        fmt(r),
                        fmt(g),
                        fmt(b),
                        fmt_dim(*x1),
                        fmt_dim(*y1),
                        fmt_dim(*thickness),
                        fmt_dim(*x2 - *x1),
                        fmt_dim(*y2 - *y1)
                    ));
                }
                Item::Circle {
                    x,
                    y,
                    diameter,
                    color,
                    filled,
                } => {
                    flush(group.take(), text, links, fonts, resources, type1_fonts);
                    close_text(text, content);
                    let r = ((color >> 16) & 0xff) as f64 / 255.0;
                    let g = ((color >> 8) & 0xff) as f64 / 255.0;
                    let b = (color & 0xff) as f64 / 255.0;
                    let radius = diameter / 2.0;
                    let k = radius * 0.552_284_75;
                    let cx = to_bp(*x);
                    let cy = to_bp(*y);
                    let rr = to_bp(radius);
                    let kk = to_bp(k);
                    let paint = if *filled { "f" } else { "S" };
                    content.push_str(&format!(
                    "{} {} {} rg {} {} {} RG 0.4 w {cx} {cyr} m {cx} {cyk} {cxk} {cyr} {cxl} {cyr} c {cxm} {cyr} {cxl} {cyk} {cxl} {cy} c {cxl} {cyd} {cxm} {cyl} {cx} {cyl} c {cxk} {cyl} {cxr} {cyd} {cxr} {cy} c {cxr} {cyk} {cxk} {cyr} {cx} {cyr} c {paint}\n",
                    fmt(r),
                    fmt(g),
                    fmt(b),
                    fmt(r),
                    fmt(g),
                    fmt(b),
                    cxr = fmt(cx + rr),
                    cxl = fmt(cx - rr),
                    cyr = fmt(cy + rr),
                    cyl = fmt(cy - rr),
                    cxk = fmt(cx + kk),
                    cxm = fmt(cx - kk),
                    cyk = fmt(cy + kk),
                    cyd = fmt(cy - kk),
                    cx = fmt(cx),
                    cy = fmt(cy),
                    paint = paint,
                ));
                }
                Item::Rotated {
                    x,
                    y,
                    angle,
                    items: inner,
                } => {
                    flush(group.take(), text, links, fonts, resources, type1_fonts);
                    close_text(text, content);
                    let theta = angle.to_radians();
                    // graphicx uses the four-decimal trig table values.
                    let sin = (theta.sin() * 10_000.0).round() / 10_000.0;
                    let cos = (theta.cos() * 10_000.0).round() / 10_000.0;
                    let px = to_bp(*x);
                    let py = to_bp(*y);
                    let e = px - (px * cos - py * sin);
                    let f = py - (px * sin + py * cos);
                    content.push_str(&format!(
                        "q 1 0 0 1 {} {} cm q {} {} {} {} 0 0 cm q 1 0 0 1 {} {} cm\n",
                        fmt(px),
                        fmt(py),
                        fmt(cos),
                        fmt(sin),
                        fmt(-sin),
                        fmt(cos),
                        fmt(-px),
                        fmt(-py)
                    ));
                    emit(
                        inner,
                        content,
                        text,
                        links,
                        fonts,
                        resources,
                        image_resources,
                        type1_fonts,
                    );
                    content.push_str("Q Q Q\n");
                }
                Item::LinkBox {
                    x1,
                    y1,
                    x2,
                    y2,
                    url,
                } => {
                    let rect = [
                        fmt_dim(*x1 - 1.0).parse::<f64>().unwrap_or(0.0),
                        fmt_dim(*y1 - 1.0).parse::<f64>().unwrap_or(0.0),
                        fmt_dim(*x2 + 1.0).parse::<f64>().unwrap_or(0.0),
                        fmt_dim(*y2 + 1.0).parse::<f64>().unwrap_or(0.0),
                    ];
                    links.push((url.clone(), rect));
                }
                Item::TextBreak { tint, restore } => {
                    flush(group.take(), text, links, fonts, resources, type1_fonts);
                    flush_text_buffer(text, content);
                    let tr = ((tint >> 16) & 0xff) as f64 / 255.0;
                    let tg = ((tint >> 8) & 0xff) as f64 / 255.0;
                    let tb = (tint & 0xff) as f64 / 255.0;
                    let rr = ((restore >> 16) & 0xff) as f64 / 255.0;
                    let rg = ((restore >> 8) & 0xff) as f64 / 255.0;
                    let rb = (restore & 0xff) as f64 / 255.0;
                    content.push_str(&format!(
                        "{} {} {} rg {} {} {} RG {} {} {} g {} {} {} G\n",
                        fmt(tr),
                        fmt(tg),
                        fmt(tb),
                        fmt(tr),
                        fmt(tg),
                        fmt(tb),
                        fmt(rr),
                        fmt(rg),
                        fmt(rb),
                        fmt(rr),
                        fmt(rg),
                        fmt(rb)
                    ));
                    text.color = Some(*restore);
                }
                Item::Anchor { .. } => {}
            }
        }
        flush(group.take(), text, links, fonts, resources, type1_fonts);
        close_text(text, content);
    }

    let mut content = String::new();
    let mut links = Vec::new();
    let mut text = TextStream {
        buf: String::new(),
        open: false,
        font: None,
        color: None,
        origin_sp: None,
        pen_sp: None,
        hscale: None,
    };
    emit(
        &page.items,
        &mut content,
        &mut text,
        &mut links,
        fonts,
        resources,
        image_resources,
        type1_fonts,
    );
    (content.into_bytes(), links)
}

fn hyperref_name(level: u8, number: &str) -> Option<String> {
    let kind = match level {
        0 => "part",
        1 => "chapter",
        2 => "section",
        3 => "subsection",
        4 => "subsubsection",
        5 => "paragraph",
        _ => "subparagraph",
    };
    if number.is_empty() {
        None
    } else if level == 2
        && number
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_uppercase())
    {
        Some(format!("appendix.{number}"))
    } else {
        Some(format!("{kind}.{number}"))
    }
}

/// Find a named anchor item in the laid-out pages.
fn layout_anchor(layout: &LayoutResult, page_ids: &[u32], key: &str) -> Option<(u32, f64, f64)> {
    for (i, page) in layout.pages.iter().enumerate() {
        for item in page.items.iter() {
            if let Item::Anchor { x, y, key: k } = item {
                if k == key {
                    return Some((*page_ids.get(i)?, to_bp(*x), to_bp(*y)));
                }
            }
        }
    }
    None
}

fn write_destinations(
    store: &mut ObjectStore,
    layout: &LayoutResult,
    page_ids: &[u32],
    first_heading: Option<(u32, f64, f64)>,
    force_pages: bool,
) -> Option<u32> {
    if page_ids.is_empty()
        || (!force_pages
            && layout
                .headings
                .iter()
                .all(|h| h.page == 0 || h.number.is_empty()))
    {
        return None;
    }
    let pure_pages = !layout
        .headings
        .iter()
        .any(|h| h.page > 0 && !h.number.is_empty());
    let mut entries: Vec<(String, String)> = Vec::new();
    let first_page = page_ids[0];
    let first = first_heading.unwrap_or((
        first_page,
        to_bp(first_x_hint(layout)),
        to_bp(layout.media_height - 87.27),
    ));
    let (doc_page, doc_x, doc_y) = layout_anchor(layout, page_ids, "__doc_start").unwrap_or(first);
    // A hyperref \includepdf-only wrapper places its page anchors at the
    // paper's text margins, one point above-left of the included page.
    // Article's default \topmargin is 17pt on A4 and 16pt on letter.
    let bare_topmargin = if layout.page_height > 800.0 {
        17.0
    } else {
        16.0
    };
    // pdfTeX places these anchors one big point inside the text margins.
    let bp = lrs_layout::geom::TEX_PT_PER_BP;
    let bare_page_y = layout.page_height - (72.27 + bare_topmargin) + bp;
    let (doc_x, doc_y) = if pure_pages {
        // \headheight + \headsep (12 + 25) above the text block, plus one
        // big point for the page anchor itself.
        (to_bp(layout.margin_left), to_bp(bare_page_y - 37.0 - bp))
    } else {
        (doc_x, doc_y)
    };
    entries.push((
        "Doc-Start".to_string(),
        format!(
            "<< /D [{} 0 R /XYZ {} {} null] >>",
            doc_page,
            fmt_trunc3(doc_x),
            fmt_trunc3(doc_y)
        ),
    ));
    let page_x = if pure_pages {
        to_bp(layout.margin_left) - 1.0
    } else {
        to_bp(first_x_hint(layout)) - 1.0
    };
    let page_y = if pure_pages {
        to_bp(bare_page_y)
    } else {
        to_bp(layout.media_height - (72.27 + layout.page_topmargin) + 1.00375)
    };
    let page_x_even = if pure_pages {
        // article's a4paper option uses \evensidemargin = \oddsidemargin + 1pt;
        // the engine does not parse the class option, so infer it from the
        // paper height when the shift is unset.
        let shift = if layout.even_margin_shift.abs() < 1e-6 && layout.page_height > 800.0 {
            1.0
        } else {
            layout.even_margin_shift
        };
        to_bp(layout.margin_left + shift) - 1.0
    } else {
        page_x
    };
    // Hyperref names page destinations after the displayed page number;
    // after a \pagenumbering reset the duplicate names are not created.
    let mut displayed: Vec<i64> = Vec::with_capacity(layout.pages.len());
    let mut current: i64 = 1;
    for page in &layout.pages {
        let mut mark = false;
        for item in page.items.iter() {
            if let Item::Anchor { key, .. } = item
                && key.starts_with("__page_numbering_")
            {
                mark = true;
                break;
            }
        }
        if mark {
            current = 1;
        }
        displayed.push(current);
        current += 1;
    }
    let mut seen_pages: BTreeSet<i64> = BTreeSet::new();
    for (i, page_id) in page_ids.iter().enumerate() {
        let number = displayed.get(i).copied().unwrap_or((i + 1) as i64);
        if !seen_pages.insert(number) {
            continue;
        }
        let x = if pure_pages && (i % 2) == 1 {
            page_x_even
        } else {
            page_x
        };
        entries.push((
            format!("page.{number}"),
            format!(
                "<< /D [{} 0 R /XYZ {} {} null] >>",
                page_id,
                fmt_trunc3(x),
                fmt_trunc3(page_y)
            ),
        ));
    }
    let mut starred_sections = 0usize;
    for h in &layout.headings {
        if h.page == 0 {
            continue;
        }
        let name = if h.number.is_empty() {
            // hyperref gives unnumbered sectioning commands a
            // `section*.N` destination (e.g. \section*{References}).
            starred_sections += 1;
            format!("section*.{starred_sections}")
        } else {
            let Some(name) = hyperref_name(h.level, &h.number) else {
                continue;
            };
            name
        };
        let page_id = page_ids[h.page as usize - 1];
        entries.push((
            name,
            format!(
                "<< /D [{} 0 R /XYZ {} {} null] >>",
                page_id,
                fmt_dim(h.x),
                fmt_dim(h.y)
            ),
        ));
    }
    for (i, page) in layout.pages.iter().enumerate() {
        let Some(page_id) = page_ids.get(i) else {
            continue;
        };
        for item in page.items.iter() {
            if let Item::Anchor { x, y, key } = item {
                if std::env::var("LRS_DEBUG_ANCHORS").is_ok() {
                    eprintln!("anchor page {}: {} at {},{}", i + 1, key, x, y);
                }
                let name = if let Some(k) = key.strip_prefix("__cite_") {
                    format!("cite.{k}")
                } else if let Some(k) = key.strip_prefix("__footnote_") {
                    format!("Hfootnote.{k}")
                } else if let Some(k) = key.strip_prefix("__figure_") {
                    format!("figure.caption.{k}")
                } else if let Some(k) = key.strip_prefix("__table_") {
                    format!("table.caption.{k}")
                } else if let Some(k) = key.strip_prefix("__equation_") {
                    format!("equation.{k}")
                } else if key == "__section_star" {
                    starred_sections += 1;
                    format!("section*.{starred_sections}")
                } else {
                    continue;
                };
                entries.push((
                    name,
                    format!(
                        "<< /D [{} 0 R /XYZ {} {} null] >>",
                        page_id,
                        fmt_dim(*x),
                        fmt_dim(*y)
                    ),
                ));
            }
        }
    }
    entries.sort_by(|a, b| a.0.cmp(&b.0));
    entries.dedup_by(|a, b| a.0 == b.0);
    // pdfTeX writes name trees as a B-tree with at most six keys per node.
    // Leaves hold six names; internal nodes hold six child nodes.  Matching
    // the shape matters because the envelope compares the tree structurally.
    fn leaf(store: &mut ObjectStore, entries: &[(String, String)]) -> u32 {
        let limits = format!(
            "[({}) ({})]",
            pdf_escape(&entries[0].0),
            pdf_escape(&entries[entries.len() - 1].0)
        );
        let mut names = String::new();
        for (name, dest) in entries {
            names.push_str(&format!(" ({}) {}\n", pdf_escape(name), dest));
        }
        store.add(format!("<< /Limits {limits} /Names [{names}] >>").into_bytes())
    }
    fn parent(store: &mut ObjectStore, kids: &[(u32, String, String)]) -> u32 {
        let first = &kids[0].1;
        let last = &kids[kids.len() - 1].2;
        let list = kids
            .iter()
            .map(|(id, _, _)| format!("{id} 0 R"))
            .collect::<Vec<_>>()
            .join(" ");
        store.add(
            format!(
                "<< /Kids [{list}] /Limits [({}) ({})] >>",
                pdf_escape(first),
                pdf_escape(last)
            )
            .into_bytes(),
        )
    }
    let mut nodes: Vec<(u32, String, String)> = entries
        .chunks(6)
        .map(|chunk| {
            let id = leaf(store, chunk);
            (id, chunk[0].0.clone(), chunk[chunk.len() - 1].0.clone())
        })
        .collect();
    while nodes.len() > 1 {
        nodes = nodes
            .chunks(6)
            .map(|chunk| {
                let id = parent(store, chunk);
                (id, chunk[0].1.clone(), chunk[chunk.len() - 1].2.clone())
            })
            .collect();
    }
    let root = nodes[0].0;
    Some(store.add(format!("<< /Dests {root} 0 R >>").into_bytes()))
}

fn write_page_labels(store: &mut ObjectStore, layout: &LayoutResult) -> Option<u32> {
    let mut marks: Vec<(usize, String)> = Vec::new();
    for (i, page) in layout.pages.iter().enumerate() {
        for item in page.items.iter() {
            if let Item::Anchor { key, .. } = item {
                if let Some(style) = key.strip_prefix("__page_numbering_") {
                    let pdf_style = match style {
                        "roman" => "r",
                        "Roman" => "R",
                        "alph" => "a",
                        "Alph" => "A",
                        _ => "D",
                    };
                    marks.push((i, pdf_style.to_string()));
                }
            }
        }
    }
    if marks.is_empty() {
        return None;
    }
    marks.sort_by_key(|(page, _)| *page);
    marks.dedup_by_key(|(page, _)| *page);
    let mut nums = String::from("[0 << /S /D >>");
    for (page, style) in marks {
        if page == 0 {
            continue;
        }
        // pdfTeX omits /St when a numbering range restarts at 1.
        nums.push_str(&format!(" {page} << /S /{style} >>"));
    }
    nums.push(']');
    Some(store.add(format!("<< /Nums {nums} >>").into_bytes()))
}

fn first_x_hint(layout: &LayoutResult) -> f64 {
    layout
        .headings
        .iter()
        .find(|h| h.page > 0 && h.number.len() > 0)
        .map(|h| h.x)
        .unwrap_or(72.27)
}

fn write_outlines(
    store: &mut ObjectStore,
    layout: &LayoutResult,
    page_ids: &[u32],
    options: &PdfOptions,
) -> Option<u32> {
    let items: Vec<&HeadingPlacement> = layout
        .headings
        .iter()
        .filter(|h| {
            h.page > 0
                && (h.page as usize) <= page_ids.len()
                && h.level <= 1u8.saturating_add(options.toc_depth)
        })
        .collect();
    if items.is_empty() {
        return None;
    }
    struct Node {
        item: usize,
        level: u8,
        children: Vec<usize>,
    }
    let mut nodes: Vec<Node> = Vec::new();
    let mut roots: Vec<usize> = Vec::new();
    let mut stack: Vec<usize> = Vec::new();
    for (i, h) in items.iter().enumerate() {
        while let Some(&top) = stack.last() {
            if nodes[top].level >= h.level {
                stack.pop();
            } else {
                break;
            }
        }
        let id = nodes.len();
        nodes.push(Node {
            item: i,
            level: h.level,
            children: Vec::new(),
        });
        if let Some(&parent) = stack.last() {
            nodes[parent].children.push(id);
        } else {
            roots.push(id);
        }
        stack.push(id);
    }
    let root_id = store.add(Vec::new());
    let mut ids: Vec<u32> = Vec::with_capacity(nodes.len());
    for _ in &nodes {
        ids.push(store.add(Vec::new()));
    }
    for (nid, node) in nodes.iter().enumerate() {
        let h = items[node.item];
        let title = plain_text(&h.title);
        let title = if h.number.is_empty() || !options.bookmarks_numbered {
            title
        } else {
            format!("{} {}", h.number, title)
        };
        let action = match hyperref_name(h.level, &h.number) {
            Some(name) => format!("/A << /S /GoTo /D ({}) >>", pdf_escape(&name)),
            None => format!(
                "/Dest [{} 0 R /XYZ {} {} null]",
                page_ids[h.page as usize - 1],
                fmt_dim(h.x),
                fmt_dim(h.y)
            ),
        };
        let parent = nodes
            .iter()
            .enumerate()
            .find(|(_, p)| p.children.contains(&nid))
            .map(|(pi, _)| format!("/Parent {} 0 R", ids[pi]))
            .unwrap_or_else(|| format!("/Parent {root_id} 0 R"));
        let mut prev_next = String::new();
        if let Some(siblings) = nodes
            .iter()
            .find(|p| p.children.contains(&nid))
            .map(|p| p.children.clone())
        {
            if let Some(pos) = siblings.iter().position(|&c| c == nid) {
                if pos > 0 {
                    prev_next.push_str(&format!(" /Prev {} 0 R", ids[siblings[pos - 1]]));
                }
                if pos + 1 < siblings.len() {
                    prev_next.push_str(&format!(" /Next {} 0 R", ids[siblings[pos + 1]]));
                }
            }
        } else if let Some(pos) = roots.iter().position(|&c| c == nid) {
            if pos > 0 {
                prev_next.push_str(&format!(" /Prev {} 0 R", ids[roots[pos - 1]]));
            }
            if pos + 1 < roots.len() {
                prev_next.push_str(&format!(" /Next {} 0 R", ids[roots[pos + 1]]));
            }
        }
        let mut kids = String::new();
        if let Some(&first) = node.children.first() {
            let last = *node.children.last().unwrap();
            let count = node.children.len();
            kids.push_str(&format!(
                " /First {} 0 R /Last {} 0 R /Count -{count}",
                ids[first], ids[last]
            ));
        }
        let obj = format!(
            "<< /Title {} {parent}{prev_next}{kids} {action} >>",
            pdf_utf16_string(&title)
        );
        store.set(ids[nid], obj.into_bytes());
    }
    let first = ids[roots[0]];
    let last = ids[*roots.last().unwrap()];
    let count = roots.len();
    let root = format!("<< /Type /Outlines /First {first} 0 R /Last {last} 0 R /Count {count} >>");
    store.set(root_id, root.into_bytes());
    Some(root_id)
}

fn plain_text(inlines: &[lrs_tex::Inline]) -> String {
    let mut out = String::new();
    for inline in inlines {
        match inline {
            lrs_tex::Inline::Text { text, .. } => out.push_str(text),
            lrs_tex::Inline::Math(_) => out.push_str("[math]"),
            lrs_tex::Inline::Nbsp | lrs_tex::Inline::Space(_) => out.push(' '),
            lrs_tex::Inline::LineBreak { .. } => out.push(' '),
            lrs_tex::Inline::Link { children, .. }
            | lrs_tex::Inline::HBox(children)
            | lrs_tex::Inline::Superscript(children)
            | lrs_tex::Inline::Subscript(children) => out.push_str(&plain_text(children)),
            lrs_tex::Inline::Image { .. } => {}
            _ => {}
        }
    }
    out.trim().to_string()
}

/// hyperref writes non-empty info strings as UTF-16BE with a BOM
/// (hex strings), not as PDFDocEncoding literal strings.
fn pdf_info_string(value: &str) -> String {
    if value.is_empty() {
        return pdf_string(value);
    }
    let mut hex = String::from("<FEFF");
    for unit in value.encode_utf16() {
        hex.push_str(&format!("{unit:04X}"));
    }
    hex.push('>');
    hex
}

fn write_info(meta: &PdfMetadata) -> String {
    let mut out = String::from("<<");
    // pdfTeX writes these keys even when empty, but only when a package (in
    // practice hyperref) has called \pdfinfo.
    if meta.hyperref {
        out.push_str(&format!(" /Title {}", pdf_info_string(&meta.title)));
        out.push_str(&format!(" /Author {}", pdf_info_string(&meta.author)));
        out.push_str(&format!(" /Subject {}", pdf_info_string(&meta.subject)));
        out.push_str(&format!(" /Keywords {}", pdf_info_string(&meta.keywords)));
    }
    out.push_str(" /Creator (latex-rs) /Producer (latex-rs 0.1) /Trapped /False");
    let date = pdf_date();
    out.push_str(&format!(" /CreationDate ({date}) /ModDate ({date})"));
    out.push_str(" >>");
    out
}

fn stream_object(extra: &str, data: &[u8], compress: bool) -> Vec<u8> {
    let (payload, filter) = if compress {
        let mut enc = ZlibEncoder::new(Vec::new(), Compression::fast());
        if enc.write_all(data).is_ok() {
            if let Ok(z) = enc.finish() {
                if z.len() < data.len() {
                    (z, " /Filter /FlateDecode")
                } else {
                    (data.to_vec(), "")
                }
            } else {
                (data.to_vec(), "")
            }
        } else {
            (data.to_vec(), "")
        }
    } else {
        (data.to_vec(), "")
    };
    let mut out = format!(
        "<< {}{} /Length {} >>\nstream\n",
        extra,
        filter,
        payload.len()
    )
    .into_bytes();
    out.extend_from_slice(&payload);
    out.extend_from_slice(b"\nendstream");
    out
}

fn subset_tag(index: usize) -> String {
    let mut n = index;
    let mut chars = [b'A'; 6];
    for i in (0..6).rev() {
        chars[i] = b'A' + (n % 26) as u8;
        n /= 26;
    }
    String::from_utf8_lossy(&chars).to_string()
}

/// Map bundled font names to the PostScript names used by pdfLaTeX with
/// Latin Modern, e.g. `LM Roman 12 Bold` -> `LMRoman12-Bold`.
/// Latin Modern Type 1 vertical metrics, in units per em.  PyMuPDF and
/// other consumers derive glyph bounding boxes from these values.

/// Descriptor metrics pdfTeX writes for the Latin Modern faces.  They come
/// from the Type1 private dictionaries, not from the OpenType hhea table.
fn tex_face_metrics(name: &str) -> Option<(f64, f64, f64, f64, [f64; 4])> {
    Some(match name {
        "LM Roman 10" => (689.0, -194.0, 689.0, 69.0, [-430.0, -290.0, 1417.0, 1127.0]),
        "LM Roman 10 Bold" => (
            699.0,
            -194.0,
            699.0,
            114.0,
            [-486.0, -295.0, 1607.0, 1133.0],
        ),
        "LM Roman 10 Italic" => (689.0, -194.0, 689.0, 56.0, [-458.0, -290.0, 1386.0, 1125.0]),
        "LM Roman 10 Bold Italic" => (
            699.0,
            -194.0,
            699.0,
            114.0,
            [-518.0, -307.0, 1565.0, 1147.0],
        ),
        "LM Roman Caps 10" => (527.0, 0.0, 689.0, 89.0, [-496.0, -290.0, 1501.0, 1100.0]),
        "LM Mono 10" => (599.0, -222.0, 599.0, 69.0, [-451.0, -316.0, 731.0, 1016.0]),
        "LM Roman 9" => (689.0, -194.0, 689.0, 90.0, [-443.0, -292.0, 1454.0, 1128.0]),
        "LM Roman 12" => (689.0, -194.0, 689.0, 65.0, [-422.0, -280.0, 1394.0, 1127.0]),
        "LM Roman 12 Bold" => (
            684.0,
            -194.0,
            684.0,
            109.0,
            [-476.0, -289.0, 1577.0, 1137.0],
        ),
        _ => return None,
    })
}

fn tex_vmetrics(data: &lrs_layout::font::FontData) -> (f64, f64, f64) {
    let name = data.name.as_str();
    let upem = data.upem.max(1.0);
    let (a, d, c) = if name.contains("Roman Caps") {
        (0.527, 0.0, 0.689)
    } else if name.contains("Mono") {
        (0.599, -0.222, 0.599)
    } else if name.contains("Bold") {
        (0.699, -0.194, 0.699)
    } else if name.contains("Roman") {
        (0.689, -0.194, 0.689)
    } else if name.contains("Sans") {
        (0.694, -0.194, 0.694)
    } else {
        (
            data.ascent / upem,
            data.descent / upem,
            data.cap_height / upem,
        )
    };
    (a * upem, d * upem, c * upem)
}

fn tex_font_name(name: &str) -> String {
    let rest = name
        .strip_prefix("LM ")
        .or_else(|| name.strip_prefix("Latin Modern "));
    if let Some(rest) = rest {
        let (family, styles) = if let Some(f) = rest.strip_prefix("Roman Caps ") {
            ("RomanCaps", f)
        } else if let Some(f) = rest.strip_prefix("Roman ") {
            ("Roman", f)
        } else if let Some(f) = rest.strip_prefix("Sans ") {
            ("Sans", f)
        } else if let Some(f) = rest.strip_prefix("Mono ") {
            ("Mono", f)
        } else {
            return sanitize_name(name);
        };
        let mut parts = styles.split_whitespace();
        let size = parts.next().unwrap_or("");
        let style: Vec<&str> = parts.collect();
        let suffix = match style.as_slice() {
            [] => "Regular",
            ["Bold"] => "Bold",
            ["Italic"] | ["Oblique"] => "Italic",
            ["Bold", "Italic"] | ["Bold", "Oblique"] => "BoldItalic",
            _ => "Regular",
        };
        return format!("LM{family}{size}-{suffix}");
    }
    sanitize_name(name)
}

fn sanitize_name(name: &str) -> String {
    name.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' {
                c
            } else {
                '-'
            }
        })
        .collect()
}

/// pdfTeX writes page dimensions in big points with at most three decimals.
fn fmt_media(v: f64) -> String {
    if !v.is_finite() {
        return "0".to_string();
    }
    let s = format!("{v:.3}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s.is_empty() || s == "-0" {
        "0".to_string()
    } else {
        s.to_string()
    }
}

/// pdfTeX prints text positions with three decimal places.
fn fmt_trunc3(v: f64) -> String {
    if !v.is_finite() {
        return "0".to_string();
    }
    // pdfTeX first rounds to a 1e-5 big-point raster and then trims to
    // three decimals.  Without the raster an exact x.xxx5 can round down.
    let v = (v * 100000.0).round() / 100000.0 + 1.0e-7;
    let s = format!("{v:.3}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s.is_empty() || s == "-0" {
        "0".to_string()
    } else {
        s.to_string()
    }
}

fn fmt_pos(v: f64) -> String {
    if !v.is_finite() {
        return "0".to_string();
    }
    let s = format!("{v:.3}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s.is_empty() || s == "-0" {
        "0".to_string()
    } else {
        s.to_string()
    }
}

fn fmt(v: f64) -> String {
    if !v.is_finite() {
        return "0".to_string();
    }
    let s = format!("{v:.4}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s.is_empty() || s == "-0" {
        "0".to_string()
    } else {
        s.to_string()
    }
}

/// pdfTeX prints every TeX dimension through `pdf_print_bp`: the value is
/// stored in scaled points, divided by 100bp on a 1e-5 raster with
/// round-half-up, then trimmed to at most three decimals.
fn fmt_dim(pt: f64) -> String {
    if !pt.is_finite() {
        return "0".to_string();
    }
    let sp = (pt * 65536.0).round() as i64;
    let (q, _) = divide_scaled(sp, 6_578_176, 5);
    let sign = if q < 0 { "-" } else { "" };
    let a = q.unsigned_abs();
    let whole = a / 1000;
    let frac = a % 1000;
    if frac == 0 {
        format!("{sign}{whole}")
    } else {
        let mut f = format!("{frac:03}");
        while f.ends_with('0') {
            f.pop();
        }
        format!("{sign}{whole}.{f}")
    }
}

fn pdf_escape(text: &str) -> String {
    text.replace('\\', "\\\\")
        .replace('(', "\\(")
        .replace(')', "\\)")
}

fn pdf_utf16_string(s: &str) -> String {
    let mut out = String::from("<FEFF");
    for unit in s.encode_utf16() {
        out.push_str(&format!("{unit:04X}"));
    }
    out.push('>');
    out
}

fn pdf_string(s: &str) -> String {
    if s.chars().any(|c| !c.is_ascii()) {
        let mut out = String::from("<FEFF");
        for unit in s.encode_utf16() {
            out.push_str(&format!("{unit:04X}"));
        }
        out.push('>');
        return out;
    }
    let mut out = String::from("(");
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '(' => out.push_str("\\("),
            ')' => out.push_str("\\)"),
            '\n' | '\r' => out.push(' '),
            c => out.push(c),
        }
    }
    out.push(')');
    out
}

fn pdf_uri(s: &str) -> String {
    let mut out = String::from("(");
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '(' => out.push_str("\\("),
            ')' => out.push_str("\\)"),
            c if c.is_ascii() => out.push(c),
            c => {
                let mut buf = [0u8; 4];
                for b in c.encode_utf8(&mut buf).bytes() {
                    out.push_str(&format!("%{b:02X}"));
                }
            }
        }
    }
    out.push(')');
    out
}

fn pdf_date() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    let secs = std::env::var("SOURCE_DATE_EPOCH")
        .ok()
        .and_then(|v| v.parse::<i64>().ok())
        .unwrap_or_else(|| {
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_secs() as i64)
                .unwrap_or(0)
        });
    let days = secs.div_euclid(86400);
    let rem = secs.rem_euclid(86400);
    let (y, m, d) = civil_from_days(days);
    format!(
        "D:{:04}{:02}{:02}{:02}{:02}{:02}Z",
        y,
        m,
        d,
        rem / 3600,
        (rem / 60) % 60,
        rem % 60
    )
}

fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (if m <= 2 { y + 1 } else { y }, m, d)
}

struct ObjectStore {
    objects: Vec<Option<Vec<u8>>>,
}

impl ObjectStore {
    fn new() -> Self {
        Self {
            objects: vec![None],
        }
    }
    fn reserve(&mut self) -> u32 {
        self.objects.push(None);
        (self.objects.len() - 1) as u32
    }
    fn add(&mut self, bytes: Vec<u8>) -> u32 {
        self.objects.push(Some(bytes));
        (self.objects.len() - 1) as u32
    }
    fn set(&mut self, id: u32, bytes: Vec<u8>) {
        self.objects[id as usize] = Some(bytes);
    }
    fn get_mut(&mut self, id: u32) -> Option<&mut Vec<u8>> {
        self.objects.get_mut(id as usize).and_then(|o| o.as_mut())
    }
    fn finish(self, root: u32, info: u32) -> Vec<u8> {
        let mut out = b"%PDF-1.7\n%\xE2\xE3\xCF\xD3\n".to_vec();
        let mut offsets = vec![0u32; self.objects.len()];
        for (i, obj) in self.objects.iter().enumerate().skip(1) {
            offsets[i] = out.len() as u32;
            out.extend_from_slice(format!("{i} 0 obj\n").as_bytes());
            if let Some(bytes) = obj {
                out.extend_from_slice(bytes);
            }
            out.extend_from_slice(b"\nendobj\n");
        }
        let xref = out.len() as u32;
        out.extend_from_slice(format!("xref\n0 {}\n", self.objects.len()).as_bytes());
        out.extend_from_slice(b"0000000000 65535 f \n");
        for i in 1..self.objects.len() {
            out.extend_from_slice(format!("{:010} 00000 n \n", offsets[i]).as_bytes());
        }
        out.extend_from_slice(
            format!(
                "trailer\n<< /Size {} /Root {} 0 R /Info {} 0 R >>\nstartxref\n{}\n%%EOF\n",
                self.objects.len(),
                root,
                info,
                xref
            )
            .as_bytes(),
        );
        out
    }
}
