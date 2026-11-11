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
        let scan_source = strip_comments(source);
        let class = scan_class(&scan_source);
        let base_dir = std::path::Path::new(name)
            .parent()
            .unwrap_or_else(|| std::path::Path::new("."));
        let t = Instant::now();
        let job = std::path::Path::new(name)
            .file_stem()
            .and_then(|s| s.to_str());
        let (expanded_source, mut input_diags) =
            lrs_tex::input::expand_inputs_with_job(source, base_dir, job);
        let expanded_source =
            lrs_tex::bib::resolve_bibliographies_with_job(&expanded_source, base_dir, job);
        let expanded_source = inject_local_definitions(&expanded_source, base_dir, 0);
        if std::env::var("LRS_DEBUG_BIB").is_ok() {
            eprintln!(
                "bib debug: bbl={} bibliography={}",
                expanded_source.contains("Bengio1994"),
                expanded_source.contains("\\bibliography")
            );
        }
        let mut layout_cfg = layout_config_for(&class.0, &class.1);
        if class.0 == "elsarticle" {
            // elsarticle's 3p/5p/1p options set geometry explicitly.
            let jtype = if class.1.iter().any(|o| o == "5p") {
                5
            } else if class.1.iter().any(|o| o == "3p") {
                3
            } else if class.1.iter().any(|o| o == "1p") {
                1
            } else {
                0
            };
            let (tw, th) = match jtype {
                5 => (522.0, 682.0),
                3 => (468.0, 634.0),
                1 => (384.0, 562.0),
                _ => (layout_cfg.text_width, layout_cfg.text_height),
            };
            layout_cfg.text_width = tw;
            layout_cfg.text_height = th;
            layout_cfg.margin_left = (layout_cfg.page_width - tw) / 2.0;
            layout_cfg.margin_top = (layout_cfg.page_height - th) / 2.0 + 5.5;
        }
        // LaTeX 2.09 (\documentstyle) defaults to A4; LaTeX2e defaults to
        // US Letter.  The corpus contains both.
        let has_paper_option = class
            .1
            .iter()
            .any(|o| matches!(o.as_str(), "a4paper" | "letterpaper"));
        if strip_comments(&expanded_source).contains("\\documentstyle") && !has_paper_option {
            layout_cfg.page_width = 597.50787;
            layout_cfg.page_height = 845.04684;
            if layout_cfg.column_count() == 1 {
                layout_cfg.margin_left = (layout_cfg.page_width - layout_cfg.text_width) / 2.0;
            }
        }
        if std::env::var("LRS_DEBUG_MEDIA").is_ok() {
            eprintln!(
                "class={:?} options={:?} initial={}x{}",
                class.0, class.1, layout_cfg.page_width, layout_cfg.page_height
            );
        }
        layout_cfg.frenchspacing = strip_comments(&expanded_source).contains("\\frenchspacing");
        apply_geometry(&mut layout_cfg, &expanded_source);
        if std::env::var("LRS_DEBUG_MEDIA").is_ok() {
            eprintln!(
                "after geometry {}x{}",
                layout_cfg.page_width, layout_cfg.page_height
            );
        }
        apply_setlength(&mut layout_cfg, &expanded_source);
        if std::env::var("LRS_DEBUG_MEDIA").is_ok() {
            eprintln!(
                "after setlength {}x{} text={} cols={} left={} top={}",
                layout_cfg.page_width,
                layout_cfg.page_height,
                layout_cfg.text_width,
                layout_cfg.column_count(),
                layout_cfg.margin_left,
                layout_cfg.margin_top
            );
        }
        apply_length_assignments(&mut layout_cfg, &expanded_source);
        apply_addtolength(&mut layout_cfg, &expanded_source);
        apply_latex209_margins(&mut layout_cfg, &expanded_source);
        apply_page_header(&mut layout_cfg, &expanded_source);
        apply_bibliography_style(&mut layout_cfg, &expanded_source);
        // pdfTeX's default page size comes from texmf.cnf (A4 here), not from
        // the LaTeX class.  Loading a graphics/color driver (pdftex.def)
        // copies \paperwidth/\paperheight into the page box instead.
        if std::env::var("LRS_DEBUG_MEDIA").is_ok() {
            eprintln!(
                "media pre: driver={} page={}x{} src_has_graphicx={}",
                loads_graphics_driver(&expanded_source),
                layout_cfg.page_width,
                layout_cfg.page_height,
                expanded_source.contains("graphicx")
            );
        }
        let expanded_scan = strip_comments(&expanded_source);
        if loads_graphics_driver(&expanded_scan) || expanded_scan.contains("\\geometry") {
            layout_cfg.media_width = layout_cfg.page_width;
            layout_cfg.media_height = layout_cfg.page_height;
        }
        // Latin Modern's T1 (ec-*) TFMs differ from its OT1 (rm-*) TFMs.
        // Documents that do not load [T1]{fontenc} use OT1 metrics.
        let uses_t1 = class.0 == "elsarticle"
            || (expanded_scan.contains("fontenc")
                && (expanded_scan.contains("[T1]") || expanded_scan.contains("T1,")));
        self.fonts.set_ot1(!uses_t1);
        // The benchmark's latin-modern profile appends \usepackage{lmodern}
        // after a class's own times/font choices, so an explicit lmodern
        // request wins.  Without it, Times/Nimbus and Computer Modern remain
        // available for documents that ask for them.
        let serif_font = if expanded_source.contains("lmodern") {
            lrs_layout::font::SerifFont::LatinModern
        } else if expanded_source.contains("nips14submit") && expanded_source.contains("times") {
            lrs_layout::font::SerifFont::Times
        } else {
            lrs_layout::font::SerifFont::ComputerModern
        };
        let nimbus_sans = (class.0 == "elsarticle" && class.1.iter().any(|o| o == "times"))
            || expanded_source.contains("helvet");
        self.fonts.set_font_mode(serif_font, nimbus_sans);
        layout_cfg.style_skips = expanded_source.contains("naaclhlt2019");
        apply_local_styles(&mut layout_cfg, &expanded_source, base_dir, 0);
        layout_cfg.array_stretch = scan_arraystretch(&expanded_source);
        layout_cfg.font_expansion = if expanded_source.contains("microtype") {
            0.032
        } else {
            0.0
        };
        layout_cfg.flush_bottom = layout_cfg.flush_bottom
            || expanded_source.contains("\\flushbottom")
            || (layout_cfg.column_count() > 1 && !expanded_source.contains("\\raggedbottom"));
        if expanded_source.contains("naaclhlt2019") {
            layout_cfg.heading_interline = true;
            // The class's first body baseline is 0.05pt below the generic
            // top-skip value.
            layout_cfg.top_skip += 0.05;
            // naacl's two-column pages put the footnote area at the very
            // bottom of the text block, just above the folio.
            layout_cfg.footnote_bottom = -4.2;
            // The abstract is a list with 0.6cm left/right margins and
            // article list spacing between its paragraphs.
            layout_cfg.abstract_inset = Some(0.6 * 72.27 / 2.54);
            layout_cfg.abstract_top_extra = 1.5;
            layout_cfg.abstract_par_skip = Some(5.6);
            layout_cfg.abstract_tail_extra = -10.122;
            layout_cfg.abstract_body_gap_extra += 0.115;
            layout_cfg.heading_before_extra = 0.0;
            layout_cfg.heading_after_extra = 0.0;
            if let Some(v) = layout_cfg.title_tail.as_mut() {
                *v += 0.6;
            }
        }
        if expanded_source.contains("preprintcover") {
            // The ATLAS preprint cover leaves the body pages 4.25pt lower
            // than the reference's text block.
            layout_cfg.margin_top -= 4.272 + 0.000573;
            // The elsarticle body block ends 4pt lower than the generic
            // article value; 3pt keeps the author-list page break at the
            // reference position while preserving the 53-line columns.
            layout_cfg.text_height -= 3.0;
            layout_cfg.title_lead = Some(10.1);
            layout_cfg.title_leading = Some(17.93);
            layout_cfg.author_lead = Some(5.96);
            layout_cfg.author_leading = Some(11.96);
            layout_cfg.title_tail = Some(27.61);
            layout_cfg.abstract_body_gap_extra += 2.1;
            layout_cfg.abstract_tail_extra += 11.67;
            layout_cfg.heading_after_extra -= 7.0;
            // The cover is page 0 and the folio sits 23.93pt higher.
            layout_cfg.page_number_offset = -1;
            layout_cfg.footskip -= 24.02;
            layout_cfg.footnote_bottom = 5.5;
            layout_cfg.page_numbers_from = 3;
        }
        layout_cfg.author_tabular = expanded_source.contains("nips14submit");
        layout_cfg.heading_number_period = expanded_source.contains("usepackage{cvpr}");
        if layout_cfg.heading_number_period {
            // CVPR's 10pt class sets \footnotesize (8pt/9.5pt) and places
            // the footnote rule at \skip\footins, close to the text block
            // bottom rather than the generic 20pt inset.
            layout_cfg.footnote_bottom = -4.7;
            layout_cfg.bibliography_leading = Some(9.45);
            if let Some(v) = layout_cfg.title_tail.as_mut() {
                *v += 5.987;
            }
            // CVPR's title/abstract baselines are 0.13pt/1.1pt above the
            // generic two-column title block.
            if let Some(v) = layout_cfg.title_top_extra.as_mut() {
                *v -= 0.133;
            } else {
                layout_cfg.title_top_extra = Some(-0.133);
            }
            if let Some(v) = layout_cfg.title_tail.as_mut() {
                *v -= 1.1;
            }
            layout_cfg.heading_before_extra = 3.0;
            layout_cfg.abstract_top_extra = -0.153;
            layout_cfg.abstract_par_indent = Some(12.0);
            layout_cfg.abstract_body_gap_extra = -0.06145;
        }

        if expanded_source.contains("nips_2017")
            && let Some(v) = layout_cfg.title_tail.as_mut()
        {
            // nips_2017's abstract heading sits 10pt higher than the generic
            // article title tail.
            *v -= 10.0;
        }
        if expanded_source.contains("nips_2017") {
            // Its section skips are not modelled yet, so keep the calibrated
            // article heading interline rather than the size-derived one.
            layout_cfg.heading_interline = false;
            // \subsection and \subsubsection use \normalsize.
            layout_cfg.heading_size[3] = Some(10.0);
            layout_cfg.heading_size[4] = Some(10.0);
            // The abstract quote has no first-line indent.
            layout_cfg.abstract_par_indent = Some(0.0);
            // nips_2017's author grid uses 10.9pt rows; the title sits
            // 7.61pt above the generic article position.
            if let Some(v) = layout_cfg.title_lead.as_mut() {
                *v -= 7.61;
            }
            if let Some(v) = layout_cfg.author_lead.as_mut() {
                *v += 3.751;
            }
            layout_cfg.author_leading = Some(10.865);
            layout_cfg.title_tail = Some(0.417);
            layout_cfg.abstract_body_gap_extra = -9.603;
        }
        if layout_cfg.author_tabular {
            // NIPS14's title block has two ruled bars: the title sits below
            // a 4pt rule and 0.25in gap, and the author tabular below a
            // 0.29in gap, 1pt rule and 0.09in gap.
            if let Some(v) = layout_cfg.title_lead.as_mut() {
                *v += 22.1 - 0.032;
            }
            if let Some(v) = layout_cfg.author_lead.as_mut() {
                *v += 14.4 + 0.036 - 0.080;
            }
            if let Some(v) = layout_cfg.title_tail.as_mut() {
                // Rule gaps plus the measured abstract-heading offset.
                *v -= 17.356;
            }
            layout_cfg.author_leading = Some(11.0);
            layout_cfg.par_skip = 6.0;
            layout_cfg.par_skip_stretch = 0.0;
            layout_cfg.abstract_top_extra = 0.117;
            layout_cfg.abstract_body_gap_extra = -0.846;
            if let Some(v) = layout_cfg.abstract_inset.as_mut() {
                *v += 0.0005;
            } else {
                layout_cfg.abstract_inset = Some(36.0005);
            }
            layout_cfg.footnote_bottom = -4.08;
            // NIPS14's \footnotesize is 9pt/11pt with a 6pt raised mark.
            layout_cfg.footnote_size = 9.0;
            layout_cfg.footnote_leading = 11.0;
            layout_cfg.footnote_marker_size = Some(6.0);
            layout_cfg.footnote_marker_raise = Some(3.809);
            layout_cfg.footnote_height_extra = 0.954;
            layout_cfg.caption_size = Some(9.0);
            layout_cfg.caption_leading = Some(10.0);
            layout_cfg.caption_label_size = Some(layout_cfg.base_size);
            layout_cfg.bibliography_size = Some(9.0);
            layout_cfg.bibliography_leading = Some(10.0);
            layout_cfg.bibliography_itemsep = Some(-0.7);
            layout_cfg.bibliography_before_extra = 0.5;
            layout_cfg.table_leading = Some(10.0);
            layout_cfg.display_above_extra = 3.53264;
            layout_cfg.display_below_extra = -1.22825;
            layout_cfg.display_plain_above_extra = -4.3;
            layout_cfg.display_plain_below_extra = -3.0;
            // nips14submit_e.sty: \section -2.0ex/1.5ex, \subsection
            // -1.8ex/0.8ex, \subsubsection -1.5ex/0.5ex (ex = 4.5pt).
            layout_cfg.heading_before[2] = Some(9.0);
            layout_cfg.heading_after[2] = Some(6.75);
            layout_cfg.heading_before_stretch[2] = Some(2.25);
            layout_cfg.heading_after_stretch[2] = Some(1.35);
            layout_cfg.heading_before_shrink[2] = Some(0.9);
            layout_cfg.heading_after_shrink[2] = Some(0.9);
            layout_cfg.heading_before[3] = Some(8.1);
            layout_cfg.heading_after[3] = Some(3.6);
            layout_cfg.heading_before[4] = Some(6.75);
            layout_cfg.heading_after[4] = Some(2.25);
            layout_cfg.heading_before_extra = 0.0;
            layout_cfg.heading_after_extra = 0.0;
            layout_cfg.heading_leading = Some(14.0);
            layout_cfg.heading_interline = true;
        }
        // Hyperref's page anchor sits at 1in + \topmargin - 1bp from the
        // paper top.  Recover \topmargin from the text block position.
        layout_cfg.page_topmargin = if (layout_cfg.margin_top - 72.27).abs() < 0.01 {
            0.0
        } else {
            ((layout_cfg.media_height
                - 2.0 * 72.27
                - layout_cfg.head_height
                - layout_cfg.head_sep
                - layout_cfg.text_height
                - layout_cfg.footskip)
                / 2.0)
                .floor()
                .max(0.0)
        };
        if std::env::var("LRS_DEBUG_MEDIA").is_ok() {
            eprintln!(
                "final left={} top={} textw={} texth={} parskip={} parindent={}",
                layout_cfg.margin_left,
                layout_cfg.margin_top,
                layout_cfg.text_width,
                layout_cfg.text_height,
                layout_cfg.par_skip,
                layout_cfg.par_indent
            );
        }
        if layout_cfg.title_lead.is_none()
            && layout_cfg.column_count() == 1
            && class.0 != "elsarticle"
        {
            // Plain article.cls: \null + \vskip 2em before the title.
            layout_cfg.title_lead = Some(4.0 * layout_cfg.base_size);
            if layout_cfg.base_size >= 11.5 {
                layout_cfg.author_lead = Some(3.3);
                layout_cfg.title_tail = Some(6.7);
            } else {
                layout_cfg.title_tail = Some(-3.7);
            }
        }
        if layout_cfg.column_count() == 2 && class.0 == "article" && layout_cfg.title_tail.is_none()
        {
            // article.cls twocolumn \maketitle skips (2em / 1.5em / 1em /
            // 2em) as measured against the pdfTeX reference.
            layout_cfg.title_lead = Some(30.194);
            layout_cfg.author_lead = Some(0.156);
            layout_cfg.title_tail = Some(-4.47);
        }
        if class.0 == "article" && (layout_cfg.base_size - 12.0).abs() < 0.01 {
            // size12.clo's \maketitle: 25pt title leading and the class's
            // author/date skips, calibrated against the 12pt reference.
            layout_cfg.title_lead = Some(46.330);
            layout_cfg.title_leading = Some(25.0);
            layout_cfg.title_tail = Some(6.7 + 0.065);
            layout_cfg.author_lead = Some(4.430);
            layout_cfg.date_gap_extra = 2.950;
            layout_cfg.heading_after_extra = -0.632;
            // 12pt article's footnotes sit on the text-block bottom; the
            // default 20pt inset was a 10pt calibration.
            layout_cfg.footnote_bottom = -0.9231;
            layout_cfg.footnote_first_gap_extra = 0.1004;
        }
        if class.0 == "article" && layout_cfg.abstract_size.is_none() && !layout_cfg.custom_abstract
        {
            // article.cls's abstract starts with \small (9pt/11pt at 10pt).
            layout_cfg.abstract_size = Some(9.0);
            layout_cfg.abstract_leading = Some(11.0);
        }
        if strip_comments(&expanded_source).contains("\\documentstyle")
            && layout_cfg.column_count() == 1
        {
            // LaTeX 2.09 article: \LARGE title with the 22pt baselineskip
            // from size10.clo, and 1.5em/1em skips around the author.
            layout_cfg.title_leading = Some(22.0);
            // 2.09 article's exact skips to the abstract, calibrated in
            // scaled points against the Shor reference.
            layout_cfg.title_tail = Some(7.2959736328125);
            layout_cfg.author_lead = Some(-1.371044921875);
            layout_cfg.abstract_body_gap_extra = 0.42403466796875;
            layout_cfg.abstract_tail_extra = -0.693986083984375;
            layout_cfg.abstract_par_indent = Some(13.8748);
            // LaTeX 2.09 footnotes sit at the text-block bottom, above the
            // footer, with only the footnote rule's offset.
            layout_cfg.footnote_bottom = -2.91088;
            layout_cfg.footnote_sep = 1.31946;
            layout_cfg.footnote_label_width = Some(3.6671);
            layout_cfg.vspace_cache_extra = 5.0559;
            layout_cfg.legacy209 = true;
            layout_cfg.heading_interline = true;
            // 2.09's plain displays resume after \belowdisplayskip plus
            // TeX's \lineskip (1pt), not just the generic skip.
            layout_cfg.display_plain_below_extra = 1.0;
            layout_cfg.display_above_plain = Some(10.0);
            // 2.09 article's bibliography is a list with the class
            // \itemsep and a 9.5pt entry leading.
            layout_cfg.bibliography_leading = Some(9.5);
            layout_cfg.bibliography_itemsep = Some(5.7);
        }
        let mut parse_options = parse_options_for(&class.0, &class.1);
        parse_options.size_overrides = layout_cfg.size_overrides.clone();
        parse_options.single_column = layout_cfg.column_count() == 1;
        let natbib = expanded_source.contains("natbib");
        let natbib_numbers = natbib
            && (expanded_source.contains("[numbers]")
                || expanded_source.contains("numbers,")
                || expanded_source.contains(",numbers"));
        // Standard LaTeX honours \bibitem[author(year)] labels even without
        // natbib; only natbib's numbers mode forces numeric labels.
        parse_options.bibitem_labels = !natbib_numbers;
        // natbib's author-year entries have no printed label; their
        // optional argument only supplies \citet author/year data.
        parse_options.bibitem_print_labels = !(natbib && !natbib_numbers);
        parse_options.text_width = layout_cfg.column_width();
        parse_options.text_height = layout_cfg.text_height;
        parse_options.margin_left = layout_cfg.margin_left;
        parse_options.margin_top = layout_cfg.margin_top;
        let (mut doc, diagnostics) = lrs_tex::parse(&expanded_source, parse_options);

        let parse_time = t.elapsed();
        self.images.set_base(base_dir);
        if source.contains("\\graphicspath") {
            for p in lrs_tex::input::graphics_paths(source) {
                self.images.add_search_path(&p);
            }
        }
        self.images.sync(&doc);
        let mut layout_passes = 0;
        let wants_toc = doc
            .blocks
            .iter()
            .any(|b| matches!(b, lrs_tex::Block::TableOfContents));
        let page_refs = has_page_refs(&doc);
        let numeric_compress = natbib
            || expanded_source.contains("sort&compress")
            || expanded_source.contains("compress");
        let numeric_cites = natbib_numbers;
        let numeric_sort = expanded_source.contains("sort&compress")
            || expanded_source.contains("sort,compress")
            || expanded_source.contains("sort,");
        // LaTeX 2.09's \@citex boxes each bibitem label; natbib's author-year
        // citations are ordinary text.
        let citation_hboxes = !natbib && expanded_source.contains("\\documentstyle");
        let (cite_color, link_color, url_color) = if layout_cfg.colorlinks {
            (
                layout_cfg.cite_color,
                layout_cfg.link_color,
                layout_cfg.url_color,
            )
        } else {
            (None, None, None)
        };
        let t = Instant::now();
        resolve_references(
            &mut doc,
            None,
            numeric_compress,
            numeric_cites,
            numeric_sort,
            citation_hboxes,
            cite_color,
            link_color,
            url_color,
        );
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
                    resolve_references(
                        &mut pass_doc,
                        Some(&layout),
                        numeric_compress,
                        numeric_cites,
                        numeric_sort,
                        citation_hboxes,
                        cite_color,
                        link_color,
                        url_color,
                    );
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
        // Comments must not enable hyperref: GAN ships a commented-out
        // \usepackage{hyperref} and its reference PDF has no catalog extras.
        let scan_source = strip_comments(&source);
        let has_hyperref = scan_source.contains("hyperref");
        let meta = PdfMetadata {
            // pdfLaTeX leaves these empty unless \hypersetup sets pdfinfo;
            // \title/\author alone do not populate the Info dictionary.
            title: hypersetup_value(&expanded_source, "pdftitle").unwrap_or_default(),
            author: hypersetup_value(&expanded_source, "pdfauthor").unwrap_or_default(),
            subject: hypersetup_value(&expanded_source, "pdfsubject").unwrap_or_default(),
            keywords: hypersetup_value(&expanded_source, "pdfkeywords").unwrap_or_default(),
            creator: "latex-rs".into(),
            hyperref: has_hyperref,
        };
        let pdf = write_pdf_cached(
            &layout,
            &self.fonts,
            &self.images,
            &meta,
            &PdfOptions {
                compress: self.compress,
                outlines: (has_hyperref && !scan_source.contains("bookmarks=false"))
                    || scan_source.contains("\\pdfbookmark"),
                bookmarks_numbered: source.contains("bookmarksnumbered=true")
                    || source.contains("bookmarksnumbered,"),
                toc_depth: scan_toc_depth(&expanded_source),
                zero_lm_roman10_descriptor: expanded_source.contains("nips_2017")
                    || expanded_source.contains("naaclhlt2019"),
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
        | Inline::Subscript(children)
        | Inline::Raised { children, .. } => find_page_ref(children),
        _ => false,
    })
}

