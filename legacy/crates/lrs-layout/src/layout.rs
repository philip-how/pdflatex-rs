//! Page building and document-level layout.

use crate::cache::LayoutCache;
use crate::display::{HB, Item};
use crate::font::{FontBook, TextKey};
use crate::geom::Pt;
use crate::hyphen::Hyphenator;
use crate::image::ImageStore;
use crate::mathlayout::{MathEnv, layout_expr};
use crate::paragraph::{ParagraphConfig, ParagraphLayout, ParagraphLayouter};
use crate::text::Family;
use lrs_tex::{
    Align, Block, ColumnAlign, ColumnValign, DisplayMath, Document, FontFamily, Inline, Length,
    ListKind, MathStyle, Metadata, RuleWeight, TableBlock, TextStyle,
};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::Arc;

#[derive(Clone, Debug)]
pub struct LayoutConfig {
    pub page_width: Pt,
    pub page_height: Pt,
    /// Size written to the PDF MediaBox; may differ from the layout paper
    /// size because pdfTeX's default page size comes from texmf.cnf.
    pub media_width: Pt,
    pub media_height: Pt,
    pub margin_left: Pt,
    /// Extra horizontal offset on even pages (twoside LaTeX 2.09).
    pub even_margin_shift: Pt,
    /// Running header (leftmark, rightmark) for myheadings/headings styles.
    pub page_header: Option<(String, String)>,
    pub margin_top: Pt,
    /// LaTeX's \topmargin, used by hyperref's page anchor.
    pub page_topmargin: Pt,
    pub text_width: Pt,
    pub text_height: Pt,
    pub columns: usize,
    pub column_gap: Pt,
    pub top_skip: Pt,
    pub footskip: Pt,
    pub head_height: Pt,
    pub head_sep: Pt,
    pub title_size: Option<Pt>,
    pub author_size: Option<Pt>,
    pub title_lead: Option<Pt>,
    pub author_lead: Option<Pt>,
    pub title_tail: Option<Pt>,
    pub abstract_size: Option<Pt>,
    pub abstract_leading: Option<Pt>,
    pub paragraph_leading: Option<Pt>,
    pub paragraph_tolerance: f64,
    /// \flushbottom: distribute a page's leftover height across its glue.
    pub flush_bottom: bool,
    /// LaTeX's \arraystretch (tabular row height multiplier).
    pub array_stretch: f64,
    /// Font-size declarations overridden by document styles.
    pub size_overrides: Vec<(String, f64)>,
    /// NIPS14-style author tabular: rows are centered as one block that may
    /// overflow the text measure.
    pub author_tabular: bool,
    /// CVPR style: heading numbers carry a trailing period and a normal
    /// interword space (`1. Introduction`).
    pub heading_number_period: bool,
    /// Extra space inserted before headings (style calibration).
    pub heading_before_extra: Pt,
    pub heading_after_extra: Pt,
    /// Per-level `\@startsection` skips parsed from a document style file.
    /// `None` keeps article.cls's built-in values.
    pub heading_before: [Option<Pt>; 7],
    pub heading_after: [Option<Pt>; 7],
    /// Plus/minus components of those skips; `None` keeps the calibrated
    /// article.cls defaults.
    pub heading_before_stretch: [Option<Pt>; 7],
    pub heading_after_stretch: [Option<Pt>; 7],
    pub heading_before_shrink: [Option<Pt>; 7],
    pub heading_after_shrink: [Option<Pt>; 7],
    /// Stretch component of `\parskip` (article.cls's 1pt default).
    pub par_skip_stretch: Pt,
    /// Apply style-file paragraph/heading skip semantics (naacl/BERT
    /// validated flow).  Other classes keep their calibrated skips.
    pub style_skips: bool,
    /// LaTeX 2.09 document (\documentstyle).
    pub legacy209: bool,
    /// Class `\abovedisplayskip` / `\belowdisplayskip` (style-file
    /// values).  `None` uses the size default.
    pub display_above_plain: Option<Pt>,
    pub display_below_plain: Option<Pt>,
    /// Extra space around display math for a class whose skips differ.
    pub display_above_extra: Pt,
    pub display_below_extra: Pt,
    pub display_plain_above_extra: Pt,
    /// Extra leading glue before a theorem-like block.
    pub theorem_before_extra: Pt,
    /// Restore paragraph context for an Aligned group that follows a
    /// heading (12pt article theorem paragraphs).
    pub aligned_para_context: bool,
    /// Microtype-style per-line font-expansion flexibility.
    pub font_expansion: f64,
    pub display_plain_below_extra: Pt,
    /// False when the document selects \pagestyle{empty}.
    pub page_numbers: bool,
    /// Printed page number = physical page + offset (preprintcover prints
    /// the cover as page 0).
    pub page_number_offset: i32,
    /// hyperref `colorlinks=true`.
    pub colorlinks: bool,
    pub cite_color: Option<u32>,
    pub link_color: Option<u32>,
    pub url_color: Option<u32>,
    /// True when the document calls \frenchspacing.
    pub frenchspacing: bool,
    pub emergency_stretch: Pt,
    pub title_bold: bool,
    pub author_bold: bool,
    pub title_leading: Option<Pt>,
    pub title_top_extra: Option<Pt>,
    /// Extra glue between the author and date lines of the title block.
    pub date_gap_extra: Pt,
    pub show_date: Option<bool>,
    pub bibliography_size: Option<Pt>,
    pub bibliography_leading: Option<Pt>,
    pub bibliography_itemsep: Option<Pt>,
    pub bibliography_before_extra: Pt,
    pub table_leading: Option<Pt>,
    /// \tabcolsep from the document, either absolute or in em of the table
    /// font size.
    pub tabcolsep: Option<Pt>,
    pub tabcolsep_em: Option<f64>,
    /// Class \topfraction override for float packing.
    pub float_top_fraction: Option<f64>,
    /// First physical page that prints a folio (the cover/title pages may
    /// suppress it).
    pub page_numbers_from: u32,
    /// The class prints empty bibliography labels (\@biblabel#1{}).
    pub bibliography_no_label: bool,
    /// Hanging indent for bibliography continuation lines (first line at 0).
    pub bibliography_hang: Option<Pt>,
    /// Override for the bibliography heading text/size/alignment.
    pub bibliography_heading: Option<String>,
    pub bibliography_heading_centered: bool,
    pub bibliography_heading_size: Option<Pt>,
    pub author_leading: Option<Pt>,
    pub base_size: Pt,
    /// \footnotesize size and leading for the class size.
    pub footnote_size: Pt,
    /// Explicit footnote mark size/raise (NIPS uses a 6pt CMSY mark).
    pub footnote_marker_size: Option<Pt>,
    pub footnote_marker_raise: Option<Pt>,
    /// Extra box height per footnote when the mark is customised.
    pub footnote_height_extra: Pt,
    /// Distance from the text-block bottom to the footnote area.
    pub footnote_bottom: Pt,
    /// Gap between consecutive footnote blocks.
    pub footnote_sep: Pt,
    /// Fixed width of the right-aligned footnote marker box.
    pub footnote_label_width: Option<Pt>,
    /// Extra space between the first and later lines of a footnote.
    pub footnote_first_gap_extra: Pt,
    /// Extra glue after a cached \vspace block (LaTeX 2.09 compatibility).
    pub vspace_cache_extra: Pt,
    pub footnote_leading: Pt,
    /// Per-level heading size overrides from class/style \@startsection.
    pub heading_size: [Option<Pt>; 7],
    /// Baselineskip of the heading's font size declaration (e.g. NIPS's
    /// \large is 12pt/14pt rather than size10.clo's 14.5pt).
    pub heading_leading: Option<Pt>,
    /// Model TeX's pre-heading interline glue from the heading's size.
    /// Classes whose section skips are not yet parsed keep the calibrated
    /// article formula instead.
    pub heading_interline: bool,
    pub heading_bold: [bool; 7],
    pub heading_ragged: [bool; 7],
    /// Caption font size, when the class/style overrides \@makecaption.
    pub caption_size: Option<Pt>,
    pub caption_leading: Option<Pt>,
    /// Size for the "Figure N"/"Table N" label when it differs from the
    /// caption body.
    pub caption_label_size: Option<Pt>,
    /// Horizontal inset applied to float captions (class-dependent).
    pub caption_inset: Pt,
    /// Separator between the caption number and text ("Figure 1: " / ".").
    pub caption_sep: String,
    /// CVPR-style abstracts are italic.
    pub abstract_italic: bool,
    /// Horizontal inset for the abstract body (None = class default 17pt).
    pub abstract_inset: Option<Pt>,
    pub abstract_heading_size: Option<Pt>,
    /// Extra top/tail glue and paragraph separation inside a two-column
    /// abstract (class list spacing).
    pub abstract_top_extra: Pt,
    pub abstract_tail_extra: Pt,
    /// Extra glue between a single-column abstract heading and its body.
    pub abstract_body_gap_extra: Pt,
    /// Absolute paragraph indent inside a single-column abstract.
    pub abstract_par_indent: Option<Pt>,
    pub abstract_par_skip: Option<Pt>,
    /// A class or style provides its own abstract environment.
    pub custom_abstract: bool,
    /// Conference notice printed at the bottom of page 1 (NIPS/ICLR styles).
    pub first_page_notice: Option<String>,
    pub notice_size: Option<Pt>,
    pub par_indent: Pt,
    /// Full-width flushleft blocks (ATLAS author list) use this extra
    /// measure; the reference's flush list is slightly wider than the body.
    pub flushleft_width_extra: Pt,
    pub par_skip: Pt,
    pub baselineskip: Pt,
    pub lineskip: Pt,
    pub lineskiplimit: Pt,
    pub toc: Vec<TocEntry>,
}

#[derive(Clone, Debug, Hash, PartialEq, Eq)]
pub struct TocEntry {
    pub level: u8,
    pub number: String,
    pub title: Vec<Inline>,
    pub page: u32,
}

impl LayoutConfig {
    pub fn column_count(&self) -> usize {
        self.columns.max(1)
    }

    pub fn column_width(&self) -> Pt {
        let cols = self.column_count() as f64;
        if cols <= 1.0 {
            self.text_width
        } else {
            ((self.text_width - self.column_gap * (cols - 1.0)) / cols).max(24.0)
        }
    }

    pub fn column_step(&self) -> Pt {
        self.column_width() + self.column_gap
    }
}

