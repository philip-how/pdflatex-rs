use lrs_layout::cache::LayoutCache;
use lrs_layout::font::FontBook;
use lrs_layout::hyphen::Hyphenator;
use lrs_layout::image::ImageStore;
use lrs_layout::layout::{
    DocumentLayouter, HeadingPlacement, LayoutConfig, LayoutResult, TocEntry,
};
use lrs_pdf::{PdfCache, PdfMetadata, PdfOptions, write_pdf_cached};
use lrs_tex::{Diagnostics, Document, Inline, ParseOptions, RefKind};
use std::collections::HashMap;
use std::path::Path;
use std::time::{Duration, Instant};

#[derive(Clone, Debug, Default)]
pub struct CompileStats {
    pub parse: Duration,
    pub layout: Duration,
    pub pdf: Duration,
    pub total: Duration,
    pub pages: usize,
    pub layout_passes: usize,
    pub cache_hits: u64,
    pub cache_misses: u64,
}

pub struct CompileResult {
    pub pdf: Vec<u8>,
    pub diagnostics: Diagnostics,
    pub stats: CompileStats,
}

pub struct Engine {
    fonts: FontBook,
    hyph: Hyphenator,
    cache: LayoutCache,
    images: ImageStore,
    pdf_cache: PdfCache,
    compress: bool,
}

impl Default for Engine {
    fn default() -> Self {
        Self::new()
    }
}

impl Engine {
    pub fn new() -> Self {
        Self {
            fonts: FontBook::load_builtin(),
            hyph: Hyphenator::english(),
            cache: LayoutCache::new(),
            images: ImageStore::default(),
            pdf_cache: PdfCache::new(),
            compress: true,
        }
    }

    pub fn set_compress(&mut self, compress: bool) {
        self.compress = compress;
    }

    pub fn compile_file(&mut self, path: &Path) -> std::io::Result<CompileResult> {
        let source = std::fs::read_to_string(path)?;
        let name = path.to_string_lossy();
        Ok(self.compile_source(&name, &source))
    }

    pub fn compile_source(&mut self, name: &str, source: &str) -> CompileResult {
        let start = Instant::now();
        let class = scan_class(source);
        let parse_options = parse_options_for(&class.0, &class.1);
        let base_dir = std::path::Path::new(name)
            .parent()
            .unwrap_or_else(|| std::path::Path::new("."));
        let t = Instant::now();
        let (expanded_source, mut input_diags) = lrs_tex::input::expand_inputs(source, base_dir);
        let (mut doc, diagnostics) = lrs_tex::parse(&expanded_source, parse_options);
        let parse_time = t.elapsed();
        self.images.set_base(base_dir);
        if source.contains("\\graphicspath") {
            for p in lrs_tex::input::graphics_paths(source) {
                self.images.add_search_path(&p);
            }
        }
        self.images.sync(&doc);
        let mut layout_cfg = layout_config_for(&class.0, &class.1);
        let mut layout_passes = 0;
        let wants_toc = doc
            .blocks
            .iter()
            .any(|b| matches!(b, lrs_tex::Block::TableOfContents));
        let page_refs = has_page_refs(&doc);
        let t = Instant::now();
        resolve_references(&mut doc, None);
        let mut cache_hits = 0u64;
        let mut cache_misses = 0u64;
        let mut layout = {
            layout_passes += 1;
            let image_fp = self.images.fingerprint();
            let Self {
                fonts,
                hyph,
                images,
                cache,
                ..
            } = self;
            let context = context_hash(&doc, None, &layout_cfg.toc, image_fp);
            let mut layouter =
                DocumentLayouter::new(fonts, hyph, images, cache, layout_cfg.clone(), context);
            let result = layouter.layout(&doc);
            cache_hits += layouter.cache_hits();
            cache_misses += layouter.cache_misses();
            result
        };
        update_label_pages(&mut doc, &layout);
        if wants_toc || page_refs {
            let mut last_toc = Vec::new();
            for _ in 0..4 {
                let toc = build_toc(&layout.headings);
                if std::env::var("LRS_DEBUG_TOC").is_ok() {
                    eprintln!(
                        "headings: {:?}",
                        layout
                            .headings
                            .iter()
                            .map(|h| (&h.number, &h.title, h.page))
                            .collect::<Vec<_>>()
                    );
                    eprintln!("toc entries: {}", toc.len());
                }
                let mut pass_doc = doc.clone();
                if page_refs {
                    resolve_references(&mut pass_doc, Some(&layout));
                }
                layout_cfg.toc = toc.clone();
                layout_passes += 1;
                let image_fp = self.images.fingerprint();
                let Self {
                    fonts,
                    hyph,
                    images,
                    cache,
                    ..
                } = self;
                let context = context_hash(&pass_doc, Some(&layout), &toc, image_fp);
                let mut layouter =
                    DocumentLayouter::new(fonts, hyph, images, cache, layout_cfg.clone(), context);
                let next = layouter.layout(&pass_doc);
                cache_hits += layouter.cache_hits();
                cache_misses += layouter.cache_misses();
                update_label_pages(&mut doc, &next);
                let stable = toc_signature(&toc) == toc_signature(&last_toc)
                    && next
                        .headings
                        .iter()
                        .map(|h| h.page)
                        .eq(layout.headings.iter().map(|h| h.page));
                layout = next;
                if stable {
                    break;
                }
                last_toc = toc;
            }
        }
        let layout_time = t.elapsed();
        let t = Instant::now();
        let meta = PdfMetadata {
            title: plain_text(&doc.meta.title),
            author: plain_text(&doc.meta.author),
            subject: String::new(),
            keywords: String::new(),
            creator: "latex-rs".into(),
        };
        let pdf = write_pdf_cached(
            &layout,
            &self.fonts,
            &self.images,
            &meta,
            &PdfOptions {
                compress: self.compress,
            },
            &mut self.pdf_cache,
        );
        let pdf_time = t.elapsed();
        let pages = layout.pages.len();
        let _ = name;
        input_diags.extend(diagnostics);
        CompileResult {
            pdf,
            diagnostics: input_diags,
            stats: CompileStats {
                parse: parse_time,
                layout: layout_time,
                pdf: pdf_time,
                total: start.elapsed(),
                pages,
                layout_passes,
                cache_hits,
                cache_misses,
            },
        }
    }