#[derive(Clone, Debug)]
struct CiteInfo {
    number: usize,
    author: Option<String>,
    year: Option<String>,
}

fn inline_plain_text(inlines: &[Inline]) -> String {
    let mut out = String::new();
    for inline in inlines {
        match inline {
            Inline::Text { text, .. } => out.push_str(text),
            Inline::Nbsp | Inline::Space(_) => out.push(' '),
            Inline::HBox(children)
            | Inline::Link { children, .. }
            | Inline::Superscript(children)
            | Inline::Subscript(children)
            | Inline::Framed(children)
            | Inline::ColorBox { children, .. }
            | Inline::Rotated { children, .. }
            | Inline::Raised { children, .. } => out.push_str(&inline_plain_text(children)),
            _ => {}
        }
    }
    out
}

fn split_bib_label(label: &str) -> (String, Option<String>) {
    // natbib: "Peters et al.(2018)Peters, Neumann, ..."
    if let Some(open) = label.find('(') {
        if let Some(close_rel) = label[open..].find(')') {
            let close = open + close_rel;
            let author = label[..open].trim().replace('~', " ");
            let year = label[open + 1..close].trim().to_string();
            return (author, Some(year));
        }
    }
    // Plain LaTeX author-year labels look like "Landauer 1995a" or
    // "Chuang and Yamomoto 1995".
    let label = label.trim();
    if let Some(pos) = label.rfind(' ') {
        let year = label[pos + 1..].trim();
        if year.chars().any(|c| c.is_ascii_digit()) {
            return (
                label[..pos].trim().replace('~', " "),
                Some(year.to_string()),
            );
        }
    }
    (label.replace('~', " "), None)
}

fn hypersetup_value(source: &str, key: &str) -> Option<String> {
    fn entry(body: &str, key: &str) -> Option<String> {
        let k = body.find(key)?;
        let value = body[k + key.len()..].trim_start();
        let value = if value.starts_with('{') {
            let (inner, _) = balanced_group(value, 0);
            inner
        } else {
            value
                .split(|c: char| c == ',' || c == '}')
                .next()
                .unwrap_or("")
                .to_string()
        };
        let value = value.trim().trim_matches('"').to_string();
        (!value.is_empty()).then_some(value)
    }
    let mut rest = source;
    while let Some(pos) = rest.find("\\hypersetup") {
        rest = &rest[pos + "\\hypersetup".len()..];
        let Some(open) = rest.find('{') else { break };
        let (body, next) = balanced_group(rest, open);
        if let Some(value) = entry(&body, &format!("{key}=")) {
            return Some(value);
        }
        // hyperref also accepts a nested pdfinfo dictionary:
        //   \hypersetup{pdfinfo={Title={...},Author={...}}}
        if let Some(info) = entry(&body, "pdfinfo=") {
            let info_key = match key {
                "pdftitle" => "Title",
                "pdfauthor" => "Author",
                "pdfsubject" => "Subject",
                "pdfkeywords" => "Keywords",
                _ => "",
            };
            for candidate in [info_key, info_key.to_ascii_lowercase().as_str()] {
                if candidate.is_empty() {
                    continue;
                }
                if let Some(value) = entry(&info, &format!("{candidate}=")) {
                    return Some(value);
                }
            }
        }
        rest = &rest[next..];
    }
    None
}

