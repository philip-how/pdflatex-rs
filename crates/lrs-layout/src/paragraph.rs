use crate::display::{HB, Item, PositionedGlyph};
use crate::font::{FontBook, FontId, TextKey};
use crate::geom::Pt;
use crate::hyphen::Hyphenator;
use crate::image::ImageStore;
use crate::text::Family;
use lrs_tex::{Align, AtomClass, Inline, MathNode, TextStyle};
use std::sync::Arc;

#[derive(Clone, Debug)]
pub struct ParagraphConfig {
    pub width: Pt,
    /// Allow TeX relation breaks inside inline math.  Enabled for captions,
    /// where a long fraction-bearing formula must stay with its relation.
    pub math_breaks: bool,
    /// Full text block width (\textwidth), independent of the current column.
    pub text_width: Pt,
    /// Full text block height (\textheight).
    pub text_height: Pt,
    pub indent: Pt,
    /// Continuation-line indent (TeX's \hangindent) for run-in headings.
    pub hang: Pt,
    /// Extra per-line glyph-width flexibility (microtype expansion), as a
    /// fraction of the line's natural width.
    pub font_expansion: f64,
    pub align: Align,
    pub base_size: Pt,
    pub baselineskip: Pt,
    pub lineskip: Pt,
    pub lineskiplimit: Pt,
    pub tolerance: f64,
    /// Virtual extra stretch used for badness (TeX's \emergencystretch).
    pub emergency_stretch: Pt,
    /// \frenchspacing disables extra space after sentence punctuation.
    pub frenchspacing: bool,
    /// thebibliography sets \sfcode`. to 1000.
    pub bib_period_sf: bool,
    /// Footnote marker text by footnote index (title \thanks notes use symbols).
    pub footnote_marks: Arc<Vec<String>>,
    /// Ragged-right paragraph (\raggedright/\flushleft): no hyphenation
    /// unless a word cannot otherwise fit, matching TeX's \rightskip 1fil.
    pub ragged_right: bool,
    /// Title/author lines: footnote marks overhang the centered text and do
    /// not contribute to its width.
    pub zero_width_notes: bool,
}

