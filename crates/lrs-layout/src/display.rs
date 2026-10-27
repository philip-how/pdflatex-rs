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
    Anchor {
        x: Pt,
        y: Pt,
        key: String,
    },
}

/// A horizontal box with its origin at the left end of the baseline.  Positive
/// y is up; `height` is above the baseline and `depth` below it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct HB {
    pub width: Pt,
    pub height: Pt,
    pub depth: Pt,
    pub items: Vec<Item>,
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
        }
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty() && self.width == 0.0
    }

    pub fn push(&mut self, item: Item) {
        self.items.push(item);
    }

    pub fn shift(&mut self, dx: Pt, dy: Pt) {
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
                Item::Anchor { x, y, .. } => {
                    *x += dx;
                    *y += dy;
                }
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
        self
    }

    pub fn append(&mut self, mut other: HB, dx: Pt) {
        other.shift(dx, 0.0);
        self.width = self.width.max(dx + other.width);
        self.height = self.height.max(other.height);
        self.depth = self.depth.max(other.depth);
        self.items.extend(other.items);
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
                Item::GlyphRun { color: c, .. } | Item::Rule { color: c, .. } => *c = color,
                Item::Image { .. } | Item::Anchor { .. } => {}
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