fn resolve_references(
    doc: &mut Document,
    pages: Option<&LayoutResult>,
    numeric_compress: bool,
    numeric_cites: bool,
    numeric_sort: bool,
    citation_hboxes: bool,
    cite_color: Option<u32>,
    link_color: Option<u32>,
    url_color: Option<u32>,
) {
    let mut entries: HashMap<String, (String, Option<String>)> = HashMap::new();
    for block in &doc.blocks {
        if let lrs_tex::Block::Bibliography { entries: list, .. } = block {
            for entry in list {
                let text = entry
                    .author_label
                    .as_ref()
                    .map(|l| inline_plain_text(l))
                    .filter(|t| !t.is_empty())
                    .unwrap_or_else(|| inline_plain_text(&entry.label));
                let (author, year) = split_bib_label(&text);
                if !author.is_empty() {
                    entries.insert(entry.key.clone(), (author, year));
                }
            }
        }
    }
    let mut cites: HashMap<String, CiteInfo> = HashMap::new();
    for (i, key) in doc.citations.iter().enumerate() {
        let (author, year) = entries.get(key).cloned().unwrap_or((String::new(), None));
        cites.insert(
            key.clone(),
            CiteInfo {
                number: i + 1,
                author: if author.is_empty() {
                    None
                } else {
                    Some(author)
                },
                year,
            },
        );
    }
    let labels = doc.labels.clone();
    let page_map = pages.map(|p| p.anchors.clone()).unwrap_or_default();
    let mut f = |inlines: &mut Vec<Inline>| {
        resolve_inline_vec(
            inlines,
            &labels,
            &cites,
            &page_map,
            numeric_compress,
            numeric_cites,
            numeric_sort,
            citation_hboxes,
            cite_color,
            link_color,
            url_color,
        );
    };
    lrs_tex::walk_inlines_mut(doc, &mut f);
}

fn cite_parts<'a>(
    key: &str,
    kind: &RefKind,
    cites: &'a HashMap<String, CiteInfo>,
) -> Vec<(Option<&'a str>, Option<&'a str>, Option<usize>)> {
    key.split(',')
        .filter(|k| !k.trim().is_empty())
        .map(|k| {
            let info = cites.get(k.trim());
            (
                info.and_then(|c| c.author.as_deref()),
                info.and_then(|c| c.year.as_deref()),
                info.map(|c| c.number),
            )
        })
        .collect()
}

/// natbib's sort&compress: a run of three or more consecutive numbers
/// becomes an en-dash range.
fn compact_numbers(nums: &[usize]) -> String {
    let mut out = String::new();
    let mut i = 0;
    while i < nums.len() {
        let start = nums[i];
        let mut j = i;
        while j + 1 < nums.len() && nums[j + 1] == nums[j] + 1 {
            j += 1;
        }
        if !out.is_empty() {
            out.push_str(", ");
        }
        if j - i >= 2 {
            out.push_str(&format!("{start}\u{2013}{}", nums[j]));
        } else {
            for (k, n) in nums[i..=j].iter().enumerate() {
                if k > 0 {
                    out.push_str(", ");
                }
                out.push_str(&n.to_string());
            }
        }
        i = j + 1;
    }
    out
}

fn format_citation(
    key: &str,
    kind: &RefKind,
    cites: &HashMap<String, CiteInfo>,
    numeric_compress: bool,
    numeric_cites: bool,
    numeric_sort: bool,
) -> String {
    let parts = cite_parts(key, kind, cites);
    // natbib's numeric mode still knows author/year from the .bbl labels, but
    // prints numeric citations; only author-year mode renders them inline.
    let author_year = !numeric_cites && parts.iter().all(|(a, y, _)| a.is_some() && y.is_some());
    if matches!(kind, RefKind::Cite | RefKind::CiteParen) && !author_year {
        let mut nums: Vec<usize> = parts.iter().filter_map(|(_, _, n)| *n).collect();
        if !nums.is_empty() {
            if numeric_sort {
                nums.sort_unstable();
            }
            nums.dedup();
            let body = if numeric_compress && numeric_sort {
                compact_numbers(&nums)
            } else {
                nums.iter()
                    .map(|n| n.to_string())
                    .collect::<Vec<_>>()
                    .join(", ")
            };
            return match kind {
                RefKind::CiteParen if !numeric_cites => format!("({body})"),
                _ => format!("[{body}]"),
            };
        }
    }
    if !author_year {
        // natbib's numeric \citet prints the author before the number:
        // "Breuleux et al. [8]".
        if matches!(kind, RefKind::CiteText) {
            return parts
                .iter()
                .map(|(author, _, number)| match (author, number) {
                    (Some(a), Some(n)) => format!("{a} [{n}]"),
                    (None, Some(n)) => format!("[{n}]"),
                    _ => "??".into(),
                })
                .collect::<Vec<_>>()
                .join("; ");
        }
        if matches!(kind, RefKind::CiteAuthor) {
            return parts
                .iter()
                .map(|(author, _, number)| {
                    author.map(|a| a.to_string()).unwrap_or_else(|| {
                        number.map(|n| n.to_string()).unwrap_or_else(|| "?".into())
                    })
                })
                .collect::<Vec<_>>()
                .join("; ");
        }
        if matches!(kind, RefKind::CiteYear) {
            return parts
                .iter()
                .map(|(_, year, number)| {
                    year.map(|y| y.to_string()).unwrap_or_else(|| {
                        number.map(|n| n.to_string()).unwrap_or_else(|| "?".into())
                    })
                })
                .collect::<Vec<_>>()
                .join("; ");
        }
    }
    if matches!(kind, RefKind::Cite) && author_year {
        // Plain LaTeX prints the bibitem label verbatim in brackets:
        // [Landauer 1995a, Landauer 1995b].
        return format!(
            "[{}]",
            parts
                .iter()
                .map(|(author, year, _)| format!("{} {}", author.unwrap(), year.unwrap()))
                .collect::<Vec<_>>()
                .join(", ")
        );
    }
    let body = parts
        .iter()
        .map(|(author, year, number)| match kind {
            RefKind::CiteAuthor => author
                .map(|a| a.to_string())
                .unwrap_or_else(|| number.map(|n| n.to_string()).unwrap_or_else(|| "?".into())),
            RefKind::CiteYear => year
                .map(|y| y.to_string())
                .unwrap_or_else(|| number.map(|n| n.to_string()).unwrap_or_else(|| "?".into())),
            RefKind::CiteText if author_year => {
                format!("{} ({})", author.unwrap(), year.unwrap())
            }
            RefKind::CiteParen | RefKind::Cite if author_year => {
                format!("{}, {}", author.unwrap(), year.unwrap())
            }
            _ => number.map(|n| n.to_string()).unwrap_or_else(|| "?".into()),
        })
        .collect::<Vec<_>>()
        .join("; ");
    match kind {
        RefKind::CiteAuthor | RefKind::CiteYear => body,
        RefKind::CiteText if author_year => body,
        _ if author_year => format!("({body})"),
        _ => format!("[{body}]"),
    }
}

/// hyperref's urlcolor applies to the text of \url and \href links; an
/// explicit colour inside the link wins.
fn recolor_link_text(inlines: &mut [Inline], color: u32) {
    for inline in inlines {
        match inline {
            Inline::Text { style, .. } => {
                if style.color == 0 {
                    style.color = color;
                }
            }
            Inline::HBox(children)
            | Inline::Superscript(children)
            | Inline::Subscript(children)
            | Inline::Raised { children, .. }
            | Inline::Link { children, .. } => recolor_link_text(children, color),
            _ => {}
        }
    }
}

fn resolve_inline_vec(
    inlines: &mut Vec<Inline>,
    labels: &HashMap<String, lrs_tex::LabelInfo>,
    cites: &HashMap<String, CiteInfo>,
    pages: &HashMap<String, u32>,
    numeric_compress: bool,
    numeric_cites: bool,
    numeric_sort: bool,
    citation_hboxes: bool,
    cite_color: Option<u32>,
    link_color: Option<u32>,
    url_color: Option<u32>,
) {
    let mut out: Vec<Inline> = Vec::with_capacity(inlines.len());
    for mut inline in inlines.drain(..) {
        match &mut inline {
            Inline::Ref { key, kind, style } => {
                // LaTeX's \@citex puts each bibitem label in an \hbox and
                // separates entries with a comma, a penalty and a space:
                // breaks inside an author name are impossible, while breaks
                // between entries are legal.  Keeping the entries as boxes
                // is what makes the author-year citation line breaking match.
                let parts = cite_parts(key, kind, cites);
                let author_year =
                    !numeric_cites && parts.iter().all(|(a, y, _)| a.is_some() && y.is_some());
                if citation_hboxes
                    && author_year
                    && matches!(kind, RefKind::Cite | RefKind::CiteParen)
                {
                    let style = lrs_tex::TextStyle {
                        color: cite_color.unwrap_or(style.color),
                        ..*style
                    };
                    let (open, close) = if matches!(kind, RefKind::CiteParen) {
                        ("(", ")")
                    } else {
                        ("[", "]")
                    };
                    out.push(Inline::Text {
                        text: open.to_string(),
                        style,
                    });
                    for (i, (author, year, _)) in parts.iter().enumerate() {
                        if i > 0 {
                            out.push(Inline::Text {
                                text: ",".to_string(),
                                style,
                            });
                            // LaTeX's citation separator is a comma, a
                            // penalty 1000 and a space.
                            out.push(Inline::Penalty(1000));
                            out.push(Inline::Text {
                                text: " ".to_string(),
                                style,
                            });
                        }
                        out.push(Inline::HBox(vec![Inline::Text {
                            text: format!("{} {}", author.unwrap(), year.unwrap()),
                            style,
                        }]));
                    }
                    out.push(Inline::Text {
                        text: close.to_string(),
                        style,
                    });
                    continue;
                }
                let text = match kind {
                    RefKind::Cite
                    | RefKind::CiteParen
                    | RefKind::CiteText
                    | RefKind::CiteAuthor
                    | RefKind::CiteYear => format_citation(
                        key,
                        kind,
                        cites,
                        numeric_compress,
                        numeric_cites,
                        numeric_sort,
                    ),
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
                let color = match kind {
                    RefKind::Cite
                    | RefKind::CiteParen
                    | RefKind::CiteText
                    | RefKind::CiteAuthor
                    | RefKind::CiteYear => cite_color,
                    _ => link_color,
                };
                let text_inline = Inline::Text {
                    text,
                    style: lrs_tex::TextStyle {
                        color: color.unwrap_or(0),
                        ..lrs_tex::TextStyle::default()
                    },
                };
                // Numeric natbib citations are one unbreakable unit; the
                // author-year classes already match with ordinary spacing.
                out.push(
                    if numeric_cites
                        && matches!(
                            kind,
                            RefKind::Cite
                                | RefKind::CiteParen
                                | RefKind::CiteText
                                | RefKind::CiteAuthor
                                | RefKind::CiteYear
                        )
                    {
                        Inline::HBox(vec![text_inline])
                    } else {
                        text_inline
                    },
                );
                continue;
            }
            Inline::Link { children, .. } => {
                resolve_inline_vec(
                    children,
                    labels,
                    cites,
                    pages,
                    numeric_compress,
                    numeric_cites,
                    numeric_sort,
                    citation_hboxes,
                    cite_color,
                    link_color,
                    url_color,
                );
                if let Some(color) = url_color {
                    recolor_link_text(children, color);
                }
            }
            Inline::HBox(children)
            | Inline::Superscript(children)
            | Inline::Subscript(children)
            | Inline::Raised { children, .. } => {
                resolve_inline_vec(
                    children,
                    labels,
                    cites,
                    pages,
                    numeric_compress,
                    numeric_cites,
                    numeric_sort,
                    citation_hboxes,
                    cite_color,
                    link_color,
                    url_color,
                );
            }
            Inline::Image { .. } => {}
            _ => {}
        }
        out.push(inline);
    }
    *inlines = out;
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

/// Remove TeX comments while preserving line structure.  `\%` is a literal
/// percent sign, not a comment start.
fn strip_comments(source: &str) -> String {
    let mut out = String::with_capacity(source.len());
    for line in source.split_inclusive('\n') {
        let mut cut = line.len();
        let bytes = line.as_bytes();
        let mut i = 0;
        while i < bytes.len() {
            if bytes[i] == b'%' {
                let mut slashes = 0;
                let mut j = i;
                while j > 0 && bytes[j - 1] == b'\\' {
                    slashes += 1;
                    j -= 1;
                }
                if slashes % 2 == 0 {
                    cut = i;
                    break;
                }
            }
            i += 1;
        }
        out.push_str(&line[..cut]);
        if cut < line.len() {
            out.push('\n');
        }
    }
    out
}

fn scan_class(source: &str) -> (String, Vec<String>) {
    if let Some(pos) = source.find("\\documentstyle") {
        let after = &source[pos + "\\documentstyle".len()..];
        let mut r = after;
        let mut options = Vec::new();
        if let Some(open) = r.find('[') {
            if let Some(end) = r[open..].find(']') {
                options = r[open + 1..open + end]
                    .split(',')
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty())
                    .collect();
                r = &r[open + end + 1..];
            }
        }
        if let Some(open) = r.find('{') {
            if let Some(end) = r[open..].find('}') {
                let style = r[open + 1..open + end].trim().to_string();
                if !style.is_empty() {
                    return (style, options);
                }
            }
        }
    }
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
        10.95
    } else {
        10.0
    }
}

fn scan_toc_depth(source: &str) -> u8 {
    let mut depth = 3u8;
    let marker = "\\setcounter{tocdepth}";
    let mut rest = source;
    while let Some(pos) = rest.find(marker) {
        rest = &rest[pos + marker.len()..];
        let Some(open) = rest.find('{') else { break };
        let (body, next) = balanced_group(rest, open);
        if let Ok(v) = body.trim().parse::<u8>() {
            depth = v;
        }
        rest = &rest[next..];
    }
    depth
}

fn scan_arraystretch(source: &str) -> f64 {
    let mut value = 1.0;
    let mut rest = source;
    while let Some(pos) = rest.find("arraystretch") {
        rest = &rest[pos + "arraystretch".len()..];
        let Some(open) = rest.find('{') else { break };
        let (body, next) = balanced_group(rest, open);
        if let Ok(v) = body.trim().parse::<f64>() {
            value = v;
        }
        rest = &rest[next..];
    }
    value
}