impl Default for ParagraphConfig {
    fn default() -> Self {
        Self {
            width: 345.0,
            math_breaks: false,
            text_width: 345.0,
            text_height: 550.0,
            indent: 15.0,
            hang: 0.0,
            font_expansion: 0.0,
            align: Align::Justify,
            base_size: 10.0,
            baselineskip: 12.0,
            lineskip: 1.0,
            lineskiplimit: 0.0,
            tolerance: 200.0,
            emergency_stretch: 0.0,
            frenchspacing: false,
            bib_period_sf: false,
            footnote_marks: Arc::new(Vec::new()),
            ragged_right: false,
            zero_width_notes: false,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Line {
    pub hb: HB,
    pub natural_width: Pt,
    pub width: Pt,
    pub height: Pt,
    pub depth: Pt,
    pub badness: f64,
    pub hyphenated: bool,
    /// Baseline distance from the previous line (zero for the first line).
    pub baseline_advance: Pt,
    /// \baselineskip in effect after this line's content.
    pub leading: Pt,
    pub footnotes: Vec<usize>,
    pub hash: u64,
}

#[derive(Clone, Debug, Default)]
pub struct ParagraphLayout {
    pub lines: Vec<Line>,
    pub height: Pt,
    pub depth: Pt,
    pub badness: f64,
}

impl ParagraphLayout {
    pub fn natural_height(&self) -> Pt {
        self.height + self.depth
    }
    pub fn is_empty(&self) -> bool {
        self.lines.is_empty()
    }
}

#[derive(Clone, Debug)]
enum Node {
    Box(HBox),
    Glue {
        width: Pt,
        stretch: Pt,
        shrink: Pt,
    },
    Penalty {
        value: i32,
        flagged: bool,
        hyphen: Option<HBox>,
        /// Kerning between the characters on either side of this
        /// discretionary point, applied when the line does not break here.
        kern: f64,
    },
    ForcedBreak,
    Anchor(String),
}

#[derive(Clone, Debug, Default)]
struct HBox {
    hb: HB,
    footnotes: Vec<usize>,
}

pub struct ParagraphLayouter<'a> {
    fonts: &'a FontBook,
    hyph: &'a Hyphenator,
    images: &'a ImageStore,
}

fn math_relation_segments(expr: &[MathNode]) -> Vec<&[MathNode]> {
    fn relation(node: &MathNode) -> bool {
        match node {
            MathNode::Symbol(s) => s.class == AtomClass::Rel,
            MathNode::Class { class, .. } => *class == AtomClass::Rel,
            MathNode::Op { class, .. } => *class == AtomClass::Rel,
            _ => false,
        }
    }
    // TeX would allow a relation break in any math list, but our
    // segment-local layout drops the final atom's italic correction when a
    // short formula is split.  Restrict the break to fraction-bearing
    // formulas, where the break actually changes caption line breaking.
    if !expr.iter().any(|n| matches!(n, MathNode::Frac { .. })) {
        return vec![expr];
    }
    let mut out = Vec::new();
    let mut start = 0;
    for (i, node) in expr.iter().enumerate() {
        if relation(node) && i + 1 < expr.len() && !matches!(expr[i + 1], MathNode::Space(_)) {
            out.push(&expr[start..=i]);
            start = i + 1;
        }
    }
    out.push(&expr[start..]);
    out
}

impl<'a> ParagraphLayouter<'a> {
    pub fn new(fonts: &'a FontBook, hyph: &'a Hyphenator, images: &'a ImageStore) -> Self {
        Self {
            fonts,
            hyph,
            images,
        }
    }

    pub fn layout(&self, inlines: &[Inline], cfg: &ParagraphConfig) -> ParagraphLayout {
        // TeX's \pretolerance pass is only reproduced for plain text/math
        // paragraphs.  Box-heavy lines (colour boxes, links, rotated text)
        // are laid out by the tolerance pass, where the box metrics have
        // already been proven against the reference documents.
        let plain = inlines.iter().all(inline_uses_plain_break);
        fn inline_uses_plain_break(i: &Inline) -> bool {
            match i {
                Inline::Text { .. }
                | Inline::Math(_)
                | Inline::Anchor(_)
                | Inline::Footnote(_)
                | Inline::FootnoteMarkless(_)
                | Inline::Ref { .. }
                | Inline::Space(_)
                | Inline::Nbsp
                | Inline::ItalicCorrection => true,
                // A citation/reference box is still ordinary text to TeX's
                // paragraph breaker; keeping it out of the pretolerance pass
                // changes the chosen line breaks.
                Inline::HBox(children) => children.iter().all(inline_uses_plain_break),
                _ => false,
            }
        }
        let nodes = self.build_nodes(inlines, cfg);
        let mut lines = self.break_lines(&nodes, cfg, plain);
        self.stack_lines(&mut lines, cfg);
        self.append_link_boxes(&mut lines, cfg);
        let height = lines.first().map(|l| l.height).unwrap_or(0.0);
        let depth = lines
            .last()
            .map(|l| l.baseline_advance + l.depth)
            .unwrap_or(0.0);
        let badness = if lines.is_empty() {
            0.0
        } else {
            lines.iter().map(|l| l.badness).sum::<f64>() / lines.len() as f64
        };
        ParagraphLayout {
            lines,
            height,
            depth,
            badness,
        }
    }

    fn build_nodes(&self, inlines: &[Inline], cfg: &ParagraphConfig) -> Vec<Node> {
        let mut nodes = Vec::new();
        let mut word = WordBuilder::default();
        let mut space_factor: u32 = 1000;
        for inline in inlines {
            match inline {
                Inline::Penalty(value) => {
                    self.flush_word(&mut word, &mut nodes, cfg);
                    nodes.push(Node::Penalty {
                        value: *value,
                        flagged: false,
                        hyphen: None,
                        kern: 0.0,
                    });
                }
                Inline::Text { text, style } => {
                    for c in text.chars() {
                        if c == ' ' {
                            self.flush_word(&mut word, &mut nodes, cfg);
                            let space = self.space_glue(*style, space_factor, cfg.frenchspacing);
                            nodes.push(space);
                            space_factor = 1000;
                        } else if c == '\u{a0}' {
                            self.flush_word(&mut word, &mut nodes, cfg);
                            nodes.push(Node::Penalty {
                                value: 10000,
                                flagged: false,
                                hyphen: None,
                                kern: 0.0,
                            });
                            nodes.push(self.space_glue(*style, 1000, cfg.frenchspacing));
                            space_factor = 1000;
                        } else {
                            word.push_char(c, *style);
                            if let Some(next) = sfcode(c, cfg.frenchspacing) {
                                // TeX's adjust_space_factor: a punctuation
                                // character may not raise a factor below
                                // 1000 (e.g. the 999 left by an uppercase
                                // letter), so "BERT:" keeps the ordinary
                                // interword space.
                                space_factor = if c == '.' && cfg.bib_period_sf {
                                    1000
                                } else {
                                    adjust_space_factor(space_factor, next)
                                };
                            }
                        }
                    }
                }
                Inline::Nbsp => {
                    // TeX's ~ is \penalty10000\ (a nonbreaking interword
                    // space glue), not a no-break-space character.
                    let style = word.last_style().unwrap_or_default();
                    self.flush_word(&mut word, &mut nodes, cfg);
                    nodes.push(Node::Penalty {
                        value: 10000,
                        flagged: false,
                        hyphen: None,
                        kern: 0.0,
                    });
                    nodes.push(self.space_glue(style, 1000, cfg.frenchspacing));
                }
                Inline::Math(expr) => {
                    self.flush_word(&mut word, &mut nodes, cfg);
                    // TeX breaks inline math after relations (\relpenalty),
                    // so a caption may keep "D(x) =" on one line and move
                    // the following fraction.  Lay out each segment and
                    // join them with a penalty carrying \thickmuskip for
                    // the unbroken case.
                    let segments = if cfg.math_breaks {
                        math_relation_segments(expr)
                    } else {
                        vec![expr.as_slice()]
                    };
                    let env = crate::mathlayout::MathEnv {
                        size: cfg.base_size,
                        style: lrs_tex::MathStyle::Text,
                        display: false,
                    };
                    for (i, segment) in segments.iter().enumerate() {
                        let hb = crate::mathlayout::layout_expr(self.fonts, segment, env);
                        nodes.push(Node::Box(HBox {
                            hb,
                            footnotes: Vec::new(),
                        }));
                        if i + 1 < segments.len() {
                            nodes.push(Node::Penalty {
                                value: 0,
                                flagged: false,
                                hyphen: None,
                                kern: cfg.base_size * 5.0 / 18.0,
                            });
                        }
                    }
                }
                Inline::Space(len) => {
                    self.flush_word(&mut word, &mut nodes, cfg);
                    let width = resolve_length(
                        len,
                        cfg.base_size,
                        cfg.width,
                        cfg.text_width,
                        cfg.text_height,
                    );
                    nodes.push(Node::Glue {
                        width,
                        stretch: 0.0,
                        shrink: 0.0,
                    });
                }
                Inline::StretchSpace {
                    width,
                    stretch,
                    shrink,
                } => {
                    self.flush_word(&mut word, &mut nodes, cfg);
                    nodes.push(Node::Glue {
                        width: resolve_length(
                            width,
                            cfg.base_size,
                            cfg.width,
                            cfg.text_width,
                            cfg.text_height,
                        ),
                        stretch: resolve_length(
                            stretch,
                            cfg.base_size,
                            cfg.width,
                            cfg.text_width,
                            cfg.text_height,
                        ),
                        shrink: resolve_length(
                            shrink,
                            cfg.base_size,
                            cfg.width,
                            cfg.text_width,
                            cfg.text_height,
                        ),
                    });
                }
                Inline::Kern(len) => {
                    self.flush_word(&mut word, &mut nodes, cfg);
                    let width = resolve_length(
                        len,
                        cfg.base_size,
                        cfg.width,
                        cfg.text_width,
                        cfg.text_height,
                    );
                    nodes.push(Node::Box(HBox {
                        hb: HB::from_items(width, 0.0, 0.0, Vec::new()),
                        footnotes: Vec::new(),
                    }));
                }
                Inline::ItalicCorrection => {
                    let ch = word.last_char();
                    let style = word.last_style().unwrap_or_default();
                    self.flush_word(&mut word, &mut nodes, cfg);
                    if let Some(ch) = ch {
                        let size = style.size_pt();
                        let font = self.fonts.text_font_sized(
                            TextKey {
                                family: Family::from(style.family),
                                bold: style.bold,
                                italic: style.italic,
                            },
                            size,
                        );
                        let width = self.fonts.italic_correction(font, ch, size);
                        if width != 0.0 {
                            nodes.push(Node::Box(HBox {
                                hb: HB::from_items(width, 0.0, 0.0, Vec::new()),
                                footnotes: Vec::new(),
                            }));
                        }
                    }
                }
                Inline::HFill => {
                    self.flush_word(&mut word, &mut nodes, cfg);
                    nodes.push(Node::Glue {
                        width: 0.0,
                        stretch: 1.0e9,
                        shrink: 0.0,
                    });
                }
                Inline::LineBreak { extra } => {
                    self.flush_word(&mut word, &mut nodes, cfg);
                    nodes.push(Node::ForcedBreak);
                    let width = resolve_length(
                        extra,
                        cfg.base_size,
                        cfg.width,
                        cfg.text_width,
                        cfg.text_height,
                    );
                    if width > 0.0 {
                        nodes.push(Node::Glue {
                            width,
                            stretch: 0.0,
                            shrink: 0.0,
                        });
                    }
                }
                Inline::ColumnBreak | Inline::RowBreak => {
                    self.flush_word(&mut word, &mut nodes, cfg);
                    nodes.push(Node::ForcedBreak);
                }
                Inline::VSpace(_) => {}
                Inline::Rule {
                    width,
                    height,
                    depth,
                } => {
                    self.flush_word(&mut word, &mut nodes, cfg);
                    let w = resolve_length(
                        width,
                        cfg.base_size,
                        cfg.width,
                        cfg.text_width,
                        cfg.text_height,
                    );
                    let h = resolve_length(
                        height,
                        cfg.base_size,
                        cfg.width,
                        cfg.text_width,
                        cfg.text_height,
                    );
                    let d = resolve_length(
                        depth,
                        cfg.base_size,
                        cfg.width,
                        cfg.text_width,
                        cfg.text_height,
                    );
                    let hb = HB::from_items(
                        w,
                        h,
                        d,
                        vec![Item::Rule {
                            x: 0.0,
                            y: -d,
                            width: w,
                            height: h,
                            color: 0,
                        }],
                    );
                    nodes.push(Node::Box(HBox {
                        hb,
                        footnotes: Vec::new(),
                    }));
                }
                Inline::Image {
                    path,
                    width,
                    height,
                    scale,
                    page,
                    trim,
                } => {
                    self.flush_word(&mut word, &mut nodes, cfg);
                    if let Some(entry) = self.images.get_spec(path, *page, *trim) {
                        let (nw, nh) = entry.data.natural_size_pt();
                        let mut w = width.as_ref().map(|l| {
                            resolve_length(
                                l,
                                cfg.base_size,
                                cfg.width,
                                cfg.text_width,
                                cfg.text_height,
                            )
                        });
                        let mut h = height.as_ref().map(|l| {
                            resolve_length(
                                l,
                                cfg.base_size,
                                cfg.width,
                                cfg.text_width,
                                cfg.text_height,
                            )
                        });
                        let sc = *scale as f64 / 1000.0;
                        match (w, h) {
                            (Some(w0), Some(h0)) => {
                                w = Some(w0);
                                h = Some(h0);
                            }
                            (Some(w0), None) => {
                                w = Some(w0);
                                h = Some(if nw > 0.0 { w0 * nh / nw } else { w0 });
                            }
                            (None, Some(h0)) => {
                                h = Some(h0);
                                w = Some(if nh > 0.0 { h0 * nw / nh } else { h0 });
                            }
                            (None, None) => {
                                w = Some(nw * sc);
                                h = Some(nh * sc);
                            }
                        }
                        let w = w.unwrap_or(nw).max(1.0);
                        let h = h.unwrap_or(nh).max(1.0);
                        let hb = if matches!(
                            entry.data.as_ref(),
                            crate::image::ImageData::Placeholder { .. }
                        ) {
                            self.image_placeholder(w, h, path, cfg.base_size)
                        } else {
                            HB::from_items(
                                w,
                                h,
                                0.0,
                                vec![Item::Image {
                                    image: entry.id,
                                    x: 0.0,
                                    y: 0.0,
                                    width: w,
                                    height: h,
                                }],
                            )
                        };
                        nodes.push(Node::Box(HBox {
                            hb,
                            footnotes: Vec::new(),
                        }));
                    } else {
                        let w = width
                            .as_ref()
                            .map(|l| {
                                resolve_length(
                                    l,
                                    cfg.base_size,
                                    cfg.width,
                                    cfg.text_width,
                                    cfg.text_height,
                                )
                            })
                            .unwrap_or(cfg.base_size * 12.0)
                            .max(1.0);
                        let h = height
                            .as_ref()
                            .map(|l| {
                                resolve_length(
                                    l,
                                    cfg.base_size,
                                    cfg.width,
                                    cfg.text_width,
                                    cfg.text_height,
                                )
                            })
                            .unwrap_or(w / 1.5)
                            .max(1.0);
                        let hb = self.image_placeholder(w, h, path, cfg.base_size);
                        nodes.push(Node::Box(HBox {
                            hb,
                            footnotes: Vec::new(),
                        }));
                    }
                }
                Inline::FootnoteMarkless(idx) => {
                    self.flush_word(&mut word, &mut nodes, cfg);
                    nodes.push(Node::Box(HBox {
                        hb: HB::new(),
                        footnotes: vec![*idx],
                    }));
                }
                Inline::Footnote(idx) => {
                    self.flush_word(&mut word, &mut nodes, cfg);
                    let script = script_size_for(cfg.base_size);
                    let mut style = TextStyle::default().with_size(script);
                    style.size = (script * 100.0).round() as u16;
                    let text = cfg
                        .footnote_marks
                        .get(*idx)
                        .cloned()
                        .unwrap_or_else(|| format!("{}", footnote_number(*idx, inlines)));
                    let mut hb = self.shape_piece(text.as_str(), style);
                    let raise = cfg.base_size * 0.3629;
                    hb.shift(0.0, raise);
                    hb.height += raise;
                    // LaTeX's \\textsuperscript adds \\scriptspace after
                    // the mark; the following glue starts after it.
                    hb.width += 0.5;
                    if cfg.zero_width_notes {
                        // Title/author marks overhang the centered line and
                        // do not participate in its width.
                        hb.width = 0.0;
                    }
                    nodes.push(Node::Box(HBox {
                        hb,
                        footnotes: vec![*idx],
                    }));
                }
                Inline::Ref { key, .. } => {
                    self.flush_word(&mut word, &mut nodes, cfg);
                    let text = format!("??{key}");
                    let hb = self.shape_piece(&text, TextStyle::default().with_size(cfg.base_size));
                    nodes.push(Node::Box(HBox {
                        hb,
                        footnotes: Vec::new(),
                    }));
                }
                Inline::BreakOpportunity => {
                    self.flush_word(&mut word, &mut nodes, cfg);
                    nodes.push(Node::Penalty {
                        value: 0,
                        flagged: false,
                        hyphen: None,
                        kern: 0.0,
                    });
                }
                Inline::Link { url, children } => {
                    self.flush_word(&mut word, &mut nodes, cfg);
                    let arc: Arc<str> = Arc::from(url.as_str());
                    // Hyperlink text participates in ordinary line breaking;
                    // only the glyph runs carry the link annotation.
                    for child in children {
                        match child {
                            Inline::Text { text, style } => {
                                // Link text participates in TeX's ordinary
                                // space-factor state: the space after an
                                // uppercase initial uses sf 999, not 1000.
                                let mut piece = String::new();
                                for c in text.chars() {
                                    if c == ' ' {
                                        if !piece.is_empty() {
                                            let mut hb = self.shape_piece(&piece, *style);
                                            hb.set_link(&arc);
                                            nodes.push(Node::Box(HBox {
                                                hb,
                                                footnotes: Vec::new(),
                                            }));
                                            piece.clear();
                                        }
                                        nodes.push(self.space_glue(
                                            *style,
                                            space_factor,
                                            cfg.frenchspacing,
                                        ));
                                        space_factor = 1000;
                                    } else {
                                        piece.push(c);
                                        if let Some(next) = sfcode(c, cfg.frenchspacing) {
                                            space_factor = if c == '.' && cfg.bib_period_sf {
                                                1000
                                            } else {
                                                adjust_space_factor(space_factor, next)
                                            };
                                        }
                                    }
                                }
                                if !piece.is_empty() {
                                    let mut hb = self.shape_piece(&piece, *style);
                                    hb.set_link(&arc);
                                    nodes.push(Node::Box(HBox {
                                        hb,
                                        footnotes: Vec::new(),
                                    }));
                                }
                            }
                            Inline::BreakOpportunity => {
                                nodes.push(Node::Penalty {
                                    value: 0,
                                    flagged: false,
                                    hyphen: None,
                                    kern: 0.0,
                                });
                            }
                            _ => {
                                let mut hb =
                                    self.inline_hbox(std::slice::from_ref(child), cfg.base_size);
                                hb.set_link(&arc);
                                nodes.push(Node::Box(HBox {
                                    hb,
                                    footnotes: Vec::new(),
                                }));
                            }
                        }
                    }
                }
                Inline::Anchor(key) => {
                    self.flush_word(&mut word, &mut nodes, cfg);
                    nodes.push(Node::Anchor(key.clone()));
                }
                Inline::Superscript(items) => {
                    self.flush_word(&mut word, &mut nodes, cfg);
                    let script = script_size_for(cfg.base_size);
                    let mut hb = self.inline_hbox(items, script);
                    hb.shift(0.0, cfg.base_size * 0.35);
                    hb.height += cfg.base_size * 0.35;
                    nodes.push(Node::Box(HBox {
                        hb,
                        footnotes: Vec::new(),
                    }));
                }
                Inline::Subscript(items) => {
                    self.flush_word(&mut word, &mut nodes, cfg);
                    let script = script_size_for(cfg.base_size);
                    let mut hb = self.inline_hbox(items, script);
                    hb.shift(0.0, -cfg.base_size * 0.2);
                    hb.depth += cfg.base_size * 0.2;
                    nodes.push(Node::Box(HBox {
                        hb,
                        footnotes: Vec::new(),
                    }));
                }
                Inline::HBox(items) => {
                    self.flush_word(&mut word, &mut nodes, cfg);
                    let hb = self.inline_hbox(items, cfg.base_size);
                    nodes.push(Node::Box(HBox {
                        hb,
                        footnotes: Vec::new(),
                    }));
                }
                Inline::Raised { dy, children } => {
                    self.flush_word(&mut word, &mut nodes, cfg);
                    let mut hb = self.inline_hbox(children, cfg.base_size);
                    let dy = resolve_length(
                        dy,
                        cfg.base_size,
                        cfg.width,
                        cfg.text_width,
                        cfg.text_height,
                    );
                    hb.shift(0.0, dy);
                    if dy > 0.0 {
                        hb.height += dy;
                    } else {
                        hb.depth -= dy;
                    }
                    nodes.push(Node::Box(HBox {
                        hb,
                        footnotes: Vec::new(),
                    }));
                }
                Inline::Scaled {
                    factor,
                    width,
                    height,
                    children,
                } => {
                    self.flush_word(&mut word, &mut nodes, cfg);
                    let mut hb = self.inline_hbox(children, cfg.base_size);
                    let target_w = width.as_ref().map(|w| {
                        resolve_length(w, cfg.base_size, cfg.width, cfg.text_width, cfg.text_height)
                    });
                    let target_h = height.as_ref().map(|h| {
                        resolve_length(h, cfg.base_size, cfg.width, cfg.text_width, cfg.text_height)
                    });
                    let scale = if let Some(f) = factor {
                        *f as f64 / 1000.0
                    } else if let Some(w) = target_w {
                        if hb.width > 0.0 { w / hb.width } else { 1.0 }
                    } else if let Some(h) = target_h {
                        let ext = hb.height + hb.depth;
                        if ext > 0.0 { h / ext } else { 1.0 }
                    } else {
                        1.0
                    };
                    if scale.is_finite() && scale > 0.0 && (scale - 1.0).abs() > 1e-9 {
                        crate::display::scale_items(&mut hb.items, scale);
                        hb.width *= scale;
                        hb.height *= scale;
                        hb.depth *= scale;
                    }
                    nodes.push(Node::Box(HBox {
                        hb,
                        footnotes: Vec::new(),
                    }));
                }
                Inline::Framed(items)
                | Inline::ColorBox {
                    children: items, ..
                } => {
                    self.flush_word(&mut word, &mut nodes, cfg);
                    let color = match inline {
                        Inline::ColorBox { color, .. } => Some(*color),
                        _ => None,
                    };
                    let hb = self.decorated_hbox(items, cfg.base_size, color, color.is_none());
                    nodes.push(Node::Box(HBox {
                        hb,
                        footnotes: Vec::new(),
                    }));
                }
                Inline::Picture {
                    width,
                    height,
                    items,
                } => {
                    self.flush_word(&mut word, &mut nodes, cfg);
                    let hb = self.picture_hb(width, height, items, cfg.base_size);
                    nodes.push(Node::Box(HBox {
                        hb,
                        footnotes: Vec::new(),
                    }));
                }
                Inline::Rotated { angle, children } => {
                    self.flush_word(&mut word, &mut nodes, cfg);
                    let hb = self.rotated_hb(*angle as f64 / 1000.0, children, cfg.base_size);
                    nodes.push(Node::Box(HBox {
                        hb,
                        footnotes: Vec::new(),
                    }));
                }
                Inline::PageNumber => {
                    let s = "1";
                    let hb = self.shape_piece(s, TextStyle::default().with_size(cfg.base_size));
                    nodes.push(Node::Box(HBox {
                        hb,
                        footnotes: Vec::new(),
                    }));
                }
            }
        }
        self.flush_word(&mut word, &mut nodes, cfg);
        nodes
    }

    fn image_placeholder(&self, w: f64, h: f64, path: &str, size: f64) -> HB {
        let mut items = vec![Item::Rule {
            x: 0.0,
            y: 0.0,
            width: w,
            height: h,
            color: 0xf2f2f2,
        }];
        for (x, y, ww, hh) in [
            (0.0, 0.0, w, 0.4),
            (0.0, h - 0.4, w, 0.4),
            (0.0, 0.0, 0.4, h),
            (w - 0.4, 0.0, 0.4, h),
        ] {
            items.push(Item::Rule {
                x,
                y,
                width: ww,
                height: hh,
                color: 0,
            });
        }
        let mut label = self.shape_piece(
            &format!(" image: {path} "),
            TextStyle::default().with_size(size * 0.8),
        );
        label.shift((w - label.width).max(0.0) / 2.0, h / 2.0);
        items.extend(label.items);
        HB::from_items(w, h, 0.0, items)
    }

    /// TeX keeps the kerning between the two characters on either side of a
    /// discretionary hyphen when the line does not break there.
    fn kern_at(&self, chars: &[char], styles: &[TextStyle], left: usize, base: Pt) -> f64 {
        let (Some(a), Some(b)) = (chars.get(left), chars.get(left + 1)) else {
            return 0.0;
        };
        let (Some(sa), Some(sb)) = (styles.get(left), styles.get(left + 1)) else {
            return 0.0;
        };
        if sa.family != sb.family || sa.bold != sb.bold || sa.italic != sb.italic {
            return 0.0;
        }
        let (Some(ca), Some(cb)) = (self.fonts.char_code(*a), self.fonts.char_code(*b)) else {
            return 0.0;
        };
        let size = sa.size_pt().max(0.01);
        let font = self.fonts.text_font_sized(
            TextKey {
                family: Family::from(sa.family),
                bold: sa.bold,
                italic: sa.italic,
            },
            size,
        );
        let _ = base;
        self.fonts
            .tfm_for_font(font, size)
            .map(|tfm| {
                let size_sp = (size * 65536.0).round() as i64;
                if let Some(lig) = tfm.ligature(ca, cb) {
                    // Joining the two pieces across a discretionary forms a
                    // ligature (f+f -> ff / ffi).  The line is narrower by
                    // the difference between the ligature and the two pieces.
                    (tfm.width_scaled(lig, size_sp)
                        - tfm.width_scaled(ca, size_sp)
                        - tfm.width_scaled(cb, size_sp)) as f64
                        / 65536.0
                } else {
                    tfm.kern_scaled(ca, cb, size_sp) as f64 / 65536.0
                }
            })
            .unwrap_or(0.0)
    }

    fn flush_word(&self, word: &mut WordBuilder, nodes: &mut Vec<Node>, cfg: &ParagraphConfig) {
        if word.fragments.is_empty() {
            return;
        }
        let text = word.text.clone();
        let fragments = std::mem::take(&mut word.fragments);
        word.text.clear();
        if text.contains('-') && !text.starts_with('-') {
            // Explicit hyphens are TeX's \exhyphenpenalty breakpoints even
            // when the word changes style before its trailing punctuation
            // ({\em fine-tuning}. has italic and upright fragments).
            let chars: Vec<char> = text.chars().collect();
            let mut styles: Vec<TextStyle> = Vec::with_capacity(chars.len());
            for (frag, style) in &fragments {
                for _ in frag.chars() {
                    styles.push(*style);
                }
            }
            let mut start = 0;
            let mut split = false;
            for (i, c) in chars.iter().enumerate() {
                if *c == '-' && i + 1 < chars.len() && i + 1 > start {
                    split = true;
                    let hb = self.shape_styled_range(&chars, &styles, start, i + 1);
                    nodes.push(Node::Box(HBox {
                        hb,
                        footnotes: Vec::new(),
                    }));
                    nodes.push(Node::Penalty {
                        value: 50,
                        flagged: false,
                        hyphen: None,
                        kern: 0.0,
                    });
                    start = i + 1;
                }
            }
            if split {
                if start < chars.len() {
                    let hb = self.shape_styled_range(&chars, &styles, start, chars.len());
                    nodes.push(Node::Box(HBox {
                        hb,
                        footnotes: Vec::new(),
                    }));
                }
                return;
            }
        }
        let hyph_end = text
            .trim_end_matches(|c: char| {
                matches!(
                    c,
                    '.' | ','
                        | ';'
                        | ':'
                        | '!'
                        | '?'
                        | ')'
                        | ']'
                        | '}'
                        | '\''
                        | '"'
                        | '\u{2019}'
                        | '\u{201d}'
                        | '\u{00bb}'
                )
            })
            .len();
        // Opening punctuation travels with the word but the hyphenation
        // patterns only see the letters ("“physical,”" -> physical).
        let hyph_start = text[..hyph_end]
            .char_indices()
            .find(|(_, c)| c.is_alphanumeric())
            .map(|(i, _)| i)
            .unwrap_or(hyph_end);
        let core = &text[hyph_start..hyph_end];
        let tail = &text[hyph_end..];
        let lead_chars = text[..hyph_start].chars().count();
        let char_count = core.chars().count();
        if char_count >= 5 && !core.contains('\u{a0}') {
            let breaks = self.hyph.hyphenate(core);
            if !breaks.is_empty() {
                let chars: Vec<char> = text.chars().collect();
                let mut styles: Vec<TextStyle> = Vec::with_capacity(chars.len());
                for (frag, style) in &fragments {
                    for _ in frag.chars() {
                        styles.push(*style);
                    }
                }
                let mut start = 0usize;
                for pos in breaks.iter() {
                    // `hyphenate` returns the number of characters before the
                    // break, so the fragment ends exactly at that index.
                    let end = (lead_chars + *pos).min(lead_chars + char_count);
                    if end <= start {
                        continue;
                    }
                    let hb = self.shape_styled_range(&chars, &styles, start, end);
                    nodes.push(Node::Box(HBox {
                        hb,
                        footnotes: Vec::new(),
                    }));
                    start = end;
                    if start < char_count {
                        let style = styles[start - 1];
                        let hyphen = self.shape_piece("-", style);
                        // \hyphenpenalty (50) is added by the line breaker's
                        // flagged-hyphen term; the node itself carries no
                        // additional penalty, as in TeX's discretionary.
                        nodes.push(Node::Penalty {
                            value: 0,
                            flagged: true,
                            hyphen: Some(HBox {
                                hb: hyphen,
                                footnotes: Vec::new(),
                            }),
                            kern: self.kern_at(&chars, &styles, start - 1, cfg.base_size),
                        });
                    }
                }
                if start < chars.len() {
                    let hb = self.shape_styled_range(&chars, &styles, start, chars.len());
                    nodes.push(Node::Box(HBox {
                        hb,
                        footnotes: Vec::new(),
                    }));
                }
                let _ = cfg;
                return;
            }
        }
        let mut hb = HB::new();
        for (frag, style) in fragments {
            hb = hb.hcat(self.shape_piece(&frag, style));
        }
        nodes.push(Node::Box(HBox {
            hb,
            footnotes: Vec::new(),
        }));
    }

    fn shape_styled_range(
        &self,
        chars: &[char],
        styles: &[TextStyle],
        start: usize,
        end: usize,
    ) -> HB {
        let mut hb = HB::new();
        let mut run_start = start;
        let mut i = start + 1;
        while i <= end {
            if i == end || styles.get(i) != styles.get(run_start) {
                let piece: String = chars[run_start..i].iter().collect();
                if let Some(style) = styles.get(run_start) {
                    hb = hb.hcat(self.shape_piece(&piece, *style));
                }
                run_start = i;
            }
            i += 1;
        }
        hb
    }

    fn shape_piece(&self, text: &str, style: TextStyle) -> HB {
        let size = style.size_pt();
        let family = Family::from(style.family);
        let mut hb = HB::new();
        if style.smallcaps {
            // \scshape selects the caps font for the whole run (uppercase
            // glyphs included, as in LaTeX's lmcsc10).
            hb = self.shape_run(text, style, family, true, size);
        } else {
            hb = self.shape_run(text, style, family, false, size);
        }
        if style.underline {
            let y = -hb.depth - 0.5;
            hb.items.push(Item::Rule {
                x: 0.0,
                y,
                width: hb.width,
                height: 0.4,
                color: style.color,
            });
            hb.depth += 0.9;
        }
        hb
    }

    fn shape_run(&self, text: &str, style: TextStyle, family: Family, caps: bool, size: Pt) -> HB {
        let key = TextKey {
            family,
            bold: style.bold,
            italic: style.italic,
        };
        let font = if caps {
            self.fonts.caps_font()
        } else {
            self.fonts.text_font_sized(key, size)
        };
        let runs = self.fonts.shape_runs(font, size, text);
        let mut hb = HB::new();
        for (run_font, run) in runs {
            let mut glyphs = Vec::with_capacity(run.glyphs.len());
            let mut x = 0.0;
            for g in &run.glyphs {
                glyphs.push(PositionedGlyph {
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
                    hscale: 1.0,
                }],
            ));
        }
        hb
    }

    /// A hyphenation box made of exactly one glyph run, with the source
    /// characters recovered from the T1 codes (ligature glyphs are expanded
    /// back to their component letters).
    fn single_run_text(
        &self,
        hb: &HB,
    ) -> Option<(crate::font::FontId, f64, u32, Option<Arc<str>>, String)> {
        let mut found = None;
        for item in &hb.items {
            let Item::GlyphRun {
                font,
                size,
                glyphs,
                color,
                link,
                ..
            } = item
            else {
                return None;
            };
            if found.is_some() {
                return None;
            }
            let data = self.fonts.font(*font);
            let codes = data.t1_codes.borrow();
            let mut text = String::new();
            for g in glyphs {
                let code = *codes.get(&g.gid)?;
                let ch = self.fonts.code_char(code)?;
                match ch {
                    '\u{fb00}' => text.push_str("ff"),
                    '\u{fb01}' => text.push_str("fi"),
                    '\u{fb02}' => text.push_str("fl"),
                    '\u{fb03}' => text.push_str("ffi"),
                    '\u{fb04}' => text.push_str("ffl"),
                    _ => text.push(ch),
                }
            }
            found = Some((*font, *size, *color, link.clone(), text));
        }
        found
    }

    fn shape_single_font(
        &self,
        font: crate::font::FontId,
        size: f64,
        color: u32,
        link: Option<Arc<str>>,
        text: &str,
    ) -> HB {
        let runs = self.fonts.shape_runs(font, size, text);
        let mut hb = HB::new();
        for (run_font, run) in runs {
            let mut glyphs = Vec::with_capacity(run.glyphs.len());
            let mut x = 0.0;
            for g in &run.glyphs {
                glyphs.push(PositionedGlyph {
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
                    color,
                    link: link.clone(),
                    hscale: 1.0,
                }],
            ));
        }
        hb
    }

