//! TeX-style mathematics layout.

use crate::display::{HB, Item, PositionedGlyph};
use crate::font::{FontBook, FontId, TextKey};
use crate::geom::Pt;
use crate::text::Family;
use lrs_tex::{
    AccentKind, AtomClass, ColumnAlign, Delimiter, FracStyle, Length, Limits, MathAlphabet,
    MathNode, MathSpace, MathStyle, MatrixKind, PhantomKind,
};

#[derive(Clone, Copy, Debug)]
pub struct MathEnv {
    pub size: Pt,
    pub style: MathStyle,
    pub display: bool,
}

#[derive(Clone, Debug)]
struct Atom {
    hb: HB,
    class: AtomClass,
    italic: Pt,
    /// True when the hlist starts with a single character node, as TeX's
    /// `is_char_node(new_hlist(q))` test in `make_scripts` and `make_op`.
    char_like: bool,
    /// A `\rm`/math text run contributes the italic correction of its final
    /// character even though the run itself is not a single character node.
    text_italic: bool,
    big: bool,
    limits: Limits,
}

impl Atom {
    fn new(hb: HB, class: AtomClass) -> Self {
        Self {
            hb,
            class,
            italic: 0.0,
            char_like: false,
            text_italic: false,
            big: false,
            limits: Limits::No,
        }
    }
}

struct CleanBox {
    width: Pt,
    height: Pt,
    depth: Pt,
    items: Vec<Item>,
}

impl CleanBox {
    fn shift(&mut self, dx: Pt, dy: Pt) {
        crate::display::shift_items(&mut self.items, dx, dy);
    }
}

struct CharBox {
    width: Pt,
    height: Pt,
    depth: Pt,
    items: Vec<Item>,
}

struct DelimBox {
    width: Pt,
    height: Pt,
    depth: Pt,
    raw_height: Pt,
    raw_depth: Pt,
    items: Vec<Item>,
}

pub struct MathLayouter<'a> {
    fonts: &'a FontBook,
    math_font: FontId,
    size: Pt,
    /// Point size of the surrounding text (the root of the script chain).
    root_size: Pt,
    style: MathStyle,
    cramped: bool,
    display: bool,
    alphabet: Option<MathAlphabet>,
    width: Pt,
    /// Nesting depth of packed subformulas; glues inside them are frozen.
    depth: u32,
    /// Spacing glues in the outermost math list, as `(x, stretch, shrink)`.
    root_slots: Vec<(Pt, Pt, Pt)>,
}

pub fn layout_expr(fonts: &FontBook, expr: &[MathNode], env: MathEnv) -> HB {
    let mut l = MathLayouter {
        fonts,
        math_font: fonts.math_font(),
        size: env.size,
        root_size: env.size,
        style: env.style,
        cramped: false,
        display: env.display,
        alphabet: None,
        width: 345.0,
        depth: 0,
        root_slots: Vec::new(),
    };
    let mut hb = l.layout_row(expr).hb;
    hb.glue_slots = l.root_slots;
    hb
}

pub fn layout_inline(fonts: &FontBook, expr: &[MathNode], size: Pt) -> HB {
    layout_expr(
        fonts,
        expr,
        MathEnv {
            size,
            style: MathStyle::Text,
            display: false,
        },
    )
}

impl<'a> MathLayouter<'a> {
    fn scaled(&self, units: f64) -> Pt {
        units * self.fonts.font(self.math_font).scale(self.size)
    }

    /// TeX `half(x)`: truncating integer division in scaled points.
    fn half(v: Pt) -> Pt {
        let sp = (v * 65536.0).round() as i64;
        (sp / 2) as f64 / 65536.0
    }

    /// A TeX dimension rounded to whole scaled points.
    fn sp_round(v: Pt) -> Pt {
        (v * 65536.0).round() / 65536.0
    }

    fn style_size(&self, style: MathStyle) -> Pt {
        // TeX selects dedicated script fonts: 7pt in a 10pt document and
        // 8/6pt in 11pt and 12pt documents.  A fixed 0.7 ratio gets 12pt
        // documents wrong (8.4 instead of 8).
        match style {
            MathStyle::Display | MathStyle::Text => self.root_size,
            MathStyle::Script => {
                if self.root_size >= 20.0 {
                    14.4
                } else if self.root_size >= 16.0 {
                    12.0
                } else if self.root_size >= 13.0 {
                    10.0
                } else if self.root_size >= 10.4 {
                    8.0
                } else if self.root_size >= 8.5 {
                    7.0
                } else {
                    6.0
                }
            }
            MathStyle::ScriptScript => {
                if self.root_size >= 20.0 {
                    10.0
                } else if self.root_size >= 16.0 {
                    8.0
                } else if self.root_size >= 13.0 {
                    7.0
                } else if self.root_size >= 10.4 {
                    6.0
                } else {
                    5.0
                }
            }
        }
    }

    fn is_script_style(&self) -> bool {
        matches!(self.style, MathStyle::Script | MathStyle::ScriptScript)
    }

    fn script_size(&self) -> f64 {
        self.style_size(MathStyle::Script)
    }

    fn script_script_size(&self) -> f64 {
        self.style_size(MathStyle::ScriptScript)
    }

    fn mathsy_at(&self, size: f64, number: usize) -> f64 {
        self.fonts.mathsy_param(size, number)
    }

    fn mathex_at(&self, size: f64, number: usize) -> f64 {
        self.fonts.mathex_param(size, number)
    }

    fn theta(&self, size: f64) -> f64 {
        self.mathex_at(size, 8)
    }

    fn axis(&self, size: f64) -> f64 {
        self.mathsy_at(size, 22)
    }

    fn sup_style(&self) -> (MathStyle, bool) {
        match self.style {
            MathStyle::Display | MathStyle::Text => (MathStyle::Script, self.cramped),
            MathStyle::Script => (MathStyle::ScriptScript, self.cramped),
            MathStyle::ScriptScript => (MathStyle::ScriptScript, self.cramped),
        }
    }

    fn sub_style(&self) -> (MathStyle, bool) {
        match self.style {
            MathStyle::Display | MathStyle::Text => (MathStyle::Script, true),
            MathStyle::Script | MathStyle::ScriptScript => (MathStyle::ScriptScript, true),
        }
    }

    fn layout_in(&mut self, node: &MathNode, (style, cramped): (MathStyle, bool)) -> Atom {
        let old_style = self.style;
        let old_size = self.size;
        let old_cramped = self.cramped;
        self.style = style;
        self.size = self.style_size(style);
        self.cramped = cramped;
        self.depth += 1;
        let atom = self.layout_atom(node);
        self.depth -= 1;
        self.style = old_style;
        self.size = old_size;
        self.cramped = old_cramped;
        atom
    }

    fn clean_box(&self, atom: Atom) -> CleanBox {
        CleanBox {
            width: atom.hb.width + if atom.char_like { atom.italic } else { 0.0 },
            height: atom.hb.height,
            depth: atom.hb.depth,
            items: atom.hb.items,
        }
    }

