use crate::font::FontId;
use crate::geom::Pt;
use std::sync::Arc;

#[derive(Clone, Debug, PartialEq)]
pub struct PositionedGlyph {
    pub gid: u16,
    pub x: Pt,
    pub y: Pt,
    pub advance: Pt,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Item {
    GlyphRun {
        font: FontId,
        size: Pt,
        x: Pt,
        y: Pt,
        glyphs: Vec<PositionedGlyph>,
        color: u32,
        link: Option<Arc<str>>,
        /// Horizontal text-matrix scale for microtype font expansion.
        hscale: f64,
    },
    Rule {
        x: Pt,
        y: Pt,
        width: Pt,
        height: Pt,
        color: u32,
    },
    Image {
        image: u64,
        x: Pt,
        y: Pt,
        width: Pt,
        height: Pt,
    },
    Line {
        x1: Pt,
        y1: Pt,
        x2: Pt,
        y2: Pt,
        thickness: Pt,
        color: u32,
    },
    Circle {
        x: Pt,
        y: Pt,
        diameter: Pt,
        color: u32,
        filled: bool,
    },
    /// A group of items rotated about `(x, y)`, measured in degrees.
    Rotated {
        x: Pt,
        y: Pt,
        angle: f64,
        items: Vec<Item>,
    },
    /// A hyperref-style link annotation rectangle in page coordinates,
    /// before pdfTeX's 1pt link margin is added.
    LinkBox {
        x1: Pt,
        y1: Pt,
        x2: Pt,
        y2: Pt,
        url: String,
    },
    Anchor {
        x: Pt,
        y: Pt,
        key: String,
    },
    /// A colour-stack boundary: pdfTeX emits the pushed colour and the
    /// restored colour and starts a new TJ array without leaving the text
    /// object.  pymupdf exposes this as a span boundary.
    TextBreak {
        tint: u32,
        restore: u32,
    },
}

pub(crate) fn shift_items(items: &mut [Item], dx: Pt, dy: Pt) {
    for item in items {
        match item {
            Item::GlyphRun { x, y, .. }
            | Item::Rule { x, y, .. }
            | Item::Image { x, y, .. }
            | Item::Circle { x, y, .. }
            | Item::Anchor { x, y, .. } => {
                *x += dx;
                *y += dy;
            }
            Item::Line { x1, y1, x2, y2, .. } => {
                *x1 += dx;
                *y1 += dy;
                *x2 += dx;
                *y2 += dy;
            }
            Item::Rotated { x, y, items, .. } => {
                *x += dx;
                *y += dy;
                shift_items(items, dx, dy);
            }
            Item::LinkBox { x1, y1, x2, y2, .. } => {
                *x1 += dx;
                *y1 += dy;
                *x2 += dx;
                *y2 += dy;
            }
            Item::TextBreak { .. } => {}
        }
    }
}

pub(crate) fn set_color_items(items: &mut [Item], color: u32) {
    for item in items {
        match item {
            Item::GlyphRun { color: c, .. }
            | Item::Rule { color: c, .. }
            | Item::Line { color: c, .. }
            | Item::Circle { color: c, .. } => *c = color,
            Item::Rotated { items, .. } => set_color_items(items, color),
            Item::Image { .. }
            | Item::Anchor { .. }
            | Item::LinkBox { .. }
            | Item::TextBreak { .. } => {}
        }
    }
}

pub(crate) fn scale_items(items: &mut [Item], factor: Pt) {
    for item in items {
        match item {
            Item::GlyphRun {
                size, x, y, glyphs, ..
            } => {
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
            Item::LinkBox { x1, y1, x2, y2, .. } => {
                *x1 *= factor;
                *y1 *= factor;
                *x2 *= factor;
                *y2 *= factor;
            }
            Item::Rotated { x, y, items, .. } => {
                *x *= factor;
                *y *= factor;
                scale_items(items, factor);
            }
            Item::Anchor { x, y, .. } => {
                *x *= factor;
                *y *= factor;
            }
            Item::TextBreak { .. } => {}
        }
    }
}

/// A horizontal box with its origin at the left end of the baseline.  Positive
/// y is up; `height` is above the baseline and `depth` below it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct HB {
    pub width: Pt,
    pub height: Pt,
    pub depth: Pt,
    pub items: Vec<Item>,
    /// Top-level math spacing glues inside this box, as
    /// `(x, stretch, shrink)`.  TeX leaves these glues at their natural
    /// width inside nested hboxes, but glues in the outermost math list
    /// participate in the paragraph line's justification.
    pub glue_slots: Vec<(Pt, Pt, Pt)>,
}

impl HB {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn from_items(width: Pt, height: Pt, depth: Pt, items: Vec<Item>) -> Self {
        Self {
            width,
            height,
            depth,
            items,
            glue_slots: Vec::new(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty() && self.width == 0.0
    }

    pub fn push(&mut self, item: Item) {
        self.items.push(item);
    }

    pub fn shift(&mut self, dx: Pt, dy: Pt) {
        for slot in &mut self.glue_slots {
            slot.0 += dx;
        }
        for item in &mut self.items {
            match item {
                Item::GlyphRun { x, y, .. } => {
                    *x += dx;
                    *y += dy;
                }
                Item::Rule { x, y, .. } | Item::Image { x, y, .. } => {
                    *x += dx;
                    *y += dy;
                }
                Item::Line { x1, y1, x2, y2, .. } => {
                    *x1 += dx;
                    *y1 += dy;
                    *x2 += dx;
                    *y2 += dy;
                }
                Item::Circle { x, y, .. } => {
                    *x += dx;
                    *y += dy;
                }
                Item::Rotated { x, y, items, .. } => {
                    *x += dx;
                    *y += dy;
                    shift_items(items, dx, dy);
                }
                Item::Anchor { x, y, .. } => {
                    *x += dx;
                    *y += dy;
                }
                Item::LinkBox { x1, y1, x2, y2, .. } => {
                    *x1 += dx;
                    *y1 += dy;
                    *x2 += dx;
                    *y2 += dy;
                }
                Item::TextBreak { .. } => {}
            }
        }
    }

    /// Concatenate horizontally, aligning baselines.
    pub fn hcat(mut self, mut other: HB) -> HB {
        let dx = self.width;
        other.shift(dx, 0.0);
        self.width += other.width;
        self.height = self.height.max(other.height);
        self.depth = self.depth.max(other.depth);
        self.items.extend(other.items);
        self.glue_slots.extend(other.glue_slots);
        self
    }

    pub fn append(&mut self, mut other: HB, dx: Pt) {
        other.shift(dx, 0.0);
        self.width = self.width.max(dx + other.width);
        self.height = self.height.max(other.height);
        self.depth = self.depth.max(other.depth);
        self.items.extend(other.items);
        self.glue_slots.extend(other.glue_slots);
    }

    pub fn set_link(&mut self, link: &Arc<str>) {
        for item in &mut self.items {
            if let Item::GlyphRun { link: l, .. } = item {
                *l = Some(link.clone());
            }
        }
    }

    pub fn set_color(&mut self, color: u32) {
        for item in &mut self.items {
            match item {
                Item::GlyphRun { color: c, .. }
                | Item::Rule { color: c, .. }
                | Item::Line { color: c, .. }
                | Item::Circle { color: c, .. } => *c = color,
                Item::Rotated { items, .. } => set_color_items(items, color),
                Item::Image { .. }
                | Item::Anchor { .. }
                | Item::LinkBox { .. }
                | Item::TextBreak { .. } => {}
            }
        }
    }

    /// Add a strut so a line has a consistent baseline distance.
    pub fn with_strut(mut self, height: Pt, depth: Pt) -> Self {
        self.height = self.height.max(height);
        self.depth = self.depth.max(depth);
        self
    }
}