    /// pdfTeX joins the two halves of a non-breaking discretionary into one
    /// word before shaping, so `of` + `fice` becomes the single `ffi`
    /// ligature.  Reproduce that when a flagged penalty stays inside a line.
    fn merge_hyphen_boxes(&self, left: &HBox, right: &HBox) -> Option<HBox> {
        let (font, size, color, link, mut text) = self.single_run_text(&left.hb)?;
        let (rfont, rsize, rcolor, rlink, rtext) = self.single_run_text(&right.hb)?;
        if font != rfont || (size - rsize).abs() > 1e-9 || color != rcolor || link != rlink {
            return None;
        }
        text.push_str(&rtext);
        let hb = self.shape_single_font(font, size, color, link, &text);
        let mut footnotes = left.footnotes.clone();
        footnotes.extend(right.footnotes.iter().copied());
        Some(HBox { hb, footnotes })
    }

    fn space_glue(&self, style: TextStyle, space_factor: u32, frenchspacing: bool) -> Node {
        let size = style.size_pt();
        let family = Family::from(style.family);
        let font = self.fonts.text_font_sized(
            TextKey {
                family,
                bold: style.bold,
                italic: style.italic,
            },
            size,
        );
        if let Some(tfm) = self.fonts.tfm_for_font(font, size) {
            // TeX's app_space: scale the fontdimens with store_scaled, then
            // multiply stretch/shrink by xn_over_d's truncating arithmetic.
            let size_sp = (size * 65536.0).round() as i64;
            let mut width = tfm.param_scaled(1, size_sp);
            if space_factor >= 2000 && !frenchspacing {
                width += tfm.param_scaled(6, size_sp);
            }
            let stretch =
                crate::tfm::xn_over_d(tfm.param_scaled(2, size_sp), space_factor as i64, 1000);
            let shrink = crate::tfm::xn_over_d(
                tfm.param_scaled(3, size_sp),
                1000,
                (space_factor as i64).max(1),
            );
            return Node::Glue {
                width: width as f64 / 65536.0,
                stretch: stretch as f64 / 65536.0,
                shrink: shrink as f64 / 65536.0,
            };
        }
        let space = self
            .fonts
            .font(font)
            .glyph_index(' ')
            .map(|g| self.fonts.font(font).metrics(g, size).advance)
            .unwrap_or(size * 0.333);
        let scale = space_factor as f64 / 1000.0;
        let extra = if space_factor >= 2000 && !frenchspacing {
            space * 0.3333
        } else {
            0.0
        };
        Node::Glue {
            width: space + extra,
            stretch: space * 0.5 * scale,
            shrink: space / 3.0 / scale.max(0.001),
        }
    }