    pub fn fonts(&self) -> &FontBook {
        &self.fonts
    }

    pub fn reset_cache(&mut self) {
        self.cache.clear();
        self.pdf_cache.clear();
        self.images = ImageStore::default();
    }
}

fn has_page_refs(doc: &Document) -> bool {
    let mut found = false;
    let mut check = |inlines: &mut Vec<Inline>| {
        if find_page_ref(inlines) {
            found = true;
        }
    };
    let mut d = doc.clone();
    lrs_tex::walk_inlines_mut(&mut d, &mut check);
    found
}

fn find_page_ref(inlines: &[Inline]) -> bool {
    inlines.iter().any(|i| match i {
        Inline::Ref {
            kind: RefKind::PageRef,
            ..
        } => true,
        Inline::Link { children, .. }
        | Inline::HBox(children)
        | Inline::Superscript(children)
        | Inline::Subscript(children) => find_page_ref(children),
        _ => false,
    })
}

fn resolve_references(doc: &mut Document, pages: Option<&LayoutResult>) {
    let citations: HashMap<String, usize> = doc
        .citations
        .iter()
        .enumerate()
        .map(|(i, key)| (key.clone(), i + 1))
        .collect();
    let labels = doc.labels.clone();
    let page_map = pages.map(|p| p.anchors.clone()).unwrap_or_default();
    let mut f = |inlines: &mut Vec<Inline>| {
        resolve_inline_vec(inlines, &labels, &citations, &page_map);
    };
    lrs_tex::walk_inlines_mut(doc, &mut f);
}

fn resolve_inline_vec(
    inlines: &mut Vec<Inline>,
    labels: &HashMap<String, lrs_tex::LabelInfo>,
    citations: &HashMap<String, usize>,
    pages: &HashMap<String, u32>,
) {
    for inline in inlines.iter_mut() {
        match inline {
            Inline::Ref { key, kind } => {
                let text = match kind {
                    RefKind::Cite => {
                        let mut nums = Vec::new();
                        for k in key.split(',') {
                            if let Some(n) = citations.get(k.trim()) {
                                nums.push(n.to_string());
                            }
                        }
                        if nums.is_empty() {
                            "[?]".to_string()
                        } else {
                            format!("[{}]", nums.join(", "))
                        }
                    }
                    RefKind::PageRef => {
                        let page = pages
                            .get(key)
                            .copied()
                            .or_else(|| labels.get(key).and_then(|l| l.page));
                        match page {
                            Some(p) => p.to_string(),
                            None => continue,
                        }
                    }
                    RefKind::EqRef => labels
                        .get(key)
                        .and_then(|l| l.number.clone())
                        .map(|n| format!("({n})"))
                        .unwrap_or_else(|| "(??)".to_string()),
                    _ => labels
                        .get(key)
                        .and_then(|l| l.number.clone())
                        .or_else(|| pages.get(key).map(|p| p.to_string()))
                        .unwrap_or_else(|| "??".to_string()),
                };
                *inline = Inline::Text {
                    text,
                    style: lrs_tex::TextStyle::default(),
                };
            }
            Inline::Link { children, .. }
            | Inline::HBox(children)
            | Inline::Superscript(children)
            | Inline::Subscript(children) => {
                resolve_inline_vec(children, labels, citations, pages);
            }
            Inline::Image { .. } => {}
            _ => {}
        }
    }
}

