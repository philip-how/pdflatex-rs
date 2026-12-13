//! Basic scanners (`tex.web` §403-486).

use crate::arith::{nx_plus_y, xn_over_d};
use crate::cmd::*;
use crate::eqtb::*;
use crate::ids::*;
use crate::token::BACKED_UP;
use crate::token::*;
use crate::{ABSORBING, DEFINING, Vm};

pub const INFINITY: i32 = 0x7FFF_FFFF;

// §209/etex.ch/pdftex.web: `last_item` modifier codes.  The values are
// shared with `print_cmd_chr` for `\show`/`\meaning` and follow
// `pdftex.web` §51: `glue_val = 2`, then TeX's, pdfTeX's and e-TeX's codes.
pub const LAST_PENALTY_CODE: i32 = 0;
pub const LAST_KERN_CODE: i32 = 1;
pub const LAST_SKIP_CODE: i32 = 2;
pub const LAST_NODE_TYPE_CODE: i32 = 3;
pub const INPUT_LINE_NO_CODE: i32 = 4;
pub const BADNESS_CODE: i32 = 5;
pub const ETEX_VERSION_CODE: i32 = 20;
pub const CURRENT_GROUP_LEVEL_CODE: i32 = 21;
pub const CURRENT_GROUP_TYPE_CODE: i32 = 22;
pub const CURRENT_IF_LEVEL_CODE: i32 = 23;
pub const CURRENT_IF_TYPE_CODE: i32 = 24;
pub const CURRENT_IF_BRANCH_CODE: i32 = 25;
pub const GLUE_STRETCH_ORDER_CODE: i32 = 26;
pub const GLUE_SHRINK_ORDER_CODE: i32 = 27;
pub const FONT_CHAR_WD_CODE: i32 = 28;
pub const FONT_CHAR_HT_CODE: i32 = 29;
pub const FONT_CHAR_DP_CODE: i32 = 30;
pub const FONT_CHAR_IC_CODE: i32 = 31;
pub const PAR_SHAPE_LENGTH_CODE: i32 = 32;
pub const PAR_SHAPE_INDENT_CODE: i32 = 33;
pub const PAR_SHAPE_DIMEN_CODE: i32 = 34;
pub const GLUE_STRETCH_CODE: i32 = 35;
pub const GLUE_SHRINK_CODE: i32 = 36;
pub const MU_TO_GLUE_CODE: i32 = 37;
pub const GLUE_TO_MU_CODE: i32 = 38;
pub const NUM_EXPR_CODE: i32 = 39;
pub const DIM_EXPR_CODE: i32 = 40;
pub const GLUE_EXPR_CODE: i32 = 41;
pub const MU_EXPR_CODE: i32 = 42;
/// `end_M_code` (§1177): the math node subtype skipped by
/// `find_effective_tail`.
const END_M_CODE: u8 = 3;

/// The six kinds of value `scan_something_internal` can produce
/// (`tex.web` §413).  The order is TeX's `int_val..tok_val` order, so
/// coercion is a monotone lowering.
#[derive(
    Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, serde::Serialize, serde::Deserialize,
)]
pub enum ValueLevel {
    Int = 0,
    Dimen = 1,
    Glue = 2,
    MuGlue = 3,
    Ident = 4,
    Toks = 5,
}

/// A scanned internal value.  Glue specifications are owned by value
/// (`tex.web` §150); token lists are shared handles.
#[derive(Clone, Debug, PartialEq)]
pub enum ScannedValue {
    Int(i32),
    Dimen(i32),
    Glue(GlueSpec),
    MuGlue(GlueSpec),
    Font(FontId),
    Toks(TokenList),
}

/// Format representation of [`ScannedValue`].
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub(crate) enum FormatScannedValue {
    Int(i32),
    Dimen(i32),
    Glue(GlueSpec),
    MuGlue(GlueSpec),
    Font(FontId),
    Toks(TokenRef),
}

impl ScannedValue {
    pub(crate) fn capture_format(self, capture: &mut TokenCapture) -> FormatScannedValue {
        match self {
            ScannedValue::Int(v) => FormatScannedValue::Int(v),
            ScannedValue::Dimen(v) => FormatScannedValue::Dimen(v),
            ScannedValue::Glue(v) => FormatScannedValue::Glue(v),
            ScannedValue::MuGlue(v) => FormatScannedValue::MuGlue(v),
            ScannedValue::Font(v) => FormatScannedValue::Font(v),
            ScannedValue::Toks(v) => FormatScannedValue::Toks(capture.intern(&v)),
        }
    }

    pub(crate) fn restore_format(
        value: FormatScannedValue,
        resolver: &TokenResolver,
    ) -> Result<ScannedValue, String> {
        Ok(match value {
            FormatScannedValue::Int(v) => ScannedValue::Int(v),
            FormatScannedValue::Dimen(v) => ScannedValue::Dimen(v),
            FormatScannedValue::Glue(v) => ScannedValue::Glue(v),
            FormatScannedValue::MuGlue(v) => ScannedValue::MuGlue(v),
            FormatScannedValue::Font(v) => ScannedValue::Font(v),
            FormatScannedValue::Toks(v) => ScannedValue::Toks(resolver.resolve(v)?),
        })
    }
}

impl ScannedValue {
    pub fn level(&self) -> ValueLevel {
        match self {
            ScannedValue::Int(_) => ValueLevel::Int,
            ScannedValue::Dimen(_) => ValueLevel::Dimen,
            ScannedValue::Glue(_) => ValueLevel::Glue,
            ScannedValue::MuGlue(_) => ValueLevel::MuGlue,
            ScannedValue::Font(_) => ValueLevel::Ident,
            ScannedValue::Toks(_) => ValueLevel::Toks,
        }
    }

    /// The integer or scaled value (`int_val` / `dimen_val`).
    pub fn int(&self) -> i32 {
        match self {
            ScannedValue::Int(v) | ScannedValue::Dimen(v) => *v,
            _ => 0,
        }
    }

    pub fn dimen(&self) -> i32 {
        match self {
            ScannedValue::Dimen(v) => *v,
            ScannedValue::Int(v) => *v,
            _ => 0,
        }
    }

    pub fn glue_spec(&self) -> Option<GlueSpec> {
        match self {
            ScannedValue::Glue(s) | ScannedValue::MuGlue(s) => Some(*s),
            _ => None,
        }
    }

    pub fn font(&self) -> Option<FontId> {
        match self {
            ScannedValue::Font(f) => Some(*f),
            _ => None,
        }
    }

    pub fn toks(&self) -> Option<TokenList> {
        match self {
            ScannedValue::Toks(list) => Some(list.clone()),
            _ => None,
        }
    }

    /// §429: negate a glue specification's three components; other values
    /// are ordinary integers/dimensions.
    pub fn negate(&mut self) {
        match self {
            ScannedValue::Int(v) | ScannedValue::Dimen(v) => *v = -*v,
            ScannedValue::Glue(s) | ScannedValue::MuGlue(s) => {
                s.shared_zero = false; // §429 allocates a fresh specification.
                s.width = -s.width;
                s.stretch = -s.stretch;
                s.shrink = -s.shrink;
            }
            ScannedValue::Font(_) | ScannedValue::Toks(_) => {}
        }
    }
}

fn token_digit(t: Token, radix: i32) -> Option<i32> {
    let (cat, b) = t.as_char()?;
    // tex.web §404: decimal digits must be `other_token` characters; hex
    // A-F may be either `letter_token` or `other_token` (expl3's
    // \tl_to_str output has catcode 12).  Lowercase a-f are not digits.
    if cat == OTHER_CHAR && b.is_ascii_digit() {
        let d = (b - b'0') as i32;
        if d < radix {
            return Some(d);
        }
    }
    if radix == 16 && (cat == LETTER || cat == OTHER_CHAR) && (b'A'..=b'F').contains(&b) {
        return Some((b - b'A') as i32 + 10);
    }
    None
}

impl Vm {
    pub fn scan_left_brace(&mut self) {
        loop {
            self.get_x_token();
            if self.cur_cmd != SPACER && self.cur_cmd != RELAX {
                break;
            }
        }
        if self.cur_cmd != LEFT_BRACE {
            self.print_err("Missing { inserted");
            self.help(&[
                "A left brace was mandatory here, so I've put one in.",
                "You might want to delete and/or insert some corrections",
                "so that I will find a matching right brace soon.",
                "(If you're confused by all this, try typing `I}' now.)",
            ]);
            self.back_error();
            self.cur_tok = Token::left_brace();
            self.cur_cmd = LEFT_BRACE;
            self.cur_chr = b'{' as i32;
            self.align_state += 1;
        }
    }

    pub fn scan_optional_equals(&mut self) {
        loop {
            self.get_x_token();
            if self.cur_cmd != SPACER {
                break;
            }
        }
        if !self.cur_tok.is_other(b'=') {
            self.back_input();
        }
    }

    pub fn scan_keyword(&mut self, s: &str) -> bool {
        let bytes = s.as_bytes();
        let mut p: Vec<Token> = Vec::new();
        let mut k = 0usize;
        while k < bytes.len() {
            self.get_x_token();
            let b = bytes[k];
            if self.cur_cs == CsId::NONE
                && (self.cur_chr == b as i32 || self.cur_chr == b.to_ascii_uppercase() as i32)
            {
                p.push(self.cur_tok);
                k += 1;
            } else if self.cur_cmd != SPACER || !p.is_empty() {
                // §406: a failed match backs up everything read, including
                // the already-matched prefix.  Leading blanks are consumed.
                self.back_input();
                if !p.is_empty() {
                    self.back_list(p);
                }
                return false;
            }
        }
        true
    }

    pub fn back_list(&mut self, tokens: Vec<Token>) {
        match tokens.len() {
            0 => {}
            1 => self.push_backed_up_token(tokens[0]),
            _ => {
                let list = TokenList::new(tokens);
                self.begin_token_list(list, BACKED_UP);
            }
        }
    }

    #[inline]
    pub(crate) fn back_token_list(&mut self, list: TokenList) {
        match list.len() {
            0 => {}
            1 => self.push_backed_up_token(list.as_slice()[0]),
            _ => self.begin_token_list(list, BACKED_UP),
        }
    }