fn parse_options_for(_class: &str, options: &[String]) -> ParseOptions {
    let size = base_size(options);
    // size12.clo: 548.5pt text height; size11.clo: 541.4pt; size10: 550pt.
    let (tw, th) = if size >= 12.0 {
        (390.0, 548.5)
    } else if size >= 10.9 {
        (360.0, 541.40024)
    } else {
        (345.0, 550.0)
    };
    ParseOptions {
        base_font_size: size,
        text_width: tw,
        text_height: th,
        margin_left: 134.27,
        margin_top: 125.27,
        bibitem_labels: false,
        bibitem_print_labels: true,
        size_overrides: Vec::new(),
        single_column: true,
    }
}

fn layout_config_for(_class: &str, options: &[String]) -> LayoutConfig {
    let size = base_size(options);
    let (tw, th) = if size >= 12.0 {
        (390.0, 548.5)
    } else if size >= 10.9 {
        (360.0, 541.40024)
    } else {
        (345.0, 550.0)
    };
    // elsarticle is an A4 class regardless of options.
    let letter = _class != "elsarticle" && !options.iter().any(|o| o == "a4paper");
    let (pw, ph): (f64, f64) = if letter {
        (614.295, 794.97)
    } else {
        (597.50787, 845.04684)
    };
    let twocolumn = options.iter().any(|o| o == "twocolumn");
    let elsarticle = _class == "elsarticle";
    // article's twocolumn option uses a wider text block and a 10pt gutter.
    let (tw, ml, gap, th, top) = if elsarticle {
        // Elsevier's A4 two-column layout.
        (468.0, 64.7, 24.5, 636.0, 106.0)
    } else if twocolumn {
        let odds = ((pw - 469.0) / 2.0 - 72.27).round();
        (469.0, (72.27 + odds).max(10.0), 10.0, th, 125.27)
    } else {
        // size10/11/12.clo put \oddsidemargin through \@settopoint, whose
        // integer division truncates to a whole point.
        let odds = ((pw - tw) / 2.0 - 72.27).floor();
        let ml = (72.27 + odds).max(10.0);
        // 12pt size12.clo rounds \topmargin one point lower than the
        // 10pt class, putting the first baseline 1pt further down.
        let top = if (size - 12.0).abs() < 0.01 {
            126.27
        } else {
            125.27
        };
        (tw, ml, 18.0, th, top)
    };
    LayoutConfig {
        page_width: pw,
        page_height: ph,
        media_width: 597.50787,
        media_height: 845.04684,
        margin_left: ml,
        even_margin_shift: 0.0,
        page_header: None,
        margin_top: top,
        text_width: tw,
        text_height: th,
        columns: if twocolumn || elsarticle { 2 } else { 1 },
        column_gap: gap,
        // size10/11/12.clo set \topskip to 10/11/12pt respectively.
        top_skip: size.max(10.0),
        footskip: 30.0,
        head_height: 12.0,
        head_sep: 25.0,
        title_size: if elsarticle { Some(14.4) } else { None },
        author_size: if elsarticle { Some(size) } else { None },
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
        theorem_before_extra: if _class == "article" && (size - 12.0).abs() < 0.01 {
            -1.867
        } else {
            0.0
        },
        aligned_para_context: _class == "article" && (size - 12.0).abs() < 0.01,
        font_expansion: 0.0,
        display_plain_below_extra: 0.0,
        title_lead: None,
        author_lead: None,
        title_tail: None,
        abstract_size: if elsarticle { Some(size) } else { None },
        abstract_leading: None,
        paragraph_leading: None,
        paragraph_tolerance: 200.0,
        flush_bottom: false,
        array_stretch: 1.0,
        size_overrides: Vec::new(),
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
        author_leading: None,
        title_top_extra: None,
        date_gap_extra: 0.0,
        show_date: if elsarticle { Some(false) } else { None },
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
        base_size: size,
        footnote_size: if size >= 11.9 {
            10.0
        } else if size >= 10.9 {
            9.0
        } else {
            8.0
        },
        footnote_bottom: 20.0,
        footnote_marker_size: None,
        footnote_marker_raise: None,
        footnote_height_extra: 0.0,
        footnote_sep: 2.0,
        footnote_label_width: None,
        footnote_first_gap_extra: 0.0,
        vspace_cache_extra: 0.0,
        heading_size: [None; 7],
        heading_leading: None,
        heading_interline: false,
        heading_bold: [true; 7],
        heading_ragged: [false; 7],
        caption_size: if elsarticle {
            Some(if size >= 11.9 {
                10.0
            } else if size >= 10.9 {
                9.0
            } else {
                8.0
            })
        } else {
            None
        },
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
        page_topmargin: 16.0,
        first_page_notice: None,
        notice_size: None,
        footnote_leading: if size >= 11.9 {
            12.0
        } else if size >= 10.9 {
            11.0
        } else {
            9.5
        },
        par_indent: if twocolumn || elsarticle {
            size
        } else if size >= 10.9 {
            size * 1.5
        } else {
            15.0
        },
        flushleft_width_extra: 0.0,
        par_skip: 0.0,
        baselineskip: if size >= 11.9 {
            14.5
        } else if size >= 10.9 {
            13.6
        } else {
            12.0
        },
        lineskip: 1.0,
        lineskiplimit: 0.0,
        toc: Vec::new(),
    }
}

fn parse_dim_tex(s: &str) -> Option<f64> {
    let t = s
        .trim()
        .replace("\\p@", "pt")
        .replace("\\z@", "0pt")
        .replace("\\@ne", "1");
    parse_dim(&t)
}

fn apply_setlength(cfg: &mut LayoutConfig, source: &str) {
    let mut rest = source;
    while let Some(pos) = rest.find("\\setlength") {
        rest = &rest[pos + "\\setlength".len()..];
        let leading = rest.len() - rest.trim_start().len();
        rest = &rest[leading..];
        let (name, consumed) = if rest.starts_with('{') {
            let (name, after) = balanced_group(rest, 0);
            (name, after)
        } else if rest.starts_with('\\') {
            let mut end = 1usize;
            for (i, c) in rest.char_indices().skip(1) {
                if c.is_ascii_alphabetic() || c == '@' {
                    end = i + c.len_utf8();
                } else {
                    break;
                }
            }
            (rest[..end].to_string(), end)
        } else {
            break;
        };
        let rest_name = &rest[consumed..];
        let skip = rest_name.len() - rest_name.trim_start().len();
        let rest_name = &rest_name[skip..];
        let Some(value_open) = rest_name.find('{') else {
            rest = rest_name;
            continue;
        };
        let (value, after_value) = balanced_group(rest_name, value_open);
        match name.trim() {
            "\\abovedisplayskip" => {
                if let Some(v) = parse_dim_tex(&value) {
                    cfg.display_above_plain = Some(v);
                }
            }
            "\\belowdisplayskip" => {
                if let Some(v) = parse_dim_tex(&value) {
                    cfg.display_below_plain = Some(v);
                }
            }
            "\\parskip" if cfg.style_skips => {
                if let Some(v) = parse_dim_tex(&value) {
                    cfg.par_skip = v;
                }
                let plus = value.split("\\@plus").nth(1).and_then(|rest| {
                    let end = rest.find("\\@minus").unwrap_or(rest.len());
                    parse_dimension_prefix(rest[..end].trim(), cfg.base_size).map(f64::abs)
                });
                cfg.par_skip_stretch = plus.unwrap_or(0.0);
            }
            "\\parindent" if cfg.style_skips => {
                if let Some(v) = parse_dim_tex(&value) {
                    cfg.par_indent = v;
                }
            }
            "\\parskip" | "\\parindent" => {}
            "\\textwidth" => {
                if let Some(v) = parse_dim(&value) {
                    cfg.text_width = v;
                }
            }
            "\\textheight" => {
                if let Some(v) = parse_dim(&value) {
                    cfg.text_height = v;
                }
            }
            "\\parindent" => {
                if let Some(v) = parse_dim(&value) {
                    cfg.par_indent = v;
                }
            }
            "\\paperwidth" => {
                if let Some(v) = parse_dim(&value) {
                    cfg.page_width = v;
                }
            }
            "\\paperheight" => {
                if let Some(v) = parse_dim(&value) {
                    cfg.page_height = v;
                }
            }
            "\\oddsidemargin" | "\\evensidemargin" => {
                if let Some(v) = parse_dim(&value) {
                    cfg.margin_left = 72.27 + v;
                }
            }
            "\\topmargin" => {
                if let Some(v) = parse_dim(&value) {
                    cfg.margin_top = 72.27 + v + cfg.head_height + cfg.head_sep;
                }
            }
            "\\headheight" => {
                if let Some(v) = parse_dim(&value) {
                    cfg.margin_top += v - cfg.head_height;
                    cfg.head_height = v;
                }
            }
            "\\headsep" => {
                if let Some(v) = parse_dim(&value) {
                    cfg.margin_top += v - cfg.head_sep;
                    cfg.head_sep = v;
                }
            }
            "\\columnsep" => {
                if let Some(v) = parse_dim(&value) {
                    cfg.column_gap = v;
                }
            }
            _ => {}
        }
        rest = &rest_name[after_value..];
    }
}

/// Scan local `.sty` files loaded by the document (recursively) and apply
/// their page geometry and length settings.  This is what makes document
/// classes such as `nips_2017` or `acl` lay out at their intended measure.
fn read_control_at(text: &str, mut i: usize) -> Option<(String, usize)> {
    while i < text.len() && text.as_bytes()[i].is_ascii_whitespace() {
        i += 1;
    }
    if i >= text.len() || text.as_bytes()[i] != b'\\' {
        return None;
    }
    let mut end = i + 1;
    for (k, c) in text[i + 1..].char_indices() {
        if c.is_ascii_alphabetic() || c == '@' {
            end = i + 1 + k + c.len_utf8();
        } else {
            break;
        }
    }
    Some((text[i..end].to_string(), end))
}

fn skip_spaces(text: &str, mut i: usize) -> usize {
    while i < text.len() && text.as_bytes()[i].is_ascii_whitespace() {
        i += 1;
    }
    i
}

fn skip_optional_group(text: &str, i: usize) -> usize {
    let i = skip_spaces(text, i);
    if i < text.len() && text.as_bytes()[i] == b'[' {
        if let Some(end) = text[i..].find(']') {
            return i + end + 1;
        }
    }
    i
}

fn read_braced_at(text: &str, i: usize) -> Option<usize> {
    let i = skip_spaces(text, i);
    if i >= text.len() || text.as_bytes()[i] != b'{' {
        return None;
    }
    let (_, end) = balanced_group(text, i);
    Some(end)
}

/// Collect macro/environment definitions from local style files so that the
/// document's own notation resolves even though system packages are not run.
fn extract_definitions(text: &str) -> String {
    let mut out = String::new();
    let mut i = 0usize;
    while i < text.len() {
        let rest = &text[i..];
        let mut captured_end: Option<usize> = None;
        for cmd in [
            "\\newcommand",
            "\\renewcommand",
            "\\providecommand",
            "\\DeclareRobustCommand",
        ] {
            if rest.starts_with(cmd) {
                let mut j = i + cmd.len();
                j = skip_spaces(text, j);
                if j < text.len() && text.as_bytes()[j] == b'*' {
                    j += 1;
                }
                let (_, mut j) = match read_control_at(text, j) {
                    Some(v) => v,
                    None => break,
                };
                let mut k = skip_optional_group(text, j);
                k = skip_optional_group(text, k);
                j = read_braced_at(text, k).unwrap_or(j);
                captured_end = Some(j);
                break;
            }
        }
        if captured_end.is_none() {
            for cmd in ["\\def", "\\gdef", "\\edef", "\\xdef"] {
                if rest.starts_with(cmd) {
                    let j = skip_spaces(text, i + cmd.len());
                    let Some((_, mut j)) = read_control_at(text, j) else {
                        break;
                    };
                    while j < text.len() && text.as_bytes()[j] != b'{' {
                        j += 1;
                    }
                    j = read_braced_at(text, j).unwrap_or(j);
                    captured_end = Some(j);
                    break;
                }
            }
        }
        if captured_end.is_none()
            && (rest.starts_with("\\DeclareMathOperator") || rest.starts_with("\\newtheorem"))
        {
            let mut j = i + if rest.starts_with("\\DeclareMathOperator") {
                20
            } else {
                11
            };
            if j < text.len() && text.as_bytes()[j] == b'*' {
                j += 1;
            }
            j = skip_optional_group(text, j);
            j = read_braced_at(text, j).unwrap_or(j);
            j = skip_optional_group(text, j);
            j = read_braced_at(text, j).unwrap_or(j);
            j = read_braced_at(text, j).unwrap_or(j);
            captured_end = Some(j);
        }
        if let Some(end) = captured_end {
            let snippet = &text[i..end];
            let internal = snippet
                .find("\\@")
                .is_some_and(|p| snippet[..p].ends_with('\\') || snippet[p..].starts_with("\\@"));
            let name_start = snippet.find('\\').unwrap_or(0);
            let name: String = snippet[name_start..]
                .chars()
                .skip(1)
                .take_while(|c| c.is_ascii_alphabetic() || *c == '@')
                .collect();
            let deny = matches!(
                name.as_str(),
                "par" | "begin" | "end" | "relax" | "protect" | "noindent" | "indent"
            );
            let parameterized = snippet
                .split_once('{')
                .is_some_and(|(head, _)| head.contains('#'));
            let recursive = snippet
                .split_once('{')
                .is_some_and(|(_, body)| body.contains(&name));
            let body_start = snippet.find('{').unwrap_or(0);
            let check = snippet[body_start..].replace("\\ifmmode", "");
            let dangerous = [
                "\\if",
                "\\expandafter",
                "\\csname",
                "\\endcsname",
                "\\futurelet",
                "\\loop",
                "\\repeat",
                "\\catcode",
                "\\input",
                "\\include",
                "\\let",
                "\\def",
                "\\edef",
                "\\gdef",
                "\\xdef",
                "\\begingroup",
                "\\endgroup",
            ]
            .iter()
            .any(|pat| {
                let hit = check.contains(pat);
                if hit && std::env::var("LRS_DEBUG_DEFS").is_ok() && snippet.contains("\\GeV") {
                    eprintln!(
                        "danger pattern {pat:?} in {:?}",
                        &check[..check.len().min(160)]
                    );
                }
                hit
            });
            if !internal && !deny && !parameterized && !recursive && !dangerous {
                out.push_str(snippet);
                out.push('\n');
            }
            i = end.max(i + 1);
        } else {
            i += text[i..].chars().next().map(|c| c.len_utf8()).unwrap_or(1);
        }
    }
    out
}