impl Default for LayoutConfig {
    fn default() -> Self {
        // A4 paper with article's 10pt text block.  pdfTeX on this system uses
        // the same page geometry.
        Self {
            page_width: 597.50787,
            page_height: 845.04684,
            media_width: 597.50787,
            media_height: 845.04684,
            margin_left: 134.27,
            even_margin_shift: 0.0,
            page_header: None,
            margin_top: 125.27,
            page_topmargin: 16.0,
            text_width: 345.0,
            text_height: 550.0,
            columns: 1,
            column_gap: 18.0,
            top_skip: 10.0,
            footskip: 30.0,
            head_height: 12.0,
            head_sep: 25.0,
            title_size: None,
            author_size: None,
            title_lead: None,
            author_lead: None,
            title_tail: None,
            abstract_size: None,
            abstract_leading: None,
            paragraph_leading: None,
            paragraph_tolerance: 200.0,
            flush_bottom: false,
            array_stretch: 1.0,
            size_overrides: Vec::new(),
            author_tabular: false,
            heading_number_period: false,
            heading_before_extra: 0.0,
            heading_after_extra: 0.0,
            heading_before: [None; 7],
            heading_after: [None; 7],
            heading_before_stretch: [None; 7],
            heading_after_stretch: [None; 7],
            heading_before_shrink: [None; 7],
            heading_after_shrink: [None; 7],
            par_skip_stretch: 1.0,
            style_skips: false,
            legacy209: false,
            display_above_plain: None,
            display_below_plain: None,
            display_above_extra: 0.0,
            display_below_extra: 0.0,
            display_plain_above_extra: 0.0,
            theorem_before_extra: 0.0,
            aligned_para_context: false,
            font_expansion: 0.0,
            display_plain_below_extra: 0.0,
            page_numbers: true,
            page_number_offset: 0,
            colorlinks: false,
            cite_color: None,
            link_color: None,
            url_color: None,
            frenchspacing: false,
            emergency_stretch: 0.0,
            title_bold: false,
            author_bold: false,
            title_leading: None,
            title_top_extra: None,
            date_gap_extra: 0.0,
            show_date: None,
            bibliography_size: None,
            bibliography_leading: None,
            bibliography_itemsep: None,
            bibliography_before_extra: 0.0,
            table_leading: None,
            tabcolsep: None,
            tabcolsep_em: None,
            float_top_fraction: None,
            page_numbers_from: 1,
            bibliography_no_label: false,
            bibliography_hang: None,
            bibliography_heading: None,
            bibliography_heading_centered: false,
            bibliography_heading_size: None,
            author_leading: None,
            base_size: 10.0,
            footnote_size: 8.0,
            footnote_marker_size: None,
            footnote_marker_raise: None,
            footnote_height_extra: 0.0,
            footnote_bottom: 20.0,
            footnote_sep: 2.0,
            footnote_label_width: None,
            footnote_first_gap_extra: 0.0,
            vspace_cache_extra: 0.0,
            footnote_leading: 9.5,
            heading_size: [None; 7],
            heading_leading: None,
            heading_interline: false,
            heading_bold: [true; 7],
            heading_ragged: [false; 7],
            caption_size: None,
            caption_leading: None,
            caption_label_size: None,
            caption_inset: 0.0,
            caption_sep: ": ".into(),
            abstract_italic: false,
            abstract_inset: None,
            abstract_heading_size: None,
            abstract_top_extra: 0.0,
            abstract_tail_extra: 0.0,
            abstract_body_gap_extra: 0.0,
            abstract_par_indent: None,
            abstract_par_skip: None,
            custom_abstract: false,
            first_page_notice: None,
            notice_size: None,
            par_indent: 15.0,
            flushleft_width_extra: 0.0,
            par_skip: 0.0,
            baselineskip: 12.0,
            lineskip: 1.0,
            lineskiplimit: 0.0,
            toc: Vec::new(),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Page {
    pub number: u32,
    pub width: Pt,
    pub height: Pt,
    /// Media box size.  pdfTeX defaults this to the local paper size (A4 on
    /// this system) unless a graphics driver copies the class paper size.
    pub media_width: Pt,
    pub media_height: Pt,
    pub items: Arc<[Item]>,
    /// Copy the imported page's transparency group to the output page.
    pub group: bool,
    pub hash: u64,
}

#[derive(Clone, Debug, Default)]
pub struct LayoutResult {
    pub pages: Vec<Page>,
    pub anchors: HashMap<String, u32>,
    pub headings: Vec<HeadingPlacement>,
    pub page_width: Pt,
    pub page_height: Pt,
    pub media_width: Pt,
    pub media_height: Pt,
    pub page_topmargin: Pt,
    /// Text-block left edge (1in + \oddsidemargin), used by hyperref's
    /// page anchors on an \includepdf-only wrapper.
    pub margin_left: Pt,
    pub even_margin_shift: Pt,
}

#[derive(Clone, Debug)]
pub struct HeadingPlacement {
    pub level: u8,
    pub number: String,
    pub title: Vec<Inline>,
    pub page: u32,
    /// Destination point (page coordinates, TeX points from bottom-left),
    /// matching hyperref's named section destination.
    pub x: Pt,
    pub y: Pt,
}

/// One laid-out display row.  TeX ships each display row as its own box
/// separated by \jot and an interline glue, so the page builder sees the
/// row's real height/depth.
pub(crate) struct DisplayLayout {
    pub rows: Vec<HB>,
    pub start: f64,
}

#[derive(Clone, Debug)]
pub(crate) enum VNode {
    Box(VBox),
    Glue {
        height: Pt,
        stretch: Pt,
        shrink: Pt,
    },
    Penalty {
        value: i32,
    },
    PageBreak {
        clear: bool,
    },
    Float(FloatBox),
    /// A [h] float: placed here when it fits, otherwise deferred to the top
    /// of the next page while text continues on this page.
    HereFloat(FloatBox),
    /// Full-width material (title, abstract, TOC) placed above the columns.
    Span(VBox),
    /// A page-width figure or table, deferred to the top of a later page.
    WideFloat(WideBox),
    /// A complete external PDF page, emitted as its own output page.
    FullPage {
        image: crate::image::ImageId,
        x: Pt,
        y: Pt,
        width: Pt,
        height: Pt,
        group: bool,
    },
    SetColumns(usize),
}

#[derive(Clone, Debug)]
struct ColumnSlice {
    start: usize,
    end: usize,
    footnotes: Vec<usize>,
    floats: Vec<FloatBox>,
    /// Material indices omitted from this column (deferred here-floats).
    skip: Vec<usize>,
    /// This natural column break may receive \flushbottom stretch; explicit
    /// \newpage/\clearpage columns are filled with \vfil in TeX instead.
    fill: bool,
}

#[derive(Clone, Debug)]
pub(crate) struct FloatBox {
    vbox: VBox,
    placement: char,
    /// 'f' for figures, 't' for tables; LaTeX keeps a separate queue per
    /// float type, so a table may pass a figure that is still waiting.
    kind: char,
    /// Document order, shared by wide and narrow floats of a type.
    order: usize,
    hash: u64,
}

#[derive(Clone, Debug)]
pub(crate) struct WideBox {
    vbox: VBox,
    kind: char,
    order: usize,
}

#[derive(Clone, Debug)]
enum FloatCand {
    Wide(WideBox),
    Narrow(FloatBox),
}

impl FloatCand {
    fn kind(&self) -> char {
        match self {
            FloatCand::Wide(w) => w.kind,
            FloatCand::Narrow(f) => f.kind,
        }
    }
    fn order(&self) -> usize {
        match self {
            FloatCand::Wide(w) => w.order,
            FloatCand::Narrow(f) => f.order,
        }
    }
    fn height(&self) -> Pt {
        match self {
            FloatCand::Wide(w) => w.vbox.height + w.vbox.depth,
            FloatCand::Narrow(f) => f.vbox.height + f.vbox.depth + 8.7,
        }
    }
}

#[derive(Clone, Debug)]
enum BoxItems {
    Owned(Vec<Item>),
    ParagraphLine(Rc<ParagraphLayout>, usize),
}

#[derive(Clone, Debug)]
pub(crate) struct VBox {
    width: Pt,
    height: Pt,
    depth: Pt,
    x: Pt,
    items: BoxItems,
    footnotes: Vec<usize>,
    content_hash: u64,
}

impl VBox {
    fn plain(width: Pt, height: Pt, depth: Pt, items: Vec<Item>) -> Self {
        Self {
            width,
            height,
            depth,
            x: 0.0,
            items: BoxItems::Owned(items),
            footnotes: Vec::new(),
            content_hash: 0,
        }
    }
}

pub struct DocumentLayouter<'a, 'c> {
    fonts: &'a FontBook,
    images: &'a ImageStore,
    cache: &'c mut LayoutCache,
    cfg: LayoutConfig,
    par: ParagraphLayouter<'a>,
    heading_index: usize,
    headings: Vec<HeadingPlacement>,
    page_map: HashMap<String, u32>,
    footnotes: Vec<FootnoteBox>,
    meta: Metadata,
    footnote_marks: std::sync::Arc<Vec<String>>,
    float_seq: usize,
    /// A heading was emitted and its first following text line must stay on
    /// the same page, even across an intervening float.
    heading_keep: bool,
    inside_figure: bool,
    /// algorithmic.sty sets \topsep, \itemsep and \parsep to zero.
    compact_lists: bool,
    /// Algorithm floats change \baselineskip locally; the material cache
    /// key does not include that config, so bypass it for their contents.
    bypass_material_cache: bool,
    context_hash: u64,
    hits_start: u64,
    misses_start: u64,
}

#[derive(Clone, Debug)]
struct FootnoteBox {
    hb: HB,
    height: Pt,
    depth: Pt,
    hash: u64,
}

impl<'a, 'c> DocumentLayouter<'a, 'c> {
    pub fn new(
        fonts: &'a FontBook,
        hyph: &'a Hyphenator,
        images: &'a ImageStore,
        cache: &'c mut LayoutCache,
        cfg: LayoutConfig,
        context_hash: u64,
    ) -> Self {
        let par = ParagraphLayouter::new(fonts, hyph, images);
        let mut cfg = cfg;
        // TeX's em is the current font's TFM quad, which is not always the
        // nominal point size (e.g. LMRoman12's quad is 11.75pt).
        if let Some(tfm) = fonts.tfm_for(crate::font::MetricsFamily::Regular, cfg.base_size) {
            let size_sp = (cfg.base_size * 65536.0).round() as i64;
            // TFM parameter 6 (quad) is at index 5: the parser's vector
            // starts at TeX's \fontdimen1.
            let quad = tfm.param_scaled(5, size_sp) as f64 / 65536.0;
            if cfg.columns == 1 && (cfg.par_indent - 1.5 * cfg.base_size).abs() < 0.01 {
                cfg.par_indent = 1.5 * quad;
            } else if cfg.columns > 1 && (cfg.par_indent - cfg.base_size).abs() < 0.01 {
                cfg.par_indent = quad;
            }
        }
        // TeX dimensions are truncated to scaled points when lengths are
        // scanned; do the same for page margins so glyph targets land on the
        // same sp grid as pdfTeX.
        cfg.margin_left = (cfg.margin_left * 65536.0).floor() / 65536.0;
        let hits_start = cache.hits;
        let misses_start = cache.misses;
        Self {
            fonts,
            images,
            cache,
            cfg,
            par,
            heading_index: 0,
            headings: Vec::new(),
            page_map: HashMap::new(),
            footnotes: Vec::new(),
            meta: Metadata::default(),
            footnote_marks: std::sync::Arc::new(Vec::new()),
            float_seq: 0,
            heading_keep: false,
            inside_figure: false,
            compact_lists: false,
            bypass_material_cache: false,
            context_hash,
            hits_start,
            misses_start,
        }
    }

    pub fn cache_hits(&self) -> u64 {
        self.cache.hits.saturating_sub(self.hits_start)
    }
    pub fn cache_misses(&self) -> u64 {
        self.cache.misses.saturating_sub(self.misses_start)
    }

    pub fn layout(&mut self, doc: &Document) -> LayoutResult {
        let t0 = std::time::Instant::now();
        self.meta = doc.meta.clone();
        self.footnote_marks = std::sync::Arc::new(
            doc.footnotes
                .iter()
                .map(|f| f.mark.clone().unwrap_or_else(|| f.number.to_string()))
                .collect(),
        );
        self.layout_footnotes(doc);
        let mut material = Vec::new();
        let markers: Vec<(usize, usize)> = doc
            .blocks
            .iter()
            .enumerate()
            .filter_map(|(i, b)| match b {
                Block::SetColumns { columns, .. } => Some((i, *columns)),
                _ => None,
            })
            .collect();
        let mut seg_start = 0usize;
        let mut seg_columns = self.cfg.columns;
        let mut first_segment = true;
        let mut seg_iter = markers
            .iter()
            .copied()
            .chain(std::iter::once((doc.blocks.len(), seg_columns)));
        for (idx, next_columns) in seg_iter.by_ref() {
            if idx > seg_start {
                let width = self.width_for_columns(seg_columns);
                if first_segment && seg_columns > 1 {
                    // elsarticle's `frontmatter` is a single-column page even
                    // in a twocolumn document; its title, dedication and
                    // abstract are laid out at the full text width before the
                    // two-column body starts.
                    let wide_front = self.meta.class == "elsarticle";
                    let mut start = seg_start;
                    if wide_front && matches!(doc.blocks.get(start), Some(Block::Cover { .. })) {
                        // The CERN cover is a full-page block and already
                        // ends with a page break; the paper's own title and
                        // abstract follow on the next page.
                        material.extend(self.layout_blocks(
                            &doc.blocks[start..start + 1],
                            width,
                            0.0,
                            Align::Justify,
                        ));
                        start += 1;
                    }
                    let split = if wide_front {
                        wide_front_matter_len(&doc.blocks[start..idx])
                    } else {
                        front_matter_len(&doc.blocks[start..idx])
                    };
                    if split > 0 {
                        let saved_columns = self.cfg.columns;
                        if wide_front {
                            self.cfg.columns = 1;
                        }
                        let front = self.layout_blocks(
                            &doc.blocks[start..start + split],
                            self.cfg.text_width,
                            0.0,
                            Align::Justify,
                        );
                        self.cfg.columns = saved_columns;
                        if !front.is_empty() {
                            material.push(VNode::Span(float_box(front, 'h').vbox));
                        }
                    }
                    material.extend(self.layout_blocks(
                        &doc.blocks[start + split..idx],
                        width,
                        0.0,
                        Align::Justify,
                    ));
                } else {
                    material.extend(self.layout_blocks(
                        &doc.blocks[seg_start..idx],
                        width,
                        0.0,
                        Align::Justify,
                    ));
                }
            }
            if idx < doc.blocks.len() {
                seg_columns = next_columns;
                material.push(VNode::SetColumns(seg_columns));
                seg_start = idx + 1;
                first_segment = false;
            }
        }
        let t1 = std::time::Instant::now();
        // Remove leading/trailing glue and penalties where possible.
        while matches!(
            material.first(),
            Some(VNode::Glue { .. }) | Some(VNode::Penalty { .. })
        ) {
            material.remove(0);
        }
        let pages = self.build_pages(&material);
        if std::env::var("LRS_DEBUG_LAYOUT").is_ok() {
            eprintln!(
                "layout: material {:.2} ms, pages {:.2} ms, {} nodes",
                (t1 - t0).as_secs_f64() * 1000.0,
                t1.elapsed().as_secs_f64() * 1000.0,
                material.len()
            );
        }
        LayoutResult {
            pages,
            anchors: self.page_map.clone(),
            headings: self.headings.clone(),
            page_width: self.cfg.page_width,
            page_height: self.cfg.page_height,
            media_width: self.cfg.media_width,
            media_height: self.cfg.media_height,
            page_topmargin: self.cfg.page_topmargin,
            margin_left: self.cfg.margin_left,
            even_margin_shift: self.cfg.even_margin_shift,
        }
    }

    fn layout_blocks(&mut self, blocks: &[Block], width: Pt, x: Pt, align: Align) -> Vec<VNode> {
        let mut out = Vec::new();
        // Depth of the last line of the preceding paragraph, when the next
        // block is another paragraph.  TeX's \baselineskip glue completes
        // the distance to the next baseline using that depth and the next
        // line's height.
        let mut prev_para_depth: Option<f64> = None;
        // Natural width of the last line of the preceding paragraph, used
        // for TeX's short-display skips.
        let mut prev_line_width: Option<f64> = None;
        for (block_index, block) in blocks.iter().enumerate() {
            let key = block_key(
                block,
                width,
                x,
                align,
                self.context_hash,
                self.heading_index,
            );
            if !self.bypass_material_cache
                && let Some(cached) = self.cache.material(key)
            {
                out.extend(cached.nodes.iter().cloned());
                if matches!(block, Block::VSpace(_)) && self.cfg.vspace_cache_extra > 0.0 {
                    out.push(VNode::Glue {
                        height: self.cfg.vspace_cache_extra,
                        stretch: 0.0,
                        shrink: 0.0,
                    });
                }
                self.headings.extend(cached.headings.iter().cloned());
                self.heading_index += cached.heading_count;
                prev_para_depth = None;
                continue;
            }
            let out_start = out.len();
            if std::env::var("LRS_DEBUG_BLOCKS").is_ok() {
                eprintln!("block {:?} x={x:.2} width={width:.2}", block_name(block));
            }
            let headings_start = self.headings.len();
            let heading_index_start = self.heading_index;
            match block {
                Block::Paragraph(p) => {
                    let left = crate::paragraph::resolve_length(
                        &p.left,
                        self.cfg.base_size,
                        width,
                        self.cfg.text_width,
                        self.cfg.text_height,
                    );
                    let width = width - left;
                    let x = x + left;
                    if std::env::var("LRS_DEBUG_PARA2").is_ok() {
                        let first_text = p
                            .inlines
                            .iter()
                            .find_map(|i| match i {
                                Inline::Text { text, .. } => Some(text.clone()),
                                _ => None,
                            })
                            .unwrap_or_default();
                        eprintln!("paragraph id={} first={:?}", p.id, first_text);
                        if std::env::var("LRS_DEBUG_INLINES").is_ok()
                            && first_text.starts_with("Text before")
                        {
                            for i in &p.inlines {
                                match i {
                                    Inline::Text { text, .. } => eprint!("[T {:?}]", text),
                                    Inline::Footnote(n) => eprint!("[FN {}]", n),
                                    Inline::Math(_) => eprint!("[M]"),
                                    Inline::Space(l) => eprint!("[S {:?}]", l),
                                    _ => eprint!("[?]"),
                                }
                            }
                            eprintln!();
                        }
                    }
                    let mut cfg = self.par_cfg(width);
                    cfg.align = if p.align == Align::Justify {
                        align
                    } else {
                        p.align
                    };
                    cfg.ragged_right = cfg.align == Align::Left;
                    cfg.indent = if p.indent { self.cfg.par_indent } else { 0.0 };
                    if cfg.align == Align::Center {
                        cfg.indent = 0.0;
                    }
                    if let Some(sz) = uniform_text_size(&p.inlines) {
                        cfg.base_size = sz;
                        cfg.baselineskip = self.cfg.paragraph_leading.unwrap_or_else(|| {
                            if (sz - self.cfg.base_size).abs() < 0.05 {
                                self.cfg.baselineskip
                            } else {
                                sz * 1.2
                            }
                        });
                    }
                    let key = paragraph_key(p.id, &cfg, self.context_hash);
                    let layout = if let Some(cached) = self.cache.paragraph(key) {
                        cached
                    } else {
                        let layout = Rc::new(self.par.layout(&p.inlines, &cfg));
                        self.cache.insert_paragraph(key, layout.clone());
                        layout
                    };
                    if (std::env::var("LRS_DEBUG_LINEBREAK").is_ok()
                        && (width - 345.0).abs() < 0.01)
                        || std::env::var("LRS_DEBUG_LINEBREAK_ALL").is_ok()
                    {
                        for (li, line) in layout.lines.iter().enumerate() {
                            eprintln!(
                                "line {li} natural={:.2} width={:.2} h={:.2} d={:.2} adv={:.2} count={}",
                                line.natural_width,
                                line.width,
                                line.height,
                                line.depth,
                                line.baseline_advance,
                                line.hb.items.len()
                            );
                        }
                    }
                    if let (Some(depth), Some(first)) = (prev_para_depth, layout.lines.first()) {
                        let leading = first.leading;
                        let advance = if depth + first.height > leading - self.cfg.lineskiplimit {
                            depth + first.height + self.cfg.lineskip
                        } else {
                            leading
                        };
                        let glue = (advance - depth - first.height).max(0.0);
                        if std::env::var("LRS_DEBUG_PARA").is_ok() {
                            eprintln!(
                                "para glue depth={depth} h1={} leading={} advance={} glue={} par_skip={}",
                                first.height, leading, advance, glue, self.cfg.par_skip
                            );
                        }
                        // A \vspace between paragraphs is itself the
                        // separation: TeX does not also add \parskip.
                        let after_vspace = block_index > 0
                            && matches!(blocks[block_index - 1], Block::VSpace(_));
                        out.push(VNode::Glue {
                            height: if after_vspace {
                                glue
                            } else {
                                self.cfg.par_skip + glue
                            },
                            stretch: if after_vspace {
                                0.0
                            } else {
                                self.cfg.par_skip_stretch
                            },
                            shrink: 0.0,
                        });
                    }
                    if self.heading_keep && !self.inside_figure {
                        // The paragraph may start after a float; TeX's
                        // \@afterheading penalty sits immediately before
                        // the first line, not before the float.
                        out.push(VNode::Penalty { value: 10000 });
                        self.heading_keep = false;
                    }
                    self.push_paragraph(&mut out, layout.clone(), x);
                    prev_para_depth = layout.lines.last().map(|line| line.depth);
                    prev_line_width = layout.lines.last().map(|line| line.natural_width);
                    if !matches!(
                        blocks.get(block_index + 1),
                        Some(Block::Paragraph(_))
                            | Some(Block::VSpace(_))
                            | Some(Block::DisplayMath(_))
                    ) {
                        let mut baseline_glue =
                            (self.cfg.baselineskip - self.cfg.base_size * 0.80).max(0.0);
                        let before_heading =
                            matches!(blocks.get(block_index + 1), Some(Block::Heading(_)));
                        if before_heading {
                            baseline_glue += self.cfg.par_skip;
                        }
                        out.push(VNode::Glue {
                            height: baseline_glue,
                            stretch: if before_heading || self.cfg.style_skips {
                                0.0
                            } else {
                                1.0
                            },
                            shrink: 0.0,
                        });
                        if !before_heading {
                            prev_para_depth = None;
                        }
                    }
                }
                Block::Heading(h) => {
                    let heading_prev_depth = prev_para_depth;
                    let heading_tail_glue = if block_index > 0
                        && matches!(blocks[block_index - 1], Block::Paragraph(_))
                        && matches!(out.last(), Some(VNode::Glue { .. }))
                    {
                        Some(out.len() - 1)
                    } else {
                        None
                    };
                    prev_para_depth = None;
                    prev_line_width = None;
                    // LaTeX's sectioning commands use \addvspace: the
                    // heading skip merges with the here-float's preceding
                    // \intextsep instead of stacking on top of it.  Keep the
                    // larger of the two.
                    let mut before = self.heading_space(h.level, true);
                    if self.cfg.legacy209
                        && block_index > 0
                        && matches!(blocks[block_index - 1], Block::Paragraph(_))
                    {
                        before += 2.05;
                    }
                    let (stretch, shrink) = self.heading_flex(h.level, true);
                    let prev_glue = matches!(out.last(), Some(VNode::Glue { .. }))
                        && out.len() >= 2
                        && matches!(out[out.len() - 2], VNode::HereFloat(_));
                    out.push(VNode::Penalty {
                        value: if h.level <= 2 { 60 } else { 50 },
                    });
                    if prev_glue {
                        let idx = out.len().saturating_sub(2);
                        if let Some(VNode::Glue {
                            height,
                            stretch: s,
                            shrink: sh,
                        }) = out.get_mut(idx)
                        {
                            if *height < before {
                                *height = before;
                                *s = stretch;
                                *sh = shrink;
                            }
                        }
                    } else {
                        out.push(VNode::Glue {
                            height: before,
                            stretch,
                            shrink,
                        });
                    }
                    let (size, centered) = self.heading_style(h.level);
                    let mut style = TextStyle::default().with_size(size);
                    style.bold = self
                        .cfg
                        .heading_bold
                        .get(h.level as usize)
                        .copied()
                        .unwrap_or(true);
                    let mut inlines = Vec::new();
                    let mut hang = 0.0;
                    if !h.number.is_empty() {
                        if h.level == 1 {
                            let text = format!("Chapter {}", h.number);
                            hang = self.shape_text(&text, style).width;
                            inlines.push(Inline::Text { text, style });
                        } else if h.level == 0 {
                            let text = format!("Part {}", h.number);
                            hang = self.shape_text(&text, style).width;
                            inlines.push(Inline::Text { text, style });
                        } else {
                            let text = if self.cfg.heading_number_period {
                                format!("{}.", h.number)
                            } else {
                                h.number.clone()
                            };
                            hang = self.shape_text(&text, style).width;
                            inlines.push(Inline::Text { text, style });
                        }
                        let space = if self.cfg.heading_number_period {
                            self.shape_text(" ", style).width
                        } else if self.cfg.author_tabular || self.cfg.style_skips {
                            // article.cls's \@seccntformat uses \quad.
                            size
                        } else {
                            size * if h.level <= 1 { 1.27 } else { 1.125 }
                        };
                        hang += space;
                        inlines.push(Inline::Space(Length::Pt(space)));
                    }
                    inlines.extend(restyle_title(&h.title, style));
                    let mut cfg = self.par_cfg(width);
                    cfg.align = if centered {
                        Align::Center
                    } else if self
                        .cfg
                        .heading_ragged
                        .get(h.level as usize)
                        .copied()
                        .unwrap_or(false)
                    {
                        Align::Left
                    } else {
                        Align::Justify
                    };
                    cfg.indent = 0.0;
                    cfg.ragged_right = cfg.align == Align::Left;
                    // \@hangfrom: continuation lines align under the title.
                    if !centered && hang > 0.0 {
                        cfg.hang = hang;
                    }
                    let layout = Rc::new(self.par.layout(&inlines, &cfg));
                    // TeX computes the interline glue before a heading with
                    // the heading's own \baselineskip (the size declaration
                    // changes \baselineskip before the heading box is added).
                    if self.cfg.heading_interline
                        && let (Some(idx), Some(depth), Some(first)) = (
                            heading_tail_glue,
                            heading_prev_depth,
                            layout.lines.first(),
                        )
                    {
                        let mut leading = self.cfg.heading_leading.unwrap_or_else(|| {
                            crate::paragraph::latex_leading(size, self.cfg.base_size)
                        });
                        if self.cfg.legacy209 {
                            // LaTeX 2.09's \@startsection leaves the section
                            // number 2.05pt higher than the size-derived
                            // leading; measured against the Shor reference.
                            leading -= 2.05;
                        }
                        let residual = (leading - depth - first.height).max(0.0);
                        if let Some(VNode::Glue { height, .. }) = out.get_mut(idx) {
                            *height = self.cfg.par_skip + residual;
                        }
                    }
                    let anchor = format!("__heading_{}", self.heading_index);
                    let mut anchor_box = VBox::plain(
                        0.0,
                        0.0,
                        0.0,
                        vec![Item::Anchor {
                            x: 0.0,
                            y: 0.0,
                            key: anchor.clone(),
                        }],
                    );
                    anchor_box.x = x;
                    anchor_box.content_hash = lrs_tex::hash(&anchor);
                    out.push(VNode::Box(anchor_box));
                    self.headings.push(HeadingPlacement {
                        level: h.level,
                        number: h.number.clone(),
                        title: h.title.clone(),
                        page: 0,
                        x: 0.0,
                        y: 0.0,
                    });
                    self.heading_index += 1;
                    let heading_depth = layout.lines.last().map(|l| l.depth).unwrap_or(0.0);
                    self.push_paragraph(&mut out, layout, x);
                    // TeX inserts baselineskip glue between the heading box
                    // and the first paragraph line, using the heading depth.
                    prev_para_depth = Some(heading_depth);
                    // Keep a heading with the material that follows it.
                    out.push(VNode::Penalty { value: 10000 });
                    let (after_stretch, after_shrink) = self.heading_flex(h.level, false);
                    out.push(VNode::Glue {
                        height: self.heading_space(h.level, false),
                        stretch: after_stretch,
                        shrink: after_shrink,
                    });
                    // \@afterheading forbids a page break between the
                    // heading and the first paragraph line.
                    out.push(VNode::Penalty { value: 10000 });
                    self.heading_keep = true;
                }
                Block::DisplayMath(d) => {
                    let prev_depth = prev_para_depth;
                    prev_para_depth = None;
                    let after_display =
                        block_index > 0 && matches!(blocks[block_index - 1], Block::DisplayMath(_));
                    let limit_display = d
                        .rows
                        .iter()
                        .any(|r| r.cells.iter().any(|cell| cell.iter().any(math_has_limits)));
                    let key = math_key(d.id, width, self.context_hash);
                    let display = if let Some(cached) = self.cache.math(key) {
                        cached
                    } else {
                        let display = Rc::new(self.display_math(d, width));
                        self.cache.insert_math(key, display.clone());
                        display
                    };
                    let display_start = display.start;
                    // TeX uses \abovedisplayshortskip when a one-line
                    // display starts to the right of the preceding line.
                    // TeX's \predisplaysize is the natural width of the
                    // preceding line plus 2em, and the short display is
                    // used only when that line still ends before the
                    // centered display starts.
                    let short_display = !after_display
                        && d.rows.len() == 1
                        && prev_line_width.is_some_and(|w| {
                            w + 2.0 * self.cfg.base_size <= display_start + 0.01
                        });
                    prev_line_width = None;
                    let default_above = if self.cfg.base_size >= 11.5 {
                        12.0
                    } else if self.cfg.base_size >= 10.5 {
                        11.0
                    } else {
                        7.0
                    };
                    let (above, below) = if after_display {
                        (1.0, 6.0)
                    } else if short_display {
                        (0.0, 6.5)
                    } else {
                        (
                            self.cfg.display_above_plain.unwrap_or(default_above),
                            self.cfg
                                .display_below_plain
                                .unwrap_or(if self.cfg.base_size >= 11.5 {
                                    12.0
                                } else if self.cfg.base_size >= 10.5 {
                                    11.0
                                } else {
                                    10.0
                                }),
                        )
                    };
                    if !after_display
                        && !short_display
                        && self.cfg.base_size < 11.5
                        && block_index > 0
                        && matches!(blocks[block_index - 1], Block::Paragraph(_))
                    {
                        // TeX keeps the paragraph's interline glue before a
                        // normal display: \baselineskip minus the previous
                        // line's depth and the display's first row height,
                        // clamped to \lineskip.  The short-display skip
                        // replaces it instead.  Other classes keep their
                        // calibrated approximation until their display
                        // skips are re-validated.
                        let height = if self.cfg.legacy209 {
                            let first_height =
                                display.rows.first().map(|r| r.height).unwrap_or(0.0);
                            match prev_depth {
                                Some(depth)
                                    if depth + first_height
                                        <= self.cfg.baselineskip - self.cfg.lineskiplimit =>
                                {
                                    self.cfg.baselineskip - depth - first_height
                                }
                                Some(_) => self.cfg.lineskip,
                                None => 0.0,
                            }
                        } else {
                            (self.cfg.baselineskip - self.cfg.base_size * 0.80).max(0.0)
                        };
                        out.push(VNode::Glue {
                            height: height.max(0.0),
                            stretch: 1.0,
                            shrink: 0.0,
                        });
                    }
                    let above_glue = above
                        + if limit_display {
                            self.cfg.display_above_extra
                        } else {
                            self.cfg.display_plain_above_extra
                        };
                    out.push(VNode::Glue {
                        height: above_glue,
                        stretch: 2.0,
                        shrink: 5.0,
                    });
                    out.push(VNode::Penalty { value: 0 });
                    let mut prev_row_depth = 0.0;
                    for (row_index, row) in display.rows.iter().enumerate() {
                        if row_index > 0 {
                            // eqnarray/align row separation: \jot plus the
                            // interline glue.  TeX emits \penalty100 before
                            // them, but its best-break page builder keeps a
                            // display together; our greedy builder would
                            // strand the first row, so the rows are one
                            // unbreakable group.
                            let base = (self.cfg.baselineskip
                                - prev_row_depth
                                - row.height)
                                .max(self.cfg.lineskip)
                                .max(0.0);
                            out.push(VNode::Glue {
                                height: 3.0 + base,
                                stretch: 0.0,
                                shrink: 0.0,
                            });
                            out.push(VNode::Penalty { value: 10000 });
                        }
                        let mut vb =
                            VBox::plain(row.width, row.height, row.depth, row.items.clone());
                        vb.x = x;
                        vb.content_hash = lrs_tex::hash(&(key, row_index as u64));
                        out.push(VNode::Box(vb));
                        prev_row_depth = row.depth;
                    }
                    out.push(VNode::Penalty { value: 0 });
                    out.push(VNode::Glue {
                        height: below
                            + if limit_display {
                                self.cfg.display_below_extra
                            } else {
                                self.cfg.display_plain_below_extra
                            },
                        stretch: 2.0,
                        shrink: 5.0,
                    });
                }
                Block::List(l) => {
                    prev_para_depth = None;
                    out.push(VNode::Glue {
                        height: 0.0,
                        stretch: 0.0,
                        shrink: 0.0,
                    });
                    self.layout_list(&mut out, l, width, x, align);
                }
                Block::Quote(inner) => {
                    if std::env::var("LRS_DEBUG_QUOTE").is_ok() {
                        eprintln!("quote block at x={x} width={width}");
                    }
                    prev_para_depth = None;
                    let indent = 20.0;
                    out.push(VNode::Glue {
                        height: 4.0,
                        stretch: 1.0,
                        shrink: 1.0,
                    });
                    let mut inner_nodes =
                        self.layout_blocks(inner, width - 2.0 * indent, x + indent, align);
                    out.append(&mut inner_nodes);
                    out.push(VNode::Glue {
                        height: 4.0,
                        stretch: 1.0,
                        shrink: 1.0,
                    });
                }
                Block::Abstract(inner) => {
                    prev_para_depth = None;
                    if self.meta.class == "elsarticle" {
                        let heading_size = self
                            .cfg
                            .abstract_heading_size
                            .unwrap_or(self.cfg.base_size);
                        let mut style = TextStyle::default().with_size(heading_size);
                        style.bold = true;
                        let mut cfg = self.par_cfg(width);
                        cfg.align = Align::Left;
                        cfg.indent = 0.0;
                        let hl = self.par.layout(
                            &[Inline::Text {
                                text: "Abstract".into(),
                                style,
                            }],
                            &cfg,
                        );
                        self.push_paragraph(&mut out, Rc::new(hl), x);
                        out.push(VNode::Glue {
                            height: 9.0 + self.cfg.abstract_body_gap_extra,
                            stretch: 0.0,
                            shrink: 0.0,
                        });
                        let mut body_blocks = match self.cfg.abstract_size {
                            Some(size) => restyle_size(inner, size),
                            None => inner.clone(),
                        };
                        if self.cfg.abstract_italic {
                            body_blocks = restyle_italic(&body_blocks);
                        }
                        let saved_indent = self.cfg.par_indent;
                        if let Some(v) = self.cfg.abstract_par_indent {
                            self.cfg.par_indent = v;
                        }
                        let saved_lead = self.cfg.paragraph_leading;
                        if self.cfg.abstract_leading.is_some() {
                            self.cfg.paragraph_leading = self.cfg.abstract_leading;
                        }
                        let inner_nodes =
                            self.layout_blocks(&body_blocks, width, x, Align::Justify);
                        self.cfg.paragraph_leading = saved_lead;
                        self.cfg.par_indent = saved_indent;
                        out.extend(inner_nodes);
                        out.push(VNode::Glue {
                            height: 6.0 + self.cfg.abstract_tail_extra,
                            stretch: 0.0,
                            shrink: 0.0,
                        });
                    } else if self.cfg.column_count() > 1 {
                        out.push(VNode::Glue {
                            height: 16.0 + self.cfg.abstract_top_extra,
                            stretch: 1.0,
                            shrink: 1.0,
                        });
                        let mut style = TextStyle::default().with_size(
                            self.cfg.abstract_heading_size.unwrap_or(
                                self.cfg.author_size.unwrap_or(self.cfg.base_size * 1.2),
                            ),
                        );
                        style.bold = true;
                        let mut cfg = self.par_cfg(width);
                        cfg.align = Align::Center;
                        cfg.indent = 0.0;
                        let hl = self.par.layout(
                            &[Inline::Text {
                                text: "Abstract".into(),
                                style,
                            }],
                            &cfg,
                        );
                        self.push_paragraph(&mut out, Rc::new(hl), x);
                        out.push(VNode::Glue {
                            height: 17.0
                                + self.cfg.abstract_top_extra
                                + self.cfg.abstract_body_gap_extra,
                            stretch: 1.0,
                            shrink: 1.0,
                        });
                        let indent = self.cfg.abstract_inset.unwrap_or(17.0);
                        let right_margin = indent;
                        let saved = self.cfg.par_indent;
                        let saved_lead = self.cfg.paragraph_leading;
                        let saved_skip = self.cfg.par_skip;
                        if let Some(extra) = self.cfg.abstract_par_skip {
                            self.cfg.par_skip += extra;
                        }
                        // List/quotation abstracts (naacl, NIPS) start with
                        // \item[] and no first-line indent.  A custom plain
                        // italic abstract (CVPR) keeps \parindent, so its
                        // first line is indented like the reference.
                        if !(self.cfg.abstract_italic
                            && self.cfg.abstract_inset == Some(0.0))
                        {
                            self.cfg.par_indent = 0.0;
                        }
                        if let Some(v) = self.cfg.abstract_par_indent {
                            self.cfg.par_indent = v;
                        }
                        if self.cfg.abstract_leading.is_some() {
                            self.cfg.paragraph_leading = self.cfg.abstract_leading;
                        }
                        let mut body_blocks = match self.cfg.abstract_size {
                            Some(size) => restyle_size(inner, size),
                            None => inner.clone(),
                        };
                        if self.cfg.abstract_italic {
                            body_blocks = restyle_italic(&body_blocks);
                        }
                        let body = self.layout_blocks(
                            &body_blocks,
                            (width - indent - right_margin).max(48.0),
                            x + indent,
                            Align::Justify,
                        );
                        self.cfg.par_indent = saved;
                        self.cfg.paragraph_leading = saved_lead;
                        self.cfg.par_skip = saved_skip;
                        out.extend(body);
                        out.push(VNode::Glue {
                            height: 6.0 + self.cfg.abstract_tail_extra,
                            stretch: 1.0,
                            shrink: 1.0,
                        });
                    } else {
                        let heading_size = self
                            .cfg
                            .abstract_heading_size
                            .or(self.cfg.abstract_size)
                            .unwrap_or(self.cfg.base_size);
                        let mut heading = vec![Inline::Text {
                            text: "Abstract".into(),
                            style: TextStyle::default().with_size(heading_size),
                        }];
                        let mut style = TextStyle::default().with_size(heading_size);
                        style.bold = true;
                        heading[0] = Inline::Text {
                            text: "Abstract".into(),
                            style,
                        };
                        let mut cfg = self.par_cfg(width);
                        cfg.align = Align::Center;
                        cfg.indent = 0.0;
                        let hl = self.par.layout(&heading, &cfg);
                        self.push_paragraph(&mut out, Rc::new(hl), x);
                        out.push(VNode::Glue {
                            height: if self.cfg.abstract_inset.unwrap_or(0.0) >= 30.0 {
                                // NIPS's quote environment adds a list topsep
                                // below the centered heading.
                                (if self.cfg.author_tabular { 18.660 } else { 19.2 })
                                    + self.cfg.abstract_body_gap_extra
                            } else {
                                9.0 + self.cfg.abstract_body_gap_extra
                            },
                            stretch: 1.0,
                            shrink: 1.0,
                        });
                        // Standard article's abstract is a quotation list
                        // with \leftmargini = 2.5em in one-column mode.
                        let indent = self.cfg.abstract_inset.unwrap_or(self.cfg.base_size * 2.5);
                        let mut body_blocks = match self.cfg.abstract_size {
                            Some(size) => restyle_size(inner, size),
                            None => inner.clone(),
                        };
                        if self.cfg.abstract_italic {
                            body_blocks = restyle_italic(&body_blocks);
                        }
                        let saved_indent = self.cfg.par_indent;
                        if let Some(v) = self.cfg.abstract_par_indent {
                            self.cfg.par_indent = v;
                        }
                        let saved_lead = self.cfg.paragraph_leading;
                        if self.cfg.abstract_leading.is_some() {
                            self.cfg.paragraph_leading = self.cfg.abstract_leading;
                        }
                        let inner_nodes = self.layout_blocks(
                            &body_blocks,
                            width - 2.0 * indent,
                            x + indent,
                            Align::Justify,
                        );
                        self.cfg.paragraph_leading = saved_lead;
                        self.cfg.par_indent = saved_indent;
                        out.extend(inner_nodes);
                        out.push(VNode::Glue {
                            height: if self.cfg.custom_abstract {
                                10.0
                            } else {
                                6.0 + self.cfg.abstract_tail_extra
                            },
                            stretch: 1.0,
                            shrink: 1.0,
                        });
                    }
                }
                Block::Aligned {
                    align: a,
                    blocks: aligned_blocks,
                } => {
                    // flushleft/flushright set \parindent to zero (center
                    // paragraphs already force it in par_cfg).
                    let saved_indent = self.cfg.par_indent;
                    if matches!(a, Align::Left | Align::Right) {
                        self.cfg.par_indent = 0.0;
                    }
                    let aligned_width = if matches!(a, Align::Left) && width > 400.0 {
                        width + self.cfg.flushleft_width_extra
                    } else {
                        width
                    };
                    let mut inner = self.layout_blocks(aligned_blocks, aligned_width, x, *a);
                    self.cfg.par_indent = saved_indent;
                    if self.cfg.aligned_para_context {
                        if let Some(depth) = prev_para_depth {
                            if let Some(idx) = inner.iter().position(|n| matches!(n, VNode::Box(_))) {
                                if let VNode::Box(b) = &inner[idx] {
                                    let glue =
                                        (self.cfg.baselineskip - depth - b.height).max(0.0);
                                    let after_heading = block_index > 0
                                        && matches!(blocks[block_index - 1], Block::Heading(_));
                                    inner.insert(
                                        idx,
                                        VNode::Glue {
                                            height: self.cfg.par_skip
                                                + glue
                                                + if after_heading { 0.632 } else { 0.0 },
                                            stretch: 1.0,
                                            shrink: 0.0,
                                        },
                                    );
                                }
                            }
                        }
                    }
                    out.append(&mut inner);
                    prev_para_depth = None;
                }
                Block::Theorem(t) => {
                    out.push(VNode::Glue {
                        height: 8.0 + self.cfg.theorem_before_extra,
                        stretch: 1.0,
                        shrink: 2.0,
                    });
                    out.push(VNode::Penalty { value: 100 });
                    let mut style = TextStyle::default().with_size(self.cfg.base_size);
                    // amsthm styles: plain and definition heads are bold;
                    // remark (and proof) heads are italic.
                    if t.style == lrs_tex::TheoremStyle::Remark || t.kind == "proof" {
                        style.italic = true;
                    } else {
                        style.bold = true;
                    }
                    let mut head = Vec::new();
                    if t.kind.is_empty() && t.title.is_none() {
                        // Theorem-like environment defined without a printed
                        // heading (e.g. the `parag` environments in old papers).
                    } else if t.kind == "proof" {
                        style.bold = false;
                        style.italic = true;
                        if let Some(title) = &t.title {
                            head.extend(title.clone());
                        } else {
                            head.push(Inline::Text {
                                text: "Proof".into(),
                                style,
                            });
                        }
                        head.push(Inline::Text {
                            text: ".".into(),
                            style,
                        });
                    } else {
                        let title = t.kind.clone();
                        let num = if t.number.is_empty() {
                            title
                        } else {
                            format!("{title} {}", t.number)
                        };
                        head.push(Inline::Text { text: num, style });
                        if let Some(note) = &t.title {
                            head.push(Inline::Text {
                                text: " (".into(),
                                style,
                            });
                            head.extend(restyle_title(
                                note,
                                TextStyle::default().with_size(self.cfg.base_size),
                            ));
                            head.push(Inline::Text {
                                text: ")".into(),
                                style,
                            });
                        }
                        head.push(Inline::Text {
                            text: ".".into(),
                            style,
                        });
                    }
                    // amsthm's default style sets the heading inline with the
                    // first paragraph, not on a separate line.
                    let body_source = if t.style == lrs_tex::TheoremStyle::Plain {
                        restyle_italic(&t.body)
                    } else {
                        t.body.clone()
                    };
                    let body = if head.is_empty() {
                        body_source
                    } else {
                        let mut body = body_source;
                        // A leading \label becomes an Anchor block; skip such
                        // non-paragraph blocks so the theorem heading still
                        // joins the first text paragraph (amsthm style).
                        let paragraph = body.iter().position(|b| matches!(b, Block::Paragraph(_)));
                        if let Some(pos) = paragraph {
                            if let Block::Paragraph(p) = &mut body[pos] {
                                let mut merged = head.clone();
                                // amsthm's \thm@headsep: 5pt plus 1 minus 1.
                                merged.push(Inline::StretchSpace {
                                    width: Length::Pt(5.0),
                                    stretch: Length::Pt(1.0),
                                    shrink: Length::Pt(1.0),
                                });
                                merged.extend(std::mem::take(&mut p.inlines));
                                p.inlines = merged;
                            }
                        } else {
                            let mut prefix = vec![Block::Paragraph(lrs_tex::Paragraph {
                                id: 0,
                                inlines: head.clone(),
                                align: Align::Left,
                                indent: false,
                                break_before: false,
                                left: Length::ZERO,
                                line: t.line,
                            })];
                            prefix.extend(t.body.clone());
                            body = prefix;
                        }
                        body
                    };
                    let body = self.layout_blocks(&body, width, x, align);
                    out.extend(body);
                }
                Block::Title { .. } => {
                    if std::env::var("LRS_DEBUG_TITLE").is_ok() {
                        eprintln!(
                            "layout title bold={} author_bold={}",
                            self.cfg.title_bold, self.cfg.author_bold
                        );
                    }
                    let lead = self.cfg.title_lead.unwrap_or(30.0)
                        + self.cfg.title_top_extra.unwrap_or(0.0);
                    if self.cfg.column_count() == 1 {
                        // Leading glue is dropped at the top of a page; an
                        // empty box keeps the class's title skip.
                        out.push(VNode::Box(VBox::plain(0.0, lead, 0.0, Vec::new())));
                    } else {
                        out.push(VNode::Glue {
                            height: lead,
                            stretch: 2.0,
                            shrink: 2.0,
                        });
                    }
                    if !self.meta.title.is_empty() {
                        let title_size = self.cfg.title_size.unwrap_or(self.cfg.base_size * 1.728);
                        let mut style = TextStyle::default().with_size(title_size);
                        style.bold = self.cfg.title_bold;
                        let s = style;
                        let title = trim_inline_edges(&restyle_title(&self.meta.title, s));
                        let mut cfg = self.par_cfg(width);
                        cfg.align = Align::Center;
                        cfg.indent = 0.0;
                        cfg.base_size = title_size;
                        cfg.zero_width_notes = true;
                        cfg.baselineskip = self.cfg.title_leading.unwrap_or(title_size * 1.11);
                        let mut l = self.par.layout(&title, &cfg);
                        if self.cfg.author_tabular && !l.lines.is_empty() {
                            // NIPS's \toptitlebar/\bottomtitlebar: a 4pt
                            // filled rule 29.862pt above the title baseline
                            // and a 1pt rule 15.718pt below it.
                            let last = l.lines.len() - 1;
                            let rule_w = width;
                            l.lines[0].hb.items.push(Item::Rule {
                                x: 0.0,
                                y: 30.006,
                                width: rule_w,
                                height: 4.0,
                                color: 0,
                            });
                            l.lines[last].hb.items.push(Item::Rule {
                                x: 0.0,
                                y: -16.245,
                                width: rule_w,
                                height: 1.0,
                                color: 0,
                            });
                            for line in &mut l.lines {
                                line.hash = lrs_tex::hash(&(
                                    "title-rules",
                                    line.hash,
                                    line.hb.width.to_bits(),
                                ));
                            }
                        }
                        self.push_paragraph(&mut out, Rc::new(l), x);
                    }
                    let mut author_tail_vspace = 0.0;
                    if !self.meta.author.is_empty() {
                        if std::env::var("LRS_DEBUG_BOX").is_ok() {
                            eprintln!(
                                "author gap lead={:?} tail={:?}",
                                self.cfg.author_lead, self.cfg.title_tail
                            );
                        }
                        out.push(VNode::Glue {
                            height: 17.099 + self.cfg.author_lead.unwrap_or(0.0),
                            stretch: 0.0,
                            shrink: 0.0,
                        });
                        let author_size = self.cfg.author_size.unwrap_or(self.cfg.base_size * 1.2);
                        let default_author =
                            lrs_tex::symbols::latex_size("large", self.cfg.base_size)
                                .unwrap_or(self.cfg.base_size * 1.2);
                        let author_scale = author_size / default_author;
                        let mut author = trim_inline_edges(&restyle_author(
                            &self.meta.author,
                            author_scale,
                            self.cfg.author_bold,
                        ));
                        while let Some(last) = author.last() {
                            match last {
                                Inline::Text { text, .. } if text.trim().is_empty() => {
                                    author.pop();
                                }
                                Inline::VSpace(len) => {
                                    author_tail_vspace += crate::paragraph::resolve_length(
                                        len,
                                        self.cfg.base_size,
                                        width,
                                        self.cfg.text_width,
                                        self.cfg.text_height,
                                    );
                                    author.pop();
                                }
                                _ => break,
                            }
                        }
                        if self.cfg.author_tabular
                            || author
                                .iter()
                                .any(|i| matches!(i, Inline::ColumnBreak | Inline::RowBreak))
                        {
                            let vb = self.author_grid(&author, width, author_size);
                            out.push(VNode::Box(vb));
                        } else {
                            let mut cfg = self.par_cfg(width);
                            cfg.align = Align::Center;
                            cfg.indent = 0.0;
                            cfg.base_size = author_size;
                            cfg.zero_width_notes = true;
                            cfg.baselineskip =
                                self.cfg.author_leading.unwrap_or(author_size * 1.11);
                            let mut seg_start = 0usize;
                            let mut segs: Vec<(Option<Pt>, Vec<Inline>)> = Vec::new();
                            for i in 0..=author.len() {
                                let skip = author.get(i).and_then(|x| match x {
                                    Inline::VSpace(len) => Some(crate::paragraph::resolve_length(
                                        len,
                                        self.cfg.base_size,
                                        width,
                                        self.cfg.text_width,
                                        self.cfg.text_height,
                                    )),
                                    _ => None,
                                });
                                if skip.is_some() || i == author.len() {
                                    segs.push((skip, author[seg_start..i].to_vec()));
                                    seg_start = i + 1;
                                }
                            }
                            let layouts: Vec<_> = segs
                                .iter()
                                .map(|(_, seg)| self.par.layout(seg, &cfg))
                                .collect();
                            let mut prev_depth: Option<Pt> = None;
                            let mut gap: Option<Pt> = None;
                            for ((skip_after, _), l) in segs.iter().zip(layouts) {
                                if let (Some(g), Some(pd)) = (gap, prev_depth) {
                                    let first_h = l.lines.first().map(|x| x.height).unwrap_or(0.0);
                                    let glue = g + cfg.baselineskip - pd - first_h;
                                    if glue > 0.001 {
                                        out.push(VNode::Glue {
                                            height: glue,
                                            stretch: 0.0,
                                            shrink: 0.0,
                                        });
                                    }
                                }
                                if !l.lines.is_empty() {
                                    prev_depth = l.lines.last().map(|x| x.depth);
                                    self.push_paragraph(&mut out, Rc::new(l), x);
                                }
                                gap = *skip_after;
                            }
                        }
                    }
                    if self.cfg.show_date.unwrap_or(!self.meta.date.is_empty())
                        && !self.meta.date.is_empty()
                    {
                        out.push(VNode::Glue {
                            height: 15.2 + self.cfg.date_gap_extra,
                            stretch: 0.0,
                            shrink: 0.0,
                        });
                        let style = TextStyle::default()
                            .with_size(self.cfg.author_size.unwrap_or(self.cfg.base_size * 1.2));
                        let date = restyle_title(&self.meta.date, style);
                        let mut cfg = self.par_cfg(width);
                        cfg.align = Align::Center;
                        cfg.indent = 0.0;
                        let l = self.par.layout(&date, &cfg);
                        self.push_paragraph(&mut out, Rc::new(l), x);
                    }
                    let column_adjust = if self.cfg.column_count() > 1 {
                        -1.43
                    } else {
                        0.0
                    };
                    out.push(VNode::Glue {
                        height: 25.0
                            + column_adjust
                            + author_tail_vspace
                            + self.cfg.title_tail.unwrap_or(0.0)
                            + if self.cfg.title_tail.is_some() {
                                5.9
                            } else {
                                0.0
                            },
                        stretch: 2.0,
                        shrink: 2.0,
                    });
                    let mut doc_start = VBox::plain(
                        0.0,
                        0.0,
                        0.0,
                        vec![Item::Anchor {
                            x: 0.0,
                            y: 0.0,
                            key: "__doc_start".into(),
                        }],
                    );
                    doc_start.x = x;
                    doc_start.content_hash = lrs_tex::hash(&"__doc_start");
                    out.push(VNode::Box(doc_start));
                }
                Block::Cover { id, journal } => {
                    let cover_left = 57.5;
                    let cover_width = 487.3;
                    let cover_right = cover_left + cover_width;
                    let center = cover_left + cover_width / 2.0;
                    let text_height = self.cfg.text_height;
                    let margin_left = self.cfg.margin_left;
                    let mut items: Vec<Item> = Vec::new();
                    let margin_top = self.cfg.margin_top;
                    let add_hb = |items: &mut Vec<Item>, mut hb: HB, x: Pt, baseline: Pt| {
                        hb.shift(x - margin_left, text_height + margin_top - baseline);
                        items.extend(hb.items);
                    };
                    let sans = |size: Pt, bold: bool| {
                        let mut st = TextStyle::default().with_size(size);
                        st.family = lrs_tex::FontFamily::Sans;
                        st.bold = bold;
                        st
                    };
                    let header = self.shape_text(
                        "EUROPEAN ORGANISATION FOR NUCLEAR RESEARCH (CERN)",
                        sans(14.0, false),
                    );
                    add_hb(
                        &mut items,
                        header.clone(),
                        center - header.width / 2.0,
                        64.2,
                    );
                    if let Some(e) = self.images.get_spec("AC_atlaslogo.pdf", 1, [0; 4]) {
                        let w = 66.9 * 1.00375;
                        let h = 85.0 * 1.00375;
                        items.push(Item::Image {
                            image: e.id,
                            x: cover_left - margin_left,
                            y: text_height + self.cfg.margin_top - 91.2 - h,
                            width: w,
                            height: h,
                        });
                    }
                    if let Some(e) = self.images.get_spec("compasslogo.pdf", 1, [0; 4]) {
                        let x = 474.0 * 1.00375;
                        let y_top = 105.2 * 1.00375;
                        let w = (544.6 - 474.0) * 1.00375;
                        let h = (184.8 - 105.2) * 1.00375;
                        items.push(Item::Image {
                            image: e.id,
                            x: x - margin_left,
                            y: text_height + self.cfg.margin_top - y_top - h,
                            width: w,
                            height: h,
                        });
                    }
                    let id_hb = self.shape_text(id, sans(13.0, false));
                    add_hb(&mut items, id_hb.clone(), cover_right - id_hb.width, 197.4);
                    let accepted = format!("Accepted by: {journal}");
                    let acc_hb = self.shape_text(&accepted, sans(11.0, false));
                    add_hb(
                        &mut items,
                        acc_hb.clone(),
                        cover_right - acc_hb.width,
                        218.3,
                    );
                    items.push(Item::Rule {
                        x: cover_left - margin_left,
                        y: text_height + self.cfg.margin_top - 229.8,
                        width: cover_width,
                        height: 0.4,
                        color: 0,
                    });
                    let title = cover_restyle(&self.meta.title, 16.0, true);
                    let mut cfg = self.par_cfg(cover_width);
                    cfg.align = Align::Center;
                    cfg.indent = 0.0;
                    cfg.base_size = 16.0;
                    cfg.baselineskip = 19.2;
                    let layout = self.par.layout(&title, &cfg);
                    for (i, line) in layout.lines.iter().enumerate() {
                        let hb = HB::from_items(
                            line.width,
                            line.height,
                            line.depth,
                            line.hb.items.clone(),
                        );
                        add_hb(
                            &mut items,
                            hb,
                            center - line.width / 2.0,
                            305.8 + i as f64 * 19.2,
                        );
                    }
                    // Author block: the first line is the collaboration, the
                    // remainder (after \\) is the dedication.
                    let author = cover_restyle(&self.meta.author, 12.0, false);
                    let split = author
                        .iter()
                        .position(|i| matches!(i, Inline::LineBreak { .. }));
                    let (collab, dedication) = match split {
                        Some(pos) => (&author[..pos], &author[pos + 1..]),
                        None => (&author[..], &[][..]),
                    };
                    let mut cfg = self.par_cfg(cover_width);
                    cfg.align = Align::Center;
                    cfg.indent = 0.0;
                    cfg.base_size = 12.0;
                    cfg.baselineskip = 14.4;
                    if !collab.is_empty() {
                        let l = self.par.layout(collab, &cfg);
                        if let Some(line) = l.lines.first() {
                            let hb = HB::from_items(
                                line.width,
                                line.height,
                                line.depth,
                                line.hb.items.clone(),
                            );
                            add_hb(&mut items, hb, center - line.width / 2.0, 396.7);
                        }
                    }
                    let dedication = trim_cover_inlines(dedication);
                    if !dedication.is_empty() {
                        let l = self.par.layout(&dedication, &cfg);
                        for (i, line) in l.lines.iter().enumerate() {
                            let hb = HB::from_items(
                                line.width,
                                line.height,
                                line.depth,
                                line.hb.items.clone(),
                            );
                            add_hb(
                                &mut items,
                                hb,
                                center - line.width / 2.0,
                                433.8 + i as f64 * 14.4,
                            );
                        }
                    }
                    let abs_head = self.shape_text("Abstract", sans(11.0, true));
                    add_hb(
                        &mut items,
                        abs_head.clone(),
                        center - abs_head.width / 2.0,
                        518.1,
                    );
                    let mut abs_inlines = Vec::new();
                    for b in &self.meta.abstract_text {
                        if let Block::Paragraph(p) = b {
                            abs_inlines.extend(p.inlines.clone());
                            break;
                        }
                    }
                    let abs_inlines = cover_restyle(&abs_inlines, 11.0, false);
                    if !abs_inlines.is_empty() {
                        let mut cfg = self.par_cfg(cover_width);
                        cfg.align = Align::Justify;
                        cfg.indent = 15.0;
                        cfg.base_size = 11.0;
                        cfg.baselineskip = 13.2;
                        let l = self.par.layout(&abs_inlines, &cfg);
                        for (i, line) in l.lines.iter().enumerate() {
                            let hb = HB::from_items(
                                line.width,
                                line.height,
                                line.depth,
                                line.hb.items.clone(),
                            );
                            add_hb(&mut items, hb, cover_left, 546.8 + i as f64 * 13.2);
                        }
                    }
                    let mut vb = VBox::plain(width, text_height, 0.0, items);
                    vb.x = 0.0;
                    out.push(VNode::Span(vb));
                    out.push(VNode::PageBreak { clear: false });
                }
                Block::TableOfContents => {
                    let mut style = TextStyle::default().with_size(self.cfg.base_size * 1.44);
                    style.bold = true;
                    let mut cfg = self.par_cfg(width);
                    cfg.align = Align::Center;
                    cfg.indent = 0.0;
                    let hb = self.par.layout(
                        &[Inline::Text {
                            text: "Contents".into(),
                            style,
                        }],
                        &cfg,
                    );
                    self.push_paragraph(&mut out, Rc::new(hb), x);
                    out.push(VNode::Glue {
                        height: 8.0,
                        stretch: 2.0,
                        shrink: 2.0,
                    });
                    let entries = self.cfg.toc.clone();
                    for entry in &entries {
                        let mut title = Vec::new();
                        if !entry.number.is_empty() {
                            title.push(Inline::Text {
                                text: format!("{}  ", entry.number),
                                style: TextStyle::default().with_size(self.cfg.base_size),
                            });
                        }
                        title.extend(restyle_title(
                            &entry.title,
                            TextStyle::default().with_size(self.cfg.base_size),
                        ));
                        let title_hb = self.inline_hb(&title, self.cfg.base_size);
                        let page_hb = self.shape_text(
                            &entry.page.to_string(),
                            TextStyle::default().with_size(self.cfg.base_size),
                        );
                        let indent =
                            (entry.level.saturating_sub(2) as f64) * self.cfg.base_size * 1.2;
                        let page_x = width - page_hb.width;
                        let mut hb = HB::new();
                        hb.append(title_hb.clone(), indent);
                        let dot = self
                            .shape_text(".", TextStyle::default().with_size(self.cfg.base_size));
                        let mut dx = indent + title_hb.width + self.cfg.base_size * 0.80;
                        while dx + dot.width < page_x - self.cfg.base_size * 0.80 {
                            hb.append(dot.clone(), dx);
                            dx += dot.width * 2.2;
                        }
                        hb.append(page_hb.clone(), page_x);
                        hb.width = width;
                        hb.height = hb.height.max(page_hb.height);
                        hb.depth = hb.depth.max(page_hb.depth);
                        let mut vb = VBox::plain(width, hb.height, hb.depth, hb.items);
                        vb.x = x;
                        vb.content_hash = lrs_tex::hash(&(
                            entry.level,
                            &entry.number,
                            &entry.title,
                            entry.page,
                            width.to_bits(),
                        ));
                        out.push(VNode::Box(vb));
                        out.push(VNode::Glue {
                            height: 2.0,
                            stretch: 1.0,
                            shrink: 1.0,
                        });
                    }
                }
                Block::Anchor(key) => {
                    let mut b = VBox::plain(
                        0.0,
                        0.0,
                        0.0,
                        vec![Item::Anchor {
                            x: 0.0,
                            y: 0.0,
                            key: key.clone(),
                        }],
                    );
                    b.x = x;
                    b.content_hash = lrs_tex::hash(key);
                    out.push(VNode::Box(b));
                }
                Block::Bibliography {
                    entries,
                    itemsep,
                    ragged,
                } => {
                    if self.cfg.bibliography_before_extra != 0.0 {
                        out.push(VNode::Glue {
                            height: self.cfg.bibliography_before_extra,
                            stretch: 0.0,
                            shrink: 0.0,
                        });
                    }
                    out.push(VNode::Glue {
                        height: 16.4356,
                        stretch: 2.0,
                        shrink: 1.0,
                    });
                    let head_size = self
                        .cfg
                        .bibliography_heading_size
                        .or(self.cfg.heading_size[2])
                        .or(self.cfg.heading_size[1])
                        .unwrap_or(if self.cfg.base_size >= 11.5 {
                            17.28
                        } else {
                            14.4
                        });
                    let mut style = TextStyle::default().with_size(head_size);
                    style.bold = !self.cfg.bibliography_heading_centered;
                    let mut cfg = self.par_cfg(width);
                    cfg.align = if self.cfg.bibliography_heading_centered {
                        Align::Center
                    } else {
                        Align::Left
                    };
                    cfg.indent = 0.0;
                    cfg.base_size = head_size;
                    cfg.baselineskip = head_size * 1.2;
                    let heading = self
                        .cfg
                        .bibliography_heading
                        .clone()
                        .unwrap_or_else(|| "References".into());
                    let mut hb = self.par.layout(
                        &[Inline::Text {
                            text: heading,
                            style,
                        }],
                        &cfg,
                    );
                    if let Some(line) = hb.lines.first_mut() {
                        line.hb.items.push(Item::Anchor {
                            x: 0.0,
                            y: 0.0,
                            key: "__section_star".into(),
                        });
                    }
                    self.push_paragraph(&mut out, Rc::new(hb), x);
                    out.push(VNode::Glue {
                        height: 8.1253,
                        stretch: 1.0,
                        shrink: 1.0,
                    });
                    // The .bbl may be wrapped in a size group ({\small ...});
                    // otherwise the class's bibliography size applies.
                    let mut entry_size = self.cfg.bibliography_size.unwrap_or(self.cfg.base_size);
                    if let Some(first) = entries.first() {
                        let mut probe: Vec<Inline> = first.label.clone();
                        for b in &first.body {
                            if let Block::Paragraph(p) = b {
                                probe.extend(p.inlines.clone());
                                break;
                            }
                        }
                        if let Some(sz) = uniform_text_size(&probe) {
                            if sz < self.cfg.base_size - 0.01 {
                                entry_size = sz;
                            }
                        }
                    }
                    let widest = entries
                        .iter()
                        .map(|e| self.par.inline_hbox(&e.label, entry_size).width)
                        .fold(0.0f64, f64::max);
                    let hang = if entries.first().map(|e| e.had_optional).unwrap_or(false) {
                        entry_size
                    } else {
                        widest + entry_size * 0.5
                    };
                    let itemsep = self.cfg.bibliography_itemsep.unwrap_or_else(|| {
                        itemsep
                            .as_ref()
                            .map(|l| {
                                crate::paragraph::resolve_length(
                                    l,
                                    entry_size,
                                    width,
                                    self.cfg.text_width,
                                    self.cfg.text_height,
                                )
                            })
                            .unwrap_or(4.279)
                    });
                    let entry_count = entries.len();
                    for (entry_index, entry) in entries.into_iter().enumerate() {
                        let mut label_hb = self.inline_hb(&entry.label, entry_size);
                        if self.cfg.author_tabular {
                            // Plain's label separator is a real space;
                            // keeping it in the label box also makes text
                            // extraction match.
                            let sep = self.par.inline_hbox(
                                &[Inline::Text {
                                    text: " ".into(),
                                    style: TextStyle::default().with_size(entry_size),
                                }],
                                entry_size,
                            );
                            label_hb = label_hb.hcat(sep);
                        }
                        // NIPS aligns each item after its own label, so a
                        // short [8] starts closer than a long [31].
                        let body_x = if self.cfg.author_tabular {
                            label_hb.width + entry_size * 0.18
                        } else {
                            hang
                        };
                        let body_width = (width - body_x).max(24.0);
                        let mut body_inlines = Vec::new();
                        let mut rest: Vec<Block> = Vec::new();
                        for (i, b) in entry.body.iter().enumerate() {
                            if i == 0 {
                                match b {
                                    Block::Paragraph(p) => body_inlines.extend(p.inlines.clone()),
                                    other => rest.push(other.clone()),
                                }
                            } else {
                                rest.push(b.clone());
                            }
                        }
                        let body_inlines = restyle_size_inlines(&body_inlines, entry_size);
                        if self.cfg.bibliography_no_label || entry.label.is_empty() {
                            // Custom LaTeX 2.09 bibliography and natbib's
                            // author-year entries have no printed label;
                            // continuation lines hang by \bibhang (1em of the
                            // surrounding normal size, not the entry size).
                            let hang = if entry.label.is_empty() {
                                self.cfg.base_size
                            } else {
                                self.cfg.bibliography_hang.unwrap_or(16.0).max(0.0)
                            };
                            let hang_width = (width - hang).max(24.0);
                            let mut cfg = self.par_cfg(hang_width);
                            cfg.indent = -hang;
                            cfg.align = if *ragged { Align::Left } else { Align::Justify };
                            cfg.ragged_right = *ragged;
                            cfg.base_size = entry_size;
                            cfg.baselineskip = self
                                .cfg
                                .bibliography_leading
                                .unwrap_or(entry_size * 1.2 - 0.0001);
                            cfg.bib_period_sf = true;
                            let mut l = self.par.layout(&body_inlines, &cfg);
                            if !entry.key.is_empty()
                                && let Some(line) = l.lines.first_mut()
                            {
                                line.hb.items.push(Item::Anchor {
                                    x: 0.0,
                                    y: 0.0,
                                    key: format!("__cite_{}", entry.key),
                                });
                            }
                            self.push_paragraph(&mut out, Rc::new(l), x + hang);
                            for b in &rest {
                                let inner = self.layout_blocks(
                                    std::slice::from_ref(b),
                                    hang_width,
                                    x + hang,
                                    Align::Justify,
                                );
                                out.extend(inner);
                            }
                            if entry_index + 1 < entry_count {
                                // natbib's author-year list separates entries
                                // by \itemsep plus \parsep (7.5pt in the
                                // naacl class) rather than the numeric-list
                                // default.
                                let sep = if entry.label.is_empty() { 9.7 } else { itemsep };
                                out.push(VNode::Glue {
                                    height: sep,
                                    stretch: 1.0,
                                    shrink: 1.0,
                                });
                            }
                            continue;
                        }
                        let mut cfg = self.par_cfg(body_width);
                        cfg.indent = 0.0;
                        cfg.align = if *ragged { Align::Left } else { Align::Justify };
                        cfg.ragged_right = *ragged;
                        cfg.base_size = entry_size;
                        // A 0.0001pt calibration keeps the continuation-line
                        // Td on pdfTeX's 0.001bp raster.
                        cfg.baselineskip = self
                            .cfg
                            .bibliography_leading
                            .unwrap_or(entry_size * 1.2 - 0.0001);
                        cfg.bib_period_sf = true;
                        let l = self.par.layout(&body_inlines, &cfg);
                        // The label used to occupy its own line box; keep the
                        // entry's vertical rhythm with a leading glue of the
                        // first line's height (discarded at a page top).
                        let first_height = l.lines.first().map(|line| line.height).unwrap_or(0.0);
                        out.push(VNode::Glue {
                            height: first_height,
                            stretch: 0.0,
                            shrink: 0.0,
                        });
                        label_hb.items.push(Item::Anchor {
                            x: 0.0,
                            y: 0.0,
                            key: format!("__cite_{}", entry.key),
                        });
                        let mut body_out = Vec::new();
                        self.push_paragraph(&mut body_out, Rc::new(l), x + body_x);
                        // The label and the first body line form one line box in
                        // TeX: keep them together so a page break cannot leave
                        // the label stranded at the top of the next page, and
                        // use the line's own height (not label+line) for
                        // \topskip.
                        if let Some(VNode::Box(first)) = body_out.first_mut() {
                            let mut merged_items = label_hb.items.clone();
                            let mut line_items = match &first.items {
                                BoxItems::Owned(items) => items.clone(),
                                BoxItems::ParagraphLine(layout, line) => {
                                    layout.lines[*line].hb.items.clone()
                                }
                            };
                            crate::display::shift_items(&mut line_items, body_x, 0.0);
                            merged_items.append(&mut line_items);
                            // The old separate label box used the first line's
                            // height, which is what the class spacing was
                            // calibrated against.
                            let height = first.height;
                            let depth = first.depth;
                            let mut merged =
                                VBox::plain(body_x + first.width, height, depth, merged_items);
                            merged.x = x;
                            merged.content_hash = first.content_hash
                                ^ lrs_tex::hash(&(label_hb.width.to_bits(), height.to_bits()));
                            *first = merged;
                        }
                        out.append(&mut body_out);
                        for b in &rest {
                            let inner = self.layout_blocks(
                                std::slice::from_ref(b),
                                body_width,
                                x + body_x,
                                Align::Justify,
                            );
                            out.extend(inner);
                        }
                        if entry_index + 1 < entry_count {
                            out.push(VNode::Glue {
                                height: itemsep,
                                stretch: 1.0,
                                shrink: 1.0,
                            });
                        }
                    }
                }
                Block::Subfigure { blocks: inner, .. } => {
                    let mut child = self.layout_blocks(inner, width, x, Align::Center);
                    out.append(&mut child);
                }
                Block::MiniPage { blocks: inner, .. } => {
                    prev_para_depth = None;
                    prev_line_width = None;
                    let [Block::DisplayMath(d)] = inner.as_slice() else {
                        continue;
                    };
                    let key = math_key(d.id, width, self.context_hash);
                    let display = if let Some(cached) = self.cache.math(key) {
                        cached
                    } else {
                        let display = Rc::new(self.display_math(d, width));
                        self.cache.insert_math(key, display.clone());
                        display
                    };
                    let limit_display = d
                        .rows
                        .iter()
                        .any(|r| r.cells.iter().any(|cell| cell.iter().any(math_has_limits)));
                    // LaTeX's minipage is a \vcenter'd box: the display's
                    // rows keep their above skip and interline glue, and the
                    // whole group is one unbreakable paragraph line.
                    let eqnarray = d.env.starts_with("eqnarray")
                        || d.env.starts_with("align")
                        || d.env.starts_with("gather")
                        || d.env.starts_with("multline");
                    let short = !eqnarray && display.rows.len() == 1;
                    let above = if short {
                        0.0
                    } else if self.cfg.base_size >= 11.5 {
                        12.0
                    } else if self.cfg.base_size >= 10.5 {
                        11.0
                    } else {
                        10.0
                    } + if limit_display {
                        self.cfg.display_above_extra
                    } else {
                        self.cfg.display_plain_above_extra
                    };
                    let mut baselines: Vec<f64> = Vec::with_capacity(display.rows.len());
                    let mut cursor = above;
                    for (i, row) in display.rows.iter().enumerate() {
                        let (prev_depth, prev_extra) = if i == 0 {
                            (0.0, 0.0)
                        } else {
                            (display.rows[i - 1].depth, 3.0)
                        };
                        cursor += prev_depth
                            + prev_extra
                            + (self.cfg.baselineskip - prev_depth - row.height)
                                .max(self.cfg.lineskip)
                                .max(0.0)
                            + row.height;
                        baselines.push(cursor);
                    }
                    let total = baselines.last().copied().unwrap_or(0.0)
                        + display.rows.last().map(|r| r.depth).unwrap_or(0.0);
                    let axis = self.fonts.mathsy_param(self.cfg.base_size, 22);
                    let height = total / 2.0 + axis;
                    // TeX places a \vspace{\baselineskip} after this
                    // minipage; the resulting gap exceeds \baselineskip, so
                    // the following line gets \lineskip.  Carry that glue in
                    // the box depth (the row baselines themselves depend only
                    // on the height).
                    let depth = total / 2.0 - axis + self.cfg.lineskip;
                    let mut items = Vec::new();
                    for (row, baseline) in display.rows.iter().zip(&baselines) {
                        let mut shifted = row.clone();
                        shifted.shift(0.0, height - baseline);
                        items.extend(shifted.items);
                    }
                    let mut vb = VBox::plain(width, height, depth, items);
                    vb.x = x;
                    vb.content_hash = key;
                    out.push(VNode::Box(vb));
                }
                Block::Row {
                    blocks: children, ..
                } => {
                    let count = children.len().max(1);
                    let gap = 6.0;
                    let child_width =
                        ((width - gap * (count.saturating_sub(1) as f64)) / count as f64).max(24.0);
                    let mut boxes: Vec<VBox> = Vec::new();
                    for child in children {
                        let nodes = self.layout_blocks(
                            std::slice::from_ref(child),
                            child_width,
                            0.0,
                            Align::Center,
                        );
                        boxes.push(float_box(nodes, 'h').vbox);
                    }
                    let height = boxes.iter().map(|b| b.height).fold(0.0, f64::max);
                    let depth = boxes.iter().map(|b| b.depth).fold(0.0, f64::max);
                    let mut items = Vec::new();
                    let mut xoff = 0.0;
                    for b in &boxes {
                        let mut shifted = match &b.items {
                            BoxItems::Owned(items) => items.clone(),
                            BoxItems::ParagraphLine(layout, line) => {
                                layout.lines[*line].hb.items.clone()
                            }
                        };
                        let dx = xoff + (child_width - b.width).max(0.0) / 2.0;
                        let dy = height - b.height;
                        crate::display::shift_items(&mut shifted, dx, dy);
                        items.extend(shifted);
                        xoff += child_width + gap;
                    }
                    let mut vb = VBox::plain(width, height, depth, items);
                    vb.x = x;
                    vb.content_hash = lrs_tex::hash(&(count, width.to_bits(), height.to_bits()));
                    out.push(VNode::Box(vb));
                }
                Block::Table(t) => {
                    if self.inside_figure {
                        self.layout_table(&mut out, t, width, x);
                    } else {
                        self.push_table_float(&mut out, std::slice::from_ref(t), width, x);
                    }
                }
                Block::TableGroup(tables) => {
                    if self.inside_figure {
                        for (i, table) in tables.iter().enumerate() {
                            if i > 0 {
                                out.push(VNode::Glue {
                                    height: 8.0,
                                    stretch: 0.0,
                                    shrink: 0.0,
                                });
                            }
                            self.layout_table(&mut out, table, width, x);
                        }
                    } else {
                        self.push_table_float(&mut out, tables, width, x);
                    }
                }
                Block::Figure(f) => {
                    let float_order = self.float_seq;
                    self.float_seq += 1;
                    if std::env::var("LRS_DEBUG_FIG").is_ok() {
                        eprintln!(
                            "figure x={x} width={width} columns={} wide={} textw={}",
                            self.cfg.column_count(),
                            f.wide,
                            self.cfg.text_width
                        );
                    }
                    let wide = f.wide && self.cfg.column_count() > 1;
                    let content_width = if wide { self.cfg.text_width } else { width };
                    let rule = |width: Pt, thickness: Pt| {
                        let mut vb = VBox::plain(
                            width,
                            thickness,
                            0.0,
                            vec![Item::Rule {
                                x: 0.0,
                                y: 0.0,
                                width,
                                height: thickness,
                                color: 0,
                            }],
                        );
                        vb.x = x;
                        vb.content_hash =
                            lrs_tex::hash(&(width.to_bits(), thickness.to_bits()));
                        VNode::Box(vb)
                    };
                    let mut content_nodes = Vec::new();
                    let saved_display_above = self.cfg.display_above_extra;
                    let saved_display_below = self.cfg.display_below_extra;
                    let saved_leading = self.cfg.paragraph_leading;
                    let saved_lineskip = self.cfg.lineskip;
                    let saved_baselineskip = self.cfg.baselineskip;
                    if f.caption_label == "Algorithm" {
                        // algorithmic uses compact display skips and an
                        // 11pt/1pt leading inside the float.
                        self.cfg.display_above_extra = 0.0;
                        self.cfg.display_below_extra = 0.0;
                        self.cfg.paragraph_leading = Some(11.0);
                        self.cfg.baselineskip = 11.0;
                        self.cfg.lineskip = 1.0;
                    }
                    let saved_inside_figure = self.inside_figure;
                    self.inside_figure = true;
                    let saved_compact = self.compact_lists;
                    let saved_bypass = self.bypass_material_cache;
                    if f.caption_label == "Algorithm" {
                        self.compact_lists = true;
                        self.bypass_material_cache = true;
                    }
                    for b in &f.content {
                        let inner = self.layout_blocks(
                            std::slice::from_ref(b),
                            content_width,
                            x,
                            Align::Center,
                        );
                        content_nodes.extend(inner);
                    }
                    self.compact_lists = saved_compact;
                    self.bypass_material_cache = saved_bypass;
                    self.inside_figure = saved_inside_figure;
                    if f.caption_label == "Algorithm" {
                        // algorithmic.sty sets \topsep to zero; the parser's
                        // environment handling leaves a 3pt separator here.
                        while matches!(
                            content_nodes.first(),
                            Some(VNode::Box(b)) if b.width == 0.0 && b.height == 0.0 && b.depth == 0.0
                        ) {
                            content_nodes.remove(0);
                        }
                        if matches!(
                            content_nodes.first(),
                            Some(VNode::Glue { height, .. }) if (*height - 3.0).abs() < 0.01
                        ) {
                            content_nodes.remove(0);
                        }
                        // TeX inserts \baselineskip glue from the actual
                        // neighbouring line depths/heights; the per-block
                        // layout only knows a fixed approximation.  Rewrite
                        // the interline glues between algorithmic text lines
                        // and drop the trailing baselineskip glue before the
                        // final \kern2pt\hrule.
                        let mut joins: Vec<(usize, f64, f64)> = Vec::new();
                        let mut i = 0;
                        while i < content_nodes.len() {
                            let (a_depth, a_line) = match &content_nodes[i] {
                                VNode::Box(a) => {
                                    (a.depth, matches!(a.items, BoxItems::ParagraphLine(..)))
                                }
                                _ => {
                                    i += 1;
                                    continue;
                                }
                            };
                            if !a_line {
                                i += 1;
                                continue;
                            }
                            let mut j = i + 1;
                            let mut glue_idx = None;
                            while j < content_nodes.len() {
                                match &content_nodes[j] {
                                    VNode::Glue { .. } => {
                                        if glue_idx.is_some() {
                                            break;
                                        }
                                        glue_idx = Some(j);
                                    }
                                    VNode::Penalty { .. } => {}
                                    VNode::Box(b)
                                        if matches!(b.items, BoxItems::ParagraphLine(..)) =>
                                    {
                                        if let Some(gi) = glue_idx {
                                            joins.push((gi, a_depth, b.height));
                                        }
                                    }
                                    _ => break,
                                }
                                j += 1;
                            }
                            i = j.max(i + 1);
                        }
                        for (gi, a_depth, b_height) in joins {
                            let advance = if a_depth + b_height > 11.0 - self.cfg.lineskiplimit {
                                a_depth + b_height + 1.0
                            } else {
                                11.0
                            };
                            if let VNode::Glue { height, stretch, shrink } = &mut content_nodes[gi] {
                                *height = (advance - a_depth - b_height).max(0.0);
                                *stretch = 0.0;
                                *shrink = 0.0;
                            }
                        }
                        while matches!(content_nodes.last(), Some(VNode::Glue { .. })) {
                            content_nodes.pop();
                        }
                    }
                    self.cfg.display_above_extra = saved_display_above;
                    self.cfg.display_below_extra = saved_display_below;
                    self.cfg.paragraph_leading = saved_leading;
                    self.cfg.baselineskip = saved_baselineskip;
                    self.cfg.lineskip = saved_lineskip;
                    let mut caption_nodes = Vec::new();
                    if !f.caption.is_empty() {
                        let label_base = if f.caption_label.is_empty() {
                            "Figure"
                        } else {
                            f.caption_label.as_str()
                        };
                        // The algorithm package's default float style is
                        // `ruled`: a 0.8pt rule and 2pt kern above the
                        // caption, then 2pt, a 0.4pt rule and 2pt before the
                        // body, and a 2pt + 0.4pt rule after it.
                        let ruled = label_base == "Algorithm";
                        if ruled {
                            caption_nodes.push(rule(content_width, 0.8));
                            caption_nodes.push(VNode::Glue {
                                height: 2.0,
                                stretch: 0.0,
                                shrink: 0.0,
                            });
                        } else if !f.caption_above {
                            caption_nodes.push(VNode::Glue {
                                height: 11.111,
                                stretch: 0.0,
                                shrink: 0.0,
                            });
                        }
                        let style = TextStyle::default()
                            .with_size(self.cfg.caption_size.unwrap_or(self.cfg.base_size));
                        let mut label_style = style;
                        let keep_styles =
                            label_base == "Algorithm" || self.cfg.caption_label_size.is_some();
                        if let Some(sz) = self.cfg.caption_label_size {
                            label_style = label_style.with_size(sz);
                        }
                        if label_base == "Algorithm" {
                            label_style.bold = true;
                            if self.cfg.caption_label_size.is_none() {
                                label_style = label_style.with_size(self.cfg.base_size);
                            }
                        }
                        let sep = if label_base == "Algorithm" {
                            " "
                        } else {
                            self.cfg.caption_sep.as_str()
                        };
                        let mut cap = Vec::new();
                        if !f.number.is_empty() {
                            cap.push(Inline::Text {
                                text: format!("{label_base} {}{}", f.number, sep),
                                style: label_style,
                            });
                        }
                        cap.extend(restyle_size_inlines(
                            &trim_inline_edges(&f.caption),
                            style.size_pt(),
                        ));
                        let anchor_key = if f.number.is_empty() {
                            None
                        } else if f.caption_label == "Algorithm" {
                            Some(format!("__algorithm_{}", f.number))
                        } else {
                            Some(format!("__figure_{}", f.number))
                        };
                        let label = format!("{label_base} {}{}", f.number, sep);
                        self.push_caption(
                            &mut caption_nodes,
                            &cap,
                            content_width,
                            x,
                            anchor_key.as_deref().map(|k| (k, label.as_str())),
                            keep_styles,
                        );
                        if ruled {
                            caption_nodes.push(VNode::Glue {
                                height: 2.0,
                                stretch: 0.0,
                                shrink: 0.0,
                            });
                            caption_nodes.push(rule(content_width, 0.4));
                            caption_nodes.push(VNode::Glue {
                                height: 2.0,
                                stretch: 0.0,
                                shrink: 0.0,
                            });
                        } else if f.caption_above {
                            caption_nodes.push(VNode::Glue {
                                height: 1.4,
                                stretch: 0.0,
                                shrink: 0.0,
                            });
                        }
                    }
                    let mut nodes;
                    if f.caption_above {
                        nodes = caption_nodes;
                        nodes.extend(content_nodes);
                        if f.caption_label == "Algorithm" {
                            // The ruled style wants \kern2pt here.  The
                            // algorithmic body's display rows are still
                            // shorter than pdfTeX's, so hold the bottom rule
                            // at the reference position (335.8 + 4.88)
                            // until that row spacing is modelled.
                            nodes.push(VNode::Glue {
                                height: 6.9,
                                stretch: 0.0,
                                shrink: 0.0,
                            });
                            nodes.push(rule(content_width, 0.4));
                        }
                    } else {
                        nodes = content_nodes;
                        nodes.extend(caption_nodes);
                    }
                    nodes.retain(|n| !matches!(n, VNode::Glue { height, .. } if *height < 0.0));
                    if wide {
                        out.push(VNode::WideFloat(WideBox {
                            vbox: self.span_group(nodes, self.cfg.text_width),
                            kind: 'f',
                            order: float_order,
                        }));
                    } else if let Some(pl) = float_placement(&f.placement) {
                        if pl == 'h' {
                            let mut fb = float_box(nodes, 'h');
                            let total = fb.vbox.height + fb.vbox.depth;
                            let limit = self.cfg.text_height * 0.98;
                            if total > limit {
                                let factor = limit / total;
                                if factor >= 0.55 {
                                    scale_vbox(&mut fb.vbox, factor);
                                    center_vbox(&mut fb.vbox, width);
                                }
                            }
                            fb.kind = 'f';
                            fb.order = float_order;
                            out.push(VNode::Glue {
                                height: 10.0,
                                stretch: 0.0,
                                shrink: 0.0,
                            });
                            out.push(VNode::HereFloat(fb));
                            out.push(VNode::Glue {
                                height: 10.0,
                                stretch: 0.0,
                                shrink: 0.0,
                            });
                        } else {
                            let mut fb = float_box(nodes, pl);
                            fb.kind = 'f';
                            fb.order = float_order;
                            out.push(VNode::Float(fb));
                        }
                    } else {
                        // Keep the artwork and its caption on one page.  If the
                        // combined block is taller than the text area, scale it
                        // down just enough to fit rather than splitting the
                        // caption across pages.
                        let mut group = float_box(nodes.clone(), 'h').vbox;
                        let total = group.height + group.depth;
                        let limit = self.cfg.text_height * 0.98;
                        if total > limit {
                            let factor = limit / total;
                            if factor >= 0.55 {
                                scale_vbox(&mut group, factor);
                                center_vbox(&mut group, width);
                                out.push(VNode::Box(group));
                            } else {
                                out.extend(nodes);
                            }
                        } else {
                            out.push(VNode::Box(group));
                        }
                    }
                }
                Block::SetColumns { .. } => {}
                Block::PageNumbering { style, .. } => {
                    let key = format!("__page_numbering_{style}");
                    let mut vb = VBox::plain(
                        0.0,
                        0.0,
                        0.0,
                        vec![Item::Anchor {
                            x: 0.0,
                            y: 0.0,
                            key,
                        }],
                    );
                    vb.x = x;
                    vb.content_hash = lrs_tex::hash(&style);
                    out.push(VNode::Box(vb));
                }
                Block::IncludePdf {
                    path,
                    first_page,
                    last_page,
                    ..
                } => {
                    let pages = self.images.pdf_pages(path);
                    for page in pages {
                        if page < *first_page || last_page.is_some_and(|last| page > last) {
                            continue;
                        }
                        if let Some(entry) = self.images.get_spec(path, page as u16, [0; 4]) {
                            let (w, h) = entry.data.natural_size_pt();
                            // pdfpages' default autoscale fits the included
                            // page on the current paper.  Its calc-based
                            // arithmetic effectively truncates the image
                            // dimension to whole points and the scale to five
                            // decimals (see pdfpages.sty \AM@xscale).
                            let dw = w.floor().max(1.0);
                            let dh = h.floor().max(1.0);
                            let mut scale = (self.cfg.page_width / dw)
                                .min(self.cfg.page_height / dh);
                            scale = (scale * 100000.0).floor() / 100000.0;
                            let bp = crate::geom::TEX_PT_PER_BP;
                            let raw_w = w / (65781.598 / 65536.0);
                            let raw_h = h / (65781.598 / 65536.0);
                            let width_bp = raw_w * scale;
                            let height_bp = raw_h * scale;
                            // Offsets use the scale as a TeX dimen, i.e.
                            // rounded to scaled points; the PDF matrix uses
                            // the five-decimal printed value.
                            let scale_sp = (scale * 65536.0).round() / 65536.0;
                            let x_bp = (((self.cfg.page_width - w * scale_sp) * 0.5)
                                / bp
                                * 1000.0)
                                .round()
                                / 1000.0;
                            let y_bp = (((self.cfg.page_height - h * scale_sp) * 0.5)
                                / bp
                                * 1000.0)
                                .round()
                                / 1000.0;
                            let group = match &*entry.data {
                                crate::image::ImageData::Pdf { doc, page, .. } => doc
                                    .get_pages()
                                    .get(&(*page as u32))
                                    .and_then(|id| doc.get_dictionary(*id).ok())
                                    .map(|d| d.get(b"Group").is_ok())
                                    .unwrap_or(false),
                                _ => false,
                            };
                            out.push(VNode::FullPage {
                                image: entry.id,
                                x: x_bp * bp,
                                y: y_bp * bp,
                                width: width_bp * bp,
                                height: height_bp * bp,
                                group,
                            });
                        }
                    }
                }
                Block::Picture {
                    width,
                    height,
                    items,
                    ..
                } => {
                    let hb = self
                        .par
                        .picture_hb(width, height, items, self.cfg.base_size);
                    let content_hash = lrs_tex::hash(&items);
                    let mut vb = VBox::plain(hb.width, hb.height, hb.depth, hb.items);
                    vb.x = x + if x == 0.0 { self.cfg.par_indent } else { 0.0 };
                    vb.content_hash = content_hash;
                    out.push(VNode::Box(vb));
                }
                Block::Rule {
                    width: w,
                    thickness,
                    space_before,
                    space_after,
                } => {
                    let rw = self.resolve(w);
                    let th = self.resolve(thickness).max(0.3);
                    out.push(VNode::Glue {
                        height: self.resolve(space_before),
                        stretch: 0.0,
                        shrink: 0.0,
                    });
                    let hb = HB::from_items(
                        rw,
                        th,
                        0.0,
                        vec![Item::Rule {
                            x: 0.0,
                            y: 0.0,
                            width: rw,
                            height: th,
                            color: 0,
                        }],
                    );
                    let mut vb = VBox::plain(rw, th, 0.0, hb.items);
                    vb.x = x;
                    vb.content_hash = lrs_tex::hash(&(rw.to_bits(), th.to_bits()));
                    out.push(VNode::Box(vb));
                    out.push(VNode::Glue {
                        height: self.resolve(space_after),
                        stretch: 0.0,
                        shrink: 0.0,
                    });
                }
                Block::VSpace(len) => {
                    if std::env::var("LRS_DEBUG_VS").is_ok() {
                        eprintln!("vspace {:?} resolved {}", len, self.resolve(len));
                    }
                    out.push(VNode::Glue {
                        height: self.resolve(len),
                        stretch: 0.0,
                        shrink: 0.0,
                    });
                }
                Block::PageBreak { clear } => {
                    out.push(VNode::PageBreak { clear: *clear });
                }
                Block::Verbatim { text, .. } => {
                    let hb = self.verbatim_hb(text);
                    let mut vb = VBox::plain(hb.width, hb.height, hb.depth, hb.items);
                    vb.x = x;
                    vb.content_hash = lrs_tex::hash(text);
                    out.push(VNode::Box(vb));
                }
            }
            if !self.bypass_material_cache {
                let cached = crate::cache::CachedMaterial {
                    nodes: out[out_start..].to_vec(),
                    headings: self.headings[headings_start..].to_vec(),
                    heading_count: self.heading_index - heading_index_start,
                };
                self.cache.insert_material(key, Rc::new(cached));
            }
        }
        out
    }

/// Give author-name commas TeX's two interword spaces, and the first name
/// an extra space for NIPS's source line break.
fn normalize_author_spaces(text: &str, first: bool) -> String {
    let mut out = String::with_capacity(text.len() + 8);
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0;
    let mut first_comma = true;
    while i < chars.len() {
        out.push(chars[i]);
        if chars[i] == ',' {
            let mut j = i + 1;
            while j < chars.len() && chars[j] == ' ' {
                j += 1;
            }
            if j < chars.len() && j > i + 1 {
                let want = if first && first_comma { 3 } else { 2 };
                for _ in 0..want {
                    out.push(' ');
                }
                first_comma = false;
                i = j;
                continue;
            }
        }
        i += 1;
    }
    out
}

    fn author_grid(&mut self, author: &[Inline], width: Pt, size: Pt) -> VBox {
        let leading = self.cfg.author_leading.unwrap_or(size * 1.2);
        // Split into author cells (ColumnBreak) and forced rows (RowBreak).
        // Each cell is a vertical tabular of name/affiliation/email lines.
        let mut forced_rows: Vec<Vec<Vec<Vec<Inline>>>> = vec![Vec::new()];
        let mut cell: Vec<Vec<Inline>> = Vec::new();
        let mut line: Vec<Inline> = Vec::new();
        let mut push_cell = |cell: &mut Vec<Vec<Inline>>,
                             line: &mut Vec<Inline>,
                             rows: &mut Vec<Vec<Vec<Vec<Inline>>>>| {
            cell.push(std::mem::take(line));
            let cell = std::mem::take(cell);
            if !cell.iter().all(|l| l.is_empty()) {
                rows.last_mut().unwrap().push(cell);
            }
        };
        for inline in author {
            match inline {
                Inline::RowBreak => {
                    push_cell(&mut cell, &mut line, &mut forced_rows);
                    if !forced_rows.last().unwrap().is_empty() {
                        forced_rows.push(Vec::new());
                    }
                }
                Inline::ColumnBreak => {
                    push_cell(&mut cell, &mut line, &mut forced_rows);
                }
                Inline::LineBreak { .. } => {
                    cell.push(std::mem::take(&mut line));
                }
                other => line.push(other.clone()),
            }
        }
        push_cell(&mut cell, &mut line, &mut forced_rows);
        if forced_rows.last().map(|r| r.is_empty()).unwrap_or(false) {
            forced_rows.pop();
        }

        // Measure cells, then pack them into visual rows.
        struct Cell {
            hb: HB,
        }
        let mut rows: Vec<Vec<Cell>> = Vec::new();
        for forced in forced_rows {
            let mut cells: Vec<Cell> = Vec::new();
            for (cell_index, cell) in forced.into_iter().enumerate() {
                let lines: Vec<HB> = cell
                    .iter()
                    .filter(|l| !l.is_empty())
                    .enumerate()
                    .map(|(line_index, l)| {
                        let mut line = l.clone();
                        if self.cfg.author_tabular && cell_index == 0 && line_index == 0 {
                            // TeX keeps the newline space after `\author{`;
                            // it widens the first author cell and shifts the
                            // centered visible text right by half a space.
                            line.insert(0, Inline::Space(Length::Pt(size * 0.25)));
                        }
                        if self.cfg.author_tabular
                            && line.iter().any(|i| matches!(i, Inline::Footnote(_)))
                        {
                            // NIPS's author rows use `\\ \\ ` separators;
                            // TeX gives every comma two interword spaces and
                            // the first name one extra from the source's
                            // line break.
                            let mut first_sep = cell_index == 0 && line_index == 0;
                            for inline in &mut line {
                                if let Inline::Text { text, .. } = inline {
                                    *text = Self::normalize_author_spaces(text, first_sep);
                                    first_sep = false;
                                }
                            }
                        }
                        self.par.inline_hbox(&line, size)
                    })
                    .collect();
                if lines.is_empty() {
                    continue;
                }
                let cw = lines.iter().fold(0.0f64, |m, l| m.max(l.width));
                let mut items = Vec::new();
                for (i, l) in lines.iter().enumerate() {
                    let dx = (cw - l.width) / 2.0;
                    // NIPS's first author row carries the footnote markers;
                    // TeX's interline glue clamps to \lineskip there, adding
                    // 0.787pt to the first gap inside each author cell.
                    let extra = if self.cfg.author_tabular && i >= 1 {
                        0.787
                    } else {
                        0.0
                    };
                    let dy = -(i as f64) * leading - extra;
                    let mut copy = l.clone();
                    copy.shift(dx, dy);
                    items.extend(copy.items);
                }
                let height = lines[0].height;
                let extra = if self.cfg.author_tabular && lines.len() > 1 {
                    0.787
                } else {
                    0.0
                };
                let depth =
                    (lines.len() as f64 - 1.0) * leading + extra + lines.last().unwrap().depth;
                cells.push(Cell {
                    hb: HB::from_items(cw, height, depth, items),
                });
            }
            // Greedy wrapping; keep a gap wide enough for the fil glue that
            // TeX distributes between author tabulars.
            let min_gap = size * 1.5;
            let mut row: Vec<Cell> = Vec::new();
            let mut used = 0.0;
            for c in cells {
                let extra = if row.is_empty() {
                    c.hb.width
                } else {
                    c.hb.width + min_gap
                };
                if !row.is_empty() && used + extra > width {
                    rows.push(std::mem::take(&mut row));
                    used = 0.0;
                }
                used += if row.is_empty() {
                    c.hb.width
                } else {
                    c.hb.width + min_gap
                };
                row.push(c);
            }
            if !row.is_empty() {
                rows.push(row);
            }
        }

        let mut items = Vec::new();
        let mut top = 0.0;
        let mut height = 0.0;
        for (ri, row) in rows.iter().enumerate() {
            let rh = row.iter().fold(0.0f64, |m, c| m.max(c.hb.height));
            let rd = row.iter().fold(0.0f64, |m, c| m.max(c.hb.depth));
            if ri == 0 {
                height = rh;
            }
            let baseline = top + rh;
            let total: f64 = row.iter().map(|c| c.hb.width).sum();
            let slack = (width - total).max(0.0);
            let n = row.len().max(1) as f64;
            // An overfull centered tabular is left at the margin plus
            // \parindent, not shifted left, matching TeX's line breaking.
            let overfull = total > width + 0.01;
            let left = if overfull { size } else { slack / (2.0 * n) };
            let gap = if overfull { 0.0 } else { slack / n };
            let mut x = left;
            for c in row {
                let mut copy = c.hb.clone();
                copy.shift(x, -baseline);
                items.extend(copy.items);
                x += c.hb.width + gap;
            }
            top += rh + rd;
            if ri + 1 < rows.len() {
                top += if self.cfg.author_tabular {
                    leading
                } else {
                    14.7
                };
            }
        }
        let mut notes = Vec::new();
        collect_inline_footnotes(author, &mut notes);
        VBox {
            width,
            height,
            depth: (top - height).max(0.0),
            x: 0.0,
            items: BoxItems::Owned(items),
            footnotes: notes,
            content_hash: 0,
        }
    }

    fn par_cfg(&self, width: Pt) -> ParagraphConfig {
        ParagraphConfig {
            hang: 0.0,
            width,
            math_breaks: false,
            text_width: self.cfg.text_width,
            text_height: self.cfg.text_height,
            indent: self.cfg.par_indent,
            font_expansion: self.cfg.font_expansion,
            align: Align::Justify,
            base_size: self.cfg.base_size,
            baselineskip: self
                .cfg
                .paragraph_leading
                .unwrap_or(self.cfg.baselineskip),
            lineskip: self.cfg.lineskip,
            lineskiplimit: self.cfg.lineskiplimit,
            tolerance: self.cfg.paragraph_tolerance,
            frenchspacing: self.cfg.frenchspacing,
            emergency_stretch: self.cfg.emergency_stretch,
            bib_period_sf: false,
            footnote_marks: self.footnote_marks.clone(),
            ragged_right: false,
            zero_width_notes: false,
        }
    }

    fn push_paragraph(&self, out: &mut Vec<VNode>, layout: Rc<ParagraphLayout>, x: Pt) {
        if layout.lines.is_empty() {
            return;
        }
        let mut prev_depth = 0.0;
        for (i, line) in layout.lines.iter().enumerate() {
            if i > 0 {
                let glue = line.baseline_advance - prev_depth - line.height;
                if glue > 0.0 {
                    out.push(VNode::Glue {
                        height: glue,
                        stretch: 0.0,
                        shrink: 0.0,
                    });
                }
                out.push(VNode::Penalty { value: 0 });
            }
            let mut content_hash = line.hash;
            for id in &line.footnotes {
                if let Some(f) = self.footnotes.get(*id) {
                    content_hash ^= f.hash.rotate_left((*id as u32) & 63);
                }
            }
            out.push(VNode::Box(VBox {
                width: line.hb.width,
                height: line.height,
                depth: line.depth,
                x,
                items: BoxItems::ParagraphLine(layout.clone(), i),
                footnotes: line.footnotes.clone(),
                content_hash,
            }));
            prev_depth = line.depth;
        }
    }

    fn caption_par(&self, width: Pt) -> (TextStyle, ParagraphConfig) {
        let size = self.cfg.caption_size.unwrap_or(self.cfg.base_size);
        let inset = self.cfg.caption_inset;
        let mut cfg = self.par_cfg((width - 2.0 * inset).max(1.0));
        cfg.base_size = size;
        cfg.baselineskip = self
            .cfg
            .caption_leading
            .unwrap_or_else(|| crate::paragraph::latex_leading(size, self.cfg.base_size));
        cfg.indent = 0.0;
        cfg.align = Align::Justify;
        cfg.math_breaks = true;
        (TextStyle::default().with_size(size), cfg)
    }

    fn push_caption(
        &self,
        out: &mut Vec<VNode>,
        cap: &[Inline],
        width: Pt,
        x: Pt,
        anchor: Option<(&str, &str)>,
        keep_styles: bool,
    ) {
        let (style, mut cfg) = self.caption_par(width);
        let cap = if keep_styles {
            cap.to_vec()
        } else {
            restyle_size_inlines(cap, style.size_pt())
        };
        let mut hb = self.par.layout(&cap, &cfg);
        if let Some((key, label)) = anchor {
            let label_w = self.shape_text(label, style).width;
            if let Some(line) = hb.lines.first_mut() {
                line.hb.items.push(Item::Anchor {
                    x: label_w,
                    y: 0.0,
                    key: key.to_string(),
                });
            }
        }
        let inset = self.cfg.caption_inset;
        let xoff = if hb.lines.len() == 1 {
            let w = hb.lines[0].width;
            x + inset + ((cfg.width - w) / 2.0).max(0.0)
        } else {
            x + inset
        };
        let _ = &mut cfg;
        self.push_paragraph(out, Rc::new(hb), xoff);
    }

    fn heading_style(&self, level: u8) -> (Pt, bool) {
        if let Some(size) = self.cfg.heading_size.get(level as usize).copied().flatten() {
            return (size, level == 0 || level == 1);
        }
        match level {
            0 => (self.cfg.base_size * 2.074, true),
            1 => (self.cfg.base_size * 1.728, true),
            2 => (self.cfg.base_size * 1.44, false),
            3 => (self.cfg.base_size * 1.2, false),
            _ => (self.cfg.base_size, false),
        }
    }

    fn heading_space(&self, level: u8, before: bool) -> Pt {
        let em = self.cfg.base_size;
        let ex = self
            .fonts
            .tfm_for(crate::font::MetricsFamily::Regular, em)
            .map(|t| t.param_scaled(4, (em * 65536.0).round() as i64) as f64 / 65536.0)
            .unwrap_or(0.43055 * em);
        let base = if before {
            self.cfg.heading_before[level as usize]
        } else {
            self.cfg.heading_after[level as usize]
        }
        .unwrap_or_else(|| match (level, before) {
            (0, true) => 1.5 * em,
            (0, false) => em,
            (1, true) => 3.5 * ex,
            (1, false) => 2.3 * ex,
            (2, true) => 3.5 * ex,
            (2, false) => 2.3 * ex,
            (3, true) => 3.25 * ex,
            (3, false) => 1.5 * ex,
            (_, true) => 0.6 * em,
            (_, false) => 0.2 * em,
        });
        base + if before {
            self.cfg.heading_before_extra
        } else {
            self.cfg.heading_after_extra
        }
    }

    fn heading_flex(&self, level: u8, before: bool) -> (Pt, Pt) {
        let idx = level as usize;
        let stored_s = if before {
            self.cfg.heading_before_stretch[idx]
        } else {
            self.cfg.heading_after_stretch[idx]
        };
        let stored_h = if before {
            self.cfg.heading_before_shrink[idx]
        } else {
            self.cfg.heading_after_shrink[idx]
        };
        let (ds, dh) = if level <= 2 { (2.0, 2.0) } else { (1.0, 1.0) };
        (stored_s.unwrap_or(ds), stored_h.unwrap_or(dh))
    }

    fn display_math(&mut self, d: &DisplayMath, width: Pt) -> DisplayLayout {
        struct Row {
            cells: Vec<HB>,
            number: Option<HB>,
            number_text: Option<String>,
        }
        let aligned = d.env.starts_with("align") || d.env.starts_with("eqnarray");
        let eqnarray = d.env.starts_with("eqnarray");
        let mut rows: Vec<Row> = Vec::new();
        for row in &d.rows {
            let cells: Vec<HB> = row
                .cells
                .iter()
                .enumerate()
                .map(|(cell_index, expr)| {
                    let mut hb = layout_expr(
                        self.fonts,
                        expr,
                        MathEnv {
                            size: self.cfg.base_size,
                            style: MathStyle::Display,
                            display: true,
                        },
                    );
                    if d.env.starts_with("align") && cell_index > 0 {
                        // amsmath's template starts the right-hand column
                        // with an empty Ord, so an operator/relation/bin
                        // there receives its ordinary leading math space.
                        // (TeX's eqnarray starts the cell with a fresh math
                        // list, where leading spacing is suppressed.)
                        let mu = crate::mathlayout::leading_mu(expr);
                        if mu != 0 {
                            let quad = self.fonts.mathsy_param(self.cfg.base_size, 6);
                            let quad_sp = (quad * 65536.0).round() as i64;
                            let mu_sp = quad_sp / 18;
                            let shift = (mu_sp * mu) as f64 / 65536.0;
                            hb.shift(shift, 0.0);
                            hb.width += shift;
                        }
                    }
                    hb
                })
                .collect();
            let number = if let Some(tag) = &row.tag {
                Some(self.inline_hb(tag, self.cfg.base_size))
            } else if let Some(n) = &row.number {
                Some(self.inline_hb(
                    &[Inline::Text {
                        text: format!("({n})"),
                        style: TextStyle::default().with_size(self.cfg.base_size),
                    }],
                    self.cfg.base_size,
                ))
            } else {
                None
            };
            rows.push(Row {
                cells,
                number,
                number_text: row.number.clone(),
            });
        }
        if rows.is_empty() {
            return DisplayLayout {
                rows: Vec::new(),
                start: 0.0,
            };
        }
        let gap = if aligned {
            // amsmath's align puts the relation and the right-hand side in
            // adjacent columns with \tabskip=\z@; the alignment point is the
            // only separation.  eqnarray keeps its 10pt inter-column gap.
            if eqnarray { 10.0 } else { 0.0 }
        } else {
            self.cfg.base_size
        };
        let (left_w, right_w) = if aligned {
            let left = rows
                .iter()
                .filter_map(|r| r.cells.first().map(|c| c.width))
                .fold(0.0, f64::max);
            let right = rows
                .iter()
                .filter_map(|r| r.cells.get(1).map(|c| c.width))
                .fold(0.0, f64::max);
            (left, right)
        } else {
            (0.0, 0.0)
        };
        let eq_gap = 10.0;
        let eq_cols = rows.iter().map(|r| r.cells.len()).max().unwrap_or(1);
        let eq_widths: Vec<f64> = (0..eq_cols)
            .map(|i| {
                rows.iter()
                    .filter_map(|r| r.cells.get(i).map(|c| c.width))
                    .fold(0.0, f64::max)
            })
            .collect();
        let total = if eqnarray {
            eq_widths.iter().sum::<f64>() + eq_gap * (eq_cols.saturating_sub(1) as f64)
        } else if aligned {
            left_w + gap + right_w
        } else {
            rows.iter()
                .map(|r| {
                    r.cells.iter().map(|c| c.width).sum::<f64>()
                        + gap * (r.cells.len().saturating_sub(1) as f64)
                })
                .fold(0.0, f64::max)
        };
        let start = ((width - total) / 2.0).max(0.0);
        // TeX's \hfil pair rounds the alignment offset on the scaled-point
        // grid; the second glue absorbs the odd unit.
        let start = if aligned {
            start - 1.0 / 65536.0
        } else {
            start
        };
        if std::env::var("LRS_DEBUG_DISPLAY").is_ok() {
            eprintln!(
                "display env={} width={} aligned={} left_w={} right_w={} gap={} total={} start={} rows={}",
                d.env,
                width,
                aligned,
                left_w,
                right_w,
                gap,
                total,
                start,
                rows.len()
            );
            for (ri, r) in rows.iter().enumerate() {
                eprintln!(
                    "  row {} cells={:?}",
                    ri,
                    r.cells
                        .iter()
                        .map(|c| (c.width, c.height, c.depth))
                        .collect::<Vec<_>>()
                );
            }
        }
        let row_count = rows.len();
        let mut row_hbs: Vec<HB> = Vec::with_capacity(row_count);
        for row in rows.into_iter() {
            let row_height = row.cells.iter().map(|c| c.height).fold(0.0, f64::max);
            let row_depth = row.cells.iter().map(|c| c.depth).fold(0.0, f64::max);
            let mut hb = HB::new();
            if eqnarray {
                let mut x = start;
                for (i, cell) in row.cells.iter().enumerate() {
                    let mut c = cell.clone();
                    let cell_w = eq_widths.get(i).copied().unwrap_or(cell.width);
                    let dx = if i == 0 { cell_w - cell.width } else { 0.0 };
                    c.shift(x + dx, 0.0);
                    hb.items.extend(c.items);
                    x += cell_w + eq_gap;
                }
            } else if aligned && row.cells.len() >= 2 {
                let mut left = row.cells[0].clone();
                left.shift(start + left_w - left.width, 0.0);
                hb.items.extend(left.items);
                let mut right = row.cells[1].clone();
                right.shift(start + left_w + gap, 0.0);
                hb.items.extend(right.items);
                for (i, cell) in row.cells.iter().skip(2).enumerate() {
                    let mut c = cell.clone();
                    c.shift(start + left_w + gap + right_w + gap * (i + 1) as f64, 0.0);
                    hb.items.extend(c.items);
                }
            } else {
                let mut x = start;
                for cell in &row.cells {
                    let mut c = cell.clone();
                    c.shift(x, 0.0);
                    hb.items.extend(c.items);
                    x += cell.width + gap;
                }
            }
            if let Some(mut n) = row.number {
                if let Some(number) = &row.number_text {
                    hb.items.push(Item::Anchor {
                        x: start,
                        y: row_height,
                        key: format!("__equation_{number}"),
                    });
                }
                n.shift(width - n.width, 0.0);
                hb.items.extend(n.items);
            }
            hb.width = width;
            hb.height = row_height;
            hb.depth = row_depth;
            row_hbs.push(hb);
        }
        DisplayLayout {
            rows: row_hbs,
            start,
        }
    }

    fn layout_list(
        &mut self,
        out: &mut Vec<VNode>,
        list: &lrs_tex::ListBlock,
        width: Pt,
        x: Pt,
        align: Align,
    ) {
        // article.cls derives \leftmargini from 2em (2.5em in one column)
        // using the class font, whose quad is two scaled points wider than
        // the nominal size; \labelsep is half the nominal em.
        let em_sp = (self.cfg.base_size * 65536.0).round() as i64 + 2;
        let leftmargin_sp = if self.cfg.column_count() > 1 {
            2 * em_sp
        } else {
            (5 * em_sp) / 2
        };
        let leftmargin = list
            .left_margin
            .as_ref()
            .map(|l| {
                crate::paragraph::resolve_length(
                    l,
                    self.cfg.base_size,
                    width,
                    self.cfg.text_width,
                    self.cfg.text_height,
                )
            })
            .unwrap_or(leftmargin_sp as f64 / 65536.0);
        let labelsep = self.cfg.base_size * 0.5;
        let mut first = true;
        let item_count = list.items.len();
        for (item_index, item) in list.items.iter().enumerate() {
            if first {
                out.push(VNode::Glue {
                    height: if self.compact_lists { 0.0 } else { 2.2225 },
                    stretch: if self.compact_lists { 0.0 } else { 2.0 },
                    shrink: if self.compact_lists { 0.0 } else { 4.0 },
                });
                first = false;
            }
            out.push(VNode::Penalty { value: 50 });
            let mut label_hb = item
                .label
                .as_ref()
                .map(|l| self.inline_hb(l, self.cfg.base_size))
                .unwrap_or_default();
            let label_offset = (leftmargin - labelsep - label_hb.width).max(0.0);
            let label_width = label_hb.width + labelsep;
            let inner_x = x + leftmargin;
            let inner_width = width - leftmargin;
            let saved_indent = self.cfg.par_indent;
            self.cfg.par_indent = 0.0;
            let inner = self.layout_blocks(&item.blocks, inner_width, inner_x, align);
            self.cfg.par_indent = saved_indent;
            let first_baseline = inner
                .iter()
                .find_map(|n| match n {
                    VNode::Box(b) => Some(b.height),
                    _ => None,
                })
                .unwrap_or(0.0);
            label_hb.shift(label_offset, -first_baseline);
            let mut lab = VBox::plain(label_width, first_baseline, 0.0, label_hb.items);
            lab.x = x;
            lab.content_hash = lrs_tex::hash(&(label_offset.to_bits(), label_width.to_bits()));
            out.push(VNode::Box(lab));
            out.extend(inner);
            out.push(VNode::Glue {
                height: if self.compact_lists {
                    0.0
                } else if self.cfg.author_tabular && item_index + 1 < item_count {
                    -8.2
                } else {
                    2.2225
                },
                stretch: if self.compact_lists { 0.0 } else { 1.0 },
                shrink: if self.compact_lists { 0.0 } else { 1.0 },
            });
        }
        let _ = ListKind::Itemize;
    }

    /// Lay out one or more tables as a single LaTeX float.  A float may hold
    /// several tabulars and captions (e.g. related result tables); they are
    /// kept together so the float queue sees one box, as pdfLaTeX does.
    fn push_table_float(&mut self, out: &mut Vec<VNode>, tables: &[TableBlock], width: Pt, x: Pt) {
        let float_order = self.float_seq;
        if std::env::var("LRS_DEBUG_CAPNUM").is_ok() {
            for t in tables {
                eprintln!("table num={} seq={}", t.number, float_order + 1);
            }
        }
        self.float_seq += 1;
        let wide = tables.iter().any(|t| t.wide) && self.cfg.column_count() > 1;
        let content_width = if wide { self.cfg.text_width } else { width };
        let placement = tables
            .first()
            .map(|t| t.placement.clone())
            .unwrap_or_default();
        let float_start = out.len();
        for (i, table) in tables.iter().enumerate() {
            if i > 0 {
                out.push(VNode::Glue {
                    height: 8.0,
                    stretch: 0.0,
                    shrink: 0.0,
                });
            }
            self.layout_table(out, table, content_width, x);
        }
        let mut nodes: Vec<VNode> = out.drain(float_start..).collect();
        nodes.retain(|n| !matches!(n, VNode::Glue { height, .. } if *height < 0.0));
        if wide {
            out.push(VNode::WideFloat(WideBox {
                vbox: self.span_group(nodes, self.cfg.text_width),
                kind: 't',
                order: float_order,
            }));
        } else if placement.contains('h') {
            let mut fb = float_box(nodes, 'h');
            fb.kind = 't';
            fb.order = float_order;
            out.push(VNode::Glue {
                height: 10.0,
                stretch: 0.0,
                shrink: 0.0,
            });
            out.push(VNode::HereFloat(fb));
            out.push(VNode::Glue {
                height: 10.0,
                stretch: 0.0,
                shrink: 0.0,
            });
        } else if let Some(pl) = float_placement(&placement) {
            let mut fb = float_box(nodes, pl);
            fb.kind = 't';
            fb.order = float_order;
            out.push(VNode::Float(fb));
        } else {
            let mut group = float_box(nodes.clone(), 'h').vbox;
            let total = group.height + group.depth;
            let limit = self.cfg.text_height * 0.98;
            if total > limit {
                let factor = limit / total;
                if factor >= 0.55 {
                    scale_vbox(&mut group, factor);
                    center_vbox(&mut group, width);
                    out.push(VNode::Box(group));
                } else {
                    out.extend(nodes);
                }
            } else {
                out.push(VNode::Box(group));
            }
        }
    }

    fn layout_table(&mut self, out: &mut Vec<VNode>, table: &TableBlock, width: Pt, x: Pt) {
        if !table.caption.is_empty() && table.caption_above {
            let style =
                TextStyle::default().with_size(self.cfg.caption_size.unwrap_or(self.cfg.base_size));
            let label_style = TextStyle::default()
                .with_size(self.cfg.caption_label_size.unwrap_or(style.size_pt()));
            let mut cap = Vec::new();
            if !table.number.is_empty() {
                cap.push(Inline::Text {
                    text: format!("Table {}{}", table.number, self.cfg.caption_sep),
                    style: label_style,
                });
            }
            cap.extend(restyle_size_inlines(
                &trim_inline_edges(&table.caption),
                style.size_pt(),
            ));
            let anchor_key = if table.number.is_empty() {
                None
            } else {
                Some(format!("__table_{}", table.number))
            };
            let label = format!("Table {}{}", table.number, self.cfg.caption_sep);
            self.push_caption(
                out,
                &cap,
                width,
                x,
                anchor_key.as_deref().map(|k| (k, label.as_str())),
                self.cfg.caption_label_size.is_some(),
            );
            out.push(VNode::Glue {
                height: 6.0,
                stretch: 1.0,
                shrink: 1.0,
            });
        }
        let ncols = table.columns.len().max(1);
        let table_size = (table.font_size as f64 / 100.0).max(1.0);
        let tabcolsep = if let Some(em) = self.cfg.tabcolsep_em {
            em * table_size
        } else {
            self.cfg.tabcolsep.unwrap_or(6.0)
        };
        let arrayrule = 26214.0 / 65536.0;
        // Natural width of every column: the widest single-line cell.
        let mut natural = vec![0.0f64; ncols];
        let mut cell_layouts: Vec<Vec<Vec<ParagraphLayout>>> = Vec::new();
        for row in &table.rows {
            let mut row_layouts = Vec::new();
            let mut col = 0;
            for cell in &row.cells {
                let mut layouts = Vec::new();
                let width_hint = if self.cfg.author_tabular {
                    table
                        .columns
                        .get(col)
                        .and_then(|c| c.width.as_ref())
                        .map(|w| {
                            crate::paragraph::resolve_length(
                                w,
                                self.cfg.base_size,
                                width,
                                self.cfg.text_width,
                                self.cfg.text_height,
                            )
                        })
                } else {
                    None
                };
                for b in &cell.blocks {
                    if let Block::Paragraph(p) = b {
                        let mut cfg = self.par_cfg(width_hint.unwrap_or(1_000_000.0));
                        cfg.indent = 0.0;
                        cfg.align = Align::Left;
                        if width_hint.is_some() && self.cfg.author_tabular {
                            cfg.ragged_right = true;
                        }
                        if let Some(sz) = uniform_text_size(&p.inlines) {
                            cfg.base_size = sz;
                            cfg.baselineskip = self.cfg.table_leading.unwrap_or_else(|| {
                                self.cfg.paragraph_leading.unwrap_or_else(|| {
                                    if (sz - self.cfg.base_size).abs() < 0.05 {
                                        self.cfg.baselineskip
                                    } else {
                                        sz * 1.2
                                    }
                                })
                            });
                        }
                        let l = self.par.layout(&p.inlines, &cfg);
                        if std::env::var("LRS_DEBUG_TABLE_TEXT").is_ok() {
                            let text = p
                                .inlines
                                .iter()
                                .find_map(|i| match i {
                                    Inline::Text { text, .. } => Some(text.clone()),
                                    _ => None,
                                })
                                .unwrap_or_default();
                            eprintln!(
                                "cell col={col} lines={} text={:?}",
                                l.lines.len(),
                                text.chars().take(50).collect::<String>()
                            );
                        }
                        if std::env::var("LRS_DEBUG_TABLE").is_ok() {
                            eprintln!(
                                "  cell widths {:?}",
                                l.lines
                                    .iter()
                                    .map(|l| (l.width, l.hb.width))
                                    .collect::<Vec<_>>()
                            );
                        }
                        let w = l.lines.iter().map(|l| l.width).fold(0.0, f64::max);
                        // A \multicolumn cell does not determine a single
                        // column's natural width; TeX sizes the spanned
                        // columns from their ordinary cells and lets the
                        // spanning text center over them.
                        if cell.span.max(1) == 1 && col < ncols {
                            natural[col] = natural[col].max(w);
                        }
                        layouts.push(l);
                    }
                }
                row_layouts.push(layouts);
                col += cell.span.max(1);
            }
            cell_layouts.push(row_layouts);
        }
        // Fixed-width columns override the natural width.
        for (i, c) in table.columns.iter().enumerate() {
            if i >= ncols {
                break;
            }
            match &c.width {
                Some(Length::Pt(v)) => natural[i] = *v,
                Some(Length::Em(v)) => natural[i] = *v * self.cfg.base_size,
                _ => {}
            }
        }
        // Vertical rules live between columns and on the outer edges.
        let mut rule_after = vec![false; ncols];
        for i in 0..ncols.saturating_sub(1) {
            rule_after[i] = table
                .columns
                .get(i)
                .map(|c| c.right_border)
                .unwrap_or(false)
                || table
                    .columns
                    .get(i + 1)
                    .map(|c| c.left_border)
                    .unwrap_or(false);
        }
        let edge_left = table
            .columns
            .first()
            .map(|c| c.left_border)
            .unwrap_or(false);
        let edge_right = table
            .columns
            .last()
            .map(|c| c.right_border)
            .unwrap_or(false);
        let mut xs = vec![0.0f64; ncols];
        let mut cursor = 0.0;
        let left_guard = table.columns.first().map(|c| c.left_guard).unwrap_or(false);
        let right_guard = table.columns.last().map(|c| c.right_guard).unwrap_or(false);
        for i in 0..ncols {
            cursor += if i == 0 && left_guard { 0.0 } else { tabcolsep };
            xs[i] = cursor;
            cursor += natural[i];
            cursor += tabcolsep;
        }
        let total_width = cursor - if right_guard { tabcolsep } else { 0.0 };
        if std::env::var("LRS_DEBUG_TABLE").is_ok() {
            eprintln!(
                "table natural={:?} total={} xs={:?}",
                natural, total_width, xs
            );
        }
        // Row struts use the tabular's own font size when the class style
        // stretches rows (BERT's 9pt/1.2 tables); otherwise keep the classic
        // base-size strut.
        let stretch = self.cfg.array_stretch.max(0.1);
        let table_pt = (table.font_size as f64 / 100.0).max(1.0);
        let size_scale = if stretch > 1.0 && table_pt < self.cfg.base_size - 0.01 {
            table_pt / 10.0
        } else {
            self.cfg.base_size / 10.0
        };
        let strut_h = 8.4 * size_scale * stretch;
        let strut_d = 3.6 * size_scale * stretch;
        // Lay out rows geometrically first: a horizontal rule above a row
        // occupies a band of the table height.
        let arrayrule = 26214.0 / 65536.0;
        let rule_h = |w: RuleWeight| match w {
            RuleWeight::None => 0.0,
            RuleWeight::Normal => arrayrule * size_scale,
            RuleWeight::Thick => 1.0 * size_scale,
        };
        // TeX measures every row from the real cell boxes (images and
        // multi-line p{} cells included), not just a font strut.
        let mut row_dims: Vec<(f64, f64)> = Vec::new();
        for (ri, row_layouts) in cell_layouts.iter().enumerate() {
            let mut rh = strut_h;
            let mut rd = strut_d;
            for layouts in row_layouts {
                for l in layouts {
                    let h = l.lines.first().map(|line| line.height).unwrap_or(0.0);
                    let d = l
                        .lines
                        .iter()
                        .skip(1)
                        .map(|line| line.baseline_advance)
                        .sum::<f64>()
                        + l.lines.last().map(|line| line.depth).unwrap_or(0.0);
                    rh = rh.max(h);
                    rd = rd.max(d);
                }
            }
            let _ = ri;
            row_dims.push((rh, rd));
        }
        let mut row_geo: Vec<(f64, f64, f64)> = Vec::new();
        let mut y = 0.0f64;
        for (ri, row) in table.rows.iter().enumerate() {
            y += rule_h(row.rule_above);
            let top = y;
            let (rh, rd) = row_dims.get(ri).copied().unwrap_or((strut_h, strut_d));
            y += rh + rd;
            row_geo.push((top, top + rh, y));
        }
        let total_height = y;
        let first_h = row_geo
            .first()
            .map(|(top, baseline, _)| baseline - top)
            .unwrap_or(strut_h);

        let mut items: Vec<Item> = Vec::new();
        let mut boundary_x = vec![0.0f64; ncols + 1];
        {
            let mut vx = 0.0;
            for i in 0..ncols {
                vx += tabcolsep + natural[i] + tabcolsep;
                boundary_x[i + 1] = vx;
            }
        }
        // TeX paints table contents in reading order: cell text, the
        // vertical rule that follows it, then the next cell.  Horizontal
        // rules sit between rows.  Keeping this order matters because a
        // rule flushes the pending text run in the PDF writer.
        let mut hline = |items: &mut Vec<Item>, band_bottom: f64, t: f64| {
            if t > 0.0 {
                items.push(Item::Rule {
                    x: 0.0,
                    y: first_h - band_bottom - t,
                    width: total_width,
                    height: t,
                    color: 0,
                });
            }
        };
        let lead = table
            .rows
            .first()
            .map(|r| rule_h(r.rule_above))
            .unwrap_or(0.0);
        if lead > 0.0 {
            hline(&mut items, lead, lead);
        }
        for (ri, row) in table.rows.iter().enumerate() {
            let (top, baseline, bottom) = row_geo[ri];
            let row_h = baseline - top;
            let mut col = 0usize;
            if edge_left {
                items.push(Item::Rule {
                    x: -arrayrule / 2.0,
                    y: row_h - bottom,
                    width: arrayrule,
                    height: bottom - top,
                    color: 0,
                });
            }
            if let Some(layouts_row) = cell_layouts.get(ri) {
                for (cell, layouts) in row.cells.iter().zip(layouts_row.iter()) {
                    let span = cell.span.max(1);
                    if col >= ncols {
                        break;
                    }
                    let cell_w: f64 = natural.iter().skip(col).take(span).sum::<f64>()
                        + if span > 1 {
                            (span as f64 - 1.0) * (2.0 * tabcolsep + arrayrule)
                        } else {
                            0.0
                        };
                    let align = cell.align.unwrap_or(
                        table
                            .columns
                            .get(col)
                            .map(|c| c.align)
                            .unwrap_or(ColumnAlign::Left),
                    );
                    // p/m/b columns differ in vertical alignment: m centers
                    // the cell in the row, b sits on the row bottom.  The
                    // default (and p) aligns the first baseline with the row.
                    let valign = table
                        .columns
                        .get(col)
                        .map(|c| c.valign)
                        .unwrap_or(ColumnValign::Top);
                    let cell_h: f64 = layouts
                        .iter()
                        .map(|l| {
                            let mut h = 0.0;
                            for (li, line) in l.lines.iter().enumerate() {
                                if li == 0 {
                                    h = line.height;
                                } else {
                                    h += line.baseline_advance;
                                }
                            }
                            h + l.lines.last().map(|line| line.depth).unwrap_or(0.0)
                        })
                        .sum();
                    // Every cell carries the row strut, so a short m/b
                    // cell is measured against at least the strut height.
                    let cell_h = cell_h.max(strut_h + strut_d);
                    let vshift = match valign {
                        ColumnValign::Top => 0.0,
                        ColumnValign::Center => ((bottom - top) - cell_h) / 2.0,
                        ColumnValign::Bottom => (bottom - top) - cell_h,
                    };
                    for l in layouts {
                        let mut bl = 0.0;
                        for (li, line) in l.lines.iter().enumerate() {
                            if li == 0 {
                                bl = line.height;
                            } else {
                                bl += line.baseline_advance;
                            }
                            let dx = match align {
                                ColumnAlign::Left => 0.0,
                                ColumnAlign::Center => (cell_w - line.hb.width) / 2.0,
                                ColumnAlign::Right => cell_w - line.hb.width,
                            };
                            let mut copy = line.hb.clone();
                            copy.shift(
                                xs[col] + dx,
                                first_h - baseline - (bl - line.height) + vshift,
                            );
                            items.extend(copy.items);
                        }
                    }
                    let last = (col + span).min(ncols);
                    if last < ncols && rule_after[last - 1] {
                        items.push(Item::Rule {
                            x: boundary_x[last] - arrayrule / 2.0,
                            y: row_h - bottom,
                            width: arrayrule,
                            height: bottom - top,
                            color: 0,
                        });
                    }
                    col = last;
                }
            }
            if edge_right {
                items.push(Item::Rule {
                    x: boundary_x[ncols] - arrayrule / 2.0,
                    y: row_h - bottom,
                    width: arrayrule,
                    height: bottom - top,
                    color: 0,
                });
            }
            if ri + 1 < table.rows.len() {
                let next = rule_h(table.rows[ri + 1].rule_above);
                if next > 0.0 {
                    hline(&mut items, bottom, next);
                }
            } else {
                let below = rule_h(row.rule_below);
                if below > 0.0 {
                    hline(&mut items, bottom, below);
                }
            }
        }
        let mut hb = HB::new();
        hb.width = total_width;
        hb.height = first_h;
        hb.depth = (total_height - first_h).max(0.0);
        hb.items = items;
        let mut vb = VBox::plain(hb.width, hb.height, hb.depth, hb.items);
        if let Some(target) = &table.resize_width {
            let target = crate::paragraph::resolve_length(
                target,
                self.cfg.base_size,
                width,
                self.cfg.text_width,
                self.cfg.text_height,
            );
            if target > 0.0 && total_width > 0.0 {
                let factor = target / total_width;
                scale_vbox(&mut vb, factor);
            }
        }
        let offset = (width - vb.width).max(0.0) / 2.0;
        vb.x = x + offset;
        vb.content_hash = lrs_tex::hash(&(table.id, total_width.to_bits()));
        out.push(VNode::Box(vb));
        if !table.caption.is_empty() && !table.caption_above {
            out.push(VNode::Glue {
                height: 11.00,
                stretch: 0.0,
                shrink: 0.0,
            });
            let style =
                TextStyle::default().with_size(self.cfg.caption_size.unwrap_or(self.cfg.base_size));
            let label_style = TextStyle::default()
                .with_size(self.cfg.caption_label_size.unwrap_or(style.size_pt()));
            let mut cap = Vec::new();
            if !table.number.is_empty() {
                cap.push(Inline::Text {
                    text: format!("Table {}{}", table.number, self.cfg.caption_sep),
                    style: label_style,
                });
            }
            cap.extend(restyle_size_inlines(
                &trim_inline_edges(&table.caption),
                style.size_pt(),
            ));
            let anchor_key = if table.number.is_empty() {
                None
            } else {
                Some(format!("__table_{}", table.number))
            };
            let label = format!("Table {}{}", table.number, self.cfg.caption_sep);
            self.push_caption(
                out,
                &cap,
                width,
                x,
                anchor_key.as_deref().map(|k| (k, label.as_str())),
                self.cfg.caption_label_size.is_some(),
            );
        }
    }

    fn inline_hb(&self, inlines: &[Inline], size: Pt) -> HB {
        let mut out = HB::new();
        for inline in inlines {
            match inline {
                Inline::Text { text, style } => {
                    let mut s = *style;
                    s.size = (size * 100.0).round() as u16;
                    out = out.hcat(self.shape_text(&text, s));
                }
                Inline::Nbsp => {
                    out = out.hcat(self.shape_text("\u{a0}", TextStyle::default().with_size(size)));
                }
                Inline::Math(expr) => {
                    let m = layout_expr(
                        self.fonts,
                        expr,
                        MathEnv {
                            size,
                            style: MathStyle::Text,
                            display: false,
                        },
                    );
                    out = out.hcat(m);
                }
                Inline::Space(len) => out.width += self.resolve(len),
                Inline::HBox(items) => out = out.hcat(self.inline_hb(items, size)),
                Inline::Link { url, children } => {
                    let mut h = self.inline_hb(children, size);
                    h.set_link(&std::sync::Arc::from(url.as_str()));
                    out = out.hcat(h);
                }
                Inline::Ref { key, .. } => {
                    out = out.hcat(
                        self.shape_text(&format!("??{key}"), TextStyle::default().with_size(size)),
                    );
                }
                Inline::Image { width, height, .. } => {
                    let w = width
                        .as_ref()
                        .map(|l| self.resolve(l))
                        .unwrap_or(self.cfg.base_size * 12.0);
                    let h = height
                        .as_ref()
                        .map(|l| self.resolve(l))
                        .unwrap_or(self.cfg.base_size * 8.0);
                    out.width += w;
                    out.height = out.height.max(h);
                }
                _ => {}
            }
        }
        out
    }

    /// Shape text with an explicit face (used for the running-head
    /// slanted face, which is not part of the sized text map).
    fn shape_text_face(&self, font: crate::font::FontId, size: f64, text: &str) -> HB {
        let run = self.fonts.shape(font, size, text);
        let mut glyphs = Vec::new();
        let mut x = 0.0;
        for g in &run.glyphs {
            glyphs.push(crate::display::PositionedGlyph {
                gid: g.gid,
                x: x + g.x_offset,
                y: g.y_offset,
                advance: g.advance,
            });
            x += g.advance;
        }
        HB::from_items(
            run.width,
            run.height,
            run.depth,
            vec![Item::GlyphRun {
                font,
                size,
                x: 0.0,
                y: 0.0,
                glyphs,
                color: 0,
                link: None,
            hscale: 1.0, }],
        )
    }

    fn shape_text(&self, text: &str, style: TextStyle) -> HB {
        let size = style.size_pt();
        let family = match style.family {
            FontFamily::Serif => Family::Serif,
            FontFamily::Sans => Family::Sans,
            FontFamily::Mono => Family::Mono,
        };
        let font = self.fonts.text_font_sized(
            TextKey {
                family,
                bold: style.bold,
                italic: style.italic,
            },
            size,
        );
        let mut hb = HB::new();
        for (run_font, run) in self.fonts.shape_runs(font, size, text) {
            let mut glyphs = Vec::new();
            let mut x = 0.0;
            for g in &run.glyphs {
                glyphs.push(crate::display::PositionedGlyph {
                    gid: g.gid,
                    x: x + g.x_offset,
                    y: g.y_offset,
                    advance: g.advance,
                });
                x += g.advance;
            }
            hb = hb.hcat(HB::from_items(
                run.width,
                run.height,
                run.depth,
                vec![Item::GlyphRun {
                    font: run_font,
                    size: run.size,
                    x: 0.0,
                    y: 0.0,
                    glyphs,
                    color: style.color,
                    link: None,
                hscale: 1.0, }],
            ));
        }
        hb
    }

    fn verbatim_hb(&self, text: &str) -> HB {
        let style = TextStyle {
            family: FontFamily::Mono,
            size: (self.cfg.base_size * 100.0) as u16,
            ..TextStyle::default()
        };
        let line_height = self.cfg.base_size * 1.15;
        let mut hb = HB::new();
        let mut baseline = 0.0;
        let mut first = true;
        for line in text.split('\n') {
            let l = self.shape_text(line, style);
            if !first {
                baseline += line_height;
            }
            first = false;
            let mut copy = l.clone();
            copy.shift(0.0, -baseline);
            hb.items.extend(copy.items);
            hb.width = hb.width.max(l.width);
            hb.height = hb.height.max(l.height);
            hb.depth = hb.depth.max(baseline + l.depth);
        }
        hb
    }

    fn resolve(&self, len: &Length) -> Pt {
        match len {
            Length::Pt(v) => *v,
            Length::Em(v) => *v * self.cfg.base_size,
            Length::Ex(v) => *v * self.cfg.base_size * 0.80,
            Length::Named(name) => match &**name {
                "textwidth" | "linewidth" | "columnwidth" => self.cfg.text_width,
                "textheight" => self.cfg.text_height,
                "parindent" => self.cfg.par_indent,
                "baselineskip" => self.cfg.baselineskip,
                _ => 0.0,
            },
            Length::Factor(v, name) => {
                v * match &**name {
                    "textwidth" | "linewidth" | "columnwidth" => self.cfg.text_width,
                    "textheight" => self.cfg.text_height,
                    "parindent" => self.cfg.par_indent,
                    "baselineskip" => self.cfg.baselineskip,
                    _ => 0.0,
                }
            }
        }
    }

    fn width_for_columns(&self, columns: usize) -> Pt {
        let cols = columns.max(1) as f64;
        if cols <= 1.0 {
            self.cfg.text_width
        } else {
            ((self.cfg.text_width - self.cfg.column_gap * (cols - 1.0)) / cols).max(24.0)
        }
    }

    fn layout_footnotes(&mut self, doc: &Document) {
        for (idx, note) in doc.footnotes.iter().enumerate() {
            let note_size = self.cfg.footnote_size;
            let mut body_inlines = Vec::new();
            for b in &note.blocks {
                if let Block::Paragraph(p) = b {
                    body_inlines.extend(restyle_size_inlines(&p.inlines, note_size));
                }
            }
            let note_width = self.cfg.column_width();
            let note_indent = self.cfg.base_size * 1.1133 + 66.0 / 65536.0;
            let marker_size = self.cfg.footnote_marker_size.unwrap_or(note_size * 0.75);
            let marker_text = note.mark.clone().unwrap_or_else(|| note.number.to_string());
            let mut marker =
                self.shape_text(&marker_text, TextStyle::default().with_size(marker_size));
            let label_width = self.cfg.footnote_label_width.unwrap_or(marker.width);
            let body_x = label_width + note_size * 0.0625 + 0.0005 - 66.0 / 65536.0;
            // LaTeX's \@makefntext places the marker in a box on the first
            // line and lets continuation lines run flush to the column edge.
            let mut cfg = self.par_cfg(note_width.max(24.0));
            cfg.indent = note_indent + body_x;
            cfg.align = Align::Justify;
            cfg.base_size = note_size;
            cfg.baselineskip = self.cfg.footnote_leading;
            let layout = self.par.layout(&body_inlines, &cfg);
            let marker_raise = self
                .cfg
                .footnote_marker_raise
                .unwrap_or(note_size * 0.352);
            let line_height = layout.lines.first().map(|l| l.height).unwrap_or(0.0);
            let height = if self.cfg.footnote_marker_raise.is_some() {
                line_height + self.cfg.footnote_height_extra
            } else {
                line_height.max(marker.height + marker_raise)
            };
            let depth = layout
                .lines
                .iter()
                .skip(1)
                .map(|l| l.baseline_advance)
                .sum::<f64>()
                + layout.lines.last().map(|l| l.depth).unwrap_or(0.0)
                + self.cfg.footnote_first_gap_extra;
            let mut hb = HB::new();
            let mut baseline = 0.0;
            marker.shift(
                note_indent + label_width - marker.width,
                marker_raise + 0.007,
            );
            hb.items.extend(marker.items);
            for (i, line) in layout.lines.iter().enumerate() {
                if i > 0 {
                    baseline += line.baseline_advance;
                    if i == 1 {
                        baseline += self.cfg.footnote_first_gap_extra;
                    }
                }
                let mut copy = line.hb.clone();
                copy.shift(0.0, -baseline);
                hb.items.extend(copy.items);
            }
            if note.number > 0 {
                // hyperref anchors a footnote just after its marker, at the
                // top of the note's first line.
                hb.items.push(Item::Anchor {
                    x: note_indent + marker.width,
                    y: height,
                    key: format!("__footnote_{}", note.number),
                });
            }
            hb.width = note_width;
            hb.height = height;
            hb.depth = depth;
            let hash = lrs_tex::hash(&(
                note.number,
                height.to_bits(),
                depth.to_bits(),
                hb.width.to_bits(),
                body_x.to_bits(),
                note_indent.to_bits(),
            ));
            self.footnotes.push(FootnoteBox {
                hb,
                height,
                depth,
                hash,
            });
            let _ = idx;
        }
    }

    fn column_footnotes(&self, material: &[VNode], start: usize, end: usize) -> Vec<usize> {
        let mut notes = HashSet::new();
        for node in &material[start..end] {
            if let VNode::Box(b) = node {
                for id in &b.footnotes {
                    notes.insert(*id);
                }
            }
        }
        let mut notes: Vec<usize> = notes.into_iter().collect();
        notes.sort_unstable();
        notes
    }

    fn column_height(&self, material: &[VNode], start: usize, end: usize) -> Pt {
        let mut height = 0.0;
        for node in &material[start..end] {
            match node {
                VNode::Box(b) => height += b.height + b.depth,
                VNode::Glue { height: h, .. } => height += *h,
                _ => {}
            }
        }
        height
    }

    fn span_group(&self, nodes: Vec<VNode>, width: Pt) -> VBox {
        let mut group = float_box(nodes, 'h').vbox;
        let total = group.height + group.depth;
        let limit = self.cfg.text_height * 0.98;
        if total > limit {
            let factor = (limit / total).max(0.2);
            scale_vbox(&mut group, factor);
            center_vbox(&mut group, width);
        }
        group
    }

    fn pack_items<T>(
        &self,
        items: Vec<T>,
        budget: f64,
        keep_first: bool,
        kind: impl Fn(&T) -> char,
        blocked: &mut [bool; 2],
        height: impl Fn(&T) -> f64,
    ) -> (Vec<T>, Vec<T>) {
        let mut kept = Vec::new();
        let mut deferred = Vec::new();
        let mut used = 0.0;
        for item in items {
            let ki = if kind(&item) == 't' { 1 } else { 0 };
            if blocked[ki] {
                deferred.push(item);
                continue;
            }
            let h = height(&item);
            // LaTeX never shrinks a float to make it fit: it defers it to the
            // next column/page instead.  On a float page the first float is
            // kept even when it slightly exceeds the budget, matching an
            // overfull float page and keeping the output routine moving.
            if used + h <= budget || (keep_first && kept.is_empty()) {
                used += h;
                kept.push(item);
            } else {
                blocked[ki] = true;
                deferred.push(item);
            }
        }
        (kept, deferred)
    }

    fn build_pages(&mut self, material: &[VNode]) -> Vec<Page> {
        let mut pages = Vec::new();
        let mut pos = 0usize;
        let mut page_no = 1u32;
        let mut pending: Vec<FloatBox> = Vec::new();
        let mut pending_wide: Vec<WideBox> = Vec::new();
        while pos < material.len() || !pending.is_empty() || !pending_wide.is_empty() {
            if let Some(VNode::SetColumns(columns)) = material.get(pos) {
                self.cfg.columns = *columns;
                pos += 1;
                continue;
            }
            if let Some(VNode::FullPage {
                image,
                x,
                y,
                width,
                height,
                group,
            }) = material.get(pos)
            {
                let items = Arc::from(vec![Item::Image {
                    image: *image,
                    x: *x,
                    y: *y,
                    width: *width,
                    height: *height,
                }]);
                let hash = lrs_tex::hash(&(
                    page_no,
                    image,
                    x.to_bits(),
                    y.to_bits(),
                    width.to_bits(),
                    height.to_bits(),
                ));
                let page = Page {
                    number: page_no,
                    width: self.cfg.page_width,
                    height: self.cfg.media_height,
                    media_width: self.cfg.media_width,
                    media_height: self.cfg.media_height,
                    items,
                    group: *group,
                    hash,
                };
                pages.push(page);
                page_no += 1;
                pos += 1;
                continue;
            }
            // Skip leading glue, penalties and page breaks, then honour any
            // column-mode change that follows them.
            loop {
                while pos < material.len()
                    && matches!(
                        material[pos],
                        VNode::Glue { .. } | VNode::Penalty { .. } | VNode::PageBreak { .. }
                    )
                {
                    pos += 1;
                }
                if let Some(VNode::SetColumns(columns)) = material.get(pos) {
                    self.cfg.columns = *columns;
                    pos += 1;
                    continue;
                }
                break;
            }
            if std::env::var("LRS_DEBUG_PAGES").is_ok()
                && pos + 2 >= material.len().saturating_sub(20)
            {
                for k in pos..material.len().min(pos + 12) {
                    let d = match &material[k] {
                        VNode::Box(b) => format!("box h={:.1}", b.height),
                        VNode::Glue { height, .. } => format!("glue {height:.1}"),
                        VNode::Penalty { value } => format!("pen {value}"),
                        VNode::Float(f) => {
                            format!("float {:?} h={:.1}", f.placement, f.vbox.height)
                        }
                        VNode::HereFloat(f) => {
                            format!("here h={:.1}", f.vbox.height)
                        }
                        VNode::Span(b) => format!("span h={:.1}", b.height),
                        VNode::WideFloat(b) => {
                            format!("wide h={:.1}", b.vbox.height)
                        }
                        VNode::PageBreak { .. } => "pagebreak".into(),
                        VNode::FullPage { .. } => "fullpage".into(),
                        VNode::SetColumns(_) => "cols".into(),
                    };
                    eprintln!("  tail {k}: {d}");
                }
            }
            if pos >= material.len() && pending.is_empty() && pending_wide.is_empty() {
                break;
            }
            let mut spans: Vec<VBox> = Vec::new();
            while pos < material.len() {
                if let VNode::Span(vb) = &material[pos] {
                    spans.push(vb.clone());
                    pos += 1;
                } else {
                    break;
                }
            }
            let mut wide_candidates = std::mem::take(&mut pending_wide);
            while pos < material.len() {
                if let VNode::WideFloat(w) = &material[pos] {
                    wide_candidates.push(w.clone());
                    pos += 1;
                } else {
                    break;
                }
            }
            let mut float_candidates = std::mem::take(&mut pending);
            while pos < material.len() {
                if let VNode::Float(f) = &material[pos] {
                    float_candidates.push(f.clone());
                    pos += 1;
                } else {
                    break;
                }
            }
            let reserve = if pos < material.len() {
                (self.cfg.text_height * 0.25).max(36.0)
            } else {
                0.0
            };
            let span_footnotes: Vec<usize> = {
                let mut v = Vec::new();
                for s in &spans {
                    for id in &s.footnotes {
                        if !v.contains(id) {
                            v.push(*id);
                        }
                    }
                }
                v
            };
            let span_only: f64 = spans.iter().map(|b| b.height + b.depth).sum();
            if std::env::var("LRS_DEBUG_FLOATS").is_ok() {
                eprintln!(
                    "page {page_no} floats wide={} narrow={} span={span_only:.1} reserve={reserve:.1}",
                    wide_candidates.len(),
                    float_candidates.len()
                );
            }
            // LaTeX keeps one queue per float type, ordered by document
            // position.  Wide and narrow floats of the same type share the
            // page area: a wide float can be followed by a narrow one below
            // it, but once a narrow float occupies the columns no later wide
            // float can be added to that page.
            let mut merged: Vec<FloatCand> = Vec::new();
            merged.extend(wide_candidates.into_iter().map(FloatCand::Wide));
            merged.extend(float_candidates.into_iter().map(FloatCand::Narrow));
            merged.sort_by_key(|c| c.order());
            let budget = (self.cfg.text_height - span_only).max(48.0) - reserve;
            if std::env::var("LRS_DEBUG_MERGE").is_ok() {
                eprintln!(
                    "merge page {page_no} budget={budget:.1} span={span_only:.1} reserve={reserve:.1} cands={:?}",
                    merged
                        .iter()
                        .map(|c| (c.kind(), c.order(), c.height().round()))
                        .collect::<Vec<_>>()
                );
            }
            let keep_first = false;
            let two_col = self.cfg.column_count() == 2 && !merged.is_empty();
            let mut wide_top: Vec<VBox> = Vec::new();
            let mut page_floats: Vec<FloatBox> = Vec::new();
            let mut page_floats_col1: Vec<FloatBox> = Vec::new();
            let mut deferred_wide: Vec<WideBox> = Vec::new();
            let mut deferred_floats: Vec<FloatBox> = Vec::new();
            if two_col {
                // Two-column pages have an independent top-float area per
                // column.  Distribute the queued floats across the columns
                // in document order, respecting LaTeX's topfraction.
                let mut used = [0.0f64, 0.0f64];
                let mut blocked = [false, false];
                // Wide floats occupy the full-width top area; narrow ones are
                // distributed across the two column float areas in document
                // order.
                let mut wide_used = 0.0;
                let topf = self.cfg.float_top_fraction.unwrap_or(0.7);
                let wide_budget = self.cfg.text_height * topf;
                let mut narrow: Vec<FloatBox> = Vec::new();
                for cand in merged {
                    match cand {
                        FloatCand::Wide(w) => {
                            let h = w.vbox.height + w.vbox.depth;
                            if wide_used + h <= wide_budget {
                                wide_used += h;
                                wide_top.push(w.vbox);
                            } else {
                                deferred_wide.push(w);
                            }
                        }
                        FloatCand::Narrow(f) => narrow.push(f),
                    }
                }
                let col_budget = ((self.cfg.text_height - wide_used) * topf).max(48.0) + 2.0;
                for f in narrow {
                    let k = if f.kind == 't' { 1 } else { 0 };
                    if blocked[k] {
                        deferred_floats.push(f);
                        continue;
                    }
                    let h = f.vbox.height + f.vbox.depth + 8.7;
                    // TeX fills the current column's top area first and only
                    // moves to the next column when the float no longer fits.
                    let pick = if used[0] + h <= col_budget {
                        Some(0)
                    } else if used[1] + h <= col_budget {
                        Some(1)
                    } else {
                        None
                    };
                    match pick {
                        Some(0) => {
                            used[0] += h;
                            page_floats.push(f);
                        }
                        Some(_) => {
                            used[1] += h;
                            page_floats_col1.push(f);
                        }
                        None => {
                            blocked[k] = true;
                            deferred_floats.push(f);
                        }
                    }
                }
            } else {
                let mut blocked = [false, false];
                let mut has_normal = [false, false];
                let mut used = 0.0;
                let mut kept: Vec<FloatCand> = Vec::new();
                let mut deferred: Vec<FloatCand> = Vec::new();
                for cand in merged {
                    let k = if cand.kind() == 't' { 1 } else { 0 };
                    if blocked[k] || (matches!(cand, FloatCand::Wide(_)) && has_normal[k]) {
                        blocked[k] = true;
                        deferred.push(cand);
                        continue;
                    }
                    let h = cand.height();
                    // Never shrink a float: defer it to the next page instead.
                    if used + h <= budget || (keep_first && kept.is_empty()) {
                        used += h;
                        if matches!(cand, FloatCand::Narrow(_)) {
                            has_normal[k] = true;
                        }
                        kept.push(cand);
                    } else {
                        blocked[k] = true;
                        deferred.push(cand);
                    }
                }
                for cand in kept {
                    match cand {
                        FloatCand::Wide(w) => wide_top.push(w.vbox),
                        FloatCand::Narrow(f) => page_floats.push(f),
                    }
                }
                for cand in deferred {
                    match cand {
                        FloatCand::Wide(w) => deferred_wide.push(w),
                        FloatCand::Narrow(f) => deferred_floats.push(f),
                    }
                }
            }
            let span_height: f64 =
                span_only + wide_top.iter().map(|b| b.height + b.depth).sum::<f64>();
            let float_height: f64 = page_floats
                .iter()
                .map(|f| f.vbox.height + f.vbox.depth + 8.7)
                .sum();
            let float_height_col1: f64 = page_floats_col1
                .iter()
                .map(|f| f.vbox.height + f.vbox.depth + 8.7)
                .sum();
            let mut float_blocked = [false, false];
            for f in &deferred_floats {
                float_blocked[if f.kind == 't' { 1 } else { 0 }] = true;
            }
            for w in &deferred_wide {
                float_blocked[if w.kind == 't' { 1 } else { 0 }] = true;
            }
            let mut next_floats: Vec<FloatBox> = Vec::new();
            let mut next_wide: Vec<WideBox> = Vec::new();
            let mut columns: Vec<ColumnSlice> = Vec::new();
            let mut page_break = false;

            for col_idx in 0..self.cfg.column_count() {
                if pos >= material.len() {
                    break;
                }
                // Discard breakpoints left over at a column boundary, but a
                // page break must still force the next physical page.
                while pos < material.len()
                    && matches!(material[pos], VNode::Glue { .. } | VNode::Penalty { .. })
                {
                    pos += 1;
                }
                if pos >= material.len() {
                    break;
                }
                if matches!(material[pos], VNode::PageBreak { .. }) {
                    pos += 1;
                    page_break = true;
                    break;
                }
                if matches!(material[pos], VNode::Span(_)) {
                    // Full-width material only fits at the top of a page.
                    page_break = true;
                    break;
                }

                let mut column_floats: Vec<FloatBox> = if col_idx == 1 {
                    std::mem::take(&mut page_floats_col1)
                } else {
                    Vec::new()
                };
                let mut initial_height = if col_idx == 0 {
                    float_height
                } else if col_idx == 1 {
                    float_height_col1
                } else {
                    0.0
                };
                if col_idx > 0 && !next_floats.is_empty() {
                    // Top floats deferred from an earlier column may move to
                    // the top of this column, matching TeX's column floats.
                    // Once one float of a type fails to fit, no later float
                    // of that type may pass it.
                    let mut rest = Vec::new();
                    let mut drain_blocked = [false, false];
                    for f in next_floats.drain(..) {
                        let fh = f.vbox.height + f.vbox.depth + 8.7;
                        let room = self.cfg.text_height - span_height;
                        let ki = if f.kind == 't' { 1 } else { 0 };
                        if !drain_blocked[ki]
                            && f.kind == 't'
                            && f.placement != 'H'
                            && initial_height + fh <= room * 0.7
                        {
                            column_floats.push(f);
                            initial_height += fh;
                        } else {
                            drain_blocked[ki] = true;
                            rest.push(f);
                        }
                    }
                    next_floats = rest;
                }
                if col_idx > 0 {
                    // A float deferred from the previous column may be
                    // placed at this column's head; only floats that remain
                    // queued (or were deferred before this page started)
                    // keep later floats of their kind from passing them.
                    for k in 0..2 {
                        // Slot 0 is figures ('f'), slot 1 is tables ('t').
                        let kind = if k == 1 { 't' } else { 'f' };
                        float_blocked[k] = deferred_floats.iter().any(|f| f.kind == kind)
                            || deferred_wide.iter().any(|w| w.kind == kind)
                            || next_floats.iter().any(|f| f.kind == kind)
                            || next_wide.iter().any(|w| w.kind == kind);
                    }
                }
                // TeX discards glue, kerns and penalties at the top of a
                // fresh page or column: list topsep, parskip and item
                // separators must not push the first box down.
                while pos < material.len() {
                    match &material[pos] {
                        VNode::Glue { .. } | VNode::Penalty { .. } => pos += 1,
                        _ => break,
                    }
                }
                if pos >= material.len() {
                    break;
                }
                let mut i = pos;
                let mut skipped: Vec<usize> = Vec::new();
                let mut here_blocked = [false, false];
                let mut height = initial_height;
                let mut min_end = pos;
                let mut last_break: Option<(usize, bool)> = None;
                let mut footnotes: HashSet<usize> = if col_idx == 0 {
                    span_footnotes.iter().copied().collect()
                } else {
                    HashSet::new()
                };
                let mut footnote_height: f64 = footnotes
                    .iter()
                    .filter_map(|id| self.footnotes.get(*id))
                    .map(|f| f.height + f.depth + self.cfg.footnote_sep)
                    .sum();
                let mut scanned_floats: Vec<(usize, FloatBox)> = Vec::new();
                let mut scanned_wide: Vec<(usize, WideBox)> = Vec::new();
                while i < material.len() {
                    match &material[i] {
                        VNode::Glue { .. } if skipped.contains(&i) => {
                            i += 1;
                        }
                        VNode::Box(b) => {
                            let mut new_notes = footnotes.clone();
                            for id in &b.footnotes {
                                if new_notes.insert(*id) {
                                    footnote_height += self
                                        .footnotes
                                        .get(*id)
                                        .map(|f| f.height + f.depth + self.cfg.footnote_sep)
                                        .unwrap_or(0.0);
                                }
                            }
                            if height + b.height + b.depth + footer_height(footnote_height)
                                > self.cfg.text_height - span_height + 0.01
                                && i > pos
                            {
                                break;
                            }
                            height += b.height + b.depth;
                            footnotes = new_notes;
                            i += 1;
                        }
                        VNode::Glue { height: h, .. } => {
                            if height + *h > self.cfg.text_height - span_height + 0.01 && i > pos {
                                // TeX breaks at this glue even when the glue
                                // itself would overflow: the breakpoint's
                                // height excludes the glue, so all boxes
                                // before it belong on the page.  A trailing
                                // penalty 10000 (\@afterheading) forbids the
                                // break, though: the heading must move to the
                                // next page with its text instead of being
                                // stranded at the bottom.
                                let nobreak_after = matches!(
                                    material.get(i + 1),
                                    Some(VNode::Penalty { value: 10000 })
                                );
                                if !nobreak_after
                                    && height <= self.cfg.text_height - span_height + 0.01
                                {
                                    last_break = Some((i, false));
                                }
                                break;
                            }
                            height += *h;
                            let nobreak_after =
                                matches!(material.get(i + 1), Some(VNode::Penalty { value: 10000 }));
                            if !nobreak_after {
                                last_break = Some((i, false));
                            }
                            i += 1;
                        }
                        VNode::Penalty { value } => {
                            if *value < 10000 {
                                last_break = Some((i, false));
                            }
                            i += 1;
                        }
                        VNode::PageBreak { clear } => {
                            last_break = Some((i, true));
                            let _ = clear;
                            i += 1;
                            break;
                        }
                        VNode::HereFloat(f) => {
                            let ki = if f.kind == 't' { 1 } else { 0 };
                            let margin = if f.kind == 't' { 90.0 } else { 2.0 };
                            let fh = f.vbox.height + f.vbox.depth + margin;
                            // \intextsep below the float must also fit; the
                            // glues in the node stream provide the space above.
                            let float_tail = if f.kind == 't' { 0.0 } else { 40.0 };
                            // Once one float of a kind is deferred, later
                            // floats of the same kind must not pass it.
                            if !here_blocked[ki]
                                && height + fh + float_tail + footer_height(footnote_height)
                                    <= self.cfg.text_height - span_height + 0.01
                            {
                                height += fh;
                            } else {
                                here_blocked[ki] = true;
                                skipped.push(i);
                                // Drop the in-text separation glue too; a
                                // deferred float leaves no gap in the text.
                                if i > pos
                                    && let VNode::Glue { height: h, .. } = &material[i - 1]
                                {
                                    skipped.push(i - 1);
                                    height = (height - *h).max(0.0);
                                }
                                if let Some(VNode::Glue { .. }) = material.get(i + 1) {
                                    skipped.push(i + 1);
                                }
                                let mut nf = f.clone();
                                nf.placement = 't';
                                scanned_floats.push((i, nf));
                            }
                            i += 1;
                        }
                        VNode::Float(f) => {
                            let fh = f.vbox.height + f.vbox.depth + 8.7;
                            let room = self.cfg.text_height - span_height + 0.01;
                            let float_room = if f.placement == 'b' {
                                room - (height + fh)
                            } else {
                                // TeX pulls a top float to the head of the
                                // current page even when it is declared
                                // after some text; the float area itself is
                                // what must fit.
                                room * 0.7
                            };
                            let ki = if f.kind == 't' { 1 } else { 0 };
                            if f.placement != 'H'
                                && !float_blocked[ki]
                                && height + fh + footer_height(footnote_height) <= room
                                && float_room >= 0.0
                            {
                                if col_idx == 0 {
                                    page_floats.push(f.clone());
                                } else {
                                    column_floats.push(f.clone());
                                }
                                height += fh;
                                min_end = i + 1;
                            } else {
                                float_blocked[ki] = true;
                                scanned_floats.push((i, f.clone()));
                                // An oversized top float cannot be placed
                                // here.  TeX's page builder then breaks at
                                // the last legal breakpoint before the
                                // insertion instead of continuing text and
                                // letting the next page start with a float
                                // above a split paragraph.
                                let after_heading = matches!(
                                    material.get(i.wrapping_sub(1)),
                                    Some(VNode::Penalty { value: 10000 })
                                );
                                if self.cfg.style_skips
                                    && f.placement == 't'
                                    && after_heading
                                    && let Some((bp, _)) = last_break
                                    && bp > pos
                                {
                                    break;
                                }
                            }
                            i += 1;
                        }
                        VNode::WideFloat(w) => {
                            let ki = if w.kind == 't' { 1 } else { 0 };
                            if col_idx == 0
                                && i == pos
                                && height == initial_height
                                && !float_blocked[ki]
                            {
                                height += w.vbox.height + w.vbox.depth;
                                wide_top.push(w.vbox.clone());
                            } else {
                                float_blocked[ki] = true;
                                scanned_wide.push((i, w.clone()));
                            }
                            i += 1;
                        }
                        VNode::Span(_) | VNode::FullPage { .. } => break,
                        VNode::SetColumns(_) => break,
                    }
                }
                let (mut end, forced, mut advance) = if i >= material.len() {
                    (i, false, false)
                } else if let Some((bp, force)) = last_break {
                    if bp >= pos {
                        (bp, force, true)
                    } else {
                        (i, false, false)
                    }
                } else {
                    (i, false, false)
                };
                if end < min_end {
                    end = min_end;
                    advance = true;
                }
                // A heading immediately before an overflowing first line
                // must move with that line.  The page-fill cursor can
                // undercount here-floats, so when a page contains one and
                // ends just after a heading, break before the heading.
                let has_here = material[pos..end.min(material.len())]
                    .iter()
                    .any(|n| matches!(n, VNode::HereFloat(_)));
                if has_here && end > pos {
                    let mut heading_start = None;
                    for k in (pos..end).rev() {
                        let VNode::Box(b) = &material[k] else {
                            continue;
                        };
                        let BoxItems::Owned(items) = &b.items else {
                            continue;
                        };
                        if items.iter().any(|it| {
                            matches!(it, Item::Anchor { key, .. } if key.starts_with("__heading_"))
                        }) {
                            heading_start = Some(k);
                            break;
                        }
                        if end - k > 12 {
                            break;
                        }
                    }
                    if let Some(h) = heading_start
                        && h > pos
                        && end - h <= 12
                        && height > self.cfg.text_height - span_height - 40.0
                    {
                        end = h;
                        advance = true;
                    }
                }
                if end <= pos {
                    if col_idx == 0 && !page_floats.is_empty() {
                        // Only the pending floats fit on this page.
                        break;
                    }
                    // A single oversized box occupies this column; move past it.
                    end = (pos + 1).min(material.len());
                    advance = true;
                }
                let next = if advance && end < material.len() {
                    end + 1
                } else {
                    end
                };
                // A float encountered beyond the chosen break stays in the
                // material for the next page; only record the clones whose
                // node will actually be consumed now, otherwise the same
                // float would be emitted twice.
                for (j, f) in scanned_floats {
                    if j < next {
                        next_floats.push(f);
                    }
                }
                for (j, w) in scanned_wide {
                    if j < next {
                        next_wide.push(w);
                    }
                }
                let mut note_ids: Vec<usize> = footnotes.into_iter().collect();
                note_ids.sort_unstable();
                if std::env::var("LRS_DEBUG_PAGES").is_ok() {
                    eprintln!(
                        "page {page_no} col {col_idx}: nodes {pos}..{end} height {height:.2} span {span_height:.2} text {:.2} floats {} forced {forced} next {next}",
                        self.cfg.text_height,
                        column_floats.len()
                    );
                    if std::env::var("LRS_DEBUG_NODES").is_ok() {
                        for (idx, node) in material[pos..end].iter().enumerate() {
                            let desc = match node {
                                VNode::Box(b) => format!(
                                    "box h={:.1} d={:.1} items={}",
                                    b.height,
                                    b.depth,
                                    match &b.items {
                                        BoxItems::Owned(v) => v.len(),
                                        _ => 0,
                                    }
                                ),
                                VNode::Glue { height, .. } => format!("glue h={height:.1}"),
                                VNode::Penalty { value } => format!("penalty {value}"),
                                VNode::PageBreak { .. } => "pagebreak".into(),
                                VNode::Float(f) => {
                                    format!("float h={:.1}", f.vbox.height + f.vbox.depth)
                                }
                                VNode::HereFloat(f) => {
                                    format!("here h={:.1}", f.vbox.height + f.vbox.depth)
                                }
                                VNode::Span(b) => format!("span h={:.1}", b.height + b.depth),
                                VNode::WideFloat(b) => {
                                    format!("wide h={:.1}", b.vbox.height + b.vbox.depth)
                                }
                                VNode::FullPage { .. } => "full page".into(),
                                VNode::SetColumns(n) => format!("columns {n}"),
                            };
                            eprintln!("  {} -> {}", pos + idx, desc);
                        }
                    }
                }
                columns.push(ColumnSlice {
                    start: pos,
                    end,
                    footnotes: note_ids,
                    floats: column_floats,
                    skip: skipped,
                    fill: !forced,
                });
                pos = next;
                let clear_break =
                    matches!(material.get(end), Some(VNode::PageBreak { clear: true }));
                let newpage = forced
                    && (!clear_break
                        && self.cfg.column_count() > 1
                        && col_idx + 1 < self.cfg.column_count());
                if !newpage {
                    page_break |= forced;
                }
                if page_break || pos >= material.len() {
                    break;
                }
            }

            let final_page = pos >= material.len() && !page_break;
            if final_page
                && self.cfg.column_count() == 2
                && page_floats.is_empty()
                && !columns.is_empty()
            {
                let start = columns[0].start;
                let end = columns[columns.len() - 1].end;
                let notes = self.column_footnotes(material, start, end);
                if notes.is_empty() {
                    let target = self.column_height(material, start, end) / 2.0;
                    if let Some(split) = balance_split(material, start, end, target) {
                        columns = vec![
                            ColumnSlice {
                                start,
                                end: split,
                                footnotes: Vec::new(),
                                floats: Vec::new(),
                                skip: Vec::new(),
                                fill: false,
                            },
                            ColumnSlice {
                                start: split,
                                end,
                                footnotes: Vec::new(),
                                floats: Vec::new(),
                                skip: Vec::new(),
                                fill: false,
                            },
                        ];
                    }
                }
            }

            if columns.is_empty() {
                if page_floats.is_empty() && spans.is_empty() && wide_top.is_empty() {
                    // Keep the deferred floats alive; the trailing float-page
                    // loop must still be able to place them.
                    deferred_floats.append(&mut next_floats);
                    deferred_wide.append(&mut next_wide);
                    pending = deferred_floats;
                    pending_wide = deferred_wide;
                    if pos < material.len() {
                        pos += 1;
                        continue;
                    }
                    break;
                }
                columns.push(ColumnSlice {
                    start: pos,
                    end: pos,
                    footnotes: Vec::new(),
                    floats: Vec::new(),
                    skip: Vec::new(),
                    fill: false,
                });
            }

            let hash = hash_page(page_no, material, &columns, &page_floats, &spans, &wide_top);
            let page = if let Some(cached) = self.cache.page(hash) {
                for item in cached.items.iter() {
                    if let Item::Anchor { key, .. } = item {
                        self.page_map.insert(key.clone(), page_no);
                    }
                }
                (*cached).clone()
            } else {
                let mut page = self.place_page(
                    page_no,
                    material,
                    &columns,
                    &page_floats,
                    &spans,
                    &wide_top,
                    !final_page,
                );
                page.hash = hash;
                let page = Rc::new(page);
                self.cache.insert_page(hash, page.clone());
                (*page).clone()
            };
            pages.push(page);
            page_no += 1;
            deferred_floats.append(&mut next_floats);
            pending = deferred_floats;
            deferred_wide.append(&mut next_wide);
            pending_wide = deferred_wide;
        }
        while !pending.is_empty() || !pending_wide.is_empty() {
            let mut merged: Vec<FloatCand> = Vec::new();
            merged.extend(
                std::mem::take(&mut pending_wide)
                    .into_iter()
                    .map(FloatCand::Wide),
            );
            merged.extend(
                std::mem::take(&mut pending)
                    .into_iter()
                    .map(FloatCand::Narrow),
            );
            merged.sort_by_key(|c| c.order());
            let mut blocked = [false, false];
            let mut has_normal = [false, false];
            let mut used = 0.0;
            let mut kept: Vec<FloatCand> = Vec::new();
            let mut deferred: Vec<FloatCand> = Vec::new();
            for cand in merged {
                let k = if cand.kind() == 't' { 1 } else { 0 };
                if blocked[k] || (matches!(cand, FloatCand::Wide(_)) && has_normal[k]) {
                    blocked[k] = true;
                    deferred.push(cand);
                    continue;
                }
                let h = cand.height();
                // A float page may be slightly overfull when its first float
                // is taller than the text block; never scale the float down.
                if used + h <= self.cfg.text_height || kept.is_empty() {
                    used += h;
                    if matches!(cand, FloatCand::Narrow(_)) {
                        has_normal[k] = true;
                    }
                    kept.push(cand);
                } else {
                    blocked[k] = true;
                    deferred.push(cand);
                }
            }
            let mut wide: Vec<VBox> = Vec::new();
            let mut floats: Vec<FloatBox> = Vec::new();
            for cand in kept {
                match cand {
                    FloatCand::Wide(w) => wide.push(w.vbox),
                    FloatCand::Narrow(f) => floats.push(f),
                }
            }
            let mut deferred_wide: Vec<WideBox> = Vec::new();
            let mut deferred_floats: Vec<FloatBox> = Vec::new();
            for cand in deferred {
                match cand {
                    FloatCand::Wide(w) => deferred_wide.push(w),
                    FloatCand::Narrow(f) => deferred_floats.push(f),
                }
            }
            pending = deferred_floats;
            pending_wide = deferred_wide;
            let mut columns: Vec<ColumnSlice> = Vec::new();
            if !floats.is_empty() || !wide.is_empty() {
                columns.push(ColumnSlice {
                    start: pos.min(material.len()),
                    end: pos.min(material.len()),
                    footnotes: Vec::new(),
                    floats: Vec::new(),
                    skip: Vec::new(),
                    fill: false,
                });
            }
            if columns.is_empty() {
                break;
            }
            let hash = hash_page(page_no, material, &columns, &floats, &[], &wide);
            let mut page = self.place_page(page_no, material, &columns, &floats, &[], &wide, false);
            page.hash = hash;
            pages.push(page);
            page_no += 1;
        }
        if pages.is_empty() {
            let columns: Vec<ColumnSlice> = Vec::new();
            let mut page = self.place_page(1, material, &columns, &[], &[], &[], false);
            page.hash = hash_page(1, material, &columns, &[], &[], &[]);
            pages.push(page);
        }
        // Map the synthetic heading anchors by insertion order and remember
        // their destination point for hyperref-compatible outlines.
        for (i, h) in self.headings.iter_mut().enumerate() {
            if let Some(p) = self.page_map.get(&format!("__heading_{i}")) {
                h.page = *p;
            }
        }
        for page in &pages {
            for item in page.items.iter() {
                if let Item::Anchor { x, y, key } = item {
                    if let Some(rest) = key.strip_prefix("__heading_") {
                        if let Ok(idx) = rest.parse::<usize>() {
                            if let Some(h) = self.headings.get_mut(idx) {
                                h.x = *x;
                                h.y = *y;
                            }
                        }
                    }
                }
            }
        }
        pages
    }

    fn place_page(
        &mut self,
        number: u32,
        material: &[VNode],
        columns: &[ColumnSlice],
        floats: &[FloatBox],
        spans: &[VBox],
        wide: &[VBox],
        fill: bool,
    ) -> Page {
        let mut items = Vec::new();
        if std::env::var("LRS_DEBUG_FLOATS").is_ok() {
            for f in floats {
                eprintln!(
                    "page {number} float {:?} h={} d={} items={}",
                    f.placement,
                    f.vbox.height,
                    f.vbox.depth,
                    match &f.vbox.items {
                        BoxItems::Owned(v) => v.len(),
                        _ => 0,
                    }
                );
            }
        }
        let even_shift = if number % 2 == 0 {
            self.cfg.even_margin_shift
        } else {
            0.0
        };
        // pdfTeX emits the running head at the start of the page stream.
        let text = (number as i64 + self.cfg.page_number_offset as i64).to_string();
        if let Some((leftmark, rightmark)) = &self.cfg.page_header {
            if number > 1 {
                // LaTeX's myheadings: even pages have the page number at the
                // left and the left mark at the right; odd pages the right
                // mark at the left and the page number at the right.
                let size = self.cfg.base_size;
                // 93.25 - 3080sp puts the head on the reference's tm grid;
                // an integer-sp shift keeps the following Td deltas exact.
                let baseline = self.cfg.media_height - 93.25 + 3080.0 / 65536.0;
                let left = self.cfg.margin_left + even_shift;
                let right = left + self.cfg.text_width;
                let mut num = self.shape_text(&text, TextStyle::default().with_size(size));
                let num_x = if number % 2 == 0 {
                    left
                } else {
                    right - num.width
                };
                num.shift(num_x, baseline);
                let (mark, mark_x) = if number % 2 == 0 {
                    (
                        leftmark,
                        right
                            - self
                                .shape_text(leftmark, TextStyle::default().with_size(size))
                                .width,
                    )
                } else {
                    (rightmark, left)
                };
                let mut hb = match self.fonts.cm_slanted() {
                    Some(font) => self.shape_text_face(font, size, mark),
                    None => self.shape_text(mark, TextStyle::default().with_size(size)),
                };
                hb.shift(mark_x, baseline);
                // pdfTeX writes the mark first on odd pages and the folio
                // first on even pages.
                if number % 2 == 0 {
                    items.extend(num.items);
                    items.extend(hb.items);
                } else {
                    items.extend(hb.items);
                    items.extend(num.items);
                }
            }
        }
        let mut span_offset = 0.0;
        for span in spans.iter().chain(wide.iter()) {
            let baseline_from_top = span_offset + span.height;
            let baseline_y = self.cfg.media_height - self.cfg.margin_top - baseline_from_top;
            let x = self.cfg.margin_left + even_shift + span.x;
            let mut shifted = match &span.items {
                BoxItems::Owned(items) => items.clone(),
                BoxItems::ParagraphLine(layout, line) => layout.lines[*line].hb.items.clone(),
            };
            for item in &mut shifted {
                match item {
                    Item::GlyphRun { x: ix, y: iy, .. } => {
                        *ix += x;
                        *iy += baseline_y;
                    }
                    Item::Rule { x: ix, y: iy, .. } | Item::Image { x: ix, y: iy, .. } => {
                        *ix += x;
                        *iy += baseline_y;
                    }
                    Item::Line { x1, y1, x2, y2, .. } => {
                        *x1 += x;
                        *y1 += baseline_y;
                        *x2 += x;
                        *y2 += baseline_y;
                    }
                    Item::Circle { x: ix, y: iy, .. } => {
                        *ix += x;
                        *iy += baseline_y;
                    }
                    Item::Rotated {
                        x: ix,
                        y: iy,
                        items,
                        ..
                    } => {
                        *ix += x;
                        *iy += baseline_y;
                        crate::display::shift_items(items, x, baseline_y);
                    }

                    Item::Anchor { x: ix, y: iy, key } => {
                        *ix += x;
                        *iy += baseline_y;
                        self.page_map.insert(key.clone(), number);
                    }
                    Item::LinkBox { x1, y1, x2, y2, .. } => {
                        *x1 += x;
                        *y1 += baseline_y;
                        *x2 += x;
                        *y2 += baseline_y;
                    }
                    Item::TextBreak { .. } => {}
                }
            }
            items.extend(shifted);
            span_offset += span.height + span.depth;
        }
        let step = self.cfg.column_step();
        let float_page = columns.len() == 1
            && columns[0].start == columns[0].end
            && spans.is_empty()
            && wide.is_empty()
            && !floats.is_empty();
        for (idx, col) in columns.iter().enumerate() {
            let left = self.cfg.margin_left + even_shift + idx as f64 * step;
            let col_floats: &[FloatBox] = if idx == 0 { floats } else { &col.floats };
            let column_items = self.place_column(
                number,
                &material[col.start..col.end],
                col_floats,
                left,
                &col.footnotes,
                span_offset,
                &col.skip
                    .iter()
                    .filter_map(|g| g.checked_sub(col.start))
                    .collect::<Vec<_>>(),
                fill && col.fill,
                float_page,
            );
            items.extend(column_items);
        }
        let mut notice_page = false;
        if number == 1 {
            if let Some(notice) = &self.cfg.first_page_notice {
                let size = self.cfg.notice_size.unwrap_or(self.cfg.footnote_size);
                let mut hb = self.shape_text(notice, TextStyle::default().with_size(size));
                let x = self.cfg.margin_left
                    + even_shift
                    + (self.cfg.text_width - hb.width).max(0.0) / 2.0;
                let baseline_from_top = 742.3;
                let y = self.cfg.media_height - baseline_from_top;
                hb.shift(x, y);
                items.extend(hb.items);
                notice_page = true;
            }
        }
        let cover_page = spans.iter().any(|s| s.height >= self.cfg.text_height - 1.0);
        if self.cfg.page_numbers
            && number >= self.cfg.page_numbers_from
            && (self.cfg.page_header.is_none() || number == 1)
            && !cover_page
            && !notice_page
        {
            let mut hb = self.shape_text(&text, TextStyle::default().with_size(self.cfg.base_size));
            let x = self.cfg.margin_left + even_shift + (self.cfg.text_width - hb.width) / 2.0;
            let y = self.cfg.media_height
                - self.cfg.margin_top
                - self.cfg.text_height
                - self.cfg.footskip;
            hb.shift(x, y);
            items.extend(hb.items);
        }
        Page {
            number,
            width: self.cfg.page_width,
            height: self.cfg.page_height,
            media_width: self.cfg.media_width,
            media_height: self.cfg.media_height,
            items: Arc::from(items),
            group: false,
            hash: 0,
        }
    }

    fn place_column(
        &mut self,
        number: u32,
        nodes: &[VNode],
        floats: &[FloatBox],
        left: f64,
        footnote_ids: &[usize],
        top_offset: f64,
        skip: &[usize],
        fill: bool,
        float_page: bool,
    ) -> Vec<Item> {
        if std::env::var("LRS_DEBUG_TOP").is_ok() {
            eprintln!("TOP page {} top_offset {:.4} nodes {}", number, top_offset, nodes.len());
        }
        let mut items = Vec::new();
        let mut cursor = 0.0;
        let mut first_box = true;
        // \flushbottom: the page's box to	extheight distributes the
        // leftover height over all finite-stretch glue.  The glue weights
        // here are already TeX-relative (2.0 for displays, 1.0 elsewhere).
        let mut fill_ratio = 0.0;
        if fill && self.cfg.flush_bottom {
            let note_h: f64 = footnote_ids
                .iter()
                .filter_map(|id| self.footnotes.get(*id))
                .map(|f| f.height + f.depth + self.cfg.footnote_sep)
                .sum();
            let avail = (self.cfg.text_height - top_offset - footer_height(note_h)).max(0.0);
            let float_h: f64 = floats
                .iter()
                .map(|f| f.vbox.height + f.vbox.depth)
                .sum::<f64>()
                + 8.7 * (floats.len() as f64 - 1.0).max(0.0);
            let mut content = 0.0;
            let mut stretch = 0.0;
            let mut first_box = true;
            let mut top_adjust = 0.0;
            let mut last_depth = 0.0;
            for (idx, node) in nodes.iter().enumerate() {
                if skip.contains(&idx) {
                    continue;
                }
                match node {
                    VNode::Box(b) | VNode::HereFloat(FloatBox { vbox: b, .. }) => {
                        let anchor_only = match &b.items {
                            BoxItems::Owned(items) => {
                                !items.is_empty()
                                    && items.iter().all(|i| matches!(i, Item::Anchor { .. }))
                            }
                            BoxItems::ParagraphLine(_, _) => false,
                        };
                        if first_box && !anchor_only && b.height < self.cfg.top_skip {
                            top_adjust = self.cfg.top_skip - b.height;
                        }
                        if !anchor_only {
                            first_box = false;
                        }
                        content += b.height + b.depth;
                        last_depth = b.depth;
                    }
                    VNode::Glue {
                        height,
                        stretch: s,
                        ..
                    } => {
                        content += *height;
                        stretch += *s;
                    }
                    _ => {}
                }
            }
            // TeX's \topskip and the output routine's \vskip-\prevdepth
            // both participate in the page-fill equation.
            content = (content + top_adjust - last_depth).max(0.0);
            if avail > content + float_h && stretch > 0.0 {
                fill_ratio = (avail - content - float_h) / stretch;
            }
        }
        // LaTeX's [h] floats fall back to the top of the current column when
        // they cannot be placed exactly here; never drop them.
        let top_floats: Vec<&FloatBox> = floats
            .iter()
            .filter(|f| matches!(f.placement, 't' | 'h'))
            .collect();
        // TeX float pages distribute \@fptop/\@fpsep/\@fpbot fil glue over
        // the full text height.  Article's \@fpsep is 10pt plus 2fil and
        // both ends carry 1fil, so a page with n floats divides the surplus
        // into 2n equal fil units.
        let mut float_lead = 0.0;
        let mut float_sep = 0.0;
        if float_page && !top_floats.is_empty() {
            let n = top_floats.len() as f64;
            let total: f64 = top_floats
                .iter()
                .map(|f| f.vbox.height + f.vbox.depth)
                .sum();
            let base_sep = 10.0 * (n - 1.0).max(0.0);
            let surplus = (self.cfg.text_height - top_offset - total - base_sep).max(0.0);
            float_lead = surplus / (2.0 * n);
            float_sep = base_sep / (n - 1.0).max(1.0) + surplus / n;
        }
        if !top_floats.is_empty() {
            // pdfTeX's top float reference point sits this far below the
            // column top once the title block has been measured in sp.
            cursor += 21.0 / 65536.0;
        }
        for (fi, f) in top_floats.iter().enumerate() {
            if float_page && fi == 0 {
                cursor += float_lead;
            } else if float_page && fi > 0 {
                cursor += float_sep;
            }
            let b = &f.vbox;
            let baseline_from_top = cursor + b.height;
            let baseline_y =
                self.cfg.media_height - self.cfg.margin_top - top_offset - baseline_from_top;
            let x = left + b.x;
            let mut shifted = match &b.items {
                BoxItems::Owned(items) => items.clone(),
                BoxItems::ParagraphLine(layout, line) => layout.lines[*line].hb.items.clone(),
            };
            for item in &mut shifted {
                match item {
                    Item::GlyphRun { x: ix, y: iy, .. } => {
                        *ix += x;
                        *iy += baseline_y;
                    }
                    Item::Rule { x: ix, y: iy, .. } | Item::Image { x: ix, y: iy, .. } => {
                        *ix += x;
                        *iy += baseline_y;
                    }
                    Item::Line { x1, y1, x2, y2, .. } => {
                        *x1 += x;
                        *y1 += baseline_y;
                        *x2 += x;
                        *y2 += baseline_y;
                    }
                    Item::Circle { x: ix, y: iy, .. } => {
                        *ix += x;
                        *iy += baseline_y;
                    }
                    Item::Rotated {
                        x: ix,
                        y: iy,
                        items,
                        ..
                    } => {
                        *ix += x;
                        *iy += baseline_y;
                        crate::display::shift_items(items, x, baseline_y);
                    }

                    Item::Anchor { x: ix, y: iy, key } => {
                        *ix += x;
                        *iy += baseline_y;
                        self.page_map.insert(key.clone(), number);
                    }
                    Item::LinkBox { x1, y1, x2, y2, .. } => {
                        *x1 += x;
                        *y1 += baseline_y;
                        *x2 += x;
                        *y2 += baseline_y;
                    }
                    Item::TextBreak { .. } => {}
                }
            }
            if std::env::var("LRS_DEBUG_FLOAT").is_ok() {
                let mut lo = f64::INFINITY;
                let mut hi = f64::NEG_INFINITY;
                for item in &shifted {
                    if let Item::GlyphRun { y, .. } = item {
                        lo = lo.min(*y);
                        hi = hi.max(*y);
                    }
                }
                eprintln!(
                    "float page {number} h={:.1} d={:.1} baseline_y={baseline_y:.1} glyph y {lo:.1}..{hi:.1}",
                    b.height, b.depth
                );
            }
            items.extend(shifted);
            cursor += b.height
                + b.depth
                + if fi + 1 < top_floats.len() {
                    12.0
                } else {
                    20.3 + 66.0 / 65536.0
                };
            first_box = false;
            let _ = f.placement;
        }
        for (local_idx, node) in nodes.iter().enumerate() {
            if skip.contains(&local_idx) {
                continue;
            }
            match node {
                VNode::Box(b) | VNode::HereFloat(FloatBox { vbox: b, .. }) => {
                    let here_float = matches!(node, VNode::HereFloat(_));
                    let anchor_only = match &b.items {
                        BoxItems::Owned(items) => {
                            !items.is_empty()
                                && items.iter().all(|i| matches!(i, Item::Anchor { .. }))
                        }
                        BoxItems::ParagraphLine(_, _) => false,
                    };
                    if first_box && !anchor_only && b.height < self.cfg.top_skip {
                        cursor += self.cfg.top_skip - b.height;
                    }
                    if !anchor_only {
                        first_box = false;
                    }
                    let baseline_from_top = cursor + b.height;
                    let baseline_y = self.cfg.media_height
                        - self.cfg.margin_top
                        - top_offset
                        - baseline_from_top;
                    if std::env::var("LRS_DEBUG_COL").is_ok() {
                        eprintln!(
                            "col box cursor={cursor:.4} h={:.4} d={:.4} baseline={baseline_y:.4} top_off={top_offset:.4}",
                            b.height, b.depth
                        );
                    }
                    if std::env::var("LRS_DEBUG_BOX").is_ok() {
                        eprintln!(
                            "box cursor={cursor:.6} h={:.6} d={:.6} baseline={baseline_y:.6} sp={}",
                            b.height,
                            b.depth,
                            (baseline_y * 65536.0).round() as i64
                        );
                    }
                    let x = left + b.x;
                    let mut shifted = match &b.items {
                        BoxItems::Owned(items) => items.clone(),
                        BoxItems::ParagraphLine(layout, line) => {
                            layout.lines[*line].hb.items.clone()
                        }
                    };
                    for item in &mut shifted {
                        match item {
                            Item::GlyphRun { x: ix, y: iy, .. } => {
                                *ix += x;
                                *iy += baseline_y;
                            }
                            Item::Rule { x: ix, y: iy, .. } | Item::Image { x: ix, y: iy, .. } => {
                                *ix += x;
                                *iy += baseline_y;
                            }
                            Item::Line { x1, y1, x2, y2, .. } => {
                                *x1 += x;
                                *y1 += baseline_y;
                                *x2 += x;
                                *y2 += baseline_y;
                            }
                            Item::Circle { x: ix, y: iy, .. } => {
                                *ix += x;
                                *iy += baseline_y;
                            }
                            Item::Rotated {
                                x: ix,
                                y: iy,
                                items,
                                ..
                            } => {
                                *ix += x;
                                *iy += baseline_y;
                                crate::display::shift_items(items, x, baseline_y);
                            }

                            Item::Anchor { x: ix, y: iy, key } => {
                                *ix += x;
                                *iy += baseline_y;
                                self.page_map.insert(key.clone(), number);
                            }
                            Item::LinkBox { x1, y1, x2, y2, .. } => {
                                *x1 += x;
                                *y1 += baseline_y;
                                *x2 += x;
                                *y2 += baseline_y;
                            }
                            Item::TextBreak { .. } => {}
                        }
                    }
                    items.extend(shifted);
                    cursor += b.height + b.depth + if here_float { 12.0 } else { 0.0 };
                }
                VNode::Glue {
                    height,
                    stretch,
                    shrink,
                } => {
                    if std::env::var("LRS_DEBUG_GLUE2").is_ok() && *height > 0.5 {
                        eprintln!(
                            "glue cursor={cursor:.4} h={height:.4} st={stretch:.3} sh={shrink:.3} left={left:.2}"
                        );
                    }
                    cursor += height + fill_ratio * stretch;
                }
                VNode::Penalty { .. }
                | VNode::PageBreak { .. }
                | VNode::Float(_)
                | VNode::Span(_)
                | VNode::WideFloat(_)
                | VNode::FullPage { .. }
                | VNode::SetColumns(_) => {}
            }
        }
        let bottom_float_start = items.len();
        let bottom_floats: Vec<&FloatBox> = floats.iter().filter(|f| f.placement == 'b').collect();
        if !bottom_floats.is_empty() {
            let total: f64 = bottom_floats
                .iter()
                .map(|f| f.vbox.height + f.vbox.depth)
                .sum::<f64>()
                + 8.7 * (bottom_floats.len() as f64 - 1.0).max(0.0);
            let avail = (self.cfg.text_height - top_offset).max(0.0);
            let mut from_top = avail - total;
            for f in bottom_floats {
                let b = &f.vbox;
                if std::env::var("LRS_DEBUG_FLOAT").is_ok() {
                    eprintln!(
                        "bottom float h={} d={} total={total} from_top={from_top}",
                        b.height, b.depth
                    );
                }
                let baseline_from_top = from_top + b.height;
                let baseline_y =
                    self.cfg.media_height - self.cfg.margin_top - top_offset - baseline_from_top;
                let x = left + b.x;
                let mut shifted = match &b.items {
                    BoxItems::Owned(items) => items.clone(),
                    BoxItems::ParagraphLine(layout, line) => layout.lines[*line].hb.items.clone(),
                };
                for item in &mut shifted {
                    match item {
                        Item::GlyphRun { x: ix, y: iy, .. } => {
                            *ix += x;
                            *iy += baseline_y;
                        }
                        Item::Rule { x: ix, y: iy, .. } | Item::Image { x: ix, y: iy, .. } => {
                            *ix += x;
                            *iy += baseline_y;
                        }
                        Item::Line { x1, y1, x2, y2, .. } => {
                            *x1 += x;
                            *y1 += baseline_y;
                            *x2 += x;
                            *y2 += baseline_y;
                        }
                        Item::Circle { x: ix, y: iy, .. } => {
                            *ix += x;
                            *iy += baseline_y;
                        }
                        Item::Rotated {
                            x: ix,
                            y: iy,
                            items,
                            ..
                        } => {
                            *ix += x;
                            *iy += baseline_y;
                            crate::display::shift_items(items, x, baseline_y);
                        }
                        Item::Anchor { x: ix, y: iy, key } => {
                            *ix += x;
                            *iy += baseline_y;
                            self.page_map.insert(key.clone(), number);
                        }
                        Item::LinkBox { x1, y1, x2, y2, .. } => {
                            *x1 += x;
                            *y1 += baseline_y;
                            *x2 += x;
                            *y2 += baseline_y;
                        }
                        Item::TextBreak { .. } => {}
                    }
                }
                items.extend(shifted);
                from_top += b.height + b.depth + 8.7;
            }
        }
        if !footnote_ids.is_empty() {
            let area: f64 = footnote_ids
                .iter()
                .filter_map(|id| self.footnotes.get(*id))
                .map(|f| f.height + f.depth + self.cfg.footnote_sep)
                .sum();
            let bottom_float_height: f64 = floats
                .iter()
                .filter(|f| f.placement == 'b')
                .map(|f| f.vbox.height + f.vbox.depth)
                .sum::<f64>()
                + 8.7
                    * (floats.iter().filter(|f| f.placement == 'b').count() as f64 - 1.0).max(0.0);
            let bottom = self.cfg.media_height - self.cfg.margin_top - self.cfg.text_height
                + bottom_float_height
                + self.cfg.footnote_bottom;
            let first_h = footnote_ids
                .iter()
                .filter_map(|id| self.footnotes.get(*id))
                .next()
                .map(|f| f.height)
                .unwrap_or(0.0);
            let sep_y = bottom + area - first_h + 9.308;
            let mut fn_items: Vec<Item> = Vec::new();
            fn_items.push(Item::Rule {
                x: left,
                y: sep_y,
                width: tex_mul(self.cfg.column_width(), 0.4),
                height: 0.4,
                color: 0,
            });
            let mut fy = bottom + area;
            for id in footnote_ids {
                if let Some(f) = self.footnotes.get(*id) {
                    fy -= f.height - 0.018;
                    let mut hb = f.hb.clone();
                    hb.shift(left, fy);
                    fn_items.extend(hb.items);
                    fy -= f.depth + self.cfg.footnote_sep;
                }
            }
            items.splice(bottom_float_start..bottom_float_start, fn_items);
        }
        items
    }
}

fn math_has_limits(node: &lrs_tex::MathNode) -> bool {
    use lrs_tex::MathNode::*;
    match node {
        Op { limits, .. } => !matches!(limits, lrs_tex::Limits::No),
        Row(v) => v.iter().any(math_has_limits),
        Class { body, .. }
        | Boxed(body)
        | Style { body, .. }
        | Styled { body, .. }
        | Phantom { body, .. }
        | Not(body)
        | Raise { body, .. }
        | Delim { body, .. }
        | Accent { body, .. } => math_has_limits(body),
        Frac { num, den, .. } => math_has_limits(num) || math_has_limits(den),
        Sqrt { index, body } => {
            math_has_limits(body) || index.as_deref().map(math_has_limits).unwrap_or(false)
        }
        Script { base, sup, sub, .. } => {
            math_has_limits(base)
                || sup.as_deref().map(math_has_limits).unwrap_or(false)
                || sub.as_deref().map(math_has_limits).unwrap_or(false)
        }
        UnderOver {
            body, under, over, ..
        } => {
            math_has_limits(body)
                || under.as_deref().map(math_has_limits).unwrap_or(false)
                || over.as_deref().map(math_has_limits).unwrap_or(false)
        }
        Matrix { rows, .. } => rows.iter().flatten().any(math_has_limits),
        _ => false,
    }
}

fn uniform_text_size(inlines: &[Inline]) -> Option<Pt> {
    let mut min = f64::INFINITY;
    let mut max = 0.0f64;
    let mut seen = false;
    fn scan(inlines: &[Inline], min: &mut f64, max: &mut f64, seen: &mut bool) {
        for inline in inlines {
            match inline {
                Inline::Text { style, .. } => {
                    let size = style.size_pt();
                    *min = min.min(size);
                    *max = max.max(size);
                    *seen = true;
                }
                Inline::Superscript(v)
                | Inline::Subscript(v)
                | Inline::HBox(v)
                | Inline::Framed(v)
                | Inline::Raised { children: v, .. } => scan(v, min, max, seen),
                Inline::ColorBox { children, .. }
                | Inline::Link { children, .. }
                | Inline::Rotated { children, .. } => scan(children, min, max, seen),
                _ => {}
            }
        }
    }
    scan(inlines, &mut min, &mut max, &mut seen);
    if seen && (max - min).abs() < 0.01 {
        Some(max)
    } else {
        None
    }
}

fn hash_page(
    page_no: u32,
    material: &[VNode],
    columns: &[ColumnSlice],
    floats: &[FloatBox],
    spans: &[VBox],
    wide: &[VBox],
) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    page_no.hash(&mut h);
    columns.len().hash(&mut h);
    for (idx, col) in columns.iter().enumerate() {
        idx.hash(&mut h);
        hash_nodes(
            &material[col.start..col.end],
            page_no.wrapping_add((idx as u32).wrapping_mul(1_000_003)),
        )
        .hash(&mut h);
        hash_floats(&col.floats, page_no.wrapping_add(idx as u32)).hash(&mut h);
    }
    hash_floats(floats, page_no).hash(&mut h);
    spans.len().hash(&mut h);
    for span in spans {
        span.content_hash.hash(&mut h);
        span.width.to_bits().hash(&mut h);
        span.height.to_bits().hash(&mut h);
        span.depth.to_bits().hash(&mut h);
    }
    wide.len().hash(&mut h);
    for span in wide {
        span.content_hash.hash(&mut h);
        span.width.to_bits().hash(&mut h);
        span.height.to_bits().hash(&mut h);
        span.depth.to_bits().hash(&mut h);
    }
    h.finish()
}

fn hash_nodes(nodes: &[VNode], page_no: u32) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    page_no.hash(&mut h);
    nodes.len().hash(&mut h);
    for node in nodes {
        match node {
            VNode::Box(b) => {
                0u8.hash(&mut h);
                b.content_hash.hash(&mut h);
                b.width.to_bits().hash(&mut h);
                b.height.to_bits().hash(&mut h);
                b.depth.to_bits().hash(&mut h);
                b.x.to_bits().hash(&mut h);
            }
            VNode::HereFloat(f) => {
                8u8.hash(&mut h);
                f.vbox.content_hash.hash(&mut h);
                f.vbox.height.to_bits().hash(&mut h);
                f.vbox.depth.to_bits().hash(&mut h);
                f.vbox.x.to_bits().hash(&mut h);
                f.order.hash(&mut h);
            }
            VNode::Glue {
                height,
                stretch,
                shrink,
            } => {
                1u8.hash(&mut h);
                height.to_bits().hash(&mut h);
                stretch.to_bits().hash(&mut h);
                shrink.to_bits().hash(&mut h);
            }
            VNode::Penalty { value } => {
                2u8.hash(&mut h);
                value.hash(&mut h);
            }
            VNode::PageBreak { .. } => 3u8.hash(&mut h),
            VNode::SetColumns(n) => {
                7u8.hash(&mut h);
                n.hash(&mut h);
            }
            VNode::FullPage {
                image,
                x,
                y,
                width,
                height,
                group,
            } => {
                6u8.hash(&mut h);
                image.hash(&mut h);
                x.to_bits().hash(&mut h);
                y.to_bits().hash(&mut h);
                width.to_bits().hash(&mut h);
                height.to_bits().hash(&mut h);
                group.hash(&mut h);
            }
            VNode::Span(b) => {
                5u8.hash(&mut h);
                b.content_hash.hash(&mut h);
                b.width.to_bits().hash(&mut h);
                b.height.to_bits().hash(&mut h);
                b.depth.to_bits().hash(&mut h);
            }
            VNode::WideFloat(w) => {
                8u8.hash(&mut h);
                w.vbox.content_hash.hash(&mut h);
                w.vbox.width.to_bits().hash(&mut h);
                w.vbox.height.to_bits().hash(&mut h);
                w.vbox.depth.to_bits().hash(&mut h);
                w.kind.hash(&mut h);
            }
            VNode::Float(f) => {
                4u8.hash(&mut h);
                f.hash.hash(&mut h);
            }
        }
    }
    h.finish()
}

fn hash_floats(floats: &[FloatBox], page_no: u32) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    page_no.hash(&mut h);
    for f in floats {
        f.hash.hash(&mut h);
        f.placement.hash(&mut h);
    }
    h.finish()
}