    #[inline]
    fn byte_to_str_tok(b: u8) -> Token {
        if b == b' ' {
            Token::space()
        } else {
            Token::other(b)
        }
    }

    fn back_bytes_as_tokens(&mut self, bytes: &[u8]) {
        match bytes.len() {
            0 => {}
            1 => self.push_backed_up_token(Self::byte_to_str_tok(bytes[0])),
            _ => self.begin_token_list(TokenList::from_bytes(bytes), BACKED_UP),
        }
    }

    fn clear_string_buf_reusing(&mut self) {
        self.string_buf.clear();
        if self.string_buf.capacity() > 4096 {
            self.string_buf = Vec::new();
        }
    }

    fn back_string_buf_as_tokens(&mut self) {
        match self.string_buf.len() {
            0 => {}
            1 => {
                let tok = Self::byte_to_str_tok(self.string_buf[0]);
                self.clear_string_buf_reusing();
                self.push_backed_up_token(tok);
            }
            _ => {
                let list = TokenList::from_bytes(&self.string_buf);
                self.clear_string_buf_reusing();
                self.begin_token_list(list, BACKED_UP);
            }
        }
    }

    // §403: scan_int.
    pub fn scan_int(&mut self) {
        let mut radix;
        self.radix = 0;
        let mut ok_so_far = true;
        let mut negative = false;
        loop {
            loop {
                self.get_x_token();
                if self.cur_cmd != SPACER {
                    break;
                }
            }
            if self.cur_tok.is_other(b'-') {
                negative = !negative;
                self.cur_tok = Token::other(b'+');
            }
            if !self.cur_tok.is_other(b'+') {
                break;
            }
        }
        // pdftex.web, scan_int: resolve the frozen primitive and restart
        // classification before deciding whether this is an internal value.
        while self.cur_cmd == IGNORE_SPACES && self.cur_chr == 1 {
            self.resolve_primitive_token();
        }
        let mut val;
        if self.cur_tok.is_other(b'`') {
            val = self.scan_alpha_constant();
        } else if self.cur_cmd >= MIN_INTERNAL && self.cur_cmd <= MAX_INTERNAL {
            self.scan_something_internal(ValueLevel::Int, false);
            val = self.cur_val.int();
        } else {
            // §404: scan a numeric constant.
            radix = 10;
            let mut m: i32 = 214_748_364;
            if self.cur_tok.is_other(b'\'') {
                radix = 8;
                m = 268_435_456;
                self.get_x_token();
            } else if self.cur_tok.is_other(b'"') {
                radix = 16;
                m = 134_217_728;
                self.get_x_token();
            }
            self.radix = radix as u8;
            let mut vacuous = true;
            val = 0;
            loop {
                let Some(d) = token_digit(self.cur_tok, radix) else {
                    break;
                };
                vacuous = false;
                if val >= m && (val > m || d > 7 || radix != 10) {
                    if ok_so_far {
                        self.print_err("Number too big");
                        self.help(&[
                            "I can only go up to 2147483647='17777777777=\"7FFFFFFF,",
                            "so I'm using that number instead of yours.",
                        ]);
                        self.error();
                        val = INFINITY;
                        ok_so_far = false;
                    }
                } else {
                    val = val * radix + d;
                }
                self.get_x_token();
            }
            if vacuous {
                self.print_err("Missing number, treated as zero");
                self.help(&[
                    "A number should have been here; I inserted `0'.",
                    "(If you can't figure out why I needed to see a number,",
                    "look up `weird error' in the index to The TeXbook.)",
                ]);
                self.back_error();
            } else if self.cur_cmd != SPACER {
                self.back_input();
            }
        }
        if negative {
            val = -val;
        }
        self.cur_val = ScannedValue::Int(val);
    }

    fn scan_alpha_constant(&mut self) -> i32 {
        self.get_token();
        let mut val = if let Some(cs) = self.cur_tok.cs_id() {
            if (cs.0 as usize) < SINGLE_BASE {
                cs.0 as i32 - ACTIVE_BASE as i32
            } else {
                cs.0 as i32 - SINGLE_BASE as i32
            }
        } else {
            let v = self.cur_chr;
            if self.cur_cmd <= RIGHT_BRACE {
                if self.cur_cmd == RIGHT_BRACE {
                    self.align_state += 1;
                } else {
                    self.align_state -= 1;
                }
            }
            v
        };
        if val > 255 {
            self.print_err("Improper alphabetic constant");
            self.help(&[
                "A one-character control sequence belongs after a ` mark.",
                "So I'm essentially inserting \\0 here.",
            ]);
            val = b'0' as i32;
            self.back_error();
        } else {
            self.scan_optional_space();
        }
        val
    }

    pub fn scan_optional_space(&mut self) {
        self.get_x_token();
        if self.cur_cmd != SPACER {
            self.back_input();
        }
    }

    pub fn scan_char_num(&mut self) {
        self.scan_int();
        let v = self.cur_val.int();
        if v < 0 || v > 255 {
            self.print_err("Bad character code");
            self.help(&[
                "A character number must be between 0 and 255.",
                "I changed this one to zero.",
            ]);
            self.int_error(v);
            self.cur_val = ScannedValue::Int(0);
        }
    }

    pub fn scan_eight_bit_int(&mut self) {
        self.scan_int();
        let v = self.cur_val.int();
        if v < 0 || v > 255 {
            self.print_err("Bad register code");
            self.help(&[
                "A register number must be between 0 and 255.",
                "I changed this one to zero.",
            ]);
            self.int_error(v);
            self.cur_val = ScannedValue::Int(0);
        }
    }

    /// e-TeX register numbers are addressable up to 32767 (§e-TeX 3.4).
    pub fn scan_register_num(&mut self) {
        self.scan_int();
        let v = self.cur_val.int();
        if v < 0 || v > MAX_REGISTER as i32 {
            self.print_err("Bad register code");
            self.help(&[
                "A register number must be between 0 and 32767.",
                "I changed this one to zero.",
            ]);
            self.int_error(v);
            self.cur_val = ScannedValue::Int(0);
        }
    }

    pub fn scan_four_bit_int(&mut self) {
        self.scan_int();
        let v = self.cur_val.int();
        if v < 0 || v > 15 {
            self.print_err("Bad number");
            self.help(&[
                "Since I expected to read a number between 0 and 15,",
                "I changed this one to zero.",
            ]);
            self.int_error(v);
            self.cur_val = ScannedValue::Int(0);
        }
    }

    pub fn scan_fifteen_bit_int(&mut self) {
        self.scan_int();
        let v = self.cur_val.int();
        if v < 0 || v > 0x7FFF {
            self.print_err("Bad mathchar");
            self.help(&[
                "A mathchar number must be between 0 and 32767.",
                "I changed this one to zero.",
            ]);
            self.int_error(v);
            self.cur_val = ScannedValue::Int(0);
        }
    }

    /// §463: `scan_twenty_seven_bit_int`, used by `\delimiter` codes.
    pub fn scan_twenty_seven_bit_int(&mut self) {
        self.scan_int();
        let v = self.cur_val.int();
        if v < 0 || v > 0x7FF_FFFF {
            self.print_err("Bad delimiter code");
            self.help(&[
                "A numeric delimiter code must be between 0 and 2^{27}-1.",
                "I changed this one to zero.",
            ]);
            self.int_error(v);
            self.cur_val = ScannedValue::Int(0);
        }
    }

