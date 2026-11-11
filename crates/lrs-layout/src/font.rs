use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;
use std::sync::Arc;

use crate::Pt;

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

// Per-glyph italic corrections from the Latin Modern TFM files.  The TTF
// programs carry no italic correction, but TeX's \/ uses the
// character's TFM correction, so keep the metrics here.
const LMRI10_IC: &[(char, f64)] = &[
    (' ', 0.024574),
    ('!', 0.095610),
    ('"', 0.076660),
    ('#', 0.037944),
    ('$', 0.109419),
    ('%', 0.055539),
    ('&', 0.065463),
    ('\'', 0.093778),
    ('(', 0.135221),
    (')', 0.000890),
    ('*', 0.099666),
    ('+', 0.012499),
    ('-', 0.008349),
    ('/', 0.132872),
    ('0', 0.135221),
    ('1', 0.135221),
    ('2', 0.135221),
    ('3', 0.135221),
    ('4', 0.135221),
    ('5', 0.135221),
    ('6', 0.135221),
    ('7', 0.135221),
    ('8', 0.135221),
    ('9', 0.135221),
    (':', 0.024574),
    (';', 0.024574),
    ('<', 0.074849),
    ('=', 0.037944),
    ('>', 0.008349),
    ('?', 0.067166),
    ('@', 0.049611),
    ('B', 0.057777),
    ('C', 0.124499),
    ('D', 0.047735),
    ('E', 0.092157),
    ('F', 0.105814),
    ('G', 0.065463),
    ('H', 0.137166),
    ('I', 0.143225),
    ('J', 0.124499),
    ('K', 0.118338),
    ('L', 0.024574),
    ('M', 0.132872),
    ('N', 0.137166),
    ('O', 0.049611),
    ('P', 0.078944),
    ('Q', 0.049611),
    ('R', 0.020887),
    ('S', 0.097853),
    ('T', 0.118338),
    ('U', 0.137166),
    ('V', 0.152666),
    ('W', 0.152666),
    ('X', 0.109419),
    ('Y', 0.158278),
    ('Z', 0.118338),
    ('[', 0.167111),
    (']', 0.080760),
    ('^', 0.179222),
    ('_', 0.012499),
    ('`', 0.080760),
    ('a', 0.041611),
    ('b', 0.026222),
    ('c', 0.037944),
    ('d', 0.076660),
    ('e', 0.035777),
    ('f', 0.172777),
    ('g', 0.055539),
    ('h', 0.051832),
    ('i', 0.078944),
    ('j', 0.078944),
    ('k', 0.070105),
    ('l', 0.078944),
    ('m', 0.051832),
    ('n', 0.051832),
    ('o', 0.026222),
    ('p', 0.026222),
    ('q', 0.065463),
    ('r', 0.095610),
    ('s', 0.037944),
    ('t', 0.068666),
    ('u', 0.051832),
    ('v', 0.060165),
    ('w', 0.060165),
    ('x', 0.082500),
    ('y', 0.057777),
    ('z', 0.082500),
    ('{', 0.140409),
    ('|', 0.092157),
    ('}', 0.018358),
    ('~', 0.099666),
];

const LMRI12_IC: &[(char, f64)] = &[
    (' ', 0.024674),
    ('!', 0.093277),
    ('"', 0.078278),
    ('#', 0.036563),
    ('$', 0.111896),
    ('%', 0.059563),
    ('&', 0.068278),
    ('\'', 0.093277),
    ('(', 0.136930),
    (')', 0.002778),
    ('*', 0.101277),
    ('+', 0.013778),
    ('-', 0.009171),
    ('/', 0.135445),
    ('0', 0.135445),
    ('1', 0.135445),
    ('2', 0.135445),
    ('3', 0.135445),
    ('4', 0.135445),
    ('5', 0.135445),
    ('6', 0.135445),
    ('7', 0.135445),
    ('8', 0.135445),
    ('9', 0.135445),
    (':', 0.023309),
    (';', 0.023309),
    ('<', 0.072376),
    ('=', 0.036563),
    ('>', 0.009171),
    ('?', 0.070277),
    ('@', 0.052278),
    ('B', 0.059563),
    ('C', 0.124778),
    ('D', 0.048500),
    ('E', 0.095708),
    ('F', 0.107063),
    ('G', 0.068278),
    ('H', 0.131249),
    ('I', 0.135445),
    ('J', 0.122264),
    ('K', 0.120277),
    ('L', 0.024674),
    ('M', 0.127847),
    ('N', 0.131249),
    ('O', 0.050279),
    ('P', 0.080979),
    ('Q', 0.050279),
    ('R', 0.021564),
    ('S', 0.101277),
    ('T', 0.120277),
    ('U', 0.131249),
    ('V', 0.153347),
    ('W', 0.153347),
    ('X', 0.111896),
    ('Y', 0.160916),
    ('Z', 0.120277),
    ('[', 0.167588),
    (']', 0.080979),
    ('^', 0.179500),
    ('_', 0.011361),
    ('`', 0.082278),
    ('a', 0.041278),
    ('b', 0.026778),
    ('c', 0.039277),
    ('d', 0.078278),
    ('e', 0.034778),
    ('f', 0.173368),
    ('g', 0.055778),
    ('h', 0.050279),
    ('i', 0.078278),
    ('j', 0.078278),
    ('k', 0.072376),
    ('l', 0.078278),
    ('m', 0.050279),
    ('n', 0.050279),
    ('o', 0.024674),
    ('p', 0.026778),
    ('q', 0.064027),
    ('r', 0.095708),
    ('s', 0.039277),
    ('t', 0.068278),
    ('u', 0.050279),
    ('v', 0.061931),
    ('w', 0.061931),
    ('x', 0.082278),
    ('y', 0.058277),
    ('z', 0.083778),
    ('{', 0.140416),
    ('|', 0.091212),
    ('}', 0.017787),
    ('~', 0.099223),
];

const LMBXI10_IC: &[(char, f64)] = &[
    (' ', 0.012907),
    ('!', 0.071777),
    ('"', 0.068921),
    ('#', 0.027473),
    ('$', 0.098104),
    ('%', 0.028786),
    ('&', 0.038732),
    ('\'', 0.087598),
    ('(', 0.121445),
    ('*', 0.084755),
    ('+', 0.000783),
    ('-', 0.000783),
    ('/', 0.117673),
    ('0', 0.131752),
    ('1', 0.131752),
    ('2', 0.131752),
    ('3', 0.131752),
    ('4', 0.131752),
    ('5', 0.131752),
    ('6', 0.131752),
    ('7', 0.131752),
    ('8', 0.131752),
    ('9', 0.131752),
    (':', 0.018282),
    (';', 0.018282),
    ('<', 0.070009),
    ('=', 0.028786),
    ('?', 0.050336),
    ('@', 0.038732),
    ('B', 0.042111),
    ('C', 0.109835),
    ('D', 0.037111),
    ('E', 0.076666),
    ('F', 0.090564),
    ('G', 0.040087),
    ('H', 0.135118),
    ('I', 0.141444),
    ('J', 0.108002),
    ('K', 0.104838),
    ('L', 0.016833),
    ('M', 0.135118),
    ('N', 0.135118),
    ('O', 0.037111),
    ('P', 0.065119),
    ('Q', 0.037111),
    ('R', 0.018282),
    ('S', 0.080778),
    ('T', 0.103119),
    ('U', 0.135118),
    ('V', 0.141444),
    ('W', 0.141444),
    ('X', 0.088896),
    ('Y', 0.147234),
    ('Z', 0.104838),
    ('[', 0.156944),
    (']', 0.063113),
    ('^', 0.179222),
    ('_', 0.025037),
    ('`', 0.065119),
    ('a', 0.051672),
    ('b', 0.032115),
    ('c', 0.032115),
    ('d', 0.071777),
    ('e', 0.032115),
    ('f', 0.165547),
    ('g', 0.058560),
    ('h', 0.061668),
    ('i', 0.076666),
    ('j', 0.076666),
    ('k', 0.061668),
    ('l', 0.071777),
    ('m', 0.061668),
    ('n', 0.061668),
    ('o', 0.032115),
    ('p', 0.032115),
    ('q', 0.068921),
    ('r', 0.087598),
    ('s', 0.027473),
    ('t', 0.061668),
    ('u', 0.061668),
    ('v', 0.050336),
    ('w', 0.050336),
    ('x', 0.071777),
    ('y', 0.061668),
    ('z', 0.076666),
    ('{', 0.133122),
    ('|', 0.079142),
    ('}', 0.012907),
    ('~', 0.099611),
];

const LMSSO10_IC: &[(char, f64)] = &[
    (' ', 0.032364),
    ('!', 0.057722),
    ('"', 0.079222),
    ('#', 0.045377),
    ('$', 0.092888),
    ('%', 0.008403),
    ('&', 0.015994),
    ('\'', 0.077388),
    ('(', 0.130610),
    (')', 0.022122),
    ('*', 0.095055),
    ('+', 0.023993),
    ('-', 0.023993),
    ('/', 0.125818),
    ('0', 0.110837),
    ('1', 0.110837),
    ('2', 0.110837),
    ('3', 0.110837),
    ('4', 0.110837),
    ('5', 0.110837),
    ('6', 0.110837),
    ('7', 0.110837),
    ('8', 0.110837),
    ('9', 0.110837),
    (':', 0.023993),
    (';', 0.023993),
    ('<', 0.056114),
    ('=', 0.045377),
    ('?', 0.091444),
    ('@', 0.067162),
    ('B', 0.057722),
    ('C', 0.107222),
    ('D', 0.052821),
    ('E', 0.118334),
    ('F', 0.130610),
    ('G', 0.089666),
    ('H', 0.081209),
    ('I', 0.081209),
    ('J', 0.091444),
    ('K', 0.118334),
    ('M', 0.075499),
    ('N', 0.079222),
    ('O', 0.054285),
    ('P', 0.079222),
    ('Q', 0.054285),
    ('R', 0.081209),
    ('S', 0.079222),
    ('T', 0.137222),
    ('U', 0.081209),
    ('V', 0.161112),
    ('W', 0.159610),
    ('X', 0.118334),
    ('Y', 0.172112),
    ('Z', 0.118334),
    ('[', 0.163889),
    (']', 0.083110),
    ('^', 0.157222),
    ('_', 0.010111),
    ('`', 0.077388),
    ('a', 0.022122),
    ('b', 0.045377),
    ('c', 0.083110),
    ('d', 0.092888),
    ('e', 0.054285),
    ('f', 0.216833),
    ('g', 0.098917),
    ('h', 0.015994),
    ('i', 0.091444),
    ('j', 0.084111),
    ('k', 0.081209),
    ('l', 0.092888),
    ('m', 0.015994),
    ('n', 0.015994),
    ('o', 0.049825),
    ('p', 0.045377),
    ('q', 0.042610),
    ('r', 0.110837),
    ('s', 0.079222),
    ('t', 0.077388),
    ('u', 0.040111),
    ('v', 0.107222),
    ('w', 0.107222),
    ('x', 0.104444),
    ('y', 0.107222),
    ('z', 0.086917),
    ('{', 0.112569),
    ('|', 0.064130),
    ('}', 0.008403),
    ('~', 0.089666),
];