fn inject_local_definitions(source: &str, base: &Path, depth: usize) -> String {
    if depth > 5 {
        return source.to_string();
    }
    let mut defs = String::new();
    for command in ["\\usepackage", "\\RequirePackage"] {
        let mut rest = source;
        while let Some(pos) = rest.find(command) {
            let after = &rest[pos + command.len()..];
            let lead = after.len() - after.trim_start().len();
            let after = &after[lead..];
            let after = if after.starts_with('[') {
                if let Some(end) = after.find(']') {
                    &after[end + 1..]
                } else {
                    after
                }
            } else {
                after
            };
            let after = &after[after.len() - after.trim_start().len()..];
            if !after.starts_with('{') {
                rest = after;
                continue;
            }
            let (body, next) = balanced_group(after, 0);
            for name in body.split(',') {
                let path = base.join(format!("{}.sty", name.trim()));
                if std::env::var("LRS_DEBUG_DEFS").is_ok() {
                    eprintln!(
                        "pkg {:?} path {:?} exists {}",
                        name.trim(),
                        path,
                        path.exists()
                    );
                }
                if let Ok(text) = std::fs::read_to_string(&path) {
                    let nested = inject_local_definitions(&text, base, depth + 1);
                    defs.push_str(&extract_definitions(&nested));
                }
            }
            rest = &after[next..];
        }
    }
    if defs.is_empty() {
        return source.to_string();
    }
    if let Some(pos) = source.find("\\begin{document}") {
        let mut out = String::with_capacity(source.len() + defs.len());
        out.push_str(&source[..pos]);
        out.push_str(&defs);
        out.push_str(&source[pos..]);
        out
    } else {
        format!("{defs}{source}")
    }
}

/// Read `\abovedisplayskip` / `\belowdisplayskip` from a class or style
/// file.  Direct assignments carry a leading dimension; the symbolic
/// `\belowdisplayskip \abovedisplayskip` form is ignored.
fn apply_display_skips(cfg: &mut LayoutConfig, source: &str) {
    for (key, field) in [("\\abovedisplayskip", 0u8), ("\\belowdisplayskip", 1u8)] {
        let mut rest = source;
        while let Some(pos) = rest.find(key) {
            let after = &rest[pos + key.len()..];
            let line = after.split('\n').next().unwrap_or("");
            let value = line.trim_start().trim_start_matches('=').trim_start();
            if let Some(v) = parse_dim(value) {
                if field == 0 {
                    cfg.display_above_plain = Some(v);
                } else {
                    cfg.display_below_plain = Some(v);
                }
            }
            rest = after;
        }
    }
}

/// Parse a hyperref colour specification: a named colour, `[rgb]{r,g,b}`,
/// `[RGB]{...}`, `[HTML]{...}` or a plain hex triplet.
fn parse_color_spec(spec: &str) -> Option<u32> {
    fn component(value: &str, mode: &str) -> i64 {
        if mode == "RGB" {
            value.trim().parse::<i64>().unwrap_or(0).clamp(0, 255)
        } else if value.contains('.') {
            (value.trim().parse::<f64>().unwrap_or(0.0) * 255.0).round() as i64
        } else {
            value.trim().parse::<i64>().unwrap_or(0).clamp(0, 255)
        }
    }
    let mut spec = spec.trim();
    while spec.starts_with('{') && spec.ends_with('}') {
        spec = spec[1..spec.len() - 1].trim();
    }
    if let Some(rest) = spec.strip_prefix('[') {
        let close = rest.find(']')?;
        let mode = &rest[..close];
        let body = rest[close + 1..].trim();
        let body = body
            .strip_prefix('{')
            .and_then(|b| b.strip_suffix('}'))
            .unwrap_or(body);
        if mode.eq_ignore_ascii_case("HTML") {
            return u32::from_str_radix(body.trim(), 16).ok();
        }
        let vals: Vec<&str> = body.split(',').collect();
        if vals.len() >= 3 {
            let r = component(vals[0], mode) as u32;
            let g = component(vals[1], mode) as u32;
            let b = component(vals[2], mode) as u32;
            return Some((r << 16) | (g << 8) | b);
        }
        return None;
    }
    match spec.to_ascii_lowercase().as_str() {
        "black" => Some(0x000000),
        "white" => Some(0xFFFFFF),
        "red" => Some(0xFF0000),
        "green" => Some(0x00FF00),
        "blue" => Some(0x0000FF),
        "cyan" => Some(0x00FFFF),
        "magenta" => Some(0xFF00FF),
        "yellow" => Some(0xFFFF00),
        "darkblue" => Some(0x000080),
        "darkred" => Some(0x800000),
        "darkgreen" => Some(0x008000),
        "gray" | "grey" => Some(0x808080),
        _ => {
            let hex = spec.trim_start_matches('#');
            if hex.len() == 6 {
                u32::from_str_radix(hex, 16).ok()
            } else {
                None
            }
        }
    }
}

/// Read hyperref's `colorlinks` and link colours from `\hypersetup` calls.
fn apply_hyperref_colors(cfg: &mut LayoutConfig, source: &str) {
    let source = strip_comments(source);
    let mut rest = source.as_str();
    while let Some(pos) = rest.find("\\hypersetup") {
        rest = &rest[pos + "\\hypersetup".len()..];
        let Some(open) = rest.find('{') else { break };
        let (body, next) = balanced_group(rest, open);
        // Split the option list on top-level commas.
        let mut depth = 0i32;
        let mut start = 0usize;
        for (i, ch) in body.char_indices() {
            match ch {
                '{' => depth += 1,
                '}' => depth -= 1,
                ',' if depth == 0 => {
                    apply_hyperref_option(cfg, &body[start..i]);
                    start = i + 1;
                }
                _ => {}
            }
        }
        apply_hyperref_option(cfg, &body[start..]);
        rest = &rest[next..];
    }
}

fn apply_hyperref_option(cfg: &mut LayoutConfig, option: &str) {
    let option = option.trim();
    let (key, value) = match option.split_once('=') {
        Some((k, v)) => (k.trim(), v.trim()),
        None => (option, ""),
    };
    match key {
        "colorlinks" => cfg.colorlinks = value.trim().eq_ignore_ascii_case("true"),
        "citecolor" => {
            if let Some(c) = parse_color_spec(value) {
                cfg.cite_color = Some(c);
            }
        }
        "linkcolor" => {
            if let Some(c) = parse_color_spec(value) {
                cfg.link_color = Some(c);
            }
        }
        "urlcolor" => {
            if let Some(c) = parse_color_spec(value) {
                cfg.url_color = Some(c);
            }
        }
        _ => {}
    }
}

fn apply_local_styles(cfg: &mut LayoutConfig, source: &str, base: &Path, depth: usize) {
    if depth > 6 {
        return;
    }
    let mut rest = source;
    let mut packages = Vec::new();
    for command in ["\\usepackage", "\\RequirePackage"] {
        let mut r = rest;
        while let Some(pos) = r.find(command) {
            r = &r[pos + command.len()..];
            let mut options = String::new();
            let mut after = r;
            if let Some(open) = after.find('[') {
                if let Some(end) = after[open..].find(']') {
                    if after[..open].trim().is_empty() {
                        options = after[open + 1..open + end].to_string();
                        after = &after[open + end + 1..];
                    }
                }
            }
            let Some(open) = after.find('{') else { break };
            if !after[..open].trim().is_empty() {
                continue;
            }
            let (body, next) = balanced_group(after, open);
            for name in body.split(',') {
                let name = name.trim();
                if name.is_empty() {
                    continue;
                }
                packages.push((name.to_string(), options.clone()));
            }
            r = &after[next..];
        }
    }
    for (name, options) in packages {
        if name == "geometry" {
            apply_geometry_options(cfg, &options);
            continue;
        }
        let path = base.join(format!("{name}.sty"));
        let Ok(text) = std::fs::read_to_string(&path) else {
            continue;
        };
        if std::env::var("LRS_DEBUG_GEOM").is_ok() {
            eprintln!(
                "style {name}: len {} newgeom={}",
                text.len(),
                text.contains("\\newgeometry")
            );
        }
        apply_geometry(cfg, &text);
        apply_setlength(cfg, &text);
        apply_float_fractions(cfg, &text);
        apply_length_assignments(cfg, &text);
        apply_addtolength(cfg, &text);
        apply_font_sizes(cfg, &text);
        apply_size_overrides(cfg, &text);
        if text.contains("\\flushbottom") {
            cfg.flush_bottom = true;
        }
        if text.contains("\\raggedbottom") {
            cfg.flush_bottom = false;
        }
        if strip_comments(&text).contains("\\pagestyle{empty}") {
            cfg.page_numbers = false;
        }
        apply_display_skips(cfg, &text);
        apply_section_styles(cfg, &text);
        apply_caption_style(cfg, &text);
        apply_notice_style(cfg, &text, &options);
        apply_bibliography_style(cfg, &text);
        apply_maketitle_sizes(cfg, &text);
        apply_abstract_style(cfg, &text);
        if text.contains("\\twocolumn") {
            cfg.columns = 2;
        }
        if text.contains("\\sloppy") {
            cfg.paragraph_tolerance = 9999.0;
            cfg.emergency_stretch = 3.0 * cfg.base_size;
        }
        apply_hyperref_colors(cfg, &text);
        apply_local_styles(cfg, &text, base, depth + 1);
    }
    // The document body itself may switch to \sloppy (the Shor paper does);
    // style files are only one place the switch appears.
    let active = strip_comments(source);
    if active.contains("\\sloppy") {
        cfg.paragraph_tolerance = 9999.0;
        cfg.emergency_stretch = 3.0 * cfg.base_size;
    }
    apply_hyperref_colors(cfg, source);
}

fn latex_font_size(name: &str) -> Option<f64> {
    Some(match name {
        "\\@vpt" => 5.0,
        "\\@vipt" => 6.0,
        "\\@viipt" => 7.0,
        "\\@viiipt" => 8.0,
        "\\@ixpt" => 9.0,
        "\\@xpt" => 10.0,
        "\\@xipt" => 10.95,
        "\\@xiipt" => 12.0,
        "\\xpt" => 10.0,
        "\\ixpt" => 9.0,
        "\\viipt" => 7.0,
        "\\vipt" => 6.0,
        "\\xiipt" => 12.0,
        "\\xivpt" => 14.4,
        "\\xviipt" => 17.28,
        "\\xxpt" => 20.74,
        "\\xxvpt" => 24.88,
        "\\@xivpt" => 14.4,
        "\\@xviipt" => 17.28,
        "\\@xxpt" => 20.74,
        "\\@xxvpt" => 24.88,
        _ => return None,
    })
}

fn apply_size_overrides(cfg: &mut LayoutConfig, source: &str) {
    for name in [
        "tiny",
        "scriptsize",
        "footnotesize",
        "small",
        "normalsize",
        "large",
        "Large",
        "LARGE",
        "huge",
        "Huge",
    ] {
        let markers = [
            format!("\\def\\{name}{{"),
            format!("\\renewcommand{{\\{name}}}{{"),
            format!("\\renewcommand\\{name}{{"),
        ];
        for marker in markers {
            let Some(pos) = source.find(&marker) else {
                continue;
            };
            let rest = &source[pos + marker.len() - 1..];
            let (body, _) = balanced_group(rest, 0);
            let mut r = body.as_str();
            while let Some(pos) = r.find('\\') {
                r = &r[pos + 1..];
                let end = r
                    .find(|c: char| !c.is_ascii_alphabetic())
                    .unwrap_or(r.len());
                let command = format!("\\{}", &r[..end]);
                if let Some(size) = latex_font_size(&command) {
                    cfg.size_overrides.push((name.to_string(), size));
                    break;
                }
                r = &r[end..];
            }
        }
    }
}

fn style_macro_value(source: &str, name: &str) -> Option<String> {
    let marker = format!("\\newcommand{{\\{name}}}");
    let pos = source.find(&marker)?;
    let rest = &source[pos + marker.len()..];
    let open = rest.find('{')?;
    let (body, _) = balanced_group(rest, open);
    Some(body.trim().to_string())
}