    // §462: scan_something_internal.
    pub fn scan_something_internal(&mut self, level: ValueLevel, negative: bool) {
        // pdftex.web §51: the internalised `\pdfprimitive` marker makes the
        // following token's primitive meaning visible to the scanner.
        if self.cur_cmd == IGNORE_SPACES && self.cur_chr == 1 {
            self.resolve_primitive_token();
            self.scan_something_internal(level, negative);
            return;
        }
        let payload = self.current_payload().clone();
        match self.cur_cmd {
            DEF_CODE => {
                let kind = match payload {
                    Payload::Code(k) => k,
                    _ => CodeKind::Cat,
                };
                self.scan_char_num();
                let index = self.cur_val.int() as u8;
                self.cur_val = ScannedValue::Int(self.eqtb.code(kind, index));
            }
            TOKS_REGISTER | ASSIGN_TOKS | SET_FONT | DEF_FONT | DEF_FAMILY => {
                // §462: token lists and font identifiers are only legal
                // where a token value is wanted.
                if level != ValueLevel::Toks {
                    self.print_err("Missing number, treated as zero");
                    self.help(&[
                        "A number should have been here; I inserted `0'.",
                        "(If you can't figure out why I needed to see a number,",
                        "look up `weird error' in the index to The TeXbook.)",
                    ]);
                    self.back_error();
                    self.cur_val = ScannedValue::Dimen(0);
                } else if self.cur_cmd <= ASSIGN_TOKS {
                    if self.cur_cmd == TOKS_REGISTER {
                        self.scan_register_num();
                        let n = self.cur_val.int() as u16;
                        self.cur_val = ScannedValue::Toks(self.eqtb.toks_regs.get(n));
                    } else {
                        self.cur_val = ScannedValue::Toks(match payload {
                            Payload::ToksParam(code) => self.eqtb.toks_par(code),
                            Payload::ToksReg(index) => self.eqtb.toks_regs.get(index),
                            _ => TokenList::default(),
                        });
                    }
                } else {
                    // §470: back up the internal command token and read the
                    // font identifier; the result is an identifier value.
                    self.back_input();
                    self.scan_font_ident();
                }
            }
            ASSIGN_INT => {
                self.cur_val = ScannedValue::Int(match payload {
                    Payload::IntParam(code) => self.eqtb.int_par(code as usize),
                    Payload::IntReg(index) => self.eqtb.int_regs.get(index),
                    _ => 0,
                });
            }
            ASSIGN_DIMEN => {
                self.cur_val = ScannedValue::Dimen(match payload {
                    Payload::DimenParam(code) => self.eqtb.dimen_par(code as usize),
                    Payload::DimenReg(index) => self.eqtb.dimen_regs.get(index),
                    _ => 0,
                });
            }
            ASSIGN_GLUE | ASSIGN_MU_GLUE => {
                // §462: glue parameters and glue registers are fetched as
                // whole specifications, never as a bare width.
                let spec = match payload {
                    Payload::GlueParam(code) | Payload::MuGlueParam(code) => {
                        self.eqtb.glue_par(code as usize)
                    }
                    Payload::GlueReg(index) => self.eqtb.glue_regs.get(index),
                    Payload::MuGlueReg(index) => self.eqtb.mu_glue_regs.get(index),
                    _ => GlueSpec::default(),
                };
                self.cur_val = if self.cur_cmd == ASSIGN_MU_GLUE {
                    ScannedValue::MuGlue(spec)
                } else {
                    ScannedValue::Glue(spec)
                };
            }
            CHAR_GIVEN | MATH_GIVEN => {
                self.cur_val = ScannedValue::Int(match payload {
                    Payload::Char(v) => v,
                    _ => self.cur_chr,
                });
            }
            REGISTER => {
                let kind = match payload {
                    Payload::Register(k) => k,
                    _ => RegKind::Int,
                };
                self.scan_register_num();
                let n = self.cur_val.int() as u16;
                self.cur_val = match kind {
                    RegKind::Int => ScannedValue::Int(self.eqtb.int_regs.get(n)),
                    RegKind::Dimen => ScannedValue::Dimen(self.eqtb.dimen_regs.get(n)),
                    RegKind::Glue => ScannedValue::Glue(self.eqtb.glue_regs.get(n)),
                    RegKind::MuGlue => ScannedValue::MuGlue(self.eqtb.mu_glue_regs.get(n)),
                };
            }
            SET_AUX => {
                // §1244: \spacefactor in hmode, \prevdepth in vmode.  The
                // modifier is 0 for \spacefactor and 1 for \prevdepth.
                let want = if self.cur_chr == 0 { HMODE } else { VMODE };
                if self.mode.abs() != want {
                    self.print_err("Improper ");
                    self.print_cmd_chr(SET_AUX, self.cur_chr);
                    self.help(&[
                        "You can refer to \\spacefactor only in horizontal mode;",
                        "you can refer to \\prevdepth only in vertical mode; and",
                        "neither of these is meaningful inside \\write. So",
                        "I'm forgetting what you said and using zero instead.",
                    ]);
                    self.error();
                    self.cur_val = if level != ValueLevel::Toks {
                        ScannedValue::Dimen(0)
                    } else {
                        ScannedValue::Int(0)
                    };
                } else if want == VMODE {
                    self.cur_val = ScannedValue::Dimen(self.cur_list.prev_depth);
                } else {
                    self.cur_val = ScannedValue::Int(self.cur_list.space_factor);
                }
            }
            LAST_ITEM => self.scan_last_item(),
            SET_PREV_GRAF => {
                self.cur_val = ScannedValue::Int(self.current_prev_graf());
            }
            SET_PAGE_INT => {
                self.cur_val = ScannedValue::Int(match self.cur_chr {
                    0 => self.dead_cycles,
                    1 => self.insert_penalties,
                    _ => self.interaction as i32,
                });
            }
            ASSIGN_FONT_DIMEN => {
                // §575: find_font_dimen, then fetch the parameter.
                let value = match self.find_font_dimen(false) {
                    Some((fi, pi)) => self
                        .font_param_values(FontId(fi as u32))
                        .and_then(|values| values.get(pi).copied())
                        .unwrap_or(0),
                    None => 0,
                };
                self.cur_val = ScannedValue::Dimen(value);
            }
            ASSIGN_FONT_INT => {
                // §575: hyphen_char / skew_char, and pdfTeX's per-character
                // lp/rp/ef codes.  Save the modifier before scanning, since
                // the font identifier token overwrites it.
                let which = self.cur_chr;
                self.scan_font_ident();
                let fi = self.cur_val.font().unwrap_or(FontId::NULL);
                if which < 2 {
                    self.cur_val = ScannedValue::Int(if which == 0 {
                        self.fonts[fi.0 as usize].hyphen_char
                    } else {
                        self.fonts[fi.0 as usize].skew_char
                    });
                } else {
                    self.scan_char_num();
                    let c = self.cur_val.int().clamp(0, 255) as u8;
                    let value = match which {
                        2 => self.font_codes.lp(fi, c) as i32,
                        3 => self.font_codes.rp(fi, c) as i32,
                        4 => self.font_codes.ef(fi, c) as i32,
                        5 => self.fonts[fi.0 as usize].get_tag_code(c),
                        _ => 0,
                    };
                    self.cur_val = ScannedValue::Int(value);
                }
            }
            SET_PAGE_DIMEN => {
                self.cur_val = ScannedValue::Dimen(self.page_dimension(self.cur_chr));
            }
            SET_BOX_DIMEN => {
                // Save the field: scanning the register number reads one
                // token ahead and overwrites cur_chr (§413).
                let which = self.cur_chr;
                self.scan_register_num();
                let n = self.cur_val.int() as u16;
                let value = match self.eqtb.box_regs.get(n) {
                    None => 0,
                    Some(id) => self.box_dimension(id, which),
                };
                self.cur_val = ScannedValue::Dimen(value);
            }
            SET_SHAPE => {
                let count = self.eqtb.par_shape().map(|s| s.len()).unwrap_or(0);
                self.cur_val = ScannedValue::Int(count as i32);
            }
            _ => {
                self.print_err("You can't use `");
                self.print_cmd_chr(self.cur_cmd, self.cur_chr);
                self.print_str("' after ");
                self.print_esc("the");
                self.help(&["I'm forgetting what you said and using zero instead."]);
                self.error();
                self.cur_val = if level != ValueLevel::Toks {
                    ScannedValue::Dimen(0)
                } else {
                    ScannedValue::Int(0)
                };
            }
        }
        // §413: convert to a lower level; mu glue first complains, then
        // loses its stretch and shrink.
        while self.cur_val.level() > level {
            let old = std::mem::replace(&mut self.cur_val, ScannedValue::Int(0));
            self.cur_val = match old {
                ScannedValue::Glue(spec) => ScannedValue::Dimen(spec.width),
                ScannedValue::MuGlue(spec) => {
                    self.mu_error();
                    ScannedValue::Glue(spec)
                }
                ScannedValue::Dimen(v) => ScannedValue::Int(v),
                ScannedValue::Int(v) => ScannedValue::Int(v),
                ScannedValue::Font(f) => ScannedValue::Int(f.0 as i32),
                ScannedValue::Toks(_) => ScannedValue::Int(0),
            };
        }
        // §429: negate the scanned value.
        if negative {
            self.cur_val.negate();
        }
    }

