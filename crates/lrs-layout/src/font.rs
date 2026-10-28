use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct FontId(pub u16);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TextKey {
    pub family: crate::text::Family,
    pub bold: bool,
    pub italic: bool,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct GlyphMetrics {
    pub advance: f64,
    pub width: f64,
    /// Top of the ink above the baseline.
    pub height: f64,
    /// Bottom of the ink below the baseline (positive downward).
    pub depth: f64,
    /// Signed y of the ink bottom in the glyph's own coordinate system.
    pub y_min: f64,
    pub italic: f64,
    pub top_accent: f64,
}

#[derive(Clone, Copy, Debug)]
pub struct MathConstants {
    pub script_scale: f64,
    pub script_script_scale: f64,
    pub axis_height: f64,
    pub accent_base_height: f64,
    pub flattened_accent_base_height: f64,
    pub subscript_shift_down: f64,
    pub subscript_top_max: f64,
    pub superscript_shift_up: f64,
    pub superscript_shift_up_cramped: f64,
    pub superscript_bottom_min: f64,
    pub sub_superscript_gap_min: f64,
    pub space_after_script: f64,
    pub upper_limit_gap_min: f64,
    pub upper_limit_baseline_rise_min: f64,
    pub lower_limit_gap_min: f64,
    pub lower_limit_baseline_drop_min: f64,
    pub fraction_numerator_shift_up: f64,
    pub fraction_numerator_display_shift_up: f64,
    pub fraction_denominator_shift_down: f64,
    pub fraction_denominator_display_shift_down: f64,
    pub fraction_numerator_gap_min: f64,
    pub fraction_num_display_gap_min: f64,
    pub fraction_rule_thickness: f64,
    pub fraction_denominator_gap_min: f64,
    pub fraction_denom_display_gap_min: f64,
    pub overbar_vertical_gap: f64,
    pub overbar_rule_thickness: f64,
    pub overbar_extra_ascender: f64,
    pub underbar_vertical_gap: f64,
    pub underbar_rule_thickness: f64,
    pub underbar_extra_descender: f64,
    pub radical_vertical_gap: f64,
    pub radical_display_vertical_gap: f64,
    pub radical_rule_thickness: f64,
    pub radical_extra_ascender: f64,
    pub radical_kern_before_degree: f64,
    pub radical_kern_after_degree: f64,
    pub radical_degree_bottom_raise_percent: f64,
}

impl Default for MathConstants {
    fn default() -> Self {
        // Latin Modern MATH defaults, in font units per 1000 upem.
        Self {
            script_scale: 0.7,
            script_script_scale: 0.5,
            axis_height: 250.0,
            accent_base_height: 450.0,
            flattened_accent_base_height: 700.0,
            subscript_shift_down: 250.0,
            subscript_top_max: 450.0,
            superscript_shift_up: 413.0,
            superscript_shift_up_cramped: 363.0,
            superscript_bottom_min: 0.0,
            sub_superscript_gap_min: 40.0,
            space_after_script: 0.0,
            upper_limit_gap_min: 50.0,
            upper_limit_baseline_rise_min: 111.0,
            lower_limit_gap_min: 50.0,
            lower_limit_baseline_drop_min: 111.0,
            fraction_numerator_shift_up: 320.0,
            fraction_numerator_display_shift_up: 350.0,
            fraction_denominator_shift_down: 320.0,
            fraction_denominator_display_shift_down: 350.0,
            fraction_numerator_gap_min: 40.0,
            fraction_num_display_gap_min: 40.0,
            fraction_rule_thickness: 40.0,
            fraction_denominator_gap_min: 40.0,
            fraction_denom_display_gap_min: 40.0,
            overbar_vertical_gap: 80.0,
            overbar_rule_thickness: 50.0,
            overbar_extra_ascender: 80.0,
            underbar_vertical_gap: 80.0,
            underbar_rule_thickness: 50.0,
            underbar_extra_descender: 80.0,
            radical_vertical_gap: 50.0,
            radical_display_vertical_gap: 60.0,
            radical_rule_thickness: 40.0,
            radical_extra_ascender: 80.0,
            radical_kern_before_degree: 50.0,
            radical_kern_after_degree: 0.0,
            radical_degree_bottom_raise_percent: 60.0,
        }
    }
}

pub struct FontData {
    pub name: String,
    pub bytes: Arc<[u8]>,
    pub upem: f64,
    pub ascent: f64,
    pub descent: f64,
    pub cap_height: f64,
    pub x_height: f64,
    pub bbox: [f64; 4],
    pub italic_angle: f64,
    pub monospace: bool,
    pub math: Option<MathConstants>,
    /// A parsed rustybuzz face.  The font bytes live in an `Arc` allocation
    /// that is never moved or mutated, so the self-reference is stable.
    shaper: rustybuzz::Face<'static>,
    metrics_cache: RefCell<HashMap<u16, RawMetrics>>,
    glyph_cache: RefCell<HashMap<char, Option<u16>>>,
}

#[derive(Clone, Copy, Debug)]
struct RawMetrics {
    advance: f64,
    width: f64,
    height: f64,
    depth: f64,
    y_min: f64,
    italic: f64,
    top_accent: f64,
}

impl FontData {
    fn load(name: &str, bytes: &'static [u8]) -> Option<Self> {
        let face = ttf_parser::Face::parse(bytes, 0).ok()?;
        let upem = face.units_per_em() as f64;
        let os2 = face.tables().os2;
        let cap_height = os2
            .and_then(|t| t.capital_height())
            .map(|v| v as f64)
            .filter(|v| *v > 0.0)
            .unwrap_or(0.7 * upem);
        let x_height = os2
            .and_then(|t| t.x_height())
            .map(|v| v as f64)
            .filter(|v| *v > 0.0)
            .unwrap_or(0.45 * upem);
        let bbox = face.global_bounding_box();
        let math = face.tables().math.map(|table| {
            let mut c = MathConstants::default();
            if let Some(k) = table.constants {
                let v = |x: ttf_parser::math::MathValue| x.value as f64;
                c.script_scale = k.script_percent_scale_down() as f64 / 100.0;
                c.script_script_scale = k.script_script_percent_scale_down() as f64 / 100.0;
                c.axis_height = v(k.axis_height());
                c.accent_base_height = v(k.accent_base_height());
                c.flattened_accent_base_height = v(k.flattened_accent_base_height());
                c.subscript_shift_down = v(k.subscript_shift_down());
                c.subscript_top_max = v(k.subscript_top_max());
                c.superscript_shift_up = v(k.superscript_shift_up());
                c.superscript_shift_up_cramped = v(k.superscript_shift_up_cramped());
                c.superscript_bottom_min = v(k.superscript_bottom_min());
                c.sub_superscript_gap_min = v(k.sub_superscript_gap_min());
                c.space_after_script = v(k.space_after_script());
                c.upper_limit_gap_min = v(k.upper_limit_gap_min());
                c.upper_limit_baseline_rise_min = v(k.upper_limit_baseline_rise_min());
                c.lower_limit_gap_min = v(k.lower_limit_gap_min());
                c.lower_limit_baseline_drop_min = v(k.lower_limit_baseline_drop_min());
                c.fraction_numerator_shift_up = v(k.fraction_numerator_shift_up());
                c.fraction_numerator_display_shift_up =
                    v(k.fraction_numerator_display_style_shift_up());
                c.fraction_denominator_shift_down = v(k.fraction_denominator_shift_down());
                c.fraction_denominator_display_shift_down =
                    v(k.fraction_denominator_display_style_shift_down());
                c.fraction_numerator_gap_min = v(k.fraction_numerator_gap_min());
                c.fraction_num_display_gap_min = v(k.fraction_num_display_style_gap_min());
                c.fraction_rule_thickness = v(k.fraction_rule_thickness());
                c.fraction_denominator_gap_min = v(k.fraction_denominator_gap_min());
                c.fraction_denom_display_gap_min = v(k.fraction_denom_display_style_gap_min());
                c.overbar_vertical_gap = v(k.overbar_vertical_gap());
                c.overbar_rule_thickness = v(k.overbar_rule_thickness());
                c.overbar_extra_ascender = v(k.overbar_extra_ascender());
                c.underbar_vertical_gap = v(k.underbar_vertical_gap());
                c.underbar_rule_thickness = v(k.underbar_rule_thickness());
                c.underbar_extra_descender = v(k.underbar_extra_descender());
                c.radical_vertical_gap = v(k.radical_vertical_gap());
                c.radical_display_vertical_gap = v(k.radical_display_style_vertical_gap());
                c.radical_rule_thickness = v(k.radical_rule_thickness());
                c.radical_extra_ascender = v(k.radical_extra_ascender());
                c.radical_kern_before_degree = v(k.radical_kern_before_degree());
                c.radical_kern_after_degree = v(k.radical_kern_after_degree());
                c.radical_degree_bottom_raise_percent =
                    k.radical_degree_bottom_raise_percent() as f64;
            }
            c
        });
        let bytes: Arc<[u8]> = Arc::from(bytes);
        let shaper = rustybuzz::Face::from_slice(&bytes, 0)?;
        // SAFETY: `bytes` is an Arc allocation that is kept alive by the same
        // struct and is never mutated, so the borrowed slice remains valid for
        // the lifetime of the value.
        let shaper: rustybuzz::Face<'static> = unsafe { std::mem::transmute(shaper) };
        Some(Self {
            name: name.to_string(),
            bytes,
            upem,
            ascent: face.ascender() as f64,
            descent: face.descender() as f64,
            cap_height,
            x_height,
            bbox: [
                bbox.x_min as f64,
                bbox.y_min as f64,
                bbox.x_max as f64,
                bbox.y_max as f64,
            ],
            italic_angle: face.italic_angle() as f64,
            monospace: name.contains("Mono"),
            math,
            shaper,
            metrics_cache: RefCell::new(HashMap::new()),
            glyph_cache: RefCell::new(HashMap::new()),
        })
    }

    pub fn face(&self) -> ttf_parser::Face<'_> {
        ttf_parser::Face::parse(&self.bytes, 0).expect("bundled font must parse")
    }

    pub fn scale(&self, size: f64) -> f64 {
        size / self.upem
    }

    pub fn glyph_index(&self, ch: char) -> Option<u16> {
        if let Some(v) = self.glyph_cache.borrow().get(&ch) {
            return *v;
        }
        let face = self.face();
        let gid = face.glyph_index(ch).map(|g| g.0);
        self.glyph_cache.borrow_mut().insert(ch, gid);
        gid
    }

    fn raw_metrics(&self, gid: u16) -> RawMetrics {
        if let Some(v) = self.metrics_cache.borrow().get(&gid) {
            return *v;
        }
        let face = self.face();
        let g = ttf_parser::GlyphId(gid);
        let advance = face.glyph_hor_advance(g).unwrap_or(0) as f64;
        let (width, height, depth, y_min) = match face.glyph_bounding_box(g) {
            Some(bb) => (
                (bb.x_max - bb.x_min) as f64,
                bb.y_max as f64,
                (-bb.y_min).max(0) as f64,
                bb.y_min as f64,
            ),
            None => (0.0, 0.0, 0.0, 0.0),
        };
        let mut italic = 0.0;
        let mut top_accent = 0.0;
        if let Some(table) = face.tables().math {
            if let Some(info) = table.glyph_info {
                if let Some(ic) = info.italic_corrections {
                    if let Some(v) = ic.get(g) {
                        italic = v.value as f64;
                    }
                }
                if let Some(ta) = info.top_accent_attachments {
                    if let Some(v) = ta.get(g) {
                        top_accent = v.value as f64;
                    }
                }
            }
        }
        let m = RawMetrics {
            advance,
            width,
            height,
            depth,
            y_min,
            italic,
            top_accent,
        };
        self.metrics_cache.borrow_mut().insert(gid, m);
        m
    }

    pub fn advance(&self, gid: u16, size: f64) -> f64 {
        self.raw_metrics(gid).advance * self.scale(size)
    }

    pub fn metrics(&self, gid: u16, size: f64) -> GlyphMetrics {
        let m = self.raw_metrics(gid);
        let scale = self.scale(size);
        GlyphMetrics {
            advance: m.advance * scale,
            width: m.width * scale,
            height: m.height * scale,
            depth: m.depth * scale,
            y_min: m.y_min * scale,
            italic: m.italic * scale,
            top_accent: m.top_accent * scale,
        }
    }

    pub fn math_variant_vertical(&self, gid: u16, target: f64, size: f64) -> Option<u16> {
        let face = self.face();
        let table = face.tables().math?;
        let variants = table.variants?;
        let construction = variants
            .vertical_constructions
            .get(ttf_parser::GlyphId(gid))?;
        let target_units = target / self.scale(size);
        for variant in construction.variants {
            if variant.advance_measurement as f64 >= target_units {
                return Some(variant.variant_glyph.0);
            }
        }
        None
    }

    pub fn math_variant_horizontal(&self, gid: u16, target: f64, size: f64) -> Option<u16> {
        let face = self.face();
        let table = face.tables().math?;
        let variants = table.variants?;
        let construction = variants
            .horizontal_constructions
            .get(ttf_parser::GlyphId(gid))?;
        let target_units = target / self.scale(size);
        for variant in construction.variants {
            if variant.advance_measurement as f64 >= target_units {
                return Some(variant.variant_glyph.0);
            }
        }
        None
    }
}