fn build_toc(headings: &[HeadingPlacement]) -> Vec<TocEntry> {
    headings
        .iter()
        .filter(|h| h.page > 0)
        .map(|h| TocEntry {
            level: h.level,
            number: h.number.clone(),
            title: h.title.clone(),
            page: h.page,
        })
        .collect()
}

fn toc_signature(toc: &[TocEntry]) -> Vec<(u8, String, u32)> {
    toc.iter()
        .map(|e| (e.level, e.number.clone(), e.page))
        .collect()
}

fn context_hash(
    doc: &Document,
    layout: Option<&LayoutResult>,
    toc: &[TocEntry],
    image_fingerprint: u64,
) -> u64 {
    let mut labels: Vec<_> = doc
        .labels
        .iter()
        .map(|(k, v)| (k.clone(), v.number.clone(), v.page))
        .collect();
    labels.sort();
    let anchors = layout
        .map(|l| {
            let mut a: Vec<_> = l.anchors.iter().map(|(k, v)| (k.clone(), *v)).collect();
            a.sort();
            a
        })
        .unwrap_or_default();
    let footnotes: Vec<_> = doc
        .footnotes
        .iter()
        .map(|f| (f.number, &f.blocks))
        .collect();
    lrs_tex::hash(&(
        labels,
        doc.citations.clone(),
        anchors,
        toc,
        &doc.meta.title,
        &doc.meta.author,
        &doc.meta.date,
        footnotes,
        image_fingerprint,
    ))
}

fn update_label_pages(doc: &mut Document, layout: &LayoutResult) {
    for (key, label) in doc.labels.iter_mut() {
        if let Some(page) = layout.anchors.get(key) {
            label.page = Some(*page);
        }
    }
    // Headings carry synthetic anchors; expose page numbers through labels
    // that point at the heading's following anchor as usual.
    let _ = layout;
}

fn plain_text(inlines: &[Inline]) -> String {
    let mut out = String::new();
    for inline in inlines {
        match inline {
            Inline::Text { text, .. } => out.push_str(text),
            Inline::Nbsp | Inline::Space(_) => out.push(' '),
            Inline::LineBreak { .. } => out.push(' '),
            Inline::Math(_) => {}
            Inline::Link { children, .. }
            | Inline::HBox(children)
            | Inline::Superscript(children)
            | Inline::Subscript(children) => out.push_str(&plain_text(children)),
            Inline::Image { .. } => {}
            _ => {}
        }
    }
    out.trim().to_string()
}

fn scan_class(source: &str) -> (String, Vec<String>) {
    let mut name = "article".to_string();
    let mut options = Vec::new();
    let Some(pos) = source.find("\\documentclass") else {
        return (name, options);
    };
    let mut rest = &source[pos + "\\documentclass".len()..];
    rest = rest.trim_start();
    if rest.starts_with('[') {
        if let Some(end) = rest.find(']') {
            options = rest[1..end]
                .split(',')
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect();
            rest = &rest[end + 1..];
        }
    }
    rest = rest.trim_start();
    if rest.starts_with('{') {
        if let Some(end) = rest.find('}') {
            name = rest[1..end].trim().to_string();
        }
    }
    (name, options)
}

fn base_size(options: &[String]) -> f64 {
    if options.iter().any(|o| o == "12pt") {
        12.0
    } else if options.iter().any(|o| o == "11pt") {
        11.0
    } else {
        10.0
    }
}

fn parse_options_for(_class: &str, options: &[String]) -> ParseOptions {
    let size = base_size(options);
    let (tw, th) = if size >= 12.0 {
        (390.0, 550.0)
    } else if size >= 11.0 {
        (360.0, 550.0)
    } else {
        (345.0, 550.0)
    };
    ParseOptions {
        base_font_size: size,
        text_width: tw,
        text_height: th,
        margin_left: 134.0,
        margin_top: 125.0,
    }
}

fn layout_config_for(_class: &str, options: &[String]) -> LayoutConfig {
    let size = base_size(options);
    let (tw, th) = if size >= 12.0 {
        (390.0, 550.0)
    } else if size >= 11.0 {
        (360.0, 550.0)
    } else {
        (345.0, 550.0)
    };
    let letter = options.iter().any(|o| o == "letterpaper");
    let (pw, ph) = if letter {
        (614.295, 794.97)
    } else {
        (597.50787, 845.04684)
    };
    LayoutConfig {
        page_width: pw,
        page_height: ph,
        margin_left: 134.0,
        margin_top: 125.0,
        text_width: tw,
        text_height: th,
        top_skip: 10.0,
        footskip: 30.0,
        base_size: size,
        par_indent: if size >= 11.0 { size * 1.5 } else { 15.0 },
        par_skip: 0.0,
        baselineskip: size * 1.2,
        lineskip: 1.0,
        lineskiplimit: 0.0,
        toc: Vec::new(),
    }
}
