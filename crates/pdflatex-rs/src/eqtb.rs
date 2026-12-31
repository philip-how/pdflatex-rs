//! The table of equivalents (`tex.web` §220-255) and the save stack (§268-284).
//!
//! The control-sequence table (interned byte names) is separate from the
//! storage of meanings.  Meanings and every parameter/register family have
//! their own typed arrays; nothing is packed into one word-addressed `eqtb`
//! area.  Registers are dense below 256 and sparse up to 32767 (e-TeX).
//!
//! Every save-stack entry records a typed location, the old value and the
//! level it belonged to, so restoring is one routine rather than one per
//! table (`etex.ch` §19.277-19.284).

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::hash::BuildHasher;
use std::sync::Arc;

use crate::cmd;
use crate::dump::SliceBincodeReader;
use crate::ids::*;
use crate::token::Token;

// §220: fixed locations.  Active characters and one-character control
// sequences have fixed ids; multiletter names are allocated dynamically.
pub const ACTIVE_BASE: usize = 1;
pub const SINGLE_BASE: usize = ACTIVE_BASE + 256;
pub const NULL_CS: usize = SINGLE_BASE + 256;
pub const FROZEN_CONTROL_SEQUENCE: usize = NULL_CS + 1;
pub const FROZEN_PROTECTION: usize = FROZEN_CONTROL_SEQUENCE;
pub const FROZEN_CR: usize = FROZEN_CONTROL_SEQUENCE + 1;
pub const FROZEN_END_GROUP: usize = FROZEN_CONTROL_SEQUENCE + 2;
pub const FROZEN_RIGHT: usize = FROZEN_CONTROL_SEQUENCE + 3;
pub const FROZEN_FI: usize = FROZEN_CONTROL_SEQUENCE + 4;
pub const FROZEN_END_TEMPLATE: usize = FROZEN_CONTROL_SEQUENCE + 5;
pub const FROZEN_ENDV: usize = FROZEN_CONTROL_SEQUENCE + 6;
pub const FROZEN_RELAX: usize = FROZEN_CONTROL_SEQUENCE + 7;
pub const END_WRITE: usize = FROZEN_CONTROL_SEQUENCE + 8;
pub const FROZEN_DONT_EXPAND: usize = FROZEN_CONTROL_SEQUENCE + 9;
/// §220/§1254: `font_id_base + f` is the frozen identifier of font `f`;
/// `\nullfont` is font 0's identifier.  The first 256 font ids use the
/// permanent slots between `font_id_base` and `frozen_primitive`.  TeX
/// reserves `font_max+1` identifiers after the hash region; this engine's
/// hash table grows without a fixed ceiling, so ids beyond these 256 slots
/// are given frozen slots appended to the cs table (and deliberately kept
/// out of its hash), never addresses inside the interned-name region.
pub const FONT_ID_BASE: usize = FROZEN_CONTROL_SEQUENCE + 10;
pub const FROZEN_NULL_FONT: usize = FONT_ID_BASE;
pub const FONT_ID_SLOTS: usize = 256;
/// pdfTeX's internalised `\pdfprimitive` marker (`pdftex.web` §28).  In
/// pdfTeX this number is `frozen_control_sequence+11`, inside the font-id
/// range; keep it in the one spare slot so the two cannot collide.
pub const FROZEN_PRIMITIVE: usize = FONT_ID_BASE + FONT_ID_SLOTS;
pub const UNDEFINED_CONTROL_SEQUENCE: usize = FROZEN_PRIMITIVE + 1;
/// First dynamically allocated multiletter control sequence.
pub const HASH_BASE: usize = UNDEFINED_CONTROL_SEQUENCE + 1;

pub const MAX_REGISTER: u16 = 32767;

// Integer parameter codes (§230).
pub const PRETOLERANCE_CODE: usize = 0;
pub const TOLERANCE_CODE: usize = 1;
pub const LINE_PENALTY_CODE: usize = 2;
pub const HYPHEN_PENALTY_CODE: usize = 3;
pub const EX_HYPHEN_PENALTY_CODE: usize = 4;
pub const CLUB_PENALTY_CODE: usize = 5;
pub const WIDOW_PENALTY_CODE: usize = 6;
pub const DISPLAY_WIDOW_PENALTY_CODE: usize = 7;
pub const BROKEN_PENALTY_CODE: usize = 8;
pub const BIN_OP_PENALTY_CODE: usize = 9;
pub const REL_PENALTY_CODE: usize = 10;
pub const PRE_DISPLAY_PENALTY_CODE: usize = 11;
pub const POST_DISPLAY_PENALTY_CODE: usize = 12;
pub const INTER_LINE_PENALTY_CODE: usize = 13;
pub const DOUBLE_HYPHEN_DEMERITS_CODE: usize = 14;
pub const FINAL_HYPHEN_DEMERITS_CODE: usize = 15;
pub const ADJ_DEMERITS_CODE: usize = 16;
pub const MAG_CODE: usize = 17;
pub const DELIMITER_FACTOR_CODE: usize = 18;
pub const LOOSENESS_CODE: usize = 19;
pub const TIME_CODE: usize = 20;
pub const DAY_CODE: usize = 21;
pub const MONTH_CODE: usize = 22;
pub const YEAR_CODE: usize = 23;
pub const SHOW_BOX_BREADTH_CODE: usize = 24;
pub const SHOW_BOX_DEPTH_CODE: usize = 25;
pub const HBADNESS_CODE: usize = 26;
pub const VBADNESS_CODE: usize = 27;
pub const PAUSING_CODE: usize = 28;
pub const TRACING_ONLINE_CODE: usize = 29;
pub const TRACING_MACROS_CODE: usize = 30;
pub const TRACING_STATS_CODE: usize = 31;
pub const TRACING_PARAGRAPHS_CODE: usize = 32;
pub const TRACING_PAGES_CODE: usize = 33;
pub const TRACING_OUTPUT_CODE: usize = 34;
pub const TRACING_LOST_CHARS_CODE: usize = 35;
pub const TRACING_COMMANDS_CODE: usize = 36;
pub const TRACING_RESTORES_CODE: usize = 37;
pub const UC_HYPH_CODE: usize = 38;
pub const OUTPUT_PENALTY_CODE: usize = 39;
pub const MAX_DEAD_CYCLES_CODE: usize = 40;
pub const HANG_AFTER_CODE: usize = 41;
pub const FLOATING_PENALTY_CODE: usize = 42;
pub const GLOBAL_DEFS_CODE: usize = 43;
pub const CUR_FAM_CODE: usize = 44;
pub const ESCAPE_CHAR_CODE: usize = 45;
pub const DEFAULT_HYPHEN_CHAR_CODE: usize = 46;
pub const DEFAULT_SKEW_CHAR_CODE: usize = 47;
pub const END_LINE_CHAR_CODE: usize = 48;
pub const NEW_LINE_CHAR_CODE: usize = 49;
pub const LANGUAGE_CODE: usize = 50;
pub const LEFT_HYPHEN_MIN_CODE: usize = 51;
pub const RIGHT_HYPHEN_MIN_CODE: usize = 52;
pub const HOLDING_INSERTS_CODE: usize = 53;
pub const ERROR_CONTEXT_LINES_CODE: usize = 54;
// §pdftex §32a: pdfTeX's integer parameters (codes 55..91).
pub const PDF_OUTPUT_CODE: usize = 55;
pub const PDF_COMPRESS_LEVEL_CODE: usize = 56;
pub const PDF_OBJCOMPRESSLEVEL_CODE: usize = 57;
pub const PDF_DECIMAL_DIGITS_CODE: usize = 58;
pub const PDF_MOVE_CHARS_CODE: usize = 59;
pub const PDF_IMAGE_RESOLUTION_CODE: usize = 60;
pub const PDF_PK_RESOLUTION_CODE: usize = 61;
pub const PDF_UNIQUE_RESNAME_CODE: usize = 62;
pub const PDF_OPTION_ALWAYS_USE_PDFPAGEBOX_CODE: usize = 63;
pub const PDF_OPTION_PDF_INCLUSION_ERRORLEVEL_CODE: usize = 64;
pub const PDF_MAJOR_VERSION_CODE: usize = 65;
pub const PDF_MINOR_VERSION_CODE: usize = 66;
pub const PDF_FORCE_PAGEBOX_CODE: usize = 67;
pub const PDF_PAGEBOX_CODE: usize = 68;
pub const PDF_INCLUSION_ERRORLEVEL_CODE: usize = 69;
pub const PDF_GAMMA_CODE: usize = 70;
pub const PDF_IMAGE_GAMMA_CODE: usize = 71;
pub const PDF_IMAGE_HICOLOR_CODE: usize = 72;
pub const PDF_IMAGE_APPLY_GAMMA_CODE: usize = 73;
pub const PDF_ADJUST_SPACING_CODE: usize = 74;
pub const PDF_PROTRUDE_CHARS_CODE: usize = 75;
pub const PDF_TRACING_FONTS_CODE: usize = 76;
pub const PDF_ADJUST_INTERWORD_GLUE_CODE: usize = 77;
pub const PDF_PREPEND_KERN_CODE: usize = 78;
pub const PDF_APPEND_KERN_CODE: usize = 79;
pub const PDF_GEN_TOUNICODE_CODE: usize = 80;
pub const PDF_DRAFTMODE_CODE: usize = 81;
pub const PDF_INCLUSION_COPY_FONT_CODE: usize = 82;
pub const PDF_SUPPRESS_WARNING_DUP_DEST_CODE: usize = 83;
pub const PDF_SUPPRESS_WARNING_DUP_MAP_CODE: usize = 84;
pub const PDF_SUPPRESS_WARNING_PAGE_GROUP_CODE: usize = 85;
pub const PDF_INFO_OMIT_DATE_CODE: usize = 86;
pub const PDF_SUPPRESS_PTEX_INFO_CODE: usize = 87;
pub const PDF_OMIT_CHARSET_CODE: usize = 88;
pub const PDF_OMIT_INFO_DICT_CODE: usize = 89;
pub const PDF_OMIT_PROCSET_CODE: usize = 90;
pub const PDF_PTEX_USE_UNDERSCORE_CODE: usize = 91;

// e-TeX's integer parameters (etex.ch; codes 92..102).
pub const TRACING_ASSIGNS_CODE: usize = 92;
pub const TRACING_GROUPS_CODE: usize = 93;
pub const TRACING_IFS_CODE: usize = 94;
pub const TRACING_SCAN_TOKENS_CODE: usize = 95;
pub const TRACING_NESTING_CODE: usize = 96;
pub const PRE_DISPLAY_DIRECTION_CODE: usize = 97;
pub const LAST_LINE_FIT_CODE: usize = 98;
pub const SAVING_VDISCARDS_CODE: usize = 99;
pub const SAVING_HYPH_CODES_CODE: usize = 100;
pub const IGNORE_PRIMITIVE_ERROR_CODE: usize = 101;
pub const TEXXET_STATE_CODE: usize = 102;
// pdftex.web §1749 / NEWS 1.40.22: `\tracingstacklevels` is an integer
// parameter, defined only by engines that implement the tracing extension.
// pdftex.web §1749 / NEWS 1.40.22: `\tracingstacklevels` is an integer
// parameter, defined only by engines that implement the tracing extension.
pub const TRACING_STACK_LEVELS_CODE: usize = 103;
// pdftex manual §"Macro programming"/"Tracing" (pdfTeX 1.40.24): the
// par-token context and the \show output stream.
pub const PART_TOKEN_CONTEXT_CODE: usize = 104;
pub const SHOW_STREAM_CODE: usize = 105;
pub const INT_PARS: usize = 106;

// Dimension parameter codes.
pub const PAR_INDENT_CODE: usize = 0;
pub const MATH_SURROUND_CODE: usize = 1;
pub const LINE_SKIP_LIMIT_CODE: usize = 2;
pub const HSIZE_CODE: usize = 3;
pub const VSIZE_CODE: usize = 4;
pub const MAX_DEPTH_CODE: usize = 5;
pub const SPLIT_MAX_DEPTH_CODE: usize = 6;
pub const BOX_MAX_DEPTH_CODE: usize = 7;
pub const HFUZZ_CODE: usize = 8;
pub const VFUZZ_CODE: usize = 9;
pub const DELIMITER_SHORTFALL_CODE: usize = 10;
pub const NULL_DELIMITER_SPACE_CODE: usize = 11;
pub const SCRIPT_SPACE_CODE: usize = 12;
pub const PRE_DISPLAY_SIZE_CODE: usize = 13;
pub const DISPLAY_WIDTH_CODE: usize = 14;
pub const DISPLAY_INDENT_CODE: usize = 15;
pub const OVERFULL_RULE_CODE: usize = 16;
pub const HANG_INDENT_CODE: usize = 17;
pub const H_OFFSET_CODE: usize = 18;
pub const V_OFFSET_CODE: usize = 19;
pub const EMERGENCY_STRETCH_CODE: usize = 20;
// pdfTeX's dimension parameters (§pdftex §32a; codes 21..33).
pub const PDF_H_ORIGIN_CODE: usize = 21;
pub const PDF_V_ORIGIN_CODE: usize = 22;
pub const PDF_PAGE_WIDTH_CODE: usize = 23;
pub const PDF_PAGE_HEIGHT_CODE: usize = 24;
pub const PDF_LINK_MARGIN_CODE: usize = 25;
pub const PDF_DEST_MARGIN_CODE: usize = 26;
pub const PDF_THREAD_MARGIN_CODE: usize = 27;
pub const PDF_FIRST_LINE_HEIGHT_CODE: usize = 28;
pub const PDF_LAST_LINE_DEPTH_CODE: usize = 29;
pub const PDF_EACH_LINE_HEIGHT_CODE: usize = 30;
pub const PDF_EACH_LINE_DEPTH_CODE: usize = 31;
pub const PDF_IGNORED_DIMEN_CODE: usize = 32;
pub const PDF_PX_DIMEN_CODE: usize = 33;
pub const DIMEN_PARS: usize = 34;

// Glue parameters (§232; the last three are math glue).
pub const LINE_SKIP_CODE: usize = 0;
pub const BASELINE_SKIP_CODE: usize = 1;
pub const PAR_SKIP_CODE: usize = 2;
pub const ABOVE_DISPLAY_SKIP_CODE: usize = 3;
pub const BELOW_DISPLAY_SKIP_CODE: usize = 4;
pub const ABOVE_DISPLAY_SHORT_SKIP_CODE: usize = 5;
pub const BELOW_DISPLAY_SHORT_SKIP_CODE: usize = 6;
pub const LEFT_SKIP_CODE: usize = 7;
pub const RIGHT_SKIP_CODE: usize = 8;
pub const TOP_SKIP_CODE: usize = 9;
pub const SPLIT_TOP_SKIP_CODE: usize = 10;
pub const TAB_SKIP_CODE: usize = 11;
pub const SPACE_SKIP_CODE: usize = 12;
pub const XSPACE_SKIP_CODE: usize = 13;
pub const PAR_FILL_SKIP_CODE: usize = 14;
pub const THIN_MU_SKIP_CODE: usize = 15;
pub const MED_MU_SKIP_CODE: usize = 16;
pub const THICK_MU_SKIP_CODE: usize = 17;
pub const GLUE_PARS: usize = 18;

// Token-list parameters (§224).
pub const OUTPUT_ROUTINE_LOC: u16 = 0;
pub const EVERY_PAR_LOC: u16 = 1;
pub const EVERY_MATH_LOC: u16 = 2;
pub const EVERY_DISPLAY_LOC: u16 = 3;
pub const EVERY_HBOX_LOC: u16 = 4;
pub const EVERY_VBOX_LOC: u16 = 5;
pub const EVERY_JOB_LOC: u16 = 6;
pub const EVERY_CR_LOC: u16 = 7;
pub const ERR_HELP_LOC: u16 = 8;
// pdfTeX's token-list parameters (§pdftex §; codes 9..12).
pub const PDF_PAGES_ATTR_LOC: u16 = 9;
pub const PDF_PAGE_ATTR_LOC: u16 = 10;
pub const PDF_PAGE_RESOURCES_LOC: u16 = 11;
pub const PDF_PK_MODE_LOC: u16 = 12;
// e-TeX's token-list parameter (etex.ch; code 13).
pub const EVERY_EOF_LOC: u16 = 13;
pub const TOKS_PARS: usize = 14;

/// Integer-parameter names in code order (`tex.web` §230, `pdftex.web`
/// §32a, `etex.ch`).  `\showthe`, `\meaning` and tracing all use this one
/// table so the spellings cannot drift apart.
pub const INT_PARAM_NAMES: [&str; INT_PARS] = [
    "pretolerance",
    "tolerance",
    "linepenalty",
    "hyphenpenalty",
    "exhyphenpenalty",
    "clubpenalty",
    "widowpenalty",
    "displaywidowpenalty",
    "brokenpenalty",
    "binoppenalty",
    "relpenalty",
    "predisplaypenalty",
    "postdisplaypenalty",
    "interlinepenalty",
    "doublehyphendemerits",
    "finalhyphendemerits",
    "adjdemerits",
    "mag",
    "delimiterfactor",
    "looseness",
    "time",
    "day",
    "month",
    "year",
    "showboxbreadth",
    "showboxdepth",
    "hbadness",
    "vbadness",
    "pausing",
    "tracingonline",
    "tracingmacros",
    "tracingstats",
    "tracingparagraphs",
    "tracingpages",
    "tracingoutput",
    "tracinglostchars",
    "tracingcommands",
    "tracingrestores",
    "uchyph",
    "outputpenalty",
    "maxdeadcycles",
    "hangafter",
    "floatingpenalty",
    "globaldefs",
    "fam",
    "escapechar",
    "defaulthyphenchar",
    "defaultskewchar",
    "endlinechar",
    "newlinechar",
    "language",
    "lefthyphenmin",
    "righthyphenmin",
    "holdinginserts",
    "errorcontextlines",
    "pdfoutput",
    "pdfcompresslevel",
    "pdfobjcompresslevel",
    "pdfdecimaldigits",
    "pdfmovechars",
    "pdfimageresolution",
    "pdfpkresolution",
    "pdfuniqueresname",
    "pdfoptionalwaysusepdfpagebox",
    "pdfoptionpdfinclusionerrorlevel",
    "pdfmajorversion",
    "pdfminorversion",
    "pdfforcepagebox",
    "pdfpagebox",
    "pdfinclusionerrorlevel",
    "pdfgamma",
    "pdfimagegamma",
    "pdfimagehicolor",
    "pdfimageapplygamma",
    "pdfadjustspacing",
    "pdfprotrudechars",
    "pdftracingfonts",
    "pdfadjustinterwordglue",
    "pdfprependkern",
    "pdfappendkern",
    "pdfgentounicode",
    "pdfdraftmode",
    "pdfinclusioncopyfonts",
    "pdfsuppresswarningdupdest",
    "pdfsuppresswarningdupmap",
    "pdfsuppresswarningpagegroup",
    "pdfinfoomitdate",
    "pdfsuppressptexinfo",
    "pdfomitcharset",
    "pdfomitinfodict",
    "pdfomitprocset",
    "pdfptexuseunderscore",
    "tracingassigns",
    "tracinggroups",
    "tracingifs",
    "tracingscantokens",
    "tracingnesting",
    "predisplaydirection",
    "lastlinefit",
    "savingvdiscards",
    "savinghyphcodes",
    "ignoreprimitiveerror",
    "TeXXeTstate",
    "tracingstacklevels",
    "partokencontext",
    "showstream",
];

/// Dimension-parameter names in code order (`tex.web` §232, `pdftex.web`).
pub const DIMEN_PARAM_NAMES: [&str; DIMEN_PARS] = [
    "parindent",
    "mathsurround",
    "lineskiplimit",
    "hsize",
    "vsize",
    "maxdepth",
    "splitmaxdepth",
    "boxmaxdepth",
    "hfuzz",
    "vfuzz",
    "delimitershortfall",
    "nulldelimiterspace",
    "scriptspace",
    "predisplaysize",
    "displaywidth",
    "displayindent",
    "overfullrule",
    "hangindent",
    "hoffset",
    "voffset",
    "emergencystretch",
    "pdfhorigin",
    "pdfvorigin",
    "pdfpagewidth",
    "pdfpageheight",
    "pdflinkmargin",
    "pdfdestmargin",
    "pdfthreadmargin",
    "pdffirstlineheight",
    "pdflastlinedepth",
    "pdfeachlineheight",
    "pdfeachlinedepth",
    "pdfignoreddimen",
    "pdfpxdimen",
];