    fn layout_row(&mut self, nodes: &[MathNode]) -> Atom {
        let mut result = HB::new();
        let mut prev: Option<AtomClass> = None;
        struct Pending {
            font: FontId,
            code: u8,
            italic: f64,
            italic_added: bool,
            text_font: bool,
            class: AtomClass,
        }
        let mut pending: Option<Pending> = None;
        let mut i = 0;
        while i < nodes.len() {
            let node = &nodes[i];
            if let MathNode::Space(space) = node {
                result.width += self.space_width(*space);
                pending = None;
                i += 1;
                continue;
            }
            let lookahead = nodes[i + 1..]
                .iter()
                .find(|n| !matches!(n, MathNode::Space(_)))
                .map(class_of);
            let mut atom = self.layout_atom(node);
            let mut class = atom.class;
            if class == AtomClass::Bin
                && (prev.is_none()
                    || matches!(
                        prev,
                        Some(AtomClass::Bin)
                            | Some(AtomClass::Op)
                            | Some(AtomClass::Rel)
                            | Some(AtomClass::Open)
                            | Some(AtomClass::Punct)
                    ))
            {
                class = AtomClass::Ord;
            }
            if class == AtomClass::Bin
                && matches!(
                    lookahead,
                    Some(AtomClass::Rel) | Some(AtomClass::Close) | Some(AtomClass::Punct)
                )
            {
                class = AtomClass::Ord;
            }
            // TeX's make_ord: a ligature/kern program may connect two
            // adjacent math characters of the same family.
            let ident = if atom.char_like {
                self.atom_font_code(&atom)
            } else if matches!(node, MathNode::Op { .. } | MathNode::Text(_)) {
                self.atom_last_font_code(&atom)
            } else {
                None
            };
            if let (Some(p), Some((cf, cc))) = (&pending, ident) {
                let eligible = |c: AtomClass| !matches!(c, AtomClass::Inner | AtomClass::Fence);
                if p.font == cf && eligible(p.class) && eligible(class) {
                    if let Some(tfm) = self.fonts.tfm_for_font(cf, self.size) {
                        let z = (self.size * 65536.0).round() as i64;
                        let kern = tfm.kern_scaled(p.code, cc, z) as f64 / 65536.0;
                        if p.italic_added && p.text_font {
                            result.width -= p.italic;
                        }
                        result.width += kern;
                    }
                }
            }
            pending = None;
            if let Some(p) = prev {
                let digit = spacing(p.spacing_class(), class.spacing_class());
                let mu = match digit {
                    0 => 0.0,
                    1 if !self.is_script_style() => 3.0,
                    2 => 3.0,
                    3 if !self.is_script_style() => 4.0,
                    4 if !self.is_script_style() => 5.0,
                    _ => 0.0,
                };
                if mu != 0.0 {
                    let quad = self.fonts.mathsy_param(self.size, 6);
                    let quad_sp = (quad * 65536.0).round() as i64;
                    let mu_sp = quad_sp / 18;
                    if self.depth == 0 {
                        // \medmuskip = 4mu plus 2mu minus 4mu;
                        // \thickmuskip = 5mu plus 5mu.
                        let (stretch_mu, shrink_mu) = match digit {
                            3 => (2, 4),
                            4 => (5, 0),
                            _ => (0, 0),
                        };
                        if stretch_mu != 0 || shrink_mu != 0 {
                            self.root_slots.push((
                                result.width,
                                (mu_sp * stretch_mu) as f64 / 65536.0,
                                (mu_sp * shrink_mu) as f64 / 65536.0,
                            ));
                        }
                    }
                    result.width += (mu_sp * mu as i64) as f64 / 65536.0;
                }
            }
            let x = result.width;
            let italic_added = (atom.char_like || atom.text_italic) && atom.italic != 0.0;
            atom.hb.shift(x, 0.0);
            result.width += atom.hb.width
                + if atom.char_like || atom.text_italic {
                    atom.italic
                } else {
                    0.0
                };
            result.height = result.height.max(atom.hb.height);
            result.depth = result.depth.max(atom.hb.depth);
            result.items.extend(atom.hb.items);
            if let Some((font, code)) = ident {
                let text_font = self
                    .fonts
                    .tfm_for_font(font, self.size)
                    .map(|t| t.space != 0.0)
                    .unwrap_or(false);
                pending = Some(Pending {
                    font,
                    code,
                    italic: atom.italic,
                    italic_added,
                    text_font,
                    class: if atom.char_like {
                        class
                    } else {
                        AtomClass::Ord
                    },
                });
            }
            prev = Some(class);
            i += 1;
        }
        Atom {
            hb: result,
            class: if nodes.len() == 1 {
                class_of(&nodes[0])
            } else {
                AtomClass::Ord
            },
            italic: 0.0,
            char_like: false,
            text_italic: false,
            big: false,
            limits: Limits::No,
        }
    }

    fn layout_atom(&mut self, node: &MathNode) -> Atom {
        match node {
            MathNode::Symbol(sym) => {
                let alphabet = self.alphabet.unwrap_or(sym.alphabet);
                let ch = lrs_tex::symbols::math_alphabet_char(sym.ch, alphabet);
                let unicode = if matches!(alphabet, MathAlphabet::DoubleStruck) {
                    Some(ch)
                } else {
                    Some(sym.ch)
                };
                self.symbol_atom(ch, sym.class, unicode)
            }
            MathNode::Text(text) => {
                let hb = self.text_plain_hb(text, self.size);
                let mut atom = Atom::new(hb, AtomClass::Ord);
                // TeX's math list is per-character; a trailing \rm letter
                // contributes its italic correction before the next atom.
                if let Some(Item::GlyphRun { font, glyphs, .. }) = atom.hb.items.last()
                    && let Some(g) = glyphs.last()
                {
                    atom.italic = self.fonts.glyph_italic(*font, g.gid, self.size);
                    atom.text_italic = atom.italic != 0.0;
                }
                atom
            }
            MathNode::TextStyled {
                text,
                family,
                bold,
                smallcaps,
            } => {
                let hb = self.text_styled_hb(text, *family, *bold, *smallcaps, self.size);
                Atom::new(hb, AtomClass::Ord)
            }
            MathNode::Row(nodes) => {
                self.depth += 1;
                let atom = self.layout_row(nodes);
                self.depth -= 1;
                atom
            }
            MathNode::Class { class, body } => {
                let mut atom = self.layout_atom(body);
                atom.class = *class;
                atom
            }
            MathNode::Frac {
                num,
                den,
                bar,
                style,
            } => {
                let atom = self.frac(num, den, *bar, *style);
                atom
            }
            MathNode::Sqrt { index, body } => self.sqrt(index.as_deref(), body),
            MathNode::Script {
                base,
                sup,
                sub,
                primes: _,
            } => self.script(base, sup.as_deref(), sub.as_deref()),
            MathNode::Delim { left, right, body } => self.delimited(left, right, body),
            MathNode::ScaledDelim { delim, size } => {
                let target = self.size * (*size as f64 + 0.2);
                let hb = self.delim_hb(delim, target);
                Atom::new(hb, AtomClass::Ord)
            }
            MathNode::BigOp { ch, limits } => self.big_op(*ch, *limits),
            MathNode::Op {
                text,
                limits,
                class,
            } => {
                let mut hb = self.text_hb(text, self.size);
                // A math-mode operator name is a list of math characters, so
                // its last glyph contributes an italic correction.
                let mut atom = Atom::new(hb.clone(), *class);
                if let Some((font, code)) = self.atom_last_font_code(&atom) {
                    if let Some((_, _, _, italic)) = self.fonts.tfm_metrics(font, self.size, code) {
                        if let Some(Item::GlyphRun { .. }) = hb.items.last() {
                            hb.width += italic;
                        }
                        atom = Atom::new(hb, *class);
                    }
                }
                atom.limits = *limits;
                atom.big = matches!(limits, Limits::Yes) || matches!(limits, Limits::Auto);
                atom
            }
            MathNode::Accent { kind, body } => self.accent(*kind, body),
            MathNode::UnderOver {
                kind,
                body,
                under,
                over,
            } => {
                let base = self.layout_atom(body);
                let mut result = base.hb;
                let gap = self.scaled(80.0);
                let mut height = result.height;
                let mut depth = result.depth;
                if let Some(over) = over {
                    let mut o = self.layout_atom(over);
                    let y = result.height + gap + o.hb.depth;
                    o.hb.shift((result.width - o.hb.width) / 2.0, y);
                    height = height.max(y + o.hb.height);
                    result.items.extend(o.hb.items);
                }
                if let Some(under) = under {
                    let mut u = self.layout_atom(under);
                    let y = -(result.depth + gap + u.hb.height);
                    u.hb.shift((result.width - u.hb.width) / 2.0, y);
                    depth = depth.max(-y + u.hb.depth);
                    result.items.extend(u.hb.items);
                }
                if matches!(kind, AccentKind::Overline) && over.is_none() {
                    let y = result.height + gap;
                    result.items.push(Item::Rule {
                        x: 0.0,
                        y,
                        width: result.width,
                        height: self.scaled(50.0),
                        color: 0,
                    });
                    height = height.max(y + self.scaled(50.0));
                }
                if matches!(kind, AccentKind::Underline) && under.is_none() {
                    let y = -result.depth - gap;
                    result.items.push(Item::Rule {
                        x: 0.0,
                        y,
                        width: result.width,
                        height: self.scaled(50.0),
                        color: 0,
                    });
                    depth = depth.max(-y + self.scaled(50.0));
                }
                result.height = height;
                result.depth = depth;
                Atom::new(result, AtomClass::Inner)
            }
            MathNode::Matrix {
                kind,
                rows,
                cols,
                row_skips,
            } => self.matrix(*kind, rows, cols, row_skips),
            MathNode::Style { style, body } => {
                let old_style = self.style;
                let old_size = self.size;
                let __new_size = self.style_size(*style);
                self.style = *style;
                self.size = __new_size;
                let atom = self.layout_atom(body);
                self.style = old_style;
                self.size = old_size;
                atom
            }
            MathNode::Styled { alphabet, body } => {
                let old = self.alphabet;
                self.alphabet = Some(*alphabet);
                let atom = self.layout_atom(body);
                self.alphabet = old;
                atom
            }
            MathNode::Space(space) => {
                let w = self.space_width(*space);
                let hb = HB::from_items(w, 0.0, 0.0, Vec::new());
                Atom::new(hb, AtomClass::Ord)
            }
            MathNode::Rule {
                width,
                height,
                depth,
            } => {
                let w = self.resolve(width);
                let h = self.resolve(height);
                let d = self.resolve(depth);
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
                Atom::new(hb, AtomClass::Ord)
            }
            MathNode::Phantom { kind, body } => {
                let mut atom = self.layout_atom(body);
                let mut hb = atom.hb;
                match kind {
                    PhantomKind::Full => hb.items.clear(),
                    PhantomKind::Horizontal => {
                        hb.items.clear();
                        hb.height = 0.0;
                        hb.depth = 0.0;
                    }
                    PhantomKind::Vertical => {
                        hb.width = 0.0;
                        hb.items.clear();
                    }
                }
                Atom::new(hb, AtomClass::Ord)
            }
            MathNode::Not(body) => {
                let atom = self.layout_atom(body);
                let mut width = atom.hb.width;
                let mut height = atom.hb.height;
                let mut depth = atom.hb.depth;
                let mut items = Vec::new();
                // TeX's \not overlays the negationslash glyph, which keeps
                // the combining solidus in the text layer.
                if let Some(font) = self.fonts.math_symbol_face(self.size) {
                    let slash = self.slot_atom(font, 54, AtomClass::Ord, Some('\u{338}'));
                    if !slash.hb.items.is_empty() {
                        // The combining solidus has zero advance; pdfTeX
                        // draws it at the base character's origin.
                        let mut s = slash.hb;
                        s.shift(0.0, 0.0);
                        height = height.max(s.height);
                        depth = depth.max(s.depth);
                        items.extend(s.items);
                    }
                }
                items.extend(atom.hb.items);
                let hb = HB::from_items(width, height, depth, items);
                Atom {
                    hb,
                    class: atom.class,
                    italic: 0.0,
                    char_like: false,
                    text_italic: false,
                    big: false,
                    limits: Limits::No,
                }
            }
            MathNode::Raise { dy, body } => {
                let mut atom = self.layout_atom(body);
                let dy = self.resolve(dy);
                atom.hb.shift(0.0, dy);
                if dy > 0.0 {
                    atom.hb.height += dy;
                } else {
                    atom.hb.depth -= dy;
                }
                atom
            }
            MathNode::Boxed(body) => {
                let mut atom = self.layout_atom(body);
                let pad = self.scaled(80.0);
                let mut hb = HB::new();
                let w = atom.hb.width + 2.0 * pad;
                let h = atom.hb.height + pad;
                let d = atom.hb.depth + pad;
                hb.items.push(Item::Rule {
                    x: 0.0,
                    y: -d,
                    width: w,
                    height: 0.4,
                    color: 0,
                });
                hb.items.push(Item::Rule {
                    x: 0.0,
                    y: h - 0.4,
                    width: w,
                    height: 0.4,
                    color: 0,
                });
                hb.items.push(Item::Rule {
                    x: 0.0,
                    y: -d,
                    width: 0.4,
                    height: h + d,
                    color: 0,
                });
                hb.items.push(Item::Rule {
                    x: w - 0.4,
                    y: -d,
                    width: 0.4,
                    height: h + d,
                    color: 0,
                });
                atom.hb.shift(pad, 0.0);
                hb.items.extend(atom.hb.items);
                hb.width = w;
                hb.height = h;
                hb.depth = d;
                Atom::new(hb, AtomClass::Ord)
            }
        }
    }