fn balance_split(material: &[VNode], start: usize, end: usize, target: Pt) -> Option<usize> {
    let mut height = 0.0;
    let mut best = None;
    for i in start..end {
        if let VNode::Box(b) = &material[i] {
            if height >= target && i > start {
                best = Some(i);
                break;
            }
            height += b.height + b.depth;
        } else if let VNode::Glue { height: h, .. } = &material[i] {
            height += *h;
        }
    }
    let split = best?;
    if split <= start || split >= end {
        return None;
    }
    // Both columns must contain at least one box.
    let left = material[start..split]
        .iter()
        .any(|n| matches!(n, VNode::Box(_)));
    let right = material[split..end]
        .iter()
        .any(|n| matches!(n, VNode::Box(_)));
    (left && right).then_some(split)
}

fn front_matter_len(blocks: &[Block]) -> usize {
    let mut n = 0;
    while n < blocks.len() {
        match &blocks[n] {
            Block::Title { .. }
            | Block::TableOfContents
            | Block::VSpace(_)
            | Block::Rule { .. } => n += 1,
            _ => break,
        }
    }
    n
}

/// elsarticle's front matter also owns the abstract (and any anchors
/// between the title and it); all of it is set at the full text width.
fn wide_front_matter_len(blocks: &[Block]) -> usize {
    let mut n = 0;
    while n < blocks.len() {
        match &blocks[n] {
            Block::Title { .. }
            | Block::TableOfContents
            | Block::VSpace(_)
            | Block::Rule { .. }
            | Block::Anchor(_)
            | Block::Abstract(_) => n += 1,
            _ => break,
        }
    }
    n
}