/// Glue-parameter names in code order (`tex.web` §232).
pub const GLUE_PARAM_NAMES: [&str; GLUE_PARS] = [
    "lineskip",
    "baselineskip",
    "parskip",
    "abovedisplayskip",
    "belowdisplayskip",
    "abovedisplayshortskip",
    "belowdisplayshortskip",
    "leftskip",
    "rightskip",
    "topskip",
    "splittopskip",
    "tabskip",
    "spaceskip",
    "xspaceskip",
    "parfillskip",
    "thinmuskip",
    "medmuskip",
    "thickmuskip",
];

/// Serde helpers for TeX tables larger than serde's built-in array limit.
/// A flat array is stored as a sequence; a rectangular table is flattened
/// in row-major order.  This keeps the format generic when tables grow.
pub(crate) mod serde_arrays {
    use serde::de::Error;
    use serde::ser::SerializeSeq;
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    pub fn serialize<S: Serializer, T: Serialize, const N: usize>(
        value: &[T; N],
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        let mut seq = serializer.serialize_seq(Some(N))?;
        for item in value {
            seq.serialize_element(item)?;
        }
        seq.end()
    }

    pub fn deserialize<'de, D: Deserializer<'de>, T: Deserialize<'de>, const N: usize>(
        deserializer: D,
    ) -> Result<[T; N], D::Error> {
        let items: Vec<T> = Vec::deserialize(deserializer)?;
        if items.len() != N {
            return Err(D::Error::custom(format!(
                "expected {N} table entries, found {}",
                items.len()
            )));
        }
        items.try_into().map_err(|items: Vec<T>| {
            D::Error::custom(format!("expected {N} entries, found {}", items.len()))
        })
    }

    pub mod matrix {
        use serde::de::Error;
        use serde::ser::SerializeSeq;
        use serde::{Deserialize, Deserializer, Serialize, Serializer};

        pub fn serialize<S: Serializer, T: Serialize, const M: usize, const N: usize>(
            value: &[[T; N]; M],
            serializer: S,
        ) -> Result<S::Ok, S::Error> {
            let mut seq = serializer.serialize_seq(Some(M * N))?;
            for row in value {
                for item in row {
                    seq.serialize_element(item)?;
                }
            }
            seq.end()
        }

        pub fn deserialize<
            'de,
            D: Deserializer<'de>,
            T: Deserialize<'de>,
            const M: usize,
            const N: usize,
        >(
            deserializer: D,
        ) -> Result<[[T; N]; M], D::Error> {
            let items: Vec<T> = Vec::deserialize(deserializer)?;
            if items.len() != M * N {
                return Err(D::Error::custom(format!(
                    "expected {} table entries, found {}",
                    M * N,
                    items.len()
                )));
            }
            let mut rows: Vec<[T; N]> = Vec::with_capacity(M);
            let mut items = items.into_iter();
            for _ in 0..M {
                let row: Vec<T> = (0..N)
                    .map(|_| items.next().expect("length checked"))
                    .collect();
                rows.push(row.try_into().map_err(|row: Vec<T>| {
                    D::Error::custom(format!("expected {N} entries, found {}", row.len()))
                })?);
            }
            rows.try_into().map_err(|rows: Vec<[T; N]>| {
                D::Error::custom(format!("expected {M} rows, found {}", rows.len()))
            })
        }
    }
}

/// A checked grouping level (`tex.web` §274).  Levels are quarterwords;
/// overflowing is TeX's "grouping levels" capacity error, never a truncation.
#[derive(
    Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, serde::Serialize, serde::Deserialize,
)]
pub struct Level(u16);

impl Level {
    pub const ZERO: Level = Level(0);
    pub const ONE: Level = Level(1);
    pub const MAX: u16 = 255;

    #[inline]
    pub fn get(self) -> u16 {
        self.0
    }
    #[inline]
    pub fn next(self) -> Option<Level> {
        if self.0 >= Level::MAX {
            None
        } else {
            Some(Level(self.0 + 1))
        }
    }
    #[inline]
    pub fn previous(self) -> Option<Level> {
        if self.0 == 0 {
            None
        } else {
            Some(Level(self.0 - 1))
        }
    }
    #[inline]
    pub fn is_global(self) -> bool {
        self == Level::ONE
    }
}

/// Character-code tables.
#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub enum CodeKind {
    Cat = 0,
    Lc = 1,
    Uc = 2,
    Sf = 3,
    Math = 4,
    Del = 5,
}

impl CodeKind {
    pub const ALL: [CodeKind; 6] = [
        CodeKind::Cat,
        CodeKind::Lc,
        CodeKind::Uc,
        CodeKind::Sf,
        CodeKind::Math,
        CodeKind::Del,
    ];
    pub fn base(self) -> i32 {
        match self {
            CodeKind::Cat => 0,
            CodeKind::Lc => 256,
            CodeKind::Uc => 512,
            CodeKind::Sf => 768,
            CodeKind::Math => 1024,
            CodeKind::Del => 1280,
        }
    }
}

/// Register families.
#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub enum RegKind {
    Int,
    Dimen,
    Glue,
    MuGlue,
}

/// Font family slots for `\textfont`, `\scriptfont`, `\scriptscriptfont`
/// (§e-TeX extends `small_fam` to 255).
#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub enum FontSub {
    Text = 0,
    Script = 1,
    ScriptScript = 2,
}

impl FontSub {
    pub fn base(self) -> i32 {
        self as i32 * 256
    }
}

/// A glue specification (§150).  Kept by value in parameters/registers; the
/// future node list will use `GlueSpecId` for shared specs.
///
/// `shared_zero` records TeX's pointer identity for `zero_glue`: it is true
/// exactly when the original `glue_ptr` was the one shared
/// `0pt plus 0pt minus 0pt` specification.  It is only observable through
/// `short_display`'s `glue_ptr(p)<>zero_glue` test (a diagnostic space), not
/// through any dimension, so equality below deliberately ignores it.
#[derive(Clone, Copy, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct GlueSpec {
    pub width: i32,
    pub stretch: i32,
    pub shrink: i32,
    pub stretch_order: u8,
    pub shrink_order: u8,
    /// `glue_ptr == zero_glue` in `tex.web`; see the type comment.
    pub shared_zero: bool,
}

impl GlueSpec {
    /// The one shared `zero_glue` specification (`tex.web` §150).
    pub fn shared_zero() -> GlueSpec {
        GlueSpec {
            shared_zero: true,
            ..GlueSpec::default()
        }
    }
}

impl PartialEq for GlueSpec {
    fn eq(&self, other: &Self) -> bool {
        self.width == other.width
            && self.stretch == other.stretch
            && self.shrink == other.shrink
            && self.stretch_order == other.stretch_order
            && self.shrink_order == other.shrink_order
    }
}

impl Eq for GlueSpec {}

/// The typed payload of a meaning.  The command code chooses which variant
/// is valid; `as_value` exists only for printing and legacy command codes.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Payload {
    None,
    Int(i32),
    Char(i32),
    Macro(TokenList),
    /// An e-TeX `\protected` macro body (same text, different flags).
    ProtectedMacro(TokenList),
    IntParam(u16),
    DimenParam(u16),
    GlueParam(u16),
    MuGlueParam(u16),
    ToksParam(u16),
    IntReg(u16),
    DimenReg(u16),
    GlueReg(u16),
    MuGlueReg(u16),
    ToksReg(u16),
    BoxReg(u16),
    Register(RegKind),
    Code(CodeKind),
    MathFont(FontSub),
    Font(FontId),
    Node(Option<NodeId>),
}

/// Format representation of [`Payload`]: token lists become table references.
#[derive(Clone, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub(crate) enum FormatPayload {
    None,
    Int(i32),
    Char(i32),
    Macro(TokenRef),
    ProtectedMacro(TokenRef),
    IntParam(u16),
    DimenParam(u16),
    GlueParam(u16),
    MuGlueParam(u16),
    ToksParam(u16),
    IntReg(u16),
    DimenReg(u16),
    GlueReg(u16),
    MuGlueReg(u16),
    ToksReg(u16),
    BoxReg(u16),
    Register(RegKind),
    Code(CodeKind),
    MathFont(FontSub),
    Font(FontId),
    Node(Option<NodeId>),
}

impl Payload {
    pub(crate) fn capture_format(self, capture: &mut TokenCapture) -> FormatPayload {
        match self {
            Payload::None => FormatPayload::None,
            Payload::Int(v) => FormatPayload::Int(v),
            Payload::Char(v) => FormatPayload::Char(v),
            Payload::Macro(list) => FormatPayload::Macro(capture.intern(&list)),
            Payload::ProtectedMacro(list) => FormatPayload::ProtectedMacro(capture.intern(&list)),
            Payload::IntParam(v) => FormatPayload::IntParam(v),
            Payload::DimenParam(v) => FormatPayload::DimenParam(v),
            Payload::GlueParam(v) => FormatPayload::GlueParam(v),
            Payload::MuGlueParam(v) => FormatPayload::MuGlueParam(v),
            Payload::ToksParam(v) => FormatPayload::ToksParam(v),
            Payload::IntReg(v) => FormatPayload::IntReg(v),
            Payload::DimenReg(v) => FormatPayload::DimenReg(v),
            Payload::GlueReg(v) => FormatPayload::GlueReg(v),
            Payload::MuGlueReg(v) => FormatPayload::MuGlueReg(v),
            Payload::ToksReg(v) => FormatPayload::ToksReg(v),
            Payload::BoxReg(v) => FormatPayload::BoxReg(v),
            Payload::Register(v) => FormatPayload::Register(v),
            Payload::Code(v) => FormatPayload::Code(v),
            Payload::MathFont(v) => FormatPayload::MathFont(v),
            Payload::Font(v) => FormatPayload::Font(v),
            Payload::Node(v) => FormatPayload::Node(v),
        }
    }

    pub(crate) fn restore_format(
        value: FormatPayload,
        resolver: &TokenResolver,
    ) -> Result<Payload, String> {
        Ok(match value {
            FormatPayload::None => Payload::None,
            FormatPayload::Int(v) => Payload::Int(v),
            FormatPayload::Char(v) => Payload::Char(v),
            FormatPayload::Macro(list) => Payload::Macro(resolver.resolve(list)?),
            FormatPayload::ProtectedMacro(list) => Payload::ProtectedMacro(resolver.resolve(list)?),
            FormatPayload::IntParam(v) => Payload::IntParam(v),
            FormatPayload::DimenParam(v) => Payload::DimenParam(v),
            FormatPayload::GlueParam(v) => Payload::GlueParam(v),
            FormatPayload::MuGlueParam(v) => Payload::MuGlueParam(v),
            FormatPayload::ToksParam(v) => Payload::ToksParam(v),
            FormatPayload::IntReg(v) => Payload::IntReg(v),
            FormatPayload::DimenReg(v) => Payload::DimenReg(v),
            FormatPayload::GlueReg(v) => Payload::GlueReg(v),
            FormatPayload::MuGlueReg(v) => Payload::MuGlueReg(v),
            FormatPayload::ToksReg(v) => Payload::ToksReg(v),
            FormatPayload::BoxReg(v) => Payload::BoxReg(v),
            FormatPayload::Register(v) => Payload::Register(v),
            FormatPayload::Code(v) => Payload::Code(v),
            FormatPayload::MathFont(v) => Payload::MathFont(v),
            FormatPayload::Font(v) => Payload::Font(v),
            FormatPayload::Node(v) => Payload::Node(v),
        })
    }

    /// Build the typed payload for a primitive's command/value pair.
    pub fn for_command(cmd: u16, value: i32) -> Payload {
        match cmd {
            cmd::CALL | cmd::LONG_CALL | cmd::OUTER_CALL | cmd::LONG_OUTER_CALL => {
                let _ = value;
                Payload::Macro(TokenList::default())
            }
            cmd::ASSIGN_INT => Payload::IntParam(value as u16),
            cmd::ASSIGN_DIMEN => Payload::DimenParam(value as u16),
            cmd::ASSIGN_GLUE => Payload::GlueParam(value as u16),
            cmd::ASSIGN_MU_GLUE => Payload::MuGlueParam(value as u16),
            cmd::ASSIGN_TOKS => Payload::ToksParam(value as u16),
            cmd::REGISTER => Payload::Register(match value {
                0 => RegKind::Int,
                1 => RegKind::Dimen,
                2 => RegKind::Glue,
                _ => RegKind::MuGlue,
            }),
            cmd::CASE_SHIFT => Payload::Code(if value == CodeKind::Lc.base() {
                CodeKind::Lc
            } else {
                CodeKind::Uc
            }),
            cmd::DEF_CODE => Payload::Code(match value {
                0 => CodeKind::Cat,
                256 => CodeKind::Lc,
                512 => CodeKind::Uc,
                768 => CodeKind::Sf,
                1024 => CodeKind::Math,
                _ => CodeKind::Del,
            }),
            cmd::DEF_FAMILY => Payload::MathFont(match value {
                0 => FontSub::Text,
                256 => FontSub::Script,
                _ => FontSub::ScriptScript,
            }),
            cmd::SET_FONT | cmd::DEF_FONT => Payload::Font(FontId(value as u32)),
            cmd::CHAR_GIVEN | cmd::MATH_GIVEN => Payload::Char(value),
            _ => Payload::Int(value),
        }
    }

    /// Display/back-compat value; command-specific accessors are preferred.
    pub fn as_value(&self) -> i32 {
        match self {
            Payload::None => 0,
            Payload::Int(v) | Payload::Char(v) => *v,
            Payload::Macro(_) | Payload::ProtectedMacro(_) => 0,
            Payload::IntParam(i)
            | Payload::DimenParam(i)
            | Payload::GlueParam(i)
            | Payload::MuGlueParam(i)
            | Payload::ToksParam(i)
            | Payload::IntReg(i)
            | Payload::DimenReg(i)
            | Payload::GlueReg(i)
            | Payload::MuGlueReg(i)
            | Payload::ToksReg(i)
            | Payload::BoxReg(i) => *i as i32,
            Payload::Register(k) => *k as i32,
            Payload::Code(k) => k.base(),
            Payload::MathFont(s) => s.base(),
            Payload::Font(f) => f.0 as i32,
            Payload::Node(n) => n.map(|n| n.0 as i32).unwrap_or(0),
        }
    }

    pub fn macro_list(&self) -> Option<TokenList> {
        match self {
            Payload::Macro(list) | Payload::ProtectedMacro(list) => Some(list.clone()),
            _ => None,
        }
    }

    #[inline]
    pub fn macro_slice(&self) -> Option<&[Token]> {
        match self {
            Payload::Macro(list) | Payload::ProtectedMacro(list) => Some(list.as_slice()),
            _ => None,
        }
    }

    /// True for `\protected` macro bodies.
    pub fn is_protected(&self) -> bool {
        matches!(self, Payload::ProtectedMacro(_))
    }

    pub fn font(&self) -> Option<FontId> {
        match self {
            Payload::Font(f) => Some(*f),
            _ => None,
        }
    }

    /// `equiv(p)=e` in `etex.ch` §19.277.  Macro bodies compare by pointer
    /// identity (as TeX compares `def_ref`); every other payload by value.
    pub fn equiv(&self, other: &Payload) -> bool {
        match (self, other) {
            // `eq_define` (etex.ch §19.277) uses the stored meaning's identity:
            // two separately scanned identical bodies are *not* the same
            // assignment target.
            (Payload::Macro(a), Payload::Macro(b))
            | (Payload::ProtectedMacro(a), Payload::ProtectedMacro(b)) => a.ptr_eq(b),
            _ => self == other,
        }
    }

    /// `\ifx` (`tex.web` §510): macro texts are compared token by token.
    pub fn ifx_equiv(&self, other: &Payload) -> bool {
        match (self, other) {
            (Payload::Macro(a), Payload::Macro(b))
            | (Payload::ProtectedMacro(a), Payload::ProtectedMacro(b)) => {
                a.as_slice() == b.as_slice()
            }
            _ => self == other,
        }
    }
}

/// A meaning: command code plus a typed payload and the level that owns it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Meaning {
    pub cmd: u16,
    pub payload: Payload,
    pub level: Level,
}

/// Format representation of [`Meaning`].
#[derive(Clone, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub(crate) struct FormatMeaning {
    pub cmd: u16,
    pub payload: FormatPayload,
    pub level: Level,
}

impl Meaning {
    pub(crate) fn capture_format(self, capture: &mut TokenCapture) -> FormatMeaning {
        FormatMeaning {
            cmd: self.cmd,
            payload: self.payload.capture_format(capture),
            level: self.level,
        }
    }

    pub(crate) fn restore_format(
        value: FormatMeaning,
        resolver: &TokenResolver,
    ) -> Result<Meaning, String> {
        Ok(Meaning {
            cmd: value.cmd,
            payload: Payload::restore_format(value.payload, resolver)?,
            level: value.level,
        })
    }

    pub const fn undefined() -> Meaning {
        Meaning {
            cmd: cmd::UNDEFINED_CS,
            payload: Payload::None,
            level: Level::ZERO,
        }
    }

    pub fn new(cmd: u16, payload: Payload) -> Meaning {
        Meaning {
            cmd,
            payload,
            level: Level::ZERO,
        }
    }

    pub fn is_undefined(&self) -> bool {
        self.cmd == cmd::UNDEFINED_CS
    }
}

/// A typed save-stack location.
#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub enum Location {
    Meaning(CsId),
    IntParam(u16),
    DimenParam(u16),
    GlueParam(u16),
    MuGlueParam(u16),
    ToksParam(u16),
    CurFont,
    MathFont { sub: FontSub, family: u16 },
    IntReg(u16),
    DimenReg(u16),
    GlueReg(u16),
    MuGlueReg(u16),
    ToksReg(u16),
    BoxReg(u16),
    Code(CodeKind, u8),
    ParShape,
}

/// The old value stored with a save-stack entry.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum OldValue {
    None,
    Int(i32),
    Meaning(Meaning),
    Glue(GlueSpec),
    TokenList(TokenList),
    Node(Option<NodeId>),
    Font(FontId),
    ParShape(Option<Vec<(i32, i32)>>),
}

/// Format representation of [`OldValue`].
#[derive(Clone, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub(crate) enum FormatOldValue {
    None,
    Int(i32),
    Meaning(FormatMeaning),
    Glue(GlueSpec),
    TokenList(TokenRef),
    Node(Option<NodeId>),
    Font(FontId),
    ParShape(Option<Vec<(i32, i32)>>),
}

impl OldValue {
    fn capture_format(self, capture: &mut TokenCapture) -> FormatOldValue {
        match self {
            OldValue::None => FormatOldValue::None,
            OldValue::Int(v) => FormatOldValue::Int(v),
            OldValue::Meaning(v) => FormatOldValue::Meaning(v.capture_format(capture)),
            OldValue::Glue(v) => FormatOldValue::Glue(v),
            OldValue::TokenList(v) => FormatOldValue::TokenList(capture.intern(&v)),
            OldValue::Node(v) => FormatOldValue::Node(v),
            OldValue::Font(v) => FormatOldValue::Font(v),
            OldValue::ParShape(v) => FormatOldValue::ParShape(v),
        }
    }

    fn restore_format(value: FormatOldValue, resolver: &TokenResolver) -> Result<OldValue, String> {
        Ok(match value {
            FormatOldValue::None => OldValue::None,
            FormatOldValue::Int(v) => OldValue::Int(v),
            FormatOldValue::Meaning(v) => OldValue::Meaning(Meaning::restore_format(v, resolver)?),
            FormatOldValue::Glue(v) => OldValue::Glue(v),
            FormatOldValue::TokenList(v) => OldValue::TokenList(resolver.resolve(v)?),
            FormatOldValue::Node(v) => OldValue::Node(v),
            FormatOldValue::Font(v) => OldValue::Font(v),
            FormatOldValue::ParShape(v) => OldValue::ParShape(v),
        })
    }
}