    fn not_equal_atom(&mut self, class: AtomClass) -> Atom {
        // LaTeX's \ne is \not=: an equals sign with a zero-width slash
        // overlaid at the same origin (lmsy negationslash has width 0).
        let text = self.fonts.math_text_font_sized(
            TextKey {
                family: Family::Serif,
                bold: false,
                italic: false,
            },
            self.size,
        );
        let Some(eq) = self.fonts.type1_slot(text, self.size, 61, Some('=')) else {
            return Atom::new(HB::new(), class);
        };
        let Some(slash) = self
            .fonts
            .math_symbol_face(self.size)
            .and_then(|f| self.fonts.type1_slot(f, self.size, 54, Some('\u{0338}')))
        else {
            return Atom::new(HB::new(), class);
        };
        let mut hb = HB::new();
        hb.width = eq.width;
        hb.height = eq.height.max(slash.height);
        hb.depth = eq.depth.max(slash.depth);
        hb.items.push(Item::GlyphRun {
            font: slash.font,
            size: self.size,
            x: 0.0,
            y: 0.0,
            glyphs: vec![PositionedGlyph {
                gid: slash.key,
                x: 0.0,
                y: 0.0,
                advance: 0.0,
            }],
            color: 0,
            link: None,
            hscale: 1.0,
        });
        hb.items.push(Item::GlyphRun {
            font: text,
            size: self.size,
            x: 0.0,
            y: 0.0,
            glyphs: vec![PositionedGlyph {
                gid: eq.key,
                x: 0.0,
                y: 0.0,
                advance: eq.width,
            }],
            color: 0,
            link: None,
            hscale: 1.0,
        });
        Atom::new(hb, class)
    }

    fn atom_font_code(&self, atom: &Atom) -> Option<(FontId, u8)> {
        let Some(Item::GlyphRun { font, glyphs, .. }) = atom.hb.items.first() else {
            return None;
        };
        let gid = glyphs.first()?.gid;
        let data = self.fonts.font(*font);
        let code = data.t1_codes.borrow().get(&gid).copied()?;
        Some((*font, code))
    }

    fn atom_last_font_code(&self, atom: &Atom) -> Option<(FontId, u8)> {
        for item in atom.hb.items.iter().rev() {
            if let Item::GlyphRun { font, glyphs, .. } = item {
                let gid = glyphs.last()?.gid;
                let data = self.fonts.font(*font);
                let code = data.t1_codes.borrow().get(&gid).copied()?;
                return Some((*font, code));
            }
        }
        None
    }

    fn slot_atom(
        &mut self,
        font: FontId,
        code: u8,
        class: AtomClass,
        fallback: Option<char>,
    ) -> Atom {
        let Some(slot) = self.fonts.type1_slot(font, self.size, code, fallback) else {
            return Atom::new(HB::new(), class);
        };
        let hb = HB::from_items(
            slot.width,
            slot.height,
            slot.depth,
            vec![Item::GlyphRun {
                font,
                size: self.size,
                x: 0.0,
                y: 0.0,
                glyphs: vec![PositionedGlyph {
                    gid: slot.key,
                    x: 0.0,
                    y: 0.0,
                    advance: slot.width,
                }],
                color: 0,
                link: None,
                hscale: 1.0,
            }],
        );
        Atom {
            hb,
            class,
            italic: slot.italic,
            char_like: true,
            text_italic: false,
            big: false,
            limits: Limits::No,
        }
    }

    /// TeX `make_op`: center a large operator on the math axis and, in
    /// display style, switch to the next larger variant in its font.
    fn big_op(&mut self, ch: char, limits: Limits) -> Atom {
        let mut atom = self.symbol_atom(ch, AtomClass::Op, Some(ch));
        if self.style == MathStyle::Display {
            if let Some((font, code)) = self.atom_font_code(&atom) {
                if let Some(next) = self.fonts.next_larger(font, code) {
                    atom = self.slot_atom(font, next, AtomClass::Op, Some(ch));
                }
            }
        }
        let axis = self.axis(self.size);
        let h = atom.hb.height;
        let d = atom.hb.depth;
        let dy = axis - Self::half(h - d);
        atom.hb.shift(0.0, dy);
        atom.hb.height = h + dy;
        atom.hb.depth = d - dy;
        atom.char_like = false;
        atom.big = true;
        atom.limits = limits;
        atom
    }

    fn symbol_atom(&mut self, ch: char, class: AtomClass, unicode: Option<char>) -> Atom {
        let simple = unicode.unwrap_or(ch);
        if simple == '\u{2260}' {
            return self.not_equal_atom(class);
        }
        let bold = matches!(self.alphabet, Some(MathAlphabet::Bold));
        let bold_italic = matches!(self.alphabet, Some(MathAlphabet::BoldItalic));
        if bold_italic && simple.is_alphabetic() {
            if let Some((font, run)) = self.fonts.math_bold_italic_run(simple, self.size) {
                return self.run_atom(font, run, class);
            }
        }
        if bold && simple.is_alphanumeric() {
            if let Some((font, run)) = self.fonts.math_bold_text_run(simple, self.size) {
                return self.run_atom(font, run, class);
            }
        }
        if matches!(self.alphabet, Some(MathAlphabet::Normal)) && simple.is_alphabetic() {
            let hb = self.text_hb(&simple.to_string(), self.size);
            let mut atom = Atom::new(hb, class);
            atom.char_like = true;
            // \rm letters are text-font characters but TeX still applies
            // their TFM italic correction in a math list.
            if let Some(Item::GlyphRun { font, glyphs, .. }) = atom.hb.items.last()
                && let Some(g) = glyphs.last()
            {
                atom.italic = self.fonts.glyph_italic(*font, g.gid, self.size);
            }
            return atom;
        }
        if let Some((font, run)) = self.fonts.math_char_run(simple, self.size) {
            if let Some(g) = run.glyphs.first() {
                let hb = HB::from_items(
                    run.width,
                    run.height,
                    run.depth,
                    vec![Item::GlyphRun {
                        font,
                        size: self.size,
                        x: 0.0,
                        y: 0.0,
                        glyphs: vec![PositionedGlyph {
                            gid: g.gid,
                            x: g.x_offset,
                            y: g.y_offset,
                            advance: g.advance,
                        }],
                        color: 0,
                        link: None,
                        hscale: 1.0,
                    }],
                );
                let italic = self.fonts.glyph_italic(font, g.gid, self.size);
                return Atom {
                    hb,
                    class,
                    italic,
                    char_like: true,
                    text_italic: false,
                    big: false,
                    limits: Limits::No,
                };
            }
        }
        let font = self.fonts.font(self.math_font);
        let Some(gid) = font.glyph_index(ch) else {
            // Try the un-styled codepoint as a fallback.
            if let Some(orig) = unicode {
                if let Some(gid) = font.glyph_index(orig) {
                    return self.glyph_atom(gid, class, self.size, Some(orig));
                }
            }
            return Atom::new(HB::new(), class);
        };
        self.glyph_atom(gid, class, self.size, unicode.or(Some(ch)))
    }

