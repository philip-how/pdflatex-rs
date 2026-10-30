use crate::display::HB;
use crate::layout::{HeadingPlacement, Page, VNode};
use crate::paragraph::ParagraphLayout;
use std::collections::HashMap;
use std::rc::Rc;

/// Content-addressed layout memo shared by successive compiles.
///
/// Paragraphs are keyed by their fully resolved inline content, width, alignment
/// and typographic parameters.  An edit therefore misses only the paragraphs
/// whose rendered content changed; everything else is reused verbatim.
#[derive(Default)]
pub struct LayoutCache {
    paragraphs: HashMap<u64, Rc<ParagraphLayout>>,
    math: HashMap<u64, (Rc<HB>, f64)>,
    pages: HashMap<u64, Rc<Page>>,
    materials: HashMap<u64, Rc<CachedMaterial>>,
    pub hits: u64,
    pub misses: u64,
}

impl LayoutCache {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn clear(&mut self) {
        self.paragraphs.clear();
        self.math.clear();
        self.pages.clear();
        self.materials.clear();
    }

    pub fn paragraph(&mut self, key: u64) -> Option<Rc<ParagraphLayout>> {
        if let Some(v) = self.paragraphs.get(&key) {
            self.hits += 1;
            Some(v.clone())
        } else {
            self.misses += 1;
            None
        }
    }

    pub fn insert_paragraph(&mut self, key: u64, layout: Rc<ParagraphLayout>) {
        if self.paragraphs.len() > 16_384 {
            self.paragraphs.clear();
        }
        self.paragraphs.insert(key, layout);
    }

    pub fn math(&mut self, key: u64) -> Option<(Rc<HB>, f64)> {
        if let Some(v) = self.math.get(&key) {
            self.hits += 1;
            Some(v.clone())
        } else {
            self.misses += 1;
            None
        }
    }

    pub fn page(&mut self, key: u64) -> Option<Rc<Page>> {
        if let Some(v) = self.pages.get(&key) {
            self.hits += 1;
            Some(v.clone())
        } else {
            self.misses += 1;
            None
        }
    }

    pub(crate) fn material(&mut self, key: u64) -> Option<Rc<CachedMaterial>> {
        if let Some(v) = self.materials.get(&key) {
            self.hits += 1;
            Some(v.clone())
        } else {
            self.misses += 1;
            None
        }
    }

    pub(crate) fn insert_material(&mut self, key: u64, m: Rc<CachedMaterial>) {
        if self.materials.len() > 16_384 {
            self.materials.clear();
        }
        self.materials.insert(key, m);
    }

    pub fn insert_page(&mut self, key: u64, page: Rc<Page>) {
        if self.pages.len() > 4096 {
            self.pages.clear();
            self.materials.clear();
        }
        self.pages.insert(key, page);
    }

    pub fn insert_math(&mut self, key: u64, hb: Rc<HB>, start: f64) {
        if self.math.len() > 16_384 {
            self.math.clear();
        }
        self.math.insert(key, (hb, start));
    }

    pub fn entries(&self) -> usize {
        self.paragraphs.len() + self.math.len() + self.pages.len() + self.materials.len()
    }
}

#[derive(Clone, Debug)]
pub(crate) struct CachedMaterial {
    pub nodes: Vec<VNode>,
    pub headings: Vec<HeadingPlacement>,
    pub heading_count: usize,
}