    pub(crate) fn picture_hb(
        &self,
        width: &lrs_tex::Length,
        height: &lrs_tex::Length,
        items: &[lrs_tex::PictureItem],
        size: Pt,
    ) -> HB {
        let w = resolve_length(width, size, 345.0, 345.0, 550.0);
        let h = resolve_length(height, size, 345.0, 345.0, 550.0);
        let mut hb = HB::new();
        hb.width = w;
        hb.height = h;
        hb.depth = 0.0;
        for it in items {
            self.picture_item(&mut hb, it, size);
        }
        hb
    }

    fn picture_item(&self, hb: &mut HB, item: &lrs_tex::PictureItem, size: Pt) {
        match item {
            lrs_tex::PictureItem::Line {
                x1,
                y1,
                dir_x,
                dir_y,
                length,
                vector,
                color,
                ..
            } => {
                let x = *x1 as f64 / 10.0;
                let y = *y1 as f64 / 10.0;
                let len = *length as f64 / 10.0;
                let font = self.fonts.line10_face();
                let whole = self.fonts.font_param(font, 10.0, 8);
                if *dir_y == 0 {
                    let sign = if *dir_x < 0 { -1.0 } else { 1.0 };
                    hb.items.push(Item::Line {
                        x1: x,
                        y1: y,
                        x2: x + sign * len,
                        y2: y,
                        thickness: whole,
                        color: *color,
                    });
                } else if *dir_x == 0 {
                    let sign = if *dir_y < 0 { -1.0 } else { 1.0 };
                    hb.items.push(Item::Line {
                        x1: x,
                        y1: y,
                        x2: x,
                        y2: y + sign * len,
                        thickness: whole,
                        color: *color,
                    });
                } else {
                    self.picture_sline(hb, x, y, *dir_x, *dir_y, len, *vector, *color);
                }
            }
            lrs_tex::PictureItem::Circle {
                x,
                y,
                diameter,
                color,
            } => self.picture_circle(
                hb,
                *x as f64 / 10.0,
                *y as f64 / 10.0,
                *diameter as f64 / 10.0,
                *color,
            ),
            lrs_tex::PictureItem::Fill {
                x,
                y,
                width,
                height,
                color,
            } => {
                hb.items.push(Item::Rule {
                    x: *x as f64 / 10.0,
                    y: *y as f64 / 10.0,
                    width: *width as f64 / 10.0,
                    height: *height as f64 / 10.0,
                    color: *color,
                });
            }
            lrs_tex::PictureItem::Text {
                x,
                y,
                width,
                height,
                inlines,
            } => {
                let mut sub = self.inline_hbox(inlines, size);
                let bx = *x as f64 / 10.0;
                let by = *y as f64 / 10.0;
                if *width > 0 || *height > 0 {
                    let bw = *width as f64 / 10.0;
                    let bh = *height as f64 / 10.0;
                    let dx = bx + (bw - sub.width) / 2.0;
                    let dy = by + (bh - (sub.height + sub.depth)) / 2.0 + sub.depth;
                    sub.shift(dx, dy);
                } else {
                    sub.shift(bx, by);
                }
                hb.items.extend(sub.items);
            }
        }
    }

    fn picture_glyph(&self, hb: &mut HB, font: FontId, code: u8, size: Pt, x: Pt, y: Pt) {
        let Some(slot) = self.fonts.type1_slot(font, size, code, None) else {
            return;
        };
        hb.height = hb.height.max(y + slot.height);
        hb.depth = hb.depth.max(-y + slot.depth);
        hb.items.push(Item::GlyphRun {
            font,
            size,
            x,
            y,
            glyphs: vec![PositionedGlyph {
                gid: slot.key,
                x: 0.0,
                y: 0.0,
                advance: slot.width,
            }],
            color: 0,
            link: None,
            hscale: 1.0,
        });
    }

    /// LaTeX's \@getlinechar: LINE10's bank of slope glyphs.
    fn line_char(x: i32, y: i32) -> u8 {
        let mut n = x * 8 - 9;
        if y > 0 {
            n += y;
        } else {
            n += -y + 64;
        }
        n.rem_euclid(256) as u8
    }

    /// LaTeX's \@getrarrow.
    fn right_arrow(x: i32, y: i32) -> u8 {
        let b = y.abs();
        let n = match b {
            0 => 45,
            1 => {
                if x < 3 {
                    x * 24 - 6
                } else if x == 3 {
                    49
                } else {
                    58
                }
            }
            2 => {
                if x < 3 {
                    x * 24 - 3
                } else {
                    51
                }
            }
            3 => x * 16 - 2,
            _ => x * 16 + 7,
        };
        let n = if y < 0 { n + 64 } else { n };
        n.rem_euclid(256) as u8
    }

    fn picture_sline(
        &self,
        hb: &mut HB,
        x: Pt,
        y: Pt,
        dir_x: i32,
        dir_y: i32,
        len: Pt,
        vector: bool,
        _color: u32,
    ) {
        let font = self.fonts.line10_face();
        let mut xarg = dir_x;
        let mut yyarg = dir_y;
        let neg = xarg < 0;
        if neg {
            xarg = -xarg;
            yyarg = -yyarg;
        }
        if xarg > 6 || yyarg.abs() > 6 || len <= 0.0 {
            return;
        }
        let code = Self::line_char(xarg, yyarg);
        let Some(slot) = self.fonts.type1_slot(font, 10.0, code, None) else {
            return;
        };
        let sp = |v: f64| (v * 65536.0).round() as i64;
        let to_pt = |v: i64| v as f64 / 65536.0;
        let wd_sp = sp(slot.width);
        let ht_sp = sp(slot.height);
        let len_sp = sp(len);
        if wd_sp <= 0 {
            return;
        }
        let sign = if yyarg > 0 { 1.0 } else { -1.0 };
        let dir_x_sign = if neg { -1.0 } else { 1.0 };
        let place = |hb: &mut HB, xpos: i64, ypos: i64, code: u8| {
            self.picture_glyph(
                hb,
                font,
                code,
                10.0,
                x + dir_x_sign * to_pt(xpos),
                y + sign * to_pt(ypos),
            );
        };
        let mut clnwd = wd_sp;
        let mut clnht = 0i64;
        while clnwd < len_sp {
            place(hb, clnwd - wd_sp, clnht, code);
            clnht += ht_sp;
            clnwd += wd_sp;
        }
        clnht -= ht_sp;
        clnwd -= wd_sp;
        let tempdima = len_sp - clnwd;
        let tempdimb = tempdima - wd_sp;
        let final_x = clnwd + tempdimb;
        let tempcnta = tempdima * 1000 / wd_sp;
        clnht += ht_sp * tempcnta / 1000;
        place(hb, final_x, clnht, code);
        if vector {
            let arrow = Self::right_arrow(xarg, yyarg);
            place(hb, final_x, clnht, arrow);
        }
    }

    fn picture_circle(&self, hb: &mut HB, x: Pt, y: Pt, d: Pt, _color: u32) {
        let font = self.fonts.lcircle10_face();
        if d > 15.5 {
            let mut n = ((d + 2.0) / 4.0).floor() as i32;
            if n > 10 {
                n = 10;
            }
            if n > 0 {
                n -= 1;
            }
            let base = (4 * n).rem_euclid(256) as u8;
            let Some(slot) = self.fonts.type1_slot(font, 10.0, base, None) else {
                return;
            };
            let wd = slot.width;
            let ovro = slot.height;
            for (code, dx, dy) in [
                (base.wrapping_add(2), -ovro, -ovro),
                (base.wrapping_add(1), -ovro + wd, -ovro),
                (base.wrapping_add(3), -ovro, -ovro + wd),
                (base, -ovro + wd, -ovro + wd),
            ] {
                self.picture_glyph(hb, font, code, 10.0, x + dx, y + dy);
            }
        } else {
            let mut n = ((d + 0.5) / 1.0).floor() as i32;
            if n > 15 {
                n = 15;
            }
            if n > 0 {
                n -= 1;
            }
            let code = (n + 96).rem_euclid(256) as u8;
            self.picture_glyph(hb, font, code, 10.0, x, y);
        }
    }

    fn rotated_hb(&self, angle: f64, inlines: &[Inline], size: Pt) -> HB {
        let inner = self.inline_hbox(inlines, size);
        let (sin, cos) = tex_trig(angle);
        let w = inner.width;
        let h = inner.height;
        let d = inner.depth;
        // graphicx measures the rotated box with TeX's dimension arithmetic:
        // .9063/.4226 are the trig table's four-decimal values and every
        // product is a truncated scaled-point multiplication.
        let right = tex_scale(w, cos) - tex_scale(-d, sin);
        let left = -tex_scale(h, sin);
        let width = right - left;
        let height = tex_scale(w, sin) + tex_scale(h, cos);
        let depth = tex_scale(d, cos);
        let kern = -left;
        let mut items = inner.items;
        crate::display::shift_items(&mut items, kern, 0.0);
        HB::from_items(
            width,
            height,
            depth,
            vec![Item::Rotated {
                x: kern,
                y: 0.0,
                angle,
                items,
            }],
        )
    }