/// One item on the save stack (§268).
#[derive(Clone, Debug)]
pub enum SaveEntry {
    /// Bottom marker for a group, holding the previous group state.
    LevelBoundary {
        group: u8,
        boundary: usize,
        line: i32,
        /// Input-file level (eTeX `grp_stack` bookkeeping).
        file: usize,
    },
    /// Restore one typed location (§274-284).
    Restore {
        loc: Location,
        old: OldValue,
        level: Level,
    },
    /// A token saved by `\aftergroup`.
    InsertToken(Token),
}

/// Format representation of [`SaveEntry`].
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub(crate) enum FormatSaveEntry {
    LevelBoundary {
        group: u8,
        boundary: usize,
        line: i32,
        file: usize,
    },
    Restore {
        loc: Location,
        old: FormatOldValue,
        level: Level,
    },
    InsertToken(Token),
}

impl SaveEntry {
    fn capture_format(self, capture: &mut TokenCapture) -> FormatSaveEntry {
        match self {
            SaveEntry::LevelBoundary {
                group,
                boundary,
                line,
                file,
            } => FormatSaveEntry::LevelBoundary {
                group,
                boundary,
                line,
                file,
            },
            SaveEntry::Restore { loc, old, level } => FormatSaveEntry::Restore {
                loc,
                old: old.capture_format(capture),
                level,
            },
            SaveEntry::InsertToken(tok) => FormatSaveEntry::InsertToken(tok),
        }
    }

    fn restore_format(
        value: FormatSaveEntry,
        resolver: &TokenResolver,
    ) -> Result<SaveEntry, String> {
        Ok(match value {
            FormatSaveEntry::LevelBoundary {
                group,
                boundary,
                line,
                file,
            } => SaveEntry::LevelBoundary {
                group,
                boundary,
                line,
                file,
            },
            FormatSaveEntry::Restore { loc, old, level } => SaveEntry::Restore {
                loc,
                old: OldValue::restore_format(old, resolver)?,
                level,
            },
            FormatSaveEntry::InsertToken(tok) => SaveEntry::InsertToken(tok),
        })
    }
}

/// Fast deterministic multiply-xor-rotate hasher (FxHash) for internal
/// control-sequence and primitive name tables.  Avoids SipHash overhead on
/// every `\csname` and file-level control-sequence scan without adding crate
/// dependencies.
const FX_SEED: u64 = 0x517c_c1b7_2722_0a95;

#[derive(Default)]
pub struct CsHasher(u64);

impl CsHasher {
    #[inline(always)]
    fn mix(&mut self, word: u64) {
        self.0 = (self.0.rotate_left(5) ^ word).wrapping_mul(FX_SEED);
    }
}

impl std::hash::Hasher for CsHasher {
    #[inline(always)]
    fn finish(&self) -> u64 {
        self.0
    }

    #[inline]
    fn write(&mut self, mut bytes: &[u8]) {
        while bytes.len() >= 8 {
            let word = u64::from_ne_bytes(bytes[..8].try_into().unwrap());
            self.mix(word);
            bytes = &bytes[8..];
        }
        if bytes.len() >= 4 {
            let word = u32::from_ne_bytes(bytes[..4].try_into().unwrap()) as u64;
            self.mix(word);
            bytes = &bytes[4..];
        }
        if bytes.len() >= 2 {
            let word = u16::from_ne_bytes(bytes[..2].try_into().unwrap()) as u64;
            self.mix(word);
            bytes = &bytes[2..];
        }
        if let Some(&b) = bytes.first() {
            self.mix(b as u64);
        }
    }

    #[inline(always)]
    fn write_usize(&mut self, i: usize) {
        self.mix(i as u64);
    }
}

#[derive(Clone, Copy, Default)]
pub struct CsBuildHasher;

impl std::hash::BuildHasher for CsBuildHasher {
    type Hasher = CsHasher;

    #[inline(always)]
    fn build_hasher(&self) -> Self::Hasher {
        CsHasher(0)
    }
}

pub type CsHashMap<K, V> = HashMap<K, V, CsBuildHasher>;

/// Compact parallel command/value entry mirroring `meanings[i]` (8 bytes per
/// CS instead of 32 bytes) so token-stream reads fetch `(cmd, chr)` in one
/// cache line without touching `meanings` or dispatching `Payload::as_value`.
/// Derived on format load; not serialized in `.lfmt`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(C)]
pub(crate) struct FastMeaning {
    pub cmd: u16,
    pub flags: u16,
    pub chr: i32,
}

impl FastMeaning {
    pub const FLAG_PROTECTED: u16 = 1 << 0;
    pub const FLAG_NO_ARGS: u16 = 1 << 1;
    pub const FLAG_EMPTY_BODY: u16 = 1 << 2;

    pub const UNDEFINED: FastMeaning = FastMeaning {
        cmd: cmd::UNDEFINED_CS,
        flags: 0,
        chr: 0,
    };

    #[inline]
    pub(crate) fn macro_flags(list: &TokenList, protected: bool) -> u16 {
        let slice = list.as_slice();
        let mut flags = if protected { Self::FLAG_PROTECTED } else { 0 };
        if slice.first().is_some_and(|t| t.is_end_match()) {
            flags |= Self::FLAG_NO_ARGS;
            if slice.len() <= 1 {
                flags |= Self::FLAG_EMPTY_BODY;
            }
        }
        flags
    }

    #[inline]
    pub fn from_meaning(meaning: &Meaning) -> FastMeaning {
        let flags = match &meaning.payload {
            Payload::Macro(list) => Self::macro_flags(list, false),
            Payload::ProtectedMacro(list) => Self::macro_flags(list, true),
            _ => 0,
        };
        FastMeaning {
            cmd: meaning.cmd,
            flags,
            chr: meaning.payload.as_value(),
        }
    }

    #[inline(always)]
    pub const fn is_protected(self) -> bool {
        (self.flags & Self::FLAG_PROTECTED) != 0
    }

    #[inline(always)]
    pub const fn is_no_args(self) -> bool {
        (self.flags & Self::FLAG_NO_ARGS) != 0
    }

    #[inline(always)]
    pub const fn is_empty_body(self) -> bool {
        (self.flags & Self::FLAG_EMPTY_BODY) != 0
    }
}

/// Immutable frozen prefix of a [`CsTable`] shared across snapshots and
/// derived branches via `Arc`.
enum CsBase {
    Owned(OwnedCsTable),
    Packed(PackedCsTable),
}

impl CsBase {
    fn len(&self) -> usize {
        match self {
            Self::Owned(table) => table.names.len(),
            Self::Packed(table) => table.names.len(),
        }
    }

    fn name(&self, index: usize) -> Option<&[u8]> {
        match self {
            Self::Owned(table) => table.names[index].as_deref(),
            Self::Packed(table) => {
                let span = table.names[index];
                span.is_some().then(|| span.slice(&table.bytes))
            }
        }
    }

    #[inline]
    fn lookup_with_hash(&self, name: &[u8], h: u64) -> Option<CsId> {
        match self {
            Self::Owned(table) => table.hash.get(name).copied(),
            Self::Packed(table) => table.lookup_with_hash(name, h),
        }
    }

    fn into_owned(self) -> OwnedCsTable {
        match self {
            Self::Owned(table) => table,
            Self::Packed(table) => table.to_owned_table(),
        }
    }
}

#[derive(Clone, Copy)]
struct PackedSpan {
    start: u32,
    len: u32,
}

impl PackedSpan {
    const NONE: Self = Self {
        start: u32::MAX,
        len: 0,
    };

    #[inline(always)]
    fn is_some(self) -> bool {
        self.start != u32::MAX
    }

    #[inline(always)]
    fn slice(self, bytes: &[u8]) -> &[u8] {
        let start = self.start as usize;
        &bytes[start..start + self.len as usize]
    }
}

/// Bit 31 set in `PackedCsTable::hash` values marks an index into `extra`
/// rather than a direct `CsId`.
const PACKED_HASH_EXTRA_BIT: u32 = 1 << 31;

/// A loaded format owns its names in one buffer. The index and hash table
/// refer to compact 32-bit byte spans established while decoding the format.
struct PackedCsTable {
    bytes: Vec<u8>,
    names: Vec<PackedSpan>,
    /// Structural snapshots can keep an exact lookup key whose printable slot
    /// name differs. Ordinary formats leave this empty.
    extra: Vec<(PackedSpan, CsId)>,
    /// Compact 4-byte entries: `cs.0` for primary keys (`names[cs.0]`), or
    /// `PACKED_HASH_EXTRA_BIT | idx` for `extra[idx]`.
    hash: hashbrown::HashTable<u32>,
}

// Each name has a u32 length. Its high bit says the printable name also
// serves as a hash key, and all ones indicates an unnamed slot.
const CS_NAME_IN_HASH: u32 = 1 << 31;
const CS_NAME_MISSING: u32 = u32::MAX;
const CS_NAME_LEN_MASK: u32 = CS_NAME_IN_HASH - 1;

impl PackedCsTable {
    #[inline(always)]
    fn entry_name_and_cs(&self, entry: u32) -> (&[u8], CsId) {
        if entry & PACKED_HASH_EXTRA_BIT == 0 {
            (self.names[entry as usize].slice(&self.bytes), CsId(entry))
        } else {
            let (span, cs) = self.extra[(entry & !PACKED_HASH_EXTRA_BIT) as usize];
            (span.slice(&self.bytes), cs)
        }
    }

    #[inline]
    fn lookup_with_hash(&self, name: &[u8], h: u64) -> Option<CsId> {
        if self.extra.is_empty() {
            self.hash
                .find(h, |&entry| {
                    self.names[entry as usize].slice(&self.bytes) == name
                })
                .map(|&entry| CsId(entry))
        } else {
            self.hash
                .find(h, |&entry| self.entry_name_and_cs(entry).0 == name)
                .map(|&entry| self.entry_name_and_cs(entry).1)
        }
    }

    fn read_format(reader: &mut SliceBincodeReader<'_>) -> bincode::Result<Self> {
        let sizes = reader.take_elements(4)?;
        let count = sizes.len() / 4;
        if count >= PACKED_HASH_EXTRA_BIT as usize {
            return Err(Box::new(bincode::ErrorKind::SizeLimit));
        }
        let mut names = Vec::with_capacity(count);
        let mut bytes_len = 0u32;
        let mut keys = 0usize;
        for chunk in sizes.chunks_exact(4) {
            let size = u32::from_le_bytes(chunk.try_into().unwrap());
            if size == CS_NAME_MISSING {
                names.push(PackedSpan::NONE);
                continue;
            }
            let start = bytes_len;
            let len = size & CS_NAME_LEN_MASK;
            bytes_len = bytes_len
                .checked_add(len)
                .filter(|&total| total < u32::MAX)
                .ok_or_else(|| Box::new(bincode::ErrorKind::SizeLimit))?;
            names.push(PackedSpan { start, len });
            keys += usize::from(size & CS_NAME_IN_HASH != 0);
        }
        let mut bytes = reader.take_slice(bytes_len as usize)?.to_vec();

        let extra_keys = reader.sequence_len(12)?;
        let mut hash = hashbrown::HashTable::with_capacity(keys + extra_keys);
        let mut extra = Vec::with_capacity(extra_keys);
        for (index, chunk) in sizes.chunks_exact(4).enumerate() {
            let size = u32::from_le_bytes(chunk.try_into().unwrap());
            if size != CS_NAME_MISSING && size & CS_NAME_IN_HASH != 0 {
                let span = names[index];
                let name = span.slice(&bytes);
                let h = CsBuildHasher.hash_one(name);
                match hash.entry(
                    h,
                    |&entry| names[entry as usize].slice(&bytes) == name,
                    |&entry| CsBuildHasher.hash_one(names[entry as usize].slice(&bytes)),
                ) {
                    hashbrown::hash_table::Entry::Occupied(mut occ) => {
                        *occ.get_mut() = index as u32
                    }
                    hashbrown::hash_table::Entry::Vacant(vac) => {
                        vac.insert(index as u32);
                    }
                }
            }
        }
        // Structural snapshots can keep an exact lookup key even when a
        // slot's printable name differs. Ordinary formats have no such rows.
        for _ in 0..extra_keys {
            let name = reader.take_elements(1)?;
            let cs: CsId = reader.deserialize()?;
            if cs.0 as usize >= names.len() {
                return Err(Box::new(bincode::ErrorKind::Custom(format!(
                    "control sequence in hash has out-of-range id {}",
                    cs.0
                ))));
            }
            let start = u32::try_from(bytes.len())
                .ok()
                .filter(|&s| s < u32::MAX)
                .ok_or_else(|| Box::new(bincode::ErrorKind::SizeLimit))?;
            let len =
                u32::try_from(name.len()).map_err(|_| Box::new(bincode::ErrorKind::SizeLimit))?;
            let _ = start
                .checked_add(len)
                .filter(|&end| end < u32::MAX)
                .ok_or_else(|| Box::new(bincode::ErrorKind::SizeLimit))?;
            bytes.extend_from_slice(name);
            let span = PackedSpan { start, len };
            let extra_idx = u32::try_from(extra.len())
                .ok()
                .filter(|&i| i < PACKED_HASH_EXTRA_BIT)
                .ok_or_else(|| Box::new(bincode::ErrorKind::SizeLimit))?;
            extra.push((span, cs));
            let encoded = PACKED_HASH_EXTRA_BIT | extra_idx;
            let key_bytes = span.slice(&bytes);
            let h = CsBuildHasher.hash_one(key_bytes);
            match hash.entry(
                h,
                |&entry| {
                    let existing = if entry & PACKED_HASH_EXTRA_BIT == 0 {
                        names[entry as usize].slice(&bytes)
                    } else {
                        extra[(entry & !PACKED_HASH_EXTRA_BIT) as usize]
                            .0
                            .slice(&bytes)
                    };
                    existing == key_bytes
                },
                |&entry| {
                    let existing = if entry & PACKED_HASH_EXTRA_BIT == 0 {
                        names[entry as usize].slice(&bytes)
                    } else {
                        extra[(entry & !PACKED_HASH_EXTRA_BIT) as usize]
                            .0
                            .slice(&bytes)
                    };
                    CsBuildHasher.hash_one(existing)
                },
            ) {
                hashbrown::hash_table::Entry::Occupied(mut occ) => *occ.get_mut() = encoded,
                hashbrown::hash_table::Entry::Vacant(vac) => {
                    vac.insert(encoded);
                }
            }
        }
        Ok(Self {
            bytes,
            names,
            extra,
            hash,
        })
    }

    fn to_owned_table(&self) -> OwnedCsTable {
        OwnedCsTable {
            names: self
                .names
                .iter()
                .map(|&span| span.is_some().then(|| span.slice(&self.bytes).to_vec()))
                .collect(),
            hash: self
                .hash
                .iter()
                .map(|&entry| {
                    let (name, cs) = self.entry_name_and_cs(entry);
                    (name.to_vec(), cs)
                })
                .collect(),
        }
    }
}

/// Local entry count above which [`CsTable::freeze_shared`] flattens into a
/// fresh shared base so multi-generation snapshots stay O(1) to clone.
const FREEZE_FLATTEN_THRESHOLD: usize = 512;

/// Interned control-sequence names, separate from their meanings.
///
/// INITEX builds mutable names and a hash. Loading a format or freezing a
/// session snapshot keeps the prefix in an immutable [`CsBase`], shared via
/// `Arc` with any cloned branches, while isolating branch-local
/// internings, frozen font-slot allocations, and `set_name` overrides in
/// private fields.
#[derive(Clone)]
pub struct CsTable {
    base: Option<Arc<CsBase>>,
    /// Names appended after `base_len` (or all names when `base` is `None`).
    names: Vec<Option<Vec<u8>>>,
    /// Branch-local overrides for slots `< base_len` written by `set_name`
    /// (for example, low font identifiers `FONT_ID_BASE + f`).
    overrides: Vec<(usize, Vec<u8>)>,
    /// Compact 4-byte index into `names` for runtime-interned multiletter names
    /// (disjoint from `base`), avoiding duplicate `Vec<u8>` keys and re-hashing.
    hash: hashbrown::HashTable<u32>,
}

/// Sort the hash entries so the snapshot stays deterministic.
fn serialize_cs_hash<S: serde::Serializer>(
    hash: &CsHashMap<Vec<u8>, CsId>,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    use serde::ser::SerializeSeq as _;
    let mut sorted: Vec<_> = hash.iter().collect();
    sorted.sort_unstable_by_key(|&(name, _)| name);
    let mut seq = serializer.serialize_seq(Some(sorted.len()))?;
    for entry in sorted {
        seq.serialize_element(&entry)?;
    }
    seq.end()
}

fn deserialize_cs_hash<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<CsHashMap<Vec<u8>, CsId>, D::Error> {
    struct CsHashVisitor;
    impl<'de> serde::de::Visitor<'de> for CsHashVisitor {
        type Value = CsHashMap<Vec<u8>, CsId>;

        fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str("a sequence of (name, CsId) entries")
        }

        fn visit_seq<A: serde::de::SeqAccess<'de>>(
            self,
            mut seq: A,
        ) -> Result<Self::Value, A::Error> {
            let cap = seq.size_hint().unwrap_or(0).min(1 << 16);
            let mut map = CsHashMap::with_capacity_and_hasher(cap, CsBuildHasher);
            while let Some((crate::snapshot::BulkByteVec(name), cs)) = seq.next_element()? {
                map.insert(name, cs);
            }
            Ok(map)
        }
    }
    deserializer.deserialize_seq(CsHashVisitor)
}

fn de_opt_byte_vec_list<'de, D>(deserializer: D) -> Result<Vec<Option<Vec<u8>>>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    struct NamesVisitor;
    impl<'de> serde::de::Visitor<'de> for NamesVisitor {
        type Value = Vec<Option<Vec<u8>>>;

        fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str("a sequence of optional control-sequence names")
        }

        fn visit_seq<A: serde::de::SeqAccess<'de>>(
            self,
            mut seq: A,
        ) -> Result<Self::Value, A::Error> {
            let cap = seq.size_hint().unwrap_or(0).min(1 << 16);
            let mut out = Vec::with_capacity(cap);
            while let Some(opt) = seq.next_element::<Option<crate::snapshot::BulkByteVec>>()? {
                out.push(opt.map(|b| b.0));
            }
            Ok(out)
        }
    }
    deserializer.deserialize_seq(NamesVisitor)
}

fn de_primitive_names<'de, D>(deserializer: D) -> Result<BTreeSet<Vec<u8>>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    struct PrimNamesVisitor;
    impl<'de> serde::de::Visitor<'de> for PrimNamesVisitor {
        type Value = BTreeSet<Vec<u8>>;

        fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str("a set of primitive names")
        }

        fn visit_seq<A: serde::de::SeqAccess<'de>>(
            self,
            mut seq: A,
        ) -> Result<Self::Value, A::Error> {
            let cap = seq.size_hint().unwrap_or(0).min(1 << 14);
            let mut items = Vec::with_capacity(cap);
            while let Some(crate::snapshot::BulkByteVec(name)) = seq.next_element()? {
                items.push(name);
            }
            Ok(items.into_iter().collect())
        }
    }
    deserializer.deserialize_seq(PrimNamesVisitor)
}

fn de_primitives<'de, D>(deserializer: D) -> Result<Vec<(Vec<u8>, (u16, i32))>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    struct PrimsVisitor;
    impl<'de> serde::de::Visitor<'de> for PrimsVisitor {
        type Value = Vec<(Vec<u8>, (u16, i32))>;

        fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str("a sequence of primitive meanings")
        }

        fn visit_seq<A: serde::de::SeqAccess<'de>>(
            self,
            mut seq: A,
        ) -> Result<Self::Value, A::Error> {
            let cap = seq.size_hint().unwrap_or(0).min(1 << 14);
            let mut out = Vec::with_capacity(cap);
            while let Some((crate::snapshot::BulkByteVec(name), val)) = seq.next_element()? {
                out.push((name, val));
            }
            Ok(out)
        }
    }
    deserializer.deserialize_seq(PrimsVisitor)
}

