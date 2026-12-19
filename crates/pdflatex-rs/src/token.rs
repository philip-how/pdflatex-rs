//! Packed tokens, laid out like `tex.web` §220, behind a typed API.
//!
//! A character token is `(cmd << 8) + chr`; a control-sequence token is
//! `CS_TOKEN_FLAG + cs`.  Macro parameter texts use the synthetic
//! `match`/`end_match` markers and macro bodies use `out_param` tokens.
//!
//! The raw word is private: construction and inspection happen through the
//! constructors and `kind()` below.  No other module does arithmetic on the
//! bits.

use crate::cmd;
use crate::ids::CsId;

pub const CS_TOKEN_FLAG: u32 = 4095;

/// The `match` marker: command code 13, byte is the character printed in
/// diagnostics (normally `#`).
const MATCH_BASE: u32 = 13 << 8;
/// The `end_match` marker: command code 14.
const END_MATCH: u32 = 14 << 8;
/// A macro-body parameter reference: command code 5, byte is 0..=9.
const PARAM_BASE: u32 = 5 << 8;

/// A TeX token.  Compact (one `u32`) but opaque.
#[repr(transparent)]
#[derive(
    Clone,
    Copy,
    PartialEq,
    Eq,
    Hash,
    Debug,
    serde::Serialize,
    serde::Deserialize,
    bytemuck::Pod,
    bytemuck::Zeroable,
)]
pub struct Token(u32);

/// The interpretation of a token's bits.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TokenKind {
    /// A character token; the first field is its command/catcode.
    Char(u16, u8),
    /// A control-sequence token.
    Cs(CsId),
    /// A reference to macro parameter `n` in a macro body (§221).
    Param(u8),
    /// A `match` marker in a macro's parameter text.
    Match(u8),
    /// The `end_match` marker.
    EndMatch,
}

impl Token {
    /// Decode one packed token from the fixed little-endian format layout.
    #[inline]
    pub(crate) const fn from_format_bytes(bytes: [u8; 4]) -> Self {
        Self(u32::from_le_bytes(bytes))
    }

    // ----- construction -------------------------------------------------

    #[inline]
    pub const fn none() -> Token {
        Token(0)
    }

    #[inline]
    pub const fn char(cat: u16, byte: u8) -> Token {
        Token(((cat as u32) << 8) + byte as u32)
    }

    #[inline]
    pub const fn cs(cs: CsId) -> Token {
        Token(CS_TOKEN_FLAG + cs.0)
    }

    #[inline]
    pub const fn param(n: u8) -> Token {
        Token(PARAM_BASE + n as u32)
    }

    #[inline]
    pub const fn match_marker(byte: u8) -> Token {
        Token(MATCH_BASE + byte as u32)
    }

    #[inline]
    pub const fn end_match() -> Token {
        Token(END_MATCH)
    }

    #[inline]
    pub const fn space() -> Token {
        Token::char(cmd::SPACER, b' ')
    }

    #[inline]
    pub const fn other(byte: u8) -> Token {
        Token::char(cmd::OTHER_CHAR, byte)
    }

    #[inline]
    pub const fn letter(byte: u8) -> Token {
        Token::char(cmd::LETTER, byte)
    }

    #[inline]
    pub const fn left_brace() -> Token {
        Token::char(cmd::LEFT_BRACE, b'{')
    }

    #[inline]
    pub const fn right_brace() -> Token {
        Token::char(cmd::RIGHT_BRACE, b'}')
    }

    #[inline]
    pub const fn math_shift() -> Token {
        Token::char(cmd::MATH_SHIFT, b'$')
    }

    #[inline]
    pub const fn tab() -> Token {
        Token::char(cmd::TAB_MARK, b'\t')
    }

    // ----- inspection ---------------------------------------------------

    /// Raw packed word for tight scanner fast paths within `pdflatex-rs`.
    #[inline(always)]
    pub(crate) const fn raw(self) -> u32 {
        self.0
    }