    /// §413/etex.ch: the `last_item` family, including the current list tail
    /// and the e-TeX additions.
    fn scan_last_item(&mut self) {
        let m = self.cur_chr;
        if let Some(level) = crate::expr::expr_level(m) {
            self.scan_expr(level);
            return;
        }
        match m {
            LAST_PENALTY_CODE | LAST_KERN_CODE | LAST_SKIP_CODE | LAST_NODE_TYPE_CODE => {
                let tail = self.effective_tail();
                if m == LAST_NODE_TYPE_CODE {
                    // etex.ch: with an empty contribution list in vertical
                    // mode, report the page builder's `last_node_type`
                    // (tex.web §980), not -1.  Hyperref's `\Hy@SaveLastskip`
                    // distinguishes this value from a missing hlist.
                    self.cur_val = ScannedValue::Int(match tail {
                        None if self.mode == crate::cmd::VMODE => self.last_node_type,
                        None => -1,
                        Some(_) if self.mode == 0 => -1,
                        Some(id) => self
                            .nodes
                            .get(id)
                            .map(crate::nodes::last_node_type_value)
                            .unwrap_or(-1),
                    });
                    return;
                }
                // §413 starts glue at zero_glue, everything else at zero,
                // so \the\lastskip prints a glue spec even when the list
                // has no trailing glue.
                let mut value = match m {
                    LAST_KERN_CODE => ScannedValue::Dimen(0),
                    LAST_SKIP_CODE => ScannedValue::Glue(GlueSpec::shared_zero()),
                    _ => ScannedValue::Int(0),
                };
                match tail {
                    Some(id) if self.mode != 0 => match (self.nodes.get(id), m) {
                        (Some(crate::nodes::Node::Penalty { penalty }), LAST_PENALTY_CODE) => {
                            value = ScannedValue::Int(*penalty)
                        }
                        (Some(crate::nodes::Node::Kern { width, .. }), LAST_KERN_CODE) => {
                            value = ScannedValue::Dimen(*width)
                        }
                        (Some(crate::nodes::Node::Glue { spec, subtype, .. }), LAST_SKIP_CODE) => {
                            value = if *subtype == crate::nodes::MU_GLUE {
                                ScannedValue::MuGlue(*spec)
                            } else {
                                ScannedValue::Glue(*spec)
                            }
                        }
                        _ => {}
                    },
                    None if self.mode == VMODE => match m {
                        LAST_PENALTY_CODE => value = ScannedValue::Int(self.last_penalty),
                        LAST_KERN_CODE => value = ScannedValue::Dimen(self.last_kern),
                        LAST_SKIP_CODE => {
                            if let Some(spec) = self.last_glue {
                                value = ScannedValue::Glue(spec);
                            }
                        }
                        _ => {}
                    },
                    _ => {}
                }
                self.cur_val = value;
            }
            INPUT_LINE_NO_CODE => {
                let line = self.current_line();
                self.cur_val = ScannedValue::Int(line);
            }
            BADNESS_CODE => self.cur_val = ScannedValue::Int(self.last_badness),
            crate::pdfext::PDF_LAST_OBJ_CODE => {
                self.cur_val = ScannedValue::Int(self.state.pdf_objects.last_obj())
            }
            crate::pdfext::PDF_LAST_XFORM_CODE => {
                self.cur_val = ScannedValue::Int(self.state.pdf_objects.last_xform())
            }
            crate::pdfext::PDF_LAST_XIMAGE_CODE => {
                self.cur_val = ScannedValue::Int(self.state.pdf_images.last())
            }
            crate::pdfext::PDF_LAST_XIMAGE_PAGES_CODE => {
                self.cur_val = ScannedValue::Int(self.pdf_last_ximage_pages)
            }
            crate::pdfext::PDF_LAST_XIMAGE_COLORDEPTH_CODE => {
                self.cur_val = ScannedValue::Int(self.pdf_last_ximage_colordepth)
            }
            crate::pdfext::PDF_LAST_ANNOT_CODE => {
                self.cur_val = ScannedValue::Int(self.pdf_last_annot)
            }
            crate::pdfext::PDF_LAST_LINK_CODE => {
                self.cur_val = ScannedValue::Int(self.pdf_last_link)
            }
            crate::pdfext::PDF_RETVAL_CODE => self.cur_val = ScannedValue::Int(self.pdf_retval),
            CURRENT_IF_LEVEL_CODE => {
                self.cur_val = ScannedValue::Int(crate::cond::current_if_level(self))
            }
            CURRENT_IF_TYPE_CODE => {
                self.cur_val = ScannedValue::Int(crate::cond::current_if_type(self))
            }
            CURRENT_IF_BRANCH_CODE => {
                self.cur_val = ScannedValue::Int(crate::cond::current_if_branch(self))
            }
            MU_TO_GLUE_CODE => {
                let spec = self.scan_glue(ValueLevel::MuGlue);
                self.cur_val = ScannedValue::Glue(spec);
            }
            GLUE_TO_MU_CODE => {
                let spec = self.scan_glue(ValueLevel::Glue);
                self.cur_val = ScannedValue::MuGlue(spec);
            }
            GLUE_STRETCH_ORDER_CODE | GLUE_SHRINK_ORDER_CODE => {
                let spec = self.scan_glue(ValueLevel::Glue);
                self.cur_val = ScannedValue::Int(if m == GLUE_STRETCH_ORDER_CODE {
                    spec.stretch_order as i32
                } else {
                    spec.shrink_order as i32
                });
            }
            GLUE_STRETCH_CODE | GLUE_SHRINK_CODE => {
                let spec = self.scan_glue(ValueLevel::Glue);
                self.cur_val = ScannedValue::Dimen(if m == GLUE_STRETCH_CODE {
                    spec.stretch
                } else {
                    spec.shrink
                });
            }
            crate::pdfext::PDFTEX_VERSION_CODE => {
                self.cur_val = ScannedValue::Int(crate::pdfutil::PDFTEX_VERSION)
            }
            crate::pdfext::PDF_LAST_X_POS_CODE => {
                self.cur_val = ScannedValue::Int(self.pdf_last_x_pos)
            }
            crate::pdfext::PDF_LAST_Y_POS_CODE => {
                self.cur_val = ScannedValue::Int(self.pdf_last_y_pos)
            }
            crate::pdfext::ELAPSED_TIME_CODE => {
                self.cur_val = ScannedValue::Int(self.pdf.elapsed(self.host.elapsed_now()))
            }
            crate::pdfext::PDF_SHELL_ESCAPE_CODE => {
                // pdftex.web `pdf_shell_escape_code` reads the process flags
                // set by web2c's `init_shell_escape`, not format state.
                self.cur_val = ScannedValue::Int(self.shell_escape.status());
            }
            crate::pdfext::RANDOM_SEED_CODE => {
                self.cur_val = ScannedValue::Int(self.pdf.random_seed)
            }
            ETEX_VERSION_CODE => self.cur_val = ScannedValue::Int(2),
            CURRENT_GROUP_LEVEL_CODE => {
                self.cur_val = ScannedValue::Int(self.eqtb.cur_level.get() as i32 - 1)
            }
            CURRENT_GROUP_TYPE_CODE => self.cur_val = ScannedValue::Int(self.eqtb.cur_group as i32),
            FONT_CHAR_WD_CODE | FONT_CHAR_HT_CODE | FONT_CHAR_DP_CODE | FONT_CHAR_IC_CODE => {
                self.scan_font_ident();
                let font = self.cur_val.font().unwrap_or(FontId::NULL);
                self.scan_char_num();
                let c = self.cur_val.int();
                let info = self.font(font);
                let v = if info.bc as i32 <= c && c <= info.ec as i32 {
                    let c = c as u8;
                    match m {
                        FONT_CHAR_WD_CODE => info.char_width(c),
                        FONT_CHAR_HT_CODE => info.char_height(c),
                        FONT_CHAR_DP_CODE => info.char_depth(c),
                        _ => info.char_italic(c),
                    }
                } else {
                    0
                };
                self.cur_val = ScannedValue::Dimen(v);
            }
            PAR_SHAPE_LENGTH_CODE | PAR_SHAPE_INDENT_CODE | PAR_SHAPE_DIMEN_CODE => {
                self.scan_int();
                let mut n = self.cur_val.int();
                let shape = self.eqtb.par_shape().unwrap_or_default();
                if n <= 0 || shape.is_empty() {
                    self.cur_val = ScannedValue::Dimen(0);
                    return;
                }
                let q = m - PAR_SHAPE_LENGTH_CODE;
                let (line, indent) = if q == 0 {
                    (n, false)
                } else if q == 1 {
                    (n, true)
                } else if n % 2 == 1 {
                    n = (n + 1) / 2;
                    (n, true)
                } else {
                    n /= 2;
                    (n, false)
                };
                let line = line.min(shape.len() as i32);
                if line <= 0 {
                    self.cur_val = ScannedValue::Dimen(0);
                } else {
                    let (ind, wid) = shape[(line - 1) as usize];
                    self.cur_val = ScannedValue::Dimen(if indent { ind } else { wid });
                }
            }
            _ => self.cur_val = ScannedValue::Int(0),
        }
    }

    /// §413 `find_effective_tail`: the tail, skipping a trailing end-of-math
    /// marker so `\lastpenalty` sees the math atom's true predecessor.
    fn effective_tail(&self) -> Option<NodeId> {
        let tail = self.cur_list.tail?;
        if let Some(crate::nodes::Node::Math { subtype, .. }) = self.nodes.get(tail) {
            if *subtype == END_M_CODE {
                let mut prev = None;
                let mut p = self.cur_list.head;
                while let Some(q) = p {
                    if q == tail {
                        return prev;
                    }
                    prev = Some(q);
                    p = self.nodes.link(q);
                }
            }
        }
        Some(tail)
    }

    /// §413: `\prevgraf` comes from the nearest vertical-mode nest level.
    fn current_prev_graf(&self) -> i32 {
        if self.mode == 0 {
            return 0;
        }
        if self.cur_list.mode.abs() == VMODE {
            self.cur_list.prev_graf
        } else {
            self.nest
                .iter()
                .rev()
                .find(|n| n.mode.abs() == VMODE)
                .map(|n| n.prev_graf)
                .unwrap_or(0)
        }
    }

    /// §1244: one of the three dimensions of a box register's node.
    fn box_dimension(&self, id: NodeId, which: i32) -> i32 {
        match self.nodes.get(id) {
            Some(crate::nodes::Node::HList(b)) | Some(crate::nodes::Node::VList(b)) => {
                match which {
                    0 => b.width,
                    1 => b.height,
                    _ => b.depth,
                }
            }
            Some(crate::nodes::Node::Unset(b)) => match which {
                0 => b.width,
                1 => b.height,
                _ => b.depth,
            },
            _ => 0,
        }
    }

    // §466: the_toks.  etex.ch §27.465: `\unexpanded` (chr 1) and
    // `\detokenize` (chr 5) are odd, and are handled before the ordinary
    // internal-quantity scan.
    pub fn the_toks(&mut self) -> TokenList {
        if self.cur_chr % 2 == 1 {
            let c = self.cur_chr;
            if c == 1 {
                return self.scan_general_text();
            }
            let mut buf = self.take_scan_toks_buf();
            self.scan_general_text_into(&mut buf);
            let old = self.selector;
            self.selector = crate::NEW_STRING;
            self.string_buf.clear();
            self.show_token_list(&buf, 0, None, 10_000_000);
            self.selector = old;
            self.put_scan_toks_buf(buf);
            return self.str_toks_list();
        }
        self.get_x_token();
        self.scan_something_internal(ValueLevel::Toks, false);
        match self.cur_val.clone() {
            ScannedValue::Toks(list) => return list,
            // §470: an identifier value becomes a token for the frozen font
            // identifier `font_id_base+f`, whose meaning is set_font+f even
            // if the user's name has since been redefined (§1254).
            ScannedValue::Font(f) => {
                let cs = self.eqtb.font_identifier_cs(f);
                return TokenList::new(vec![Token::cs(cs)]);
            }
            _ => {}
        }
        let old = self.selector;
        self.selector = crate::NEW_STRING;
        self.string_buf.clear();
        match self.cur_val.clone() {
            ScannedValue::Int(v) => self.print_int(v),
            ScannedValue::Dimen(v) => {
                self.print_scaled(v);
                self.print_str("pt");
            }
            ScannedValue::Glue(spec) => self.print_spec(&spec, "pt"),
            ScannedValue::MuGlue(spec) => self.print_spec(&spec, "mu"),
            ScannedValue::Font(_) | ScannedValue::Toks(_) => {}
        }
        self.selector = old;
        self.str_toks_list()
    }

    pub(crate) fn str_toks_list(&mut self) -> TokenList {
        let list = TokenList::from_bytes(&self.string_buf);
        self.clear_string_buf_reusing();
        list
    }

    pub fn ins_the_toks(&mut self) {
        if self.cur_chr % 2 == 1 {
            let c = self.cur_chr;
            let mut buf = self.take_scan_toks_buf();
            self.scan_general_text_into(&mut buf);
            if c == 1 {
                match buf.len() {
                    0 => {}
                    1 => self.push_backed_up_token(buf[0]),
                    _ => self.begin_token_list(TokenList::from_slice(&buf), BACKED_UP),
                }
                self.put_scan_toks_buf(buf);
                return;
            }
            let old = self.selector;
            self.selector = crate::NEW_STRING;
            self.string_buf.clear();
            self.show_token_list(&buf, 0, None, 10_000_000);
            self.selector = old;
            self.put_scan_toks_buf(buf);
            self.back_string_buf_as_tokens();
            return;
        }
        self.get_x_token();
        self.scan_something_internal(ValueLevel::Toks, false);
        match self.cur_val.clone() {
            ScannedValue::Toks(list) => {
                self.back_token_list(list);
                return;
            }
            ScannedValue::Font(f) => {
                let cs = self.eqtb.font_identifier_cs(f);
                self.push_backed_up_token(Token::cs(cs));
                return;
            }
            _ => {}
        }
        let old = self.selector;
        self.selector = crate::NEW_STRING;
        self.string_buf.clear();
        match self.cur_val.clone() {
            ScannedValue::Int(v) => self.print_int(v),
            ScannedValue::Dimen(v) => {
                self.print_scaled(v);
                self.print_str("pt");
            }
            ScannedValue::Glue(spec) => self.print_spec(&spec, "pt"),
            ScannedValue::MuGlue(spec) => self.print_spec(&spec, "mu"),
            ScannedValue::Font(_) | ScannedValue::Toks(_) => {}
        }
        self.selector = old;
        self.back_string_buf_as_tokens();
    }