    fn run_atom(
        &mut self,
        font: FontId,
        run: std::rc::Rc<crate::font::ShapedRun>,
        class: AtomClass,
    ) -> Atom {
        let Some(g) = run.glyphs.first() else {
            return Atom::new(HB::new(), class);
        };
        let hb = HB::from_items(
            run.width,
            run.height,
            run.depth,
            vec![Item::GlyphRun {
                font,
                size: self.size,
                x: 0.0,
                y: 0.0,
                glyphs: vec![PositionedGlyph {
                    gid: g.gid,
                    x: g.x_offset,
                    y: g.y_offset,
                    advance: g.advance,
                }],
                color: 0,
                link: None,
                hscale: 1.0,
            }],
        );
        let italic = self.fonts.glyph_italic(font, g.gid, self.size);
        Atom {
            hb,
            class,
            italic,
            char_like: true,
            text_italic: false,
            big: false,
            limits: Limits::No,
        }
    }

    fn glyph_atom(&mut self, gid: u16, class: AtomClass, size: Pt, unicode: Option<char>) -> Atom {
        let font = self.fonts.font(self.math_font);
        let m = font.metrics(gid, size);
        if let Some(ch) = unicode {
            self.fonts
                .record_unicode(self.math_font, gid, &ch.to_string());
        }
        let hb = HB::from_items(
            m.advance,
            m.height,
            m.depth,
            vec![Item::GlyphRun {
                font: self.math_font,
                size,
                x: 0.0,
                y: 0.0,
                glyphs: vec![PositionedGlyph {
                    gid,
                    x: 0.0,
                    y: 0.0,
                    advance: m.advance,
                }],
                color: 0,
                link: None,
                hscale: 1.0,
            }],
        );
        Atom {
            hb,
            class,
            italic: m.italic,
            char_like: true,
            text_italic: false,
            big: false,
            limits: Limits::No,
        }
    }

    /// TeX `make_fraction`.
    fn frac(&mut self, num: &MathNode, den: &MathNode, bar: bool, style: FracStyle) -> Atom {
        let target_style = match style {
            FracStyle::Display => MathStyle::Display,
            FracStyle::Text => MathStyle::Text,
            FracStyle::Script => MathStyle::Script,
            FracStyle::ScriptScript => MathStyle::ScriptScript,
            FracStyle::Normal | FracStyle::NoBar => self.style,
        };
        let old_style = self.style;
        let old_size = self.size;
        let old_cramped = self.cramped;
        self.style = target_style;
        self.size = self.style_size(target_style);
        if matches!(
            style,
            FracStyle::Display | FracStyle::Text | FracStyle::Script | FracStyle::ScriptScript
        ) {
            self.cramped = false;
        }
        let cur_cramped = self.cramped;
        let cur_style = self.style;
        let cur_size = self.size;

        let num_style = match cur_style {
            MathStyle::Display => (MathStyle::Text, cur_cramped),
            MathStyle::Text => (MathStyle::Script, cur_cramped),
            MathStyle::Script => (MathStyle::ScriptScript, cur_cramped),
            MathStyle::ScriptScript => (MathStyle::ScriptScript, cur_cramped),
        };
        let denom_style = match cur_style {
            MathStyle::Display => (MathStyle::Text, true),
            MathStyle::Text => (MathStyle::Script, true),
            MathStyle::Script | MathStyle::ScriptScript => (MathStyle::ScriptScript, true),
        };
        let x_atom = self.layout_in(num, num_style);
        let z_atom = self.layout_in(den, denom_style);
        let x = self.clean_box(x_atom);
        let z = self.clean_box(z_atom);
        let width = x.width.max(z.width);

        let theta = if bar { self.theta(cur_size) } else { 0.0 };
        let axis = self.axis(cur_size);
        let mut shift_up;
        let mut shift_down;
        if cur_style == MathStyle::Display {
            shift_up = self.mathsy_at(cur_size, 8);
            shift_down = self.mathsy_at(cur_size, 11);
        } else {
            shift_down = self.mathsy_at(cur_size, 12);
            shift_up = if bar {
                self.mathsy_at(cur_size, 9)
            } else {
                self.mathsy_at(cur_size, 10)
            };
        }
        if bar {
            let clr = if cur_style == MathStyle::Display {
                3.0 * theta
            } else {
                theta
            };
            let delta = Self::half(theta);
            let delta1 = clr - ((shift_up - x.depth) - (axis + delta));
            let delta2 = clr - ((axis - delta) - (z.height - shift_down));
            if delta1 > 0.0 {
                shift_up += delta1;
            }
            if delta2 > 0.0 {
                shift_down += delta2;
            }
        } else {
            let rule = self.theta(cur_size);
            let clr = if cur_style == MathStyle::Display {
                7.0 * rule
            } else {
                3.0 * rule
            };
            let delta = Self::half(clr - ((shift_up - x.depth) - (z.height - shift_down)));
            if delta > 0.0 {
                shift_up += delta;
                shift_down += delta;
            }
        }
        let null: Pt = 78643.0 / 65536.0;
        let mut hb = HB::new();
        hb.width = null + width + null;
        hb.height = shift_up + x.height;
        hb.depth = z.depth + shift_down;
        let mut xi = x.items;
        crate::display::shift_items(&mut xi, null + Self::half(width - x.width), shift_up);
        hb.items.extend(xi);
        if bar {
            let delta = Self::half(theta);
            // The bar sits on the axis; TeX's fraction builder keeps the
            // rule centre one scaled point above the truncated half-theta.
            hb.items.push(Item::Rule {
                x: null,
                y: axis - delta + 1.0 / 65536.0,
                width,
                height: theta,
                color: 0,
            });
        }
        let mut zi = z.items;
        crate::display::shift_items(&mut zi, null + Self::half(width - z.width), -shift_down);
        hb.items.extend(zi);
        self.style = old_style;
        self.size = old_size;
        self.cramped = old_cramped;
        Atom::new(hb, AtomClass::Ord)
    }

    fn sqrt(&mut self, index: Option<&MathNode>, body: &MathNode) -> Atom {
        let body_atom = self.layout_in(body, (self.style, true));
        let cb = self.clean_box(body_atom);
        let theta = self.theta(self.size);
        let xheight = self.mathsy_at(self.size, 5);
        let sp = |v: f64| (v * 65536.0).round() as i64;
        let mut clr = if self.style == MathStyle::Display {
            (sp(theta) + sp(xheight) / 4) as f64 / 65536.0
        } else {
            (sp(theta) + sp(theta) / 4) as f64 / 65536.0
        };
        let target = cb.height + cb.depth + clr + theta;
        let ext = self.fonts.math_extension_face();
        let Some(sf) = self.fonts.math_symbol_face(self.size) else {
            return Atom::new(HB::new(), AtomClass::Ord);
        };
        let sc = 112u8;
        let (lf, lc) = ext.map(|f| (f, 112)).unwrap_or((sf, sc));
        let delim = self.var_delimiter((sf, sc), (lf, lc), target);
        let delta = delim.raw_depth - (cb.height + cb.depth + clr);
        if delta > 0.0 {
            clr += Self::half(delta);
        }
        let up = cb.height + clr;
        let mut items = delim.items;
        crate::display::shift_items(&mut items, 0.0, up);
        let mut body_items = cb.items;
        crate::display::shift_items(&mut body_items, delim.width, 0.0);
        let rule = Item::Rule {
            x: delim.width,
            y: cb.height + clr,
            width: cb.width,
            height: delim.raw_height,
            color: 0,
        };
        let mut hb = HB::new();
        hb.width = delim.width + cb.width;
        hb.height = cb.height + clr + 2.0 * delim.raw_height;
        hb.depth = cb.depth.max(delim.raw_depth - up);
        hb.items.extend(items);
        hb.items.push(rule);
        hb.items.extend(body_items);
        if let Some(index) = index {
            let style = self.sup_style();
            let old_style = self.style;
            let old_size = self.size;
            let old_cramped = self.cramped;
            self.style = style.0;
            self.size = self.style_size(style.0);
            self.cramped = style.1;
            let idx = self.layout_atom(index);
            self.style = old_style;
            self.size = old_size;
            self.cramped = old_cramped;
            let mut cb2 = self.clean_box(idx);
            let x = (delim.width - cb2.width).max(0.0);
            let y = hb.height - cb2.depth - theta;
            cb2.shift(x, y);
            hb.height = hb.height.max(y + cb2.height);
            hb.items.extend(cb2.items);
        }
        Atom::new(hb, AtomClass::Ord)
    }

