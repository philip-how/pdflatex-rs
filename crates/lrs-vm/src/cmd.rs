//! Command codes.
//!
//! The numeric values follow `tex.web` §207-210 exactly.  Character command
//! codes are shared with catcodes; expandable commands are above
//! `MAX_COMMAND` so that `get_next` can never deliver them.

// §207: catcode commands.
pub const ESCAPE: u16 = 0;
pub const RELAX: u16 = 0;
pub const LEFT_BRACE: u16 = 1;
pub const RIGHT_BRACE: u16 = 2;
pub const MATH_SHIFT: u16 = 3;
pub const TAB_MARK: u16 = 4;
pub const CAR_RET: u16 = 5;
pub const OUT_PARAM: u16 = 5;
pub const MAC_PARAM: u16 = 6;
pub const SUP_MARK: u16 = 7;
pub const SUB_MARK: u16 = 8;
pub const IGNORE: u16 = 9;
pub const ENDV: u16 = 9;
pub const SPACER: u16 = 10;
pub const LETTER: u16 = 11;
pub const OTHER_CHAR: u16 = 12;
pub const ACTIVE_CHAR: u16 = 13;
pub const PAR_END: u16 = 13;
pub const MATCH: u16 = 13;
pub const COMMENT: u16 = 14;
pub const END_MATCH: u16 = 14;
pub const STOP: u16 = 14;
pub const INVALID_CHAR: u16 = 15;
pub const DELIM_NUM: u16 = 15;
pub const MAX_CHAR_CODE: u16 = 15;

// §768: command modifiers that identify \span, \cr and \crcr.
pub const SPAN_CODE: i32 = 256;
pub const CR_CODE: i32 = 257;
pub const CR_CR_CODE: i32 = 258;

// §208: ordinary commands.
pub const CHAR_NUM: u16 = 16;
pub const MATH_CHAR_NUM: u16 = 17;
pub const MARK: u16 = 18;
pub const XRAY: u16 = 19;
pub const MAKE_BOX: u16 = 20;
pub const HMOVE: u16 = 21;
pub const VMOVE: u16 = 22;
pub const UN_HBOX: u16 = 23;
pub const UN_VBOX: u16 = 24;
pub const REMOVE_ITEM: u16 = 25;
pub const HSKIP: u16 = 26;
pub const VSKIP: u16 = 27;
pub const MSKIP: u16 = 28;
pub const KERN: u16 = 29;
pub const MKERN: u16 = 30;
pub const LEADER_SHIP: u16 = 31;
pub const HALIGN: u16 = 32;
pub const VALIGN: u16 = 33;
pub const NO_ALIGN: u16 = 34;
pub const VRULE: u16 = 35;
pub const HRULE: u16 = 36;
pub const INSERT: u16 = 37;
pub const VADJUST: u16 = 38;
pub const IGNORE_SPACES: u16 = 39;
pub const AFTER_ASSIGNMENT: u16 = 40;
pub const AFTER_GROUP: u16 = 41;
pub const BREAK_PENALTY: u16 = 42;
pub const START_PAR: u16 = 43;
pub const ITAL_CORR: u16 = 44;
pub const ACCENT: u16 = 45;
pub const MATH_ACCENT: u16 = 46;
pub const DISCRETIONARY: u16 = 47;
pub const EQ_NO: u16 = 48;
pub const LEFT_RIGHT: u16 = 49;
pub const MATH_COMP: u16 = 50;
pub const LIMIT_SWITCH: u16 = 51;
pub const ABOVE: u16 = 52;
/// §1155: `\above`/`\over`/`\atop` and their `withdelims` variants
/// (`tex.web` §1155 `above_code`..`delimited_code`).
pub const ABOVE_CODE: i32 = 0;
pub const OVER_CODE: i32 = 1;
pub const ATOP_CODE: i32 = 2;
pub const DELIMITED_CODE: i32 = 3;
pub const MATH_STYLE: u16 = 53;
pub const MATH_CHOICE: u16 = 54;
pub const NON_SCRIPT: u16 = 55;
pub const VCENTER: u16 = 56;
pub const CASE_SHIFT: u16 = 57;
pub const MESSAGE: u16 = 58;
pub const EXTENSION: u16 = 59;
pub const IN_STREAM: u16 = 60;
pub const BEGIN_GROUP: u16 = 61;
pub const END_GROUP: u16 = 62;
pub const OMIT: u16 = 63;
pub const EX_SPACE: u16 = 64;
pub const NO_BOUNDARY: u16 = 65;
pub const RADICAL: u16 = 66;
pub const END_CS_NAME: u16 = 67;