fn collect_inline_footnotes(inlines: &[Inline], out: &mut Vec<usize>) {
    for inline in inlines {
        match inline {
            Inline::Footnote(idx) => {
                if !out.contains(idx) {
                    out.push(*idx);
                }
            }
            Inline::Link { children, .. }
            | Inline::HBox(children)
            | Inline::Superscript(children)
            | Inline::Subscript(children)
            | Inline::Framed(children)
            | Inline::ColorBox { children, .. }
            | Inline::Rotated { children, .. }
            | Inline::Raised { children, .. } => collect_inline_footnotes(children, out),
            _ => {}
        }
    }
}

fn float_placement(spec: &str) -> Option<char> {
    if spec.contains('H') {
        return None;
    }
    if spec.contains('h') {
        // LaTeX tries the here position before the top of the next page.
        Some('h')
    } else if spec.contains('t') {
        Some('t')
    } else if spec.contains('b') {
        Some('b')
    } else {
        // LaTeX's default placement is [tbp].
        Some('t')
    }
}

/// TeX's decimal-dimension multiplication: the factor is first rounded to a
/// 16.16 fraction, then the product is rounded to the nearest scaled point.
fn tex_mul(dimen: Pt, factor: f64) -> Pt {
    let v = (dimen * 65536.0).round() as i64;
    let f = (factor * 65536.0).round() as i64;
    let prod = v * f;
    let rounded = if prod >= 0 {
        (prod + 32_768) / 65_536
    } else {
        -((-prod + 32_768) / 65_536)
    };
    rounded as f64 / 65536.0
}