    fn script(&mut self, base: &MathNode, sup: Option<&MathNode>, sub: Option<&MathNode>) -> Atom {
        let mut base = self.layout_atom(base);
        let limits = base.big
            && (base.limits == Limits::Yes || (base.limits == Limits::Auto && self.display));
        if limits {
            // Displayed operators: limits above and below (`make_op`).
            return self.op_limits(base, sup, sub);
        }
        let base_h = base.hb.height;
        let base_d = base.hb.depth;
        let char_like = base.char_like;
        let delta = base.italic;
        // The hlist width TeX sees before the scripts: a character node is
        // followed by its italic correction unless a subscript is present.
        let base_advance = base.hb.width + if sub.is_none() { delta } else { 0.0 };

        let super_style = self.sup_style();
        let sub_style = self.sub_style();
        let sup_atom = sup.map(|n| self.layout_in(n, super_style));
        let sub_atom = sub.map(|n| self.layout_in(n, sub_style));

        let t_size = if self.style == MathStyle::Display {
            self.script_size()
        } else {
            self.script_script_size()
        };
        let mut shift_up = if char_like {
            0.0
        } else {
            base_h - self.mathsy_at(t_size, 18)
        };
        let mut shift_down = if char_like {
            0.0
        } else {
            base_d + self.mathsy_at(t_size, 19)
        };

        let cur_size = self.size;
        let theta = self.theta(cur_size);
        let xheight = self.mathsy_at(cur_size, 5);

        let sup_box = sup_atom.map(|a| {
            let mut cb = self.clean_box(a);
            cb.width += 0.5;
            cb
        });
        let sub_box = sub_atom.map(|a| {
            let mut cb = self.clean_box(a);
            cb.width += 0.5;
            cb
        });

        let mut out = HB::new();
        let mut base_hb = base.hb;
        out.width = base_advance;
        out.height = base_h;
        out.depth = base_d;
        out.items.append(&mut base_hb.items);

        match (sup_box, sub_box) {
            (None, Some(mut x)) => {
                if shift_down < self.mathsy_at(cur_size, 16) {
                    shift_down = self.mathsy_at(cur_size, 16);
                }
                let clr = x.height - (4.0 * xheight / 5.0);
                if shift_down < clr {
                    shift_down = clr;
                }
                x.shift(base_advance, -shift_down);
                out.width = out.width.max(base_advance + x.width);
                out.depth = out.depth.max(shift_down + x.depth);
                out.items.extend(x.items);
            }
            (Some(mut x), None) => {
                let mut clr = if self.cramped {
                    self.mathsy_at(cur_size, 15)
                } else if self.style == MathStyle::Display {
                    self.mathsy_at(cur_size, 13)
                } else {
                    self.mathsy_at(cur_size, 14)
                };
                if shift_up < clr {
                    shift_up = clr;
                }
                clr = x.depth + xheight / 4.0;
                if shift_up < clr {
                    shift_up = clr;
                }
                x.shift(base_advance, shift_up);
                out.width = out.width.max(base_advance + x.width);
                out.height = out.height.max(shift_up + x.height);
                out.items.extend(x.items);
            }
            (Some(mut x), Some(mut y)) => {
                if shift_down < self.mathsy_at(cur_size, 17) {
                    shift_down = self.mathsy_at(cur_size, 17);
                }
                let mut clr = 4.0 * theta - ((shift_up - x.depth) - (y.height - shift_down));
                if clr > 0.0 {
                    shift_down += clr;
                    clr = (4.0 * xheight / 5.0) - (shift_up - x.depth);
                    if clr > 0.0 {
                        shift_up += clr;
                        shift_down -= clr;
                    }
                }
                x.shift(base_advance + delta, shift_up);
                y.shift(base_advance, -shift_down);
                out.width = out
                    .width
                    .max(base_advance + delta + x.width)
                    .max(base_advance + y.width);
                out.height = out.height.max(shift_up + x.height);
                out.depth = out.depth.max(shift_down + y.depth);
                out.items.extend(x.items);
                out.items.extend(y.items);
            }
            (None, None) => {}
        }
        Atom {
            hb: out,
            class: base.class,
            italic: 0.0,
            char_like: false,
            text_italic: false,
            big: base.big,
            limits: base.limits,
        }
    }

    fn op_limits(&mut self, base: Atom, sup: Option<&MathNode>, sub: Option<&MathNode>) -> Atom {
        let cur_size = self.size;
        let mut hb = base.hb;
        let width = hb.width;
        // TeX's operator vbox is as wide as the widest of the operator and
        // its limits; the narrower parts are centred with \hfil glue.
        let sup_box = sup.map(|n| {
            let style = self.sup_style();
            let a = self.layout_in(n, style);
            self.clean_box(a)
        });
        let sub_box = sub.map(|n| {
            let style = self.sub_style();
            let a = self.layout_in(n, style);
            self.clean_box(a)
        });
        let out_width = width
            .max(sup_box.as_ref().map(|b| b.width).unwrap_or(0.0))
            .max(sub_box.as_ref().map(|b| b.width).unwrap_or(0.0));
        let mut out = HB::new();
        out.height = hb.height;
        out.depth = hb.depth;
        out.width = out_width;
        if let Some(mut cb) = sup_box {
            let big5 = self.mathex_at(cur_size, 13);
            let big3 = self.mathex_at(cur_size, 11);
            let big1 = self.mathex_at(cur_size, 9);
            // TeX's op-limit clearance measures the upper limit from its
            // depth (the vbox reference point), not its full height.
            let mut shift_up = big3 - cb.depth;
            if shift_up < big1 {
                shift_up = big1;
            }
            let y = out.height + shift_up + cb.depth;
            cb.shift((out_width - cb.width) / 2.0, y);
            out.height = out.height.max(y + cb.height);
            out.height += big5;
            out.items.extend(cb.items);
        }
        // pdfTeX emits a display operator's vlist top-down: upper limit,
        // operator, lower limit.  Keeping that order also makes text
        // extraction read the limits before the operator glyph.
        hb.shift((out_width - width) / 2.0, 0.0);
        out.items.append(&mut hb.items);
        if let Some(mut cb) = sub_box {
            let big5 = self.mathex_at(cur_size, 13);
            let big4 = self.mathex_at(cur_size, 12);
            let big2 = self.mathex_at(cur_size, 10);
            let mut shift_down = big4 - cb.height;
            if shift_down < big2 {
                shift_down = big2;
            }
            let y = -(out.depth + shift_down + cb.height);
            cb.shift((out_width - cb.width) / 2.0, y);
            out.depth = out.depth.max(-y + cb.depth);
            out.depth += big5;
            out.items.extend(cb.items);
        }
        Atom {
            hb: out,
            class: base.class,
            italic: 0.0,
            char_like: false,
            text_italic: false,
            big: base.big,
            limits: base.limits,
        }
    }

    /// TeX `make_left_right`: size both delimiters from the body extents.
    fn delimited(&mut self, left: &Delimiter, right: &Delimiter, body: &MathNode) -> Atom {
        let body = self.layout_atom(body);
        let max_h = body.hb.height;
        let max_d = body.hb.depth;
        let axis = self.axis(self.size);
        let delta2 = max_d + axis;
        let mut delta1 = max_h + max_d - delta2;
        if delta2 > delta1 {
            delta1 = delta2;
        }
        // TeX measures delta1 in scaled points: (delta1 div 500) * 901
        // where 901 is \delimiterfactor and the 500sp quantum comes from
        // the shortfall of 5pt.
        let delta1_sp = (delta1 * 65536.0).round() as i64;
        let mut delta = (delta1_sp / 500 * 901) as f64 / 65536.0;
        let delta2 = delta1 + delta1 - 5.0;
        if delta < delta2 {
            delta = delta2;
        }
        let l = self.delimiter_box(left, delta);
        let r = self.delimiter_box(right, delta);
        let l_empty = matches!(left, Delimiter::Empty);
        let r_empty = matches!(right, Delimiter::Empty);
        let lw = if l_empty {
            78643.0 / 65536.0
        } else {
            l.as_ref().map(|b| b.width).unwrap_or(0.0)
        };
        let rw = if r_empty {
            78643.0 / 65536.0
        } else {
            r.as_ref().map(|b| b.width).unwrap_or(0.0)
        };
        let empty_h = 2.5;
        let empty_d = -2.5;
        let mut hb = HB::new();
        if let Some(b) = l {
            hb.items.extend(b.items);
            hb.height = hb.height.max(b.height);
            hb.depth = hb.depth.max(b.depth);
        } else if l_empty {
            hb.height = hb.height.max(empty_h);
            hb.depth = hb.depth.max(empty_d);
        }
        let mut body_hb = body.hb;
        body_hb.shift(lw, 0.0);
        hb.height = hb.height.max(body_hb.height);
        hb.depth = hb.depth.max(body_hb.depth);
        hb.width = lw + body_hb.width;
        hb.items.extend(body_hb.items);
        if let Some(mut b) = r {
            let mut items = b.items;
            crate::display::shift_items(&mut items, hb.width, 0.0);
            hb.items.extend(items);
            hb.height = hb.height.max(b.height);
            hb.depth = hb.depth.max(b.depth);
            hb.width += rw;
        } else if r_empty {
            hb.width += rw;
            hb.height = hb.height.max(empty_h);
            hb.depth = hb.depth.max(empty_d);
        }
        Atom::new(hb, AtomClass::Inner)
    }

    fn delim_hb(&mut self, delim: &Delimiter, target: Pt) -> HB {
        match self.delimiter_box(delim, target) {
            Some(b) => HB::from_items(b.width, b.height, b.depth, b.items),
            None => HB::new(),
        }
    }

    fn delimiter_box(&mut self, delim: &Delimiter, target: Pt) -> Option<DelimBox> {
        let Some((small, large)) = self.delimiter_spec(delim) else {
            return None;
        };
        let mut b = self.var_delimiter(small, large, target);
        let axis = self.axis(self.size);
        let dy = axis - (b.height - b.depth) / 2.0;
        crate::display::shift_items(&mut b.items, 0.0, dy);
        b.height += dy;
        b.depth -= dy;
        Some(b)
    }