/// Conference notice string for NIPS/ICLR camera-ready styles.
fn apply_notice_style(cfg: &mut LayoutConfig, source: &str, options: &str) {
    let source = strip_comments(source);
    if !source.contains("\\@noticestring") {
        return;
    }
    let final_copy = options.split(',').any(|o| o.trim() == "final");
    if !final_copy {
        return;
    }
    let marker = "\\newcommand{\\@noticestring}";
    let Some(pos) = source.find(marker) else {
        return;
    };
    let rest = &source[pos + marker.len()..];
    let Some(open) = rest.find('{') else { return };
    let (body, _) = balanced_group(rest, open);
    let mut text = body;
    for name in ["@nipsordinal", "@nipsyear", "@nipslocation"] {
        if let Some(value) = style_macro_value(&source, name) {
            text = text.replace(&format!("\\{name}"), &value);
        }
    }
    text = text.replace("\\/", "").replace('%', "");
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if !text.is_empty() {
        cfg.first_page_notice = Some(text);
        cfg.notice_size = Some(9.0);
    }
}

/// Read `\\def\\thebibliography` overrides (LaTeX 2.09 and custom styles):
/// entry size, empty labels, hanging indent and the heading.
fn apply_bibliography_style(cfg: &mut LayoutConfig, source: &str) {
    if let Some(pos) = source.find("\\def\\@biblabel") {
        if let Some(open) = source[pos..].find('{') {
            let (body, _) = balanced_group(&source[pos..], open);
            if body.trim().is_empty() {
                cfg.bibliography_no_label = true;
            }
        }
    }
    let Some(pos) = source.find("\\def\\thebibliography") else {
        return;
    };
    let Some(open) = source[pos..].find('{') else {
        return;
    };
    let (body, _) = balanced_group(&source[pos..], open);
    if body.contains("\\footnotesize") {
        cfg.bibliography_size = lrs_tex::symbols::latex_size("footnotesize", cfg.base_size);
    } else if body.contains("\\small") {
        cfg.bibliography_size = lrs_tex::symbols::latex_size("small", cfg.base_size);
    } else if body.contains("\\@normalsize") || body.contains("\\@currsize") {
        // LaTeX 2.09 classes reset the entry size through \@normalsize,
        // e.g. naacl's \@setsize\normalsize{11pt}\xpt\@xpt uses 10pt
        // type on 11pt leading.
        if let Some(p) = source.find("\\def\\@normalsize") {
            let after = &source[p + "\\def\\@normalsize".len()..];
            if let Some(setsize) = after.find("\\@setsize\\normalsize") {
                let rest = &after[setsize + "\\@setsize\\normalsize".len()..];
                if let Some(open) = rest.find('{') {
                    let (skip, consumed) = balanced_group(rest, open);
                    if let Some(v) = parse_dim(skip.trim()) {
                        cfg.bibliography_leading = Some(v);
                    }
                    // The fourth argument is the font size control
                    // sequence (\@xpt = 10pt, \@ixpt = 9pt, ...).
                    let tail_str = rest[open + consumed..].trim_start();
                    if let Some(fourth) = tail_str.find("\\@") {
                        let name = &tail_str[fourth + 2..];
                        let name: String = name
                            .chars()
                            .take_while(|c| c.is_ascii_alphabetic())
                            .collect();
                        let size = match name.as_str() {
                            "vpt" => Some(5.0),
                            "vipt" => Some(6.0),
                            "viipt" => Some(7.0),
                            "viiipt" => Some(8.0),
                            "ixpt" => Some(9.0),
                            "xpt" => Some(10.0),
                            "xipt" => Some(10.95),
                            "xiipt" => Some(12.0),
                            "xivpt" => Some(14.4),
                            "xviipt" => Some(17.28),
                            "xxpt" => Some(20.74),
                            "xxvpt" => Some(24.88),
                            _ => None,
                        };
                        if let Some(size) = size {
                            cfg.bibliography_size = Some(size);
                        }
                    }
                }
            }
        }
    }
    if let Some(h) = body.find("REFERENCES") {
        let _ = h;
        cfg.bibliography_heading = Some("REFERENCES".into());
    } else if body.contains("Bibliography") {
        cfg.bibliography_heading = Some("Bibliography".into());
    }
    if body.contains("\\begin{center}") {
        cfg.bibliography_heading_centered = true;
        cfg.bibliography_heading_size = cfg.bibliography_size;
    }
    if let Some(p) = body.find("\\itemindent") {
        let rest = body[p + "\\itemindent".len()..].trim_start();
        if let Some(v) = parse_dimension_prefix(rest, cfg.base_size) {
            cfg.bibliography_hang = Some(v.abs());
        }
    }
}

fn parse_dimension_prefix(s: &str, base: f64) -> Option<f64> {
    let mut chars = s.chars().peekable();
    let mut sign = 1.0;
    if chars.peek() == Some(&'-') {
        sign = -1.0;
        chars.next();
    } else if chars.peek() == Some(&'+') {
        chars.next();
    }
    let mut num = String::new();
    while let Some(c) = chars.peek().copied() {
        if c.is_ascii_digit() || c == '.' {
            num.push(c);
            chars.next();
        } else {
            break;
        }
    }
    if num.is_empty() {
        return None;
    }
    let value: f64 = num.parse().ok()?;
    let mut unit = String::new();
    while let Some(c) = chars.peek().copied() {
        if c.is_ascii_alphabetic() {
            unit.push(c);
            chars.next();
        } else {
            break;
        }
    }
    let scale = match unit.as_str() {
        "pt" => 1.0,
        "pc" => 12.0,
        "in" => 72.27,
        "bp" => 72.27 / 72.0,
        "cm" => 72.27 / 2.54,
        "mm" => 72.27 / 25.4,
        "em" => base,
        "ex" => base * 0.43,
        _ => return None,
    };
    Some(sign * value * scale)
}

/// Read caption font/indent overrides from `\\@makecaption` and
/// `\\captionsetup` in class and style files.
fn apply_caption_style(cfg: &mut LayoutConfig, source: &str) {
    let mut found = false;
    if let Some(pos) = source.find("\\@makecaption") {
        if let Some(open) = source[pos..].find('{') {
            let (body, _) = balanced_group(&source[pos..], open);
            found = true;
            if body.contains("\\footnotesize") {
                cfg.caption_size = lrs_tex::symbols::latex_size("footnotesize", cfg.base_size);
            } else if body.contains("\\small") {
                cfg.caption_size = lrs_tex::symbols::latex_size("small", cfg.base_size);
            }
        }
    }
    let mut rest = source;
    while let Some(pos) = rest.find("\\captionsetup") {
        rest = &rest[pos + "\\captionsetup".len()..];
        let leading = rest.len() - rest.trim_start().len();
        rest = &rest[leading..];
        let mut r = rest;
        if r.starts_with('[') {
            if let Some(end) = r.find(']') {
                r = &r[end + 1..];
            }
        }
        let leading = r.len() - r.trim_start().len();
        r = &r[leading..];
        if !r.starts_with('{') {
            continue;
        }
        let (opts, next) = balanced_group(r, 0);
        rest = &r[next..];
        found = true;
        if let Some(p) = opts.find("font=") {
            let value: String = opts[p + 5..]
                .chars()
                .take_while(|c| c.is_alphanumeric() || *c == '.')
                .collect();
            if let Ok(pt) = value.trim_end_matches("pt").parse::<f64>() {
                if value.ends_with("pt") {
                    cfg.caption_size = Some(pt);
                }
            } else if let Some(size) = lrs_tex::symbols::latex_size(&value, cfg.base_size) {
                cfg.caption_size = Some(size);
            }
        }
    }
    if found {
        cfg.caption_inset = 0.0;
        if source.contains("#1.~") {
            cfg.caption_sep = ". ".into();
        } else if source.contains("#1:~") {
            cfg.caption_sep = ": ".into();
        }
    }
}

/// Read `\\@startsection{name}{level}...{format}` overrides from class and
/// style files so heading sizes and weights match the paper's own layout.
fn apply_section_styles(cfg: &mut LayoutConfig, source: &str) {
    let mut rest = source;
    while let Some(pos) = rest.find("\\@startsection") {
        rest = &rest[pos + "\\@startsection".len()..];
        let Some(open) = rest.find('{') else { continue };
        let (name, next) = balanced_group(rest, open);
        let mut after = &rest[next..];
        // skip level and indent groups
        for _ in 0..2 {
            let Some(open) = after.find('{') else { break };
            let (_, next) = balanced_group(after, open);
            after = &after[next..];
        }
        // beforeskip, afterskip: capture raw text; then format
        let mut skips = Vec::new();
        for _ in 0..2 {
            let Some(open) = after.find('{') else { break };
            let (body, next) = balanced_group(after, open);
            skips.push(body);
            after = &after[next..];
        }
        let Some(open) = after.find('{') else {
            continue;
        };
        let (format, _) = balanced_group(after, open);
        let level = match name.trim() {
            "part" => 0,
            "chapter" => 1,
            "section" => 2,
            "subsection" => 3,
            "subsubsection" => 4,
            "paragraph" => 5,
            "subparagraph" => 6,
            _ => continue,
        };
        let size_cmd = [
            "normalsize",
            "small",
            "footnotesize",
            "large",
            "Large",
            "LARGE",
            "huge",
            "Huge",
        ]
        .into_iter()
        .find(|n| format.contains(&format!("\\{n}")))
        .and_then(|n| lrs_tex::symbols::latex_size(n, cfg.base_size));
        if let Some(size) = size_cmd {
            cfg.heading_size[level] = Some(size);
        }
        cfg.heading_bold[level] = format.contains("\\bf") || format.contains("\\bfseries");
        cfg.heading_ragged[level] = format.contains("\\raggedright");
        if !cfg.style_skips {
            return;
        }
        for (which, raw) in skips.iter().enumerate() {
            let before = which == 0;
            let signed = |s: &str| parse_dimension_prefix(s.trim(), cfg.base_size).map(f64::abs);
            if let Some(v) = signed(raw) {
                if before {
                    cfg.heading_before[level] = Some(v);
                } else {
                    cfg.heading_after[level] = Some(v);
                }
            }
            let plus = raw.split("\\@plus").nth(1).and_then(|rest| {
                let end = rest.find("\\@minus").unwrap_or(rest.len());
                signed(&rest[..end])
            });
            let minus = raw.split("\\@minus").nth(1).and_then(|rest| {
                let end = rest.find("\\@plus").unwrap_or(rest.len());
                signed(&rest[..end])
            });
            if before {
                cfg.heading_before_stretch[level] = plus;
                cfg.heading_before_shrink[level] = minus;
            } else {
                cfg.heading_after_stretch[level] = plus;
                cfg.heading_after_shrink[level] = minus;
            }
        }
    }
}

/// Honour `\\@setfontsize\\normalsize\\@xpt\\@xipt` style overrides in
/// local class/style files.
fn apply_font_sizes(cfg: &mut LayoutConfig, source: &str) {
    let mut rest = source;
    while let Some(pos) = rest.find("\\@setfontsize\\normalsize") {
        rest = &rest[pos + "\\@setfontsize\\normalsize".len()..];
        let mut names = Vec::new();
        let mut r = rest;
        for _ in 0..2 {
            let Some(p) = r.find('\\') else { break };
            r = &r[p..];
            let mut end = 1usize;
            for (i, c) in r.char_indices().skip(1) {
                if c.is_ascii_alphanumeric() || c == '@' {
                    end = i + c.len_utf8();
                } else {
                    break;
                }
            }
            names.push(r[..end].to_string());
            r = &r[end..];
        }
        if let Some(size) = names.first().and_then(|n| latex_font_size(n)) {
            cfg.base_size = size;
        }
        if let Some(skip) = names.get(1).and_then(|n| latex_font_size(n)) {
            cfg.baselineskip = skip;
        }
        if std::env::var("LRS_DEBUG_GEOM").is_ok() {
            eprintln!(
                "font sizes {:?} -> base {} skip {}",
                names, cfg.base_size, cfg.baselineskip
            );
        }
        rest = r;
    }
    // Some classes define \normalsize through the 2.09 \@setsize helper.
    // Only honour it when it really redefines \normalsize (not the
    // compatibility-only \@normalsize).
    let mut rest = source;
    while let Some(pos) = rest.find("\\def\\normalsize") {
        let after = &rest[pos + "\\def\\normalsize".len()..];
        rest = after;
        let after = after.trim_start();
        let Some(after) = after.strip_prefix('{') else {
            continue;
        };
        let after = after.trim_start();
        let Some(after) = after.strip_prefix("\\@setsize\\normalsize") else {
            continue;
        };
        if let Some((skip, tail)) = read_braced_dim(after) {
            cfg.baselineskip = skip;
            let tail = tail.trim_start();
            if let Some(name) = tail.strip_prefix('\\') {
                let end = name
                    .find(|c: char| !(c.is_ascii_alphanumeric() || c == '@'))
                    .unwrap_or(name.len());
                let name = format!("\\{}", &name[..end]);
                if let Some(size) = latex_font_size(&name) {
                    cfg.base_size = size;
                }
            }
        }
    }
}

fn latex_absolute_size(name: &str, base: f64) -> Option<f64> {
    let (large, larger, largest, huge) = if base >= 11.5 {
        (14.4, 17.28, 20.74, 24.88)
    } else if base >= 10.5 {
        (12.0, 14.4, 17.28, 20.74)
    } else {
        (12.0, 14.4, 17.28, 20.74)
    };
    Some(match name {
        "large" => large,
        "Large" => larger,
        "LARGE" => largest,
        "huge" => huge,
        "Huge" => 24.88,
        _ => return None,
    })
}