// §209: internal quantities.
pub const MIN_INTERNAL: u16 = 68;
pub const CHAR_GIVEN: u16 = 68;
pub const MATH_GIVEN: u16 = 69;
pub const LAST_ITEM: u16 = 70;
pub const MAX_NON_PREFIXED_COMMAND: u16 = 70;
pub const TOKS_REGISTER: u16 = 71;
pub const ASSIGN_TOKS: u16 = 72;
pub const ASSIGN_INT: u16 = 73;
pub const ASSIGN_DIMEN: u16 = 74;
pub const ASSIGN_GLUE: u16 = 75;
pub const ASSIGN_MU_GLUE: u16 = 76;
pub const ASSIGN_FONT_DIMEN: u16 = 77;
pub const ASSIGN_FONT_INT: u16 = 78;
pub const SET_AUX: u16 = 79;
pub const SET_PREV_GRAF: u16 = 80;
pub const SET_PAGE_DIMEN: u16 = 81;
pub const SET_PAGE_INT: u16 = 82;
pub const SET_BOX_DIMEN: u16 = 83;
pub const SET_SHAPE: u16 = 84;
pub const DEF_CODE: u16 = 85;
pub const DEF_FAMILY: u16 = 86;
pub const SET_FONT: u16 = 87;
pub const DEF_FONT: u16 = 88;
pub const REGISTER: u16 = 89;
pub const MAX_INTERNAL: u16 = 89;
pub const ADVANCE: u16 = 90;
pub const MULTIPLY: u16 = 91;
pub const DIVIDE: u16 = 92;
pub const PREFIX: u16 = 93;
pub const LET: u16 = 94;
pub const SHORTHAND_DEF: u16 = 95;
pub const READ_TO_CS: u16 = 96;
pub const DEF: u16 = 97;
pub const SET_BOX: u16 = 98;
pub const HYPH_DATA: u16 = 99;
pub const SET_INTERACTION: u16 = 100;
pub const MAX_COMMAND: u16 = 100;

// §210: special commands.
pub const UNDEFINED_CS: u16 = 101;
pub const EXPAND_AFTER: u16 = 102;
pub const NO_EXPAND: u16 = 103;
pub const INPUT: u16 = 104;
pub const IF_TEST: u16 = 105;
pub const FI_OR_ELSE: u16 = 106;
pub const CS_NAME: u16 = 107;
pub const CONVERT: u16 = 108;
pub const THE: u16 = 109;
pub const TOP_BOT_MARK: u16 = 110;
pub const CALL: u16 = 111;
pub const LONG_CALL: u16 = 112;
pub const OUTER_CALL: u16 = 113;
pub const LONG_OUTER_CALL: u16 = 114;
pub const END_TEMPLATE: u16 = 115;
pub const DONT_EXPAND: u16 = 116;
pub const GLUE_REF: u16 = 117;
pub const SHAPE_REF: u16 = 118;
pub const BOX_REF: u16 = 119;
pub const DATA: u16 = 120;

// Group codes (§268).
pub const BOTTOM_LEVEL: u8 = 0;
pub const SIMPLE_GROUP: u8 = 1;
pub const HBOX_GROUP: u8 = 2;
pub const ADJUSTED_HBOX_GROUP: u8 = 3;
pub const VBOX_GROUP: u8 = 4;
pub const VTOP_GROUP: u8 = 5;
pub const ALIGN_GROUP: u8 = 6;
pub const NO_ALIGN_GROUP: u8 = 7;
pub const OUTPUT_GROUP: u8 = 8;
pub const MATH_GROUP: u8 = 9;
pub const DISC_GROUP: u8 = 10;
pub const INSERT_GROUP: u8 = 11;
pub const VCENTER_GROUP: u8 = 12;
pub const MATH_CHOICE_GROUP: u8 = 13;
pub const SEMI_SIMPLE_GROUP: u8 = 14;
pub const MATH_SHIFT_GROUP: u8 = 15;
pub const MATH_LEFT_GROUP: u8 = 16;
pub const MAX_GROUP_CODE: u8 = 16;

// Modes (§211).
pub const VMODE: i32 = 1;
pub const HMODE: i32 = VMODE + MAX_COMMAND as i32 + 1;
pub const MMODE: i32 = HMODE + MAX_COMMAND as i32 + 1;

// Interaction levels (§71).
pub const BATCH_MODE: u8 = 0;
pub const NONSTOP_MODE: u8 = 1;
pub const SCROLL_MODE: u8 = 2;
pub const ERROR_STOP_MODE: u8 = 3;

// History values (§71).
pub const SPOTLESS: u8 = 0;
pub const WARNING_ISSUED: u8 = 1;
pub const ERROR_MESSAGE_ISSUED: u8 = 2;
pub const FATAL_ERROR_STOP: u8 = 3;