    fn delimiter_spec(&self, delim: &Delimiter) -> Option<((FontId, u8), (FontId, u8))> {
        let ch = lrs_tex::symbols::math_delimiter_char(delim)?;
        let text = self.fonts.math_text_font_sized(
            TextKey {
                family: Family::Serif,
                bold: false,
                italic: false,
            },
            self.size,
        );
        let sym = self.fonts.math_symbol_face(self.size)?;
        let ext = self.fonts.math_extension_face()?;
        Some(match ch {
            '(' => ((text, 40), (ext, 0)),
            ')' => ((text, 41), (ext, 1)),
            '[' => ((text, 91), (ext, 2)),
            ']' => ((text, 93), (ext, 3)),
            '<' | '\u{27e8}' => ((sym, 104), (ext, 10)),
            '>' | '\u{27e9}' => ((sym, 105), (ext, 11)),
            '/' => ((text, 47), (ext, 14)),
            '|' => ((sym, 106), (ext, 12)),
            '\\' => ((sym, 110), (ext, 15)),
            '{' => ((sym, 102), (ext, 8)),
            '}' => ((sym, 103), (ext, 9)),
            '\u{2308}' => ((sym, 100), (ext, 6)),
            '\u{2309}' => ((sym, 101), (ext, 7)),
            '\u{230a}' => ((sym, 98), (ext, 4)),
            '\u{230b}' => ((sym, 99), (ext, 5)),
            '\u{2016}' | '\u{2225}' => ((sym, 107), (ext, 13)),
            '\u{2191}' => ((sym, 34), (ext, 120)),
            '\u{2193}' => ((sym, 35), (ext, 121)),
            '\u{2195}' => ((sym, 108), (ext, 63)),
            '\u{21d1}' => ((sym, 42), (ext, 126)),
            '\u{21d3}' => ((sym, 43), (ext, 127)),
            '\u{21d5}' => ((sym, 109), (ext, 119)),
            '\u{23aa}' => ((sym, 62), (ext, 62)),
            '\u{23a8}' => ((sym, 104), (ext, 58)),
            '\u{23ac}' => ((ext, 58), (ext, 58)),
            _ => return None,
        })
    }