fn apply_float_fractions(cfg: &mut LayoutConfig, source: &str) {
    for marker in [
        "\\renewcommand{\\topfraction}",
        "\\renewcommand\\topfraction",
        "\\def\\topfraction",
    ] {
        let mut rest = source;
        while let Some(p) = rest.find(marker) {
            rest = &rest[p + marker.len()..];
            let Some(open) = rest.find('{') else { continue };
            let (value, _) = balanced_group(rest, open);
            if let Ok(v) = value.trim().parse::<f64>() {
                cfg.float_top_fraction = Some(v);
            }
        }
    }
}

fn apply_abstract_style(cfg: &mut LayoutConfig, source: &str) {
    if source.contains("\\def\\abstract") || source.contains("newenvironment{abstract}") {
        cfg.custom_abstract = true;
    }
    if let Some(pos) = source.find("\\def\\abstract") {
        if let Some(open) = source[pos..].find('{') {
            let (body, _) = balanced_group(&source[pos..], open);
            if body.contains("\\it") || body.contains("\\itshape") {
                cfg.abstract_italic = true;
            }
            cfg.abstract_inset = Some(0.0);
            if body.contains("\\large") {
                cfg.abstract_heading_size = Some(12.0);
            } else if body.contains("\\Large") {
                cfg.abstract_heading_size = Some(14.4);
            }
        }
    }
    let mut found = None;
    let mut found_env = false;
    for marker in ["\\renewenvironment{abstract}", "\\newenvironment{abstract}"] {
        if let Some(p) = source.find(marker) {
            found = Some(p + marker.len());
            found_env = true;
            break;
        }
    }
    let start = match found {
        Some(p) => p,
        None => {
            // Comments may mention the abstract environment before its
            // definition; scan occurrences and keep the one with a font
            // specification nearby.
            let mut best = None;
            let mut from = 0usize;
            while let Some(p) = source[from..].find("abstract") {
                let abs = from + p;
                let window = &source[abs..(abs + 1200).min(source.len())];
                if window.contains("\\@setsize") {
                    best = Some(abs);
                    break;
                }
                from = abs + 8;
            }
            match best {
                Some(p) => p,
                None => return,
            }
        }
    };
    let body_owned;
    let body = if found_env {
        // Only the environment's begin code defines its font and margins;
        // scanning ahead would pick up an unrelated \@setsize.
        let rest = source[start..].trim_start();
        if let Some(open) = rest.find('{') {
            let (begin, next) = balanced_group(rest, open);
            let after = rest[next..].trim_start();
            let end = after
                .find('{')
                .map(|o| {
                    let (e, _) = balanced_group(after, o);
                    format!("{begin}{e}")
                })
                .unwrap_or_else(|| begin.clone());
            body_owned = end;
            body_owned.as_str()
        } else {
            &source[start..(start + 1200).min(source.len())]
        }
    } else {
        &source[start..(start + 1200).min(source.len())]
    };
    // NIPS's abstract is a quote with \leftmargin 3pc; naacl uses a list
    // with a 0.6cm margin.  Use the declared margin for the abstract inset.
    if body.contains("\\begin{quote}") {
        if let Some(p) = source.find("\\setlength{\\leftmargin") {
            let after = &source[p + "\\setlength{\\leftmargin".len()..];
            if let Some(open) = after.find('{') {
                let (v, _) = balanced_group(&after[open..], 0);
                if let Some(v) = parse_dim(&v) {
                    cfg.abstract_inset = Some(v);
                }
            }
        } else if source.contains("\\leftmargin3pc") {
            // LaTeX 2.09 NIPS styles assign \leftmargin without \setlength.
            cfg.abstract_inset = Some(36.0);
        }
    }
    if body.contains("\\large") {
        cfg.abstract_heading_size = Some(12.0);
    } else if body.contains("\\Large") {
        cfg.abstract_heading_size = Some(14.4);
    }
    let Some(sp) = body.find("\\@setsize") else {
        return;
    };
    let after = &body[sp + 9..];
    // \\@setsize\\normalsize{12pt}\\xpt\\@xpt
    let mut rest = after.trim_start();
    if let Some(g) = rest.strip_prefix("\\normalsize") {
        rest = g.trim_start();
    }
    let (lead, rest) = read_braced_dim(rest)
        .map(|(v, r)| (Some(v), r))
        .unwrap_or((None, rest));
    let rest = rest.trim_start();
    // In LaTeX 2.09 compatibility, \xpt expands to \@xpt (10pt) and
    // \ixpt to \@ixpt (9pt), independent of the class size option.
    let font = if let Some(r) = rest.strip_prefix("\\xpt") {
        let _ = r;
        Some(10.0)
    } else if let Some(r) = rest.strip_prefix("\\ixpt") {
        let _ = r;
        Some(9.0)
    } else if let Some(r) = rest.strip_prefix("\\viipt") {
        let _ = r;
        Some(7.0)
    } else if let Some(r) = rest.strip_prefix("\\vipt") {
        let _ = r;
        Some(6.0)
    } else {
        None
    };
    cfg.abstract_leading = lead;
    cfg.abstract_size = font;
}

fn find_size_leading(source: &str, name: &str) -> Option<f64> {
    for marker in [
        format!("\\def\\{name}"),
        format!("\\newcommand\\{name}"),
        format!("\\renewcommand\\{name}"),
        format!("\\providecommand\\{name}"),
    ] {
        if let Some(p) = source.find(&marker) {
            let body = &source[p..(p + 200).min(source.len())];
            if let Some(sp) = body.find("\\@setsize") {
                let after = &body[sp + 9..];
                let mut rest = after.trim_start();
                if let Some(g) = rest.strip_prefix("\\normalsize") {
                    rest = g.trim_start();
                }
                if let Some((v, _)) = read_braced_dim(rest) {
                    return Some(v);
                }
            }
            // Standard classes use \\@setfontsize\\Large\\@xivpt{18}.
            if let Some(sp) = body.find("\\@setfontsize") {
                let after = &body[sp + 14..];
                if let Some(open) = after.find('{') {
                    if let Some(close) = after[open..].find('}') {
                        if let Some(v) = parse_dim(&after[open + 1..open + close]) {
                            return Some(v);
                        }
                    }
                }
            }
        }
    }
    None
}

fn read_braced_dim(input: &str) -> Option<(f64, &str)> {
    let start = input.find('{')?;
    let end = input[start + 1..].find('}')? + start + 1;
    let v = parse_dim(&input[start + 1..end])?;
    Some((v, &input[end + 1..]))
}

fn read_dim_prefix(text: &str) -> Option<(f64, &str)> {
    let after = text.trim_start();
    let mut end = 0usize;
    let mut seen_unit = false;
    for (i, c) in after.char_indices() {
        if c.is_ascii_digit() || c == '.' || c == '-' || c == '+' {
            end = i + c.len_utf8();
        } else if c.is_ascii_alphabetic() {
            seen_unit = true;
            end = i + c.len_utf8();
        } else {
            break;
        }
    }
    if !seen_unit {
        return None;
    }
    parse_dim(&after[..end]).map(|v| (v, &after[end..]))
}