/// The schema-33 layout: printable names in id order and sorted hash
/// entries. Frozen font identifiers are deliberately absent from the hash.
#[derive(Clone, serde::Serialize, serde::Deserialize)]
struct OwnedCsTable {
    #[serde(deserialize_with = "de_opt_byte_vec_list")]
    names: Vec<Option<Vec<u8>>>,
    #[serde(
        serialize_with = "serialize_cs_hash",
        deserialize_with = "deserialize_cs_hash"
    )]
    hash: CsHashMap<Vec<u8>, CsId>,
}

impl OwnedCsTable {
    fn write_format(&self, out: &mut Vec<u8>) -> bincode::Result<()> {
        bincode::serialize_into(&mut *out, &self.names.len())?;
        for (index, name) in self.names.iter().enumerate() {
            let size = match name {
                None => CS_NAME_MISSING,
                Some(name) => {
                    let len = u32::try_from(name.len())
                        .ok()
                        .filter(|&len| len < CS_NAME_LEN_MASK)
                        .ok_or_else(|| Box::new(bincode::ErrorKind::SizeLimit))?;
                    if self.hash.get(name) == Some(&CsId(index as u32)) {
                        len | CS_NAME_IN_HASH
                    } else {
                        len
                    }
                }
            };
            out.extend_from_slice(&size.to_le_bytes());
        }
        for name in self.names.iter().flatten() {
            out.extend_from_slice(name);
        }
        let mut extra_keys: Vec<_> = self
            .hash
            .iter()
            .filter(|&(name, cs)| {
                self.names.get(cs.0 as usize).and_then(Option::as_ref) != Some(name)
            })
            .collect();
        extra_keys.sort_unstable_by_key(|&(name, _)| name);
        bincode::serialize_into(out, &extra_keys)
    }
}

pub(crate) struct FormatCsTable(CsBase);

impl serde::Serialize for FormatCsTable {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match &self.0 {
            CsBase::Owned(table) => table.serialize(serializer),
            CsBase::Packed(table) => table.to_owned_table().serialize(serializer),
        }
    }
}

impl<'de> serde::Deserialize<'de> for FormatCsTable {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        OwnedCsTable::deserialize(deserializer).map(|table| Self(CsBase::Owned(table)))
    }
}

impl CsTable {
    #[inline]
    fn base_len(&self) -> usize {
        self.base.as_ref().map_or(0, |base| base.len())
    }

    #[inline]
    fn len(&self) -> usize {
        self.base_len() + self.names.len()
    }

    #[inline]
    fn hash_get(&self, name: &[u8]) -> Option<CsId> {
        let h = CsBuildHasher.hash_one(name);
        if let Some(base) = &self.base {
            if let Some(cs) = base.lookup_with_hash(name, h) {
                return Some(cs);
            }
            if self.hash.is_empty() {
                return None;
            }
        }
        let base_len = self.base_len();
        let names = &self.names;
        self.hash
            .find(h, |&local| names[local as usize].as_deref() == Some(name))
            .map(|&local| CsId((base_len + local as usize) as u32))
    }

    /// Freeze this table's owned prefix into a shared immutable [`CsBase`] so
    /// subsequent clones share all existing control-sequence names and hash
    /// buckets in O(1) while keeping branch mutations private.
    pub(crate) fn freeze_shared(&mut self) {
        if self.base.is_some()
            && self.names.len() + self.hash.len() + self.overrides.len() <= FREEZE_FLATTEN_THRESHOLD
        {
            return;
        }
        if !self.try_freeze_packed() {
            self.base = Some(Arc::new(CsBase::Owned(self.take_owned_table())));
        }
    }

    /// Pack the combined base, overrides, and local entries into one compact
    /// [`PackedCsTable`] (`3` backing allocations instead of per-name `Vec<u8>`
    /// allocations).  Rebuilds from reachable spans and active overrides only,
    /// so dead overwritten spans are never retained across generations and
    /// `bytes` capacity stays strictly bounded to live reachable bytes.
    /// Returns `false` without mutating `self` if any 32-bit span or index
    /// limit would be exceeded.
    fn try_freeze_packed(&mut self) -> bool {
        let base_len = self.base_len();
        let Some(total_slots) = base_len.checked_add(self.names.len()) else {
            return false;
        };
        if total_slots >= PACKED_HASH_EXTRA_BIT as usize {
            return false;
        }

        // Fast path: an existing `PackedCsTable` with no `overrides` and no
        // `extra` entries has zero dead bytes (every byte in `table.bytes` is
        // referenced by `table.names`), so copying its backing buffers and
        // appending `self.names` retains no dead spans or stale capacity.
        let fast_copy_packed = self.overrides.is_empty()
            && matches!(
                self.base.as_deref(),
                Some(CsBase::Packed(table)) if table.extra.is_empty()
            );

        // Sort overrides by slot index (keeping the last write if any slot
        // appears more than once) so `0..base_len` resolves cleanly without
        // retaining dead overwritten spans.
        let mut sorted_overrides: Vec<(usize, &[u8])> = Vec::new();
        if !fast_copy_packed && !self.overrides.is_empty() {
            sorted_overrides.reserve_exact(self.overrides.len());
            for (index, name) in &self.overrides {
                if *index >= base_len {
                    return false;
                }
                sorted_overrides.push((*index, name.as_slice()));
            }
            sorted_overrides.sort_by_key(|&(index, _)| index);
            let mut write = 0usize;
            for read in 0..sorted_overrides.len() {
                if write > 0 && sorted_overrides[write - 1].0 == sorted_overrides[read].0 {
                    sorted_overrides[write - 1] = sorted_overrides[read];
                } else {
                    sorted_overrides[write] = sorted_overrides[read];
                    write += 1;
                }
            }
            sorted_overrides.truncate(write);
        }

        let local_has_key = |key_bytes: &[u8]| -> bool {
            if self.hash.is_empty() {
                return false;
            }
            let h = CsBuildHasher.hash_one(key_bytes);
            let names = &self.names;
            self.hash
                .find(h, |&local| names[local as usize].as_deref() == Some(key_bytes))
                .is_some()
        };

        let final_base_name = |index: usize| -> Option<&[u8]> {
            if !sorted_overrides.is_empty() {
                if let Ok(pos) = sorted_overrides.binary_search_by_key(&index, |&(slot, _)| slot) {
                    return Some(sorted_overrides[pos].1);
                }
            }
            self.base.as_deref().and_then(|base| base.name(index))
        };

        // Precompute exact reachable byte count before mutating `self`, so
        // `bytes` never carries dead spans or capacity proportional to
        // historical overrides.
        let mut exact_bytes_len = 0usize;
        if fast_copy_packed {
            if let Some(CsBase::Packed(table)) = self.base.as_deref() {
                exact_bytes_len = table.bytes.len();
            }
        } else if let Some(base) = self.base.as_deref() {
            let mut ov_idx = 0usize;
            for slot in 0..base_len {
                let slice =
                    if ov_idx < sorted_overrides.len() && sorted_overrides[ov_idx].0 == slot {
                        let s = sorted_overrides[ov_idx].1;
                        ov_idx += 1;
                        Some(s)
                    } else {
                        base.name(slot)
                    };
                if let Some(s) = slice {
                    let Some(next) = exact_bytes_len.checked_add(s.len()) else {
                        return false;
                    };
                    exact_bytes_len = next;
                }
            }
        }
        for name in self.names.iter().flatten() {
            let Some(next) = exact_bytes_len.checked_add(name.len()) else {
                return false;
            };
            exact_bytes_len = next;
        }
        let mut exact_extra_len = 0usize;
        if !fast_copy_packed {
            match self.base.as_deref() {
                None => {}
                Some(CsBase::Packed(table)) => {
                    for &entry in table.hash.iter() {
                        let (key_bytes, cs) = table.entry_name_and_cs(entry);
                        if local_has_key(key_bytes) {
                            continue;
                        }
                        if final_base_name(cs.0 as usize) != Some(key_bytes) {
                            let Some(next) = exact_bytes_len.checked_add(key_bytes.len()) else {
                                return false;
                            };
                            exact_bytes_len = next;
                            exact_extra_len += 1;
                        }
                    }
                }
                Some(CsBase::Owned(table)) => {
                    for (key, &cs) in &table.hash {
                        let key_bytes = key.as_slice();
                        if local_has_key(key_bytes) {
                            continue;
                        }
                        if final_base_name(cs.0 as usize) != Some(key_bytes) {
                            let Some(next) = exact_bytes_len.checked_add(key_bytes.len()) else {
                                return false;
                            };
                            exact_bytes_len = next;
                            exact_extra_len += 1;
                        }
                    }
                }
            }
        }
        if exact_bytes_len >= u32::MAX as usize || exact_extra_len >= PACKED_HASH_EXTRA_BIT as usize
        {
            return false;
        }

        let base_hash_len = match self.base.as_deref() {
            None => 0,
            Some(CsBase::Packed(table)) => table.hash.len(),
            Some(CsBase::Owned(table)) => table.hash.len(),
        };
        let Some(hash_cap) = base_hash_len.checked_add(self.hash.len()) else {
            return false;
        };

        let mut bytes = Vec::new();
        bytes.reserve_exact(exact_bytes_len);
        let mut names = Vec::new();
        names.reserve_exact(total_slots);
        let mut extra: Vec<(PackedSpan, CsId)> = Vec::new();
        if exact_extra_len > 0 {
            extra.reserve_exact(exact_extra_len);
        }
        let mut hash = hashbrown::HashTable::with_capacity(hash_cap);

        let push_bytes = |bytes: &mut Vec<u8>, slice: &[u8]| -> Option<PackedSpan> {
            let start = u32::try_from(bytes.len()).ok()?;
            let len = u32::try_from(slice.len()).ok()?;
            start.checked_add(len).filter(|&end| end < u32::MAX)?;
            bytes.extend_from_slice(slice);
            Some(PackedSpan { start, len })
        };

        if fast_copy_packed {
            if let Some(CsBase::Packed(table)) = self.base.as_deref() {
                bytes.extend_from_slice(&table.bytes);
                names.extend_from_slice(&table.names);
            }
        } else if let Some(base) = self.base.as_deref() {
            let mut ov_idx = 0usize;
            for slot in 0..base_len {
                let slice =
                    if ov_idx < sorted_overrides.len() && sorted_overrides[ov_idx].0 == slot {
                        let s = sorted_overrides[ov_idx].1;
                        ov_idx += 1;
                        Some(s)
                    } else {
                        base.name(slot)
                    };
                match slice {
                    None => names.push(PackedSpan::NONE),
                    Some(s) => {
                        let Some(span) = push_bytes(&mut bytes, s) else {
                            return false;
                        };
                        names.push(span);
                    }
                }
            }
        }

        for name in &self.names {
            match name {
                None => names.push(PackedSpan::NONE),
                Some(slice) => {
                    let Some(span) = push_bytes(&mut bytes, slice) else {
                        return false;
                    };
                    names.push(span);
                }
            }
        }

        let insert_key = |bytes: &[u8],
                          names: &[PackedSpan],
                          extra: &mut Vec<(PackedSpan, CsId)>,
                          hash: &mut hashbrown::HashTable<u32>,
                          key_span: PackedSpan,
                          cs: CsId|
         -> bool {
            let key_bytes = key_span.slice(bytes);
            let slot_span = names[cs.0 as usize];
            let encoded = if slot_span.is_some() && slot_span.slice(bytes) == key_bytes {
                cs.0
            } else {
                let Ok(extra_idx) = u32::try_from(extra.len()) else {
                    return false;
                };
                if extra_idx >= PACKED_HASH_EXTRA_BIT {
                    return false;
                }
                extra.push((key_span, cs));
                PACKED_HASH_EXTRA_BIT | extra_idx
            };
            let h = CsBuildHasher.hash_one(key_bytes);
            match hash.entry(
                h,
                |&entry| {
                    let existing = if entry & PACKED_HASH_EXTRA_BIT == 0 {
                        names[entry as usize].slice(bytes)
                    } else {
                        extra[(entry & !PACKED_HASH_EXTRA_BIT) as usize]
                            .0
                            .slice(bytes)
                    };
                    existing == key_bytes
                },
                |&entry| {
                    let existing = if entry & PACKED_HASH_EXTRA_BIT == 0 {
                        names[entry as usize].slice(bytes)
                    } else {
                        extra[(entry & !PACKED_HASH_EXTRA_BIT) as usize]
                            .0
                            .slice(bytes)
                    };
                    CsBuildHasher.hash_one(existing)
                },
            ) {
                hashbrown::hash_table::Entry::Occupied(mut occ) => *occ.get_mut() = encoded,
                hashbrown::hash_table::Entry::Vacant(vac) => {
                    vac.insert(encoded);
                }
            }
            true
        };

        match self.base.as_deref() {
            None => {}
            Some(CsBase::Packed(table)) => {
                for &entry in table.hash.iter() {
                    let (key_bytes, cs) = table.entry_name_and_cs(entry);
                    if local_has_key(key_bytes) {
                        continue;
                    }
                    let slot_span = names[cs.0 as usize];
                    let key_span = if slot_span.is_some() && slot_span.slice(&bytes) == key_bytes {
                        slot_span
                    } else {
                        let Some(span) = push_bytes(&mut bytes, key_bytes) else {
                            return false;
                        };
                        span
                    };
                    if !insert_key(&bytes, &names, &mut extra, &mut hash, key_span, cs) {
                        return false;
                    }
                }
            }
            Some(CsBase::Owned(table)) => {
                for (key, &cs) in &table.hash {
                    let key_bytes = key.as_slice();
                    if local_has_key(key_bytes) {
                        continue;
                    }
                    let slot_span = names[cs.0 as usize];
                    let key_span = if slot_span.is_some() && slot_span.slice(&bytes) == key_bytes {
                        slot_span
                    } else {
                        let Some(span) = push_bytes(&mut bytes, key_bytes) else {
                            return false;
                        };
                        span
                    };
                    if !insert_key(&bytes, &names, &mut extra, &mut hash, key_span, cs) {
                        return false;
                    }
                }
            }
        }

        for &local in self.hash.iter() {
            if self.names[local as usize].is_some() {
                let cs_idx = base_len + local as usize;
                let key_span = names[cs_idx];
                if !insert_key(
                    &bytes,
                    &names,
                    &mut extra,
                    &mut hash,
                    key_span,
                    CsId(cs_idx as u32),
                ) {
                    return false;
                }
            }
        }

        debug_assert_eq!(bytes.len(), exact_bytes_len);
        debug_assert_eq!(extra.len(), exact_extra_len);

        self.base = Some(Arc::new(CsBase::Packed(PackedCsTable {
            bytes,
            names,
            extra,
            hash,
        })));
        self.names = Vec::new();
        self.overrides = Vec::new();
        self.hash = hashbrown::HashTable::new();
        true
    }

    #[cfg(test)]
    pub(crate) fn is_packed_base(&self) -> bool {
        matches!(self.base.as_deref(), Some(CsBase::Packed(_)))
    }

    #[cfg(test)]
    pub(crate) fn packed_storage_stats(&self) -> Option<(usize, usize, usize, usize)> {
        match self.base.as_deref() {
            Some(CsBase::Packed(table)) => Some((
                table.bytes.len(),
                table.bytes.capacity(),
                table.names.len(),
                table.extra.len(),
            )),
            _ => None,
        }
    }

    #[cfg(test)]
    pub(crate) fn shared_base_ptr(&self) -> Option<*const ()> {
        self.base
            .as_ref()
            .map(|base| Arc::as_ptr(base) as *const ())
    }

    #[cfg(test)]
    pub(crate) fn local_entry_counts(&self) -> (usize, usize, usize) {
        (self.names.len(), self.hash.len(), self.overrides.len())
    }

    #[cfg(test)]
    pub(crate) fn unshare_for_test(&mut self) {
        let table = self.take_owned_table();
        let mut local_hash = hashbrown::HashTable::with_capacity(table.hash.len());
        for (name, cs) in table.hash {
            let h = CsBuildHasher.hash_one(name.as_slice());
            let idx = cs.0;
            debug_assert_eq!(table.names[idx as usize].as_deref(), Some(name.as_slice()));
            local_hash.insert_unique(h, idx, |&existing| {
                CsBuildHasher.hash_one(table.names[existing as usize].as_deref().unwrap_or(&[]))
            });
        }
        self.names = table.names;
        self.hash = local_hash;
    }

    fn take_owned_table(&mut self) -> OwnedCsTable {
        match self.base.take() {
            None => {
                let mut hash = CsHashMap::with_capacity_and_hasher(self.hash.len(), CsBuildHasher);
                for &local in self.hash.iter() {
                    if let Some(name) = &self.names[local as usize] {
                        hash.insert(name.clone(), CsId(local));
                    }
                }
                self.hash.clear();
                OwnedCsTable {
                    names: std::mem::take(&mut self.names),
                    hash,
                }
            }
            Some(base) => {
                let base_len = base.len();
                let mut table = match Arc::try_unwrap(base) {
                    Ok(owned) => owned.into_owned(),
                    Err(shared) => match &*shared {
                        CsBase::Owned(table) => table.clone(),
                        CsBase::Packed(table) => table.to_owned_table(),
                    },
                };
                for (index, name) in self.overrides.drain(..) {
                    table.names[index] = Some(name);
                }
                for &local in self.hash.iter() {
                    if let Some(name) = &self.names[local as usize] {
                        table
                            .hash
                            .insert(name.clone(), CsId((base_len + local as usize) as u32));
                    }
                }
                self.hash.clear();
                table.names.append(&mut self.names);
                table
            }
        }
    }

    fn capture_format(mut self) -> FormatCsTable {
        FormatCsTable(CsBase::Owned(self.take_owned_table()))
    }

    fn restore_format(value: FormatCsTable) -> CsTable {
        CsTable {
            base: Some(Arc::new(value.0)),
            names: Vec::new(),
            overrides: Vec::new(),
            hash: hashbrown::HashTable::new(),
        }
    }

    fn new() -> CsTable {
        let mut names = vec![None; HASH_BASE];
        for (i, name) in [
            (FROZEN_PROTECTION, "inaccessible"),
            (FROZEN_CR, "cr"),
            (FROZEN_END_GROUP, "endgroup"),
            (FROZEN_RIGHT, "right"),
            (FROZEN_FI, "fi"),
            (FROZEN_END_TEMPLATE, "endtemplate"),
            (FROZEN_ENDV, "endtemplate"),
            (FROZEN_RELAX, "relax"),
            (END_WRITE, "endwrite"),
            (FROZEN_DONT_EXPAND, "notexpanded:"),
            (FROZEN_NULL_FONT, "nullfont"),
            (FROZEN_PRIMITIVE, "pdfprimitive"),
        ] {
            names[i] = Some(name.as_bytes().to_vec());
        }
        CsTable {
            base: None,
            names,
            overrides: Vec::new(),
            hash: hashbrown::HashTable::new(),
        }
    }

    pub fn name(&self, cs: CsId) -> Option<&[u8]> {
        let index = cs.0 as usize;
        match &self.base {
            None => self.names.get(index).and_then(|n| n.as_deref()),
            Some(base) => {
                let base_len = base.len();
                if index < base_len {
                    if !self.overrides.is_empty() {
                        if let Some((_, name)) =
                            self.overrides.iter().find(|(slot, _)| *slot == index)
                        {
                            return Some(name.as_slice());
                        }
                    }
                    base.name(index)
                } else {
                    self.names.get(index - base_len).and_then(|n| n.as_deref())
                }
            }
        }
    }