    fn decorated_hbox(
        &self,
        inlines: &[Inline],
        size: Pt,
        background: Option<u32>,
        frame: bool,
    ) -> HB {
        let inner = self.inline_hbox(inlines, size);
        let pad = 3.0;
        let thickness = if frame { 26214.0 / 65536.0 } else { 0.0 };
        let width = inner.width + 2.0 * (pad + thickness);
        let height = inner.height + pad + thickness;
        let depth = inner.depth + pad + thickness;
        let mut rules = Vec::new();
        if let Some(color) = background {
            rules.push(Item::Rule {
                x: 0.0,
                y: -depth,
                width,
                height: height + depth,
                color,
            });
        }
        let mut frame_rules = Vec::new();
        if frame {
            // TeX draws the frame in this order: top, left, right, bottom,
            // with the sides spanning between the horizontal rule centres.
            let side_y = -depth + thickness / 2.0;
            let side_h = height + depth - thickness;
            for (x, y, w, h) in [
                (0.0, height - thickness, width, thickness),
                (0.0, side_y, thickness, side_h),
                (width - thickness, side_y, thickness, side_h),
                (0.0, -depth, width, thickness),
            ] {
                frame_rules.push(Item::Rule {
                    x,
                    y,
                    width: w,
                    height: h,
                    color: 0,
                });
            }
        }
        let mut items = rules;
        let mut content = inner;
        content.shift(pad + thickness, 0.0);
        items.extend(content.items);
        // The border is painted over the text, as LaTeX's \@framebox does.
        items.extend(frame_rules);
        if let Some(tint) = background {
            // LaTeX pops the color stack when the colorbox ends; pdfTeX
            // writes the pushed and restored colours inside the text object,
            // which pymupdf exposes as a span boundary.
            items.push(Item::TextBreak { tint, restore: 0 });
        }
        HB::from_items(width, height, depth, items)
    }

    pub(crate) fn inline_hbox(&self, inlines: &[Inline], size: Pt) -> HB {
        let mut hb = HB::new();
        let mut last: Option<(char, TextStyle)> = None;
        for inline in inlines {
            match inline {
                Inline::Text { text, style } => {
                    let mut s = *style;
                    s.size = (size * 100.0).round() as u16;
                    if let Some(c) = text.chars().last() {
                        last = Some((c, s));
                    }
                    let text = text.replace('\u{a0}', " ");
                    hb = hb.hcat(self.shape_piece(&text, s));
                }
                Inline::Nbsp => {
                    hb = hb.hcat(self.shape_piece("\u{a0}", TextStyle::default().with_size(size)));
                }
                Inline::ColumnBreak
                | Inline::RowBreak
                | Inline::BreakOpportunity
                | Inline::Penalty(_) => {}
                Inline::FootnoteMarkless(_) => {}
                Inline::Footnote(idx) => {
                    let marks = [
                        "\u{2217}", "\u{2020}", "\u{2021}", "\u{00a7}", "\u{00b6}", "\u{2016}",
                    ];
                    let mark = marks.get(*idx % marks.len()).copied().unwrap_or("*");
                    let mut s = TextStyle::default().with_size(script_size_for(size));
                    s.bold = false;
                    let mut sup = self.shape_piece(mark, s);
                    // \thanks marks in a title/author line are set after the
                    // centered text but do not participate in the centering
                    // width (LaTeX's \@makefnmark box is not counted).
                    let mark_x = hb.width;
                    sup.shift(mark_x, size * 0.35);
                    sup.height += size * 0.35;
                    hb.height = hb.height.max(sup.height);
                    hb.depth = hb.depth.max(sup.depth);
                    hb.items.extend(sup.items);
                }
                Inline::VSpace(_) => {}
                Inline::Math(expr) => {
                    let m = crate::mathlayout::layout_expr(
                        self.fonts,
                        expr,
                        crate::mathlayout::MathEnv {
                            size,
                            style: lrs_tex::MathStyle::Text,
                            display: false,
                        },
                    );
                    hb = hb.hcat(m);
                }
                Inline::Space(len) => {
                    let w = resolve_length(len, size, 345.0, 345.0, 550.0);
                    hb.width += w;
                }
                Inline::StretchSpace { width, .. } => {
                    hb.width += resolve_length(width, size, 345.0, 345.0, 550.0);
                }
                Inline::Kern(len) => {
                    hb.width += resolve_length(len, size, 345.0, 345.0, 550.0);
                }
                Inline::ItalicCorrection => {
                    if let Some((ch, style)) = last {
                        let font = self.fonts.text_font_sized(
                            TextKey {
                                family: Family::from(style.family),
                                bold: style.bold,
                                italic: style.italic,
                            },
                            size,
                        );
                        hb.width += self.fonts.italic_correction(font, ch, size);
                    }
                }
                Inline::Superscript(items) => {
                    let script = script_size_for(size);
                    let mut sub = self.inline_hbox(items, script);
                    sub.shift(0.0, size * 0.35);
                    sub.height += size * 0.35;
                    hb = hb.hcat(sub);
                }
                Inline::Subscript(items) => {
                    let script = script_size_for(size);
                    let mut sub = self.inline_hbox(items, script);
                    sub.shift(0.0, -size * 0.2);
                    sub.depth += size * 0.2;
                    hb = hb.hcat(sub);
                }
                Inline::HBox(items) => {
                    hb = hb.hcat(self.inline_hbox(items, size));
                }
                Inline::Raised { dy, children } => {
                    let mut sub = self.inline_hbox(children, size);
                    let dy = resolve_length(dy, size, 345.0, 345.0, 550.0);
                    sub.shift(0.0, dy);
                    if dy > 0.0 {
                        sub.height += dy;
                    } else {
                        sub.depth -= dy;
                    }
                    hb = hb.hcat(sub);
                }
                Inline::Scaled {
                    factor,
                    width,
                    height,
                    children,
                } => {
                    let mut inner = self.inline_hbox(children, size);
                    let scale = if let Some(f) = factor {
                        *f as f64 / 1000.0
                    } else if let Some(w) = width {
                        let w = resolve_length(&w, size, 345.0, 345.0, 550.0);
                        if inner.width > 0.0 {
                            w / inner.width
                        } else {
                            1.0
                        }
                    } else if let Some(h) = height {
                        let h = resolve_length(&h, size, 345.0, 345.0, 550.0);
                        let ext = inner.height + inner.depth;
                        if ext > 0.0 { h / ext } else { 1.0 }
                    } else {
                        1.0
                    };
                    if scale.is_finite() && scale > 0.0 && (scale - 1.0).abs() > 1e-9 {
                        crate::display::scale_items(&mut inner.items, scale);
                        inner.width *= scale;
                        inner.height *= scale;
                        inner.depth *= scale;
                    }
                    hb = hb.hcat(inner);
                }
                Inline::Framed(items)
                | Inline::ColorBox {
                    children: items, ..
                } => {
                    let color = match inline {
                        Inline::ColorBox { color, .. } => Some(*color),
                        _ => None,
                    };
                    hb = hb.hcat(self.decorated_hbox(items, size, color, color.is_none()));
                }
                Inline::Picture {
                    width,
                    height,
                    items,
                } => {
                    hb = hb.hcat(self.picture_hb(width, height, items, size));
                }
                Inline::Rotated { angle, children } => {
                    hb = hb.hcat(self.rotated_hb(*angle as f64 / 1000.0, children, size));
                }
                Inline::Ref { key, .. } => {
                    hb = hb.hcat(
                        self.shape_piece(&format!("??{key}"), TextStyle::default().with_size(size)),
                    );
                }
                Inline::Link { url, children } => {
                    let mut sub = self.inline_hbox(children, size);
                    sub.set_link(&Arc::from(url.as_str()));
                    hb = hb.hcat(sub);
                }
                Inline::Image {
                    path,
                    width,
                    height,
                    scale,
                    page,
                    trim,
                } => {
                    if let Some(entry) = self.images.get_spec(path, *page, *trim) {
                        let (nw, nh) = entry.data.natural_size_pt();
                        let sc = *scale as f64 / 1000.0;
                        let w = width
                            .as_ref()
                            .map(|l| resolve_length(l, size, 345.0, 345.0, 550.0))
                            .unwrap_or(nw * sc);
                        let h = height
                            .as_ref()
                            .map(|l| resolve_length(l, size, 345.0, 345.0, 550.0))
                            .unwrap_or(if nw > 0.0 { w * nh / nw } else { nh });
                        let img = if matches!(
                            entry.data.as_ref(),
                            crate::image::ImageData::Placeholder { .. }
                        ) {
                            self.image_placeholder(w, h, path, size)
                        } else {
                            HB::from_items(
                                w,
                                h,
                                0.0,
                                vec![Item::Image {
                                    image: entry.id,
                                    x: 0.0,
                                    y: 0.0,
                                    width: w,
                                    height: h,
                                }],
                            )
                        };
                        hb = hb.hcat(img);
                    } else {
                        let w = width
                            .as_ref()
                            .map(|l| resolve_length(l, size, 345.0, 345.0, 550.0))
                            .unwrap_or(size * 12.0)
                            .max(1.0);
                        let h = height
                            .as_ref()
                            .map(|l| resolve_length(l, size, 345.0, 345.0, 550.0))
                            .unwrap_or(w / 1.5)
                            .max(1.0);
                        let placeholder = self.image_placeholder(w, h, path, size);
                        hb = hb.hcat(placeholder);
                    }
                }
                Inline::Anchor(_)
                | Inline::Footnote(_)
                | Inline::LineBreak { .. }
                | Inline::HFill
                | Inline::PageNumber
                | Inline::Rule { .. } => {}
            }
        }
        hb
    }

    // ------------------------------------------------------------------
    // Knuth-Plass line breaking
    // ------------------------------------------------------------------

    fn break_lines(&self, nodes: &[Node], cfg: &ParagraphConfig, plain: bool) -> Vec<Line> {
        let mut result = Vec::new();
        let mut start = 0usize;
        // Forced breaks split the node list into independent chunks.
        while start < nodes.len() {
            let mut end = start;
            while end < nodes.len() && !matches!(nodes[end], Node::ForcedBreak) {
                end += 1;
            }
            if end > start {
                let chunk = &nodes[start..end];
                let mut lines = self.break_chunk(chunk, cfg, start == 0, plain);
                result.append(&mut lines);
            }
            if end < nodes.len() {
                start = end + 1;
                // A forced break with no material still advances a line.
                if start <= nodes.len()
                    && (start == nodes.len() || matches!(nodes[start], Node::ForcedBreak))
                {
                    if let Some(last) = result.last_mut() {
                        last.badness = 0.0;
                    }
                }
            } else {
                break;
            }
        }
        result
    }