    /// TeX `var_delimiter` with the Latin Modern small/large families.
    fn var_delimiter(&mut self, small: (FontId, u8), large: (FontId, u8), target: Pt) -> DelimBox {
        let mut best: Option<(FontId, u8, f64)> = None;
        let mut found: Option<(FontId, u8)> = None;
        'families: for (attempt, (font, mut code)) in [small, large].into_iter().enumerate() {
            loop {
                if !self.fonts.has_code(font, code) {
                    break;
                }
                if self.fonts.ext_recipe(font, code).is_some() {
                    found = Some((font, code));
                    break 'families;
                }
                if let Some((_, h, d, _)) = self.fonts.tfm_metrics(font, self.size, code) {
                    let hd = h + d;
                    if best.map(|(_, _, w)| hd > w).unwrap_or(true) {
                        best = Some((font, code, hd));
                    }
                    if hd >= target {
                        found = Some((font, code));
                        break 'families;
                    }
                }
                match self.fonts.next_larger(font, code) {
                    Some(next) => code = next,
                    None => break,
                }
            }
            if attempt == 0 {
                // TeX moves on to the large family even if the small family
                // had a best-so-far candidate.
                continue;
            }
        }
        let chosen = found.or_else(|| best.map(|(f, c, _)| (f, c)));
        let Some((font, code)) = chosen else {
            // \nulldelimiterspace
            return DelimBox {
                width: 1.2,
                height: 0.0,
                depth: 0.0,
                raw_height: 0.0,
                raw_depth: 0.0,
                items: Vec::new(),
            };
        };
        if let Some([top, mid, bot, rep]) = self.fonts.ext_recipe(font, code) {
            let size = self.size;
            let metrics = |code: u8| self.fonts.tfm_metrics(font, size, code);
            let (rw, _, _, _) = metrics(rep).unwrap_or((0.0, 0.0, 0.0, 0.0));
            let width = rw;
            let mut total = 0.0;
            for c in [bot, mid, top] {
                if c != 0 {
                    if let Some((_, h, d, _)) = metrics(c) {
                        total += h + d;
                    }
                }
            }
            let (_, uh, ud, _) = metrics(rep).unwrap_or((0.0, 0.0, 0.0, 0.0));
            let u = uh + ud;
            let mut n = 0usize;
            if u > 0.0 {
                while total < target {
                    total += u;
                    n += 1;
                    if mid != 0 {
                        total += u;
                    }
                }
            }
            let has_mid = mid != 0;
            let mut sequence: Vec<u8> = Vec::new();
            if top != 0 {
                sequence.push(top);
            }
            for _ in 0..n {
                sequence.push(rep);
            }
            if has_mid {
                sequence.push(mid);
                for _ in 0..n {
                    sequence.push(rep);
                }
            }
            if bot != 0 {
                sequence.push(bot);
            }
            let mut items = Vec::new();
            let mut y = 0.0;
            let mut prev: Option<f64> = None;
            let mut raw_h = 0.0;
            for (i, c) in sequence.iter().copied().enumerate() {
                let Some((_, h, d, _)) = metrics(c) else {
                    continue;
                };
                if i == 0 {
                    raw_h = h;
                    y = 0.0;
                } else if let Some(pd) = prev {
                    y -= pd + h;
                }
                prev = Some(d);
                let mut atom = self.slot_atom(font, c, AtomClass::Ord, None);
                atom.hb.shift(0.0, y);
                items.extend(atom.hb.items);
            }
            let box_h = raw_h;
            let box_d = total - box_h;
            return DelimBox {
                width,
                height: box_h,
                depth: box_d,
                raw_height: box_h,
                raw_depth: box_d,
                items,
            };
        }
        let (w, h, d, it) = self
            .fonts
            .tfm_metrics(font, self.size, code)
            .unwrap_or((0.0, 0.0, 0.0, 0.0));
        let atom = self.slot_atom(font, code, AtomClass::Ord, None);
        DelimBox {
            width: w + it,
            height: h,
            depth: d,
            raw_height: h,
            raw_depth: d,
            items: atom.hb.items,
        }
    }

    fn accent(&mut self, kind: AccentKind, body: &MathNode) -> Atom {
        if matches!(kind, AccentKind::Overline | AccentKind::Underline) {
            return self.overline(kind, body);
        }
        if matches!(kind, AccentKind::Overbrace | AccentKind::Underbrace) {
            return self.brace_accent(kind, body);
        }
        let body_atom = self.layout_in(body, (self.style, true));
        let cb = self.clean_box(body_atom);
        let body_w = cb.width;
        let body_h = cb.height;
        let body_d = cb.depth;
        // TeX chooses and centers the accent using the *unscripted* nucleus
        // width; scripts are swapped in only after the mark is placed.
        let mut select_w = body_w;
        let mut skew = 0.0;
        let select_base: Option<&MathNode> = match body {
            MathNode::Script { base, .. } => Some(base),
            _ => None,
        };
        if let Some(base) = select_base {
            let b = self.layout_in(base, (self.style, true));
            let ident = self.atom_font_code(&b);
            select_w = self.clean_box(b).width;
            if let Some((font, code)) = ident {
                if let Some(tfm) = self.fonts.tfm_for_font(font, self.size) {
                    let z = (self.size * 65536.0).round() as i64;
                    skew = tfm.kern_scaled(code, 127, z) as f64 / 65536.0;
                }
            }
        }

        let text = self.fonts.math_text_font_sized(
            TextKey {
                family: Family::Serif,
                bold: false,
                italic: false,
            },
            self.size,
        );
        let ext = self.fonts.math_extension_face();
        let italic = self.fonts.math_italic_font(self.size);
        let spec: Option<(FontId, u8, Option<char>)> = match kind {
            AccentKind::Hat => Some((text, 94, Some('\u{02c6}'))),
            AccentKind::WideHat => ext.map(|f| (f, 98, None)),
            AccentKind::Tilde => Some((text, 126, Some('\u{02dc}'))),
            AccentKind::WideTilde => ext.map(|f| (f, 101, None)),
            AccentKind::Bar => Some((text, 22, Some('\u{00af}'))),
            AccentKind::Dot => Some((text, 95, Some('\u{02d9}'))),
            AccentKind::Ddot => Some((text, 127, Some('\u{00a8}'))),
            AccentKind::Dddot => Some((text, 127, Some('\u{20db}'))),
            AccentKind::Check => Some((text, 20, Some('\u{02c7}'))),
            AccentKind::Breve => Some((text, 21, Some('\u{02d8}'))),
            AccentKind::Acute => Some((text, 19, Some('\u{00b4}'))),
            AccentKind::Grave => Some((text, 18, Some('`'))),
            AccentKind::Vec => italic.map(|f| (f, 126, None)),
            _ => None,
        };
        let Some((font, mut code, fallback)) = spec else {
            return Atom::new(
                HB::from_items(body_w, body_h, body_d, cb.items),
                AtomClass::Ord,
            );
        };
        loop {
            let Some(next) = self.fonts.next_larger(font, code) else {
                break;
            };
            let width = self
                .fonts
                .tfm_metrics(font, self.size, next)
                .map(|m| m.0)
                .unwrap_or(f64::INFINITY);
            if width > select_w {
                break;
            }
            code = next;
        }
        let accent = self
            .fonts
            .type1_slot(font, self.size, code, fallback)
            .unwrap_or(crate::font::Type1Slot {
                font,
                key: 0,
                width: 0.0,
                height: 0.0,
                depth: 0.0,
                italic: 0.0,
                text: String::new(),
            });
        let xheight = self.mathsy_at(self.size, 5);
        let delta = body_h.min(xheight);
        let accent_x = Self::half(select_w - accent.width) + skew;
        let accent_y = accent.depth - delta + body_h;
        let mut items: Vec<Item> = Vec::new();
        let mut accent_items = vec![Item::GlyphRun {
            font,
            size: self.size,
            x: 0.0,
            y: 0.0,
            glyphs: vec![PositionedGlyph {
                gid: accent.key,
                x: 0.0,
                y: 0.0,
                advance: accent.width,
            }],
            color: 0,
            link: None,
            hscale: 1.0,
        }];
        crate::display::shift_items(&mut accent_items, accent_x, accent_y);
        items.extend(accent_items);
        items.extend(cb.items);
        let mut hb = HB::new();
        hb.width = body_w;
        hb.height = accent.height.max(accent_y + accent.height);
        hb.depth = body_d.max(-accent_y + accent.depth);
        hb.items = items;
        Atom::new(hb, AtomClass::Ord)
    }

    fn overline(&mut self, kind: AccentKind, body: &MathNode) -> Atom {
        let body = self.layout_in(body, (self.style, self.cramped));
        let cb = self.clean_box(body);
        let theta = self.theta(self.size);
        let mut hb = HB::new();
        hb.width = cb.width;
        hb.items = cb.items;
        if matches!(kind, AccentKind::Overline) {
            hb.height = cb.height + 3.0 * theta + theta;
            hb.depth = cb.depth;
            hb.items.push(Item::Rule {
                x: 0.0,
                y: cb.height + 3.0 * theta,
                width: cb.width,
                height: theta,
                color: 0,
            });
        } else {
            hb.height = cb.height;
            hb.depth = cb.depth + 3.0 * theta + theta;
            hb.items.push(Item::Rule {
                x: 0.0,
                y: -cb.depth - 3.0 * theta - theta,
                width: cb.width,
                height: theta,
                color: 0,
            });
        }
        Atom::new(hb, AtomClass::Ord)
    }

    fn brace_accent(&mut self, kind: AccentKind, body: &MathNode) -> Atom {
        let old_style = self.style;
        let old_size = self.size;
        let old_cramped = self.cramped;
        self.style = MathStyle::Display;
        self.size = self.root_size;
        self.cramped = false;
        let body_atom = self.layout_atom(body);
        self.style = old_style;
        self.size = old_size;
        self.cramped = old_cramped;
        let cb = self.clean_box(body_atom);
        let Some(ext) = self.fonts.math_extension_face() else {
            return Atom::new(
                HB::from_items(cb.width, cb.height, cb.depth, cb.items),
                AtomClass::Op,
            );
        };
        let tip = |code: u8| {
            self.fonts
                .tfm_metrics(ext, old_size, code)
                .unwrap_or((0.0, 0.0, 0.0, 0.0))
        };
        let (w_tip, h_tip, d_tip, _) = tip(124);
        let natural = 4.0 * w_tip;
        let width = cb.width.max(natural);
        let rule_w = Self::half(width - natural);
        // pdfTeX paints the brace as alternating glyph pieces and leader
        // rules, so preserve that interleaving: the rules end the current
        // text run exactly where pdfTeX does.
        enum Piece {
            Glyph(u8, f64),
            Rule(f64),
        }
        let pieces = if matches!(kind, AccentKind::Underbrace) {
            vec![
                Piece::Glyph(124, 0.0),
                Piece::Rule(w_tip),
                Piece::Glyph(123, w_tip + rule_w),
                Piece::Glyph(122, 2.0 * w_tip + rule_w),
                Piece::Rule(3.0 * w_tip + rule_w),
                Piece::Glyph(125, 3.0 * w_tip + 2.0 * rule_w),
            ]
        } else {
            vec![
                Piece::Glyph(122, 0.0),
                Piece::Rule(w_tip),
                Piece::Glyph(125, w_tip + rule_w),
                Piece::Glyph(124, 2.0 * w_tip + rule_w),
                Piece::Rule(3.0 * w_tip + rule_w),
                Piece::Glyph(123, 3.0 * w_tip + 2.0 * rule_w),
            ]
        };
        let mut brace_items: Vec<Item> = Vec::new();
        for piece in pieces {
            match piece {
                Piece::Rule(at) => brace_items.push(Item::Rule {
                    x: at,
                    y: 0.0,
                    width: rule_w,
                    height: h_tip,
                    color: 0,
                }),
                Piece::Glyph(code, at) => {
                    if let Some(slot) = self.fonts.type1_slot(ext, old_size, code, None) {
                        brace_items.push(Item::GlyphRun {
                            font: ext,
                            size: old_size,
                            x: at,
                            y: 0.0,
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
                }
            }
        }
        let gap = 3.0;
        let mut hb = HB::new();
        hb.width = width;
        let mut body_items = cb.items;
        let dx = (width - cb.width) / 2.0;
        if matches!(kind, AccentKind::Underbrace) {
            crate::display::shift_items(&mut body_items, dx, 0.0);
            let brace_y = -(cb.depth + gap + h_tip);
            crate::display::shift_items(&mut brace_items, 0.0, brace_y);
            hb.height = cb.height;
            hb.depth = cb.depth + gap + h_tip + gap;
            hb.items = body_items;
            hb.items.extend(brace_items);
        } else {
            crate::display::shift_items(&mut body_items, dx, -(cb.depth + gap + h_tip));
            crate::display::shift_items(&mut brace_items, 0.0, h_tip);
            hb.height = h_tip + gap + cb.height + cb.depth + h_tip;
            hb.depth = 0.0;
            hb.items = brace_items;
            hb.items.extend(body_items);
        }
        let _ = d_tip;
        Atom {
            hb,
            class: AtomClass::Op,
            italic: 0.0,
            char_like: false,
            text_italic: false,
            big: true,
            limits: Limits::Yes,
        }
    }

    fn matrix(
        &mut self,
        kind: MatrixKind,
        rows: &[Vec<MathNode>],
        cols: &[ColumnAlign],
        row_skips: &[Length],
    ) -> Atom {
        if rows.is_empty() {
            return Atom::new(HB::new(), AtomClass::Inner);
        }
        let old_style = self.style;
        let old_size = self.size;
        let target_style = if kind == MatrixKind::Small {
            MathStyle::Script
        } else {
            MathStyle::Text
        };
        let __new_size = self.style_size(target_style);
        self.style = target_style;
        self.size = __new_size;
        let mut cells: Vec<Vec<HB>> = Vec::new();
        let mut ncols = 0;
        for row in rows {
            let mut out = Vec::new();
            for cell in row {
                let atom = self.layout_atom(cell);
                out.push(atom.hb);
            }
            ncols = ncols.max(out.len());
            cells.push(out);
        }
        self.style = old_style;
        self.size = old_size;
        let ncols = ncols.max(cols.len()).max(1);
        let mut widths: Vec<Pt> = vec![0.0; ncols];
        let mut heights: Vec<Pt> = vec![0.0; rows.len()];
        let mut depths: Vec<Pt> = vec![0.0; rows.len()];
        for (r, row) in cells.iter().enumerate() {
            for (c, cell) in row.iter().enumerate() {
                widths[c] = widths[c].max(cell.width);
                heights[r] = heights[r].max(cell.height);
                depths[r] = depths[r].max(cell.depth);
            }
        }
        let cases = kind == MatrixKind::Cases;
        let colsep = if cases { 0.0 } else { self.scaled(500.0) };
        let inter = if cases {
            self.scaled(1000.0)
        } else {
            2.0 * colsep
        };
        let row_gap = self.scaled(300.0);
        let mut total_width = 0.0;
        for (i, w) in widths.iter().enumerate() {
            total_width += w + if i + 1 == widths.len() {
                2.0 * colsep
            } else {
                inter
            };
        }
        // TeX arrays put a strut in every row and stack rows with the
        // interline glue \max(\lineskip, \baselineskip - h - d).
        let strut_scale = if cases { 1.2 } else { 1.0 } * (self.size / 10.0);
        let strut_h = 8.4 * strut_scale;
        let strut_d = 3.6 * strut_scale;
        for r in 0..rows.len() {
            heights[r] = heights[r].max(strut_h);
            depths[r] = depths[r].max(strut_d);
        }
        let baselineskip = 12.0 * (self.size / 10.0);
        let mut baseline = 0.0;
        let mut baselines = Vec::new();
        for r in 0..rows.len() {
            baselines.push(-baseline);
            if r + 1 < rows.len() {
                // `\\[len]` raises the row's reference depth (the array
                // stores it in the strut), rather than adding a separate
                // interline gap.
                let extra = row_skips.get(r).map(|l| self.resolve(l)).unwrap_or(0.0);
                let depth = depths[r].max(strut_d + extra);
                let gap = (baselineskip - heights[r + 1] - depth).max(0.0);
                baseline += depth + heights[r + 1] + gap;
            }
        }
        let _ = row_gap;
        let mut hb = HB::new();
        for (r, row) in cells.into_iter().enumerate() {
            let mut x = 0.0;
            for (c, mut cell) in row.into_iter().enumerate() {
                let align = cols.get(c).copied().unwrap_or(ColumnAlign::Center);
                let dx = match align {
                    ColumnAlign::Left => colsep,
                    ColumnAlign::Center => colsep + (widths[c] - cell.width) / 2.0,
                    ColumnAlign::Right => colsep + widths[c] - cell.width,
                };
                cell.shift(x + dx, baselines[r]);
                hb.items.extend(cell.items);
                x += widths[c]
                    + if c + 1 == widths.len() {
                        2.0 * colsep
                    } else {
                        inter
                    };
            }
            hb.width = hb.width.max(x);
            if r == 0 {
                hb.height = hb.height.max(heights[r]);
            }
            hb.depth = hb.depth.max(baselines[r].abs() + depths[r]);
        }
        hb.width = total_width;
        let axis = self.scaled(250.0);
        let top = hb.height;
        let bottom = hb.depth;
        let shift = axis - Self::half(top - bottom);
        hb.shift(0.0, shift);
        hb.height = top + shift;
        hb.depth = bottom - shift;
        let (left, right) = lrs_tex::symbols::delimiter_pair(kind);
        let mut atom = Atom::new(hb, AtomClass::Inner);
        if !matches!(
            kind,
            MatrixKind::Plain
                | MatrixKind::Small
                | MatrixKind::Aligned
                | MatrixKind::Gathered
                | MatrixKind::Substack
        ) {
            let max_h = atom.hb.height;
            let max_d = atom.hb.depth;
            let axis = self.axis(self.size);
            let delta2 = max_d + axis;
            let mut delta1 = max_h + max_d - delta2;
            if delta2 > delta1 {
                delta1 = delta2;
            }
            let mut delta = (delta1 / 500.0).floor() * 901.0;
            let delta2 = delta1 + delta1 - 5.0;
            if delta < delta2 {
                delta = delta2;
            }
            let l = self.delimiter_box(&left, delta);
            let r = self.delimiter_box(&right, delta);
            let lw = l.as_ref().map(|b| b.width).unwrap_or(0.0);
            let gap = if cases { 0.0 } else { -self.scaled(500.0) };
            let mut out = HB::new();
            out.width = (lw + gap).max(0.0);
            out.height = atom.hb.height;
            out.depth = atom.hb.depth;
            if let Some(b) = l {
                out.height = out.height.max(b.height);
                out.depth = out.depth.max(b.depth);
                out.items.extend(b.items);
            }
            let mut body = atom.hb;
            body.shift((lw + gap).max(0.0), 0.0);
            out.width = (lw + gap).max(0.0) + body.width;
            out.height = out.height.max(body.height);
            out.depth = out.depth.max(body.depth);
            out.items.extend(body.items);
            if let Some(mut b) = r {
                let mut items = b.items;
                crate::display::shift_items(&mut items, (out.width + gap).max(0.0), 0.0);
                out.items.extend(items);
                out.height = out.height.max(b.height);
                out.depth = out.depth.max(b.depth);
                out.width = (out.width + gap).max(0.0) + b.width;
            } else if matches!(right, Delimiter::Empty) {
                out.width += 78643.0 / 65536.0;
                out.height = out.height.max(2.5);
                out.depth = out.depth.max(-2.5);
            }
            atom.hb = out;
        }
        atom
    }

    fn text_styled_hb(
        &mut self,
        text: &str,
        family: u8,
        bold: bool,
        smallcaps: bool,
        size: Pt,
    ) -> HB {
        // LaTeX's \small inside the subscript selects the 8pt text size
        // before the script style scales it; the caps face lands at ~0.86 of
        // the surrounding script size.
        let size = if smallcaps { size * 0.858 } else { size };
        let font = if smallcaps {
            self.fonts.caps_font()
        } else {
            self.fonts.text_font_sized(
                TextKey {
                    family: match family {
                        1 => Family::Sans,
                        2 => Family::Mono,
                        _ => Family::Serif,
                    },
                    bold,
                    italic: false,
                },
                size,
            )
        };
        let mut hb = HB::new();
        for (run_font, run) in self.fonts.shape_runs(font, size, text) {
            let mut glyphs = Vec::new();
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
                    color: 0,
                    link: None,
                    hscale: 1.0,
                }],
            ));
        }
        hb
    }

    /// amsmath's \text uses the surrounding text family (Times under the
    /// psnfss times package), unlike math operator names which stay in the
    /// math roman face.
    fn text_plain_hb(&mut self, text: &str, size: Pt) -> HB {
        let font = self.fonts.text_font_sized(
            TextKey {
                family: Family::Serif,
                bold: false,
                italic: false,
            },
            size,
        );
        let mut hb = HB::new();
        for (run_font, run) in self.fonts.shape_runs(font, size, text) {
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
                    color: 0,
                    link: None,
                    hscale: 1.0,
                }],
            ));
        }
        hb
    }

    fn text_hb(&mut self, text: &str, size: Pt) -> HB {
        let font = self.fonts.math_text_font_sized(
            TextKey {
                family: Family::Serif,
                bold: false,
                italic: false,
            },
            size,
        );
        let mut hb = HB::new();
        for (run_font, run) in self.fonts.shape_runs(font, size, text) {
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
                    color: 0,
                    link: None,
                    hscale: 1.0,
                }],
            ));
        }
        hb
    }

    fn space_width(&self, space: MathSpace) -> Pt {
        let em = self.size;
        let quad = self.fonts.mathsy_param(em, 6);
        let quad_sp = (quad * 65536.0).round() as i64;
        let mu_sp = quad_sp / 18;
        let mu = |n: i64| (mu_sp * n) as f64 / 65536.0;
        match space {
            MathSpace::Thin => mu(3),
            MathSpace::Medium => mu(4),
            MathSpace::Thick => mu(5),
            MathSpace::NegativeThin => -mu(3),
            MathSpace::NegativeMedium => -mu(4),
            MathSpace::NegativeThick => -mu(5),
            MathSpace::Quad => em,
            MathSpace::QQuad => em * 2.0,
            MathSpace::Custom(v) => em * v as f64 / 1000.0,
        }
    }

    fn resolve(&self, len: &Length) -> Pt {
        match len {
            Length::Pt(v) => *v,
            Length::Em(v) => *v * self.size,
            Length::Ex(v) => *v * self.size * 0.43,
            Length::Named(name) => match &**name {
                "textwidth" | "linewidth" | "columnwidth" => self.width,
                "parindent" => 15.0,
                _ => 0.0,
            },
            Length::Factor(v, name) => match &**name {
                "textwidth" | "linewidth" | "columnwidth" => v * self.width,
                _ => 0.0,
            },
        }
    }
}