    // §466: conv_toks.  etex.ch §27.468 and pdftex.web §50 extend the
    // command codes; codes not implemented here are never registered.
    pub fn conv_toks(&mut self) {
        let c = self.cur_chr;
        // `\expanded` inserts a fully expanded token list (`pdftex.web` §50).
        if c == crate::expand::EXPANDED_CODE {
            let work = self.take_scan_toks_buf();
            let list = self.scan_toks_with(false, true, work);
            match list.len() {
                0 => {}
                1 => self.push_backed_up_token(list[0]),
                _ => self.begin_token_list(TokenList::from_slice(&list), BACKED_UP),
            }
            self.put_scan_toks_buf(list);
            return;
        }
        if (7..=32).contains(&c) {
            let bytes = self.pdf_convert_bytes(c);
            self.back_bytes_as_tokens(&bytes);
            return;
        }
        // Scan the argument before switching the selector, like the WEB code.
        match c {
            0 | 1 => self.scan_int(),
            2 | 3 => {
                let save = self.scanner_status;
                self.scanner_status = crate::NORMAL;
                self.get_token();
                self.scanner_status = save;
            }
            4 => self.scan_font_ident(),
            _ => {}
        }
        let old = self.selector;
        self.selector = crate::NEW_STRING;
        self.string_buf.clear();
        match c {
            0 => self.print_int(self.cur_val.int()),
            1 => self.print_roman_int(self.cur_val.int()),
            2 => {
                if self.cur_cs != CsId::NONE {
                    self.sprint_cs(self.cur_cs);
                } else {
                    self.print_char(self.cur_chr);
                }
            }
            3 => self.print_meaning(),
            4 => {
                let f = self.cur_val.font().unwrap_or(FontId::NULL);
                self.print_font_name(f);
            }
            crate::expand::ETEX_REVISION_CODE => self.print_str(crate::expand::ETEX_REVISION),
            crate::expand::JOB_NAME_CODE => {
                if self.job_name.is_empty() {
                    self.open_log_file();
                }
                let name = self.job_name.clone();
                self.print_str(&name);
            }
            _ => {}
        }
        self.selector = old;
        self.back_string_buf_as_tokens();
    }

    // §473: scan_toks.  The working list is `scan_toks_head` itself: that
    // field is the diagnostic view `runaway` prints (§311) and the state
    // whose non-empty value prevents a checkpoint mid-scan.  A nested scan
    // takes the outer buffer out into `saved_scan_toks_head`, scans into a
    // fresh `scan_toks_head`, and restores the outer buffer on every exit;
    // the finished inner buffer is moved out only at that exit.  A separate
    // local vector would keep a second copy of every token and grow the same
    // capacities twice.
    pub fn scan_toks(&mut self, macro_def: bool, xpand: bool) -> Vec<Token> {
        self.scan_toks_with(macro_def, xpand, Vec::new())
    }

    /// Owning assignment scans reuse one runtime scratch allocation.  The
    /// caller receives the persistent `TokenList`; the source vector goes back
    /// to `scan_toks_spare` (bounded, cleared) instead of being freed.
    pub(crate) fn scan_toks_owned(&mut self, macro_def: bool, xpand: bool) -> TokenList {
        let work = std::mem::take(&mut self.scan_toks_spare);
        let list = self.scan_toks_with(macro_def, xpand, work);
        let tokens = TokenList::from_slice(&list);
        self.recycle_scan_toks_spare(list);
        tokens
    }

    /// Largest scan buffer kept between assignment scans.  The measured
    /// maximum definition body on the pinned real documents is 20,915 tokens
    /// (83.7 KiB at four bytes per token); one 32,768-slot buffer is at most
    /// 131,072 B and covers that maximum.  Larger scans drop their buffer.
    const SCAN_TOKS_SPARE_MAX_CAPACITY: usize = 32 * 1024;

    #[inline]
    pub(crate) fn take_scan_toks_buf(&mut self) -> Vec<Token> {
        let mut buf = std::mem::take(&mut self.scan_toks_spare);
        buf.clear();
        buf
    }

    #[inline]
    pub(crate) fn put_scan_toks_buf(&mut self, list: Vec<Token>) {
        self.recycle_scan_toks_spare(list);
    }

    fn recycle_scan_toks_spare(&mut self, mut list: Vec<Token>) {
        if list.capacity() == 0 || list.capacity() > Self::SCAN_TOKS_SPARE_MAX_CAPACITY {
            return;
        }
        list.clear();
        self.scan_toks_spare = list;
    }