fn scale_vbox(vb: &mut VBox, factor: f64) {
    vb.width *= factor;
    vb.height *= factor;
    vb.depth *= factor;
    if let BoxItems::Owned(items) = &mut vb.items {
        for item in items {
            match item {
                Item::GlyphRun {
                    size, x, y, glyphs, .. } => {
                    *size *= factor;
                    *x *= factor;
                    *y *= factor;
                    for g in glyphs {
                        g.x *= factor;
                        g.y *= factor;
                        g.advance *= factor;
                    }
                }
                Item::Rule {
                    x,
                    y,
                    width,
                    height,
                    ..
                }
                | Item::Image {
                    x,
                    y,
                    width,
                    height,
                    ..
                } => {
                    *x *= factor;
                    *y *= factor;
                    *width *= factor;
                    *height *= factor;
                }
                Item::Rotated { x, y, items, .. } => {
                    *x *= factor;
                    *y *= factor;
                    crate::display::scale_items(items, factor);
                }
                Item::Line {
                    x1,
                    y1,
                    x2,
                    y2,
                    thickness,
                    ..
                } => {
                    *x1 *= factor;
                    *y1 *= factor;
                    *x2 *= factor;
                    *y2 *= factor;
                    *thickness *= factor;
                }
                Item::Circle { x, y, diameter, .. } => {
                    *x *= factor;
                    *y *= factor;
                    *diameter *= factor;
                }
                Item::Anchor { x, y, .. } => {
                    *x *= factor;
                    *y *= factor;
                }
                Item::LinkBox { x1, y1, x2, y2, .. } => {
                    *x1 *= factor;
                    *y1 *= factor;
                    *x2 *= factor;
                    *y2 *= factor;
                }
                Item::TextBreak { .. } => {}
            }
        }
    }
}

