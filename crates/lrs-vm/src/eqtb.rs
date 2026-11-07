//! The table of equivalents (`tex.web` §220-255) and the save stack (§268-284).
//!
//! The layout mirrors TeX's regions exactly, so that indices used in tokens,
//! `\let`, `\countdef` and the various `*_base` tables have the same meaning
//! as in the WEB program.  All state is plain data.

use crate::cmd;
use crate::token::Token;

pub const ACTIVE_BASE: usize = 1;
pub const SINGLE_BASE: usize = ACTIVE_BASE + 256;
pub const NULL_CS: usize = SINGLE_BASE + 256;
pub const HASH_BASE: usize = NULL_CS + 1;
pub const HASH_SIZE: usize = 10007;
pub const FROZEN_CONTROL_SEQUENCE: usize = HASH_BASE + HASH_SIZE;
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
pub const FROZEN_NULL_FONT: usize = FROZEN_CONTROL_SEQUENCE + 10;
pub const FONT_BASE: usize = 0;
pub const FONT_ID_BASE: usize = FROZEN_NULL_FONT - FONT_BASE;
pub const UNDEFINED_CONTROL_SEQUENCE: usize = FROZEN_NULL_FONT + 257;
pub const GLUE_BASE: usize = UNDEFINED_CONTROL_SEQUENCE + 1;
pub const GLUE_PARS: usize = 18;
pub const SKIP_BASE: usize = GLUE_BASE + GLUE_PARS;
pub const MU_SKIP_BASE: usize = SKIP_BASE + 256;
pub const LOCAL_BASE: usize = MU_SKIP_BASE + 256;
pub const PAR_SHAPE_LOC: usize = LOCAL_BASE;
pub const OUTPUT_ROUTINE_LOC: usize = LOCAL_BASE + 1;
pub const EVERY_PAR_LOC: usize = LOCAL_BASE + 2;
pub const EVERY_MATH_LOC: usize = LOCAL_BASE + 3;
pub const EVERY_DISPLAY_LOC: usize = LOCAL_BASE + 4;
pub const EVERY_HBOX_LOC: usize = LOCAL_BASE + 5;
pub const EVERY_VBOX_LOC: usize = LOCAL_BASE + 6;
pub const EVERY_JOB_LOC: usize = LOCAL_BASE + 7;
pub const EVERY_CR_LOC: usize = LOCAL_BASE + 8;
pub const ERR_HELP_LOC: usize = LOCAL_BASE + 9;
pub const TOKS_BASE: usize = LOCAL_BASE + 10;
pub const BOX_BASE: usize = TOKS_BASE + 256;
pub const CUR_FONT_LOC: usize = BOX_BASE + 256;
pub const MATH_FONT_BASE: usize = CUR_FONT_LOC + 1;
pub const CAT_CODE_BASE: usize = MATH_FONT_BASE + 48;
pub const LC_CODE_BASE: usize = CAT_CODE_BASE + 256;
pub const UC_CODE_BASE: usize = LC_CODE_BASE + 256;
pub const SF_CODE_BASE: usize = UC_CODE_BASE + 256;
pub const MATH_CODE_BASE: usize = SF_CODE_BASE + 256;
pub const INT_BASE: usize = MATH_CODE_BASE + 256;
pub const INT_PARS: usize = 59;
pub const COUNT_BASE: usize = INT_BASE + INT_PARS;
pub const DEL_CODE_BASE: usize = COUNT_BASE + 256;
pub const DIMEN_BASE: usize = DEL_CODE_BASE + 256;
pub const DIMEN_PARS: usize = 21;
pub const SCALED_BASE: usize = DIMEN_BASE + DIMEN_PARS;
pub const EQTB_SIZE: usize = SCALED_BASE + 255;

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
// e-TeX extensions (§e-TeX 3.4); trailing additions to the integer region.
pub const TRACING_GROUPS_CODE: usize = 55;
pub const TRACING_IFS_CODE: usize = 56;
pub const TRACING_NESTING_CODE: usize = 57;
pub const TRACING_ASSIGNS_CODE: usize = 58;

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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EqEntry {
    pub level: u8,
    pub ty: u16,
    pub equiv: i32,
}

pub const UNDEFINED_ENTRY: EqEntry = EqEntry {
    level: 0,
    ty: cmd::UNDEFINED_CS,
    equiv: 0,
};