    fn scan_toks_with(
        &mut self,
        macro_def: bool,
        xpand: bool,
        mut working: Vec<Token>,
    ) -> Vec<Token> {
        working.clear();
        if macro_def {
            self.scanner_status = DEFINING;
        } else {
            self.scanner_status = ABSORBING;
        }
        self.warning_index = self.cur_cs;
        // Nested scans save the outer diagnostic/working buffer here.  The
        // caller-supplied scratch is already cleared, so the field starts
        // empty exactly like the old fresh `Vec::new()`.
        let saved_scan_toks_head = std::mem::replace(&mut self.scan_toks_head, working);
        let mut hash_brace: Option<Token> = None;
        let mut t: u8 = 0;
        if macro_def {
            loop {
                self.get_token();
                if self.done {
                    self.scan_toks_head = saved_scan_toks_head;
                    return Vec::new();
                }
                if self.cur_tok.is_brace() {
                    self.scan_toks_head.push(Token::end_match());
                    if self.cur_cmd == RIGHT_BRACE {
                        self.print_err("Missing { inserted");
                        self.align_state += 1;
                        self.help(&[
                            "Where was the left brace? You said something like `\\def\\a}',",
                            "which I'm going to interpret as `\\def\\a{}'.",
                        ]);
                        self.error();
                        return std::mem::replace(&mut self.scan_toks_head, saved_scan_toks_head);
                    }
                    break;
                }
                if self.cur_cmd == MAC_PARAM {
                    let s = Token::match_marker(self.cur_chr as u8);
                    self.get_token();
                    if self.cur_tok.is_left_brace() {
                        hash_brace = Some(self.cur_tok);
                        self.scan_toks_head.push(self.cur_tok);
                        self.scan_toks_head.push(Token::end_match());
                        break;
                    }
                    if t == 9 {
                        self.print_err("You already have nine parameters");
                        self.help(&[
                            "I'm going to ignore the # sign you just used,",
                            "as well as the token that followed it.",
                        ]);
                        self.error();
                        continue;
                    } else {
                        t += 1;
                        if self.cur_tok != Token::other(b'0' + t) {
                            self.print_err("Parameters must be numbered consecutively");
                            self.help(&[
                                "I've inserted the digit you should have used after the #.",
                                "Type `1' to delete what you did use.",
                            ]);
                            self.back_error();
                        }
                        self.cur_tok = s;
                    }
                }
                self.scan_toks_head.push(self.cur_tok);
            }
        } else {
            self.scan_left_brace();
        }
        // §474: scan and build the body.
        let mut unbalance: i32 = 1;
        'body: loop {
            if xpand {
                loop {
                    if self.primitive_payload.is_some() {
                        self.clear_primitive_payload();
                    }
                    if self.scan_toks_fast::<true>(macro_def, &mut unbalance) {
                        break 'body;
                    }
                    if self.done {
                        self.scan_toks_head = saved_scan_toks_head;
                        return Vec::new();
                    }
                    let tok = self.try_get_next_fast();
                    if tok.is_none() {
                        self.get_next_slow();
                    }
                    if self.done {
                        self.scan_toks_head = saved_scan_toks_head;
                        return Vec::new();
                    }
                    // etex.ch §27.478: protected macros are not expanded
                    // when an expanded token list is built.
                    if self.cur_cmd >= CALL
                        && self.cur_cs != CsId::NONE
                        && self.eqtb.fast[self.cur_cs.0 as usize].is_protected()
                    {
                        self.cur_cmd = RELAX;
                        self.cur_chr = NO_EXPAND_FLAG;
                    }
                    if self.cur_cmd <= MAX_COMMAND {
                        self.cur_tok = tok.unwrap_or_else(|| self.pack_current_token());
                        break;
                    }
                    if self.cur_cmd != THE {
                        self.expand();
                        if self.done {
                            self.scan_toks_head = saved_scan_toks_head;
                            return Vec::new();
                        }
                    } else if self.cur_chr == 1 {
                        let mut buf = self.take_scan_toks_buf();
                        self.scan_general_text_into(&mut buf);
                        if self.done {
                            self.put_scan_toks_buf(buf);
                            self.scan_toks_head = saved_scan_toks_head;
                            return Vec::new();
                        }
                        self.scan_toks_head.extend_from_slice(&buf);
                        self.put_scan_toks_buf(buf);
                    } else {
                        let toks = self.the_toks();
                        self.scan_toks_head.extend_from_slice(toks.as_slice());
                    }
                }
            } else {
                if self.primitive_payload.is_some() {
                    self.clear_primitive_payload();
                }
                if self.scan_toks_fast::<false>(macro_def, &mut unbalance) {
                    break;
                }
                if self.done {
                    self.scan_toks_head = saved_scan_toks_head;
                    return Vec::new();
                }
                self.get_token();
                if self.done {
                    self.scan_toks_head = saved_scan_toks_head;
                    return Vec::new();
                }
            }
            if self.cur_tok.is_brace() {
                if self.cur_cmd < RIGHT_BRACE {
                    unbalance += 1;
                } else {
                    unbalance -= 1;
                    if unbalance == 0 {
                        break;
                    }
                }
            } else if self.cur_cmd == MAC_PARAM && macro_def {
                let s = self.cur_tok;
                if xpand {
                    self.get_x_token();
                } else {
                    self.get_token();
                }
                if self.cur_cmd != MAC_PARAM {
                    let d = self.cur_tok.other_byte();
                    if d.is_none() || d == Some(b'0') || d.unwrap() > b'0' + t {
                        self.print_err("Illegal parameter number in definition of ");
                        self.sprint_cs(self.warning_index);
                        self.help(&[
                            "You meant to type ## instead of #, right?",
                            "Or maybe a } was forgotten somewhere earlier, and things",
                            "are all screwed up? I'm going to assume that you meant ##.",
                        ]);
                        self.back_error();
                        self.cur_tok = s;
                    } else {
                        self.cur_tok = Token::param((self.cur_chr - b'0' as i32) as u8);
                    }
                }
            }
            self.scan_toks_head.push(self.cur_tok);
        }
        self.scanner_status = crate::NORMAL;
        if let Some(h) = hash_brace {
            self.scan_toks_head.push(h);
        }
        std::mem::replace(&mut self.scan_toks_head, saved_scan_toks_head)
    }

    /// Fast token-list scanner for balanced token lists (`scan_toks_with` and
    /// `scan_general_text_into`): copies contiguous plain token runs straight
    /// from the active `List`/`Param` slice into `out` until the closing `}`
    /// balances (`return true`) or a special/expandable token requires the
    /// general loop (`return false`).
    fn scan_toks_fast<const XPAND: bool>(&mut self, macro_def: bool, unbalance: &mut i32) -> bool {
        loop {
            let state = &mut self.state;
            let lvl = state.input_stack.last_mut().expect("input stack never empty");
            if lvl.state != crate::LexState::TokenList {
                return false;
            }
            let (slice, base, end) = match &lvl.source {
                crate::TokenSource::List(list) => (list.as_slice(), 0usize, list.len()),
                crate::TokenSource::Param { start, end } => {
                    let s = *start as usize;
                    let e = (*end as usize).min(state.param_tokens.len());
                    if s <= e {
                        (&state.param_tokens[..], s, e)
                    } else {
                        return false;
                    }
                }
                _ => return false,
            };
            let mut idx = base + lvl.loc;
            if idx < end {
                let run_start = idx;
                let fast = &state.eqtb.fast;
                let mut align_state = state.align_state;
                let mut unbal = *unbalance;
                while idx < end {
                    let t = slice[idx];
                    let raw = t.raw();
                    if raw >= CS_TOKEN_FLAG {
                        let cs_idx = (raw - CS_TOKEN_FLAG) as usize;
                        let cmd = fast[cs_idx].cmd;
                        let ok = if XPAND {
                            cmd <= MAX_COMMAND
                                && cs_idx != 0
                                && !(macro_def && cmd == MAC_PARAM)
                                && (align_state != 0 || cmd.wrapping_sub(TAB_MARK) > 1)
                        } else {
                            cmd < OUTER_CALL
                                && !(macro_def && cmd == MAC_PARAM)
                                && (align_state != 0 || cmd.wrapping_sub(TAB_MARK) > 1)
                        };
                        if ok {
                            idx += 1;
                        } else {
                            self.scan_toks_head.extend_from_slice(&slice[run_start..idx]);
                            lvl.loc = idx - base;
                            state.align_state = align_state;
                            *unbalance = unbal;
                            return false;
                        }
                    } else {
                        let cat = (raw >> 8) as u16;
                        if cat.wrapping_sub(SUP_MARK) <= (OTHER_CHAR - SUP_MARK) {
                            idx += 1;
                        } else if cat == MAC_PARAM {
                            if macro_def {
                                self.scan_toks_head.extend_from_slice(&slice[run_start..idx]);
                                lvl.loc = idx - base;
                                state.align_state = align_state;
                                *unbalance = unbal;
                                return false;
                            }
                            idx += 1;
                        } else if cat == LEFT_BRACE {
                            align_state += 1;
                            unbal += 1;
                            idx += 1;
                        } else if cat == RIGHT_BRACE {
                            align_state -= 1;
                            unbal -= 1;
                            if unbal == 0 {
                                self.scan_toks_head.extend_from_slice(&slice[run_start..idx]);
                                lvl.loc = (idx + 1) - base;
                                state.align_state = align_state;
                                state.cur_cs = CsId::NONE;
                                state.cur_cmd = RIGHT_BRACE;
                                state.cur_chr = (raw & 0xff) as i32;
                                state.cur_tok = t;
                                *unbalance = 0;
                                return true;
                            }
                            idx += 1;
                        } else if cat == MATH_SHIFT
                            || (cat == TAB_MARK && align_state != 0)
                            || cat == ESCAPE
                            || cat == INVALID_CHAR
                        {
                            idx += 1;
                        } else {
                            self.scan_toks_head.extend_from_slice(&slice[run_start..idx]);
                            lvl.loc = idx - base;
                            state.align_state = align_state;
                            *unbalance = unbal;
                            return false;
                        }
                    }
                }
                self.scan_toks_head.extend_from_slice(&slice[run_start..end]);
                lvl.loc = end - base;
                state.align_state = align_state;
                *unbalance = unbal;
            }
            if !self.state.pop_exhausted_token_list_fast() {
                self.end_token_list();
                if self.done {
                    return false;
                }
            }
        }
    }

    /// Fast balanced token-list scanner into an arbitrary caller buffer `out`
    /// (used by `scan_general_text_into`).
    pub(crate) fn scan_balanced_tokens_fast(
        &mut self,
        macro_def: bool,
        unbalance: &mut i32,
        out: &mut Vec<Token>,
    ) -> bool {
        loop {
            let state = &mut self.state;
            let lvl = state.input_stack.last_mut().expect("input stack never empty");
            if lvl.state != crate::LexState::TokenList {
                return false;
            }
            let (slice, base, end) = match &lvl.source {
                crate::TokenSource::List(list) => (list.as_slice(), 0usize, list.len()),
                crate::TokenSource::Param { start, end } => {
                    let s = *start as usize;
                    let e = (*end as usize).min(state.param_tokens.len());
                    if s <= e {
                        (&state.param_tokens[..], s, e)
                    } else {
                        return false;
                    }
                }
                _ => return false,
            };
            let mut idx = base + lvl.loc;
            if idx < end {
                let run_start = idx;
                let fast = &state.eqtb.fast;
                let mut align_state = state.align_state;
                let mut unbal = *unbalance;
                while idx < end {
                    let t = slice[idx];
                    let raw = t.raw();
                    if raw >= CS_TOKEN_FLAG {
                        let cs_idx = (raw - CS_TOKEN_FLAG) as usize;
                        let cmd = fast[cs_idx].cmd;
                        if cmd < OUTER_CALL
                            && !(macro_def && cmd == MAC_PARAM)
                            && (align_state != 0 || cmd.wrapping_sub(TAB_MARK) > 1)
                        {
                            idx += 1;
                        } else {
                            out.extend_from_slice(&slice[run_start..idx]);
                            lvl.loc = idx - base;
                            state.align_state = align_state;
                            *unbalance = unbal;
                            return false;
                        }
                    } else {
                        let cat = (raw >> 8) as u16;
                        if cat.wrapping_sub(SUP_MARK) <= (OTHER_CHAR - SUP_MARK) {
                            idx += 1;
                        } else if cat == MAC_PARAM {
                            if macro_def {
                                out.extend_from_slice(&slice[run_start..idx]);
                                lvl.loc = idx - base;
                                state.align_state = align_state;
                                *unbalance = unbal;
                                return false;
                            }
                            idx += 1;
                        } else if cat == LEFT_BRACE {
                            align_state += 1;
                            unbal += 1;
                            idx += 1;
                        } else if cat == RIGHT_BRACE {
                            align_state -= 1;
                            unbal -= 1;
                            if unbal == 0 {
                                out.extend_from_slice(&slice[run_start..idx]);
                                lvl.loc = (idx + 1) - base;
                                state.align_state = align_state;
                                state.cur_cs = CsId::NONE;
                                state.cur_cmd = RIGHT_BRACE;
                                state.cur_chr = (raw & 0xff) as i32;
                                state.cur_tok = t;
                                *unbalance = 0;
                                return true;
                            }
                            idx += 1;
                        } else if cat == MATH_SHIFT
                            || (cat == TAB_MARK && align_state != 0)
                            || cat == ESCAPE
                            || cat == INVALID_CHAR
                        {
                            idx += 1;
                        } else {
                            out.extend_from_slice(&slice[run_start..idx]);
                            lvl.loc = idx - base;
                            state.align_state = align_state;
                            *unbalance = unbal;
                            return false;
                        }
                    }
                }
                out.extend_from_slice(&slice[run_start..end]);
                lvl.loc = end - base;
                state.align_state = align_state;
                *unbalance = unbal;
            }
            if !self.state.pop_exhausted_token_list_fast() {
                self.end_token_list();
                if self.done {
                    return false;
                }
            }
        }
    }

    // §510: get_r_token.
    pub fn get_r_token(&mut self) {
        loop {
            loop {
                self.get_token();
                if !self.cur_tok.is_space() {
                    break;
                }
            }
            if self.cur_cs == CsId::NONE
                || self.cur_cs.0 as usize == UNDEFINED_CONTROL_SEQUENCE
                || self.cur_cs.0 as usize >= self.eqtb.meanings.len()
            {
                self.print_err("Missing control sequence inserted");
                self.help(&[
                    "Please don't say `\\def cs{...}', say `\\def\\cs{...}'.",
                    "I've inserted an inaccessible control sequence so that your",
                    "definition will be completed without mixing me up too badly.",
                    "You can recover graciously from this error, if you're",
                    "careful; see exercise 27.2 in The TeXbook.",
                ]);
                if self.cur_cs == CsId::NONE {
                    self.back_input();
                }
                self.cur_tok = Token::cs(CsId(FROZEN_PROTECTION as u32));
                self.ins_error();
                continue;
            }
            return;
        }
    }

    pub fn scan_normal_dimen(&mut self) {
        self.scan_dimen(false, false, false);
    }

    /// §461-463: scan a glue specification.  The width is scanned by
    /// `scan_dimen`; `plus`/`minus` add a stretch/shrink component with its
    /// order of infinity.  Sets `cur_val` to a `Glue`/`MuGlue` value.
    pub fn scan_glue(&mut self, level: ValueLevel) -> GlueSpec {
        let mu = level == ValueLevel::MuGlue;
        let mut negative = false;
        loop {
            loop {
                self.get_x_token();
                if self.cur_cmd != SPACER {
                    break;
                }
            }
            if self.cur_tok.is_other(b'-') {
                negative = !negative;
                self.cur_tok = Token::other(b'+');
            }
            if !self.cur_tok.is_other(b'+') {
                break;
            }
        }
        if self.cur_cmd >= MIN_INTERNAL && self.cur_cmd <= MAX_INTERNAL {
            self.scan_something_internal(level, negative);
            if self.cur_val.level() >= ValueLevel::Glue {
                if self.cur_val.level() != level {
                    self.mu_error();
                }
                return self.cur_val.glue_spec().unwrap_or_default();
            }
            if self.cur_val.level() == ValueLevel::Int {
                self.scan_dimen(mu, false, true);
            } else if level == ValueLevel::MuGlue {
                self.mu_error();
            }
        } else {
            self.back_input();
            self.scan_dimen(mu, false, false);
            if negative {
                self.cur_val.negate();
            }
        }
        let width = self.cur_val.int();
        let mut spec = GlueSpec {
            width,
            ..GlueSpec::default()
        };
        if self.scan_keyword("plus") {
            self.scan_dimen(mu, true, false);
            spec.stretch = self.cur_val.int();
            spec.stretch_order = self.cur_order;
        }
        if self.scan_keyword("minus") {
            self.scan_dimen(mu, true, false);
            spec.shrink = self.cur_val.int();
            spec.shrink_order = self.cur_order;
        }
        self.cur_val = if mu {
            ScannedValue::MuGlue(spec)
        } else {
            ScannedValue::Glue(spec)
        };
        spec
    }

    fn mu_error(&mut self) {
        self.print_err("Incompatible glue units");
        self.help(&["I'm going to assume that 1mu=1pt when they're mixed."]);
        self.error();
    }

    /// §448-461: scan a dimension, optionally with mu units or infinite units.
    pub fn scan_dimen(&mut self, mu: bool, inf: bool, shortcut: bool) {
        let mut f: i64 = 0;
        let mut arith_error = false;
        self.cur_order = 0;
        let mut negative = false;
        let mut val: i32 = self.cur_val.int();
        if !shortcut {
            loop {
                loop {
                    self.get_x_token();
                    if self.cur_cmd != SPACER {
                        break;
                    }
                }
                if self.cur_tok.is_other(b'-') {
                    negative = !negative;
                    self.cur_tok = Token::other(b'+');
                }
                if !self.cur_tok.is_other(b'+') {
                    break;
                }
            }
            if self.cur_cmd >= MIN_INTERNAL && self.cur_cmd <= MAX_INTERNAL {
                if mu {
                    self.scan_something_internal(ValueLevel::MuGlue, false);
                    match &self.cur_val {
                        ScannedValue::MuGlue(spec) => {
                            self.cur_val = ScannedValue::Dimen(spec.width);
                            self.attach_sign(negative, arith_error);
                            return;
                        }
                        ScannedValue::Glue(spec) => {
                            self.cur_val = ScannedValue::Dimen(spec.width);
                            self.mu_error();
                        }
                        ScannedValue::Dimen(_) => self.mu_error(),
                        _ => {}
                    }
                    val = self.cur_val.int();
                } else {
                    self.scan_something_internal(ValueLevel::Dimen, false);
                    if matches!(self.cur_val, ScannedValue::Dimen(_)) {
                        self.attach_sign(negative, arith_error);
                        return;
                    }
                    val = self.cur_val.int();
                }
            } else {
                self.back_input();
                if self.cur_tok.is_other(b',') {
                    self.cur_tok = Token::other(b'.');
                }
                if !self.cur_tok.is_other(b'.') {
                    self.scan_int();
                    val = self.cur_val.int();
                } else {
                    self.radix = 10;
                    val = 0;
                }
                if self.cur_tok.is_other(b',') {
                    self.cur_tok = Token::other(b'.');
                }
                if self.radix == 10 && self.cur_tok.is_other(b'.') {
                    f = self.scan_decimal_fraction();
                }
            }
        }
        if val < 0 {
            negative = !negative;
            val = -val;
        }

        // §456: units.  First the infinite ones when allowed.
        if inf && self.scan_keyword("fil") {
            self.cur_order = 1;
            while self.scan_keyword("l") {
                if self.cur_order == 3 {
                    self.print_err("Illegal unit of measure (");
                    self.print_str("replaced by filll)");
                    self.help(&["I dddon't go any higher than filll."]);
                    self.error();
                } else {
                    self.cur_order += 1;
                }
            }
            self.cur_val = ScannedValue::Int(val);
            self.attach_fraction(&mut f, &mut arith_error);
            // §456: an `fil` unit falls through to `done`, the optional
            // space and the sign, exactly like the other units.
            self.scan_optional_space();
            self.attach_sign(negative, arith_error);
        } else {
            // §457: an internal dimension may follow the number.
            let save_cur_val = val;
            loop {
                self.get_x_token();
                if self.cur_cmd != SPACER {
                    break;
                }
            }
            if self.cur_cmd >= MIN_INTERNAL && self.cur_cmd <= MAX_INTERNAL {
                let v = if mu {
                    self.scan_something_internal(ValueLevel::MuGlue, false);
                    match &self.cur_val {
                        ScannedValue::MuGlue(spec) => spec.width,
                        ScannedValue::Glue(spec) => {
                            let w = spec.width;
                            self.mu_error();
                            w
                        }
                        _ => {
                            self.mu_error();
                            self.cur_val.int()
                        }
                    }
                } else {
                    self.scan_something_internal(ValueLevel::Dimen, false);
                    self.cur_val.int()
                };
                let frac = xn_over_d(v, f as i32, 65536, &mut arith_error);
                let result = nx_plus_y(save_cur_val, v, frac.0, &mut arith_error);
                self.cur_val = ScannedValue::Dimen(result);
                self.attach_sign(negative, arith_error);
                return;
            }
            self.back_input();

            // §458: em and ex.
            let mut internal_v: Option<i32> = None;
            if !mu {
                if self.scan_keyword("em") {
                    internal_v = Some(self.quad());
                } else if self.scan_keyword("ex") {
                    internal_v = Some(self.x_height());
                } else if self.scan_keyword("px") {
                    // pdfTeX `pdf_px_dimen` unit (`pdftex.web:10532-10537`).
                    internal_v = Some(self.eqtb.dimen_par(crate::eqtb::PDF_PX_DIMEN_CODE));
                }
            }
            if let Some(v) = internal_v {
                let frac = xn_over_d(v, f as i32, 65536, &mut arith_error);
                let result = nx_plus_y(save_cur_val, v, frac.0, &mut arith_error);
                self.cur_val = ScannedValue::Dimen(result);
                self.scan_optional_space();
                self.attach_sign(negative, arith_error);
                return;
            }

            // §459: mu units.
            if mu {
                if self.scan_keyword("mu") {
                    self.cur_val = ScannedValue::Int(val);
                    self.attach_fraction(&mut f, &mut arith_error);
                } else {
                    self.print_err("Illegal unit of measure (");
                    self.print_str("mu inserted)");
                    self.help(&[
                        "The unit of measurement in math glue must be mu.",
                        "To recover gracefully from this error, it's best to",
                        "delete the erroneous units; e.g., type `2' to delete",
                        "two letters. (See Chapter 27 of The TeXbook.)",
                    ]);
                    self.error();
                    self.cur_val = ScannedValue::Int(val);
                    self.attach_fraction(&mut f, &mut arith_error);
                }
                // §456-459: `mu` units reach `attach_fraction`, then the
                // common `done` path scans an optional space and applies the
                // sign.  (scan_glue negates only its outer width; plus/minus
                // components take their own sign here.)
                self.scan_optional_space();
                self.attach_sign(negative, arith_error);
            } else {
                // §460: true and the ordinary units.
                if self.scan_keyword("true") {
                    self.cur_val = ScannedValue::Int(val);
                    self.prepare_mag(&mut f, &mut arith_error);
                    val = self.cur_val.int();
                }
                if self.scan_keyword("pt") {
                    self.cur_val = ScannedValue::Int(val);
                    self.attach_fraction(&mut f, &mut arith_error);
                } else {
                    let mut num: i64 = 1;
                    let mut denom: i64 = 1;
                    let mut sp = false;
                    if self.scan_keyword("in") {
                        num = 7227;
                        denom = 100;
                    } else if self.scan_keyword("pc") {
                        num = 12;
                    } else if self.scan_keyword("cm") {
                        num = 7227;
                        denom = 254;
                    } else if self.scan_keyword("mm") {
                        num = 7227;
                        denom = 2540;
                    } else if self.scan_keyword("bp") {
                        num = 7227;
                        denom = 7200;
                    } else if self.scan_keyword("dd") {
                        num = 1238;
                        denom = 1157;
                    } else if self.scan_keyword("cc") {
                        num = 14856;
                        denom = 1157;
                    } else if self.scan_keyword("nd") {
                        num = 685;
                        denom = 642;
                    } else if self.scan_keyword("nc") {
                        num = 1370;
                        denom = 107;
                    } else if self.scan_keyword("sp") {
                        sp = true;
                    } else {
                        self.print_err("Illegal unit of measure (");
                        self.print_str("pt inserted)");
                        self.help(&[
                            "Dimensions can be in units of em, ex, in, pt, pc,",
                            "cm, mm, dd, cc, nd, nc, bp, or sp; but yours is a new one!",
                            "I'll assume that you meant to say pt, for printer's points.",
                            "To recover gracefully from this error, it's best to",
                            "delete the erroneous units; e.g., type `2' to delete",
                            "two letters. (See Chapter 27 of The TeXbook.)",
                        ]);
                        self.error();
                    }
                    if sp {
                        // scaled points: the fraction is discarded (§461).
                        self.cur_val = ScannedValue::Int(val);
                    } else {
                        let (q, rem) = xn_over_d(val, num as i32, denom as i32, &mut arith_error);
                        val = q;
                        let mut f2 = (num * f + 65536 * rem as i64) / denom;
                        val += (f2 / 65536) as i32;
                        f2 %= 65536;
                        f = f2;
                        self.cur_val = ScannedValue::Int(val);
                        self.attach_fraction(&mut f, &mut arith_error);
                    }
                }
                self.scan_optional_space();
                self.attach_sign(negative, arith_error);
            }
        }
    }

    fn attach_fraction(&mut self, f: &mut i64, arith_error: &mut bool) {
        let v = self.cur_val.int();
        // pdftex.web scan_dimen, attach_fraction: @'40000 is octal.
        if v >= 0o40000 {
            *arith_error = true;
        } else {
            self.cur_val = ScannedValue::Dimen((v as i64 * 65536 + *f) as i32);
        }
    }

    fn attach_sign(&mut self, negative: bool, arith_error: bool) {
        let mut v = self.cur_val.int();
        if arith_error || v.unsigned_abs() >= 0x4000_0000 {
            self.print_err("Dimension too large");
            self.help(&[
                "I can't work with sizes bigger than about 19 feet.",
                "Continue and I'll use the largest value I can.",
            ]);
            self.error();
            v = 0x3FFF_FFFF;
        }
        if negative {
            v = -v;
        }
        self.cur_val = ScannedValue::Dimen(v);
    }

    fn prepare_mag(&mut self, f: &mut i64, arith_error: &mut bool) {
        // §618: the magnification is frozen the first time it is actually
        // used; later \mag assignments are not honoured.
        if self.mag_set > 0 && self.eqtb.int_par(MAG_CODE) != self.mag_set {
            self.print_err("Incompatible magnification (");
            self.print_int(self.eqtb.int_par(MAG_CODE));
            self.print_str(");");
            self.print_nl(" the previous value will be retained");
            self.help(&[
                "I can handle only one magnification ratio per job. So I've",
                "reverted to the magnification you used earlier on this run.",
            ]);
            let mag_set = self.mag_set;
            self.int_error(mag_set);
            self.assign_int_par(MAG_CODE, mag_set, true);
        }
        let mag = self.eqtb.int_par(MAG_CODE);
        if mag <= 0 || mag > 32768 {
            self.print_err("Illegal magnification has been changed to 1000");
            self.help(&["The magnification ratio must be between 1 and 32768."]);
            self.int_error(mag);
            self.assign_int_par(MAG_CODE, 1000, true);
        }
        let mag = self.eqtb.int_par(MAG_CODE);
        self.mag_set = mag;
        if mag != 1000 {
            let (q, rem) = xn_over_d(self.cur_val.int(), 1000, mag, arith_error);
            self.cur_val = ScannedValue::Int(q);
            let mut f2 = (1000 * *f + 65536 * rem as i64) / mag as i64;
            let q2 = self.cur_val.int() + (f2 / 65536) as i32;
            self.cur_val = ScannedValue::Int(q2);
            f2 %= 65536;
            *f = f2;
        }
    }

    fn scan_decimal_fraction(&mut self) -> i64 {
        self.get_token(); // discard the backed-up decimal point
        let mut digits: Vec<i32> = Vec::new();
        loop {
            self.get_x_token();
            let Some(d) = token_digit(self.cur_tok, 10) else {
                break;
            };
            if digits.len() < 17 {
                digits.push(d);
            }
        }
        let mut a: i64 = 0;
        for d in digits.iter().rev() {
            a = (a + (*d as i64) * 131072) / 10;
        }
        if self.cur_cmd != SPACER {
            self.back_input();
        }
        (a + 1) / 2
    }
}