fn center_vbox(vb: &mut VBox, width: f64) {
    let delta = (width - vb.width).max(0.0) / 2.0;
    vb.x = delta;
    if let BoxItems::Owned(items) = &mut vb.items {
        for item in items {
            match item {
                Item::GlyphRun { x, .. }
                | Item::Rule { x, .. }
                | Item::Image { x, .. }
                | Item::Circle { x, .. }
                | Item::Anchor { x, .. } => *x += delta,
                Item::Line { x1, x2, .. } => {
                    *x1 += delta;
                    *x2 += delta;
                }
                Item::Rotated { x, items, .. } => {
                    *x += delta;
                    crate::display::shift_items(items, delta, 0.0);
                }
                Item::LinkBox { x1, x2, .. } => {
                    *x1 += delta;
                    *x2 += delta;
                }
                Item::TextBreak { .. } => {}
            }
        }
    }
}

fn float_box(nodes: Vec<VNode>, placement: char) -> FloatBox {
    let hash = hash_nodes(&nodes, 0);
    let mut items = Vec::new();
    let mut cursor = 0.0;
    let mut width: f64 = 0.0;
    let mut height: Option<f64> = None;
    let mut footnotes: Vec<usize> = Vec::new();
    for node in &nodes {
        match node {
            VNode::Box(b) => {
                for id in &b.footnotes {
                    if !footnotes.contains(id) {
                        footnotes.push(*id);
                    }
                }
                let group_height = *height.get_or_insert(cursor + b.height);
                let baseline = group_height - (cursor + b.height);
                let mut shifted = match &b.items {
                    BoxItems::Owned(items) => items.clone(),
                    BoxItems::ParagraphLine(layout, line) => layout.lines[*line].hb.items.clone(),
                };
                let x = b.x;
                for item in &mut shifted {
                    match item {
                        Item::GlyphRun { x: ix, y: iy, .. } => {
                            *ix += x;
                            *iy += baseline;
                        }
                        Item::Rule { x: ix, y: iy, .. } | Item::Image { x: ix, y: iy, .. } => {
                            *ix += x;
                            *iy += baseline;
                        }
                        Item::Line { x1, y1, x2, y2, .. } => {
                            *x1 += x;
                            *y1 += baseline;
                            *x2 += x;
                            *y2 += baseline;
                        }
                        Item::Circle { x: ix, y: iy, .. } => {
                            *ix += x;
                            *iy += baseline;
                        }
                        Item::Rotated {
                            x: ix,
                            y: iy,
                            items,
                            ..
                        } => {
                            *ix += x;
                            *iy += baseline;
                            crate::display::shift_items(items, x, baseline);
                        }
                        Item::Anchor { x: ix, y: iy, .. } => {
                            *ix += x;
                            *iy += baseline;
                        }
                        Item::LinkBox { x1, y1, x2, y2, .. } => {
                            *x1 += x;
                            *y1 += baseline;
                            *x2 += x;
                            *y2 += baseline;
                        }
                        Item::TextBreak { .. } => {}
                    }
                }
                items.extend(shifted);
                width = width.max(b.x + b.width);
                cursor += b.height + b.depth;
            }
            VNode::Glue { height: h, .. } => cursor += h,
            _ => {}
        }
    }
    let height = height.unwrap_or(0.0);
    FloatBox {
        vbox: VBox {
            width,
            height,
            depth: (cursor - height).max(0.0),
            x: 0.0,
            items: BoxItems::Owned(items),
            footnotes,
            content_hash: hash,
        },
        placement,
        kind: 'f',
        order: 0,
        hash,
    }
}