    fn break_chunk(
        &self,
        nodes: &[Node],
        cfg: &ParagraphConfig,
        first_chunk: bool,
        plain: bool,
    ) -> Vec<Line> {
        if std::env::var("LRS_DEBUG_NODES").is_ok() && (cfg.width - 345.0).abs() < 1.0 {
            eprintln!("chunk first={first_chunk} n={}", nodes.len());
            for (i, nd) in nodes.iter().enumerate() {
                match nd {
                    Node::Box(b) => eprintln!("  {i} box w={:.2}", b.hb.width),
                    Node::Glue {
                        width,
                        stretch,
                        shrink,
                    } => {
                        eprintln!("  {i} glue w={width:.2} s={stretch:.2} h={shrink:.2}")
                    }
                    Node::Penalty { value, .. } => eprintln!("  {i} pen {value}"),
                    Node::ForcedBreak => eprintln!("  {i} break"),
                    Node::Anchor(_) => {}
                }
            }
        }
        #[derive(Clone, Debug)]
        struct Active {
            pos: usize,
            fitness: u8,
            flagged: bool,
            demerits: f64,
            prev: Option<usize>,
            bp: usize,
        }
        let n = nodes.len();
        let mut pw = vec![0.0; n + 1];
        let mut ps = vec![0.0; n + 1];
        let mut ph = vec![0.0; n + 1];
        for (i, node) in nodes.iter().enumerate() {
            let (w, s, h) = match node {
                Node::Box(b) => (b.hb.width, 0.0, 0.0),
                Node::Glue {
                    width,
                    stretch,
                    shrink,
                } => (*width, *stretch, *shrink),
                Node::Penalty { .. } | Node::ForcedBreak | Node::Anchor(_) => (0.0, 0.0, 0.0),
            };
            pw[i + 1] = pw[i] + w;
            ps[i + 1] = ps[i] + s;
            ph[i + 1] = ph[i] + h;
        }
        let mut states: Vec<Active> = vec![Active {
            pos: 0,
            fitness: 1,
            flagged: false,
            demerits: 0.0,
            prev: None,
            bp: 0,
        }];
        let mut best_at_end: Option<usize> = None;
        // TeX retries with \tolerance=10000 when no feasible break sequence
        // exists at the requested tolerance, so overfull paragraphs still
        // produce sensible line breaks instead of one giant line.
        // TeX first tries \pretolerance=100 without automatic hyphenation;
        // only when that fails does it allow hyphenation at \tolerance.
        let pretol = 100.0;
        // \emergencystretch is added only in TeX's final (emergency) pass;
        // the second pass runs at \tolerance without it.
        let mut passes = [
            (pretol, 0.0, false),
            (cfg.tolerance, 0.0, true),
            (cfg.tolerance.max(10_000.0), cfg.emergency_stretch, true),
        ];
        if cfg.emergency_stretch <= 0.0 {
            passes[2].1 = 0.0;
        }
        if pretol >= cfg.tolerance || !plain {
            passes[0].0 = -1.0;
        }
        let mut success = false;
        let mut used_greedy = false;
        let mut greedy_result: Option<Vec<(usize, usize)>> = None;
        let pass_count = passes.len();
        for (pass_index, (tol, emergency, allow_hyphen)) in passes.iter_mut().enumerate() {
            if *tol < 0.0 {
                // A negative tolerance marks a disabled pass (e.g. TeX's
                // \pretolerance when it does not apply), not a pass that
                // only admits forced breaks.
                continue;
            }
            best_at_end = None;
            for bp in 0..=n {
                if !is_legal_break(nodes, bp) {
                    continue;
                }
                let forced = bp == n || matches!(nodes.get(bp), Some(Node::ForcedBreak));
                let mut candidates: Vec<Active> = Vec::new();
                for (si, state) in states.iter().enumerate() {
                    if state.pos > bp {
                        continue;
                    }
                    if (!*allow_hyphen || cfg.ragged_right)
                        && matches!(nodes.get(bp), Some(Node::Penalty { flagged: true, .. }))
                    {
                        continue;
                    }
                    if state.pos == bp && bp < n {
                        continue;
                    }
                    let star = state.pos;
                    let width = pw[bp] - pw[star];
                    let mut stretch = ps[bp] - ps[star];
                    let mut shrink = ph[bp] - ph[star];
                    if cfg.font_expansion > 0.0 {
                        let extra = cfg.font_expansion * width.abs();
                        shrink += extra;
                    }
                    let line_first = star == 0 && first_chunk;
                    let target = cfg.width - if line_first { cfg.indent } else { cfg.hang };
                    let mut extra_hyphen = 0.0;
                    let mut hyp_penalty = 0.0;
                    let mut flagged = false;
                    let penalty_value = match nodes.get(bp) {
                        Some(Node::Penalty {
                            value,
                            flagged: f,
                            hyphen,
                            ..
                        }) => {
                            flagged = *f;
                            if *f {
                                if let Some(h) = hyphen {
                                    extra_hyphen = h.hb.width;
                                }
                                hyp_penalty = 50.0;
                            }
                            *value as f64
                        }
                        Some(Node::ForcedBreak) | None => 0.0,
                        _ => 0.0,
                    };
                    let natural = width + extra_hyphen;
                    let at_end = bp == n;
                    let (ratio, badness) = if at_end {
                        // The final line carries \parfillskip (infinite
                        // stretch), so underfull badness is zero.  An
                        // overfull final line has badness 10000 and is only
                        // accepted by the tolerance-10000 retry, as in TeX.
                        if natural > target + 0.1 {
                            // An overfull last line is only feasible when it
                            // fits with the available shrink; even then TeX
                            // gives it badness 10000 so a shorter final line
                            // wins whenever one exists.  Grossly overfull
                            // "one line for the whole paragraph" candidates
                            // stay infeasible.
                            if natural > target + shrink + 0.01 {
                                continue;
                            }
                            // A final line that is overfull but still fits
                            // within the paragraph's shrink is shipped with
                            // the ordinary shrink badness, not automatically
                            // badness 10000: TeX's \parfillskip adds infinite
                            // stretch at the end, not extra shrink.
                            let r = (target - natural) / shrink;
                            (r, 100.0 * r.abs().powi(3))
                        } else {
                            (0.0, 0.0)
                        }
                    } else if forced {
                        if natural > target + 0.01 {
                            (0.0, 10000.0 * (natural - target) / target.max(1.0))
                        } else {
                            (0.0, 0.0)
                        }
                    } else if cfg.ragged_right {
                        if natural > target + 0.01 {
                            // \rightskip's infinite stretch absorbs any
                            // slack, but the interword glue can still shrink
                            // when the natural width slightly exceeds the
                            // measure; TeX accepts such a line when the
                            // shrink ratio stays within \tolerance.
                            if shrink > 0.0 {
                                let r = (target - natural) / shrink;
                                // TeX's badness is an integer; a line that
                                // overflows by less than 0.01 of its shrink
                                // ties at zero and therefore wins against an
                                // earlier underfull break.
                                (r, (100.0 * (-r).abs().powi(3)).round())
                            } else {
                                (-10.0, 10000.0)
                            }
                        } else {
                            (0.0, 0.0)
                        }
                    } else if natural <= target {
                        if stretch > 1.0e8 {
                            (0.0, 0.0)
                        } else if stretch + *emergency > 0.0 {
                            let r = (target - natural) / (stretch + *emergency);
                            (r, 100.0 * r.powi(3))
                        } else if natural < target - 0.01 {
                            (0.0, 10000.0)
                        } else {
                            (0.0, 0.0)
                        }
                    } else if shrink > 0.0 {
                        let r = (target - natural) / shrink;
                        (r, 100.0 * (-r).abs().powi(3))
                    } else {
                        (-10.0, 10000.0)
                    };
                    if std::env::var("LRS_DEBUG_BREAKS").is_ok() && natural > 280.0 {
                        eprintln!(
                            "W {cw:.2} bp {bp} star {} natural {:.2} stretch {:.2} shrink {:.2} target {target:.2} ratio {ratio:.2} bad {badness:.1} tol {tol}",
                            state.pos,
                            natural,
                            stretch,
                            shrink,
                            cw = cfg.width
                        );
                    }
                    if !forced && (ratio < -1.0 || badness > *tol) {
                        continue;
                    }
                    let fitness = if ratio < -0.5 {
                        0
                    } else if ratio <= 0.5 {
                        1
                    } else if ratio <= 1.0 {
                        2
                    } else {
                        3
                    };
                    let mut demerits = (10.0 + badness).powi(2);
                    // TeX's \hyphenpenalty is attached to every flagged
                    // discretionary; the node value itself is zero.
                    demerits += hyp_penalty * hyp_penalty;
                    if penalty_value >= 0.0 {
                        demerits += penalty_value.powi(2);
                    } else {
                        demerits -= penalty_value.powi(2);
                    }
                    if flagged && state.flagged {
                        demerits += 10000.0;
                    }
                    if state.fitness.abs_diff(fitness) > 1 {
                        demerits += 10000.0;
                    }
                    if at_end && state.flagged {
                        // \finalhyphendemerits
                        demerits += 5000.0;
                    }
                    candidates.push(Active {
                        pos: bp + 1,
                        fitness,
                        flagged,
                        demerits: state.demerits + demerits,
                        prev: Some(si),
                        bp,
                    });
                }
                // TeX's try_break keeps one active node per fitness class
                // for a breakpoint; ties are won by the later candidate.
                for c in candidates {
                    let key = (c.pos, c.fitness);
                    if let Some(existing) = states.iter().position(|s| (s.pos, s.fitness) == key) {
                        if c.demerits <= states[existing].demerits {
                            states[existing] = c;
                        }
                    } else {
                        states.push(c);
                    }
                }
                if bp == n {
                    best_at_end = states
                        .iter()
                        .enumerate()
                        .filter(|(_, s)| s.pos == n + 1)
                        .min_by(|a, b| a.1.demerits.partial_cmp(&b.1.demerits).unwrap())
                        .map(|(i, _)| i);
                }
            }
            if best_at_end.is_some() {
                success = true;
                break;
            }
            if pass_index > 0 {
                // TeX's first fallback is the greedy break pass: it keeps a
                // feasible line and ships the remainder overfull.  Only when
                // even that cannot form a line do we retry the DP with
                // \tolerance=10000 (long paragraphs whose first line is
                // merely loose, not broken).
                let greedy = greedy_breaks(nodes, cfg);
                // A greedy result is only useful when its overfull tail is a
                // real line (as in LaTeX's picture/hyperlink lines).  If it
                // dumps thousands of words into one "last line", the
                // \tolerance=10000 pass finds TeX's actual breaks.
                let tail_ok = greedy
                    .last()
                    .map(|(s, e)| pw[*e] - pw[*s] <= cfg.width * 2.0)
                    .unwrap_or(false);
                if greedy.len() > 1 && tail_ok {
                    greedy_result = Some(greedy);
                    used_greedy = true;
                    success = true;
                    break;
                }
            }
            // Retry with a fresh set of states.
            states = vec![Active {
                pos: 0,
                fitness: 1,
                flagged: false,
                demerits: 0.0,
                prev: None,
                bp: 0,
            }];
        }
        let mut breaks: Vec<(usize, usize)> = greedy_result.unwrap_or_default();
        if success && !used_greedy {
            if let Some(mut idx) = best_at_end {
                loop {
                    let s = &states[idx];
                    if let Some(prev) = s.prev {
                        breaks.push((states[prev].pos, s.bp));
                        idx = prev;
                    } else {
                        break;
                    }
                }
                breaks.reverse();
            }
        }
        if breaks.is_empty() {
            // Emergency fallback: greedy breaks.
            breaks = greedy_breaks(nodes, cfg);
        }
        if std::env::var("LRS_DEBUG_BREAKS").is_ok() {
            eprintln!("chunk nodes={} width={} breaks={:?}", n, cfg.width, breaks);
            for (i, node) in nodes.iter().enumerate() {
                match node {
                    Node::Box(b) => eprintln!("  {i} box w={:.1}", b.hb.width),
                    Node::Glue {
                        width,
                        stretch,
                        shrink,
                    } => eprintln!("  {i} glue w={width:.2} s={stretch:.2} h={shrink:.2}"),
                    Node::Penalty { value, .. } => eprintln!("  {i} pen {value}"),
                    Node::ForcedBreak => eprintln!("  {i} forced"),
                    Node::Anchor(_) => eprintln!("  {i} anchor"),
                }
            }
        }
        let mut lines = Vec::new();
        for (i, (s, e)) in breaks.iter().enumerate() {
            let is_last = i + 1 == breaks.len();
            let line = self.build_line(nodes, *s, *e, cfg, is_last, first_chunk);
            lines.push(line);
        }
        if lines.is_empty() && !nodes.is_empty() {
            lines.push(self.build_line(nodes, 0, n, cfg, true, first_chunk));
        }
        lines
    }

    /// pdfTeX creates one annotation per line a hyperref link touches: the
    /// fragment spans from the link start (first line) or line start to the
    /// line end or link end (last line), using the line's height and depth.
    fn append_link_boxes(&self, lines: &mut [Line], cfg: &ParagraphConfig) {
        let mut occurrences: Vec<std::collections::HashMap<String, (f64, f64)>> = Vec::new();
        for line in lines.iter() {
            let mut map: std::collections::HashMap<String, (f64, f64)> =
                std::collections::HashMap::new();
            for item in &line.hb.items {
                if let Item::GlyphRun {
                    x,
                    glyphs,
                    link: Some(url),
                    ..
                } = item
                {
                    for g in glyphs {
                        let gx = *x + g.x;
                        let entry = map.entry(url.to_string()).or_insert((gx, gx + g.advance));
                        entry.0 = entry.0.min(gx);
                        entry.1 = entry.1.max(gx + g.advance);
                    }
                }
            }
            occurrences.push(map);
        }
        let mut seen: std::collections::HashMap<String, (usize, usize)> =
            std::collections::HashMap::new();
        for (li, map) in occurrences.iter().enumerate() {
            for url in map.keys() {
                let e = seen.entry(url.clone()).or_insert((li, li));
                e.1 = li;
            }
        }
        // HashMap iteration order is randomized per process; sort by the
        // link's first appearance (line, then left edge) so clean rebuilds
        // produce identical annotation order.
        let mut order: Vec<(String, (usize, usize))> = seen.into_iter().collect();
        order.sort_by(|a, b| {
            let la = occurrences[a.1.0].get(&a.0).map(|o| o.0).unwrap_or(0.0);
            let lb = occurrences[b.1.0].get(&b.0).map(|o| o.0).unwrap_or(0.0);
            (a.1.0, la.to_bits(), &a.0).cmp(&(b.1.0, lb.to_bits(), &b.0))
        });
        for (url, (first, last)) in order {
            for li in first..=last {
                let Some(line) = lines.get_mut(li) else {
                    continue;
                };
                let occ = occurrences[li].get(&url);
                let left = if li == first {
                    occ.map(|o| o.0).unwrap_or(0.0)
                } else {
                    0.0
                };
                let right = if li == last {
                    occ.map(|o| o.1).unwrap_or(0.0)
                } else {
                    cfg.width
                };
                line.hb.items.push(Item::LinkBox {
                    x1: left,
                    y1: -line.depth,
                    x2: right,
                    y2: line.height,
                    url: url.clone(),
                });
            }
        }
    }

