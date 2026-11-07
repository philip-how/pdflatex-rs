//! Basic scanners (`tex.web` §403-486).

use crate::cmd::*;
use crate::eqtb::*;
use crate::ids::*;
use crate::token::BACKED_UP;
use crate::token::*;
use crate::{ABSORBING, DEFINING, Vm};

pub const INT_VAL: u8 = 0;
pub const DIMEN_VAL: u8 = 1;
pub const GLUE_VAL: u8 = 2;
pub const MU_VAL: u8 = 3;
pub const IDENT_VAL: u8 = 4;
pub const TOK_VAL: u8 = 5;

pub const INFINITY: i32 = 0x7FFF_FFFF;

fn token_digit(t: Token, radix: i32) -> Option<i32> {
    if let Some(b) = t.other_byte() {
        if b.is_ascii_digit() {
            let d = (b - b'0') as i32;
            if d < radix {
                return Some(d);
            }
        }
        if radix == 16 {
            if (b'a'..=b'f').contains(&b) {
                return Some((b - b'a') as i32 + 10);
            }
        }
    }
    if radix == 16 {
        if let Some((cat, b)) = t.as_char() {
            if cat == LETTER && (b'A'..=b'F').contains(&b) {
                return Some((b - b'A') as i32 + 10);
            }
        }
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
        let list = TokenList::new(tokens);
        self.begin_token_list(list, BACKED_UP);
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
        if self.cur_tok.is_other(b'`') {
            self.scan_alpha_constant();
        } else if self.cur_cmd >= MIN_INTERNAL && self.cur_cmd <= MAX_INTERNAL {
            self.scan_something_internal(INT_VAL, false);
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
            self.cur_val = 0;
            loop {
                let Some(d) = token_digit(self.cur_tok, radix) else {
                    break;
                };
                vacuous = false;
                if self.cur_val >= m && (self.cur_val > m || d > 7 || radix != 10) {
                    if ok_so_far {
                        self.print_err("Number too big");
                        self.help(&[
                            "I can only go up to 2147483647='17777777777=\"7FFFFFFF,",
                            "so I'm using that number instead of yours.",
                        ]);
                        self.error();
                        self.cur_val = INFINITY;
                        ok_so_far = false;
                    }
                } else {
                    self.cur_val = self.cur_val * radix + d;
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
            self.cur_val = -self.cur_val;
        }
        self.cur_val_level = INT_VAL;
    }

    fn scan_alpha_constant(&mut self) {
        self.get_token();
        let val = if let Some(cs) = self.cur_tok.cs_id() {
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
        self.cur_val = val;
        if self.cur_val > 255 {
            self.print_err("Improper alphabetic constant");
            self.help(&[
                "A one-character control sequence belongs after a ` mark.",
                "So I'm essentially inserting \\0 here.",
            ]);
            self.cur_val = b'0' as i32;
            self.back_error();
        } else {
            self.scan_optional_space();
        }
    }

    pub fn scan_optional_space(&mut self) {
        self.get_x_token();
        if self.cur_cmd != SPACER {
            self.back_input();
        }
    }

    pub fn scan_char_num(&mut self) {
        self.scan_int();
        if self.cur_val < 0 || self.cur_val > 255 {
            self.print_err("Bad character code");
            self.help(&[
                "A character number must be between 0 and 255.",
                "I changed this one to zero.",
            ]);
            let v = self.cur_val;
            self.int_error(v);
            self.cur_val = 0;
        }
    }

    pub fn scan_eight_bit_int(&mut self) {
        self.scan_int();
        if self.cur_val < 0 || self.cur_val > 255 {
            self.print_err("Bad register code");
            self.help(&[
                "A register number must be between 0 and 255.",
                "I changed this one to zero.",
            ]);
            let v = self.cur_val;
            self.int_error(v);
            self.cur_val = 0;
        }
    }

    /// e-TeX register numbers are addressable up to 32767 (§e-TeX 3.4).
    pub fn scan_register_num(&mut self) {
        self.scan_int();
        if self.cur_val < 0 || self.cur_val > MAX_REGISTER as i32 {
            self.print_err("Bad register code");
            self.help(&[
                "A register number must be between 0 and 32767.",
                "I changed this one to zero.",
            ]);
            let v = self.cur_val;
            self.int_error(v);
            self.cur_val = 0;
        }
    }

    pub fn scan_four_bit_int(&mut self) {
        self.scan_int();
        if self.cur_val < 0 || self.cur_val > 15 {
            self.print_err("Bad number");
            self.help(&[
                "Since I expected to read a number between 0 and 15,",
                "I changed this one to zero.",
            ]);
            let v = self.cur_val;
            self.int_error(v);
            self.cur_val = 0;
        }
    }

    pub fn scan_fifteen_bit_int(&mut self) {
        self.scan_int();
        if self.cur_val < 0 || self.cur_val > 0x7FFF {
            self.print_err("Bad mathchar");
            self.help(&[
                "A mathchar number must be between 0 and 32767.",
                "I changed this one to zero.",
            ]);
            let v = self.cur_val;
            self.int_error(v);
            self.cur_val = 0;
        }
    }

    // §462: scan_something_internal.
    pub fn scan_something_internal(&mut self, level: u8, negative: bool) {
        let payload = self.eqtb.payload(self.cur_cs).clone();
        match self.cur_cmd {
            DEF_CODE => {
                let kind = match payload {
                    Payload::Code(k) => k,
                    _ => CodeKind::Cat,
                };
                self.scan_char_num();
                self.cur_val = self.eqtb.code(kind, self.cur_val as u8);
                self.cur_val_level = INT_VAL;
            }
            TOKS_REGISTER | ASSIGN_TOKS => {
                if level != TOK_VAL {
                    self.print_err("Missing number, treated as zero");
                    self.help(&[
                        "A number should have been here; I inserted `0'.",
                        "(If you can't figure out why I needed to see a number,",
                        "look up `weird error' in the index to The TeXbook.)",
                    ]);
                    self.back_error();
                    self.cur_val = 0;
                    self.cur_val_level = DIMEN_VAL;
                } else if self.cur_cmd == TOKS_REGISTER {
                    self.scan_register_num();
                    self.cur_val_toks = self.eqtb.toks_regs.get(self.cur_val as u16);
                    self.cur_val = 0;
                    self.cur_val_level = TOK_VAL;
                } else {
                    self.cur_val_toks = match payload {
                        Payload::ToksParam(code) => self.eqtb.toks_par(code),
                        Payload::ToksReg(index) => self.eqtb.toks_regs.get(index),
                        _ => TokenList::default(),
                    };
                    self.cur_val = 0;
                    self.cur_val_level = TOK_VAL;
                }
            }
            ASSIGN_INT => {
                self.cur_val = match payload {
                    Payload::IntParam(code) => self.eqtb.int_par(code as usize),
                    Payload::IntReg(index) => self.eqtb.int_regs.get(index),
                    _ => 0,
                };
                self.cur_val_level = INT_VAL;
            }
            ASSIGN_DIMEN => {
                self.cur_val = match payload {
                    Payload::DimenParam(code) => self.eqtb.dimen_par(code as usize),
                    Payload::DimenReg(index) => self.eqtb.dimen_regs.get(index),
                    _ => 0,
                };
                self.cur_val_level = DIMEN_VAL;
            }
            ASSIGN_GLUE | ASSIGN_MU_GLUE => {
                self.cur_val = 0;
                self.cur_val_level = if self.cur_cmd == ASSIGN_MU_GLUE {
                    MU_VAL
                } else {
                    GLUE_VAL
                };
            }
            CHAR_GIVEN | MATH_GIVEN => {
                self.cur_val = match payload {
                    Payload::Char(v) => v,
                    _ => self.cur_chr,
                };
                self.cur_val_level = INT_VAL;
            }
            REGISTER => {
                let kind = match payload {
                    Payload::Register(k) => k,
                    _ => RegKind::Int,
                };
                self.scan_register_num();
                let n = self.cur_val as u16;
                match kind {
                    RegKind::Int => {
                        self.cur_val = self.eqtb.int_regs.get(n);
                        self.cur_val_level = INT_VAL;
                    }
                    RegKind::Dimen => {
                        self.cur_val = self.eqtb.dimen_regs.get(n);
                        self.cur_val_level = DIMEN_VAL;
                    }
                    RegKind::Glue => {
                        self.cur_val = 0;
                        self.cur_val_level = GLUE_VAL;
                    }
                    RegKind::MuGlue => {
                        self.cur_val = 0;
                        self.cur_val_level = MU_VAL;
                    }
                }
            }
            SET_AUX => {
                self.cur_val = if self.cur_chr == 0 { 1000 } else { -65536000 };
                self.cur_val_level = if self.cur_chr == 0 {
                    INT_VAL
                } else {
                    DIMEN_VAL
                };
            }
            LAST_ITEM => {
                self.cur_val = match self.cur_chr {
                    1 => self.eqtb.cur_level.get() as i32 - 1,
                    2 => self.eqtb.cur_group as i32,
                    _ => 0,
                };
                self.cur_val_level = INT_VAL;
            }
            SET_PREV_GRAF | SET_PAGE_INT => {
                self.cur_val = 0;
                self.cur_val_level = INT_VAL;
            }
            ASSIGN_FONT_DIMEN => {
                // §575: find_font_dimen, then fetch the parameter.
                let value = match self.find_font_dimen(false) {
                    Some((fi, pi)) => self.fonts[fi].params[pi],
                    None => 0,
                };
                self.cur_val = value;
                self.cur_val_level = DIMEN_VAL;
            }
            ASSIGN_FONT_INT => {
                // §575: hyphen_char / skew_char.  Save the modifier before
                // scanning, since the font identifier token overwrites it.
                let which = self.cur_chr;
                self.scan_font_ident();
                let fi = self.cur_val as usize;
                self.cur_val = if which == 0 {
                    self.fonts[fi].hyphen_char
                } else {
                    self.fonts[fi].skew_char
                };
                self.cur_val_level = INT_VAL;
            }
            SET_FONT | DEF_FONT | DEF_FAMILY => {
                // §462: back up the internal command token, then read a
                // font identifier; the result is an identifier value.
                self.back_input();
                self.scan_font_ident();
                self.cur_val_level = IDENT_VAL;
            }
            SET_PAGE_DIMEN => {
                self.cur_val = 0;
                self.cur_val_level = DIMEN_VAL;
            }
            _ => {
                self.print_err("You can't use `");
                self.print_cmd_chr(self.cur_cmd, self.cur_chr);
                self.print_str("' after ");
                self.print_esc("the");
                self.help(&["I'm forgetting what you said and using zero instead."]);
                self.error();
                if level != TOK_VAL {
                    self.cur_val = 0;
                    self.cur_val_level = DIMEN_VAL;
                } else {
                    self.cur_val = 0;
                    self.cur_val_level = INT_VAL;
                }
            }
        }
        while self.cur_val_level > level {
            self.cur_val_level -= 1;
        }
        if negative {
            self.cur_val = -self.cur_val;
        }
    }

    // §466: the_toks.
    pub fn the_toks(&mut self) -> TokenList {
        self.get_x_token();
        self.scan_something_internal(TOK_VAL, false);
        if self.cur_val_level >= IDENT_VAL {
            if self.cur_val_level == TOK_VAL {
                return std::mem::take(&mut self.cur_val_toks);
            }
            // §470: an identifier value becomes a token for the frozen font
            // identifier (its text is the most recent user name, §1258).
            let f = FontId(self.cur_val as u32);
            let name = self.font(f).id_text.clone();
            let cs = self.id_lookup(name.as_bytes());
            return TokenList::new(vec![Token::cs(cs)]);
        }
        let old = self.selector;
        self.selector = crate::NEW_STRING;
        self.string_buf.clear();
        match self.cur_val_level {
            INT_VAL => self.print_int(self.cur_val),
            DIMEN_VAL => {
                self.print_scaled(self.cur_val);
                self.print_str("pt");
            }
            GLUE_VAL => {
                self.print_str("0.0pt");
            }
            MU_VAL => {
                self.print_str("0.0mu");
            }
            _ => {}
        }
        self.selector = old;
        TokenList::new(self.str_toks())
    }

    fn str_toks(&mut self) -> Vec<Token> {
        let bytes = std::mem::take(&mut self.string_buf);
        bytes
            .into_iter()
            .map(|b| {
                if b == b' ' {
                    Token::space()
                } else {
                    Token::other(b)
                }
            })
            .collect()
    }

    pub fn ins_the_toks(&mut self) {
        let toks = self.the_toks();
        self.back_list(toks.as_slice().to_vec());
    }

    // §466: conv_toks.
    pub fn conv_toks(&mut self) {
        let c = self.cur_chr;
        let old = self.selector;
        match c {
            0 => {
                self.scan_int();
                self.selector = crate::NEW_STRING;
                self.string_buf.clear();
                self.print_int(self.cur_val);
            }
            1 => {
                self.scan_int();
                self.selector = crate::NEW_STRING;
                self.string_buf.clear();
                self.print_roman_int(self.cur_val);
            }
            2 => {
                let save = self.scanner_status;
                self.scanner_status = crate::NORMAL;
                self.get_token();
                self.scanner_status = save;
                self.selector = crate::NEW_STRING;
                self.string_buf.clear();
                if self.cur_cs != CsId::NONE {
                    self.sprint_cs(self.cur_cs);
                } else {
                    self.print_char(self.cur_chr);
                }
            }
            3 => {
                let save = self.scanner_status;
                self.scanner_status = crate::NORMAL;
                self.get_token();
                self.scanner_status = save;
                self.selector = crate::NEW_STRING;
                self.string_buf.clear();
                self.print_meaning();
            }
            4 => {
                self.scan_font_ident();
                let f = FontId(self.cur_val as u32);
                self.selector = crate::NEW_STRING;
                self.string_buf.clear();
                self.print_font_name(f);
            }
            _ => {
                self.selector = crate::NEW_STRING;
                self.string_buf.clear();
                let name = self.job_name.clone();
                self.print_str(&name);
            }
        }
        self.selector = old;
        let toks = self.str_toks();
        self.back_list(toks);
    }

    // §473: scan_toks.
    pub fn scan_toks(&mut self, macro_def: bool, xpand: bool) -> Vec<Token> {
        if macro_def {
            self.scanner_status = DEFINING;
        } else {
            self.scanner_status = ABSORBING;
        }
        self.warning_index = self.cur_cs;
        self.def_ref.clear();
        let mut hash_brace: Option<Token> = None;
        let mut t: u8 = 0;
        if macro_def {
            loop {
                self.get_token();
                if self.done {
                    return Vec::new();
                }
                if self.cur_tok.is_brace() {
                    let brace_tok = self.cur_tok;
                    self.def_ref.push(Token::end_match());
                    if self.cur_cmd == RIGHT_BRACE {
                        self.print_err("Missing { inserted");
                        self.align_state += 1;
                        self.help(&[
                            "Where was the left brace? You said something like `\\def\\a}',",
                            "which I'm going to interpret as `\\def\\a{}'.",
                        ]);
                        self.error();
                        return self.def_ref.clone();
                    }
                    let _ = brace_tok;
                    break;
                }
                if self.cur_cmd == MAC_PARAM {
                    let s = Token::match_marker(self.cur_chr as u8);
                    self.get_token();
                    if self.cur_tok.is_left_brace() {
                        hash_brace = Some(self.cur_tok);
                        let tok = self.cur_tok;
                        self.def_ref.push(tok);
                        self.def_ref.push(Token::end_match());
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
                let tok = self.cur_tok;
                self.def_ref.push(tok);
            }
            if hash_brace.is_some() {
                // The left brace was already pushed, followed by end_match.
            }
        } else {
            self.scan_left_brace();
        }
        // §474: scan and build the body.
        let mut unbalance: i32 = 1;
        loop {
            if xpand {
                loop {
                    self.get_next();
                    if self.done {
                        return Vec::new();
                    }
                    if self.cur_cmd <= MAX_COMMAND {
                        self.x_token();
                        break;
                    }
                    if self.cur_cmd != THE {
                        self.expand();
                        if self.done {
                            return Vec::new();
                        }
                    } else {
                        let toks = self.the_toks();
                        self.def_ref.extend(toks.as_slice().iter().copied());
                    }
                }
            } else {
                self.get_token();
                if self.done {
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
            let tok = self.cur_tok;
            self.def_ref.push(tok);
        }
        self.scanner_status = crate::NORMAL;
        if let Some(h) = hash_brace {
            self.def_ref.push(h);
        }
        self.def_ref.clone()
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
                    self.scan_something_internal(MU_VAL, false);
                    if self.cur_val_level >= GLUE_VAL {
                        self.cur_val = 0; // glue width; no glue arena yet
                    }
                    if self.cur_val_level == MU_VAL {
                        self.attach_sign(negative, arith_error);
                        return;
                    }
                    if self.cur_val_level != INT_VAL {
                        self.mu_error();
                    }
                } else {
                    self.scan_something_internal(DIMEN_VAL, false);
                    if self.cur_val_level == DIMEN_VAL {
                        self.attach_sign(negative, arith_error);
                        return;
                    }
                }
            } else {
                self.back_input();
                if self.cur_tok.is_other(b',') {
                    self.cur_tok = Token::other(b'.');
                }
                if !self.cur_tok.is_other(b'.') {
                    self.scan_int();
                } else {
                    self.radix = 10;
                    self.cur_val = 0;
                }
                if self.cur_tok.is_other(b',') {
                    self.cur_tok = Token::other(b'.');
                }
                if self.radix == 10 && self.cur_tok.is_other(b'.') {
                    f = self.scan_decimal_fraction();
                }
            }
        }
        if self.cur_val < 0 {
            negative = !negative;
            self.cur_val = -self.cur_val;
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
            self.attach_fraction(&mut f, &mut arith_error);
        } else {
            // §457: an internal dimension may follow the number.
            let save_cur_val = self.cur_val as i64;
            loop {
                self.get_x_token();
                if self.cur_cmd != SPACER {
                    break;
                }
            }
            if self.cur_cmd >= MIN_INTERNAL && self.cur_cmd <= MAX_INTERNAL {
                if mu {
                    self.scan_something_internal(MU_VAL, false);
                    if self.cur_val_level >= GLUE_VAL {
                        self.cur_val = 0;
                    }
                    if self.cur_val_level != MU_VAL {
                        self.mu_error();
                    }
                } else {
                    self.scan_something_internal(DIMEN_VAL, false);
                }
                let v = self.cur_val as i64;
                let frac = xn_over_d(v, f, 65536);
                self.cur_val = (save_cur_val * v + frac) as i32;
                self.attach_sign(negative, arith_error);
                return;
            }
            self.back_input();

            // §458: em and ex.
            let mut internal_v: Option<i64> = None;
            if !mu {
                if self.scan_keyword("em") {
                    internal_v = Some(self.quad() as i64);
                } else if self.scan_keyword("ex") {
                    internal_v = Some(self.x_height() as i64);
                }
            }
            if let Some(v) = internal_v {
                let frac = xn_over_d(v, f, 65536);
                self.cur_val = (save_cur_val * v + frac) as i32;
                self.scan_optional_space();
                self.attach_sign(negative, arith_error);
                return;
            }

            // §459: mu units.
            if mu {
                if self.scan_keyword("mu") {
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
                    self.attach_fraction(&mut f, &mut arith_error);
                }
            } else {
                // §460: true and the ordinary units.
                if self.scan_keyword("true") {
                    self.prepare_mag(&mut f);
                }
                if self.scan_keyword("pt") {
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
                    } else {
                        let (q, rem) = xn_over_d_pair(self.cur_val as i64, num, denom);
                        self.cur_val = q;
                        let big = num * f + 65536 * rem;
                        let mut f2 = big / denom;
                        self.cur_val += (f2 / 65536) as i32;
                        f2 %= 65536;
                        f = f2;
                        self.attach_fraction(&mut f, &mut arith_error);
                    }
                }
                self.scan_optional_space();
                self.attach_sign(negative, arith_error);
            }
        }
    }

    fn attach_fraction(&mut self, f: &mut i64, arith_error: &mut bool) {
        if self.cur_val >= 0x40000 {
            *arith_error = true;
        } else {
            self.cur_val = (self.cur_val as i64 * 65536 + *f) as i32;
        }
    }

    fn attach_sign(&mut self, negative: bool, arith_error: bool) {
        if arith_error || self.cur_val.unsigned_abs() >= 0x4000_0000 {
            self.print_err("Dimension too large");
            self.help(&[
                "I can't work with sizes bigger than about 19 feet.",
                "Continue and I'll use the largest value I can.",
            ]);
            self.error();
            self.cur_val = 0x3FFF_FFFF;
        }
        if negative {
            self.cur_val = -self.cur_val;
        }
        self.cur_val_level = DIMEN_VAL;
    }

    fn prepare_mag(&mut self, f: &mut i64) {
        let mag = self.eqtb.int_par(MAG_CODE);
        if mag != 1000 && mag != 0 {
            let (q, rem) = xn_over_d_pair(self.cur_val as i64, 1000, mag as i64);
            self.cur_val = q;
            let big = 1000 * *f + 65536 * rem;
            let mut f2 = big / mag as i64;
            self.cur_val += (f2 / 65536) as i32;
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

fn xn_over_d(x: i64, y: i64, z: i64) -> i64 {
    if z == 0 {
        return i32::MAX as i64;
    }
    x * y / z
}

fn xn_over_d_pair(x: i64, y: i64, z: i64) -> (i32, i64) {
    if z == 0 {
        return (i32::MAX, 0);
    }
    let q = x * y / z;
    let r = x * y % z;
    (q as i32, r)
}

/// Scanners are called by the command handlers; they register no primitives.
pub fn register(_r: &mut crate::registry::Registry) {}