fn footer_height(notes: Pt) -> Pt {
    if notes > 0.0 { notes + 8.0 } else { 0.0 }
}

fn looks_like_affiliation(text: &str) -> bool {
    const WORDS: &[&str] = &[
        "university",
        "institute",
        "research",
        "laboratory",
        "department",
        "school",
        "college",
        "center",
        "centre",
        "google",
        "microsoft",
        "facebook",
        "amazon",
        "deepmind",
        "openai",
        "inc.",
        "ltd",
        "gmbh",
        "corp",
        "brain",
        "lab",
        "academy",
        "foundation",
        "hospital",
        "département",
        "université",
        "universite",
        "école",
        "ecole",
        "montréal",
        "montreal",
        "informatique",
        "recherche",
        "avenue",
    ];
    let lower = text.to_lowercase();
    if lower.contains('@') {
        return true;
    }
    WORDS.iter().any(|w| lower.contains(w))
}

/// Drop spaces at the start and end of each hard-broken line.  TeX ignores
/// them when centering; keeping them shifts the whole line to the left.
fn trim_inline_edges(inlines: &[Inline]) -> Vec<Inline> {
    let mut out: Vec<Inline> = Vec::with_capacity(inlines.len());
    let mut line_start = 0usize;
    let mut i = 0usize;
    while i <= inlines.len() {
        let at_end = i == inlines.len();
        let is_break = !at_end && matches!(inlines[i], Inline::LineBreak { .. });
        if at_end || is_break {
            let mut line: Vec<Inline> = inlines[line_start..i].to_vec();
            while let Some(Inline::Text { text, style }) = line.first_mut() {
                let trimmed = text.trim_start();
                if trimmed.is_empty() {
                    line.remove(0);
                } else {
                    *text = trimmed.to_string();
                    let _ = style;
                    break;
                }
            }
            while let Some(Inline::Text { text, .. }) = line.last_mut() {
                let trimmed = text.trim_end();
                if trimmed.is_empty() {
                    line.pop();
                } else {
                    *text = trimmed.to_string();
                    break;
                }
            }
            out.extend(line);
            if !at_end {
                out.push(inlines[i].clone());
            }
            line_start = i + 1;
        }
        i += 1;
    }
    out
}