/// All fonts used by a document.  Glyph->Unicode mappings are accumulated here
/// while shaping and later emitted in the PDF's ToUnicode CMaps.
pub struct FontBook {
    pub fonts: Vec<FontData>,
    text: HashMap<TextKey, FontId>,
    caps: FontId,
    math: FontId,
    serif12_regular: FontId,
    serif12_bold: FontId,
    serif12_italic: FontId,
    serif17_regular: FontId,
    fallbacks: HashMap<FontId, FontId>,
    pub used: RefCell<HashMap<FontId, BTreeMap<u16, String>>>,
    shape_cache: RefCell<HashMap<(FontId, u64), HashMap<String, Rc<ShapedRun>>>>,
}

const SERIF_REGULAR: &[u8] = include_bytes!("../../../assets/fonts/lmroman10-regular.ttf");
const SERIF_BOLD: &[u8] = include_bytes!("../../../assets/fonts/lmroman10-bold.ttf");
const SERIF_ITALIC: &[u8] = include_bytes!("../../../assets/fonts/lmroman10-italic.ttf");
const SERIF_BOLDITALIC: &[u8] = include_bytes!("../../../assets/fonts/lmroman10-bolditalic.ttf");
const SERIF12_REGULAR: &[u8] = include_bytes!("../../../assets/fonts/lmroman12-regular.ttf");
const SERIF12_BOLD: &[u8] = include_bytes!("../../../assets/fonts/lmroman12-bold.ttf");
const SERIF12_ITALIC: &[u8] = include_bytes!("../../../assets/fonts/lmroman12-italic.ttf");
const SERIF17_REGULAR: &[u8] = include_bytes!("../../../assets/fonts/lmroman17-regular.ttf");
const SANS_REGULAR: &[u8] = include_bytes!("../../../assets/fonts/lmsans10-regular.ttf");
const SANS_BOLD: &[u8] = include_bytes!("../../../assets/fonts/lmsans10-bold.ttf");
const SANS_OBLIQUE: &[u8] = include_bytes!("../../../assets/fonts/lmsans10-oblique.ttf");
const MONO_REGULAR: &[u8] = include_bytes!("../../../assets/fonts/lmmono10-regular.ttf");
const CAPS_REGULAR: &[u8] = include_bytes!("../../../assets/fonts/lmromancaps10-regular.ttf");
const MATH: &[u8] = include_bytes!("../../../assets/fonts/latinmodern-math.ttf");
const DEJAVU_SERIF: &[u8] = include_bytes!("../../../assets/fonts/DejaVuSerif.ttf");
const DEJAVU_SERIF_BOLD: &[u8] = include_bytes!("../../../assets/fonts/DejaVuSerif-Bold.ttf");
const DEJAVU_SANS: &[u8] = include_bytes!("../../../assets/fonts/DejaVuSans.ttf");
const DEJAVU_SANS_BOLD: &[u8] = include_bytes!("../../../assets/fonts/DejaVuSans-Bold.ttf");
const DEJAVU_MONO: &[u8] = include_bytes!("../../../assets/fonts/DejaVuSansMono.ttf");

