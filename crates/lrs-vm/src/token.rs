//! Packed tokens, laid out exactly like `tex.web` §220.
//!
//! A character token is `(cmd << 8) + chr` for `1 <= cmd <= 14`.  A control
//! sequence token is `CS_TOKEN_FLAG + p`, where `p` is its eqtb index.
//! Macro definitions additionally use the synthetic `MATCH`, `END_MATCH` and
//! `OUT_PARAM` token values.

pub type Cs = u32;
pub type TokenListId = u32;

pub const LEFT_BRACE_TOKEN: u32 = 256;
pub const LEFT_BRACE_LIMIT: u32 = 512;
pub const RIGHT_BRACE_TOKEN: u32 = 512;
pub const RIGHT_BRACE_LIMIT: u32 = 768;
pub const MATH_SHIFT_TOKEN: u32 = 768;
pub const TAB_TOKEN: u32 = 1024;
pub const OUT_PARAM_TOKEN: u32 = 1280;
pub const SPACE_TOKEN: u32 = 2592; // (10 << 8) + 32
pub const LETTER_TOKEN: u32 = 2816; // 11 << 8
pub const OTHER_TOKEN: u32 = 3072; // 12 << 8
pub const MATCH_TOKEN: u32 = 3328; // 13 << 8
pub const END_MATCH_TOKEN: u32 = 3584; // 14 << 8
pub const CS_TOKEN_FLAG: u32 = 4095;

pub const NO_EXPAND_FLAG: i32 = 257;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Token(pub u32);

impl Token {
    #[inline]
    pub fn char_token(cmd: u16, chr: u8) -> Token {
        Token(((cmd as u32) << 8) + chr as u32)
    }
    #[inline]
    pub fn cs_token(cs: Cs) -> Token {
        Token(CS_TOKEN_FLAG + cs)
    }
    #[inline]
    pub fn is_cs(self) -> bool {
        self.0 >= CS_TOKEN_FLAG
    }
    #[inline]
    pub fn cs(self) -> Cs {
        self.0 - CS_TOKEN_FLAG
    }
    #[inline]
    pub fn cmd(self) -> u16 {
        (self.0 >> 8) as u16
    }
    #[inline]
    pub fn chr(self) -> u8 {
        (self.0 & 0xFF) as u8
    }
}

// Token-list input types (§303).
pub const PARAMETER: u32 = 0;
pub const U_TEMPLATE: u32 = 1;
pub const V_TEMPLATE: u32 = 2;
pub const BACKED_UP: u32 = 3;
pub const INSERTED: u32 = 4;
pub const MACRO: u32 = 5;
pub const OUTPUT_TEXT: u32 = 6;
pub const EVERY_PAR_TEXT: u32 = 7;
pub const EVERY_MATH_TEXT: u32 = 8;
pub const EVERY_DISPLAY_TEXT: u32 = 9;
pub const EVERY_HBOX_TEXT: u32 = 10;
pub const EVERY_VBOX_TEXT: u32 = 11;
pub const EVERY_JOB_TEXT: u32 = 12;
pub const EVERY_CR_TEXT: u32 = 13;
pub const MARK_TEXT: u32 = 14;
pub const WRITE_TEXT: u32 = 15;