/// One item on the save stack (§268).
#[derive(Clone, Debug)]
pub enum SaveEntry {
    /// Restore an eqtb entry; `old == None` means "restore zero"
    /// (`restore_zero`).
    RestoreEq {
        index: usize,
        level: u8,
        old: Option<EqEntry>,
    },
    /// Restore a fullword eqtb entry.
    RestoreWord {
        index: usize,
        level: u8,
        old: i32,
    },
    /// A token saved by `\aftergroup`.
    InsertToken(Token),
    /// Bottom marker for a group, holding the previous group state.
    LevelBoundary {
        group: u8,
        boundary: usize,
        line: i32,
    },
}

pub struct Eqtb {
    pub entries: Vec<EqEntry>,
    /// Fullword region (`int_base..eqtb_size`); slots below `int_base` unused.
    pub words: Vec<i32>,
    /// `xeq_level` for the fullword region.
    pub xlevels: Vec<u8>,
    pub save_stack: Vec<SaveEntry>,
    pub cur_level: u16,
    pub cur_group: u8,
    pub cur_boundary: usize,
}

impl Eqtb {
    pub fn new() -> Eqtb {
        let mut eqtb = Eqtb {
            entries: vec![UNDEFINED_ENTRY; EQTB_SIZE + 1],
            words: vec![0; EQTB_SIZE + 1],
            xlevels: vec![1; EQTB_SIZE + 1],
            save_stack: Vec::new(),
            cur_level: 1,
            cur_group: cmd::BOTTOM_LEVEL,
            cur_boundary: 0,
        };

        // §220: region 1 and 2 start out undefined.
        eqtb.entries[UNDEFINED_CONTROL_SEQUENCE] = UNDEFINED_ENTRY;
        for k in ACTIVE_BASE..UNDEFINED_CONTROL_SEQUENCE {
            eqtb.entries[k] = UNDEFINED_ENTRY;
        }

        // §222: glue parameters and registers start as zero glue.
        for k in GLUE_BASE..LOCAL_BASE {
            eqtb.entries[k] = EqEntry {
                level: 1,
                ty: cmd::GLUE_REF,
                equiv: 0,
            };
        }

        // §224: local quantities.
        for k in PAR_SHAPE_LOC..=TOKS_BASE + 255 {
            eqtb.entries[k] = UNDEFINED_ENTRY;
        }
        for k in BOX_BASE..=BOX_BASE + 255 {
            eqtb.entries[k] = EqEntry {
                level: 1,
                ty: cmd::BOX_REF,
                equiv: 0,
            };
        }
        eqtb.entries[CUR_FONT_LOC] = EqEntry {
            level: 1,
            ty: cmd::DATA,
            equiv: FONT_BASE as i32,
        };
        for k in MATH_FONT_BASE..=MATH_FONT_BASE + 47 {
            eqtb.entries[k] = eqtb.entries[CUR_FONT_LOC];
        }
        for k in CAT_CODE_BASE..INT_BASE {
            eqtb.entries[k] = EqEntry {
                level: 1,
                ty: cmd::DATA,
                equiv: 0,
            };
        }
        // §224: conventional ASCII initialization.
        for k in 0..256usize {
            eqtb.entries[CAT_CODE_BASE + k].equiv = cmd::OTHER_CHAR as i32;
            eqtb.entries[MATH_CODE_BASE + k].equiv = k as i32;
            eqtb.entries[SF_CODE_BASE + k].equiv = 1000;
        }
        eqtb.entries[CAT_CODE_BASE + 13].equiv = cmd::CAR_RET as i32;
        eqtb.entries[CAT_CODE_BASE + 32].equiv = cmd::SPACER as i32;
        eqtb.entries[CAT_CODE_BASE + b'\\' as usize].equiv = cmd::ESCAPE as i32;
        eqtb.entries[CAT_CODE_BASE + b'%' as usize].equiv = cmd::COMMENT as i32;
        eqtb.entries[CAT_CODE_BASE + 127].equiv = cmd::INVALID_CHAR as i32;
        eqtb.entries[CAT_CODE_BASE].equiv = cmd::IGNORE as i32;
        for k in b'0' as usize..=b'9' as usize {
            eqtb.entries[MATH_CODE_BASE + k].equiv = (k + 0x7000) as i32;
        }
        for k in b'A' as usize..=b'Z' as usize {
            eqtb.entries[CAT_CODE_BASE + k].equiv = cmd::LETTER as i32;
            eqtb.entries[CAT_CODE_BASE + (k + 32)].equiv = cmd::LETTER as i32;
            eqtb.entries[MATH_CODE_BASE + k].equiv = (k + 0x7100) as i32;
            eqtb.entries[MATH_CODE_BASE + (k + 32)].equiv = (k + 32 + 0x7100) as i32;
            eqtb.entries[LC_CODE_BASE + k].equiv = (k + 32) as i32;
            eqtb.entries[LC_CODE_BASE + (k + 32)].equiv = (k + 32) as i32;
            eqtb.entries[UC_CODE_BASE + k].equiv = k as i32;
            eqtb.entries[UC_CODE_BASE + (k + 32)].equiv = k as i32;
            eqtb.entries[SF_CODE_BASE + k].equiv = 999;
            eqtb.entries[SF_CODE_BASE + (k + 32)].equiv = 999;
        }

        // §230: integer parameters.
        for k in INT_BASE..DEL_CODE_BASE {
            eqtb.words[k] = 0;
            eqtb.xlevels[k] = 1;
        }
        eqtb.words[INT_BASE + MAG_CODE] = 1000;
        eqtb.words[INT_BASE + TOLERANCE_CODE] = 10000;
        eqtb.words[INT_BASE + HANG_AFTER_CODE] = 1;
        eqtb.words[INT_BASE + MAX_DEAD_CYCLES_CODE] = 25;
        eqtb.words[INT_BASE + ESCAPE_CHAR_CODE] = b'\\' as i32;
        eqtb.words[INT_BASE + END_LINE_CHAR_CODE] = 13;
        eqtb.words[INT_BASE + NEW_LINE_CHAR_CODE] = -1;
        for k in 0..256usize {
            eqtb.words[DEL_CODE_BASE + k] = -1;
        }
        eqtb.words[DEL_CODE_BASE + b'.' as usize] = 0;

        // §230: dimension parameters start at zero.
        for k in DIMEN_BASE..=SCALED_BASE + 255 {
            eqtb.words[k] = 0;
            eqtb.xlevels[k] = 1;
        }

        eqtb
    }