impl FontBook {
    pub fn load_builtin() -> Self {
        let mut fonts = Vec::new();
        let mut push = |name: &str, bytes: &'static [u8]| -> FontId {
            let data = FontData::load(name, bytes)
                .unwrap_or_else(|| panic!("bundled font {name} failed to parse"));
            let id = FontId(fonts.len() as u16);
            fonts.push(data);
            id
        };
        let serif_regular = push("LM Roman 10", SERIF_REGULAR);
        let serif_bold = push("LM Roman 10 Bold", SERIF_BOLD);
        let serif_italic = push("LM Roman 10 Italic", SERIF_ITALIC);
        let serif_bolditalic = push("LM Roman 10 Bold Italic", SERIF_BOLDITALIC);
        let serif12_regular = push("LM Roman 12", SERIF12_REGULAR);
        let serif12_bold = push("LM Roman 12 Bold", SERIF12_BOLD);
        let serif12_italic = push("LM Roman 12 Italic", SERIF12_ITALIC);
        let serif17_regular = push("LM Roman 17", SERIF17_REGULAR);
        let sans_regular = push("LM Sans 10", SANS_REGULAR);
        let sans_bold = push("LM Sans 10 Bold", SANS_BOLD);
        let sans_italic = push("LM Sans 10 Oblique", SANS_OBLIQUE);
        let mono = push("LM Mono 10", MONO_REGULAR);
        let caps = push("LM Roman Caps 10", CAPS_REGULAR);
        let math = push("Latin Modern Math", MATH);
        let dv_serif = push("DejaVu Serif", DEJAVU_SERIF);
        let dv_serif_bold = push("DejaVu Serif Bold", DEJAVU_SERIF_BOLD);
        let dv_sans = push("DejaVu Sans", DEJAVU_SANS);
        let dv_sans_bold = push("DejaVu Sans Bold", DEJAVU_SANS_BOLD);
        let dv_mono = push("DejaVu Sans Mono", DEJAVU_MONO);
        let mut text = HashMap::new();
        use crate::text::Family;
        for (family, bold, italic, id) in [
            (Family::Serif, false, false, serif_regular),
            (Family::Serif, true, false, serif_bold),
            (Family::Serif, false, true, serif_italic),
            (Family::Serif, true, true, serif_bolditalic),
            (Family::Sans, false, false, sans_regular),
            (Family::Sans, true, false, sans_bold),
            (Family::Sans, false, true, sans_italic),
            (Family::Sans, true, true, sans_bold),
            (Family::Mono, false, false, mono),
            (Family::Mono, true, false, mono),
            (Family::Mono, false, true, mono),
            (Family::Mono, true, true, mono),
        ] {
            text.insert(
                TextKey {
                    family,
                    bold,
                    italic,
                },
                id,
            );
        }
        let mut fallbacks = HashMap::new();
        fallbacks.insert(serif12_regular, dv_serif);
        fallbacks.insert(serif12_bold, dv_serif_bold);
        fallbacks.insert(serif12_italic, dv_serif);
        fallbacks.insert(serif17_regular, dv_serif);
        fallbacks.insert(serif_regular, dv_serif);
        fallbacks.insert(serif_bold, dv_serif_bold);
        fallbacks.insert(serif_italic, dv_serif);
        fallbacks.insert(serif_bolditalic, dv_serif_bold);
        fallbacks.insert(sans_regular, dv_sans);
        fallbacks.insert(sans_bold, dv_sans_bold);
        fallbacks.insert(sans_italic, dv_sans);
        fallbacks.insert(mono, dv_mono);
        fallbacks.insert(caps, dv_serif);
        fallbacks.insert(math, dv_serif);
        Self {
            fonts,
            text,
            caps,
            math,
            serif12_regular,
            serif12_bold,
            serif12_italic,
            serif17_regular,
            fallbacks,
            used: RefCell::new(HashMap::new()),
            shape_cache: RefCell::new(HashMap::new()),
        }
    }

    pub fn font(&self, id: FontId) -> &FontData {
        &self.fonts[id.0 as usize]
    }

    pub fn text_font(&self, key: TextKey) -> FontId {
        self.text[&key]
    }

    pub fn text_font_sized(&self, key: TextKey, size: f64) -> FontId {
        if key.family == crate::text::Family::Serif {
            if size >= 16.0 && !key.bold && !key.italic {
                return self.serif17_regular;
            }
            if size >= 11.5 {
                return match (key.bold, key.italic) {
                    (true, _) => self.serif12_bold,
                    (false, true) => self.serif12_italic,
                    (false, false) => self.serif12_regular,
                };
            }
        }
        self.text[&key]
    }

    pub fn caps_font(&self) -> FontId {
        self.caps
    }

    pub fn math_font(&self) -> FontId {
        self.math
    }

    pub fn fallback(&self, font: FontId) -> FontId {
        self.fallbacks.get(&font).copied().unwrap_or(font)
    }

    pub fn glyph(&self, font: FontId, ch: char) -> Option<u16> {
        self.font(font).glyph_index(ch)
    }

    /// Split a string into runs that the primary font can render, using the
    /// style-matched DejaVu fallback for missing scripts (Greek, Cyrillic, …).
    pub fn shape_runs(&self, font: FontId, size: f64, text: &str) -> Vec<(FontId, Rc<ShapedRun>)> {
        if text.is_empty() {
            return Vec::new();
        }
        if text.is_ascii() {
            return vec![(font, self.shape(font, size, text))];
        }
        let fallback = self.fallback(font);
        let mut runs: Vec<(usize, usize, FontId)> = Vec::new();
        let mut start = 0usize;
        let mut current = font;
        for (idx, ch) in text.char_indices() {
            let want = if self.font(font).glyph_index(ch).is_some() {
                font
            } else if self.font(fallback).glyph_index(ch).is_some() {
                fallback
            } else {
                font
            };
            if idx == 0 {
                current = want;
            } else if want != current {
                runs.push((start, idx, current));
                start = idx;
                current = want;
            }
        }
        runs.push((start, text.len(), current));
        runs.into_iter()
            .filter_map(|(a, b, f)| {
                text.get(a..b)
                    .filter(|s| !s.is_empty())
                    .map(|s| (f, self.shape(f, size, s)))
            })
            .collect()
    }

    pub fn text_key_for(&self, family: crate::text::Family, bold: bool, italic: bool) -> TextKey {
        TextKey {
            family,
            bold,
            italic,
        }
    }

    pub fn record_unicode(&self, font: FontId, gid: u16, text: &str) {
        let mut used = self.used.borrow_mut();
        let entry = used.entry(font).or_default();
        entry.entry(gid).or_insert_with(|| text.to_string());
    }

    /// Shape a text run with rustybuzz, memoising words and fragments.  Reused
    /// runs are extremely common in prose (and in incremental edits).
    pub fn shape(&self, font: FontId, size: f64, text: &str) -> Rc<ShapedRun> {
        let key = (font, size.to_bits());
        if let Some(map) = self.shape_cache.borrow().get(&key) {
            if let Some(run) = map.get(text) {
                return run.clone();
            }
        }
        let run = Rc::new(self.shape_uncached(font, size, text));
        let mut cache = self.shape_cache.borrow_mut();
        let map = cache.entry(key).or_default();
        if map.len() > 32_768 {
            map.clear();
        }
        map.insert(text.to_string(), run.clone());
        run
    }

    fn shape_uncached(&self, font: FontId, size: f64, text: &str) -> ShapedRun {
        let data = self.font(font);
        let mut buffer = rustybuzz::UnicodeBuffer::new();
        buffer.push_str(text);
        buffer.set_direction(rustybuzz::Direction::LeftToRight);
        let glyphs = rustybuzz::shape(&data.shaper, &[], buffer);
        let infos = glyphs.glyph_infos();
        let positions = glyphs.glyph_positions();
        let scale = data.scale(size);
        let mut out = Vec::with_capacity(infos.len());
        let clusters: Vec<u32> = infos.iter().map(|i| i.cluster).collect();
        let mut width = 0.0;
        let mut height: f64 = 0.0;
        let mut depth: f64 = 0.0;
        for (idx, (info, pos)) in infos.iter().zip(positions).enumerate() {
            let gid = info.glyph_id as u16;
            let advance = pos.x_advance as f64 * scale;
            let x_offset = pos.x_offset as f64 * scale;
            let y_offset = pos.y_offset as f64 * scale;
            let cluster_start = info.cluster as usize;
            let cluster_end = clusters
                .iter()
                .skip(idx + 1)
                .map(|c| *c as usize)
                .find(|c| *c > cluster_start)
                .unwrap_or(text.len());
            if let Some(sub) = text.get(cluster_start..cluster_end) {
                self.record_unicode(font, gid, sub);
            }
            let gm = data.metrics(gid, size);
            height = height.max(gm.height + y_offset.abs());
            depth = depth.max(gm.depth);
            width += advance;
            out.push(ShapedGlyph {
                gid,
                advance,
                x_offset,
                y_offset,
                cluster: info.cluster,
            });
        }
        ShapedRun {
            width,
            height,
            depth,
            glyphs: out,
            font,
            size,
        }
    }
}

#[derive(Clone, Debug)]
pub struct ShapedGlyph {
    pub gid: u16,
    pub advance: f64,
    pub x_offset: f64,
    pub y_offset: f64,
    pub cluster: u32,
}

#[derive(Clone, Debug)]
pub struct ShapedRun {
    pub width: f64,
    pub height: f64,
    pub depth: f64,
    pub glyphs: Vec<ShapedGlyph>,
    pub font: FontId,
    pub size: f64,
}

impl ShapedRun {
    pub fn is_empty(&self) -> bool {
        self.glyphs.is_empty() || self.width <= 0.0
    }
}