    /// Set the text of a frozen control sequence (a font identifier).  It is
    /// deliberately not entered in the hash: font ids are not user names.
    fn set_name(&mut self, index: usize, name: &[u8]) {
        let base_len = self.base_len();
        if index < base_len {
            let matches_base = self
                .base
                .as_deref()
                .is_some_and(|base| base.name(index) == Some(name));
            if let Some(pos) = self.overrides.iter().position(|(slot, _)| *slot == index) {
                if matches_base {
                    self.overrides.swap_remove(pos);
                } else {
                    let existing = &mut self.overrides[pos].1;
                    existing.clear();
                    existing.extend_from_slice(name);
                }
            } else if !matches_base {
                self.overrides.push((index, name.to_vec()));
            }
            return;
        }
        let local = index - base_len;
        if local >= self.names.len() {
            self.names.resize(local + 1, None);
        }
        self.names[local] = Some(name.to_vec());
    }

    /// Append a frozen slot outside the hash table.  Used for font ids
    /// beyond the permanent `font_id_base..frozen_primitive` range; the
    /// slot is stable for the life of the state and later interned names
    /// are allocated after it.
    fn alloc_slot(&mut self, name: &[u8]) -> CsId {
        let cs = CsId(self.len() as u32);
        self.names.push(Some(name.to_vec()));
        cs
    }

    /// True when `cs` was interned as a user-visible name in `\hash`.
    fn is_interned(&self, cs: CsId) -> bool {
        match self.name(cs) {
            Some(name) => self.hash_get(name) == Some(cs),
            None => false,
        }
    }

    /// Look up an already-interned name without inserting it.
    fn lookup(&self, name: &[u8]) -> Option<CsId> {
        if name.len() == 1 {
            return Some(CsId((SINGLE_BASE + name[0] as usize) as u32));
        }
        if name.is_empty() {
            return Some(CsId(NULL_CS as u32));
        }
        self.hash_get(name)
    }

    /// Intern a name, growing the table without a fixed ceiling.
    fn lookup_or_insert(&mut self, name: &[u8]) -> CsId {
        if name.len() == 1 {
            return CsId((SINGLE_BASE + name[0] as usize) as u32);
        }
        if name.is_empty() {
            return CsId(NULL_CS as u32);
        }
        let h = CsBuildHasher.hash_one(name);
        if let Some(base) = &self.base {
            if let Some(cs) = base.lookup_with_hash(name, h) {
                return cs;
            }
        }
        let base_len = self.base_len();
        let names = &mut self.names;
        match self.hash.entry(
            h,
            |&local| names[local as usize].as_deref() == Some(name),
            |&local| CsBuildHasher.hash_one(names[local as usize].as_deref().unwrap_or(&[])),
        ) {
            hashbrown::hash_table::Entry::Occupied(occ) => {
                CsId((base_len + *occ.get() as usize) as u32)
            }
            hashbrown::hash_table::Entry::Vacant(vac) => {
                let local = names.len();
                let cs = CsId((base_len + local) as u32);
                names.push(Some(name.to_vec()));
                vac.insert(local as u32);
                cs
            }
        }
    }
}

/// A register file: dense 0..255, sparse above, with a level per slot.
#[derive(serde::Serialize, serde::Deserialize, Clone)]
pub struct RegFile<T: Clone> {
    default: T,
    dense: Vec<T>,
    #[serde(with = "serde_arrays")]
    dense_levels: [Level; 256],
    sparse: BTreeMap<u16, (T, Level)>,
}

/// Format representation of a [`RegFile`] whose values need a conversion
/// (currently the token-register file).
#[derive(serde::Serialize, serde::Deserialize)]
pub(crate) struct FormatRegFile<T> {
    default: T,
    dense: Vec<T>,
    #[serde(with = "serde_arrays")]
    dense_levels: [Level; 256],
    sparse: BTreeMap<u16, (T, Level)>,
}

impl RegFile<TokenList> {
    pub(crate) fn capture_format(self, capture: &mut TokenCapture) -> FormatRegFile<TokenRef> {
        let RegFile {
            default,
            dense,
            dense_levels,
            sparse,
        } = self;
        FormatRegFile {
            default: capture.intern(&default),
            dense: dense.iter().map(|v| capture.intern(v)).collect(),
            dense_levels,
            sparse: sparse
                .into_iter()
                .map(|(k, (v, level))| (k, (capture.intern(&v), level)))
                .collect(),
        }
    }
}

impl FormatRegFile<TokenRef> {
    pub(crate) fn restore_format(
        self,
        resolver: &TokenResolver,
    ) -> Result<RegFile<TokenList>, String> {
        Ok(RegFile {
            default: resolver.resolve(self.default)?,
            dense: self
                .dense
                .iter()
                .map(|v| resolver.resolve(*v))
                .collect::<Result<_, _>>()?,
            dense_levels: self.dense_levels,
            sparse: self
                .sparse
                .into_iter()
                .map(|(k, (v, level))| Ok((k, (resolver.resolve(v)?, level))))
                .collect::<Result<_, String>>()?,
        })
    }
}

impl<T: Clone> RegFile<T> {
    fn new(default: T) -> RegFile<T> {
        RegFile {
            default: default.clone(),
            dense: vec![default; 256],
            dense_levels: [Level::ONE; 256],
            sparse: BTreeMap::new(),
        }
    }

    #[inline]
    pub fn get(&self, index: u16) -> T {
        if index < 256 {
            self.dense[index as usize].clone()
        } else {
            self.sparse
                .get(&index)
                .map(|(v, _)| v.clone())
                .unwrap_or_else(|| self.default.clone())
        }
    }

    #[inline]
    pub fn level(&self, index: u16) -> Level {
        if index < 256 {
            self.dense_levels[index as usize]
        } else {
            self.sparse
                .get(&index)
                .map(|(_, l)| *l)
                .unwrap_or(Level::ONE)
        }
    }

    fn set(&mut self, index: u16, value: T, level: Level) {
        if index < 256 {
            self.dense[index as usize] = value;
            self.dense_levels[index as usize] = level;
        } else {
            self.sparse.insert(index, (value, level));
        }
    }
}

#[derive(Clone)]
pub struct Eqtb {
    pub cs: CsTable,
    pub meanings: Vec<Meaning>,
    /// Compact parallel `(cmd, chr)` table mirroring `meanings[i]` (8 bytes per
    /// CS instead of 32 bytes) so token-stream scanning, conditional skipping,
    /// and `get_next` stay cache-hot without dispatching `Payload::as_value`.
    /// Derived on format load; not serialized in `.lfmt`.
    pub(crate) fast: Vec<FastMeaning>,
    /// Frozen identifiers for font ids at or above [`FONT_ID_SLOTS`].
    ///
    /// The low ids have permanent eqtb addresses (`font_id_base + f`), as
    /// in §220.  Higher ids cannot: this engine interns multiletter names
    /// dynamically instead of imposing tex.web's fixed `hash_size`, so
    /// `font_id_base + f` would fall inside the name region.  Such slots
    /// are allocated at the end of the cs table, outside its hash, and
    /// mapped here.  The mapping is derived from that invariant after a
    /// format load; it is not part of the `.lfmt` layout.
    font_id_cs: BTreeMap<u32, CsId>,
    /// Names passed to `Registry::primitive`/`Vm::primitive`, in byte order.
    /// Kept as plain data so `pdflatex-rs --list-primitives` reports exactly what
    /// the engine registered (undefined names and frozen ids do not count).
    pub primitive_names: BTreeSet<Vec<u8>>,
    /// pdfTeX's `prim_lookup` table: primitive names and their permanent
    /// meaning, unaffected by later `\def`/`\let`.
    pub primitives: CsHashMap<Vec<u8>, (u16, i32)>,
    pub save_stack: Vec<SaveEntry>,
    pub cur_level: Level,
    pub cur_group: u8,
    pub cur_boundary: usize,

    int_pars: [i32; INT_PARS],
    int_par_levels: [Level; INT_PARS],
    dimen_pars: [i32; DIMEN_PARS],
    dimen_par_levels: [Level; DIMEN_PARS],
    glue_pars: [GlueSpec; GLUE_PARS],
    glue_par_levels: [Level; GLUE_PARS],
    toks_pars: Vec<TokenList>,
    toks_par_levels: [Level; TOKS_PARS],
    cur_font: FontId,
    cur_font_level: Level,
    math_fonts: [[FontId; 256]; 3],
    math_font_levels: [[Level; 256]; 3],

    codes: [[i32; 256]; 6],
    code_levels: [[Level; 256]; 6],

    pub int_regs: RegFile<i32>,
    pub dimen_regs: RegFile<i32>,
    pub glue_regs: RegFile<GlueSpec>,
    pub mu_glue_regs: RegFile<GlueSpec>,
    pub toks_regs: RegFile<TokenList>,
    pub box_regs: RegFile<Option<NodeId>>,
    pub par_shape: Option<Vec<(i32, i32)>>,
    pub par_shape_level: Level,
}

/// Meanings payload inside [`FormatEqtb`]: structural serde checkpoints use
/// `Deferred`, while `.lfmt` loads resolve directly into live `(meanings, fast)`
/// in a single pass over the bincode slice.
pub(crate) enum FormatMeanings {
    Deferred(Vec<FormatMeaning>),
    Resolved {
        meanings: Vec<Meaning>,
        fast: Vec<FastMeaning>,
    },
}

impl serde::Serialize for FormatMeanings {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            FormatMeanings::Deferred(v) => v.serialize(serializer),
            FormatMeanings::Resolved { .. } => Err(serde::ser::Error::custom(
                "cannot serialize already-resolved FormatMeanings directly",
            )),
        }
    }
}

impl<'de> serde::Deserialize<'de> for FormatMeanings {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Vec::<FormatMeaning>::deserialize(deserializer).map(FormatMeanings::Deferred)
    }
}

/// Format representation of [`Eqtb`]; token-list payloads are table refs.
#[derive(serde::Serialize, serde::Deserialize)]
pub(crate) struct FormatEqtb {
    pub cs: FormatCsTable,
    pub meanings: FormatMeanings,
    // Keep the dense tables off the outer checkpoint decoder's stack.
    // Box is transparent in the bincode layout.
    rest: Box<FormatEqtbRest>,
}

// Struct boundaries have no encoding in bincode. Keep the derived wire
// order while allowing the slice loader to decode the large prefix directly.
#[derive(serde::Serialize, serde::Deserialize)]
struct FormatEqtbRest {
    #[serde(deserialize_with = "de_primitive_names")]
    pub primitive_names: BTreeSet<Vec<u8>>,
    #[serde(deserialize_with = "de_primitives")]
    pub primitives: Vec<(Vec<u8>, (u16, i32))>,
    pub save_stack: Vec<FormatSaveEntry>,
    pub cur_level: Level,
    pub cur_group: u8,
    pub cur_boundary: usize,

    #[serde(with = "serde_arrays")]
    int_pars: [i32; INT_PARS],
    #[serde(with = "serde_arrays")]
    int_par_levels: [Level; INT_PARS],
    #[serde(with = "serde_arrays")]
    dimen_pars: [i32; DIMEN_PARS],
    #[serde(with = "serde_arrays")]
    dimen_par_levels: [Level; DIMEN_PARS],
    glue_pars: [GlueSpec; GLUE_PARS],
    glue_par_levels: [Level; GLUE_PARS],
    toks_pars: Vec<TokenRef>,
    toks_par_levels: [Level; TOKS_PARS],
    cur_font: FontId,
    cur_font_level: Level,
    #[serde(with = "serde_arrays::matrix")]
    math_fonts: [[FontId; 256]; 3],
    #[serde(with = "serde_arrays::matrix")]
    math_font_levels: [[Level; 256]; 3],

    #[serde(with = "serde_arrays::matrix")]
    codes: [[i32; 256]; 6],
    #[serde(with = "serde_arrays::matrix")]
    code_levels: [[Level; 256]; 6],

    pub int_regs: RegFile<i32>,
    pub dimen_regs: RegFile<i32>,
    pub glue_regs: RegFile<GlueSpec>,
    pub mu_glue_regs: RegFile<GlueSpec>,
    pub toks_regs: FormatRegFile<TokenRef>,
    pub box_regs: RegFile<Option<NodeId>>,
    pub par_shape: Option<Vec<(i32, i32)>>,
    pub par_shape_level: Level,
}

fn read_and_restore_meanings(
    reader: &mut SliceBincodeReader<'_>,
    token_lists: &TokenTable,
) -> bincode::Result<(Vec<Meaning>, Vec<FastMeaning>)> {
    let count = reader.sequence_len(8)?;
    let mut meanings = Vec::with_capacity(count);
    let mut fast = Vec::with_capacity(count);
    let mut buf = reader.remaining();
    let start_len = buf.len();

    #[inline(always)]
    fn take<'a>(buf: &mut &'a [u8], n: usize) -> bincode::Result<&'a [u8]> {
        if n > buf.len() {
            return Err(Box::new(bincode::ErrorKind::Io(std::io::Error::from(
                std::io::ErrorKind::UnexpectedEof,
            ))));
        }
        let (head, tail) = buf.split_at(n);
        *buf = tail;
        Ok(head)
    }

    #[inline(always)]
    fn read_u16(buf: &mut &[u8]) -> bincode::Result<u16> {
        Ok(u16::from_le_bytes(take(buf, 2)?.try_into().unwrap()))
    }

    #[inline(always)]
    fn read_u32(buf: &mut &[u8]) -> bincode::Result<u32> {
        Ok(u32::from_le_bytes(take(buf, 4)?.try_into().unwrap()))
    }

    #[inline(always)]
    fn read_u64(buf: &mut &[u8]) -> bincode::Result<u64> {
        Ok(u64::from_le_bytes(take(buf, 8)?.try_into().unwrap()))
    }

    #[inline(always)]
    fn resolve_tok(token_lists: &TokenTable, raw: u64) -> bincode::Result<TokenList> {
        let id = TokenRef::from_raw(raw);
        token_lists.get(id.index()).cloned().ok_or_else(|| {
            Box::new(bincode::ErrorKind::Custom(format!(
                "unknown token-list id {} (have {})",
                id.index(),
                token_lists.len()
            )))
        })
    }

    for _ in 0..count {
        let cmd = read_u16(&mut buf)?;
        let tag = read_u32(&mut buf)?;
        let mut flags = 0u16;
        let (payload, chr) = match tag {
            0 => (Payload::None, 0i32),
            1 => {
                let v = read_u32(&mut buf)? as i32;
                (Payload::Int(v), v)
            }
            2 => {
                let v = read_u32(&mut buf)? as i32;
                (Payload::Char(v), v)
            }
            3 => {
                let list = resolve_tok(token_lists, read_u64(&mut buf)?)?;
                flags = FastMeaning::macro_flags(&list, false);
                (Payload::Macro(list), 0)
            }
            4 => {
                let list = resolve_tok(token_lists, read_u64(&mut buf)?)?;
                flags = FastMeaning::macro_flags(&list, true);
                (Payload::ProtectedMacro(list), 0)
            }
            5 => {
                let v = read_u16(&mut buf)?;
                (Payload::IntParam(v), v as i32)
            }
            6 => {
                let v = read_u16(&mut buf)?;
                (Payload::DimenParam(v), v as i32)
            }
            7 => {
                let v = read_u16(&mut buf)?;
                (Payload::GlueParam(v), v as i32)
            }
            8 => {
                let v = read_u16(&mut buf)?;
                (Payload::MuGlueParam(v), v as i32)
            }
            9 => {
                let v = read_u16(&mut buf)?;
                (Payload::ToksParam(v), v as i32)
            }
            10 => {
                let v = read_u16(&mut buf)?;
                (Payload::IntReg(v), v as i32)
            }
            11 => {
                let v = read_u16(&mut buf)?;
                (Payload::DimenReg(v), v as i32)
            }
            12 => {
                let v = read_u16(&mut buf)?;
                (Payload::GlueReg(v), v as i32)
            }
            13 => {
                let v = read_u16(&mut buf)?;
                (Payload::MuGlueReg(v), v as i32)
            }
            14 => {
                let v = read_u16(&mut buf)?;
                (Payload::ToksReg(v), v as i32)
            }
            15 => {
                let v = read_u16(&mut buf)?;
                (Payload::BoxReg(v), v as i32)
            }
            16 => {
                let k = match read_u32(&mut buf)? {
                    0 => RegKind::Int,
                    1 => RegKind::Dimen,
                    2 => RegKind::Glue,
                    3 => RegKind::MuGlue,
                    other => {
                        return Err(Box::new(bincode::ErrorKind::Custom(format!(
                            "invalid RegKind tag {other}"
                        ))));
                    }
                };
                (Payload::Register(k), k as i32)
            }
            17 => {
                let k = match read_u32(&mut buf)? {
                    0 => CodeKind::Cat,
                    1 => CodeKind::Lc,
                    2 => CodeKind::Uc,
                    3 => CodeKind::Sf,
                    4 => CodeKind::Math,
                    5 => CodeKind::Del,
                    other => {
                        return Err(Box::new(bincode::ErrorKind::Custom(format!(
                            "invalid CodeKind tag {other}"
                        ))));
                    }
                };
                (Payload::Code(k), k.base())
            }
            18 => {
                let s = match read_u32(&mut buf)? {
                    0 => FontSub::Text,
                    1 => FontSub::Script,
                    2 => FontSub::ScriptScript,
                    other => {
                        return Err(Box::new(bincode::ErrorKind::Custom(format!(
                            "invalid FontSub tag {other}"
                        ))));
                    }
                };
                (Payload::MathFont(s), s.base())
            }
            19 => {
                let f = FontId(read_u32(&mut buf)?);
                (Payload::Font(f), f.0 as i32)
            }
            20 => {
                let opt = take(&mut buf, 1)?[0];
                let (node, chr) = match opt {
                    0 => (None, 0i32),
                    1 => {
                        let id = read_u32(&mut buf)?;
                        (Some(NodeId(id)), id as i32)
                    }
                    other => {
                        return Err(Box::new(bincode::ErrorKind::Custom(format!(
                            "invalid Option<NodeId> tag {other}"
                        ))));
                    }
                };
                (Payload::Node(node), chr)
            }
            other => {
                return Err(Box::new(bincode::ErrorKind::Custom(format!(
                    "invalid FormatPayload tag {other}"
                ))));
            }
        };
        let level = Level(read_u16(&mut buf)?);
        meanings.push(Meaning {
            cmd,
            payload,
            level,
        });
        fast.push(FastMeaning { cmd, flags, chr });
    }
    let consumed = start_len - buf.len();
    let _ = reader.take_slice(consumed)?;
    Ok((meanings, fast))
}

impl FormatEqtb {
    pub(crate) fn write_format(&self, out: &mut Vec<u8>) -> bincode::Result<()> {
        match &self.cs.0 {
            CsBase::Owned(table) => table.write_format(out)?,
            CsBase::Packed(table) => table.to_owned_table().write_format(out)?,
        }
        bincode::serialize_into(&mut *out, &self.meanings)?;
        bincode::serialize_into(out, &self.rest)
    }

    pub(crate) fn read_format_with_tokens(
        reader: &mut SliceBincodeReader<'_>,
        token_lists: &TokenTable,
    ) -> bincode::Result<Self> {
        let cs = FormatCsTable(CsBase::Packed(PackedCsTable::read_format(reader)?));
        let (meanings, fast) = read_and_restore_meanings(reader, token_lists)?;
        let rest = reader.deserialize()?;
        Ok(Self {
            cs,
            meanings: FormatMeanings::Resolved { meanings, fast },
            rest,
        })
    }

    /// Read-only integer parameter access for checkpoint compatibility checks.
    /// This does not expose the table for mutation or change `.lfmt` bytes.
    pub(crate) fn int_par(&self, code: usize) -> i32 {
        self.rest.int_pars[code]
    }
}