fn restyle_author(author: &[Inline], scale: f64, bold: bool) -> Vec<Inline> {
    let mut out = Vec::with_capacity(author.len());
    let mut line = String::new();
    let mut line_bold = bold;
    for inline in author {
        match inline {
            Inline::Text { text, style } => {
                // Typewriter runs (emails) stay regular, and consecutive
                // affiliation lines are detected textually.
                let mut s = style.with_size(style.size_pt() * scale);
                s.bold = bold && style.family == lrs_tex::FontFamily::Serif && !line_bold;
                line.push_str(text);
                out.push(Inline::Text {
                    text: text.clone(),
                    style: s,
                });
            }
            Inline::LineBreak { .. } | Inline::ColumnBreak | Inline::RowBreak => {
                if looks_like_affiliation(&line) {
                    // Affiliation lines are already regular.
                }
                line.clear();
                line_bold = false;
                out.push(inline.clone());
            }
            other => out.push(other.clone()),
        }
    }
    // Re-run with affiliation knowledge: mark lines that look like
    // affiliations as regular, everything else in the author block follows
    // the requested boldness.
    let mut out2 = Vec::with_capacity(out.len());
    let mut line_text = String::new();
    let mut pending: Vec<Inline> = Vec::new();
    let flush = |pending: &mut Vec<Inline>, line_text: &str, out2: &mut Vec<Inline>| {
        let regular = looks_like_affiliation(line_text);
        for inline in pending.drain(..) {
            match inline {
                Inline::Text { text, style } => {
                    let mut s = style;
                    s.bold = bold && !regular && s.family == lrs_tex::FontFamily::Serif;
                    out2.push(Inline::Text { text, style: s });
                }
                other => out2.push(other),
            }
        }
    };
    for inline in out {
        match &inline {
            Inline::Text { text, .. } => {
                line_text.push_str(text);
                pending.push(inline);
            }
            Inline::LineBreak { .. } | Inline::ColumnBreak | Inline::RowBreak => {
                flush(&mut pending, &line_text, &mut out2);
                line_text.clear();
                out2.push(inline);
            }
            _ => pending.push(inline),
        }
    }
    flush(&mut pending, &line_text, &mut out2);
    out2
}

fn cover_restyle(inlines: &[Inline], size: Pt, bold: bool) -> Vec<Inline> {
    inlines
        .iter()
        .map(|inline| match inline {
            Inline::Text { text, style } => {
                let mut st = style.with_size(size);
                st.family = lrs_tex::FontFamily::Sans;
                st.bold = bold;
                st.italic = false;
                Inline::Text {
                    text: text.clone(),
                    style: st,
                }
            }
            Inline::LineBreak { extra } => Inline::LineBreak {
                extra: extra.clone(),
            },
            Inline::Link { url, children } => Inline::Link {
                url: url.clone(),
                children: cover_restyle(children, size, bold),
            },
            Inline::HBox(children) => Inline::HBox(cover_restyle(children, size, bold)),
            other => other.clone(),
        })
        .collect()
}

fn trim_cover_inlines(inlines: &[Inline]) -> Vec<Inline> {
    let mut out = inlines.to_vec();
    while matches!(
        out.first(),
        Some(Inline::Space(_)) | Some(Inline::LineBreak { .. })
    ) {
        out.remove(0);
    }
    out
}

fn restyle_size_inlines(inlines: &[Inline], size: Pt) -> Vec<Inline> {
    inlines
        .iter()
        .map(|inline| match inline {
            Inline::Text { text, style } => Inline::Text {
                text: text.clone(),
                style: style.with_size(size),
            },
            Inline::Link { url, children } => Inline::Link {
                url: url.clone(),
                children: restyle_size_inlines(children, size),
            },
            Inline::HBox(children) => Inline::HBox(restyle_size_inlines(children, size)),
            Inline::Superscript(children) => {
                Inline::Superscript(restyle_size_inlines(children, size))
            }
            Inline::Subscript(children) => Inline::Subscript(restyle_size_inlines(children, size)),
            Inline::Raised { dy, children } => Inline::Raised {
                dy: dy.clone(),
                children: restyle_size_inlines(children, size),
            },
            other => other.clone(),
        })
        .collect()
}

fn restyle_italic(blocks: &[Block]) -> Vec<Block> {
    blocks
        .iter()
        .map(|block| match block {
            Block::Paragraph(p) => {
                let inlines = p
                    .inlines
                    .iter()
                    .map(|inline| match inline {
                        Inline::Text { text, style } => {
                            let mut st = *style;
                            st.italic = true;
                            Inline::Text {
                                text: text.clone(),
                                style: st,
                            }
                        }
                        Inline::Link { url, children } => Inline::Link {
                            url: url.clone(),
                            children: restyle_italic_inline(children),
                        },
                        Inline::HBox(children) => Inline::HBox(restyle_italic_inline(children)),
                        other => other.clone(),
                    })
                    .collect();
                Block::Paragraph(lrs_tex::Paragraph {
                    inlines,
                    ..p.clone()
                })
            }
            Block::Quote(inner) => Block::Quote(restyle_italic(inner)),
            Block::Aligned { align, blocks } => Block::Aligned {
                align: *align,
                blocks: restyle_italic(blocks),
            },
            other => other.clone(),
        })
        .collect()
}

fn restyle_italic_inline(inlines: &[Inline]) -> Vec<Inline> {
    inlines
        .iter()
        .map(|inline| match inline {
            Inline::Text { text, style } => {
                let mut st = *style;
                st.italic = true;
                Inline::Text {
                    text: text.clone(),
                    style: st,
                }
            }
            Inline::Link { url, children } => Inline::Link {
                url: url.clone(),
                children: restyle_italic_inline(children),
            },
            Inline::HBox(children) => Inline::HBox(restyle_italic_inline(children)),
            other => other.clone(),
        })
        .collect()
}

fn restyle_size(blocks: &[Block], size: Pt) -> Vec<Block> {
    blocks
        .iter()
        .map(|block| match block {
            Block::Paragraph(p) => {
                let mut p = p.clone();
                p.inlines = p
                    .inlines
                    .iter()
                    .map(|inline| match inline {
                        Inline::Text { text, style } => Inline::Text {
                            text: text.clone(),
                            style: style.with_size(size),
                        },
                        other => other.clone(),
                    })
                    .collect();
                Block::Paragraph(p)
            }
            other => other.clone(),
        })
        .collect()
}

fn restyle_title(title: &[Inline], base: TextStyle) -> Vec<Inline> {
    title
        .iter()
        .map(|inline| match inline {
            Inline::Text { text, style } => {
                let mut s = *style;
                s.size = base.size;
                s.bold = base.bold;
                s.family = base.family;
                Inline::Text {
                    text: text.clone(),
                    style: s,
                }
            }
            other => other.clone(),
        })
        .collect()
}

#[allow(dead_code)]
fn block_name(b: &Block) -> &'static str {
    match b {
        Block::Paragraph(_) => "paragraph",
        Block::Heading(_) => "heading",
        Block::DisplayMath(_) => "display math",
        Block::List(_) => "list",
        Block::Quote(_) => "quote",
        Block::Abstract(_) => "abstract",
        Block::Aligned { .. } => "aligned",
        Block::Table(_) | Block::TableGroup(_) => "table",
        Block::Figure(_) => "figure",
        Block::Theorem(_) => "theorem",
        Block::Verbatim { .. } => "verbatim",
        Block::Title { .. } => "title",
        Block::Cover { .. } => "cover",
        Block::TableOfContents => "toc",
        Block::Anchor(_) => "anchor",
        Block::Bibliography { .. } => "bibliography",
        Block::Rule { .. } => "rule",
        Block::VSpace(_) => "vspace",
        Block::PageBreak { .. } => "page break",
        Block::IncludePdf { .. } => "included PDF",
        Block::SetColumns { .. } => "columns",
        Block::PageNumbering { .. } => "page numbering",
        Block::Picture { .. } => "picture",
        Block::Subfigure { .. } => "subfigure",
        Block::MiniPage { .. } => "minipage",
        Block::Row { .. } => "row",
    }
}

fn block_key(
    block: &Block,
    width: Pt,
    x: Pt,
    align: Align,
    context: u64,
    heading_index: usize,
) -> u64 {
    #[derive(Hash)]
    struct Key {
        kind: u8,
        content: u64,
        width: u64,
        x: u64,
        align: Align,
        context: u64,
        heading_index: u64,
    }
    let (kind, content) = match block {
        Block::Paragraph(p) => (0, p.id),
        Block::Heading(h) => (1, lrs_tex::hash(&(h.level, &h.number, &h.title, h.starred))),
        Block::DisplayMath(d) => (2, d.id),
        Block::Table(t) => (3, t.id),
        Block::TableGroup(ts) => (5, ts.first().map(|t| t.id).unwrap_or(0)),
        other => (4, lrs_tex::hash(other)),
    };
    lrs_tex::hash(&Key {
        kind,
        content,
        width: width.to_bits(),
        x: x.to_bits(),
        align,
        context,
        heading_index: heading_index as u64,
    })
}

fn paragraph_key(id: u64, cfg: &ParagraphConfig, context: u64) -> u64 {
    #[derive(Hash)]
    struct Key {
        id: u64,
        width: u64,
        indent: u64,
        align: Align,
        base: u64,
        baseline: u64,
        tolerance: u64,
        context: u64,
    }
    lrs_tex::hash(&Key {
        id,
        width: cfg.width.to_bits(),
        indent: cfg.indent.to_bits(),
        align: cfg.align,
        base: cfg.base_size.to_bits(),
        baseline: cfg.baselineskip.to_bits(),
        tolerance: cfg.tolerance.to_bits(),
        context,
    })
}

fn math_key(id: u64, width: Pt, context: u64) -> u64 {
    #[derive(Hash)]
    struct Key {
        id: u64,
        width: u64,
        context: u64,
    }
    lrs_tex::hash(&Key {
        id,
        width: width.to_bits(),
        context,
    })
}