fn class_of(node: &MathNode) -> AtomClass {
    match node {
        MathNode::Symbol(s) => s.class,
        MathNode::Text(_) | MathNode::TextStyled { .. } => AtomClass::Ord,
        MathNode::Row(nodes) => {
            if nodes.len() == 1 {
                class_of(&nodes[0])
            } else {
                AtomClass::Ord
            }
        }
        MathNode::Frac { .. } | MathNode::Delim { .. } | MathNode::Matrix { .. } => {
            AtomClass::Inner
        }
        MathNode::Sqrt { .. } => AtomClass::Ord,
        MathNode::Script { base, .. } => class_of(base),
        MathNode::BigOp { .. } | MathNode::Op { .. } => AtomClass::Op,
        MathNode::Accent { .. } => AtomClass::Ord,
        MathNode::UnderOver { .. } => AtomClass::Inner,
        MathNode::Style { body, .. } | MathNode::Styled { body, .. } => class_of(body),
        MathNode::Space(_) => AtomClass::Ord,
        MathNode::Rule { .. } => AtomClass::Ord,
        MathNode::Phantom { .. } => AtomClass::Ord,
        MathNode::Not(body) => class_of(body),
        MathNode::Raise { body, .. } => class_of(body),
        MathNode::Class { class, .. } => *class,
        MathNode::Boxed(_) => AtomClass::Ord,
        MathNode::ScaledDelim { .. } => AtomClass::Ord,
    }
}

/// The implicit `{}` that amsmath's align template puts at the start of each
/// aligned column is an Ord atom; return the leading mu it contributes before
/// the cell's first atom.
pub fn leading_mu(expr: &[MathNode]) -> i64 {
    for node in expr {
        if matches!(node, MathNode::Space(_)) {
            continue;
        }
        let class = class_of(node);
        return match spacing(AtomClass::Ord, class) {
            2 => 3,
            3 => 4,
            4 => 5,
            _ => 0,
        };
    }
    0
}

fn spacing(left: AtomClass, right: AtomClass) -> u8 {
    use AtomClass::*;
    // TeX's math_spacing table: 0 none, 1 conditional thin, 2 thin,
    // 3 conditional medium, 4 conditional thick.
    const TABLE: [[u8; 8]; 8] = [
        // Ord Op Bin Rel Open Close Punct Inner
        [0, 2, 3, 4, 0, 0, 0, 1],
        [2, 2, 3, 4, 0, 0, 0, 1],
        [3, 3, 0, 0, 3, 0, 0, 3],
        [4, 4, 0, 0, 4, 0, 0, 4],
        [0, 0, 0, 0, 0, 0, 0, 0],
        [0, 2, 3, 4, 0, 0, 0, 1],
        [1, 1, 0, 1, 1, 1, 1, 1],
        [1, 2, 3, 4, 0, 0, 1, 1],
    ];
    let idx = |c: AtomClass| match c {
        Ord => 0,
        Op => 1,
        Bin => 2,
        Rel => 3,
        Open => 4,
        Close => 5,
        Punct => 6,
        Inner | Fence => 7,
    };
    TABLE[idx(left)][idx(right)]
}
