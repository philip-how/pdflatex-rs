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
    big: bool,
    limits: Limits,
}

impl Atom {
    fn new(hb: HB, class: AtomClass) -> Self {
        Self {
            hb,
            class,
            italic: 0.0,
            big: false,
            limits: Limits::No,
        }
    }
}

pub struct MathLayouter<'a> {
    fonts: &'a FontBook,
    math_font: FontId,
    size: Pt,
    /// Point size of the surrounding text (the root of the script chain).
    root_size: Pt,
    style: MathStyle,
    display: bool,
    alphabet: Option<MathAlphabet>,
    width: Pt,
}

pub fn layout_expr(fonts: &FontBook, expr: &[MathNode], env: MathEnv) -> HB {
    let mut l = MathLayouter {
        fonts,
        math_font: fonts.math_font(),
        size: env.size,
        root_size: env.size,
        style: env.style,
        display: env.display,
        alphabet: None,
        width: 345.0,
    };
    l.layout_row(expr).hb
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

    fn style_size(&self, style: MathStyle) -> Pt {
        // TeX selects dedicated script fonts: 7pt in a 10pt document and
        // 8/6pt in 11pt and 12pt documents.  A fixed 0.7 ratio gets 12pt
        // documents wrong (8.4 instead of 8).
        match style {
            MathStyle::Display | MathStyle::Text => self.root_size,
            MathStyle::Script => {
                if self.root_size >= 10.4 {
                    8.0
                } else if self.root_size >= 8.5 {
                    7.0
                } else {
                    6.0
                }
            }
            MathStyle::ScriptScript => {
                if self.root_size >= 10.4 {
                    6.0
                } else if self.root_size >= 8.5 {
                    5.0
                } else {
                    5.0
                }
            }
        }
    }

    fn layout_row(&mut self, nodes: &[MathNode]) -> Atom {
        let mut result = HB::new();
        let mut prev: Option<AtomClass> = None;
        let mut i = 0;
        while i < nodes.len() {
            let node = &nodes[i];
            if let MathNode::Space(space) = node {
                result.width += self.space_width(*space);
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
            if let Some(p) = prev {
                let mu = spacing(p.spacing_class(), class.spacing_class(), self.style);
                if mu != 0.0 {
                    result.width += self.size * mu / 18.0;
                }
            }
            let x = result.width;
            atom.hb.shift(x, 0.0);
            result.width += atom.hb.width;
            result.height = result.height.max(atom.hb.height);
            result.depth = result.depth.max(atom.hb.depth);
            result.items.extend(atom.hb.items);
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
            big: false,
            limits: Limits::No,
        }
    }

    fn layout_atom(&mut self, node: &MathNode) -> Atom {
        match node {
            MathNode::Symbol(sym) => {
                let alphabet = self.alphabet.unwrap_or(sym.alphabet);
                let ch = lrs_tex::symbols::math_alphabet_char(sym.ch, alphabet);
                self.symbol_atom(ch, sym.class, Some(sym.ch))
            }
            MathNode::Text(text) => {
                let hb = self.text_hb(text, self.size);
                Atom::new(hb, AtomClass::Ord)
            }
            MathNode::Row(nodes) => self.layout_row(nodes),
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
                let hb = self.delimiter_hb(delim, target);
                Atom::new(hb, AtomClass::Ord)
            }
            MathNode::BigOp { ch, limits } => {
                let mut atom = self.symbol_atom(*ch, AtomClass::Op, Some(*ch));
                atom.big = true;
                atom.limits = *limits;
                if self.display {
                    let target = self.size * 1.0;
                    let gid = self.fonts.font(self.math_font).glyph_index(*ch);
                    if let Some(gid) = gid {
                        if let Some(v) = self
                            .fonts
                            .font(self.math_font)
                            .math_variant_vertical(gid, target, self.size)
                        {
                            atom = self.glyph_atom(v, AtomClass::Op, self.size, Some(*ch));
                            atom.big = true;
                            atom.limits = *limits;
                        }
                    }
                    // TeX sets \int from the 10pt extension font even in a
                    // 12pt document; keep the glyph from growing with the
                    // surrounding text.
                    if *ch == '\u{222b}' && self.size > 10.1 {
                        let factor = 10.0 / self.size;
                        crate::display::scale_items(&mut atom.hb.items, factor);
                        atom.hb.width *= factor;
                        atom.hb.height *= factor;
                        atom.hb.depth *= factor;
                    }
                }
                atom
            }
            MathNode::Op {
                text,
                limits,
                class,
            } => {
                let hb = self.text_hb(text, self.size);
                let mut atom = Atom::new(hb, *class);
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
            MathNode::Matrix { kind, rows, cols } => self.matrix(*kind, rows, cols),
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
                let mut atom = self.layout_atom(body);
                let x = atom.hb.width * 0.5;
                let h = atom.hb.height + atom.hb.depth;
                atom.hb.items.push(Item::Rule {
                    x,
                    y: -atom.hb.depth,
                    width: self.scaled(50.0),
                    height: h,
                    color: 0,
                });
                atom.hb.width += self.scaled(80.0);
                atom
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

    fn symbol_atom(&mut self, ch: char, class: AtomClass, unicode: Option<char>) -> Atom {
        let simple = unicode.unwrap_or(ch);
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
                    }],
                );
                return Atom::new(hb, class);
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
            }],
        );
        Atom {
            hb,
            class,
            italic: m.italic,
            big: false,
            limits: Limits::No,
        }
    }

    fn frac(&mut self, num: &MathNode, den: &MathNode, bar: bool, style: FracStyle) -> Atom {
        let target_style = match style {
            FracStyle::Display | FracStyle::Text => MathStyle::Text,
            FracStyle::Script => MathStyle::Script,
            FracStyle::ScriptScript => MathStyle::ScriptScript,
            FracStyle::Normal | FracStyle::NoBar => {
                if self.style == MathStyle::Display {
                    MathStyle::Text
                } else {
                    MathStyle::Script
                }
            }
        };
        let old_style = self.style;
        let old_size = self.size;
        let __new_size = self.style_size(target_style);
        self.style = target_style;
        self.size = __new_size;
        let num = self.layout_atom(num);
        let den = self.layout_atom(den);
        self.style = old_style;
        self.size = old_size;
        let scale = self.fonts.font(self.math_font).scale(self.size);
        let constants = self.fonts.font(self.math_font).math.unwrap_or_default();
        let axis = constants.axis_height * scale;
        let rule = if bar {
            (constants.fraction_rule_thickness * scale).max(0.3)
        } else {
            0.0
        };
        let gap = if bar {
            constants.fraction_numerator_gap_min * scale
        } else {
            self.scaled(150.0)
        };
        let gap_den = if bar {
            constants.fraction_denominator_gap_min * scale
        } else {
            self.scaled(150.0)
        };
        let pad = self.scaled(60.0);
        let num_y = axis + rule / 2.0 + gap + num.hb.depth;
        let den_y = axis - rule / 2.0 - gap_den - den.hb.height;
        let width = num.hb.width.max(den.hb.width) + 2.0 * pad;
        let mut hb = HB::new();
        let mut n = num.hb;
        n.shift((width - n.width) / 2.0, num_y);
        let mut d = den.hb;
        d.shift((width - d.width) / 2.0, den_y);
        hb.height = num_y + n.height;
        hb.depth = -den_y + d.depth;
        hb.width = width;
        hb.items.extend(n.items);
        hb.items.extend(d.items);
        if bar {
            hb.items.push(Item::Rule {
                x: pad * 0.5,
                y: axis - rule / 2.0,
                width: width - pad,
                height: rule,
                color: 0,
            });
        }
        Atom::new(hb, AtomClass::Inner)
    }

    fn sqrt(&mut self, index: Option<&MathNode>, body: &MathNode) -> Atom {
        let body = self.layout_atom(body);
        let scale = self.fonts.font(self.math_font).scale(self.size);
        let constants = self.fonts.font(self.math_font).math.unwrap_or_default();
        let gap = constants.radical_vertical_gap * scale;
        let rule = (constants.radical_rule_thickness * scale).max(0.3);
        let target = body.hb.height + body.hb.depth + gap * 2.0;
        let gid = self
            .fonts
            .font(self.math_font)
            .glyph_index('√')
            .unwrap_or(0);
        let (rad_gid, mut rad) = self.stretch_glyph(gid, '√', target, true);
        let extent = rad.height + rad.depth;
        if extent < target {
            let factor = (target / extent.max(1.0)).min(4.0);
            rad = self.scale_hb(rad_gid, '√', self.size * factor, rad.width * factor);
        }
        let body_height = body.hb.height;
        let body_depth = body.hb.depth;
        // The radical's baseline sits at the top of its hook.  Raise it so the
        // top of the glyph meets the overbar just above the radicand.
        let top = body_height + gap + rule;
        let delta = top - rad.height;
        rad.shift(0.0, delta);
        let rad_bottom = delta - rad.depth;
        let x_body = rad.width + self.scaled(40.0);
        let mut hb = HB::new();
        let mut b = body.hb;
        b.shift(x_body, 0.0);
        hb.items.extend(rad.items);
        hb.items.extend(b.items);
        hb.items.push(Item::Rule {
            x: x_body,
            y: body_height + gap,
            width: b.width + self.scaled(40.0),
            height: rule,
            color: 0,
        });
        hb.width = x_body + b.width + self.scaled(40.0);
        hb.height = top;
        hb.depth = body_depth.max(-rad_bottom);
        if let Some(index) = index {
            let old_style = self.style;
            let old_size = self.size;
            self.style = MathStyle::ScriptScript;
            self.size = self.size * 0.55;
            let mut idx = self.layout_atom(index);
            self.style = old_style;
            self.size = old_size;
            let x = self.scaled(20.0);
            let y = hb.height - idx.hb.depth - self.scaled(40.0);
            idx.hb.shift(x, y);
            hb.height = hb.height.max(y + idx.hb.height);
            hb.items.extend(idx.hb.items);
        }
        Atom::new(hb, AtomClass::Ord)
    }

    fn script(&mut self, base: &MathNode, sup: Option<&MathNode>, sub: Option<&MathNode>) -> Atom {
        let base = self.layout_atom(base);
        let old_style = self.style;
        let old_size = self.size;
        let script_style = self.style.next_script();
        let __new_size = self.style_size(script_style);
        self.style = script_style;
        self.size = __new_size;
        let sup = sup.map(|n| self.layout_atom(n));
        let sub = sub.map(|n| self.layout_atom(n));
        self.style = old_style;
        self.size = old_size;
        let scale = self.fonts.font(self.math_font).scale(self.size);
        let constants = self.fonts.font(self.math_font).math.unwrap_or_default();
        let limits = base.big
            && (base.limits == Limits::Yes || (base.limits == Limits::Auto && self.display));
        let base_height = base.hb.height;
        let base_depth = base.hb.depth;
        let base_italic = base.italic;
        let mut hb = base.hb;
        if limits {
            let width = hb
                .width
                .max(sup.as_ref().map(|s| s.hb.width).unwrap_or(0.0))
                .max(sub.as_ref().map(|s| s.hb.width).unwrap_or(0.0));
            let mut out = HB::new();
            hb.shift((width - hb.width) / 2.0, 0.0);
            out.height = hb.height;
            out.depth = hb.depth;
            out.items.extend(hb.items);
            if let Some(mut s) = sup {
                let gap = constants.upper_limit_gap_min * scale;
                let y = out.height + gap + s.hb.depth;
                s.hb.shift((width - s.hb.width) / 2.0, y);
                out.height = out.height.max(y + s.hb.height);
                out.items.extend(s.hb.items);
            }
            if let Some(mut s) = sub {
                let gap = constants.lower_limit_gap_min * scale;
                let y = -(out.depth + gap + s.hb.height);
                s.hb.shift((width - s.hb.width) / 2.0, y);
                out.depth = out.depth.max(-y + s.hb.depth);
                out.items.extend(s.hb.items);
            }
            out.width = width;
            return Atom {
                hb: out,
                class: base.class,
                italic: 0.0,
                big: base.big,
                limits: base.limits,
            };
        }
        let mut out = HB::new();
        // TeX drops the superscript baseline by roughly a quarter em from
        // the top of the base before applying the minimum shift.
        let sup_shift =
            (base_height - self.scaled(330.0)).max(constants.superscript_shift_up * scale);
        let sub_shift =
            (base_depth + self.scaled(80.0)).max(constants.subscript_shift_down * scale);
        let script_space = self.scaled(30.0);
        let mut sup_y = sup_shift;
        let sub_y = -sub_shift;
        if let (Some(sup), Some(_sub)) = (&sup, &sub) {
            let min_gap = constants.sub_superscript_gap_min * scale;
            if sup_y - sup.hb.depth < sub_y + _sub.hb.height + min_gap {
                sup_y = sub_y + _sub.hb.height + min_gap + sup.hb.depth;
            }
        }
        let x = hb.width + base_italic + script_space;
        out.width = hb.width;
        out.height = hb.height;
        out.depth = hb.depth;
        out.items.append(&mut hb.items);
        if let Some(mut s) = sup {
            s.hb.shift(x, sup_y);
            out.width = out.width.max(x + s.hb.width);
            out.height = out.height.max(sup_y + s.hb.height);
            out.depth = out.depth.max(-sup_y + s.hb.depth);
            out.items.extend(s.hb.items);
        }
        if let Some(mut s) = sub {
            s.hb.shift(x, sub_y);
            out.width = out.width.max(x + s.hb.width);
            out.height = out.height.max(sub_y + s.hb.height);
            out.depth = out.depth.max(-sub_y + s.hb.depth);
            out.items.extend(s.hb.items);
        }
        Atom {
            hb: out,
            class: base.class,
            italic: 0.0,
            big: base.big,
            limits: base.limits,
        }
    }

    fn delimited(&mut self, left: &Delimiter, right: &Delimiter, body: &MathNode) -> Atom {
        let body = self.layout_atom(body);
        let target = body.hb.height + body.hb.depth + self.scaled(120.0);
        let mut l = self.delimiter_hb(left, target);
        let r = self.delimiter_hb(right, target);
        let gap = self.scaled(30.0);
        let center = (body.hb.height - body.hb.depth) / 2.0;
        let ly = center - (l.height - l.depth) / 2.0;
        l.shift(0.0, ly);
        let x_body = l.width + gap;
        let mut b = body.hb;
        b.shift(x_body, 0.0);
        let x_right = x_body + b.width + gap;
        let mut r = r;
        let ry = center - (r.height - r.depth) / 2.0;
        r.shift(x_right, ry);
        let mut hb = HB::new();
        hb.width = x_right + r.width;
        hb.height = l.height.max(b.height).max(r.height);
        hb.depth = l.depth.max(b.depth).max(r.depth);
        hb.items.extend(l.items);
        hb.items.extend(b.items);
        hb.items.extend(r.items);
        Atom::new(hb, AtomClass::Inner)
    }

    fn delimiter_hb(&mut self, delim: &Delimiter, target: Pt) -> HB {
        let Some(ch) = lrs_tex::symbols::math_delimiter_char(delim) else {
            return HB::new();
        };
        let font = self.fonts.font(self.math_font);
        let Some(gid) = font.glyph_index(ch) else {
            return HB::new();
        };
        let (gid, mut hb) = self.stretch_glyph(gid, ch, target, true);
        if hb.height + hb.depth < target {
            let natural = hb.height + hb.depth;
            if natural > 0.1 {
                let factor = (target / natural).min(4.0);
                hb = self.scale_hb(gid, ch, self.size * factor, hb.width * factor);
            }
        }
        hb
    }

    fn stretch_glyph(&mut self, gid: u16, ch: char, target: Pt, vertical: bool) -> (u16, HB) {
        let font = self.fonts.font(self.math_font);
        let variant = if vertical {
            font.math_variant_vertical(gid, target, self.size)
        } else {
            font.math_variant_horizontal(gid, target, self.size)
        };
        if let Some(v) = variant {
            let hb = self.glyph_atom(v, AtomClass::Ord, self.size, Some(ch)).hb;
            return (v, hb);
        }
        let hb = self.glyph_atom(gid, AtomClass::Ord, self.size, Some(ch)).hb;
        (gid, hb)
    }

    fn scale_hb(&mut self, gid: u16, ch: char, size: Pt, width: Pt) -> HB {
        let m = self.fonts.font(self.math_font).metrics(gid, size);
        self.fonts
            .record_unicode(self.math_font, gid, &ch.to_string());
        HB::from_items(
            width.max(m.advance),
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
            }],
        )
    }

    fn accent(&mut self, kind: AccentKind, body: &MathNode) -> Atom {
        if matches!(kind, AccentKind::Overline | AccentKind::Underline) {
            let body = self.layout_atom(body);
            let scale = self.fonts.font(self.math_font).scale(self.size);
            let constants = self.fonts.font(self.math_font).math.unwrap_or_default();
            let mut hb = body.hb;
            if matches!(kind, AccentKind::Overline) {
                let gap = constants.overbar_vertical_gap * scale;
                let rule = (constants.overbar_rule_thickness * scale).max(0.3);
                let y = hb.height + gap;
                hb.items.push(Item::Rule {
                    x: 0.0,
                    y,
                    width: hb.width,
                    height: rule,
                    color: 0,
                });
                hb.height = y + rule;
            } else {
                let gap = constants.underbar_vertical_gap * scale;
                let rule = (constants.underbar_rule_thickness * scale).max(0.3);
                let y = -hb.depth - gap;
                hb.items.push(Item::Rule {
                    x: 0.0,
                    y,
                    width: hb.width,
                    height: rule,
                    color: 0,
                });
                hb.depth = -y + rule;
            }
            return Atom::new(hb, AtomClass::Ord);
        }
        if matches!(kind, AccentKind::Overbrace | AccentKind::Underbrace) {
            let body = self.layout_atom(body);
            let ch = if matches!(kind, AccentKind::Overbrace) {
                '\u{23de}'
            } else {
                '\u{23df}'
            };
            let mut brace = self.symbol_atom(ch, AtomClass::Ord, Some(ch)).hb;
            if brace.width < body.hb.width {
                if let Some(gid) = self.fonts.font(self.math_font).glyph_index(ch) {
                    if let Some(v) = self.fonts.font(self.math_font).math_variant_horizontal(
                        gid,
                        body.hb.width,
                        self.size,
                    ) {
                        brace = self.glyph_atom(v, AtomClass::Ord, self.size, Some(ch)).hb;
                    }
                }
            }
            let gap = self.scaled(40.0);
            let mut hb = body.hb;
            let x = (hb.width - brace.width) / 2.0;
            if matches!(kind, AccentKind::Overbrace) {
                let y = hb.height + gap + brace.depth;
                brace.shift(x, y);
                hb.height = hb.height.max(y + brace.height);
            } else {
                let y = -hb.depth - gap - brace.height;
                brace.shift(x, y);
                hb.depth = hb.depth.max(-y + brace.depth);
            }
            hb.items.extend(brace.items);
            return Atom::new(hb, AtomClass::Ord);
        }
        let body = self.layout_atom(body);
        let ch = match kind {
            AccentKind::Hat => '\u{0302}',
            AccentKind::WideHat => '\u{0302}',
            AccentKind::Bar => '\u{00af}',
            AccentKind::Tilde | AccentKind::WideTilde => '\u{0303}',
            AccentKind::Dot => '\u{02d9}',
            AccentKind::Ddot => '\u{00a8}',
            AccentKind::Dddot => '\u{20db}',
            AccentKind::Vec => '\u{20d7}',
            AccentKind::Check => '\u{02c7}',
            AccentKind::Breve => '\u{02d8}',
            AccentKind::Acute => '\u{00b4}',
            AccentKind::Grave => '\u{0060}',
            _ => '\u{0302}',
        };
        let mut accent_hb = self.symbol_atom(ch, AtomClass::Ord, Some(ch)).hb;
        if accent_hb.width < body.hb.width {
            let font = self.fonts.font(self.math_font);
            if let Some(gid) = font.glyph_index(ch) {
                if let Some(v) = font.math_variant_horizontal(gid, body.hb.width, self.size) {
                    accent_hb = self.glyph_atom(v, AtomClass::Ord, self.size, Some(ch)).hb;
                }
            }
        }
        let gap = self.scaled(60.0);
        // Glyph metrics count from the font baseline; an accent's ink usually
        // floats well above it.  Anchor the ink bottom, not the baseline.
        let mut shift_down = 0.0;
        let mut ink_height = accent_hb.height;
        if let Some(Item::GlyphRun {
            font, size, glyphs, ..
        }) = accent_hb.items.first()
        {
            if let Some(g) = glyphs.first() {
                let m = self.fonts.font(*font).metrics(g.gid, *size);
                shift_down = -m.y_min;
                ink_height = m.height - m.y_min;
            }
        }
        for item in &mut accent_hb.items {
            crate::display::shift_items(std::slice::from_mut(item), 0.0, shift_down);
        }
        accent_hb.height = ink_height;
        accent_hb.depth = 0.0;
        let y = body.hb.height + gap;
        let x = (body.hb.width - accent_hb.width) / 2.0;
        accent_hb.shift(x, y);
        let mut hb = body.hb;
        hb.height = hb.height.max(y + accent_hb.height);
        hb.items.extend(accent_hb.items);
        Atom::new(hb, AtomClass::Ord)
    }

    fn matrix(&mut self, kind: MatrixKind, rows: &[Vec<MathNode>], cols: &[ColumnAlign]) -> Atom {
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
        let colsep = self.scaled(500.0);
        let row_gap = self.scaled(300.0);
        let mut total_width = 0.0;
        for w in &widths {
            total_width += w + 2.0 * colsep;
        }
        let mut baseline = 0.0;
        let mut baselines = Vec::new();
        for r in 0..rows.len() {
            baselines.push(-baseline);
            baseline += heights[r].max(depths[r]) * 2.0 + row_gap;
        }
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
                x += widths[c] + 2.0 * colsep;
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
        let shift = axis - (top - bottom) / 2.0;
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
            let target = atom.hb.height + atom.hb.depth + self.scaled(100.0);
            let mut l = self.delimiter_hb(&left, target);
            let mut r = self.delimiter_hb(&right, target);
            let center = (atom.hb.height - atom.hb.depth) / 2.0;
            l.shift(0.0, center - (l.height - l.depth) / 2.0);
            let x = l.width;
            atom.hb.shift(x, 0.0);
            r.shift(x + atom.hb.width, center - (r.height - r.depth) / 2.0);
            let mut out = HB::new();
            out.width = x + atom.hb.width + r.width;
            out.height = l.height.max(atom.hb.height).max(r.height);
            out.depth = l.depth.max(atom.hb.depth).max(r.depth);
            out.items.extend(l.items);
            out.items.extend(atom.hb.items);
            out.items.extend(r.items);
            atom.hb = out;
        }
        atom
    }

    fn text_hb(&mut self, text: &str, size: Pt) -> HB {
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
                }],
            ));
        }
        hb
    }

    fn space_width(&self, space: MathSpace) -> Pt {
        let em = self.size;
        let mu = em / 18.0;
        match space {
            MathSpace::Thin => mu * 3.0,
            MathSpace::Medium => mu * 4.0,
            MathSpace::Thick => mu * 5.0,
            MathSpace::NegativeThin => -mu * 3.0,
            MathSpace::NegativeMedium => -mu * 4.0,
            MathSpace::NegativeThick => -mu * 5.0,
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
        MathNode::Text(_) => AtomClass::Ord,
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

fn spacing(left: AtomClass, right: AtomClass, style: MathStyle) -> f64 {
    if matches!(style, MathStyle::Script | MathStyle::ScriptScript) {
        // Scripts use a reduced inter-atom table but the same thin spaces.
    }
    use AtomClass::*;
    let table = |l: usize, r: usize| -> f64 {
        const TABLE: [[u8; 8]; 8] = [
            // Ord Op Bin Rel Open Close Punct Inner
            [0, 3, 4, 5, 0, 0, 0, 3],
            [3, 3, 4, 5, 0, 0, 0, 3],
            [4, 4, 0, 0, 4, 0, 0, 4],
            [5, 5, 0, 0, 5, 0, 0, 5],
            [0, 0, 0, 0, 0, 0, 0, 0],
            [0, 3, 4, 5, 0, 0, 0, 3],
            [3, 3, 3, 3, 3, 3, 3, 3],
            [3, 3, 4, 5, 3, 0, 3, 3],
        ];
        TABLE[l][r] as f64
    };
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
    table(idx(left), idx(right))
}