    /// Apply a justified line's glue set to the top-level math spacing inside
    /// a box.  TeX's spacing glues are ordinary glue nodes in the paragraph
    /// line, so they stretch and shrink along with the interword spaces.
    fn glue_set_math(hb: &mut HB, ratio: f64) {
        if hb.glue_slots.is_empty() {
            return;
        }
        let mut cum = 0.0;
        let mut deltas: Vec<(f64, f64)> = Vec::with_capacity(hb.glue_slots.len());
        for (x0, st, sh) in &hb.glue_slots {
            let amount = if ratio >= 0.0 { *st } else { *sh };
            cum += (ratio * (amount * 65536.0).round()).round() / 65536.0;
            deltas.push((*x0, cum));
        }
        let total = cum;
        for item in &mut hb.items {
            let x = match item {
                Item::GlyphRun { x, .. }
                | Item::Rule { x, .. }
                | Item::Image { x, .. }
                | Item::Circle { x, .. }
                | Item::Rotated { x, .. }
                | Item::Anchor { x, .. } => *x,
                Item::Line { x1, .. } | Item::LinkBox { x1, .. } => *x1,
                Item::TextBreak { .. } => continue,
            };
            let mut shift = 0.0;
            for (x0, d) in &deltas {
                if x >= *x0 - 1e-9 {
                    shift = *d;
                } else {
                    break;
                }
            }
            if shift == 0.0 {
                continue;
            }
            match item {
                Item::GlyphRun { x, .. }
                | Item::Rule { x, .. }
                | Item::Image { x, .. }
                | Item::Circle { x, .. }
                | Item::Rotated { x, .. }
                | Item::Anchor { x, .. } => *x += shift,
                Item::Line { x1, x2, .. } | Item::LinkBox { x1, x2, .. } => {
                    *x1 += shift;
                    *x2 += shift;
                }
                Item::TextBreak { .. } => {}
            }
        }
        hb.width += total;
    }

    /// Whether a box's width may participate in pdfTeX-style font
    /// expansion.  Only runs from non-math, non-monospace text faces are
    /// expandable; math lists, rules and images keep their natural width.
    fn box_expandable(&self, hb: &HB) -> bool {
        if hb.width <= 0.0 {
            return false;
        }
        let mut any = false;
        for item in &hb.items {
            match item {
                Item::GlyphRun { font, glyphs, .. } => {
                    if glyphs.is_empty() {
                        continue;
                    }
                    let face = self.fonts.font(*font);
                    if face.math.is_some() || face.monospace {
                        return false;
                    }
                    any = true;
                }
                Item::Anchor { .. } => {}
                _ => return false,
            }
        }
        any
    }

    fn build_line(
        &self,
        nodes: &[Node],
        start: usize,
        end: usize,
        cfg: &ParagraphConfig,
        is_last: bool,
        first_chunk: bool,
    ) -> Line {
        // Discardable items at the start of a continuation line (the glue
        // that follows a penalty break, or a leading penalty) are not part
        // of the line TeX ships.
        let mut content_start = start;
        if start > 0 {
            while content_start < end
                && matches!(
                    nodes[content_start],
                    Node::Glue { .. } | Node::Penalty { .. }
                )
            {
                content_start += 1;
            }
        }
        // Join non-breaking discretionaries before measuring the line, the
        // way TeX re-forms ligatures across the two halves of a word.
        let mut effective: Vec<Node> = nodes[content_start..end].to_vec();
        let mut merge_at = 0usize;
        while merge_at + 2 < effective.len() {
            let can_merge = matches!(&effective[merge_at], Node::Box(_))
                && matches!(
                    &effective[merge_at + 1],
                    Node::Penalty {
                        flagged: true,
                        hyphen: Some(_),
                        ..
                    }
                )
                && matches!(&effective[merge_at + 2], Node::Box(_));
            if can_merge {
                let merged = {
                    let Node::Box(left) = &effective[merge_at] else {
                        unreachable!()
                    };
                    let Node::Box(right) = &effective[merge_at + 2] else {
                        unreachable!()
                    };
                    self.merge_hyphen_boxes(left, right)
                };
                if let Some(merged) = merged {
                    effective[merge_at] = Node::Box(merged);
                    effective.remove(merge_at + 1);
                    effective.remove(merge_at + 1);
                    continue;
                }
            }
            merge_at += 1;
        }
        let mut natural = 0.0;
        let mut stretch = 0.0;
        let mut shrink = 0.0;
        let sp = |v: f64| (v * 65536.0).round() / 65536.0;
        let mut hyphen: Option<HBox> = None;
        let mut hyphenated = false;
        for node in &effective {
            match node {
                Node::Box(b) => {
                    natural += sp(b.hb.width);
                    for (_, st, sh) in &b.hb.glue_slots {
                        stretch += sp(*st);
                        shrink += sp(*sh);
                    }
                }
                Node::Glue {
                    width,
                    stretch: s,
                    shrink: h,
                } => {
                    natural += sp(*width);
                    stretch += sp(*s);
                    shrink += sp(*h);
                }
                Node::Penalty { kern, .. } => natural += sp(*kern),
                Node::ForcedBreak => {}
                Node::Anchor(_) => {}
            }
        }
        if let Some(Node::Penalty {
            flagged: true,
            hyphen: Some(h),
            ..
        }) = nodes.get(end)
        {
            hyphenated = true;
            hyphen = Some(h.clone());
        }
        if let Some(h) = &hyphen {
            natural += sp(h.hb.width);
        }
        let first_line = start == 0 && first_chunk;
        let target_with_indent = cfg.width - if first_line { cfg.indent } else { cfg.hang };
        // A centered line that starts with glue (e.g. \hspace before an
        // oversized image) breaks at that glue in TeX: the leading glue and
        // the paragraph indent are discarded and the remaining material is
        // centered.  Without this, figures with `\centering\hspace...`
        // would keep the offset and drift right.
        let mut dropped_leading_glue = false;
        if first_line && cfg.align == Align::Center {
            let mut lead_w = 0.0;
            let mut lead_s = 0.0;
            let mut lead_h = 0.0;
            let mut lead_n = 0usize;
            for node in &effective {
                match node {
                    Node::Glue {
                        width,
                        stretch: s,
                        shrink: h,
                    } => {
                        lead_w += sp(*width);
                        lead_s += sp(*s);
                        lead_h += sp(*h);
                        lead_n += 1;
                    }
                    Node::Penalty { .. } | Node::Anchor(_) => {}
                    Node::Box(_) | Node::ForcedBreak => break,
                }
            }
            if lead_n > 0 && natural > target_with_indent + shrink + 0.01 {
                effective.drain(..lead_n);
                natural -= lead_w;
                stretch -= lead_s;
                shrink -= lead_h;
                dropped_leading_glue = true;
            }
        }
        let target = cfg.width
            - if first_line && !dropped_leading_glue {
                cfg.indent
            } else if !first_line {
                cfg.hang
            } else {
                0.0
            };
        let justify = cfg.align == Align::Justify && !is_last && hyphen.is_none()
            || cfg.align == Align::Justify && !is_last;
        // pdfTeX/microtype: choose a per-mille glyph expansion that closes
        // the justified line's gap.  The PDF writer applies it as a
        // horizontal text-matrix scale while keeping the base page origins,
        // so line breaking and glyph positions stay unchanged.
        let mut g_text = 0.0;
        for node in &effective {
            if let Node::Box(b) = node
                && self.box_expandable(&b.hb)
            {
                g_text += sp(b.hb.width);
            }
        }
        if let Some(h) = &hyphen
            && self.box_expandable(&h.hb)
        {
            g_text += sp(h.hb.width);
        }
        let font_scale = if cfg.font_expansion > 0.0 && justify && !is_last && g_text > 0.0 {
            // pdfTeX expands the glyphs by the fraction of the line's
            // excess that the text itself can absorb, up to its 2% limit.
            // The expansion is quantised in 0.05% steps.
            let needed = (target - natural) / g_text;
            let limit = cfg.font_expansion.min(0.02);
            let e = (needed.clamp(-limit, limit) * 1000.0).round() / 1000.0;
            if e.abs() > 1e-9 { e } else { 0.0 }
        } else {
            0.0
        };
        // TeX computes justified glue from integer scaled points and rounds
        // every glue item separately.  Doing the same avoids sub-sp drift in
        // the PDF's TJ corrections.
        let natural_sp = (natural * 65536.0).round() as i64;
        let stretch_sp = (stretch * 65536.0).round() as i64;
        let shrink_sp = (shrink * 65536.0).round() as i64;
        let target_sp = (target * 65536.0).round() as i64;
        // The last line carries \parfillskip, so it needs no stretch, but an
        // overfull last line still uses all available shrink (glue set -1)
        // and warns; TeX ships it rather than re-breaking.
        let last_shrinks = is_last && natural_sp > target_sp && shrink_sp > 0;
        // A ragged line normally gets its slack from \rightskip's infinite
        // stretch, but when the chosen words are slightly too wide TeX
        // compresses the interword glue to fit the measure.
        let ragged_shrinks =
            cfg.ragged_right && !is_last && natural_sp > target_sp && shrink_sp > 0;
        let ratio = if justify && !is_last {
            if natural_sp < target_sp {
                if stretch > 1.0e8 || stretch_sp == 0 {
                    0.0
                } else {
                    (target_sp - natural_sp) as f64 / stretch_sp as f64
                }
            } else if shrink_sp > 0 {
                (target_sp - natural_sp) as f64 / shrink_sp as f64
            } else {
                0.0
            }
        } else if last_shrinks || ragged_shrinks {
            ((target_sp - natural_sp) as f64 / shrink_sp as f64).max(-1.0)
        } else {
            0.0
        };
        // After font expansion the remaining excess goes through the glue.
        let mut ratio = ratio;
        if font_scale != 0.0 {
            let residual = target - natural - font_scale * g_text;
            if residual > 0.0 {
                let st = (stretch * 65536.0).round();
                if st > 0.0 {
                    ratio = residual * 65536.0 / st;
                }
            } else {
                let sh = (shrink * 65536.0).round();
                if sh > 0.0 {
                    ratio = (residual * 65536.0 / sh).max(-1.0);
                }
            }
        }
        let apply_glue =
            ((justify && !is_last) || last_shrinks || ragged_shrinks) && font_scale == 0.0;
        let offset_sp = if cfg.align == Align::Center {
            ((target_sp - natural_sp).max(0) + 1) / 2
        } else if cfg.align == Align::Right {
            (target_sp - natural_sp).max(0)
        } else {
            0
        };
        let mut x_sp = if first_line {
            (cfg.indent * 65536.0).round() as i64
        } else {
            (cfg.hang * 65536.0).round() as i64
        } + offset_sp;
        let mut x = x_sp as f64 / 65536.0;
        let mut hb = HB::new();
        let mut footnotes = Vec::new();
        for node in &effective {
            match node {
                Node::Box(b) => {
                    let mut copy = b.hb.clone();
                    if apply_glue && !copy.glue_slots.is_empty() {
                        Self::glue_set_math(&mut copy, ratio);
                    }
                    if font_scale != 0.0 && self.box_expandable(&copy) {
                        let scale = 1.0 + font_scale;
                        for item in &mut copy.items {
                            if let Item::GlyphRun {
                                x: rx,
                                glyphs,
                                hscale,
                                ..
                            } = item
                            {
                                *rx *= scale;
                                for g in glyphs {
                                    g.x *= scale;
                                    g.advance *= scale;
                                }
                                *hscale = scale;
                            }
                        }
                        copy.width *= scale;
                    }
                    copy.shift(x, 0.0);
                    hb.items.extend(copy.items);
                    hb.width = hb.width.max(x + copy.width);
                    hb.height = hb.height.max(copy.height);
                    hb.depth = hb.depth.max(copy.depth);
                    footnotes.extend(b.footnotes.iter().copied());
                    x_sp += (copy.width * 65536.0).round() as i64;
                    x = x_sp as f64 / 65536.0;
                }
                Node::Glue {
                    width,
                    stretch: s,
                    shrink: h,
                } => {
                    let mut w_sp = (*width * 65536.0).round() as i64;
                    if apply_glue {
                        if ratio >= 0.0 {
                            w_sp += (ratio * (*s * 65536.0).round()).round() as i64;
                        } else {
                            w_sp += (ratio * (*h * 65536.0).round()).round() as i64;
                        }
                    }
                    x_sp += w_sp;
                    x = x_sp as f64 / 65536.0;
                }
                Node::Penalty { kern, .. } => {
                    x_sp += (*kern * 65536.0).round() as i64;
                    x = x_sp as f64 / 65536.0;
                }
                Node::ForcedBreak => {}
                Node::Anchor(key) => {
                    hb.items.push(Item::Anchor {
                        x,
                        y: 0.0,
                        key: key.clone(),
                    });
                }
            }
        }
        if let Some(h) = hyphen {
            // Place the hyphen at the end of the last glyph's advance.  The
            // box width can include a rounding unit that TeX does not carry
            // into the pre-break hyphen position.
            let mut hyphen_x = x;
            for item in hb.items.iter().rev() {
                if let Item::GlyphRun { x: rx, glyphs, .. } = item {
                    if let Some(g) = glyphs.last() {
                        hyphen_x = rx + g.x + g.advance;
                    }
                    break;
                }
            }
            let mut copy = h.hb;
            copy.shift(hyphen_x, 0.0);
            hb.items.extend(copy.items);
            hb.width = hb.width.max(hyphen_x + copy.width);
            hb.height = hb.height.max(copy.height);
            hb.depth = hb.depth.max(copy.depth);
        }
        let line_width = hb.width;
        let line_height = hb.height;
        let line_depth = hb.depth;
        let hash = hash_hb(&hb);
        // TeX's interline glue follows the font current at the end of the
        // line.  A run at a different size (an asterisk, a superscript) does
        // not shrink the leading when the line's main font is the paragraph
        // font, so use the largest run rather than the final one.
        let last_size = hb
            .items
            .iter()
            .filter_map(|item| match item {
                Item::GlyphRun { size, .. } => Some(*size),
                _ => None,
            })
            .fold(cfg.base_size, f64::max);
        let leading = if (last_size - cfg.base_size).abs() < 0.05 {
            cfg.baselineskip
        } else {
            latex_leading(last_size, cfg.base_size)
        };
        Line {
            hb,
            natural_width: natural,
            width: line_width,
            height: line_height,
            depth: line_depth,
            badness: if justify && !is_last {
                100.0 * ratio.abs().powi(3)
            } else {
                0.0
            },
            hyphenated,
            baseline_advance: 0.0,
            leading,
            footnotes,
            hash,
        }
    }