    /// Reconstruct a token from its raw packed word inside `pdflatex-rs`.
    #[inline(always)]
    pub(crate) const fn from_raw(raw: u32) -> Self {
        Self(raw)
    }

    #[inline]
    pub fn kind(self) -> TokenKind {
        if self.0 >= CS_TOKEN_FLAG {
            return TokenKind::Cs(CsId(self.0 - CS_TOKEN_FLAG));
        }
        let cmd = (self.0 >> 8) as u16;
        let byte = (self.0 & 0xFF) as u8;
        match cmd {
            13 => TokenKind::Match(byte),
            14 => TokenKind::EndMatch,
            5 => TokenKind::Param(byte),
            _ => TokenKind::Char(cmd, byte),
        }
    }

    #[inline]
    pub fn is_cs(self) -> bool {
        self.0 >= CS_TOKEN_FLAG
    }

    /// The control-sequence id, or `None` for a character token.
    #[inline]
    pub fn cs_id(self) -> Option<CsId> {
        if self.0 >= CS_TOKEN_FLAG {
            Some(CsId(self.0 - CS_TOKEN_FLAG))
        } else {
            None
        }
    }

    /// The command/catcode and byte of a character token.
    #[inline]
    pub fn as_char(self) -> Option<(u16, u8)> {
        match self.kind() {
            TokenKind::Char(cat, byte) => Some((cat, byte)),
            _ => None,
        }
    }

    #[inline]
    pub fn cat(self) -> Option<u16> {
        self.as_char().map(|(cat, _)| cat)
    }

    #[inline]
    pub fn byte(self) -> Option<u8> {
        self.as_char().map(|(_, byte)| byte)
    }

    /// Byte of a token whose catcode is `other_char`, as used by scanners.
    #[inline(always)]
    pub fn other_byte(self) -> Option<u8> {
        if (self.0 >> 8) == cmd::OTHER_CHAR as u32 {
            Some(self.0 as u8)
        } else {
            None
        }
    }

    #[inline(always)]
    pub fn is_left_brace(self) -> bool {
        (self.0 >> 8) == cmd::LEFT_BRACE as u32
    }

    #[inline(always)]
    pub fn is_right_brace(self) -> bool {
        (self.0 >> 8) == cmd::RIGHT_BRACE as u32
    }

    /// Left or right brace, TeX's `tok < right_brace_limit` test.
    #[inline(always)]
    pub fn is_brace(self) -> bool {
        (self.0 >> 8).wrapping_sub(cmd::LEFT_BRACE as u32) <= 1
    }

    #[inline(always)]
    pub fn is_space(self) -> bool {
        self.0 == ((cmd::SPACER as u32) << 8) + b' ' as u32
    }

    #[inline(always)]
    pub fn is_match(self) -> bool {
        (self.0 >> 8) == 13
    }

    #[inline(always)]
    pub fn match_byte(self) -> Option<u8> {
        if (self.0 >> 8) == 13 {
            Some(self.0 as u8)
        } else {
            None
        }
    }

    #[inline(always)]
    pub fn is_end_match(self) -> bool {
        (self.0 >> 8) == 14
    }

    #[inline(always)]
    pub fn is_param(self) -> bool {
        (self.0 >> 8) == 5
    }

    #[inline(always)]
    pub fn param_index(self) -> Option<u8> {
        if (self.0 >> 8) == 5 {
            Some(self.0 as u8)
        } else {
            None
        }
    }

    #[inline(always)]
    pub fn is_other(self, byte: u8) -> bool {
        self.0 == ((cmd::OTHER_CHAR as u32) << 8) + byte as u32
    }

    #[inline(always)]
    pub fn is_char(self, cat: u16, byte: u8) -> bool {
        let w = ((cat as u32) << 8) + byte as u32;
        self.0 == w && w < CS_TOKEN_FLAG && cat != 5 && cat != 13 && cat != 14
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
pub const EVERY_EOF_TEXT: u32 = 16;

pub const NO_EXPAND_FLAG: i32 = 257;