/// Scanners are called by the command handlers; they register no primitives.
pub fn register(_r: &mut crate::registry::Registry) {}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Vm;
    use crate::cmd::BATCH_MODE;

    fn vm_with_input(tokens: Vec<Token>) -> Vm {
        let mut vm = Vm::new(BATCH_MODE, true).expect("test startup environment");
        vm.begin_token_list(TokenList::new(tokens), 0);
        vm
    }

    /// A test-only expandable command whose handler starts a nested
    /// `scan_toks` on the following braced text.  If `scan_toks` used shared
    /// state, the inner scan would clobber the outer list.
    fn nested_scan_handler(vm: &mut Vm) {
        let inner = vm.scan_toks(false, false);
        assert_eq!(inner, vec![Token::other(b'i')]);
    }

    #[test]
    fn scan_toks_nested_scans_keep_their_own_list() {
        let mut vm = Vm::new(BATCH_MODE, true).expect("test startup environment");
        vm.primitive("nested", crate::cmd::TOP_BOT_MARK, 0);
        let cs = vm.id_lookup(b"nested");
        {
            let mut r = crate::registry::Registry::new(&mut vm.state.eqtb, &mut vm.handlers);
            r.expand_handler(crate::cmd::TOP_BOT_MARK, nested_scan_handler);
        }
        vm.begin_token_list(
            TokenList::new(vec![
                Token::left_brace(),
                Token::other(b'a'),
                Token::cs(cs),
                Token::left_brace(),
                Token::other(b'i'),
                Token::right_brace(),
                Token::other(b'b'),
                Token::right_brace(),
            ]),
            0,
        );
        let outer = vm.scan_toks(false, true);
        assert_eq!(outer, vec![Token::other(b'a'), Token::other(b'b')]);
    }

    /// `scan_toks` keeps its result in a local vector.  Two scans therefore
    /// own independent lists.
    #[test]
    fn scan_toks_returns_owned_lists() {
        let mut vm = vm_with_input(vec![
            Token::left_brace(),
            Token::other(b'a'),
            Token::other(b'b'),
            Token::right_brace(),
        ]);
        let first = vm.scan_toks(false, false);
        assert_eq!(first.len(), 2);
        assert_eq!(first[0], Token::other(b'a'));

        vm.begin_token_list(
            TokenList::new(vec![
                Token::left_brace(),
                Token::other(b'c'),
                Token::right_brace(),
            ]),
            0,
        );
        let second = vm.scan_toks(false, false);
        assert_eq!(second.len(), 1);
        assert_eq!(second[0], Token::other(b'c'));
        assert_eq!(first[1], Token::other(b'b'));
    }

    /// The owning assignment entry returns the same tokens as the public
    /// wrapper and leaves its cleared source vector as reusable capacity; the
    /// second scan reuses that allocation.
    #[test]
    fn owned_scan_reuses_spare_and_preserves_tokens() {
        let mut vm = vm_with_input(vec![
            Token::left_brace(),
            Token::other(b'a'),
            Token::other(b'b'),
            Token::right_brace(),
        ]);
        let first = vm.scan_toks_owned(false, false);
        assert_eq!(first.as_slice(), &[Token::other(b'a'), Token::other(b'b')]);
        assert!(vm.scan_toks_head.is_empty());
        assert_eq!(vm.scan_toks_spare.len(), 0);
        let spare_ptr = vm.scan_toks_spare.as_ptr();

        vm.begin_token_list(
            TokenList::new(vec![
                Token::left_brace(),
                Token::other(b'c'),
                Token::right_brace(),
            ]),
            0,
        );
        let second = vm.scan_toks_owned(false, false);
        assert_eq!(second.as_slice(), &[Token::other(b'c')]);
        assert!(vm.scan_toks_head.is_empty());
        assert_eq!(vm.scan_toks_spare.as_ptr(), spare_ptr);
    }

    /// An owning scan can itself run an owning scan through expansion.  The
    /// inner call sees an empty spare and cannot share or clobber the outer
    /// working buffer; the outer result is complete.
    #[test]
    fn owned_scan_nested_owned_scan_keeps_outer_list() {
        fn nested_owned(vm: &mut Vm) {
            let inner = vm.scan_toks_owned(false, false);
            assert_eq!(inner.as_slice(), &[Token::other(b'i')]);
        }
        let mut vm = Vm::new(BATCH_MODE, true).expect("test startup environment");
        vm.primitive("nestedowned", crate::cmd::TOP_BOT_MARK, 0);
        let cs = vm.id_lookup(b"nestedowned");
        {
            let mut r = crate::registry::Registry::new(&mut vm.state.eqtb, &mut vm.handlers);
            r.expand_handler(crate::cmd::TOP_BOT_MARK, nested_owned);
        }
        vm.begin_token_list(
            TokenList::new(vec![
                Token::left_brace(),
                Token::other(b'a'),
                Token::cs(cs),
                Token::left_brace(),
                Token::other(b'i'),
                Token::right_brace(),
                Token::other(b'b'),
                Token::right_brace(),
            ]),
            0,
        );
        let outer = vm.scan_toks_owned(false, true);
        assert_eq!(outer.as_slice(), &[Token::other(b'a'), Token::other(b'b')]);
        assert!(vm.scan_toks_head.is_empty());
    }

    /// Early `done` still returns the empty list and restores the outer
    /// buffer; no stale finished buffer is left in the diagnostic field.
    #[test]
    fn owned_scan_done_returns_empty_and_restores_head() {
        let mut vm = vm_with_input(vec![Token::other(b'a')]);
        vm.done = true;
        let list = vm.scan_toks_owned(true, false);
        assert!(list.is_empty());
        assert!(vm.scan_toks_head.is_empty());
        assert!(vm.scan_toks_spare.is_empty());
    }

    /// Retention is bounded: the exact cap is kept, one slot above it is
    /// dropped.  Neither case changes token or scanner state.
    #[test]
    fn owned_scan_spare_retention_is_bounded() {
        let mut vm = Vm::new(BATCH_MODE, true).expect("test startup environment");
        let cap = Vm::SCAN_TOKS_SPARE_MAX_CAPACITY;
        let mut at_cap = Vec::with_capacity(cap);
        at_cap.push(Token::other(b'x'));
        vm.recycle_scan_toks_spare(at_cap);
        assert_eq!(vm.scan_toks_spare.capacity(), cap);
        assert!(vm.scan_toks_spare.is_empty());

        let over = Vec::with_capacity(cap + 1);
        vm.recycle_scan_toks_spare(over);
        assert_eq!(vm.scan_toks_spare.capacity(), cap);
    }
}