impl Eqtb {
    pub(crate) fn capture_format(self, capture: &mut TokenCapture) -> FormatEqtb {
        let Eqtb {
            cs,
            meanings,
            fast: _,
            font_id_cs: _,
            primitive_names,
            primitives,
            save_stack,
            cur_level,
            cur_group,
            cur_boundary,
            int_pars,
            int_par_levels,
            dimen_pars,
            dimen_par_levels,
            glue_pars,
            glue_par_levels,
            toks_pars,
            toks_par_levels,
            cur_font,
            cur_font_level,
            math_fonts,
            math_font_levels,
            codes,
            code_levels,
            int_regs,
            dimen_regs,
            glue_regs,
            mu_glue_regs,
            toks_regs,
            box_regs,
            par_shape,
            par_shape_level,
        } = self;
        let cs = cs.capture_format();
        let mut primitives: Vec<_> = primitives.into_iter().collect();
        primitives.sort_by(|a, b| a.0.cmp(&b.0));
        let meanings = meanings
            .into_iter()
            .map(|m| m.capture_format(capture))
            .collect();
        let save_stack = save_stack
            .into_iter()
            .map(|e| e.capture_format(capture))
            .collect();
        let toks_pars = toks_pars.iter().map(|list| capture.intern(list)).collect();
        let toks_regs = toks_regs.capture_format(capture);
        FormatEqtb {
            cs,
            meanings: FormatMeanings::Deferred(meanings),
            rest: Box::new(FormatEqtbRest {
                primitive_names,
                primitives,
                save_stack,
                cur_level,
                cur_group,
                cur_boundary,
                int_pars,
                int_par_levels,
                dimen_pars,
                dimen_par_levels,
                glue_pars,
                glue_par_levels,
                toks_pars,
                toks_par_levels,
                cur_font,
                cur_font_level,
                math_fonts,
                math_font_levels,
                codes,
                code_levels,
                int_regs,
                dimen_regs,
                glue_regs,
                mu_glue_regs,
                toks_regs,
                box_regs,
                par_shape,
                par_shape_level,
            }),
        }
    }

    pub(crate) fn restore_format(
        value: FormatEqtb,
        resolver: &TokenResolver,
    ) -> Result<Eqtb, String> {
        let FormatEqtb { cs, meanings, rest } = value;
        let FormatEqtbRest {
            primitive_names,
            primitives,
            save_stack,
            cur_level,
            cur_group,
            cur_boundary,
            int_pars,
            int_par_levels,
            dimen_pars,
            dimen_par_levels,
            glue_pars,
            glue_par_levels,
            toks_pars,
            toks_par_levels,
            cur_font,
            cur_font_level,
            math_fonts,
            math_font_levels,
            codes,
            code_levels,
            int_regs,
            dimen_regs,
            glue_regs,
            mu_glue_regs,
            toks_regs,
            box_regs,
            par_shape,
            par_shape_level,
        } = *rest;
        let cs = CsTable::restore_format(cs);
        let primitives: CsHashMap<Vec<u8>, (u16, i32)> = primitives.into_iter().collect();
        let (live_meanings, fast) = match meanings {
            FormatMeanings::Resolved { meanings, fast } => (meanings, fast),
            FormatMeanings::Deferred(meanings) => {
                let mut live_meanings = Vec::with_capacity(meanings.len());
                let mut fast = Vec::with_capacity(meanings.len());
                for meaning in meanings {
                    let meaning = Meaning::restore_format(meaning, resolver)?;
                    fast.push(FastMeaning::from_meaning(&meaning));
                    live_meanings.push(meaning);
                }
                (live_meanings, fast)
            }
        };
        let save_stack = save_stack
            .into_iter()
            .map(|e| SaveEntry::restore_format(e, resolver))
            .collect::<Result<Vec<_>, _>>()?;
        let toks_pars = toks_pars
            .into_iter()
            .map(|r| resolver.resolve(r))
            .collect::<Result<Vec<_>, _>>()?;
        let toks_regs = toks_regs.restore_format(resolver)?;
        let mut eqtb = Eqtb {
            cs,
            meanings: live_meanings,
            fast,
            font_id_cs: BTreeMap::new(),
            primitive_names,
            primitives,
            save_stack,
            cur_level,
            cur_group,
            cur_boundary,
            int_pars,
            int_par_levels,
            dimen_pars,
            dimen_par_levels,
            glue_pars,
            glue_par_levels,
            toks_pars,
            toks_par_levels,
            cur_font,
            cur_font_level,
            math_fonts,
            math_font_levels,
            codes,
            code_levels,
            int_regs,
            dimen_regs,
            glue_regs,
            mu_glue_regs,
            toks_regs,
            box_regs,
            par_shape,
            par_shape_level,
        };
        eqtb.rebuild_font_id_cs();
        Ok(eqtb)
    }
}

impl Eqtb {
    pub fn new() -> Eqtb {
        let mut eqtb = Eqtb {
            cs: CsTable::new(),
            meanings: vec![Meaning::undefined(); HASH_BASE],
            fast: vec![FastMeaning::UNDEFINED; HASH_BASE],
            font_id_cs: BTreeMap::new(),
            primitive_names: BTreeSet::new(),
            primitives: CsHashMap::with_hasher(CsBuildHasher),
            save_stack: Vec::new(),
            cur_level: Level::ONE,
            cur_group: cmd::BOTTOM_LEVEL,
            cur_boundary: 0,
            int_pars: [0; INT_PARS],
            int_par_levels: [Level::ONE; INT_PARS],
            dimen_pars: [0; DIMEN_PARS],
            dimen_par_levels: [Level::ONE; DIMEN_PARS],
            glue_pars: [GlueSpec::shared_zero(); GLUE_PARS],
            glue_par_levels: [Level::ONE; GLUE_PARS],
            toks_pars: vec![TokenList::default(); TOKS_PARS],
            toks_par_levels: [Level::ONE; TOKS_PARS],
            cur_font: FontId::NULL,
            cur_font_level: Level::ONE,
            math_fonts: [[FontId::NULL; 256]; 3],
            math_font_levels: [[Level::ONE; 256]; 3],
            codes: [[0; 256]; 6],
            code_levels: [[Level::ONE; 256]; 6],
            int_regs: RegFile::new(0),
            dimen_regs: RegFile::new(0),
            glue_regs: RegFile::new(GlueSpec::shared_zero()),
            mu_glue_regs: RegFile::new(GlueSpec::shared_zero()),
            toks_regs: RegFile::new(TokenList::default()),
            box_regs: RegFile::new(None),
            par_shape: None,
            par_shape_level: Level::ONE,
        };
        eqtb.init_defaults();
        eqtb
    }

    fn init_defaults(&mut self) {
        // §224: conventional ASCII initialisation.
        for k in 0..256usize {
            self.codes[CodeKind::Cat as usize][k] = cmd::OTHER_CHAR as i32;
            self.codes[CodeKind::Sf as usize][k] = 1000;
            self.codes[CodeKind::Math as usize][k] = k as i32;
        }
        self.set_code(CodeKind::Cat, 13, cmd::CAR_RET as i32);
        self.set_code(CodeKind::Cat, 32, cmd::SPACER as i32);
        self.set_code(CodeKind::Cat, b'\\' as u8, cmd::ESCAPE as i32);
        self.set_code(CodeKind::Cat, b'%' as u8, cmd::COMMENT as i32);
        self.set_code(CodeKind::Cat, 127, cmd::INVALID_CHAR as i32);
        self.set_code(CodeKind::Cat, 0, cmd::IGNORE as i32);
        for k in b'0' as usize..=b'9' as usize {
            self.codes[CodeKind::Math as usize][k] = (k + 0x7000) as i32;
        }
        for k in b'A' as usize..=b'Z' as usize {
            self.set_code(CodeKind::Cat, k as u8, cmd::LETTER as i32);
            self.set_code(CodeKind::Cat, (k + 32) as u8, cmd::LETTER as i32);
            self.codes[CodeKind::Math as usize][k] = (k + 0x7100) as i32;
            self.codes[CodeKind::Math as usize][k + 32] = (k + 32 + 0x7100) as i32;
            self.codes[CodeKind::Lc as usize][k] = (k + 32) as i32;
            self.codes[CodeKind::Lc as usize][k + 32] = (k + 32) as i32;
            self.codes[CodeKind::Uc as usize][k] = k as i32;
            self.codes[CodeKind::Uc as usize][k + 32] = k as i32;
            // tex.web §224: only capital letters start with space factor 999;
            // lowercase letters keep the initial 1000.
            self.codes[CodeKind::Sf as usize][k] = 999;
        }
        // §230: integer parameters.
        self.set_int_par(MAG_CODE, 1000);
        self.set_int_par(TOLERANCE_CODE, 10000);
        self.set_int_par(HANG_AFTER_CODE, 1);
        self.set_int_par(MAX_DEAD_CYCLES_CODE, 25);
        self.set_int_par(ESCAPE_CHAR_CODE, b'\\' as i32);
        self.set_int_par(END_LINE_CHAR_CODE, 13);
        // TeX initializes all integer parameters to zero (§232); the
        // newline character is therefore 0 until \\newlinechar is set.
        self.set_int_par(NEW_LINE_CHAR_CODE, 0);
        // §pdftex §32a: pdfTeX's own defaults.
        self.set_int_par(PDF_COMPRESS_LEVEL_CODE, 9);
        self.set_int_par(PDF_DECIMAL_DIGITS_CODE, 3);
        self.set_int_par(PDF_IMAGE_RESOLUTION_CODE, 72);
        self.set_int_par(PDF_MAJOR_VERSION_CODE, 1);
        self.set_int_par(PDF_MINOR_VERSION_CODE, 4);
        self.set_int_par(PDF_GAMMA_CODE, 1000);
        self.set_int_par(PDF_IMAGE_GAMMA_CODE, 2200);
        self.set_int_par(PDF_IMAGE_HICOLOR_CODE, 1);
        // pdftex manual §"Tracing": -1 is never an open stream and restores
        // normal \show output.
        self.set_int_par(SHOW_STREAM_CODE, -1);
        self.set_dimen_par(PDF_H_ORIGIN_CODE, 4_736_287);
        self.set_dimen_par(PDF_V_ORIGIN_CODE, 4_736_287);
        self.set_dimen_par(PDF_PX_DIMEN_CODE, 65_782);
        for code in [
            PDF_FIRST_LINE_HEIGHT_CODE,
            PDF_LAST_LINE_DEPTH_CODE,
            PDF_EACH_LINE_HEIGHT_CODE,
            PDF_EACH_LINE_DEPTH_CODE,
            PDF_IGNORED_DIMEN_CODE,
        ] {
            self.set_dimen_par(code, -65_536_000);
        }
        for k in 0..256usize {
            self.codes[CodeKind::Del as usize][k] = -1;
        }
        self.codes[CodeKind::Del as usize][b'.' as usize] = 0;
    }

    // ----- control-sequence table --------------------------------------

    pub fn id_lookup(&mut self, name: &[u8]) -> CsId {
        let cs = self.cs.lookup_or_insert(name);
        if cs.0 as usize >= self.meanings.len() {
            self.meanings.push(Meaning::undefined());
            self.fast.push(FastMeaning::UNDEFINED);
        }
        cs
    }

    /// The numeric character definition produced by LaTeX's newwrite.
    /// Primitive integer payloads and unrelated count registers are not write
    /// register identities, even when their numeric values happen to agree.
    pub(crate) fn named_numeric_register_value(&self, name: &[u8]) -> Option<i32> {
        let cs = self.cs.lookup(name)?;
        let meaning = self.meaning(cs);
        match (meaning.cmd, &meaning.payload) {
            (cmd::CHAR_GIVEN, Payload::Char(value)) => Some(*value),
            _ => None,
        }
    }

    pub fn name(&self, cs: CsId) -> Option<&[u8]> {
        self.cs.name(cs)
    }

    /// The frozen identifier token for font `f` (§1254).
    ///
    /// Fonts 0..255 keep the permanent address `font_id_base + f`.
    /// Higher ids get a slot appended to the cs table, outside its hash,
    /// so the identifier can never alias an interned control sequence.
    pub fn font_identifier_cs(&mut self, font: FontId) -> CsId {
        let f = font.0;
        if (f as usize) < FONT_ID_SLOTS {
            return CsId((FONT_ID_BASE + f as usize) as u32);
        }
        if let Some(&cs) = self.font_id_cs.get(&f) {
            return cs;
        }
        let cs = self.cs.alloc_slot(format!("FONT{f}").as_bytes());
        self.set_meaning_direct(
            cs.0 as usize,
            Meaning {
                cmd: cmd::SET_FONT,
                payload: Payload::Font(font),
                level: Level::ONE,
            },
        );
        self.font_id_cs.insert(f, cs);
        cs
    }

    /// §1254/§1257: `eqtb[font_id_base+f]:=eqtb[u]; font_id_text(f):=t`.
    /// `\the<font>` yields this frozen identifier, not the user's name.
    pub fn define_font_identifier(&mut self, font: FontId, id_text: &str) {
        let index = self.font_identifier_cs(font).0 as usize;
        self.set_meaning_direct(
            index,
            Meaning {
                cmd: cmd::SET_FONT,
                payload: Payload::Font(font),
                level: Level::ONE,
            },
        );
        self.cs.set_name(index, id_text.as_bytes());
    }

    /// Restore the high-font-id mapping from the cs table.  Frozen slots
    /// are the `SET_FONT` entries outside the hash; user-visible names are
    /// always interned there (§220 keeps the two regions disjoint).
    fn rebuild_font_id_cs(&mut self) {
        self.font_id_cs.clear();
        let end = self.cs.len().min(self.fast.len());
        for index in HASH_BASE..end {
            let fm = self.fast[index];
            if fm.cmd == cmd::SET_FONT && fm.chr >= FONT_ID_SLOTS as i32 {
                if let Payload::Font(font) = self.meanings[index].payload {
                    let cs = CsId(index as u32);
                    if !self.cs.is_interned(cs) {
                        self.font_id_cs.insert(font.0, cs);
                    }
                }
            }
        }
    }

    /// Look up a name without creating a control sequence.
    pub fn lookup(&self, name: &[u8]) -> Option<CsId> {
        self.cs.lookup(name)
    }

    /// Compatibility accessors used by the scanner; indices are CsIds.
    #[inline]
    pub fn eq_type(&self, p: usize) -> u16 {
        self.fast[p].cmd
    }
    #[inline]
    pub fn equiv(&self, p: usize) -> i32 {
        self.fast[p].chr
    }

    pub fn meaning(&self, cs: CsId) -> &Meaning {
        &self.meanings[cs.0 as usize]
    }

    #[inline]
    pub fn cmd(&self, cs: CsId) -> u16 {
        self.fast[cs.0 as usize].cmd
    }

    #[inline]
    pub fn payload(&self, cs: CsId) -> &Payload {
        &self.meanings[cs.0 as usize].payload
    }

    /// `eq_type(p)=t and equiv(p)=e` (`etex.ch` §19.277).
    pub fn meaning_equiv(&self, cs: CsId, meaning: &Meaning) -> bool {
        let old = &self.meanings[cs.0 as usize];
        old.cmd == meaning.cmd && old.payload.equiv(&meaning.payload)
    }

    #[inline]
    pub fn value(&self, cs: CsId) -> i32 {
        self.fast[cs.0 as usize].chr
    }

    #[inline]
    pub(crate) fn set_meaning_direct(&mut self, index: usize, meaning: Meaning) {
        if index >= self.meanings.len() {
            self.meanings.resize(index + 1, Meaning::undefined());
            self.fast.resize(index + 1, FastMeaning::UNDEFINED);
        }
        self.fast[index] = FastMeaning::from_meaning(&meaning);
        self.meanings[index] = meaning;
    }

    pub fn set_frozen(&mut self, index: usize, cmd: u16, payload: Payload) {
        self.set_meaning_direct(
            index,
            Meaning {
                cmd,
                payload,
                level: Level::ONE,
            },
        );
    }

    // ----- code tables --------------------------------------------------

    #[inline]
    pub fn code(&self, kind: CodeKind, index: u8) -> i32 {
        self.codes[kind as usize][index as usize]
    }

    #[inline]
    pub fn set_code(&mut self, kind: CodeKind, index: u8, value: i32) {
        self.codes[kind as usize][index as usize] = value;
    }

    #[inline]
    pub fn cat_code(&self, c: u8) -> u16 {
        self.code(CodeKind::Cat, c) as u16
    }
    #[inline]
    pub fn lc_code(&self, c: u8) -> i32 {
        self.code(CodeKind::Lc, c)
    }
    #[inline]
    pub fn uc_code(&self, c: u8) -> i32 {
        self.code(CodeKind::Uc, c)
    }
    #[inline]
    pub fn sf_code(&self, c: u8) -> i32 {
        self.code(CodeKind::Sf, c)
    }
    #[inline]
    pub fn math_code(&self, c: u8) -> i32 {
        self.code(CodeKind::Math, c)
    }
    #[inline]
    pub fn del_code(&self, c: u8) -> i32 {
        self.code(CodeKind::Del, c)
    }

    // ----- scalar parameters -------------------------------------------

    pub fn int_par(&self, code: usize) -> i32 {
        self.int_pars[code]
    }
    /// Startup initialisation: no save entry, stays at level one.
    pub fn set_int_par(&mut self, code: usize, v: i32) {
        self.int_pars[code] = v;
        self.int_par_levels[code] = Level::ONE;
    }
    pub fn dimen_par(&self, code: usize) -> i32 {
        self.dimen_pars[code]
    }
    pub fn set_dimen_par(&mut self, code: usize, v: i32) {
        self.dimen_pars[code] = v;
    }
    pub fn glue_par(&self, code: usize) -> GlueSpec {
        self.glue_pars[code]
    }
    pub fn toks_par(&self, code: u16) -> TokenList {
        self.toks_pars[code as usize].clone()
    }
    pub fn cur_font(&self) -> FontId {
        self.cur_font
    }
    pub fn set_cur_font(&mut self, font: FontId) {
        self.cur_font = font;
    }
    pub fn math_font(&self, sub: FontSub, family: u16) -> FontId {
        self.math_fonts[sub as usize][family as usize]
    }
    pub fn set_math_font(&mut self, sub: FontSub, family: u16, font: FontId) {
        self.math_fonts[sub as usize][family as usize] = font;
    }

    // ----- assignment with save entries --------------------------------

    pub fn assign_meaning(&mut self, cs: CsId, meaning: Meaning, global: bool) {
        let p = cs.0 as usize;
        let fast = FastMeaning::from_meaning(&meaning);
        if global {
            self.fast[p] = fast;
            self.meanings[p] = Meaning {
                level: Level::ONE,
                ..meaning
            };
            return;
        }
        if self.cur_level > Level::ONE && self.meanings[p].level != self.cur_level {
            let old = self.meanings[p].clone();
            let level = old.level;
            self.save_stack.push(SaveEntry::Restore {
                loc: Location::Meaning(cs),
                old: OldValue::Meaning(old),
                level,
            });
        }
        self.fast[p] = fast;
        self.meanings[p] = Meaning {
            level: self.cur_level,
            ..meaning
        };
    }

    pub fn assign_int_par(&mut self, code: usize, v: i32, global: bool) {
        if global || self.cur_level == Level::ONE {
            self.set_int_par(code, v);
            return;
        }
        if self.int_par_levels[code] != self.cur_level {
            self.save_stack.push(SaveEntry::Restore {
                loc: Location::IntParam(code as u16),
                old: OldValue::Int(self.int_pars[code]),
                level: self.int_par_levels[code],
            });
        }
        self.int_pars[code] = v;
        self.int_par_levels[code] = self.cur_level;
    }

    pub fn assign_dimen_par(&mut self, code: usize, v: i32, global: bool) {
        if global || self.cur_level == Level::ONE {
            self.dimen_pars[code] = v;
            self.dimen_par_levels[code] = Level::ONE;
            return;
        }
        if self.dimen_par_levels[code] != self.cur_level {
            self.save_stack.push(SaveEntry::Restore {
                loc: Location::DimenParam(code as u16),
                old: OldValue::Int(self.dimen_pars[code]),
                level: self.dimen_par_levels[code],
            });
        }
        self.dimen_pars[code] = v;
        self.dimen_par_levels[code] = self.cur_level;
    }