#[derive(Clone, Copy)]
pub struct Type1Source {
    pub pfb: &'static [u8],
    pub afm: &'static [u8],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SerifFont {
    LatinModern,
    Times,
    ComputerModern,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MetricsFamily {
    None,
    Regular,
    Bold,
    Italic,
    BoldItalic,
    Sans,
    SansBold,
    SansOblique,
    Mono,
    Caps,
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
    /// Italic correction per character, in em.
    pub italic_corrections: &'static [(char, f64)],
    /// Latin Modern TFM family used for TeX-exact advances.
    pub metrics: MetricsFamily,
    /// Explicit TFM name for faces that are not selected by MetricsFamily
    /// (the Type1 math families).
    pub tfm_name: Option<&'static str>,
    /// Advance in em units for glyphs shaped from TFM metrics.
    pub tfm_widths: RefCell<HashMap<u16, f32>>,
    /// Type1 program + AFM metrics when the face has a pdfTeX-compatible
    /// embedding.
    pub type1: Option<Type1Source>,
    /// T1 (Cork) code for each shaped glyph id.
    pub t1_codes: RefCell<HashMap<u16, u8>>,
    /// Type1 encoding name per slot and reverse map, for math fonts.
    pub glyph_names: Vec<Option<String>>,
    pub name_to_code: HashMap<String, u8>,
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

fn math_alias(ch: char) -> Option<&'static str> {
    Some(match ch {
        '\u{03f5}' => "epsilon1",
        '\u{03b5}' => "epsilon",
        '\u{00b7}' => "periodcentered",
        '\u{0302}' => "hatwide",
        '\u{22a4}' => "latticetop",
        '\u{2016}' => "bardbl",
        '\u{2211}' => "summationtext",
        '\u{220f}' => "producttext",
        '\u{2210}' => "coproducttext",
        '\u{222b}' => "integraltext",
        '\u{222c}' | '\u{222d}' | '\u{222e}' => "integraltext",
        '\u{22c3}' => "uniontext",
        '\u{22c2}' => "intersectiontext",
        '\u{22c0}' => "logicalandtext",
        '\u{22c1}' => "logicalortext",
        '\u{221a}' => "radical",
        '\u{2212}' => "minus",
        '\u{2260}' => "notequal",
        '\u{2282}' => "propersubset",
        '\u{2202}' => "partialdiff",
        '\u{2026}' => "ellipsis",
        '\u{211d}' => "R",
        '\u{2102}' => "C",
        '\u{2115}' => "N",
        '\u{211a}' => "Q",
        '\u{2124}' => "Z",
        '\u{210d}' => "H",
        '\u{2119}' => "P",
        _ => return None,
    })
}

fn tex_encoding_maps(names: &[&'static str; 256]) -> (Vec<Option<String>>, HashMap<String, u8>) {
    let mut forward = Vec::with_capacity(256);
    let mut reverse = HashMap::new();
    for (code, name) in names.iter().enumerate() {
        forward.push(Some((*name).to_string()));
        reverse.insert((*name).to_string(), code as u8);
    }
    (forward, reverse)
}

fn parse_afm_encoding(bytes: &[u8]) -> (Vec<Option<String>>, HashMap<String, u8>) {
    let mut names = vec![None; 256];
    let mut reverse = HashMap::new();
    if let Ok(text) = std::str::from_utf8(bytes) {
        for line in text.lines() {
            let line = line.trim();
            let Some(rest) = line.strip_prefix("C ") else {
                continue;
            };
            let mut code = None;
            let mut name = None;
            for (i, field) in rest.split(';').enumerate() {
                let field = field.trim();
                if i == 0 {
                    code = field.parse::<u16>().ok();
                } else if let Some(v) = field.strip_prefix("N ") {
                    name = Some(v.trim().to_string());
                }
            }
            if let (Some(c), Some(n)) = (code, name) {
                if c < 256 {
                    names[c as usize] = Some(n.clone());
                    reverse.insert(n, c as u8);
                }
            }
        }
    }
    (names, reverse)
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
            italic_corrections: &[],
            metrics: MetricsFamily::None,
            tfm_name: None,
            tfm_widths: RefCell::new(HashMap::new()),
            type1: None,
            t1_codes: RefCell::new(HashMap::new()),
            glyph_names: Vec::new(),
            name_to_code: HashMap::new(),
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

    /// Advance used by the PDF font's /W array, in em units rounded to the
    /// same 0.1/1000 precision pdfTeX writes.
    pub fn pdf_width(&self, gid: u16) -> f64 {
        if let Some(w) = self.tfm_widths.borrow().get(&gid) {
            return (*w as f64 * 1000.0 * 10.0).round() / 10.0 / 1000.0;
        }
        self.raw_metrics(gid).advance / self.upem
    }

    /// Advance a PDF viewer will use for this glyph, including the rounding
    /// in the /W array.
    pub fn pdf_advance(&self, gid: u16, size: f64) -> f64 {
        self.pdf_width(gid) * size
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
/// One Type 1 glyph located by its TFM slot, with TeX metrics.
pub struct Type1Slot {
    pub font: FontId,
    pub key: u16,
    pub width: f64,
    pub height: f64,
    pub depth: f64,
    pub italic: f64,
    pub text: String,
}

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
    sized: HashMap<(crate::text::Family, bool, bool, u16), FontId>,
    times_serif: HashMap<(bool, bool), FontId>,
    times_sans: HashMap<(bool, bool), FontId>,
    cm_sized: HashMap<(crate::text::Family, bool, bool, u16), FontId>,
    serif_font: SerifFont,
    nimbus_sans: bool,
    math_italic: HashMap<u16, FontId>,
    math_symbols: HashMap<u16, FontId>,
    math_extension: Option<FontId>,
    cm_math_italic: HashMap<u16, FontId>,
    cm_math_symbols: HashMap<u16, FontId>,
    cm_math_extension: Option<FontId>,
    cm_bold_italic: HashMap<u16, FontId>,
    cm_caps: Option<FontId>,
    cm_symbols: Option<FontId>,
    cm_slanted: Option<FontId>,
    times_mono: FontId,
    cm_mono: FontId,
    math_bb: Option<FontId>,
    line10: FontId,
    lcircle10: FontId,
    tfms: HashMap<&'static str, crate::tfm::Tfm>,
    /// Use OT1 (rm-*) metrics instead of T1 (ec-*) metrics.
    pub ot1: bool,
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
const SERIF5_REGULAR: &[u8] = include_bytes!("../../../assets/fonts/lmroman5-regular.ttf");
const SERIF6_REGULAR: &[u8] = include_bytes!("../../../assets/fonts/lmroman6-regular.ttf");
const SERIF7_REGULAR: &[u8] = include_bytes!("../../../assets/fonts/lmroman7-regular.ttf");
const SERIF8_REGULAR: &[u8] = include_bytes!("../../../assets/fonts/lmroman8-regular.ttf");
const SERIF9_REGULAR: &[u8] = include_bytes!("../../../assets/fonts/lmroman9-regular.ttf");
const SERIF5_BOLD: &[u8] = include_bytes!("../../../assets/fonts/lmroman5-bold.ttf");
const SERIF6_BOLD: &[u8] = include_bytes!("../../../assets/fonts/lmroman6-bold.ttf");
const SERIF7_BOLD: &[u8] = include_bytes!("../../../assets/fonts/lmroman7-bold.ttf");
const SERIF8_BOLD: &[u8] = include_bytes!("../../../assets/fonts/lmroman8-bold.ttf");
const SERIF9_BOLD: &[u8] = include_bytes!("../../../assets/fonts/lmroman9-bold.ttf");
const SERIF7_ITALIC: &[u8] = include_bytes!("../../../assets/fonts/lmroman7-italic.ttf");
const SERIF8_ITALIC: &[u8] = include_bytes!("../../../assets/fonts/lmroman8-italic.ttf");
const SERIF9_ITALIC: &[u8] = include_bytes!("../../../assets/fonts/lmroman9-italic.ttf");
const SANS8_REGULAR: &[u8] = include_bytes!("../../../assets/fonts/lmsans8-regular.ttf");
const SANS9_REGULAR: &[u8] = include_bytes!("../../../assets/fonts/lmsans9-regular.ttf");
const SANS12_REGULAR: &[u8] = include_bytes!("../../../assets/fonts/lmsans12-regular.ttf");
const SANS17_REGULAR: &[u8] = include_bytes!("../../../assets/fonts/lmsans17-regular.ttf");
const SANS8_OBLIQUE: &[u8] = include_bytes!("../../../assets/fonts/lmsans8-oblique.ttf");
const SANS9_OBLIQUE: &[u8] = include_bytes!("../../../assets/fonts/lmsans9-oblique.ttf");
const SANS12_OBLIQUE: &[u8] = include_bytes!("../../../assets/fonts/lmsans12-oblique.ttf");
const SANS17_OBLIQUE: &[u8] = include_bytes!("../../../assets/fonts/lmsans17-oblique.ttf");
const MONO8_REGULAR: &[u8] = include_bytes!("../../../assets/fonts/lmmono8-regular.ttf");
const MONO9_REGULAR: &[u8] = include_bytes!("../../../assets/fonts/lmmono9-regular.ttf");
const MONO12_REGULAR: &[u8] = include_bytes!("../../../assets/fonts/lmmono12-regular.ttf");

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
        macro_rules! push {
            ($name:expr, $bytes:expr) => {{
                let data = FontData::load($name, $bytes)
                    .unwrap_or_else(|| panic!("bundled font {} failed to parse", $name));
                let id = FontId(fonts.len() as u16);
                fonts.push(data);
                id
            }};
        }
        use crate::text::Family;
        let mut sized: HashMap<(Family, bool, bool, u16), FontId> = HashMap::new();
        macro_rules! add_sized {
            ($family:expr, $bold:expr, $italic:expr, $design:literal, $name:literal, $file:literal) => {{
                let id = push!(
                    $name,
                    include_bytes!(concat!("../../../assets/fonts/", $file))
                );
                sized.insert(($family, $bold, $italic, $design), id);
                id
            }};
        }
        add_sized!(
            Family::Serif,
            false,
            false,
            5,
            "LM Roman 5",
            "lmroman5-regular.ttf"
        );
        add_sized!(
            Family::Serif,
            false,
            false,
            6,
            "LM Roman 6",
            "lmroman6-regular.ttf"
        );
        add_sized!(
            Family::Serif,
            false,
            false,
            7,
            "LM Roman 7",
            "lmroman7-regular.ttf"
        );
        add_sized!(
            Family::Serif,
            false,
            false,
            8,
            "LM Roman 8",
            "lmroman8-regular.ttf"
        );
        add_sized!(
            Family::Serif,
            false,
            false,
            9,
            "LM Roman 9",
            "lmroman9-regular.ttf"
        );
        let serif_regular = add_sized!(
            Family::Serif,
            false,
            false,
            10,
            "LM Roman 10",
            "lmroman10-regular.ttf"
        );
        let serif12_regular = add_sized!(
            Family::Serif,
            false,
            false,
            12,
            "LM Roman 12",
            "lmroman12-regular.ttf"
        );
        let serif17_regular = add_sized!(
            Family::Serif,
            false,
            false,
            17,
            "LM Roman 17",
            "lmroman17-regular.ttf"
        );
        add_sized!(
            Family::Serif,
            true,
            false,
            5,
            "LM Roman 5 Bold",
            "lmroman5-bold.ttf"
        );
        add_sized!(
            Family::Serif,
            true,
            false,
            6,
            "LM Roman 6 Bold",
            "lmroman6-bold.ttf"
        );
        add_sized!(
            Family::Serif,
            true,
            false,
            7,
            "LM Roman 7 Bold",
            "lmroman7-bold.ttf"
        );
        add_sized!(
            Family::Serif,
            true,
            false,
            8,
            "LM Roman 8 Bold",
            "lmroman8-bold.ttf"
        );
        add_sized!(
            Family::Serif,
            true,
            false,
            9,
            "LM Roman 9 Bold",
            "lmroman9-bold.ttf"
        );
        let serif_bold = add_sized!(
            Family::Serif,
            true,
            false,
            10,
            "LM Roman 10 Bold",
            "lmroman10-bold.ttf"
        );
        let serif12_bold = add_sized!(
            Family::Serif,
            true,
            false,
            12,
            "LM Roman 12 Bold",
            "lmroman12-bold.ttf"
        );
        add_sized!(
            Family::Serif,
            false,
            true,
            7,
            "LM Roman 7 Italic",
            "lmroman7-italic.ttf"
        );
        add_sized!(
            Family::Serif,
            false,
            true,
            8,
            "LM Roman 8 Italic",
            "lmroman8-italic.ttf"
        );
        add_sized!(
            Family::Serif,
            false,
            true,
            9,
            "LM Roman 9 Italic",
            "lmroman9-italic.ttf"
        );
        let serif_italic = add_sized!(
            Family::Serif,
            false,
            true,
            10,
            "LM Roman 10 Italic",
            "lmroman10-italic.ttf"
        );
        let serif12_italic = add_sized!(
            Family::Serif,
            false,
            true,
            12,
            "LM Roman 12 Italic",
            "lmroman12-italic.ttf"
        );
        let serif_bolditalic = add_sized!(
            Family::Serif,
            true,
            true,
            10,
            "LM Roman 10 Bold Italic",
            "lmroman10-bolditalic.ttf"
        );
        add_sized!(
            Family::Sans,
            false,
            false,
            8,
            "LM Sans 8",
            "lmsans8-regular.ttf"
        );
        add_sized!(
            Family::Sans,
            false,
            false,
            9,
            "LM Sans 9",
            "lmsans9-regular.ttf"
        );
        let sans_regular = add_sized!(
            Family::Sans,
            false,
            false,
            10,
            "LM Sans 10",
            "lmsans10-regular.ttf"
        );
        add_sized!(
            Family::Sans,
            false,
            false,
            12,
            "LM Sans 12",
            "lmsans12-regular.ttf"
        );
        add_sized!(
            Family::Sans,
            false,
            false,
            17,
            "LM Sans 17",
            "lmsans17-regular.ttf"
        );
        let sans_bold = add_sized!(
            Family::Sans,
            true,
            false,
            10,
            "LM Sans 10 Bold",
            "lmsans10-bold.ttf"
        );
        add_sized!(
            Family::Sans,
            false,
            true,
            8,
            "LM Sans 8 Oblique",
            "lmsans8-oblique.ttf"
        );
        add_sized!(
            Family::Sans,
            false,
            true,
            9,
            "LM Sans 9 Oblique",
            "lmsans9-oblique.ttf"
        );
        let sans_italic = add_sized!(
            Family::Sans,
            false,
            true,
            10,
            "LM Sans 10 Oblique",
            "lmsans10-oblique.ttf"
        );
        add_sized!(
            Family::Sans,
            false,
            true,
            12,
            "LM Sans 12 Oblique",
            "lmsans12-oblique.ttf"
        );
        add_sized!(
            Family::Sans,
            false,
            true,
            17,
            "LM Sans 17 Oblique",
            "lmsans17-oblique.ttf"
        );
        add_sized!(
            Family::Mono,
            false,
            false,
            8,
            "LM Mono 8",
            "lmmono8-regular.ttf"
        );
        add_sized!(
            Family::Mono,
            false,
            false,
            9,
            "LM Mono 9",
            "lmmono9-regular.ttf"
        );
        let mono = add_sized!(
            Family::Mono,
            false,
            false,
            10,
            "LM Mono 10",
            "lmmono10-regular.ttf"
        );
        add_sized!(
            Family::Mono,
            false,
            false,
            12,
            "LM Mono 12",
            "lmmono12-regular.ttf"
        );
        let caps = push!("LM Roman Caps 10", CAPS_REGULAR);
        let math = push!("Latin Modern Math", MATH);
        let mut times_serif: HashMap<(bool, bool), FontId> = HashMap::new();
        let mut times_sans: HashMap<(bool, bool), FontId> = HashMap::new();
        let mut cm_sized: HashMap<(crate::text::Family, bool, bool, u16), FontId> = HashMap::new();
        macro_rules! add_alt {
            ($map:expr, $key:expr, $family:expr, $bold:expr, $italic:expr, $design:expr,
             $name:literal, $ttf:expr, $tfm:literal, $pfb:literal, $afm:literal, $metrics:expr) => {{
                let id = push!($name, $ttf);
                fonts[id.0 as usize].type1 = Some(Type1Source {
                    pfb: include_bytes!(concat!("../../../assets/fonts/type1/", $pfb)),
                    afm: include_bytes!(concat!("../../../assets/fonts/afm/", $afm)),
                });
                fonts[id.0 as usize].tfm_name = Some($tfm);
                fonts[id.0 as usize].metrics = $metrics;
                $map.insert($key, id);
                let _ = ($family, $bold, $italic, $design);
            }};
        }
        // Times / Nimbus Roman.
        add_alt!(
            times_serif,
            (false, false),
            Family::Serif,
            false,
            false,
            10,
            "Times Roman",
            SERIF_REGULAR,
            "ptmr7t",
            "utmr8a.pfb",
            "utmr8a.afm",
            MetricsFamily::Regular
        );
        add_alt!(
            times_serif,
            (true, false),
            Family::Serif,
            true,
            false,
            10,
            "Times Bold",
            SERIF_BOLD,
            "ptmb7t",
            "utmb8a.pfb",
            "utmb8a.afm",
            MetricsFamily::Bold
        );
        add_alt!(
            times_serif,
            (false, true),
            Family::Serif,
            false,
            true,
            10,
            "Times Italic",
            SERIF_REGULAR,
            "ptmri7t",
            "utmri8a.pfb",
            "utmri8a.afm",
            MetricsFamily::Italic
        );
        add_alt!(
            times_serif,
            (true, true),
            Family::Serif,
            true,
            true,
            10,
            "Times Bold Italic",
            SERIF_BOLD,
            "ptmbi7t",
            "utmbi8a.pfb",
            "utmbi8a.afm",
            MetricsFamily::BoldItalic
        );
        // Nimbus Sans.
        add_alt!(
            times_sans,
            (false, false),
            Family::Sans,
            false,
            false,
            10,
            "Nimbus Sans",
            SANS_REGULAR,
            "phvr8t",
            "uhvr8a.pfb",
            "uhvr8a.afm",
            MetricsFamily::Sans
        );
        add_alt!(
            times_sans,
            (true, false),
            Family::Sans,
            true,
            false,
            10,
            "Nimbus Sans Bold",
            SANS_BOLD,
            "phvb8t",
            "uhvb8a.pfb",
            "uhvb8a.afm",
            MetricsFamily::SansBold
        );
        add_alt!(
            times_sans,
            (false, true),
            Family::Sans,
            false,
            true,
            10,
            "Nimbus Sans Oblique",
            SANS_REGULAR,
            "phvro8t",
            "uhvro8a.pfb",
            "uhvro8a.afm",
            MetricsFamily::SansOblique
        );
        add_alt!(
            times_sans,
            (true, true),
            Family::Sans,
            true,
            true,
            10,
            "Nimbus Sans Bold Oblique",
            SANS_BOLD,
            "phvbo8t",
            "uhvbo8a.pfb",
            "uhvbo8a.afm",
            MetricsFamily::SansBold
        );
        let times_mono = push!("Nimbus Mono", MONO_REGULAR);
        fonts[times_mono.0 as usize].type1 = Some(Type1Source {
            pfb: include_bytes!("../../../assets/fonts/type1/ucrr8a.pfb"),
            afm: include_bytes!("../../../assets/fonts/afm/ucrr8a.afm"),
        });
        fonts[times_mono.0 as usize].tfm_name = Some("pcrr8t");
        // Computer Modern.
        macro_rules! cm_face {
            ($bold:expr, $italic:expr, $design:literal, $name:literal, $tfm:literal, $pfb:literal, $afm:literal, $metrics:expr) => {
                add_alt!(
                    cm_sized,
                    (Family::Serif, $bold, $italic, $design),
                    Family::Serif,
                    $bold,
                    $italic,
                    $design,
                    $name,
                    SERIF_REGULAR,
                    $tfm,
                    $pfb,
                    $afm,
                    $metrics
                );
            };
        }
        cm_face!(
            false,
            false,
            5,
            "CM Roman 5",
            "cmr5",
            "cmr5.pfb",
            "cmr5.afm",
            MetricsFamily::Regular
        );
        cm_face!(
            false,
            false,
            6,
            "CM Roman 6",
            "cmr6",
            "cmr6.pfb",
            "cmr6.afm",
            MetricsFamily::Regular
        );
        cm_face!(
            false,
            false,
            7,
            "CM Roman 7",
            "cmr7",
            "cmr7.pfb",
            "cmr7.afm",
            MetricsFamily::Regular
        );
        cm_face!(
            false,
            false,
            8,
            "CM Roman 8",
            "cmr8",
            "cmr8.pfb",
            "cmr8.afm",
            MetricsFamily::Regular
        );
        cm_face!(
            false,
            false,
            9,
            "CM Roman 9",
            "cmr9",
            "cmr9.pfb",
            "cmr9.afm",
            MetricsFamily::Regular
        );
        cm_face!(
            false,
            false,
            10,
            "CM Roman 10",
            "cmr10",
            "cmr10.pfb",
            "cmr10.afm",
            MetricsFamily::Regular
        );
        cm_face!(
            false,
            false,
            12,
            "CM Roman 12",
            "cmr12",
            "cmr12.pfb",
            "cmr12.afm",
            MetricsFamily::Regular
        );
        cm_face!(
            false,
            false,
            17,
            "CM Roman 17",
            "cmr17",
            "cmr17.pfb",
            "cmr17.afm",
            MetricsFamily::Regular
        );
        cm_face!(
            true,
            false,
            7,
            "CM Bold 7",
            "cmbx7",
            "cmbx7.pfb",
            "cmbx7.afm",
            MetricsFamily::Bold
        );
        cm_face!(
            true,
            false,
            8,
            "CM Bold 8",
            "cmbx8",
            "cmbx8.pfb",
            "cmbx8.afm",
            MetricsFamily::Bold
        );
        cm_face!(
            true,
            false,
            9,
            "CM Bold 9",
            "cmbx9",
            "cmbx9.pfb",
            "cmbx9.afm",
            MetricsFamily::Bold
        );
        cm_face!(
            true,
            false,
            10,
            "CM Bold 10",
            "cmbx10",
            "cmbx10.pfb",
            "cmbx10.afm",
            MetricsFamily::Bold
        );
        cm_face!(
            true,
            false,
            12,
            "CM Bold 12",
            "cmbx12",
            "cmbx12.pfb",
            "cmbx12.afm",
            MetricsFamily::Bold
        );
        cm_face!(
            false,
            true,
            7,
            "CM Italic 7",
            "cmti7",
            "cmti7.pfb",
            "cmti7.afm",
            MetricsFamily::Italic
        );
        cm_face!(
            false,
            true,
            8,
            "CM Italic 8",
            "cmti8",
            "cmti8.pfb",
            "cmti8.afm",
            MetricsFamily::Italic
        );
        cm_face!(
            false,
            true,
            9,
            "CM Italic 9",
            "cmti9",
            "cmti9.pfb",
            "cmti9.afm",
            MetricsFamily::Italic
        );
        cm_face!(
            false,
            true,
            10,
            "CM Italic 10",
            "cmti10",
            "cmti10.pfb",
            "cmti10.afm",
            MetricsFamily::Italic
        );
        cm_face!(
            false,
            true,
            12,
            "CM Italic 12",
            "cmti12",
            "cmti12.pfb",
            "cmti12.afm",
            MetricsFamily::Italic
        );
        // CM Slanted (\sl) is a distinct face from CM Italic (\it); it is
        // not part of the sized map but is used for running heads.
        let cm_slanted = {
            let id = push!("CM Slanted 10", SERIF_REGULAR);
            fonts[id.0 as usize].type1 = Some(Type1Source {
                pfb: include_bytes!("../../../assets/fonts/type1/cmsl10.pfb"),
                afm: include_bytes!("../../../assets/fonts/afm/cmsl10.afm"),
            });
            fonts[id.0 as usize].tfm_name = Some("cmsl10");
            fonts[id.0 as usize].metrics = MetricsFamily::Italic;
            id
        };
        let dv_serif = push!("DejaVu Serif", DEJAVU_SERIF);
        let dv_serif_bold = push!("DejaVu Serif Bold", DEJAVU_SERIF_BOLD);
        let dv_sans = push!("DejaVu Sans", DEJAVU_SANS);
        let dv_sans_bold = push!("DejaVu Sans Bold", DEJAVU_SANS_BOLD);
        let dv_mono = push!("DejaVu Sans Mono", DEJAVU_MONO);
        for ((family, bold, italic, _), id) in sized.iter() {
            let metrics = match (family, bold, italic) {
                (Family::Serif, false, false) => MetricsFamily::Regular,
                (Family::Serif, true, false) => MetricsFamily::Bold,
                (Family::Serif, false, true) => MetricsFamily::Italic,
                (Family::Serif, true, true) => MetricsFamily::BoldItalic,
                (Family::Sans, false, false) => MetricsFamily::Sans,
                (Family::Sans, true, _) => MetricsFamily::SansBold,
                (Family::Sans, false, true) => MetricsFamily::SansOblique,
                (Family::Mono, _, _) => MetricsFamily::Mono,
            };
            fonts[id.0 as usize].metrics = metrics;
        }
        fonts[caps.0 as usize].metrics = MetricsFamily::Caps;
        macro_rules! set_type1 {
            ($id:expr, $pfb:literal, $afm:literal) => {
                fonts[$id.0 as usize].type1 = Some(Type1Source {
                    pfb: include_bytes!(concat!("../../../assets/fonts/type1/", $pfb)),
                    afm: include_bytes!(concat!("../../../assets/fonts/afm/", $afm)),
                });
            };
        }
        set_type1!(serif_regular, "lmr10.pfb", "lmr10.afm");
        set_type1!(serif12_regular, "lmr12.pfb", "lmr12.afm");
        set_type1!(serif_bold, "lmbx10.pfb", "lmbx10.afm");
        set_type1!(serif12_bold, "lmbx12.pfb", "lmbx12.afm");
        set_type1!(serif_italic, "lmri10.pfb", "lmri10.afm");
        set_type1!(serif_bolditalic, "lmbxi10.pfb", "lmbxi10.afm");
        set_type1!(mono, "lmtt10.pfb", "lmtt10.afm");
        set_type1!(caps, "lmcsc10.pfb", "lmcsc10.afm");
        if let Some(id) = sized.get(&(Family::Serif, false, false, 9)) {
            set_type1!(*id, "lmr9.pfb", "lmr9.afm");
        }
        for ((_, bold, italic, design), id) in sized.iter() {
            let table = match (italic, bold) {
                (true, true) => LMBXI10_IC,
                (true, false) if *design >= 12 => LMRI12_IC,
                (true, false) => LMRI10_IC,
                _ => &[],
            };
            fonts[id.0 as usize].italic_corrections = table;
        }
        fonts[sans_italic.0 as usize].italic_corrections = LMSSO10_IC;
        let mut tfms = HashMap::new();
        macro_rules! load_tfms {
            ($($name:literal),* $(,)?) => {
                $(
                    tfms.insert(
                        $name,
                        crate::tfm::Tfm::parse(include_bytes!(concat!(
                            "../../../assets/fonts/tfm/",
                            $name,
                            ".tfm"
                        )))
                        .expect("bundled TFM must parse"),
                    );
                )*
            };
        }
        load_tfms!(
            "line10",
            "lcircle10",
            "ec-lmr5",
            "ec-lmr6",
            "ec-lmr7",
            "ec-lmr8",
            "ec-lmr9",
            "ec-lmr10",
            "ec-lmr12",
            "ec-lmr17",
            "ec-lmbx5",
            "ec-lmbx6",
            "ec-lmbx7",
            "ec-lmbx8",
            "ec-lmbx9",
            "ec-lmbx10",
            "ec-lmbx12",
            "ec-lmri7",
            "ec-lmri8",
            "ec-lmri9",
            "ec-lmri10",
            "ec-lmri12",
            "ec-lmbxi10",
            "ec-lmss8",
            "ec-lmss9",
            "ec-lmss10",
            "ec-lmss12",
            "ec-lmss17",
            "ec-lmssbx10",
            "ec-lmsso8",
            "ec-lmsso9",
            "ec-lmsso10",
            "ec-lmsso12",
            "ec-lmsso17",
            "ec-lmtt8",
            "ec-lmtt9",
            "ec-lmtt10",
            "ec-lmtt12",
            "ec-lmcsc10",
            "ec-lmtcsc10",
            "lmmi5",
            "lmmi6",
            "lmmi7",
            "lmmi8",
            "lmmi9",
            "lmmi10",
            "lmmi12",
            "lmsy5",
            "lmsy6",
            "lmsy7",
            "lmsy8",
            "lmsy9",
            "lmsy10",
            "lmex10",
            "msbm10",
            "rm-lmr5",
            "rm-lmr6",
            "rm-lmr7",
            "rm-lmr8",
            "rm-lmr9",
            "rm-lmr10",
            "rm-lmr12",
            "rm-lmr17",
            "rm-lmbx5",
            "rm-lmbx6",
            "rm-lmbx7",
            "rm-lmbx8",
            "rm-lmbx9",
            "rm-lmbx10",
            "rm-lmbx12",
            "rm-lmri7",
            "rm-lmri8",
            "rm-lmri9",
            "rm-lmri10",
            "rm-lmri12",
            "rm-lmbxi10",
            "rm-lmss8",
            "rm-lmss9",
            "rm-lmss10",
            "rm-lmss12",
            "rm-lmss17",
            "rm-lmssbx10",
            "rm-lmsso8",
            "rm-lmsso9",
            "rm-lmsso10",
            "rm-lmsso12",
            "rm-lmsso17",
            "rm-lmtt8",
            "rm-lmtt9",
            "rm-lmtt10",
            "rm-lmtt12",
            "rm-lmcsc10",
            "ptmr8t",
            "ptmb8t",
            "ptmri8t",
            "ptmbi8t",
            "ptmr7t",
            "ptmb7t",
            "ptmri7t",
            "ptmbi7t",
            "ptmro7t",
            "ptmrc7t",
            "pcrr7t",
            "phvr8t",
            "phvb8t",
            "phvro8t",
            "phvbo8t",
            "cmr5",
            "cmr6",
            "cmr7",
            "cmr8",
            "cmr9",
            "cmr10",
            "cmr12",
            "cmr17",
            "cmbx7",
            "cmbx8",
            "cmbx9",
            "cmbx10",
            "cmbx12",
            "cmti7",
            "cmti8",
            "cmti9",
            "cmti10",
            "cmti12",
            "cmmi5",
            "cmmi6",
            "cmmi7",
            "cmmi8",
            "cmmi9",
            "cmmi10",
            "cmmi12",
            "cmsy5",
            "cmsy6",
            "cmsy7",
            "cmsy8",
            "cmsy9",
            "cmsy10",
            "cmex10",
            "cmmib5",
            "cmmib6",
            "cmmib7",
            "cmmib8",
            "cmmib9",
            "cmmib10",
            "cmcsc10",
            "cmsl10",
            "cmtt10",
            "pcrr8t",
            "tcrm1000",
            "msbm10",
        );
        for ((family, bold, italic, design), id) in sized.iter() {
            let base = match (*family, *bold, *italic, *design) {
                (Family::Serif, false, false, 5) => "lmr5",
                (Family::Serif, false, false, 6) => "lmr6",
                (Family::Serif, false, false, 7) => "lmr7",
                (Family::Serif, false, false, 8) => "lmr8",
                (Family::Serif, false, false, 9) => "lmr9",
                (Family::Serif, false, false, 10) => "lmr10",
                (Family::Serif, false, false, 12) => "lmr12",
                (Family::Serif, false, false, 17) => "lmr17",
                (Family::Serif, true, false, 5) => "lmbx5",
                (Family::Serif, true, false, 6) => "lmbx6",
                (Family::Serif, true, false, 7) => "lmbx7",
                (Family::Serif, true, false, 8) => "lmbx8",
                (Family::Serif, true, false, 9) => "lmbx9",
                (Family::Serif, true, false, 10) => "lmbx10",
                (Family::Serif, true, false, 12) => "lmbx12",
                (Family::Serif, false, true, 7) => "lmri7",
                (Family::Serif, false, true, 8) => "lmri8",
                (Family::Serif, false, true, 9) => "lmri9",
                (Family::Serif, false, true, 10) => "lmri10",
                (Family::Serif, false, true, 12) => "lmri12",
                (Family::Serif, true, true, 10) => "lmbxi10",
                (Family::Sans, false, false, 8) => "lmss8",
                (Family::Sans, false, false, 9) => "lmss9",
                (Family::Sans, false, false, 10) => "lmss10",
                (Family::Sans, false, false, 12) => "lmss12",
                (Family::Sans, false, false, 17) => "lmss17",
                (Family::Sans, true, false, 10) => "lmssbx10",
                (Family::Sans, false, true, 8) => "lmsso8",
                (Family::Sans, false, true, 9) => "lmsso9",
                (Family::Sans, false, true, 10) => "lmsso10",
                (Family::Sans, false, true, 12) => "lmsso12",
                (Family::Sans, false, true, 17) => "lmsso17",
                (Family::Mono, _, _, 8) => "lmtt8",
                (Family::Mono, _, _, 9) => "lmtt9",
                (Family::Mono, _, _, 10) => "lmtt10",
                (Family::Mono, _, _, 12) => "lmtt12",
                _ => continue,
            };
            let pfb = match base {
                "lmbx10" => {
                    &include_bytes!(concat!("../../../assets/fonts/type1/", "lmbx10", ".pfb"))[..]
                }
                "lmbx12" => {
                    &include_bytes!(concat!("../../../assets/fonts/type1/", "lmbx12", ".pfb"))[..]
                }
                "lmbx5" => {
                    &include_bytes!(concat!("../../../assets/fonts/type1/", "lmbx5", ".pfb"))[..]
                }
                "lmbx6" => {
                    &include_bytes!(concat!("../../../assets/fonts/type1/", "lmbx6", ".pfb"))[..]
                }
                "lmbx7" => {
                    &include_bytes!(concat!("../../../assets/fonts/type1/", "lmbx7", ".pfb"))[..]
                }
                "lmbx8" => {
                    &include_bytes!(concat!("../../../assets/fonts/type1/", "lmbx8", ".pfb"))[..]
                }
                "lmbx9" => {
                    &include_bytes!(concat!("../../../assets/fonts/type1/", "lmbx9", ".pfb"))[..]
                }
                "lmbxi10" => {
                    &include_bytes!(concat!("../../../assets/fonts/type1/", "lmbxi10", ".pfb"))[..]
                }
                "lmr10" => {
                    &include_bytes!(concat!("../../../assets/fonts/type1/", "lmr10", ".pfb"))[..]
                }
                "lmr12" => {
                    &include_bytes!(concat!("../../../assets/fonts/type1/", "lmr12", ".pfb"))[..]
                }
                "lmr17" => {
                    &include_bytes!(concat!("../../../assets/fonts/type1/", "lmr17", ".pfb"))[..]
                }
                "lmr5" => {
                    &include_bytes!(concat!("../../../assets/fonts/type1/", "lmr5", ".pfb"))[..]
                }
                "lmr6" => {
                    &include_bytes!(concat!("../../../assets/fonts/type1/", "lmr6", ".pfb"))[..]
                }
                "lmr7" => {
                    &include_bytes!(concat!("../../../assets/fonts/type1/", "lmr7", ".pfb"))[..]
                }
                "lmr8" => {
                    &include_bytes!(concat!("../../../assets/fonts/type1/", "lmr8", ".pfb"))[..]
                }
                "lmr9" => {
                    &include_bytes!(concat!("../../../assets/fonts/type1/", "lmr9", ".pfb"))[..]
                }
                "lmri10" => {
                    &include_bytes!(concat!("../../../assets/fonts/type1/", "lmri10", ".pfb"))[..]
                }
                "lmri12" => {
                    &include_bytes!(concat!("../../../assets/fonts/type1/", "lmri12", ".pfb"))[..]
                }
                "lmri7" => {
                    &include_bytes!(concat!("../../../assets/fonts/type1/", "lmri7", ".pfb"))[..]
                }
                "lmri8" => {
                    &include_bytes!(concat!("../../../assets/fonts/type1/", "lmri8", ".pfb"))[..]
                }
                "lmri9" => {
                    &include_bytes!(concat!("../../../assets/fonts/type1/", "lmri9", ".pfb"))[..]
                }
                "lmss10" => {
                    &include_bytes!(concat!("../../../assets/fonts/type1/", "lmss10", ".pfb"))[..]
                }
                "lmss12" => {
                    &include_bytes!(concat!("../../../assets/fonts/type1/", "lmss12", ".pfb"))[..]
                }
                "lmss17" => {
                    &include_bytes!(concat!("../../../assets/fonts/type1/", "lmss17", ".pfb"))[..]
                }
                "lmss8" => {
                    &include_bytes!(concat!("../../../assets/fonts/type1/", "lmss8", ".pfb"))[..]
                }
                "lmss9" => {
                    &include_bytes!(concat!("../../../assets/fonts/type1/", "lmss9", ".pfb"))[..]
                }
                "lmssbx10" => {
                    &include_bytes!(concat!("../../../assets/fonts/type1/", "lmssbx10", ".pfb"))[..]
                }
                "lmsso10" => {
                    &include_bytes!(concat!("../../../assets/fonts/type1/", "lmsso10", ".pfb"))[..]
                }
                "lmsso12" => {
                    &include_bytes!(concat!("../../../assets/fonts/type1/", "lmsso12", ".pfb"))[..]
                }
                "lmsso17" => {
                    &include_bytes!(concat!("../../../assets/fonts/type1/", "lmsso17", ".pfb"))[..]
                }
                "lmsso8" => {
                    &include_bytes!(concat!("../../../assets/fonts/type1/", "lmsso8", ".pfb"))[..]
                }
                "lmsso9" => {
                    &include_bytes!(concat!("../../../assets/fonts/type1/", "lmsso9", ".pfb"))[..]
                }
                "lmtt10" => {
                    &include_bytes!(concat!("../../../assets/fonts/type1/", "lmtt10", ".pfb"))[..]
                }
                "lmtt12" => {
                    &include_bytes!(concat!("../../../assets/fonts/type1/", "lmtt12", ".pfb"))[..]
                }
                "lmtt8" => {
                    &include_bytes!(concat!("../../../assets/fonts/type1/", "lmtt8", ".pfb"))[..]
                }
                "lmtt9" => {
                    &include_bytes!(concat!("../../../assets/fonts/type1/", "lmtt9", ".pfb"))[..]
                }
                _ => continue,
            };
            let afm = match base {
                "lmbx10" => {
                    &include_bytes!(concat!("../../../assets/fonts/afm/", "lmbx10", ".afm"))[..]
                }
                "lmbx12" => {
                    &include_bytes!(concat!("../../../assets/fonts/afm/", "lmbx12", ".afm"))[..]
                }
                "lmbx5" => {
                    &include_bytes!(concat!("../../../assets/fonts/afm/", "lmbx5", ".afm"))[..]
                }
                "lmbx6" => {
                    &include_bytes!(concat!("../../../assets/fonts/afm/", "lmbx6", ".afm"))[..]
                }
                "lmbx7" => {
                    &include_bytes!(concat!("../../../assets/fonts/afm/", "lmbx7", ".afm"))[..]
                }
                "lmbx8" => {
                    &include_bytes!(concat!("../../../assets/fonts/afm/", "lmbx8", ".afm"))[..]
                }
                "lmbx9" => {
                    &include_bytes!(concat!("../../../assets/fonts/afm/", "lmbx9", ".afm"))[..]
                }
                "lmbxi10" => {
                    &include_bytes!(concat!("../../../assets/fonts/afm/", "lmbxi10", ".afm"))[..]
                }
                "lmr10" => {
                    &include_bytes!(concat!("../../../assets/fonts/afm/", "lmr10", ".afm"))[..]
                }
                "lmr12" => {
                    &include_bytes!(concat!("../../../assets/fonts/afm/", "lmr12", ".afm"))[..]
                }
                "lmr17" => {
                    &include_bytes!(concat!("../../../assets/fonts/afm/", "lmr17", ".afm"))[..]
                }
                "lmr5" => {
                    &include_bytes!(concat!("../../../assets/fonts/afm/", "lmr5", ".afm"))[..]
                }
                "lmr6" => {
                    &include_bytes!(concat!("../../../assets/fonts/afm/", "lmr6", ".afm"))[..]
                }
                "lmr7" => {
                    &include_bytes!(concat!("../../../assets/fonts/afm/", "lmr7", ".afm"))[..]
                }
                "lmr8" => {
                    &include_bytes!(concat!("../../../assets/fonts/afm/", "lmr8", ".afm"))[..]
                }
                "lmr9" => {
                    &include_bytes!(concat!("../../../assets/fonts/afm/", "lmr9", ".afm"))[..]
                }
                "lmri10" => {
                    &include_bytes!(concat!("../../../assets/fonts/afm/", "lmri10", ".afm"))[..]
                }
                "lmri12" => {
                    &include_bytes!(concat!("../../../assets/fonts/afm/", "lmri12", ".afm"))[..]
                }
                "lmri7" => {
                    &include_bytes!(concat!("../../../assets/fonts/afm/", "lmri7", ".afm"))[..]
                }
                "lmri8" => {
                    &include_bytes!(concat!("../../../assets/fonts/afm/", "lmri8", ".afm"))[..]
                }
                "lmri9" => {
                    &include_bytes!(concat!("../../../assets/fonts/afm/", "lmri9", ".afm"))[..]
                }
                "lmss10" => {
                    &include_bytes!(concat!("../../../assets/fonts/afm/", "lmss10", ".afm"))[..]
                }
                "lmss12" => {
                    &include_bytes!(concat!("../../../assets/fonts/afm/", "lmss12", ".afm"))[..]
                }
                "lmss17" => {
                    &include_bytes!(concat!("../../../assets/fonts/afm/", "lmss17", ".afm"))[..]
                }
                "lmss8" => {
                    &include_bytes!(concat!("../../../assets/fonts/afm/", "lmss8", ".afm"))[..]
                }
                "lmss9" => {
                    &include_bytes!(concat!("../../../assets/fonts/afm/", "lmss9", ".afm"))[..]
                }
                "lmssbx10" => {
                    &include_bytes!(concat!("../../../assets/fonts/afm/", "lmssbx10", ".afm"))[..]
                }
                "lmsso10" => {
                    &include_bytes!(concat!("../../../assets/fonts/afm/", "lmsso10", ".afm"))[..]
                }
                "lmsso12" => {
                    &include_bytes!(concat!("../../../assets/fonts/afm/", "lmsso12", ".afm"))[..]
                }
                "lmsso17" => {
                    &include_bytes!(concat!("../../../assets/fonts/afm/", "lmsso17", ".afm"))[..]
                }
                "lmsso8" => {
                    &include_bytes!(concat!("../../../assets/fonts/afm/", "lmsso8", ".afm"))[..]
                }
                "lmsso9" => {
                    &include_bytes!(concat!("../../../assets/fonts/afm/", "lmsso9", ".afm"))[..]
                }
                "lmtt10" => {
                    &include_bytes!(concat!("../../../assets/fonts/afm/", "lmtt10", ".afm"))[..]
                }
                "lmtt12" => {
                    &include_bytes!(concat!("../../../assets/fonts/afm/", "lmtt12", ".afm"))[..]
                }
                "lmtt8" => {
                    &include_bytes!(concat!("../../../assets/fonts/afm/", "lmtt8", ".afm"))[..]
                }
                "lmtt9" => {
                    &include_bytes!(concat!("../../../assets/fonts/afm/", "lmtt9", ".afm"))[..]
                }
                _ => continue,
            };
            fonts[id.0 as usize].type1 = Some(Type1Source { pfb, afm });
        }

        let mut math_italic: HashMap<u16, FontId> = HashMap::new();
        macro_rules! add_math_face {
            ($map:expr, $design:literal, $pfb:literal, $afm:literal, $tfm:literal) => {{
                let afm_bytes = &include_bytes!(concat!("../../../assets/fonts/afm/", $afm))[..];
                let data = FontData::load("LM Math", MATH).expect("bundled math font must parse");
                let id = FontId(fonts.len() as u16);
                fonts.push(data);
                fonts[id.0 as usize].type1 = Some(Type1Source {
                    pfb: include_bytes!(concat!("../../../assets/fonts/type1/", $pfb)),
                    afm: include_bytes!(concat!("../../../assets/fonts/afm/", $afm)),
                });
                fonts[id.0 as usize].tfm_name = Some($tfm);
                let encoding: &[&str; 256] = if $tfm.starts_with("lmmi") {
                    &crate::math_enc::MATHIT
                } else {
                    &crate::math_enc::MATHSY
                };
                let (names, reverse) = tex_encoding_maps(encoding);
                fonts[id.0 as usize].glyph_names = names;
                fonts[id.0 as usize].name_to_code = reverse;
                $map.insert($design, id);
            }};
        }
        macro_rules! add_math_single {
            ($field:expr, $pfb:literal, $afm:literal, $tfm:literal) => {{
                let afm_bytes = &include_bytes!(concat!("../../../assets/fonts/afm/", $afm))[..];
                let data = FontData::load("LM Math", MATH).expect("bundled math font must parse");
                let id = FontId(fonts.len() as u16);
                fonts.push(data);
                fonts[id.0 as usize].type1 = Some(Type1Source {
                    pfb: include_bytes!(concat!("../../../assets/fonts/type1/", $pfb)),
                    afm: include_bytes!(concat!("../../../assets/fonts/afm/", $afm)),
                });
                fonts[id.0 as usize].tfm_name = Some($tfm);
                let (names, reverse) = if $tfm.starts_with("lmex") {
                    tex_encoding_maps(&crate::math_enc::MATHEX)
                } else {
                    parse_afm_encoding(afm_bytes)
                };
                fonts[id.0 as usize].glyph_names = names;
                fonts[id.0 as usize].name_to_code = reverse;
                $field = Some(id);
            }};
        }
        add_math_face!(math_italic, 5, "lmmi5.pfb", "lmmi5.afm", "lmmi5");
        add_math_face!(math_italic, 6, "lmmi6.pfb", "lmmi6.afm", "lmmi6");
        add_math_face!(math_italic, 7, "lmmi7.pfb", "lmmi7.afm", "lmmi7");
        add_math_face!(math_italic, 8, "lmmi8.pfb", "lmmi8.afm", "lmmi8");
        add_math_face!(math_italic, 9, "lmmi9.pfb", "lmmi9.afm", "lmmi9");
        add_math_face!(math_italic, 10, "lmmi10.pfb", "lmmi10.afm", "lmmi10");
        add_math_face!(math_italic, 12, "lmmi12.pfb", "lmmi12.afm", "lmmi12");
        let mut math_symbols: HashMap<u16, FontId> = HashMap::new();
        add_math_face!(math_symbols, 5, "lmsy5.pfb", "lmsy5.afm", "lmsy5");
        add_math_face!(math_symbols, 6, "lmsy6.pfb", "lmsy6.afm", "lmsy6");
        add_math_face!(math_symbols, 7, "lmsy7.pfb", "lmsy7.afm", "lmsy7");
        add_math_face!(math_symbols, 8, "lmsy8.pfb", "lmsy8.afm", "lmsy8");
        add_math_face!(math_symbols, 9, "lmsy9.pfb", "lmsy9.afm", "lmsy9");
        add_math_face!(math_symbols, 10, "lmsy10.pfb", "lmsy10.afm", "lmsy10");
        let mut math_extension = None;
        add_math_single!(math_extension, "lmex10.pfb", "lmex10.afm", "lmex10");
        let mut math_bb = None;
        add_math_single!(math_bb, "msbm10.pfb", "msbm10.afm", "msbm10");
        let mut line10 = None;
        add_math_single!(line10, "line10.pfb", "line10.afm", "line10");
        let mut lcircle10 = None;
        add_math_single!(lcircle10, "lcircle10.pfb", "lcircle10.afm", "lcircle10");
        macro_rules! add_cm_math_face {
            ($map:expr, $design:literal, $pfb:literal, $afm:literal, $tfm:literal, $enc:expr) => {{
                let data = FontData::load("CM Math", MATH).expect("bundled math font must parse");
                let id = FontId(fonts.len() as u16);
                fonts.push(data);
                fonts[id.0 as usize].type1 = Some(Type1Source {
                    pfb: include_bytes!(concat!("../../../assets/fonts/type1/", $pfb)),
                    afm: include_bytes!(concat!("../../../assets/fonts/afm/", $afm)),
                });
                fonts[id.0 as usize].tfm_name = Some($tfm);
                let (names, reverse) = tex_encoding_maps($enc);
                fonts[id.0 as usize].glyph_names = names;
                fonts[id.0 as usize].name_to_code = reverse;
                $map.insert($design, id);
            }};
        }
        let mut cm_math_italic: HashMap<u16, FontId> = HashMap::new();
        add_cm_math_face!(
            cm_math_italic,
            5,
            "cmmi5.pfb",
            "cmmi5.afm",
            "cmmi5",
            &crate::math_enc::MATHIT
        );
        add_cm_math_face!(
            cm_math_italic,
            6,
            "cmmi6.pfb",
            "cmmi6.afm",
            "cmmi6",
            &crate::math_enc::MATHIT
        );
        add_cm_math_face!(
            cm_math_italic,
            7,
            "cmmi7.pfb",
            "cmmi7.afm",
            "cmmi7",
            &crate::math_enc::MATHIT
        );
        add_cm_math_face!(
            cm_math_italic,
            8,
            "cmmi8.pfb",
            "cmmi8.afm",
            "cmmi8",
            &crate::math_enc::MATHIT
        );
        add_cm_math_face!(
            cm_math_italic,
            9,
            "cmmi9.pfb",
            "cmmi9.afm",
            "cmmi9",
            &crate::math_enc::MATHIT
        );
        add_cm_math_face!(
            cm_math_italic,
            10,
            "cmmi10.pfb",
            "cmmi10.afm",
            "cmmi10",
            &crate::math_enc::MATHIT
        );
        add_cm_math_face!(
            cm_math_italic,
            12,
            "cmmi12.pfb",
            "cmmi12.afm",
            "cmmi12",
            &crate::math_enc::MATHIT
        );
        let mut cm_bold_italic: HashMap<u16, FontId> = HashMap::new();
        macro_rules! add_cm_bold_italic {
            ($design:literal, $pfb:literal, $afm:literal, $tfm:literal) => {{
                let data = FontData::load("CM Bold Math Italic", MATH)
                    .expect("bundled math font must parse");
                let id = FontId(fonts.len() as u16);
                fonts.push(data);
                fonts[id.0 as usize].type1 = Some(Type1Source {
                    pfb: include_bytes!(concat!("../../../assets/fonts/type1/", $pfb)),
                    afm: include_bytes!(concat!("../../../assets/fonts/afm/", $afm)),
                });
                fonts[id.0 as usize].tfm_name = Some($tfm);
                let (names, reverse) = tex_encoding_maps(&crate::math_enc::MATHIT);
                fonts[id.0 as usize].glyph_names = names;
                fonts[id.0 as usize].name_to_code = reverse;
                cm_bold_italic.insert($design, id);
            }};
        }
        add_cm_bold_italic!(5, "cmmib5.pfb", "cmmib5.afm", "cmmib5");
        add_cm_bold_italic!(6, "cmmib6.pfb", "cmmib6.afm", "cmmib6");
        add_cm_bold_italic!(7, "cmmib7.pfb", "cmmib7.afm", "cmmib7");
        add_cm_bold_italic!(8, "cmmib8.pfb", "cmmib8.afm", "cmmib8");
        add_cm_bold_italic!(9, "cmmib9.pfb", "cmmib9.afm", "cmmib9");
        add_cm_bold_italic!(10, "cmmib10.pfb", "cmmib10.afm", "cmmib10");
        let mut cm_math_symbols: HashMap<u16, FontId> = HashMap::new();
        add_cm_math_face!(
            cm_math_symbols,
            5,
            "cmsy5.pfb",
            "cmsy5.afm",
            "cmsy5",
            &crate::math_enc::MATHSY
        );
        add_cm_math_face!(
            cm_math_symbols,
            6,
            "cmsy6.pfb",
            "cmsy6.afm",
            "cmsy6",
            &crate::math_enc::MATHSY
        );
        add_cm_math_face!(
            cm_math_symbols,
            7,
            "cmsy7.pfb",
            "cmsy7.afm",
            "cmsy7",
            &crate::math_enc::MATHSY
        );
        add_cm_math_face!(
            cm_math_symbols,
            8,
            "cmsy8.pfb",
            "cmsy8.afm",
            "cmsy8",
            &crate::math_enc::MATHSY
        );
        add_cm_math_face!(
            cm_math_symbols,
            9,
            "cmsy9.pfb",
            "cmsy9.afm",
            "cmsy9",
            &crate::math_enc::MATHSY
        );
        add_cm_math_face!(
            cm_math_symbols,
            10,
            "cmsy10.pfb",
            "cmsy10.afm",
            "cmsy10",
            &crate::math_enc::MATHSY
        );
        let mut cm_math_extension = None;
        {
            let data = FontData::load("CM Math", MATH).expect("bundled math font must parse");
            let id = FontId(fonts.len() as u16);
            fonts.push(data);
            fonts[id.0 as usize].type1 = Some(Type1Source {
                pfb: include_bytes!("../../../assets/fonts/type1/cmex10.pfb"),
                afm: include_bytes!("../../../assets/fonts/afm/cmex10.afm"),
            });
            fonts[id.0 as usize].tfm_name = Some("cmex10");
            let (names, reverse) = tex_encoding_maps(&crate::math_enc::MATHEX);
            fonts[id.0 as usize].glyph_names = names;
            fonts[id.0 as usize].name_to_code = reverse;
            cm_math_extension = Some(id);
        }
        let cm_caps = {
            let id = push!("CM Caps 10", SERIF_REGULAR);
            fonts[id.0 as usize].type1 = Some(Type1Source {
                pfb: include_bytes!("../../../assets/fonts/type1/cmcsc10.pfb"),
                afm: include_bytes!("../../../assets/fonts/afm/cmcsc10.afm"),
            });
            fonts[id.0 as usize].tfm_name = Some("cmcsc10");
            Some(id)
        };
        let cm_symbols = {
            let id = push!("CM Symbols", SERIF_REGULAR);
            fonts[id.0 as usize].type1 = Some(Type1Source {
                pfb: include_bytes!("../../../assets/fonts/type1/sfrm1000.pfb"),
                afm: include_bytes!("../../../assets/fonts/afm/sfrm1000.afm"),
            });
            fonts[id.0 as usize].tfm_name = Some("tcrm1000");
            let mut names: Vec<Option<String>> = vec![None; 256];
            names[167] = Some("section".into());
            names[182] = Some("paragraph".into());
            let mut reverse = HashMap::new();
            reverse.insert("section".to_string(), 167u8);
            reverse.insert("paragraph".to_string(), 182u8);
            fonts[id.0 as usize].glyph_names = names;
            fonts[id.0 as usize].name_to_code = reverse;
            Some(id)
        };
        let cm_mono = {
            let id = push!("CM Typewriter 10", MONO_REGULAR);
            fonts[id.0 as usize].type1 = Some(Type1Source {
                pfb: include_bytes!("../../../assets/fonts/type1/cmtt10.pfb"),
                afm: include_bytes!("../../../assets/fonts/afm/cmtt10.afm"),
            });
            fonts[id.0 as usize].tfm_name = Some("cmtt10");
            id
        };
        let mut text = HashMap::new();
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
        for ((family, bold, _, _), id) in sized.iter() {
            let fallback = match family {
                Family::Serif if *bold => dv_serif_bold,
                Family::Serif => dv_serif,
                Family::Sans if *bold => dv_sans_bold,
                Family::Sans => dv_sans,
                Family::Mono => dv_mono,
            };
            fallbacks.insert(*id, fallback);
        }
        fallbacks.insert(caps, dv_serif);
        fallbacks.insert(math, dv_serif);
        for id in times_serif.values() {
            fallbacks.insert(*id, dv_serif);
        }
        for id in times_sans.values() {
            fallbacks.insert(*id, dv_sans);
        }
        for id in cm_sized.values() {
            fallbacks.insert(*id, dv_serif);
        }
        if let Some(id) = cm_symbols {
            fallbacks.insert(id, dv_serif);
        }
        if let Some(id) = cm_caps {
            fallbacks.insert(id, dv_serif);
        }
        fallbacks.insert(times_mono, dv_serif);
        fallbacks.insert(cm_mono, dv_serif);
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
            sized,
            times_serif,
            times_sans,
            cm_sized,
            serif_font: SerifFont::LatinModern,
            nimbus_sans: false,
            math_italic,
            math_symbols,
            math_extension,
            cm_math_italic,
            cm_math_symbols,
            cm_math_extension,
            cm_bold_italic,
            cm_caps,
            cm_symbols,
            cm_slanted: Some(cm_slanted),
            times_mono,
            cm_mono,
            math_bb,
            line10: line10.expect("bundled line10"),
            lcircle10: lcircle10.expect("bundled lcircle10"),
            tfms,
            ot1: false,
            used: RefCell::new(HashMap::new()),
            shape_cache: RefCell::new(HashMap::new()),
        }
    }

    pub fn font(&self, id: FontId) -> &FontData {
        &self.fonts[id.0 as usize]
    }

    /// TeX italic correction for `ch` in `font`, scaled to `size`.
    pub fn italic_correction(&self, font: FontId, ch: char, size: Pt) -> Pt {
        let data = self.font(font);
        data.italic_corrections
            .iter()
            .find(|(c, _)| *c == ch)
            .map(|(_, v)| v * size)
            .unwrap_or(0.0)
    }

    pub fn set_font_mode(&mut self, serif: SerifFont, nimbus_sans: bool) {
        self.serif_font = serif;
        self.nimbus_sans = nimbus_sans;
    }

    pub fn text_font(&self, key: TextKey) -> FontId {
        self.text_font_sized(key, 10.0)
    }

    /// Text faces used inside math formulas.  The `times` package changes
    /// text fonts only; math operators and \mathbf stay in CM/LM (the
    /// lmodern profile's Latin Modern here).
    pub fn math_text_font_sized(&self, key: TextKey, size: f64) -> FontId {
        if self.serif_font == SerifFont::LatinModern {
            let design = design_size(key.family, key.bold, key.italic, size);
            if let Some(id) = self.sized.get(&(key.family, key.bold, key.italic, design)) {
                return *id;
            }
            return self.text[&key];
        }
        let design = design_size(key.family, key.bold, key.italic, size);
        if let Some(id) = self
            .cm_sized
            .get(&(key.family, key.bold, key.italic, design))
        {
            return *id;
        }
        self.text_font_sized(key, size)
    }

    pub fn text_font_sized(&self, key: TextKey, size: f64) -> FontId {
        let design = design_size(key.family, key.bold, key.italic, size);
        if key.family == crate::text::Family::Serif {
            match self.serif_font {
                SerifFont::Times => {
                    if let Some(id) = self.times_serif.get(&(key.bold, key.italic)) {
                        return *id;
                    }
                }
                SerifFont::ComputerModern => {
                    if let Some(id) = self
                        .cm_sized
                        .get(&(key.family, key.bold, key.italic, design))
                    {
                        return *id;
                    }
                    // Nearest available CM design for an unlisted size.
                    if let Some(id) = self
                        .sized
                        .keys()
                        .filter(|(f, b, i, _)| {
                            *f == key.family && *b == key.bold && *i == key.italic
                        })
                        .min_by_key(|(_, _, _, d)| (*d as i32 - design as i32).abs())
                        .and_then(|k| self.cm_sized.get(k).copied())
                    {
                        return id;
                    }
                }
                SerifFont::LatinModern => {}
            }
        }
        if key.family == crate::text::Family::Sans && self.nimbus_sans {
            if let Some(id) = self.times_sans.get(&(key.bold, key.italic)) {
                return *id;
            }
        }
        if key.family == crate::text::Family::Mono {
            match self.serif_font {
                SerifFont::Times => return self.times_mono,
                SerifFont::ComputerModern => return self.cm_mono,
                SerifFont::LatinModern => {}
            }
        }
        if let Some(id) = self.sized.get(&(key.family, key.bold, key.italic, design)) {
            return *id;
        }
        self.text[&key]
    }

    pub fn code_char(&self, code: u8) -> Option<char> {
        if self.ot1 {
            ot1_char(code)
        } else {
            t1_char(code)
        }
    }

    pub fn char_code(&self, ch: char) -> Option<u8> {
        if self.ot1 {
            if let Some(code) = ot1_code(ch) {
                return Some(code);
            }
            match ch {
                '\u{fb00}' => Some(11),
                '\u{fb01}' => Some(12),
                '\u{fb02}' => Some(13),
                '\u{fb03}' => Some(14),
                '\u{fb04}' => Some(15),
                _ => t1_fallback_code(ch),
            }
        } else {
            t1_code(ch)
        }
    }

    pub fn math_italic_font(&self, size: f64) -> Option<FontId> {
        let design = if size < 5.5 {
            5
        } else if size < 6.5 {
            6
        } else if size < 7.5 {
            7
        } else if size < 8.5 {
            8
        } else if size < 9.5 {
            9
        } else if size < 11.0 {
            10
        } else {
            12
        };
        if self.serif_font != SerifFont::LatinModern {
            if let Some(id) = self.cm_math_italic.get(&design) {
                return Some(*id);
            }
        }
        self.math_italic.get(&design).copied()
    }

    fn math_font_run(&self, font: FontId, ch: char, size: f64) -> Option<(FontId, Rc<ShapedRun>)> {
        let data = self.font(font);
        let gid = data.glyph_index(ch)?;
        let name = math_alias(ch)
            .or_else(|| crate::mathnames::math_glyph_name(ch))
            .map(str::to_string)
            .or_else(|| {
                data.face()
                    .glyph_name(ttf_parser::GlyphId(gid))
                    .map(str::to_string)
            })?;
        let code = *data.name_to_code.get(&name)?;
        let tfm = self.tfm_for_font(font, size)?;
        let size_sp = (size * 65536.0).round() as i64;
        let advance = tfm.width_scaled(code, size_sp) as f64 / 65536.0;
        let height = tfm.height_scaled(code, size_sp) as f64 / 65536.0;
        let depth = tfm.depth_scaled(code, size_sp) as f64 / 65536.0;
        let italic = tfm.italic_scaled(code, size_sp) as f64 / 65536.0;
        data.t1_codes.borrow_mut().insert(gid, code);
        data.tfm_widths
            .borrow_mut()
            .insert(gid, advance as f32 / size as f32);
        let text = crate::tounicode::glyph_unicode(&name)
            .map(str::to_string)
            .unwrap_or_else(|| ch.to_string());
        self.record_unicode(font, gid, &text);
        let run = ShapedRun {
            width: advance,
            height,
            depth,
            glyphs: vec![ShapedGlyph {
                gid,
                advance,
                x_offset: 0.0,
                y_offset: 0.0,
                cluster: 0,
            }],
            font,
            size,
        };
        let _ = italic;
        Some((font, Rc::new(run)))
    }

    pub fn math_symbol_face(&self, size: f64) -> Option<FontId> {
        let design = if size < 5.5 {
            5
        } else if size < 6.5 {
            6
        } else if size < 7.5 {
            7
        } else if size < 8.5 {
            8
        } else if size < 9.5 {
            9
        } else {
            10
        };
        if self.serif_font != SerifFont::LatinModern {
            if let Some(id) = self.cm_math_symbols.get(&design) {
                return Some(*id);
            }
        }
        self.math_symbols.get(&design).copied()
    }

    pub fn math_extension_face(&self) -> Option<FontId> {
        if self.serif_font != SerifFont::LatinModern {
            if let Some(id) = self.cm_math_extension {
                return Some(id);
            }
        }
        self.math_extension
    }

    pub fn math_bb_face(&self) -> Option<FontId> {
        self.math_bb
    }

    pub fn line10_face(&self) -> FontId {
        self.line10
    }

    pub fn lcircle10_face(&self) -> FontId {
        self.lcircle10
    }

    /// A 1-based TeX `\fontdimen` number for a Type 1 face in TeX points.
    pub fn font_param(&self, font: FontId, size: f64, number: usize) -> f64 {
        let Some(tfm) = self.tfm_for_font(font, size) else {
            return 0.0;
        };
        let z = (size * 65536.0).round() as i64;
        tfm.param_scaled(number - 1, z) as f64 / 65536.0
    }

    /// A math symbol font parameter (1-based TeX `\fontdimen` number) at
    /// the given style size, in TeX points.
    pub fn mathsy_param(&self, size: f64, number: usize) -> f64 {
        let Some(font) = self.math_symbol_face(size) else {
            return 0.0;
        };
        let Some(tfm) = self.tfm_for_font(font, size) else {
            return 0.0;
        };
        let z = (size * 65536.0).round() as i64;
        tfm.param_scaled(number - 1, z) as f64 / 65536.0
    }

    /// A math extension font parameter (1-based TeX `\fontdimen` number) at
    /// the given style size, in TeX points.
    pub fn mathex_param(&self, size: f64, number: usize) -> f64 {
        let Some(font) = self.math_extension else {
            return 0.0;
        };
        let Some(tfm) = self.tfm_for_font(font, size) else {
            return 0.0;
        };
        let z = (size * 65536.0).round() as i64;
        tfm.param_scaled(number - 1, z) as f64 / 65536.0
    }

    /// TFM width/height/depth/italic for one glyph slot, in TeX points.
    pub fn tfm_metrics(&self, font: FontId, size: f64, code: u8) -> Option<(f64, f64, f64, f64)> {
        let tfm = self.tfm_for_font(font, size)?;
        let z = (size * 65536.0).round() as i64;
        Some((
            tfm.width_scaled(code, z) as f64 / 65536.0,
            tfm.height_scaled(code, z) as f64 / 65536.0,
            tfm.depth_scaled(code, z) as f64 / 65536.0,
            tfm.italic_scaled(code, z) as f64 / 65536.0,
        ))
    }

    /// Build a glyph reference for a TFM slot of a Type 1 math face.
    pub fn type1_slot(
        &self,
        font: FontId,
        size: f64,
        code: u8,
        fallback: Option<char>,
    ) -> Option<Type1Slot> {
        let data = self.font(font);
        let tfm = self.tfm_for_font(font, size)?;
        if !tfm.has(code) {
            return None;
        }
        let z = (size * 65536.0).round() as i64;
        let width = tfm.width_scaled(code, z) as f64 / 65536.0;
        let height = tfm.height_scaled(code, z) as f64 / 65536.0;
        let depth = tfm.depth_scaled(code, z) as f64 / 65536.0;
        let italic = tfm.italic_scaled(code, z) as f64 / 65536.0;
        let key = 0x8000 | code as u16;
        data.t1_codes.borrow_mut().insert(key, code);
        data.tfm_widths
            .borrow_mut()
            .insert(key, width as f32 / size as f32);
        let name = data.glyph_names.get(code as usize).cloned().flatten();
        let text = name
            .as_deref()
            .and_then(crate::tounicode::glyph_unicode)
            .map(str::to_string)
            .or_else(|| fallback.map(|c| c.to_string()))
            .unwrap_or_default();
        if !text.is_empty() {
            self.record_unicode(font, key, &text);
        }
        Some(Type1Slot {
            font,
            key,
            width,
            height,
            depth,
            italic,
            text,
        })
    }

    /// TFM italic correction for a shaped glyph, in TeX points.
    pub fn glyph_italic(&self, font: FontId, gid: u16, size: f64) -> f64 {
        let data = self.font(font);
        let Some(code) = data.t1_codes.borrow().get(&gid).copied() else {
            return 0.0;
        };
        let Some(tfm) = self.tfm_for_font(font, size) else {
            return 0.0;
        };
        let z = (size * 65536.0).round() as i64;
        tfm.italic_scaled(code, z) as f64 / 65536.0
    }

    pub fn next_larger(&self, font: FontId, code: u8) -> Option<u8> {
        self.tfm_for_font(font, 10.0)?.next_larger(code)
    }

    pub fn ext_recipe(&self, font: FontId, code: u8) -> Option<[u8; 4]> {
        self.tfm_for_font(font, 10.0)?.ext_recipe(code)
    }

    pub fn has_code(&self, font: FontId, code: u8) -> bool {
        self.tfm_for_font(font, 10.0)
            .map(|t| t.has(code))
            .unwrap_or(false)
    }

    /// Select a Type1 face for a simple math character.  Lowercase/uppercase
    /// Latin and Greek use the TeX math italic family; digits and punctuation
    /// use the roman text font; other symbols try the symbols, extension and
    /// blackboard fonts.
    pub fn math_bold_text_run(&self, ch: char, size: f64) -> Option<(FontId, Rc<ShapedRun>)> {
        let font = self.text_font_sized(
            TextKey {
                family: crate::text::Family::Serif,
                bold: true,
                italic: false,
            },
            size,
        );
        self.shape_runs(font, size, &ch.to_string())
            .into_iter()
            .next()
    }

    pub fn math_bold_italic_run(&self, ch: char, size: f64) -> Option<(FontId, Rc<ShapedRun>)> {
        let design = if size < 5.5 {
            5
        } else if size < 6.5 {
            6
        } else if size < 7.5 {
            7
        } else if size < 8.5 {
            8
        } else if size < 9.5 {
            9
        } else {
            10
        };
        let font = *self.cm_bold_italic.get(&design)?;
        self.math_font_run(font, ch, size)
    }

    pub fn math_char_run(&self, ch: char, size: f64) -> Option<(FontId, Rc<ShapedRun>)> {
        let blackboard = matches!(
            ch,
            '\u{211d}'
                | '\u{2102}'
                | '\u{2115}'
                | '\u{211a}'
                | '\u{2124}'
                | '\u{210d}'
                | '\u{2119}'
                | '\u{2113}'
                | '\u{212c}'
                | '\u{2130}'
                | '\u{2131}'
                | '\u{2133}'
        ) || ('\u{1d538}'..='\u{1d56b}').contains(&ch)
            || ('\u{1d7d8}'..='\u{1d7e1}').contains(&ch);
        if blackboard {
            if let Some(font) = self.math_bb {
                use unicode_normalization::UnicodeNormalization;
                if let Some(base) = ch.to_string().nfkd().find(|c| c.is_ascii_alphanumeric()) {
                    if let Some(run) = self.math_font_run(font, base, size) {
                        return Some(run);
                    }
                }
                return self.math_font_run(font, ch, size);
            }
        }
        let letter = ch.is_ascii_alphabetic() || ('\u{0370}'..='\u{03ff}').contains(&ch);
        if letter {
            let font = self.math_italic_font(size)?;
            return self.math_font_run(font, ch, size);
        }
        if ch.is_ascii_digit() || "+()[]!?:;=".contains(ch) {
            // Math digits, operators and fences use the math text face
            // (CM/LM), even when \usepackage{times} changes body text.
            let font = self.math_text_font_sized(
                TextKey {
                    family: crate::text::Family::Serif,
                    bold: false,
                    italic: false,
                },
                size,
            );
            return self
                .shape_runs(font, size, &ch.to_string())
                .into_iter()
                .next();
        }
        if let Some(font) = self.math_italic_font(size) {
            if ",./<>".contains(ch) {
                if let Some(run) = self.math_font_run(font, ch, size) {
                    return Some(run);
                }
            }
        }
        // TeX's math symbols (CMSY/LMMathSymbols) carry bullets, arrows,
        // relations and delimiters; try them before italic fallbacks.
        if let Some(font) = self.math_symbol_face(size) {
            if let Some(run) = self.math_font_run(font, ch, size) {
                return Some(run);
            }
        }
        if let Some(font) = self.math_italic_font(size) {
            if let Some(run) = self.math_font_run(font, ch, size) {
                return Some(run);
            }
        }
        if let Some(font) = self.math_extension_face() {
            if let Some(run) = self.math_font_run(font, ch, size) {
                return Some(run);
            }
        }
        if let Some(font) = self.math_bb {
            if let Some(run) = self.math_font_run(font, ch, size) {
                return Some(run);
            }
        }
        None
    }

    pub fn caps_font(&self) -> FontId {
        if self.serif_font != SerifFont::LatinModern {
            if let Some(id) = self.cm_caps {
                return id;
            }
        }
        self.caps
    }

    pub fn math_font(&self) -> FontId {
        self.math
    }

    pub fn cm_slanted(&self) -> Option<FontId> {
        if self.serif_font == SerifFont::ComputerModern {
            self.cm_slanted
        } else {
            None
        }
    }

    pub fn fallback(&self, font: FontId) -> FontId {
        self.fallbacks.get(&font).copied().unwrap_or(font)
    }

    fn text_symbol_font(&self, ch: char, size: f64) -> Option<FontId> {
        match ch {
            '§' | '¶' => self.cm_symbols,
            '∗' | '†' | '‡' => self.math_symbol_face(size),
            _ => None,
        }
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
        let tfm = self.tfm_for_font(font, size);
        let primary_ok = |ch: char| {
            if ch == '\u{2026}' {
                // LaTeX's \textellipsis is three period glyphs; the shape
                // step expands it with the font's interword stretch.
                return true;
            }
            let Some(code) = self.char_code(ch) else {
                return false;
            };
            let typed = self.font(font).glyph_index(ch).is_some();
            let in_tfm = tfm
                .as_ref()
                .map(|tfm| code == 32 || tfm.has(code))
                .unwrap_or(true);
            in_tfm && (typed || (self.font(font).type1.is_some() && !self.ot1))
        };
        if text.chars().all(primary_ok) {
            return vec![(font, self.shape(font, size, text))];
        }
        let fallback = self.fallback(font);
        let mut runs: Vec<(usize, usize, FontId)> = Vec::new();
        let mut start = 0usize;
        let mut current = font;
        for (idx, ch) in text.char_indices() {
            let want = if primary_ok(ch) {
                font
            } else if let Some(sym) = self
                .text_symbol_font(ch, size)
                .filter(|f| self.font(*f).glyph_index(ch).is_some())
            {
                sym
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
                let s = text.get(a..b).filter(|s| !s.is_empty())?;
                if s.chars().count() == 1 {
                    let ch = s.chars().next()?;
                    if self.text_symbol_font(ch, size) == Some(f) {
                        if let Some(run) = self.math_font_run(f, ch, size) {
                            return Some(run);
                        }
                    }
                }
                Some((f, self.shape(f, size, s)))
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

    pub fn set_ot1(&mut self, ot1: bool) {
        self.ot1 = ot1;
    }

    pub fn tfm_for_font(&self, font: FontId, size: f64) -> Option<&crate::tfm::Tfm> {
        let data = self.font(font);
        if let Some(name) = data.tfm_name {
            self.tfms.get(name)
        } else {
            self.tfm_for(data.metrics, size)
        }
    }

    /// TFM family for a text font at a given size, following the NFSS design
    /// size ranges in Latin Modern's .fd files.
    pub fn tfm_for(&self, family: MetricsFamily, size: f64) -> Option<&crate::tfm::Tfm> {
        let base = match family {
            MetricsFamily::None => return None,
            MetricsFamily::Regular => match size {
                s if s < 5.5 => "lmr5",
                s if s < 6.5 => "lmr6",
                s if s < 7.5 => "lmr7",
                s if s < 8.5 => "lmr8",
                s if s < 9.5 => "lmr9",
                s if s < 11.0 => "lmr10",
                s if s < 15.0 => "lmr12",
                _ => "lmr17",
            },
            MetricsFamily::Bold => match size {
                s if s < 5.5 => "lmbx5",
                s if s < 6.5 => "lmbx6",
                s if s < 7.5 => "lmbx7",
                s if s < 8.5 => "lmbx8",
                s if s < 9.5 => "lmbx9",
                s if s < 11.0 => "lmbx10",
                _ => "lmbx12",
            },
            MetricsFamily::Italic => match size {
                s if s < 7.5 => "lmri7",
                s if s < 8.5 => "lmri8",
                s if s < 9.5 => "lmri9",
                s if s < 11.0 => "lmri10",
                _ => "lmri12",
            },
            MetricsFamily::BoldItalic => "lmbxi10",
            MetricsFamily::Sans => match size {
                s if s < 8.5 => "lmss8",
                s if s < 9.5 => "lmss9",
                s if s < 11.0 => "lmss10",
                s if s < 15.5 => "lmss12",
                _ => "lmss17",
            },
            MetricsFamily::SansBold => "lmssbx10",
            MetricsFamily::SansOblique => match size {
                s if s < 8.5 => "lmsso8",
                s if s < 9.5 => "lmsso9",
                s if s < 11.0 => "lmsso10",
                s if s < 15.5 => "lmsso12",
                _ => "lmsso17",
            },
            MetricsFamily::Mono => match size {
                s if s < 8.5 => "lmtt8",
                s if s < 9.5 => "lmtt9",
                s if s < 11.0 => "lmtt10",
                _ => "lmtt12",
            },
            MetricsFamily::Caps => "lmcsc10",
        };
        let key = format!("{}{base}", if self.ot1 { "rm-" } else { "ec-" });
        self.tfms.get(key.as_str())
    }

    fn shape_tfm(
        &self,
        font: FontId,
        size: f64,
        tfm: &crate::tfm::Tfm,
        text: &str,
    ) -> Option<ShapedRun> {
        if text.is_empty() {
            return Some(ShapedRun {
                width: 0.0,
                height: 0.0,
                depth: 0.0,
                glyphs: Vec::new(),
                font,
                size,
            });
        }
        let data = self.font(font);
        let size_sp = (size * 65536.0).round() as i64;
        let width_sp = |code: u8| -> i64 {
            if code == 32 {
                tfm.param_scaled(1, size_sp)
            } else {
                tfm.width_scaled(code, size_sp)
            }
        };

        #[derive(Clone)]
        enum Atom {
            Normal {
                code: u8,
                source: String,
            },
            /// A kern with no glyph (LaTeX's `\textellipsis` spacing).
            Kern {
                advance_sp: i64,
            },
            /// An OT1 `\accent` construction: two glyphs that occupy the
            /// width of the base character.  `overlay` is LaTeX's `\ooalign`
            /// form for accents below a tall base (base first, no rise).
            Accented {
                acc_code: u8,
                base_code: u8,
                skew_sp: i64,
                raise_sp: i64,
                overlay: bool,
            },
        }

        let mut atoms: Vec<Atom> = Vec::with_capacity(text.len());
        for ch in text.chars() {
            if ch == '\u{2026}' {
                // LaTeX's \textellipsis is three periods separated by
                // \fontdimen3 (the interword stretch), with a trailing kern.
                let kern = tfm.param_scaled(2, size_sp);
                for i in 0..3 {
                    atoms.push(Atom::Normal {
                        code: b'.',
                        source: ".".into(),
                    });
                    if i < 2 {
                        atoms.push(Atom::Kern { advance_sp: kern });
                    }
                }
                atoms.push(Atom::Kern { advance_sp: kern });
                continue;
            }
            if self.ot1 {
                if let Some((acc_code, base, below)) = ot1_decompose(ch) {
                    if let Some(base_code) = t1_code(base) {
                        if tfm.has(acc_code) && tfm.has(base_code) {
                            let base_h = tfm.height_scaled(base_code, size_sp);
                            let x_height = tfm.param_scaled(4, size_sp);
                            let acc_w = tfm.width_scaled(acc_code, size_sp);
                            let base_w = tfm.width_scaled(base_code, size_sp);
                            let mut skew_sp = ((base_w - acc_w) as f64 / 2.0).round() as i64;
                            let mut raise_sp = base_h - x_height;
                            let mut overlay = false;
                            if below && base_h != x_height {
                                // LaTeX's OT1 \c uses \ooalign for bases that
                                // are not exactly 1ex tall.
                                overlay = true;
                                raise_sp = 0;
                            }
                            if acc_code == 23 && base == 'A' {
                                // \r{A} is a hand-built composite: the ring is
                                // not centered, and it is raised by 67% of
                                // the difference between "!" and the x-height.
                                let exclam_h = tfm.height_scaled(b'!' as u8, size_sp);
                                skew_sp = 0;
                                raise_sp = ((exclam_h - x_height) as f64 * 0.67).round() as i64;
                            }
                            atoms.push(Atom::Accented {
                                acc_code,
                                base_code,
                                skew_sp,
                                raise_sp,
                                overlay,
                            });
                            continue;
                        }
                    }
                }
            }
            let code = self.char_code(ch)?;
            if code != 32 && !tfm.has(code) {
                return None;
            }
            atoms.push(Atom::Normal {
                code,
                source: ch.to_string(),
            });
        }

        // TeX's ligature program: repeatedly replace pairs, restarting at the
        // ligature so that f+f+i can become ffi.  Accent constructions are
        // separated from their neighbours by their accent kerns, so they do
        // not participate.
        let mut steps = 0usize;
        let mut i = 0usize;
        while i + 1 < atoms.len() && steps < 10_000 {
            steps += 1;
            let ligature = match (&atoms[i], &atoms[i + 1]) {
                (Atom::Normal { code: left, .. }, Atom::Normal { code: right, .. }) => {
                    tfm.ligature(*left, *right)
                }
                _ => None,
            };
            if let Some(lig) = ligature {
                let source = match (&atoms[i], &atoms[i + 1]) {
                    (Atom::Normal { source: a, .. }, Atom::Normal { source: b, .. }) => {
                        format!("{a}{b}")
                    }
                    _ => unreachable!(),
                };
                atoms[i] = Atom::Normal { code: lig, source };
                atoms.remove(i + 1);
            } else {
                i += 1;
            }
        }

        let mut glyphs: Vec<ShapedGlyph> = Vec::with_capacity(atoms.len());
        let mut width = 0.0f64;
        let mut height = 0.0f64;
        let mut depth = 0.0f64;
        for (index, atom) in atoms.iter().enumerate() {
            let next_normal = atoms.get(index + 1).and_then(|a| match a {
                Atom::Normal { code, .. } => Some(*code),
                _ => None,
            });
            match atom {
                Atom::Kern { advance_sp } => {
                    let advance = *advance_sp as f64 / 65536.0;
                    if let Some(last) = glyphs.last_mut() {
                        last.advance += advance;
                    }
                    width += advance;
                }
                Atom::Normal { code, source } => {
                    let ch = self.code_char(*code)?;
                    // A T1 composite slot may have no cmap entry in the
                    // bundled TTF face even though the Type1 program has the
                    // glyph at that code.  Give it a synthetic gid so the
                    // writer can embed the Type1 font instead of switching
                    // the whole face to CID/Identity-H.
                    let gid = data.glyph_index(ch).or_else(|| {
                        if data.type1.is_some() && !self.ot1 {
                            Some(0xF000u16 | *code as u16)
                        } else {
                            None
                        }
                    })?;
                    let base_sp = width_sp(*code);
                    data.tfm_widths
                        .borrow_mut()
                        .insert(gid, base_sp as f32 / 65536.0 / size as f32);
                    data.t1_codes.borrow_mut().insert(gid, *code);
                    let mut advance_sp = base_sp;
                    if let Some(next) = next_normal {
                        advance_sp += tfm.kern_scaled(*code, next, size_sp);
                    }
                    self.record_unicode(font, gid, source);
                    glyphs.push(ShapedGlyph {
                        gid,
                        advance: advance_sp as f64 / 65536.0,
                        x_offset: 0.0,
                        y_offset: 0.0,
                        cluster: index as u32,
                    });
                    width += advance_sp as f64 / 65536.0;
                    height = height.max(tfm.height_scaled(*code, size_sp) as f64 / 65536.0);
                    depth = depth.max(tfm.depth_scaled(*code, size_sp) as f64 / 65536.0);
                }
                Atom::Accented {
                    acc_code,
                    base_code,
                    skew_sp,
                    raise_sp,
                    overlay,
                } => {
                    let acc_ch = ot1_accent_char(*acc_code)?;
                    let base_ch = self.code_char(*base_code)?;
                    let acc_gid = data.glyph_index(acc_ch)?;
                    let base_gid = data.glyph_index(base_ch)?;
                    let base_sp = tfm.width_scaled(*base_code, size_sp);
                    data.tfm_widths.borrow_mut().insert(
                        acc_gid,
                        tfm.width_scaled(*acc_code, size_sp) as f32 / 65536.0 / size as f32,
                    );
                    data.tfm_widths
                        .borrow_mut()
                        .insert(base_gid, base_sp as f32 / 65536.0 / size as f32);
                    data.t1_codes.borrow_mut().insert(acc_gid, *acc_code);
                    data.t1_codes.borrow_mut().insert(base_gid, *base_code);
                    let mut advance_sp = base_sp;
                    if let Some(next) = next_normal {
                        advance_sp += tfm.kern_scaled(*base_code, next, size_sp);
                    }
                    if let Some(src) = ot1_char(*acc_code) {
                        self.record_unicode(font, acc_gid, &src.to_string());
                    }
                    self.record_unicode(font, base_gid, &base_ch.to_string());
                    let skew = *skew_sp as f64 / 65536.0;
                    let raise = *raise_sp as f64 / 65536.0;
                    let advance = advance_sp as f64 / 65536.0;
                    if *overlay {
                        // base, then the below-accent overlaid at the same
                        // baseline; the accent has zero width.
                        glyphs.push(ShapedGlyph {
                            gid: base_gid,
                            advance: 0.0,
                            x_offset: 0.0,
                            y_offset: 0.0,
                            cluster: index as u32,
                        });
                        glyphs.push(ShapedGlyph {
                            gid: acc_gid,
                            advance,
                            x_offset: skew,
                            y_offset: 0.0,
                            cluster: index as u32,
                        });
                        width += advance;
                    } else {
                        glyphs.push(ShapedGlyph {
                            gid: acc_gid,
                            advance: 0.0,
                            x_offset: skew,
                            y_offset: -raise,
                            cluster: index as u32,
                        });
                        glyphs.push(ShapedGlyph {
                            gid: base_gid,
                            advance,
                            x_offset: 0.0,
                            y_offset: 0.0,
                            cluster: index as u32,
                        });
                        width += advance;
                    }
                    let base_h = tfm.height_scaled(*base_code, size_sp) as f64 / 65536.0;
                    let base_d = tfm.depth_scaled(*base_code, size_sp) as f64 / 65536.0;
                    let acc_h = tfm.height_scaled(*acc_code, size_sp) as f64 / 65536.0;
                    let acc_d = tfm.depth_scaled(*acc_code, size_sp) as f64 / 65536.0;
                    height = height.max(if *overlay {
                        base_h
                    } else {
                        base_h.max(acc_h + raise)
                    });
                    depth = depth.max(base_d.max(acc_d - raise));
                }
            }
        }
        Some(ShapedRun {
            width,
            height,
            depth,
            glyphs,
            font,
            size,
        })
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
        if let Some(tfm) = self.tfm_for_font(font, size) {
            if let Some(run) = self.shape_tfm(font, size, tfm, text) {
                if std::env::var("LRS_DEBUG_SHAPE").is_ok() && text.contains("Rotated") {
                    eprintln!(
                        "shape_tfm {text:?} w={} h={} d={}",
                        run.width, run.height, run.depth
                    );
                }
                return run;
            }
            if std::env::var("LRS_DEBUG_SHAPE").is_ok() && text.contains("Rotated") {
                eprintln!(
                    "shape_tfm FAILED for {text:?} font={} size={size}",
                    data.name
                );
            }
        }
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

/// Map a T1 (Cork) encoding slot to the Unicode character rendered by the
/// Latin Modern OpenType fonts.  Slots 0..15 are combining accents and are not
/// reached by text shaping.
pub fn t1_char(code: u8) -> Option<char> {
    Some(match code {
        16 => '\u{201c}',
        17 => '\u{201d}',
        18 => '\u{201e}',
        19 => '\u{00ab}',
        20 => '\u{00bb}',
        21 => '\u{2013}',
        22 => '\u{2014}',
        25 => '\u{0131}',
        26 => '\u{0237}',
        27 => '\u{fb00}',
        28 => '\u{fb01}',
        29 => '\u{fb02}',
        30 => '\u{fb03}',
        31 => '\u{fb04}',
        32 => ' ',
        39 => '\u{2019}',
        96 => '\u{2018}',
        33..=126 => char::from_u32(code as u32)?,
        128..=255 => char::from_u32(code as u32)?,
        _ => return None,
    })
}

/// Reverse of [`t1_char`] for characters that can appear in source text.
pub fn t1_code(ch: char) -> Option<u8> {
    t1_code_impl(ch, true)
}

/// The subset of [`t1_code`] that OT1 documents may use as a fallback for
/// characters OT1 lacks.  The T1-specific slots for \ss, \oe, \L, section
/// and friends must not leak into OT1: those fonts keep their own (often
/// historical) slot assignments.
fn t1_fallback_code(ch: char) -> Option<u8> {
    t1_code_impl(ch, false)
}

/// T1's single-slot composites (\DeclareTextComposite in t1enc.def).
fn t1_composite(ch: char) -> Option<u8> {
    Some(match ch {
        '\u{00c0}' => 192,
        '\u{00c1}' => 193,
        '\u{00c2}' => 194,
        '\u{00c3}' => 195,
        '\u{00c4}' => 196,
        '\u{00c5}' => 197,
        '\u{00c7}' => 199,
        '\u{00c8}' => 200,
        '\u{00c9}' => 201,
        '\u{00ca}' => 202,
        '\u{00cb}' => 203,
        '\u{00cc}' => 204,
        '\u{00cd}' => 205,
        '\u{00ce}' => 206,
        '\u{00cf}' => 207,
        '\u{00d1}' => 209,
        '\u{00d2}' => 210,
        '\u{00d3}' => 211,
        '\u{00d4}' => 212,
        '\u{00d5}' => 213,
        '\u{00d6}' => 214,
        '\u{00d9}' => 217,
        '\u{00da}' => 218,
        '\u{00db}' => 219,
        '\u{00dc}' => 220,
        '\u{00dd}' => 221,
        '\u{00e0}' => 224,
        '\u{00e1}' => 225,
        '\u{00e2}' => 226,
        '\u{00e3}' => 227,
        '\u{00e4}' => 228,
        '\u{00e5}' => 229,
        '\u{00e7}' => 231,
        '\u{00e8}' => 232,
        '\u{00e9}' => 233,
        '\u{00ea}' => 234,
        '\u{00eb}' => 235,
        '\u{00ec}' => 236,
        '\u{00ed}' => 237,
        '\u{00ee}' => 238,
        '\u{00ef}' => 239,
        '\u{00f1}' => 241,
        '\u{00f2}' => 242,
        '\u{00f3}' => 243,
        '\u{00f4}' => 244,
        '\u{00f5}' => 245,
        '\u{00f6}' => 246,
        '\u{00f9}' => 249,
        '\u{00fa}' => 250,
        '\u{00fb}' => 251,
        '\u{00fc}' => 252,
        '\u{00fd}' => 253,
        '\u{00ff}' => 184,
        '\u{0102}' => 128,
        '\u{0103}' => 160,
        '\u{0104}' => 129,
        '\u{0105}' => 161,
        '\u{0106}' => 130,
        '\u{0107}' => 162,
        '\u{010c}' => 131,
        '\u{010d}' => 163,
        '\u{010e}' => 132,
        '\u{010f}' => 164,
        '\u{0118}' => 134,
        '\u{0119}' => 166,
        '\u{011a}' => 133,
        '\u{011b}' => 165,
        '\u{011e}' => 135,
        '\u{011f}' => 167,
        '\u{0130}' => 157,
        '\u{0139}' => 136,
        '\u{013a}' => 168,
        '\u{013d}' => 137,
        '\u{013e}' => 169,
        '\u{0143}' => 139,
        '\u{0144}' => 171,
        '\u{0147}' => 140,
        '\u{0148}' => 172,
        '\u{0150}' => 142,
        '\u{0151}' => 174,
        '\u{0154}' => 143,
        '\u{0155}' => 175,
        '\u{0158}' => 144,
        '\u{0159}' => 176,
        '\u{015a}' => 145,
        '\u{015b}' => 177,
        '\u{015e}' => 147,
        '\u{015f}' => 179,
        '\u{0160}' => 146,
        '\u{0161}' => 178,
        '\u{0162}' => 149,
        '\u{0163}' => 181,
        '\u{0164}' => 148,
        '\u{0165}' => 180,
        '\u{016e}' => 151,
        '\u{016f}' => 183,
        '\u{0170}' => 150,
        '\u{0171}' => 182,
        '\u{0178}' => 152,
        '\u{0179}' => 153,
        '\u{017a}' => 185,
        '\u{017b}' => 155,
        '\u{017c}' => 187,
        '\u{017d}' => 154,
        '\u{017e}' => 186,
        _ => return None,
    })
}

fn t1_code_impl(ch: char, t1_specials: bool) -> Option<u8> {
    if t1_specials && let Some(code) = t1_composite(ch) {
        return Some(code);
    }
    Some(match ch {
        ' ' => 32,
        '\u{2018}' => 96,
        '\u{2019}' => 39,
        '\u{201c}' => 16,
        '\u{201d}' => 17,
        '\u{201e}' => 18,
        '\u{00ab}' => 19,
        '\u{00bb}' => 20,
        '\u{2013}' => 21,
        '\u{2014}' => 22,
        '\u{0131}' => 25,
        '\u{0237}' => 26,
        // T1's slots differ from Unicode for these letters/punctuation.
        '\u{0141}' if t1_specials => 138, // L
        '\u{0142}' if t1_specials => 170, // l
        '\u{0152}' if t1_specials => 215, // OE
        '\u{0153}' if t1_specials => 247, // oe
        '\u{00df}' if t1_specials => 255, // ss
        '\u{1e9e}' if t1_specials => 223, // SS
        '\u{0132}' if t1_specials => 156, // IJ
        '\u{0133}' if t1_specials => 188, // ij
        '\u{014a}' if t1_specials => 141, // NG
        '\u{014b}' if t1_specials => 173, // ng
        '\u{00a1}' if t1_specials => 189, // exclamdown
        '\u{00bf}' if t1_specials => 190, // questiondown
        '\u{00a3}' if t1_specials => 191, // sterling
        '\u{00a7}' if t1_specials => 159, // section
        '\u{fb00}' => 27,
        '\u{fb01}' => 28,
        '\u{fb02}' => 29,
        '\u{fb03}' => 30,
        '\u{fb04}' => 31,
        '\u{0027}' => 39,
        '\u{0060}' => 96,
        c if (33..=255).contains(&(c as u32)) => c as u8,
        _ => return None,
    })
}

/// Decode an OT1 (TeX 'cm' encoding) slot to the character that pdfTeX's
/// ToUnicode entry reports for it.  Accent slots live at 18..24 and 94..127,
/// unlike T1's 0..15.
pub fn ot1_char(code: u8) -> Option<char> {
    Some(match code {
        0 => '\u{0393}',
        1 => '\u{0394}',
        2 => '\u{0398}',
        3 => '\u{039b}',
        4 => '\u{039e}',
        5 => '\u{03a0}',
        6 => '\u{03a3}',
        7 => '\u{03a5}',
        8 => '\u{03a6}',
        9 => '\u{03a8}',
        10 => '\u{03a9}',
        11 => '\u{fb00}',
        12 => '\u{fb01}',
        13 => '\u{fb02}',
        14 => '\u{fb03}',
        15 => '\u{fb04}',
        16 => '\u{0131}',
        17 => '\u{0237}',
        18 => '\u{0060}',
        19 => '\u{00b4}',
        20 => '\u{02c7}',
        21 => '\u{02d8}',
        22 => '\u{00af}',
        23 => '\u{02da}',
        24 => '\u{00b8}',
        25 => '\u{00df}',
        26 => '\u{00e6}',
        27 => '\u{0153}',
        28 => '\u{00f8}',
        29 => '\u{00c6}',
        30 => '\u{0152}',
        31 => '\u{00d8}',
        34 => '\u{201d}',
        39 => '\u{2019}',
        60 => '\u{00a1}',
        62 => '\u{00bf}',
        92 => '\u{201c}',
        94 => '\u{02c6}',
        95 => '\u{02d9}',
        96 => '\u{2018}',
        123 => '\u{2013}',
        124 => '\u{2014}',
        125 => '\u{02dd}',
        126 => '\u{02dc}',
        127 => '\u{00a8}',
        _ => return t1_char(code),
    })
}

/// Reverse of [`ot1_char`] for accent glyphs and other slots whose OT1 and
/// T1 codes differ.  Plain ASCII keeps the T1 mapping, which agrees with OT1.
pub fn ot1_code(ch: char) -> Option<u8> {
    Some(match ch {
        '\u{0131}' => 16,
        '\u{0237}' => 17,
        '\u{00b4}' => 19,
        '\u{02c7}' => 20,
        '\u{02d8}' => 21,
        '\u{00af}' => 22,
        '\u{02da}' => 23,
        '\u{00b8}' => 24,
        '\u{00df}' => 25,
        '\u{00e6}' => 26,
        '\u{0153}' => 27,
        '\u{00f8}' => 28,
        '\u{00c6}' => 29,
        '\u{0152}' => 30,
        '\u{00d8}' => 31,
        '\u{201d}' => 34,
        '\u{201c}' => 92,
        '\u{02c6}' => 94,
        '\u{02d9}' => 95,
        '\u{2018}' => 96,
        '\u{2013}' => 123,
        '\u{2014}' => 124,
        '\u{02dd}' => 125,
        '\u{02dc}' => 126,
        '\u{00a8}' => 127,
        '\u{fb00}' => 11,
        '\u{fb01}' => 12,
        '\u{fb02}' => 13,
        '\u{fb03}' => 14,
        '\u{fb04}' => 15,
        _ => return None,
    })
}

/// Decompose a precomposed Latin letter into the OT1 accent and base slots
/// that pdfLaTeX's `\accent` construction uses.  The bool marks accents that
/// sit below the base (cedilla), for which LaTeX overlays instead of shifting
/// when the base is taller than the font's x-height.
fn ot1_decompose(ch: char) -> Option<(u8, char, bool)> {
    Some(match ch {
        // grave 18
        '\u{00e0}' => (18, 'a', false),
        '\u{00e8}' => (18, 'e', false),
        '\u{00ec}' => (18, '\u{0131}', false),
        '\u{00f2}' => (18, 'o', false),
        '\u{00f9}' => (18, 'u', false),
        '\u{01f9}' => (18, 'n', false),
        '\u{1ef3}' => (18, 'y', false),
        '\u{00c0}' => (18, 'A', false),
        '\u{00c8}' => (18, 'E', false),
        '\u{00cc}' => (18, 'I', false),
        '\u{00d2}' => (18, 'O', false),
        '\u{00d9}' => (18, 'U', false),
        '\u{01f8}' => (18, 'N', false),
        '\u{1ef2}' => (18, 'Y', false),
        // acute 19
        '\u{00e1}' => (19, 'a', false),
        '\u{0107}' => (19, 'c', false),
        '\u{00e9}' => (19, 'e', false),
        '\u{00ed}' => (19, '\u{0131}', false),
        '\u{1e31}' => (19, 'k', false),
        '\u{013a}' => (19, 'l', false),
        '\u{1e3f}' => (19, 'm', false),
        '\u{0144}' => (19, 'n', false),
        '\u{00f3}' => (19, 'o', false),
        '\u{1e55}' => (19, 'p', false),
        '\u{0155}' => (19, 'r', false),
        '\u{015b}' => (19, 's', false),
        '\u{00fa}' => (19, 'u', false),
        '\u{1e83}' => (19, 'w', false),
        '\u{00fd}' => (19, 'y', false),
        '\u{017a}' => (19, 'z', false),
        '\u{00c1}' => (19, 'A', false),
        '\u{0106}' => (19, 'C', false),
        '\u{00c9}' => (19, 'E', false),
        '\u{00cd}' => (19, 'I', false),
        '\u{1e30}' => (19, 'K', false),
        '\u{0139}' => (19, 'L', false),
        '\u{1e3e}' => (19, 'M', false),
        '\u{0143}' => (19, 'N', false),
        '\u{00d3}' => (19, 'O', false),
        '\u{1e54}' => (19, 'P', false),
        '\u{0154}' => (19, 'R', false),
        '\u{015a}' => (19, 'S', false),
        '\u{00da}' => (19, 'U', false),
        '\u{1e82}' => (19, 'W', false),
        '\u{00dd}' => (19, 'Y', false),
        '\u{0179}' => (19, 'Z', false),
        // circumflex 94 (OT1 uses the ascii-circumflex glyph)
        '\u{00e2}' => (94, 'a', false),
        '\u{0109}' => (94, 'c', false),
        '\u{00ea}' => (94, 'e', false),
        '\u{011d}' => (94, 'g', false),
        '\u{0125}' => (94, 'h', false),
        '\u{00ee}' => (94, '\u{0131}', false),
        '\u{0135}' => (94, '\u{0237}', false),
        '\u{00f4}' => (94, 'o', false),
        '\u{015d}' => (94, 's', false),
        '\u{00fb}' => (94, 'u', false),
        '\u{0175}' => (94, 'w', false),
        '\u{0177}' => (94, 'y', false),
        '\u{00c2}' => (94, 'A', false),
        '\u{0108}' => (94, 'C', false),
        '\u{00ca}' => (94, 'E', false),
        '\u{011c}' => (94, 'G', false),
        '\u{0124}' => (94, 'H', false),
        '\u{00ce}' => (94, 'I', false),
        '\u{0134}' => (94, 'J', false),
        '\u{00d4}' => (94, 'O', false),
        '\u{015c}' => (94, 'S', false),
        '\u{00db}' => (94, 'U', false),
        '\u{0174}' => (94, 'W', false),
        '\u{0176}' => (94, 'Y', false),
        // tilde 126
        '\u{00e3}' => (126, 'a', false),
        '\u{1ebd}' => (126, 'e', false),
        '\u{0129}' => (126, '\u{0131}', false),
        '\u{00f1}' => (126, 'n', false),
        '\u{00f5}' => (126, 'o', false),
        '\u{0169}' => (126, 'u', false),
        '\u{1e7d}' => (126, 'v', false),
        '\u{1ef9}' => (126, 'y', false),
        '\u{00c3}' => (126, 'A', false),
        '\u{1ebc}' => (126, 'E', false),
        '\u{0128}' => (126, 'I', false),
        '\u{00d1}' => (126, 'N', false),
        '\u{00d5}' => (126, 'O', false),
        '\u{0168}' => (126, 'U', false),
        '\u{1e7c}' => (126, 'V', false),
        '\u{1ef8}' => (126, 'Y', false),
        // dieresis 127
        '\u{00e4}' => (127, 'a', false),
        '\u{00eb}' => (127, 'e', false),
        '\u{00ef}' => (127, '\u{0131}', false),
        '\u{00f6}' => (127, 'o', false),
        '\u{00fc}' => (127, 'u', false),
        '\u{1e85}' => (127, 'w', false),
        '\u{00ff}' => (127, 'y', false),
        '\u{1e97}' => (127, 't', false),
        '\u{00c4}' => (127, 'A', false),
        '\u{00cb}' => (127, 'E', false),
        '\u{00cf}' => (127, 'I', false),
        '\u{00d6}' => (127, 'O', false),
        '\u{00dc}' => (127, 'U', false),
        '\u{1e84}' => (127, 'W', false),
        '\u{0178}' => (127, 'Y', false),
        // macron 22
        '\u{0101}' => (22, 'a', false),
        '\u{0113}' => (22, 'e', false),
        '\u{012b}' => (22, '\u{0131}', false),
        '\u{014d}' => (22, 'o', false),
        '\u{016b}' => (22, 'u', false),
        '\u{0233}' => (22, 'y', false),
        '\u{0100}' => (22, 'A', false),
        '\u{0112}' => (22, 'E', false),
        '\u{012a}' => (22, 'I', false),
        '\u{014c}' => (22, 'O', false),
        '\u{016a}' => (22, 'U', false),
        '\u{0232}' => (22, 'Y', false),
        // breve 21
        '\u{0103}' => (21, 'a', false),
        '\u{0115}' => (21, 'e', false),
        '\u{011f}' => (21, 'g', false),
        '\u{012d}' => (21, '\u{0131}', false),
        '\u{014f}' => (21, 'o', false),
        '\u{016d}' => (21, 'u', false),
        '\u{0102}' => (21, 'A', false),
        '\u{0114}' => (21, 'E', false),
        '\u{011e}' => (21, 'G', false),
        '\u{012c}' => (21, 'I', false),
        '\u{014e}' => (21, 'O', false),
        '\u{016c}' => (21, 'U', false),
        // caron 20
        '\u{010d}' => (20, 'c', false),
        '\u{010f}' => (20, 'd', false),
        '\u{011b}' => (20, 'e', false),
        '\u{01e7}' => (20, 'g', false),
        '\u{01e9}' => (20, 'k', false),
        '\u{013e}' => (20, 'l', false),
        '\u{0148}' => (20, 'n', false),
        '\u{0159}' => (20, 'r', false),
        '\u{0161}' => (20, 's', false),
        '\u{0165}' => (20, 't', false),
        '\u{017e}' => (20, 'z', false),
        '\u{010c}' => (20, 'C', false),
        '\u{010e}' => (20, 'D', false),
        '\u{011a}' => (20, 'E', false),
        '\u{01e6}' => (20, 'G', false),
        '\u{01e8}' => (20, 'K', false),
        '\u{013d}' => (20, 'L', false),
        '\u{0147}' => (20, 'N', false),
        '\u{0158}' => (20, 'R', false),
        '\u{0160}' => (20, 'S', false),
        '\u{0164}' => (20, 'T', false),
        '\u{017d}' => (20, 'Z', false),
        // ring 23
        '\u{00e5}' => (23, 'a', false),
        '\u{016f}' => (23, 'u', false),
        '\u{1e98}' => (23, 'w', false),
        '\u{1e99}' => (23, 'y', false),
        '\u{00c5}' => (23, 'A', false),
        '\u{016e}' => (23, 'U', false),
        // cedilla 24 (below; LaTeX overlays when the base is not x-height)
        '\u{00e7}' => (24, 'c', true),
        '\u{0123}' => (24, 'g', true),
        '\u{0137}' => (24, 'k', true),
        '\u{013c}' => (24, 'l', true),
        '\u{0146}' => (24, 'n', true),
        '\u{0157}' => (24, 'r', true),
        '\u{015f}' => (24, 's', true),
        '\u{0163}' => (24, 't', true),
        '\u{00c7}' => (24, 'C', true),
        '\u{0122}' => (24, 'G', true),
        '\u{0136}' => (24, 'K', true),
        '\u{013b}' => (24, 'L', true),
        '\u{0145}' => (24, 'N', true),
        '\u{0156}' => (24, 'R', true),
        '\u{015e}' => (24, 'S', true),
        '\u{0162}' => (24, 'T', true),
        // dot above 95
        '\u{010b}' => (95, 'c', false),
        '\u{0117}' => (95, 'e', false),
        '\u{0121}' => (95, 'g', false),
        '\u{1e0b}' => (95, 'd', false),
        '\u{017c}' => (95, 'z', false),
        '\u{010a}' => (95, 'C', false),
        '\u{0116}' => (95, 'E', false),
        '\u{0120}' => (95, 'G', false),
        '\u{1e0a}' => (95, 'D', false),
        '\u{017b}' => (95, 'Z', false),
        // double acute 125
        '\u{0151}' => (125, 'o', false),
        '\u{0171}' => (125, 'u', false),
        '\u{0150}' => (125, 'O', false),
        '\u{0170}' => (125, 'U', false),
        _ => return None,
    })
}

fn ot1_accent_char(code: u8) -> Option<char> {
    match code {
        18..=24 | 94 | 95 | 125..=127 => ot1_char(code),
        _ => None,
    }
}

/// NFSS design-size selection for Latin Modern (see t1lmr.fd and friends).
fn design_size(family: crate::text::Family, bold: bool, italic: bool, size: f64) -> u16 {
    use crate::text::Family;
    match family {
        Family::Serif => {
            if bold && italic {
                10
            } else if italic {
                if size < 7.5 {
                    7
                } else if size < 8.5 {
                    8
                } else if size < 9.5 {
                    9
                } else if size < 11.0 {
                    10
                } else {
                    12
                }
            } else if bold {
                if size < 5.5 {
                    5
                } else if size < 6.5 {
                    6
                } else if size < 7.5 {
                    7
                } else if size < 8.5 {
                    8
                } else if size < 9.5 {
                    9
                } else if size < 11.0 {
                    10
                } else {
                    12
                }
            } else if size < 5.5 {
                5
            } else if size < 6.5 {
                6
            } else if size < 7.5 {
                7
            } else if size < 8.5 {
                8
            } else if size < 9.5 {
                9
            } else if size < 11.0 {
                10
            } else if size < 15.0 {
                12
            } else {
                17
            }
        }
        Family::Sans => {
            if bold {
                10
            } else if size < 8.5 {
                8
            } else if size < 9.5 {
                9
            } else if size < 11.0 {
                10
            } else if size < 15.5 {
                12
            } else {
                17
            }
        }
        Family::Mono => {
            if size < 8.5 {
                8
            } else if size < 9.5 {
                9
            } else if size < 11.0 {
                10
            } else {
                12
            }
        }
    }
}