    fn stack_lines(&self, lines: &mut [Line], cfg: &ParagraphConfig) {
        let mut prev_depth = 0.0;
        for (i, line) in lines.iter_mut().enumerate() {
            if i == 0 {
                line.baseline_advance = 0.0;
            } else {
                let leading = line.leading.max(cfg.baselineskip * 0.5);
                let mut advance = leading;
                if prev_depth + line.height > leading - cfg.lineskiplimit {
                    advance = prev_depth + line.height + cfg.lineskip;
                }
                line.baseline_advance = advance;
                if std::env::var("LRS_DEBUG_LINES").is_ok() && (leading - 12.0).abs() > 0.0001 {
                    eprintln!(
                        "line adv={advance:?} leading={leading:?} h={:?} d={:?}",
                        line.height, line.depth
                    );
                }
            }
            prev_depth = line.depth;
        }
    }
}

/// LaTeX's trig table rounds to four decimal places (trig.sty).
fn tex_trig(angle: f64) -> (f64, f64) {
    let t = angle.to_radians();
    (
        (t.sin() * 10_000.0).round() / 10_000.0,
        (t.cos() * 10_000.0).round() / 10_000.0,
    )
}

/// Multiply a TeX dimension by a decimal factor the way `scan_dimen` does:
/// the factor becomes a 16.16 fixed point fraction and the product truncates.
fn tex_scale(dimen: Pt, factor: f64) -> Pt {
    let v = (dimen * 65536.0).round() as i64;
    let f = (factor * 65536.0).round() as i64;
    if v == 0 || f == 0 {
        return 0.0;
    }
    let negative = (v < 0) ^ (f < 0);
    let magnitude = (v.unsigned_abs() * f.unsigned_abs()) / 65536;
    let out = if negative {
        -(magnitude as i64)
    } else {
        magnitude as i64
    };
    out as f64 / 65536.0
}

fn is_legal_break(nodes: &[Node], bp: usize) -> bool {
    match nodes.get(bp) {
        None => true,
        Some(Node::Glue { .. }) => matches!(
            bp.checked_sub(1).and_then(|i| nodes.get(i)),
            Some(Node::Box(_)) | Some(Node::ForcedBreak) | Some(Node::Anchor(_))
        ),
        Some(Node::Penalty { value, .. }) => *value < 10000,
        Some(Node::ForcedBreak) => true,
        Some(Node::Box(_)) | Some(Node::Anchor(_)) => false,
    }
}

fn greedy_breaks(nodes: &[Node], cfg: &ParagraphConfig) -> Vec<(usize, usize)> {
    // TeX's emergency pass keeps a feasible line whenever one exists and
    // otherwise ships the remainder as one overfull line (with a warning),
    // rather than breaking at an arbitrary later point.
    let n = nodes.len();
    let mut pw = vec![0.0; n + 1];
    let mut ps = vec![0.0; n + 1];
    let mut ph = vec![0.0; n + 1];
    for (i, node) in nodes.iter().enumerate() {
        let (w, st, sh) = match node {
            Node::Box(b) => (b.hb.width, 0.0, 0.0),
            Node::Glue {
                width,
                stretch,
                shrink,
            } => (*width, *stretch, *shrink),
            _ => (0.0, 0.0, 0.0),
        };
        pw[i + 1] = pw[i] + w;
        ps[i + 1] = ps[i] + st;
        ph[i + 1] = ph[i] + sh;
    }
    let mut out = Vec::new();
    let mut start = 0usize;
    let mut first = true;
    while start < n {
        let target = cfg.width - if first { cfg.indent } else { 0.0 };
        let mut chosen = None;
        for bp in start..=n {
            if bp <= start {
                continue;
            }
            if !is_legal_break(nodes, bp) {
                continue;
            }
            if matches!(nodes.get(bp), Some(Node::ForcedBreak)) {
                chosen = Some(bp);
                break;
            }
            let natural = pw[bp] - pw[start];
            let stretch = ps[bp] - ps[start];
            let shrink = ph[bp] - ph[start];
            let feasible = if natural <= target {
                stretch > 0.0 && (target - natural) / stretch <= 1.0
            } else {
                natural <= target + shrink + 0.01
            };
            if feasible {
                chosen = Some(bp);
            }
        }
        match chosen {
            Some(bp) => {
                out.push((start, bp));
                start = bp + 1;
                first = false;
            }
            None => {
                out.push((start, n));
                break;
            }
        }
    }
    out.retain(|(a, b)| b > a);
    out
}

#[derive(Default)]
struct WordBuilder {
    fragments: Vec<(String, TextStyle)>,
    text: String,
}

impl WordBuilder {
    fn push_char(&mut self, c: char, style: TextStyle) {
        self.text.push(c);
        if let Some((s, st)) = self.fragments.last_mut() {
            if *st == style {
                s.push(c);
                return;
            }
        }
        self.fragments.push((c.to_string(), style));
    }
    fn last_style(&self) -> Option<TextStyle> {
        self.fragments.last().map(|f| f.1)
    }
    fn last_char(&self) -> Option<char> {
        self.text.chars().last()
    }
}

/// TeX's default character space factors (LaTeX's \nonfrenchspacing).
/// TeX's script size for a text superscript/subscript at `size`.
fn script_size_for(size: Pt) -> Pt {
    if size >= 16.0 {
        12.0
    } else if size >= 13.0 {
        10.0
    } else if size >= 10.4 {
        8.0
    } else if size >= 8.5 {
        7.0
    } else if size >= 7.0 {
        6.0
    } else {
        5.0
    }
}

/// TeX's adjust_space_factor (tex.web): values below 1000 may not jump
/// above 1000.
fn adjust_space_factor(current: u32, next: u32) -> u32 {
    if next == 1000 {
        1000
    } else if next < 1000 {
        if next > 0 { next } else { current }
    } else if current < 1000 {
        1000
    } else {
        next
    }
}

fn sfcode(c: char, frenchspacing: bool) -> Option<u32> {
    Some(match c {
        'A'..='Z' => 999,
        'a'..='z' | '0'..='9' => 1000,
        ')' | '\'' | ']' => return None,
        '.' | '!' | '?' => {
            if frenchspacing {
                1000
            } else {
                3000
            }
        }
        ':' => {
            if frenchspacing {
                1000
            } else {
                2000
            }
        }
        ';' => {
            if frenchspacing {
                1000
            } else {
                1500
            }
        }
        ',' => {
            if frenchspacing {
                1000
            } else {
                1250
            }
        }
        _ => 1000,
    })
}

/// LaTeX's size-declaration leading table for the standard classes.
pub(crate) fn latex_leading(size: Pt, _base: Pt) -> Pt {
    let table = [
        (5.0, 6.0),
        (6.0, 7.0),
        (7.0, 8.0),
        (8.0, 9.5),
        (9.0, 11.0),
        (10.0, 12.0),
        (10.95, 13.6),
        (12.0, 14.5),
        (14.4, 18.0),
        (17.28, 22.0),
        (20.74, 25.0),
        (24.88, 30.0),
    ];
    for (s, l) in table {
        if (size - s).abs() < 0.15 {
            return l;
        }
    }
    size * 1.2
}

pub(crate) fn resolve_length(
    len: &lrs_tex::Length,
    base: Pt,
    width: Pt,
    text_width: Pt,
    text_height: Pt,
) -> Pt {
    match len {
        lrs_tex::Length::Pt(v) => *v,
        lrs_tex::Length::Em(v) => *v * base,
        lrs_tex::Length::Ex(v) => *v * base * 0.43,
        lrs_tex::Length::Named(name) => match &**name {
            // 	extwidth is the page text block even inside a column;
            // \linewidth/\columnwidth/\hsize track the current measure.
            "textwidth" => text_width,
            "linewidth" | "columnwidth" | "hsize" => width,
            "textheight" => text_height,
            "parindent" => 15.0,
            "baselineskip" => base * 1.2,
            _ => 0.0,
        },
        lrs_tex::Length::Factor(v, name) => {
            v * match &**name {
                "textwidth" => text_width,
                "linewidth" | "columnwidth" => width,
                "textheight" => text_height,
                "parindent" => 15.0,
                _ => 0.0,
            }
        }
    }
}

fn footnote_number(idx: usize, _inlines: &[Inline]) -> usize {
    idx + 1
}

fn hash_hb(hb: &HB) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    hb.width.to_bits().hash(&mut h);
    hb.height.to_bits().hash(&mut h);
    hb.depth.to_bits().hash(&mut h);
    hb.items.len().hash(&mut h);
    for item in &hb.items {
        match item {
            Item::GlyphRun {
                font,
                size,
                x,
                y,
                color,
                link,
                glyphs,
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
                for item in items {
                    let sub = HB::from_items(0.0, 0.0, 0.0, vec![item.clone()]);
                    hash_hb(&sub).hash(&mut h);
                }
            }
            Item::Anchor { x, y, key } => {
                2u8.hash(&mut h);
                x.to_bits().hash(&mut h);
                y.to_bits().hash(&mut h);
                key.hash(&mut h);
            }
            Item::TextBreak { tint, restore } => {
                8u8.hash(&mut h);
                tint.hash(&mut h);
                restore.hash(&mut h);
            }
            Item::LinkBox {
                x1,
                y1,
                x2,
                y2,
                url,
            } => {
                7u8.hash(&mut h);
                x1.to_bits().hash(&mut h);
                y1.to_bits().hash(&mut h);
                x2.to_bits().hash(&mut h);
                y2.to_bits().hash(&mut h);
                url.hash(&mut h);
            }
        }
    }
    h.finish()
}