    pub fn assign_code(&mut self, kind: CodeKind, index: u8, v: i32, global: bool) {
        if global || self.cur_level == Level::ONE {
            self.set_code(kind, index, v);
            self.code_levels[kind as usize][index as usize] = Level::ONE;
            return;
        }
        let level = self.code_levels[kind as usize][index as usize];
        if level != self.cur_level {
            self.save_stack.push(SaveEntry::Restore {
                loc: Location::Code(kind, index),
                old: OldValue::Int(self.code(kind, index)),
                level,
            });
        }
        self.set_code(kind, index, v);
        self.code_levels[kind as usize][index as usize] = self.cur_level;
    }

    fn save_reg(&mut self, loc: Location, level: Level, old_value: OldValue) -> bool {
        if self.cur_level == Level::ONE || level == self.cur_level {
            false
        } else {
            self.save_stack.push(SaveEntry::Restore {
                loc,
                old: old_value,
                level,
            });
            true
        }
    }

    pub fn assign_int_reg(&mut self, index: u16, v: i32, global: bool) {
        if global {
            self.int_regs.set(index, v, Level::ONE);
        } else {
            let level = self.int_regs.level(index);
            let old = self.int_regs.get(index);
            self.save_reg(Location::IntReg(index), level, OldValue::Int(old));
            self.int_regs.set(index, v, self.cur_level);
        }
    }

    pub fn assign_dimen_reg(&mut self, index: u16, v: i32, global: bool) {
        if global {
            self.dimen_regs.set(index, v, Level::ONE);
        } else {
            let level = self.dimen_regs.level(index);
            let old = self.dimen_regs.get(index);
            self.save_reg(Location::DimenReg(index), level, OldValue::Int(old));
            self.dimen_regs.set(index, v, self.cur_level);
        }
    }

    pub fn assign_glue_reg(&mut self, index: u16, v: GlueSpec, global: bool, mu: bool) {
        if mu {
            if global {
                self.mu_glue_regs.set(index, v, Level::ONE);
            } else {
                let level = self.mu_glue_regs.level(index);
                let old = self.mu_glue_regs.get(index);
                self.save_reg(Location::MuGlueReg(index), level, OldValue::Glue(old));
                self.mu_glue_regs.set(index, v, self.cur_level);
            }
        } else if global {
            self.glue_regs.set(index, v, Level::ONE);
        } else {
            let level = self.glue_regs.level(index);
            let old = self.glue_regs.get(index);
            self.save_reg(Location::GlueReg(index), level, OldValue::Glue(old));
            self.glue_regs.set(index, v, self.cur_level);
        }
    }

    pub fn assign_glue_par(&mut self, code: usize, v: GlueSpec, global: bool) {
        if global || self.cur_level == Level::ONE {
            self.glue_pars[code] = v;
            self.glue_par_levels[code] = Level::ONE;
            return;
        }
        if self.glue_par_levels[code] != self.cur_level {
            self.save_stack.push(SaveEntry::Restore {
                loc: Location::GlueParam(code as u16),
                old: OldValue::Glue(self.glue_pars[code]),
                level: self.glue_par_levels[code],
            });
        }
        self.glue_pars[code] = v;
        self.glue_par_levels[code] = self.cur_level;
    }

    /// §1079/§1110: `\box n` moves the node out and sets the register void
    /// in place, without an entry on the save stack (eq_level is unchanged).
    pub fn void_box_reg(&mut self, index: u16) -> Option<NodeId> {
        let node = self.box_regs.get(index);
        let level = self.box_regs.level(index);
        self.box_regs.set(index, None, level);
        node
    }

    /// §976 `vsplit`: replace a box register in place, keeping its level
    /// (the old node list was already transferred or freed by the caller).
    pub fn replace_box_reg(&mut self, index: u16, node: Option<NodeId>) {
        let level = self.box_regs.level(index);
        self.box_regs.set(index, node, level);
    }

    /// §275/§1226 `eq_define` for a box register.  Returns the old node
    /// when it is discarded (not saved), so the caller can flush it.
    pub fn assign_box_reg(
        &mut self,
        index: u16,
        node: Option<NodeId>,
        global: bool,
    ) -> Option<NodeId> {
        if self.box_regs.get(index) == node {
            // Same handle: cannot destroy and re-store it.  Keep the value
            // and just update its level.
            self.box_regs.set(
                index,
                node,
                if global { Level::ONE } else { self.cur_level },
            );
            return None;
        }
        if global {
            let old = self.box_regs.get(index);
            self.box_regs.set(index, node, Level::ONE);
            old
        } else {
            let level = self.box_regs.level(index);
            let old = self.box_regs.get(index);
            let saved = self.save_reg(Location::BoxReg(index), level, OldValue::Node(old));
            self.box_regs.set(index, node, self.cur_level);
            if saved { None } else { old }
        }
    }

    pub fn assign_toks_reg(&mut self, index: u16, list: TokenList, global: bool) {
        if global {
            self.toks_regs.set(index, list, Level::ONE);
        } else {
            let level = self.toks_regs.level(index);
            let old = self.toks_regs.get(index);
            self.save_reg(Location::ToksReg(index), level, OldValue::TokenList(old));
            self.toks_regs.set(index, list, self.cur_level);
        }
    }

    pub fn assign_toks_par(&mut self, code: u16, list: TokenList, global: bool) {
        let i = code as usize;
        if global || self.cur_level == Level::ONE {
            self.toks_pars[i] = list;
            self.toks_par_levels[i] = Level::ONE;
            return;
        }
        if self.toks_par_levels[i] != self.cur_level {
            self.save_stack.push(SaveEntry::Restore {
                loc: Location::ToksParam(code),
                old: OldValue::TokenList(self.toks_pars[i].clone()),
                level: self.toks_par_levels[i],
            });
        }
        self.toks_pars[i] = list;
        self.toks_par_levels[i] = self.cur_level;
    }

    pub fn par_shape(&self) -> Option<Vec<(i32, i32)>> {
        self.par_shape.clone()
    }

    pub fn assign_par_shape(&mut self, shape: Option<Vec<(i32, i32)>>, global: bool) {
        if global || self.cur_level == Level::ONE {
            self.par_shape = shape;
            self.par_shape_level = Level::ONE;
            return;
        }
        if self.par_shape_level != self.cur_level {
            self.save_stack.push(SaveEntry::Restore {
                loc: Location::ParShape,
                old: OldValue::ParShape(self.par_shape.clone()),
                level: self.par_shape_level,
            });
        }
        self.par_shape = shape;
        self.par_shape_level = self.cur_level;
    }

    pub fn assign_cur_font(&mut self, font: FontId, global: bool) {
        if global {
            self.cur_font = font;
            self.cur_font_level = Level::ONE;
        } else {
            if self.cur_font_level != self.cur_level {
                self.save_stack.push(SaveEntry::Restore {
                    loc: Location::CurFont,
                    old: OldValue::Font(self.cur_font),
                    level: self.cur_font_level,
                });
            }
            self.cur_font = font;
            self.cur_font_level = self.cur_level;
        }
    }

    pub fn assign_math_font(&mut self, sub: FontSub, family: u16, font: FontId, global: bool) {
        let i = sub as usize;
        let f = family as usize;
        if global {
            self.math_fonts[i][f] = font;
            self.math_font_levels[i][f] = Level::ONE;
        } else {
            if self.math_font_levels[i][f] != self.cur_level {
                self.save_stack.push(SaveEntry::Restore {
                    loc: Location::MathFont { sub, family },
                    old: OldValue::Font(self.math_fonts[i][f]),
                    level: self.math_font_levels[i][f],
                });
            }
            self.math_fonts[i][f] = font;
            self.math_font_levels[i][f] = self.cur_level;
        }
    }

    pub fn location_level(&self, loc: &Location) -> Level {
        match *loc {
            Location::Meaning(cs) => self.meanings[cs.0 as usize].level,
            Location::IntParam(c) => self.int_par_levels[c as usize],
            Location::DimenParam(c) => self.dimen_par_levels[c as usize],
            Location::GlueParam(c) => self.glue_par_levels[c as usize],
            Location::ToksParam(c) => self.toks_par_levels[c as usize],
            Location::CurFont => self.cur_font_level,
            Location::MathFont { sub, family } => {
                self.math_font_levels[sub as usize][family as usize]
            }
            Location::IntReg(i) => self.int_regs.level(i),
            Location::DimenReg(i) => self.dimen_regs.level(i),
            Location::GlueReg(i) => self.glue_regs.level(i),
            Location::MuGlueReg(i) => self.mu_glue_regs.level(i),
            Location::ToksReg(i) => self.toks_regs.level(i),
            Location::BoxReg(i) => self.box_regs.level(i),
            Location::Code(k, i) => self.code_levels[k as usize][i as usize],
            Location::ParShape => self.par_shape_level,
            Location::MuGlueParam(_) => Level::ONE,
        }
    }

    /// Restore a saved location (`tex.web` §284).  Returns a box node that
    /// is discarded: the saved value when a global current value is
    /// retained, else the current value being replaced.
    pub fn restore_location(
        &mut self,
        loc: Location,
        old: OldValue,
        old_level: Level,
    ) -> Option<NodeId> {
        if self.location_level(&loc).is_global() {
            return match old {
                OldValue::Node(node) => node,
                _ => None,
            };
        }
        match (loc, old) {
            (Location::Meaning(cs), OldValue::Meaning(m)) => {
                let p = cs.0 as usize;
                self.fast[p] = FastMeaning::from_meaning(&m);
                self.meanings[p] = m;
            }
            (Location::IntParam(c), OldValue::Int(v)) => {
                self.int_pars[c as usize] = v;
                self.int_par_levels[c as usize] = old_level;
            }
            (Location::DimenParam(c), OldValue::Int(v)) => {
                self.dimen_pars[c as usize] = v;
                self.dimen_par_levels[c as usize] = old_level;
            }
            (Location::GlueParam(c), OldValue::Glue(v)) => {
                self.glue_pars[c as usize] = v;
                self.glue_par_levels[c as usize] = old_level;
            }
            (Location::ToksParam(c), OldValue::TokenList(v)) => {
                self.toks_pars[c as usize] = v;
                self.toks_par_levels[c as usize] = old_level;
            }
            (Location::CurFont, OldValue::Font(f)) => {
                self.cur_font = f;
                self.cur_font_level = old_level;
            }
            (Location::MathFont { sub, family }, OldValue::Font(f)) => {
                self.math_fonts[sub as usize][family as usize] = f;
                self.math_font_levels[sub as usize][family as usize] = old_level;
            }
            (Location::IntReg(i), OldValue::Int(v)) => {
                self.int_regs.set(i, v, old_level);
            }
            (Location::DimenReg(i), OldValue::Int(v)) => {
                self.dimen_regs.set(i, v, old_level);
            }
            (Location::GlueReg(i), OldValue::Glue(v)) => {
                self.glue_regs.set(i, v, old_level);
            }
            (Location::MuGlueReg(i), OldValue::Glue(v)) => {
                self.mu_glue_regs.set(i, v, old_level);
            }
            (Location::ToksReg(i), OldValue::TokenList(v)) => {
                self.toks_regs.set(i, v, old_level);
            }
            (Location::BoxReg(i), OldValue::Node(v)) => {
                let discarded = self.box_regs.get(i);
                self.box_regs.set(i, v, old_level);
                return discarded;
            }
            (Location::Code(k, i), OldValue::Int(v)) => {
                self.codes[k as usize][i as usize] = v;
                self.code_levels[k as usize][i as usize] = old_level;
            }
            (Location::ParShape, OldValue::ParShape(s)) => {
                self.par_shape = s;
                self.par_shape_level = old_level;
            }
            _ => return None,
        }
        None
    }