    #[inline]
    pub fn eq_level(&self, p: usize) -> u8 {
        self.entries[p].level
    }
    #[inline]
    pub fn eq_type(&self, p: usize) -> u16 {
        self.entries[p].ty
    }
    #[inline]
    pub fn equiv(&self, p: usize) -> i32 {
        self.entries[p].equiv
    }
    #[inline]
    pub fn word(&self, p: usize) -> i32 {
        self.words[p]
    }
    #[inline]
    pub fn cat_code(&self, c: u8) -> u16 {
        self.entries[CAT_CODE_BASE + c as usize].equiv as u16
    }
    #[inline]
    pub fn set_cat_code(&mut self, c: u8, code: u16) {
        self.entries[CAT_CODE_BASE + c as usize].equiv = code as i32;
    }
    #[inline]
    pub fn lc_code(&self, c: u8) -> i32 {
        self.entries[LC_CODE_BASE + c as usize].equiv
    }
    #[inline]
    pub fn uc_code(&self, c: u8) -> i32 {
        self.entries[UC_CODE_BASE + c as usize].equiv
    }
    #[inline]
    pub fn sf_code(&self, c: u8) -> i32 {
        self.entries[SF_CODE_BASE + c as usize].equiv
    }

    pub fn int_par(&self, code: usize) -> i32 {
        self.words[INT_BASE + code]
    }
    pub fn set_int_par(&mut self, code: usize, v: i32) {
        self.words[INT_BASE + code] = v;
    }
    pub fn dimen_par(&self, code: usize) -> i32 {
        self.words[DIMEN_BASE + code]
    }

    pub fn begin_group(&mut self, group: u8, line: i32) {
        self.save_stack.push(SaveEntry::LevelBoundary {
            group: self.cur_group,
            boundary: self.cur_boundary,
            line,
        });
        self.cur_boundary = self.save_stack.len() - 1;
        self.cur_group = group;
        self.cur_level += 1;
    }
}