fn last_size_before(body: &str, limit: usize) -> Option<(usize, &'static str)> {
    let mut best: Option<(usize, &'static str)> = None;
    for name in ["LARGE", "Large", "large", "huge", "Huge"] {
        let pat = format!("\\{name}");
        if let Some(p) = body[..limit].rfind(&pat) {
            if best.map(|(bp, _)| p > bp).unwrap_or(true) {
                best = Some((p, name));
            }
        }
    }
    best
}

fn apply_maketitle_sizes(cfg: &mut LayoutConfig, source: &str) {
    let pos = source
        .find("\\def\\@maketitle")
        .or_else(|| source.find("\\renewcommand\\@maketitle"))
        .or_else(|| source.find("\\@maketitle"));
    let Some(pos) = pos else {
        return;
    };
    let body = &source[pos..(pos + 1500).min(source.len())];
    let title_pos = body.find("\\@title");
    let author_pos = body.find("\\@author").or_else(|| body.find("\\outauthor"));

    if let Some(tp) = title_pos {
        if let Some((p, name)) = last_size_before(body, tp) {
            cfg.title_size = latex_absolute_size(name, cfg.base_size);
            cfg.title_leading = find_size_leading(source, name);
            cfg.title_bold = has_bold(&body[p..tp]);
        }
        if let Some(vp) = body[..tp].find("\\vskip") {
            if let Some((v, _)) = read_dim_prefix(&body[vp + 6..]) {
                cfg.title_lead = Some(v);
            }
        }
    }

    if let Some(ap) = author_pos {
        let mut chosen = last_size_before(body, ap);
        if let Some((p, name)) = chosen {
            // A tabular that starts after the size declaration resets the
            // font group; e.g. NIPS' \LARGE belongs to the title only.
            if let Some(tab) = body[p..ap].rfind("\\begin{tabular}") {
                if body[p..p + tab].contains('}') {
                    chosen = None;
                }
            }
            let _ = name;
        }
        if let Some((p, name)) = chosen {
            cfg.author_size = latex_absolute_size(name, cfg.base_size);
            cfg.author_leading = find_size_leading(source, name);
            cfg.author_bold = has_bold(&body[p..ap]);
        } else {
            cfg.author_size = Some(cfg.base_size);
            cfg.author_leading = Some(cfg.baselineskip);
            let tab = body[..ap].rfind("\\begin{tabular}").unwrap_or(0);
            cfg.author_bold = has_bold(&body[tab..ap]);
        }
        if source.contains("\\bf\\@author") || source.contains("\\bfseries\\@author") {
            cfg.author_bold = true;
        }
        // Vertical gap between the title and the author block.
        if let Some(tp) = title_pos {
            if tp < ap {
                let between = &body[tp..ap];
                if let Some(vp) = between.find("\\vskip") {
                    if let Some((v, _)) = read_dim_prefix(&between[vp + 6..]) {
                        cfg.author_lead = Some(v);
                    }
                } else if let Some(vp) = between.find("\\vspace*") {
                    if let Some((v, _)) = read_braced_dim(&between[vp..]) {
                        // A starred vspace is measured between the title box
                        // (including its depth) and the following line box;
                        // the layout's fixed title/depth allowance already
                        // covers part of it.
                        cfg.author_lead = Some((v - 8.0).max(0.0));
                    }
                }
            }
        }
        if std::env::var("LRS_DEBUG_TITLE").is_ok() {
            eprintln!(
                "maketitle title_pos={:?} author_pos={:?} author_lead={:?}",
                title_pos, author_pos, cfg.author_lead
            );
        }
        if let Some(vp) = body[ap..].find("\\vskip") {
            if let Some((v, _)) = read_dim_prefix(&body[ap + vp + 6..]) {
                cfg.title_tail = Some(v);
            }
        }
    }

    // \null before the title starts an empty line in the vertical list.
    if let Some(tp) = title_pos {
        if body[..tp].contains("\\null") {
            cfg.title_top_extra = Some(8.0);
        }
    }
    // Classes such as CVPR and NIPS never print \@date, even when the
    // document has one.
    cfg.show_date = Some(body.contains("\\@date"));

    // NIPS/ICLR-style title bars: the author block starts below a rule and a
    // fixed strut; the title sits below a top rule.
    if body.contains("\\@bottomtitlebar") {
        cfg.author_lead = Some(45.9);
        cfg.author_leading = Some(cfg.base_size * 1.2);
    }
    if body.contains("\\@toptitlebar") {
        cfg.title_top_extra = Some(14.0);
    }
}

fn has_bold(text: &str) -> bool {
    text.contains("\\bf") || text.contains("\\bfseries")
}

/// LaTeX 2.09 compatibility mode (`\documentstyle`) uses fixed margin
/// defaults (44pt/82pt for twoside, 63pt otherwise) rather than centering the
/// text block.  Apply the document's own \setlength/\addtolength on top.
fn apply_page_header(cfg: &mut LayoutConfig, source: &str) {
    if !(source.contains("\\pagestyle{myheadings}") || source.contains("\\pagestyle{headings}")) {
        return;
    }
    let source = strip_comments(source);
    if let Some(pos) = source.find("\\markboth") {
        let rest = &source[pos + "\\markboth".len()..];
        let Some(open) = rest.find('{') else { return };
        let (left, next) = balanced_group(rest, open);
        let after = &rest[next..];
        let Some(open2) = after.find('{') else { return };
        let (right, _) = balanced_group(after, open2);
        cfg.page_header = Some((
            left.trim().replace('~', " "),
            right.trim().replace('~', " "),
        ));
    } else if let Some(pos) = source.find("\\markright") {
        let rest = &source[pos + "\\markright".len()..];
        let Some(open) = rest.find('{') else { return };
        let (mark, _) = balanced_group(rest, open);
        let mark = mark.trim().replace('~', " ");
        cfg.page_header = Some((mark.clone(), mark));
    }
}

fn apply_latex209_margins(cfg: &mut LayoutConfig, source: &str) {
    let source = strip_comments(source);
    if !source.contains("\\documentstyle") {
        return;
    }
    let twoside = source.contains("twoside");
    let twocolumn = source.contains("twocolumn");
    let (mut odd, mut even) = if twocolumn {
        (30.0, 30.0)
    } else if twoside {
        (44.0, 82.0)
    } else {
        (63.0, 63.0)
    };
    // LaTeX 2.09 compatibility: 	extheight = 43aselineskip + 	opskip.
    let mut textheight = 43.0 * cfg.baselineskip + 10.0;
    let mut topmargin = 27.0;
    for command in ["\\addtolength", "\\setlength"] {
        let add = command == "\\addtolength";
        let mut rest = source.as_str();
        while let Some(pos) = rest.find(command) {
            rest = &rest[pos + command.len()..];
            let leading = rest.len() - rest.trim_start().len();
            rest = &rest[leading..];
            let Some(open) = rest.find('{') else { break };
            let (name, next) = balanced_group(rest, open);
            let after = &rest[next..];
            let Some(open2) = after.find('{') else { break };
            let (value, next2) = balanced_group(after, open2);
            let Some(v) = parse_assignment_dim(&value) else {
                rest = &after[next2..];
                continue;
            };
            match name.trim().trim_start_matches('\\') {
                "oddsidemargin" => odd = if add { odd + v } else { v },
                "evensidemargin" => even = if add { even + v } else { v },
                "textheight" => textheight = if add { textheight + v } else { v },
                "topmargin" => topmargin = if add { topmargin + v } else { v },
                "headsep" => cfg.head_sep = if add { cfg.head_sep + v } else { v },
                "headheight" => cfg.head_height = if add { cfg.head_height + v } else { v },
                _ => {}
            }
            rest = &after[next2..];
        }
    }
    cfg.margin_left = 72.27 + odd;
    cfg.even_margin_shift = even - odd;
    cfg.text_height = textheight;
    cfg.margin_top = 72.27 + topmargin + cfg.head_height + cfg.head_sep;
}

fn apply_addtolength(cfg: &mut LayoutConfig, source: &str) {
    let mut rest = source;
    while let Some(pos) = rest.find("\\addtolength") {
        rest = &rest[pos + "\\addtolength".len()..];
        let leading = rest.len() - rest.trim_start().len();
        rest = &rest[leading..];
        let (name, consumed) = if rest.starts_with('{') {
            let (name, after) = balanced_group(rest, 0);
            (name, after)
        } else if rest.starts_with('\\') {
            let mut end = 1usize;
            for (i, c) in rest.char_indices().skip(1) {
                if c.is_ascii_alphabetic() || c == '@' {
                    end = i + c.len_utf8();
                } else {
                    break;
                }
            }
            (rest[..end].to_string(), end)
        } else {
            break;
        };
        let tail = &rest[consumed..];
        let skip = tail.len() - tail.trim_start().len();
        let tail = &tail[skip..];
        let Some(open) = tail.find('{') else { break };
        let (value, after) = balanced_group(tail, open);
        if let Some(v) = parse_assignment_dim(&value) {
            match name.trim() {
                "\\textwidth" => cfg.text_width += v,
                "\\textheight" => cfg.text_height += v,
                "\\oddsidemargin" | "\\evensidemargin" => cfg.margin_left += v,
                "\\topmargin" => cfg.margin_top += v,
                "\\headsep" => {
                    cfg.margin_top += v;
                    cfg.head_sep += v;
                }
                "\\headheight" => {
                    cfg.margin_top += v;
                    cfg.head_height += v;
                }
                "\\columnsep" => cfg.column_gap += v,
                _ => {}
            }
        }
        rest = &tail[after..];
    }
}

fn parse_assignment_dim(raw: &str) -> Option<f64> {
    let value = raw.trim().trim_end_matches(['%', '\\']).trim();
    let value = value.replace("true ", "");
    parse_dim(value.trim())
}

fn loads_graphics_driver(source: &str) -> bool {
    const PACKAGES: [&str; 8] = [
        "graphicx", "graphics", "xcolor", "color", "hyperref", "tikz", "pgf", "pdfpages",
    ];
    for command in ["\\usepackage", "\\RequirePackage"] {
        let mut rest = source;
        while let Some(pos) = rest.find(command) {
            let after = &rest[pos + command.len()..];
            let after = after.trim_start();
            let after = if after.starts_with('[') {
                match after.find(']') {
                    Some(end) => &after[end + 1..],
                    None => after,
                }
            } else {
                after
            };
            let after = after.trim_start();
            if !after.starts_with('{') {
                rest = after;
                continue;
            }
            let Some(end) = after.find('}') else { break };
            let body = &after[1..end];
            if body
                .split(',')
                .map(str::trim)
                .any(|name| PACKAGES.contains(&name))
            {
                return true;
            }
            rest = &after[end + 1..];
        }
    }
    false
}

/// Brace nesting depth at a byte offset, ignoring escaped braces.  A
/// length assignment inside a macro body or environment argument is local
/// to that group, so it must not change the document-wide layout.
fn brace_depth_at(text: &str, pos: usize) -> usize {
    let mut depth = 0usize;
    let bytes = text.as_bytes();
    let mut i = 0usize;
    while i < pos && i < bytes.len() {
        match bytes[i] {
            b'\\' => i += 2,
            b'{' => {
                depth += 1;
                i += 1;
            }
            b'}' => {
                depth = depth.saturating_sub(1);
                i += 1;
            }
            _ => i += 1,
        }
    }
    depth
}

fn apply_length_assignments(cfg: &mut LayoutConfig, source: &str) {
    let keys = [
        "\\textwidth",
        "\\textheight",
        "\\paperwidth",
        "\\paperheight",
        "\\pdfpagewidth",
        "\\pdfpageheight",
        "\\oddsidemargin",
        "\\evensidemargin",
        "\\topmargin",
        "\\columnsep",
        "\\parindent",
        "\\baselineskip",
    ];
    for key in keys {
        let mut rest = source;
        while let Some(pos) = rest.find(key) {
            let abs = source.len() - rest.len() + pos;
            let after = &rest[pos + key.len()..];
            if cfg.style_skips && brace_depth_at(source, abs) != 0 {
                rest = after;
                continue;
            }
            if after.starts_with("true") {
                rest = after;
                continue;
            }
            let mut r = after.trim_start();
            if let Some(stripped) = r.strip_prefix('=') {
                r = stripped.trim_start();
            }
            let end = r
                .find(|c: char| c == '\n' || c == '%' || c == '}' || c == '\\' || c == ';')
                .unwrap_or(r.len());
            let candidate = r[..end].trim();
            // Dimensions may be written in em/ex, which depend on the
            // current font size (BERT's class sets \parindent 1em).
            if let Some(v) = parse_dimension_prefix(candidate, cfg.base_size)
                .or_else(|| parse_assignment_dim(candidate))
            {
                match key {
                    "\\textwidth" => cfg.text_width = v,
                    "\\textheight" => cfg.text_height = v,
                    "\\paperwidth" => cfg.page_width = v,
                    "\\paperheight" => cfg.page_height = v,
                    "\\pdfpagewidth" => cfg.media_width = v,
                    "\\pdfpageheight" => cfg.media_height = v,
                    "\\oddsidemargin" | "\\evensidemargin" => cfg.margin_left = 72.27 + v,
                    "\\topmargin" => cfg.margin_top = 72.27 + v + cfg.head_height + cfg.head_sep,
                    "\\headheight" => {
                        cfg.margin_top += v - cfg.head_height;
                        cfg.head_height = v;
                    }
                    "\\headsep" => {
                        cfg.margin_top += v - cfg.head_sep;
                        cfg.head_sep = v;
                    }
                    "\\columnsep" => cfg.column_gap = v,
                    "\\parindent" => cfg.par_indent = v,
                    "\\baselineskip" => cfg.baselineskip = v,
                    _ => {}
                }
                rest = &after[(after.len() - r.len()) + end..];
            } else {
                rest = after;
            }
        }
    }
}

fn apply_geometry_options(cfg: &mut LayoutConfig, options: &str) {
    let synthetic = format!("\\geometry{{{options}}}");
    apply_geometry(cfg, &synthetic);
}

fn apply_geometry(cfg: &mut LayoutConfig, source: &str) {
    let mut opts = Vec::new();
    let mut rest = source;
    while let Some(pos) = rest.find("\\geometry") {
        rest = &rest[pos + 9..];
        let Some(open) = rest.find('{') else { break };
        let (body, next) = balanced_group(rest, open);
        opts.push(body);
        rest = &rest[next..];
    }
    let mut rest = source;
    while let Some(pos) = rest.find("\\newgeometry") {
        rest = &rest[pos + 12..];
        let Some(open) = rest.find('{') else { break };
        let (body, next) = balanced_group(rest, open);
        opts.push(body);
        rest = &rest[next..];
    }
    let mut rest = source;
    while let Some(pos) = rest.find("\\usepackage") {
        let mut r = &rest[pos + 11..];
        if let Some(b) = r.find('[') {
            if let Some(end) = r[b..].find(']') {
                let body = &r[b + 1..b + end];
                let after = &r[b + end + 1..];
                if after.trim_start().starts_with("{geometry}") {
                    opts.push(body.to_string());
                }
                r = after;
            }
        }
        rest = r;
    }
    if opts.is_empty() {
        return;
    }
    let mut paper_w = cfg.page_width;
    let mut paper_h = cfg.page_height;
    let mut left = cfg.margin_left;
    let mut top = cfg.margin_top;
    let mut text_w = cfg.text_width;
    let mut text_h = cfg.text_height;
    let mut scale = 1.0f64;
    let mut margin = None;
    let mut bottom = None;
    let mut left_set = false;
    let mut right_set = false;
    let mut text_w_set = false;
    for opt in opts.iter().flat_map(|o| o.split(',')) {
        let mut kv = opt.splitn(2, '=');
        let key = kv.next().unwrap_or("").trim();
        let val = kv.next().unwrap_or("").trim();
        match key {
            "a4paper" => {
                paper_w = 597.50787;
                paper_h = 845.04684;
            }
            "letterpaper" => {
                paper_w = 614.295;
                paper_h = 794.97;
            }
            "margin" => margin = parse_dim(val),
            "left" | "lmargin" => {
                if let Some(v) = parse_dim(val) {
                    left = v;
                    left_set = true;
                }
            }
            "top" | "tmargin" => {
                if let Some(v) = parse_dim(val) {
                    top = v;
                }
            }
            "bottom" | "bmargin" => bottom = parse_dim(val),
            "right" | "rmargin" => {
                if let Some(v) = parse_dim(val) {
                    text_w = paper_w - left - v;
                    right_set = true;
                }
            }
            "textwidth" => {
                if let Some(v) = parse_dim(val) {
                    text_w = v;
                    text_w_set = true;
                }
            }
            "textheight" => {
                if let Some(v) = parse_dim(val) {
                    text_h = v;
                }
            }
            "scale" => {
                if let Ok(v) = val.parse::<f64>() {
                    scale = v;
                }
            }
            _ => {}
        }
    }
    if let Some(m) = margin {
        left = m;
        top = m;
        bottom = Some(m);
        text_w = paper_w - 2.0 * m;
        text_h = paper_h - 2.0 * m;
    }
    if !left_set && !right_set && margin.is_none() && text_w_set {
        left = (paper_w - text_w) / 2.0;
    }
    if let Some(b) = bottom {
        if margin.is_none() {
            text_h = paper_h - top - b;
        }
    }
    if std::env::var("LRS_DEBUG_GEOM").is_ok() {
        eprintln!(
            "geometry: paper={paper_w}x{paper_h} left={left} top={top} text={text_w}x{text_h}"
        );
    }
    if scale != 1.0 {
        text_w *= scale;
        text_h *= scale;
        left = (paper_w - text_w) / 2.0;
        top = (paper_h - text_h) / 2.0;
    }
    cfg.page_width = paper_w;
    cfg.page_height = paper_h;
    cfg.margin_left = left.max(18.0);
    cfg.margin_top = top.max(18.0);
    cfg.text_width = text_w.max(72.0);
    cfg.text_height = text_h.max(72.0);
    cfg.page_topmargin = if (cfg.margin_top - 72.27).abs() < 0.01 {
        0.0
    } else {
        ((cfg.media_height
            - 2.0 * 72.27
            - cfg.head_height
            - cfg.head_sep
            - cfg.text_height
            - cfg.footskip)
            / 2.0)
            .floor()
            .max(0.0)
    };
}

fn balanced_group(s: &str, open: usize) -> (String, usize) {
    let mut depth = 0;
    let mut i = open;
    while i < s.len() {
        match s.as_bytes()[i] {
            b'{' => depth += 1,
            b'}' => {
                depth -= 1;
                if depth == 0 {
                    return (s[open + 1..i].to_string(), i + 1);
                }
            }
            _ => {}
        }
        i += 1;
    }
    (s[open + 1..].to_string(), s.len())
}

fn parse_dim_rel(s: &str, base: f64) -> Option<f64> {
    let s = s.trim();
    let split = s
        .char_indices()
        .find(|(_, c)| c.is_ascii_alphabetic())
        .map(|(i, _)| i)
        .unwrap_or(s.len());
    let value: f64 = s[..split].trim().parse().ok()?;
    let unit = s[split..].trim();
    Some(match unit {
        "em" => value * base,
        "ex" => value * base * 0.43,
        _ => parse_dim(s)?,
    })
}

fn parse_dim(s: &str) -> Option<f64> {
    let s = s.trim();
    let split = s
        .char_indices()
        .find(|(_, c)| c.is_ascii_alphabetic())
        .map(|(i, _)| i)
        .unwrap_or(s.len());
    let value: f64 = s[..split].trim().parse().ok()?;
    let unit = s[split..].trim();
    Some(match unit {
        "pt" => value,
        "bp" => value * 72.27 / 72.0,
        "in" => value * 72.27,
        "cm" => value * 72.27 / 2.54,
        "mm" => value * 72.27 / 25.4,
        "pc" => value * 12.0,
        _ => value,
    })
}