    pub fn begin_group(&mut self, group: u8, line: i32, file: usize) -> bool {
        let Some(next) = self.cur_level.next() else {
            return false;
        };
        self.save_stack.push(SaveEntry::LevelBoundary {
            group: self.cur_group,
            boundary: self.cur_boundary,
            line,
            file,
        });
        self.cur_boundary = self.save_stack.len() - 1;
        self.cur_group = group;
        self.cur_level = next;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::TokenList;

    #[test]
    fn packed_control_sequences_round_trip_print_names_and_lookup_keys() {
        let mut table = CsTable::new();
        let name = b"macro\xff";
        let id = table.lookup_or_insert(name);
        let frozen = table.alloc_slot(name);
        let alias = table.alloc_slot(b"printed text");

        let mut owned = table.take_owned_table();
        owned.hash.insert(b"lookup key".to_vec(), alias);
        let mut data = Vec::new();
        owned.write_format(&mut data).unwrap();
        let packed = PackedCsTable::read_format(&mut SliceBincodeReader::new(&data)).unwrap();
        let mut loaded = CsTable::restore_format(FormatCsTable(CsBase::Packed(packed)));
        assert_eq!(loaded.name(id), Some(name.as_slice()));
        assert_eq!(loaded.name(frozen), Some(name.as_slice()));
        assert_eq!(loaded.lookup_or_insert(name), id);
        assert_eq!(loaded.name(alias), Some(b"printed text".as_slice()));
        assert_eq!(loaded.lookup(b"lookup key"), Some(alias));
        assert_eq!(loaded.lookup(b"printed text"), None);

        let mut recaptured = Vec::new();
        loaded
            .take_owned_table()
            .write_format(&mut recaptured)
            .unwrap();
        assert_eq!(recaptured, data);
        assert!(
            PackedCsTable::read_format(&mut SliceBincodeReader::new(&data[..data.len() - 1]))
                .is_err()
        );
        let name_pool_start = 8 + 4 * owned.names.len();
        let error =
            PackedCsTable::read_format(&mut SliceBincodeReader::new(&data[..name_pool_start]))
                .err()
                .expect("truncated name pool");
        assert!(error.to_string().contains("unexpected end of file"));
    }

    #[test]
    fn duplicate_packed_control_sequence_keys_use_the_last_slot() {
        let mut data = Vec::new();
        data.extend_from_slice(&2u64.to_le_bytes());
        for _ in 0..2 {
            data.extend_from_slice(&(CS_NAME_IN_HASH | 3).to_le_bytes());
        }
        data.extend_from_slice(b"keykey");
        data.extend_from_slice(&0u64.to_le_bytes());

        let table = PackedCsTable::read_format(&mut SliceBincodeReader::new(&data)).unwrap();
        assert_eq!(
            table.lookup_with_hash(b"key", CsBuildHasher.hash_one(b"key".as_slice())),
            Some(CsId(1))
        );
        assert_eq!(table.hash.len(), 1);
    }

    #[test]
    fn high_font_identifiers_never_alias_interned_names() {
        let mut eqtb = Eqtb::new();
        let user = eqtb.id_lookup(b"user.control.sequence");
        let user_meaning = Meaning::new(cmd::CALL, Payload::Macro(TokenList::default()));
        eqtb.assign_meaning(user, user_meaning.clone(), true);

        let mut high_slots = Vec::new();
        for f in 0..300u32 {
            let font = FontId(f);
            let cs = eqtb.font_identifier_cs(font);
            eqtb.define_font_identifier(font, &format!("name{f}"));
            // Reinstalling a font with a new user identifier must not move
            // its frozen identifier token.
            eqtb.define_font_identifier(font, &format!("again{f}"));
            assert_eq!(eqtb.font_identifier_cs(font), cs);
            if f < FONT_ID_SLOTS as u32 {
                assert_eq!(cs.0 as usize, FONT_ID_BASE + f as usize);
            } else {
                assert!(!eqtb.cs.is_interned(cs));
                assert_eq!(eqtb.meaning(cs).cmd, cmd::SET_FONT);
                assert_eq!(eqtb.meaning(cs).payload.font(), Some(font));
                high_slots.push((f, cs));
            }
        }

        // Loading high-numbered fonts must leave earlier control sequences
        // byte-identical (§220's font identifiers follow the name region).
        assert_eq!(eqtb.meaning(user).cmd, user_meaning.cmd);
        assert_eq!(eqtb.meaning(user).payload, user_meaning.payload);

        // The format dump does not serialize the mapping; it is recovered
        // from the unnamed-by-hash SET_FONT slots in the cs table.
        eqtb.rebuild_font_id_cs();
        for (f, cs) in high_slots {
            assert_eq!(eqtb.font_identifier_cs(FontId(f)), cs);
        }
    }

    #[test]
    fn cs_table_structural_sharing_isolates_branch_mutations_and_preserves_format_bytes() {
        let mut eqtb = Eqtb::new();
        // Ordinary path stays unshared.
        assert!(eqtb.cs.shared_base_ptr().is_none());

        let base_alpha = eqtb.id_lookup(b"baseAlpha");
        let base_beta = eqtb.id_lookup(b"baseBeta");
        eqtb.define_font_identifier(FontId(3), "cmr10");
        let base_high_font_cs = eqtb.font_identifier_cs(FontId(260));
        eqtb.define_font_identifier(FontId(260), "highBase");

        // Unshared reference clone to verify exact format-byte equivalence.
        let mut unshared_ref = eqtb.clone();
        assert!(unshared_ref.cs.shared_base_ptr().is_none());

        // Freeze snapshot table into a shared immutable base.
        eqtb.cs.freeze_shared();
        let base_ptr = eqtb.cs.shared_base_ptr().expect("frozen shared base");
        assert_eq!(eqtb.cs.local_entry_counts(), (0, 0, 0));

        // Two sibling branches share the exact Arc base pointer.
        let mut branch_a = eqtb.clone();
        let mut branch_b = eqtb.clone();
        assert_eq!(branch_a.cs.shared_base_ptr(), Some(base_ptr));
        assert_eq!(branch_b.cs.shared_base_ptr(), Some(base_ptr));
        assert_eq!(branch_a.cs.local_entry_counts(), (0, 0, 0));

        // Looking up existing base names must not allocate local entries.
        assert_eq!(branch_a.id_lookup(b"baseAlpha"), base_alpha);
        assert_eq!(branch_a.lookup(b"baseBeta"), Some(base_beta));
        assert_eq!(branch_a.cs.local_entry_counts(), (0, 0, 0));

        // Mutate branch A: new csnames, low-font override, new low-font,
        // existing high-font override, and new high-font allocation.
        let a_only = branch_a.id_lookup(b"branchAOnly");
        let a_second = branch_a.id_lookup(b"branchASecond");
        branch_a.define_font_identifier(FontId(3), "cmbx10A");
        branch_a.define_font_identifier(FontId(42), "cmti10A");
        branch_a.define_font_identifier(FontId(260), "highBaseA");
        let a_new_high = branch_a.font_identifier_cs(FontId(300));
        branch_a.define_font_identifier(FontId(300), "highNewA");

        // Mutate branch B independently at overlapping slot indices.
        let b_only = branch_b.id_lookup(b"branchBOnly");
        assert_eq!(
            b_only, a_only,
            "each branch allocates independently from base_len"
        );
        branch_b.define_font_identifier(FontId(3), "cmsl10B");
        branch_b.define_font_identifier(FontId(42), "cmtt10B");
        branch_b.define_font_identifier(FontId(260), "highBaseB");
        let b_new_high = branch_b.font_identifier_cs(FontId(305));
        branch_b.define_font_identifier(FontId(305), "highNewB");

        // Frozen snapshot remains completely untouched.
        assert_eq!(eqtb.cs.shared_base_ptr(), Some(base_ptr));
        assert_eq!(eqtb.cs.local_entry_counts(), (0, 0, 0));
        assert_eq!(eqtb.lookup(b"branchAOnly"), None);
        assert_eq!(eqtb.lookup(b"branchBOnly"), None);
        assert_eq!(
            eqtb.name(CsId((FONT_ID_BASE + 3) as u32)),
            Some(&b"cmr10"[..])
        );
        assert_eq!(eqtb.name(CsId((FONT_ID_BASE + 42) as u32)), None);
        assert_eq!(eqtb.name(base_high_font_cs), Some(&b"highBase"[..]));
        assert_eq!(eqtb.name(a_only), None);

        // Branch A and Branch B are strictly isolated from one another.
        assert_eq!(branch_a.lookup(b"branchAOnly"), Some(a_only));
        assert_eq!(branch_a.lookup(b"branchBOnly"), None);
        assert_eq!(branch_a.name(a_only), Some(&b"branchAOnly"[..]));
        assert_eq!(branch_a.name(a_second), Some(&b"branchASecond"[..]));
        assert_eq!(
            branch_a.name(CsId((FONT_ID_BASE + 3) as u32)),
            Some(&b"cmbx10A"[..])
        );
        assert_eq!(
            branch_a.name(CsId((FONT_ID_BASE + 42) as u32)),
            Some(&b"cmti10A"[..])
        );
        assert_eq!(branch_a.name(base_high_font_cs), Some(&b"highBaseA"[..]));
        assert_eq!(branch_a.name(a_new_high), Some(&b"highNewA"[..]));
        assert!(!branch_a.cs.is_interned(a_new_high));
        assert!(branch_a.cs.is_interned(base_alpha));
        assert!(branch_a.cs.is_interned(a_only));

        assert_eq!(branch_b.lookup(b"branchBOnly"), Some(b_only));
        assert_eq!(branch_b.lookup(b"branchAOnly"), None);
        assert_eq!(branch_b.name(b_only), Some(&b"branchBOnly"[..]));
        assert_eq!(
            branch_b.name(CsId((FONT_ID_BASE + 3) as u32)),
            Some(&b"cmsl10B"[..])
        );
        assert_eq!(
            branch_b.name(CsId((FONT_ID_BASE + 42) as u32)),
            Some(&b"cmtt10B"[..])
        );
        assert_eq!(branch_b.name(base_high_font_cs), Some(&b"highBaseB"[..]));
        assert_eq!(branch_b.name(b_new_high), Some(&b"highNewB"[..]));

        // `rebuild_font_id_cs` recovers both base and branch-local high fonts.
        branch_a.rebuild_font_id_cs();
        assert_eq!(branch_a.font_identifier_cs(FontId(260)), base_high_font_cs);
        assert_eq!(branch_a.font_identifier_cs(FontId(300)), a_new_high);

        // Apply the exact same mutations to `unshared_ref` and verify
        // byte-for-byte identical serialized `FormatEqtb`.
        assert_eq!(unshared_ref.id_lookup(b"branchAOnly"), a_only);
        assert_eq!(unshared_ref.id_lookup(b"branchASecond"), a_second);
        unshared_ref.define_font_identifier(FontId(3), "cmbx10A");
        unshared_ref.define_font_identifier(FontId(42), "cmti10A");
        unshared_ref.define_font_identifier(FontId(260), "highBaseA");
        assert_eq!(unshared_ref.font_identifier_cs(FontId(300)), a_new_high);
        unshared_ref.define_font_identifier(FontId(300), "highNewA");

        let mut cap_shared = TokenCapture::new();
        let fmt_shared = branch_a.clone().capture_format(&mut cap_shared);
        let bytes_shared = bincode::serialize(&fmt_shared).expect("serialize shared");

        let mut cap_ref = TokenCapture::new();
        let fmt_ref = unshared_ref.clone().capture_format(&mut cap_ref);
        let bytes_ref = bincode::serialize(&fmt_ref).expect("serialize ref");
        assert_eq!(
            bytes_shared, bytes_ref,
            "shared CsTable must serialize byte-identically to unshared CsTable"
        );

        // Multi-generation freeze: small delta keeps existing Arc base;
        // large delta (> FREEZE_FLATTEN_THRESHOLD) flattens into a fresh Arc base
        // while still producing byte-identical format output.
        let mut small_gen = branch_a.clone();
        small_gen.cs.freeze_shared();
        assert_eq!(small_gen.cs.shared_base_ptr(), Some(base_ptr));

        let mut big_gen = branch_a.clone();
        let mut big_ref = unshared_ref.clone();
        for i in 0..=FREEZE_FLATTEN_THRESHOLD {
            let name = format!("genCs{i}");
            let cs_s = big_gen.id_lookup(name.as_bytes());
            let cs_r = big_ref.id_lookup(name.as_bytes());
            assert_eq!(cs_s, cs_r);
        }
        big_gen.cs.freeze_shared();
        let flattened_ptr = big_gen.cs.shared_base_ptr().expect("flattened base");
        assert_ne!(
            flattened_ptr, base_ptr,
            "large delta must flatten into fresh base"
        );
        assert_eq!(big_gen.cs.local_entry_counts(), (0, 0, 0));
        assert_eq!(
            big_gen.name(CsId((FONT_ID_BASE + 3) as u32)),
            Some(&b"cmbx10A"[..])
        );

        assert!(
            big_gen.cs.is_packed_base(),
            "flattened CsTable base must stay compact PackedCsTable"
        );
        let mut cap_flat = TokenCapture::new();
        let bytes_flat =
            bincode::serialize(&big_gen.capture_format(&mut cap_flat)).expect("serialize flat");
        let mut cap_big_ref = TokenCapture::new();
        let bytes_big_ref = bincode::serialize(&big_ref.capture_format(&mut cap_big_ref))
            .expect("serialize big_ref");
        assert_eq!(bytes_flat, bytes_big_ref);
    }

    #[test]
    fn cs_table_freeze_shared_packs_base_and_preserves_overridden_hashed_slot() {
        let mut eqtb = Eqtb::new();
        let cs_alpha = eqtb.id_lookup(b"alphaName");
        let cs_beta = eqtb.id_lookup(b"betaName");
        eqtb.define_font_identifier(FontId(5), "cmr10");

        // Build an OwnedCsTable-backed reference to verify packed freezing
        // preserves exact OwnedCsTable semantics even when an already-hashed
        // slot has its printable name overridden via `set_name`.
        let mut owned_ref = eqtb.clone();
        owned_ref.cs.base = Some(Arc::new(CsBase::Owned(owned_ref.cs.take_owned_table())));

        eqtb.cs.freeze_shared();
        assert!(eqtb.cs.is_packed_base());
        assert_eq!(eqtb.cs.local_entry_counts(), (0, 0, 0));

        // Override the printable name of an already-hashed slot (`alphaName`)
        // and exceed FREEZE_FLATTEN_THRESHOLD so a second freeze re-packs the
        // existing PackedCsTable and must preserve the original lookup key via
        // `extra` while returning the overridden printable name.
        eqtb.cs.set_name(cs_alpha.0 as usize, b"alphaPrintable");
        owned_ref.cs.set_name(cs_alpha.0 as usize, b"alphaPrintable");
        for i in 0..=FREEZE_FLATTEN_THRESHOLD {
            let name = format!("packExtraCs{i}");
            assert_eq!(
                eqtb.id_lookup(name.as_bytes()),
                owned_ref.id_lookup(name.as_bytes())
            );
        }

        eqtb.cs.freeze_shared();
        assert!(eqtb.cs.is_packed_base());
        assert_eq!(eqtb.cs.local_entry_counts(), (0, 0, 0));
        assert_eq!(eqtb.lookup(b"alphaName"), Some(cs_alpha));
        assert_eq!(eqtb.lookup(b"alphaPrintable"), None);
        assert_eq!(eqtb.name(cs_alpha), Some(&b"alphaPrintable"[..]));
        assert_eq!(eqtb.lookup(b"betaName"), Some(cs_beta));
        assert_eq!(
            eqtb.name(CsId((FONT_ID_BASE + 5) as u32)),
            Some(&b"cmr10"[..])
        );

        let mut cap_packed = TokenCapture::new();
        let bytes_packed =
            bincode::serialize(&eqtb.capture_format(&mut cap_packed)).expect("serialize packed");
        let mut cap_owned = TokenCapture::new();
        let bytes_owned = bincode::serialize(&owned_ref.capture_format(&mut cap_owned))
            .expect("serialize owned_ref");
        assert_eq!(
            bytes_packed, bytes_owned,
            "packed CsBase with overridden hashed slot must match OwnedCsTable FormatEqtb wire bytes"
        );
    }

    #[test]
    fn cs_table_packed_refreeze_bounds_storage_under_repeated_changing_overwrites() {
        let mut eqtb = Eqtb::new();
        let hashed_cs = eqtb.id_lookup(b"hashedStableKey");
        let empty_slot = eqtb.cs.alloc_slot(b"");
        let long_slot = eqtb.cs.alloc_slot(&vec![b'L'; 16_384]);

        let slot_count = FREEZE_FLATTEN_THRESHOLD + 1;
        let mut font_slots = Vec::with_capacity(slot_count);
        for i in 0..slot_count {
            let mut initial = vec![b'a'; 4096];
            initial[0..4].copy_from_slice(&(i as u32).to_le_bytes());
            font_slots.push(eqtb.cs.alloc_slot(&initial));
        }

        // OwnedCsTable reference to verify exact lookup/name/format parity.
        let mut owned_ref = eqtb.clone();
        owned_ref.cs.base = Some(Arc::new(CsBase::Owned(owned_ref.cs.take_owned_table())));

        eqtb.cs.freeze_shared();
        assert!(eqtb.cs.is_packed_base());
        let round0_sibling = eqtb.clone();
        let round0_ptr = round0_sibling.cs.shared_base_ptr().expect("round0 base");
        let round0_sample = round0_sibling
            .name(font_slots[slot_count - 1])
            .expect("round0 name")
            .to_vec();

        let reachable_bytes = |cs: &CsTable| -> usize {
            let base = cs.base.as_deref().expect("frozen base");
            let CsBase::Packed(table) = base else {
                panic!("expected packed base");
            };
            let name_bytes: usize = table
                .names
                .iter()
                .filter(|span| span.is_some())
                .map(|span| span.len as usize)
                .sum();
            let extra_bytes: usize = table
                .extra
                .iter()
                .map(|(span, _)| span.len as usize)
                .sum();
            name_bytes + extra_bytes
        };

        let mut expected_bytes = reachable_bytes(&eqtb.cs);
        let (len0, cap0, slots0, extra0) = eqtb.cs.packed_storage_stats().expect("packed stats");
        assert_eq!(len0, expected_bytes);
        assert_eq!(cap0, expected_bytes);
        assert_eq!(extra0, 0);

        // 25 generations of 513 changing 4096-byte overwrites + changing
        // empty/long/hashed-slot overrides: backing len and capacity must stay
        // strictly bounded to live reachable bytes with zero dead spans.
        for round in 1..=25u8 {
            let fill = b'A' + (round % 26);
            for (i, &slot) in font_slots.iter().enumerate() {
                let mut payload = vec![fill; 4096];
                payload[0..4].copy_from_slice(&(i as u32).to_le_bytes());
                payload[4] = round;
                eqtb.cs.set_name(slot.0 as usize, &payload);
                owned_ref.cs.set_name(slot.0 as usize, &payload);
            }
            // Alternate empty_slot between "" and a 128-byte string, and shrink
            // long_slot on odd rounds to verify capacity shrinks back down too.
            let empty_val: Vec<u8> = if round % 2 == 0 {
                Vec::new()
            } else {
                vec![b'e'; 128]
            };
            let long_val: Vec<u8> = if round % 2 == 0 {
                vec![b'Z'; 16_384]
            } else {
                vec![b's'; 32]
            };
            eqtb.cs.set_name(empty_slot.0 as usize, &empty_val);
            owned_ref.cs.set_name(empty_slot.0 as usize, &empty_val);
            eqtb.cs.set_name(long_slot.0 as usize, &long_val);
            owned_ref.cs.set_name(long_slot.0 as usize, &long_val);

            // Override a hashed slot's printable name with a changing 512-byte
            // value (creating 1 `extra` entry for `hashedStableKey`).
            let hashed_override = vec![b'h' ^ (round & 7); 512];
            eqtb.cs.set_name(hashed_cs.0 as usize, &hashed_override);
            owned_ref.cs.set_name(hashed_cs.0 as usize, &hashed_override);

            eqtb.cs.freeze_shared();
            let (len, cap, slots, extra) = eqtb.cs.packed_storage_stats().expect("packed stats");
            expected_bytes = reachable_bytes(&eqtb.cs);
            assert_eq!(slots, slots0);
            assert_eq!(extra, 1, "round {round}: exactly one extra hash key");
            assert_eq!(
                len, expected_bytes,
                "round {round}: dead spans retained in PackedCsTable::bytes"
            );
            assert_eq!(
                cap, expected_bytes,
                "round {round}: stale capacity retained in PackedCsTable::bytes"
            );
            assert_eq!(eqtb.lookup(b"hashedStableKey"), Some(hashed_cs));
            assert_eq!(eqtb.name(hashed_cs), Some(hashed_override.as_slice()));
            assert_eq!(eqtb.name(empty_slot), Some(empty_val.as_slice()));
            assert_eq!(eqtb.name(long_slot), Some(long_val.as_slice()));
        }

        // Revert the hashed slot's printable name back to its original lookup
        // key and trigger one more refreeze: `extra` must drop back to 0 and
        // the old 512-byte override must be reclaimed.
        eqtb.cs.set_name(hashed_cs.0 as usize, b"hashedStableKey");
        owned_ref
            .cs
            .set_name(hashed_cs.0 as usize, b"hashedStableKey");
        for (i, &slot) in font_slots.iter().enumerate() {
            let mut payload = vec![b'R'; 4096];
            payload[0..4].copy_from_slice(&(i as u32).to_le_bytes());
            eqtb.cs.set_name(slot.0 as usize, &payload);
            owned_ref.cs.set_name(slot.0 as usize, &payload);
        }
        eqtb.cs.freeze_shared();
        let (len, cap, slots, extra) = eqtb.cs.packed_storage_stats().expect("packed stats");
        let final_reachable = reachable_bytes(&eqtb.cs);
        assert_eq!(slots, slots0);
        assert_eq!(extra, 0, "reverted hashed slot must drop extra entry");
        assert_eq!(len, final_reachable);
        assert_eq!(cap, final_reachable);
        assert_eq!(eqtb.lookup(b"hashedStableKey"), Some(hashed_cs));
        assert_eq!(eqtb.name(hashed_cs), Some(&b"hashedStableKey"[..]));

        // Sibling snapshot from round 0 remained completely isolated.
        assert_eq!(round0_sibling.cs.shared_base_ptr(), Some(round0_ptr));
        assert_ne!(eqtb.cs.shared_base_ptr(), Some(round0_ptr));
        assert_eq!(
            round0_sibling.name(font_slots[slot_count - 1]),
            Some(round0_sample.as_slice())
        );
        assert_eq!(round0_sibling.name(empty_slot), Some(&b""[..]));
        assert_eq!(round0_sibling.name(hashed_cs), Some(&b"hashedStableKey"[..]));

        // Exact FormatEqtb wire parity with OwnedCsTable reference.
        let mut cap_packed = TokenCapture::new();
        let bytes_packed =
            bincode::serialize(&eqtb.capture_format(&mut cap_packed)).expect("serialize packed");
        let mut cap_owned = TokenCapture::new();
        let bytes_owned = bincode::serialize(&owned_ref.capture_format(&mut cap_owned))
            .expect("serialize owned");
        assert_eq!(bytes_packed, bytes_owned);
    }

    #[test]
    fn cs_table_packed_refreeze_bounds_storage_under_repeated_identical_overwrites() {
        let fixed_name = vec![b'n'; 4096];
        let slot_count = FREEZE_FLATTEN_THRESHOLD + 1;
        let mut cs = CsTable {
            base: None,
            names: vec![Some(fixed_name.clone()); slot_count],
            overrides: Vec::new(),
            hash: hashbrown::HashTable::new(),
        };
        cs.freeze_shared();
        let base_ptr = cs.shared_base_ptr().expect("initial packed base");
        let expected_bytes = slot_count * fixed_name.len();
        assert_eq!(
            cs.packed_storage_stats(),
            Some((expected_bytes, expected_bytes, slot_count, 0))
        );

        for round in 0..25 {
            for index in 0..slot_count {
                cs.set_name(index, &fixed_name);
            }
            assert_eq!(
                cs.local_entry_counts(),
                (0, 0, 0),
                "round {round}: identical writes must not record redundant overrides"
            );
            cs.freeze_shared();
            assert_eq!(cs.shared_base_ptr(), Some(base_ptr));
            assert_eq!(
                cs.packed_storage_stats(),
                Some((expected_bytes, expected_bytes, slot_count, 0))
            );
            assert_eq!(
                cs.name(CsId((slot_count - 1) as u32)),
                Some(fixed_name.as_slice())
            );
        }
    }

    #[test]
    fn fast_meaning_table_and_cs_hasher_stay_synced_across_mutations_and_format_roundtrip() {
        let mut eqtb = Eqtb::new();
        let assert_synced = |eqtb: &Eqtb| {
            assert_eq!(eqtb.fast.len(), eqtb.meanings.len());
            for (i, m) in eqtb.meanings.iter().enumerate() {
                assert_eq!(
                    eqtb.fast[i],
                    FastMeaning::from_meaning(m),
                    "fast[{i}] diverged from meanings[{i}]"
                );
                assert_eq!(eqtb.eq_type(i), m.cmd);
                assert_eq!(eqtb.equiv(i), m.payload.as_value());
            }
        };

        // Exercise every byte-length tail path in CsHasher (0, 1, 2..19, 32).
        let mut ids = Vec::new();
        for len in 0..=20usize {
            let name: Vec<u8> = (0..len).map(|i| b'a' + (i % 26) as u8).collect();
            let cs = eqtb.id_lookup(&name);
            assert_eq!(eqtb.lookup(&name), Some(cs));
            ids.push((name, cs));
        }
        let long_name = b"abcdefghijklmnopqrstuvwxyz012345";
        let long_cs = eqtb.id_lookup(long_name);
        assert_eq!(eqtb.lookup(long_name), Some(long_cs));
        assert_synced(&eqtb);

        // Diverse payloads through local assign, global assign, and group restore.
        let payloads = [
            (cmd::CHAR_GIVEN, Payload::Char(0x41)),
            (cmd::ASSIGN_INT, Payload::IntParam(12)),
            (cmd::ASSIGN_DIMEN, Payload::DimenReg(7)),
            (cmd::CALL, Payload::Macro(TokenList::default())),
            (
                cmd::LONG_CALL,
                Payload::ProtectedMacro(TokenList::default()),
            ),
            (cmd::DEF_CODE, Payload::Code(CodeKind::Math)),
            (cmd::DEF_FAMILY, Payload::MathFont(FontSub::Script)),
            (cmd::REGISTER, Payload::Register(RegKind::Glue)),
            (cmd::SET_FONT, Payload::Font(FontId(42))),
            (cmd::RELAX, Payload::Int(256)),
        ];

        eqtb.cur_level = Level(2);
        for (idx, (c, p)) in payloads.iter().enumerate() {
            let cs = ids[idx + 2].1;
            eqtb.assign_meaning(cs, Meaning::new(*c, p.clone()), false);
        }
        assert_synced(&eqtb);

        // Format capture + restore rebuilds `fast` identically and preserves all lookups.
        let mut capture = TokenCapture::new();
        let captured = eqtb.clone().capture_format(&mut capture);
        let bytes = bincode::serialize(&captured).expect("serialize FormatEqtb");
        let decoded: FormatEqtb = bincode::deserialize(&bytes).expect("deserialize FormatEqtb");
        let resolver = TokenResolver::new(capture.into_table());
        let restored = Eqtb::restore_format(decoded, &resolver).expect("restore FormatEqtb");
        assert_synced(&restored);
        for (name, cs) in &ids {
            assert_eq!(restored.lookup(name), Some(*cs));
        }
        assert_eq!(restored.lookup(long_name), Some(long_cs));

        // Restore all saved local meanings and verify `fast` reverts too.
        while let Some(entry) = eqtb.save_stack.pop() {
            if let SaveEntry::Restore { loc, old, level } = entry {
                eqtb.restore_location(loc, old, level);
            }
        }
        eqtb.cur_level = Level::ONE;
        assert_synced(&eqtb);
        for idx in 0..payloads.len() {
            let cs = ids[idx + 2].1;
            assert_eq!(eqtb.cmd(cs), cmd::UNDEFINED_CS);
            assert_eq!(eqtb.value(cs), 0);
        }
    }
}
