//! Printing, diagnostics and log output (`tex.web` §54-71, §262-266, §292-299).

use crate::cmd::*;
use crate::eqtb::*;
use crate::ids::*;
use crate::token::*;
use crate::{LOG_ONLY, NEW_STRING, NO_PRINT, PSEUDO, TERM_AND_LOG, TERM_ONLY, Vm};

/// §103: `print_scaled` into bytes, without a unit suffix.  Used by
/// `\pdfximagebbox`, whose result is a `convert` string rather than terminal
/// output.
pub fn format_scaled(mut s: i32) -> Vec<u8> {
    let mut out = Vec::new();
    if s < 0 {
        out.push(b'-');
        s = -s;
    }
    out.extend_from_slice((s / 65536).to_string().as_bytes());
    out.push(b'.');
    let mut s = 10 * (s % 65536) + 5;
    let mut delta = 10i64;
    loop {
        if delta > 65536 {
            // §103: @'100000-50000 = 32768-50000 (decimal 50000).
            s += 32768 - 50000;
        }
        out.push(b'0' + (s / 65536) as u8);
        s = 10 * (s % 65536);
        delta *= 10;
        if (s as i64) <= delta {
            break;
        }
    }
    out
}

impl Vm {
    // §59: print_ln.
    pub fn print_ln(&mut self) {
        if self.selector < 16 {
            self.host.write_out(self.selector, b"\n");
            return;
        }
        match self.selector {
            TERM_AND_LOG => {
                self.host.write_term(b"\n");
                self.host.write_log(b"\n");
                self.term_offset = 0;
                self.file_offset = 0;
            }
            LOG_ONLY => {
                self.host.write_log(b"\n");
                self.file_offset = 0;
            }
            TERM_ONLY => {
                self.host.write_term(b"\n");
                self.term_offset = 0;
            }
            NO_PRINT | PSEUDO | NEW_STRING => {}
            _ => {}
        }
    }

    pub fn new_line_char(&self) -> i32 {
        self.eqtb.int_par(NEW_LINE_CHAR_CODE)
    }

    // §58: print_char.
    pub fn print_char(&mut self, s: i32) {
        if s < 0 || s > 255 {
            return;
        }
        if s == self.new_line_char() && self.selector < PSEUDO {
            self.print_ln();
            return;
        }
        let b = s as u8;
        if self.selector < 16 {
            self.host.write_out(self.selector, &[b]);
            self.tally += 1;
            return;
        }
        match self.selector {
            TERM_AND_LOG => {
                self.host.write_term(&[b]);
                self.host.write_log(&[b]);
                self.term_offset += 1;
                self.file_offset += 1;
                if self.term_offset == self.max_print_line {
                    self.host.write_term(b"\n");
                    self.term_offset = 0;
                }
                if self.file_offset == self.max_print_line {
                    self.host.write_log(b"\n");
                    self.file_offset = 0;
                }
            }
            LOG_ONLY => {
                self.host.write_log(&[b]);
                self.file_offset += 1;
                if self.file_offset == self.max_print_line {
                    self.host.write_log(b"\n");
                    self.file_offset = 0;
                }
            }
            TERM_ONLY => {
                self.host.write_term(&[b]);
                self.term_offset += 1;
                if self.term_offset == self.max_print_line {
                    self.host.write_term(b"\n");
                    self.term_offset = 0;
                }
            }
            NO_PRINT => {}
            PSEUDO => {
                if self.tally < self.trick_count {
                    let idx = self.tally % self.error_line;
                    self.trick_buf[idx] = b;
                }
            }
            NEW_STRING => {
                self.string_buf.push(b);
            }
            _ => {}
        }
        self.tally += 1;
    }

    // §60: print/slow_print.  Characters are printed through their
    // preloaded one-character strings (§38), so unprintable codes appear as
    // `^^X` or `^^xx` in diagnostics unless a new-string is being built.
    pub(crate) fn print_byte(&mut self, s: i32) {
        if self.selector > PSEUDO {
            self.print_char(s);
            return;
        }
        if s == self.new_line_char() && self.selector < PSEUDO {
            self.print_ln();
            return;
        }
        let nl = self.new_line_char();
        self.eqtb.set_int_par(NEW_LINE_CHAR_CODE, -1);
        if self.host.printable(s) {
            self.print_char(s);
        } else if s >= 0 && s < 256 {
            let c = s as u8;
            self.print_char(b'^' as i32);
            self.print_char(b'^' as i32);
            if c < 128 {
                if c < 64 {
                    self.print_char(c as i32 + 64);
                } else {
                    self.print_char(c as i32 - 64);
                }
            } else {
                let hi = c >> 4;
                let lo = c & 15;
                self.print_char(if hi < 10 {
                    b'0' as i32 + hi as i32
                } else {
                    b'a' as i32 + hi as i32 - 10
                });
                self.print_char(if lo < 10 {
                    b'0' as i32 + lo as i32
                } else {
                    b'a' as i32 + lo as i32 - 10
                });
            }
        }
        self.eqtb.set_int_par(NEW_LINE_CHAR_CODE, nl);
    }

    pub fn print_str(&mut self, s: &str) {
        for b in s.bytes() {
            self.print_byte(b as i32);
        }
    }

    /// Print a TeX byte string through the `^^` convention (§60).
    pub fn print_bytes(&mut self, s: &[u8]) {
        for &b in s {
            self.print_byte(b as i32);
        }
    }

    pub fn slow_print(&mut self, s: &str) {
        self.print_str(s);
    }

    pub fn print_byte_public(&mut self, s: i32) {
        self.print_byte(s);
    }

    pub fn print_esc_char(&mut self, c: u8) {
        let e = self.eqtb.int_par(ESCAPE_CHAR_CODE);
        if (0..256).contains(&e) {
            self.print_char(e);
        }
        self.print_byte(c as i32);
    }

    pub fn print_nl(&mut self, s: &str) {
        // `showstream.ch`: while selector is a write stream, always begin the
        // requested string on a fresh line (the offset counters are only
        // maintained for the terminal and log).
        if self.selector < NO_PRINT
            || ((self.term_offset > 0) && (self.selector & 1 != 0))
            || ((self.file_offset > 0) && self.selector >= LOG_ONLY)
        {
            self.print_ln();
        }
        self.print_str(s);
    }

    pub fn print_esc(&mut self, s: &str) {
        let c = self.eqtb.int_par(ESCAPE_CHAR_CODE);
        if (0..256).contains(&c) {
            self.print_char(c);
        }
        self.slow_print(s);
    }

    pub fn print_esc_bytes(&mut self, s: &[u8]) {
        let c = self.eqtb.int_par(ESCAPE_CHAR_CODE);
        if (0..256).contains(&c) {
            self.print_char(c);
        }
        self.print_bytes(s);
    }

    // §262: print_cs.
    pub fn print_cs(&mut self, p: CsId) {
        let pi = p.0 as usize;
        if pi < ACTIVE_BASE {
            // print_cs and sprint_cs deliberately differ for this sentinel.
            self.print_esc("IMPOSSIBLE.");
        } else if pi < SINGLE_BASE {
            // tex.web §262 prints the active character through `print`,
            // i.e. through the preloaded single-byte string.  That string
            // is verbatim for the format's printable set (128--255 in a
            // cp227 pdflatex format) and `^^xx` otherwise.
            self.print_byte((pi - ACTIVE_BASE) as i32);
        } else if pi < NULL_CS {
            let c = (pi - SINGLE_BASE) as u8;
            self.print_esc_char(c);
            if self.eqtb.cat_code(c) == LETTER {
                self.print_char(b' ' as i32);
            }
        } else if pi == NULL_CS {
            self.print_esc("csname");
            self.print_esc("endcsname");
            self.print_char(b' ' as i32);
        } else if pi == UNDEFINED_CONTROL_SEQUENCE {
            self.print_esc("IMPOSSIBLE.");
        } else if let Some(name) = self.eqtb.name(p).map(|n| n.to_vec()) {
            self.print_esc_bytes(&name);
            self.print_char(b' ' as i32);
        } else {
            self.print_esc("IMPOSSIBLE.");
        }
    }

    // §262: sprint_cs.
    pub fn sprint_cs(&mut self, p: CsId) {
        let pi = p.0 as usize;
        if pi < ACTIVE_BASE {
            self.print_str("???");
        } else if pi < SINGLE_BASE {
            // tex.web §262: `print(p-active_base)` for sprint_cs too.
            self.print_byte((pi - ACTIVE_BASE) as i32);
        } else if pi < NULL_CS {
            self.print_esc_char((pi - SINGLE_BASE) as u8);
        } else if pi == NULL_CS {
            self.print_esc("csname");
            self.print_esc("endcsname");
        } else if pi == UNDEFINED_CONTROL_SEQUENCE {
            self.print_esc("IMPOSSIBLE.");
        } else if let Some(name) = self.eqtb.name(p).map(|n| n.to_vec()) {
            self.print_esc_bytes(&name);
        } else {
            self.print_esc("IMPOSSIBLE.");
        }
    }

    // §56: print_int.
    pub fn print_int(&mut self, n: i32) {
        let s = n.to_string();
        self.print_str(&s);
    }

    pub fn print_two(&mut self, n: i32) {
        let n = n.abs() % 100;
        self.print_char(b'0' as i32 + n / 10);
        self.print_char(b'0' as i32 + n % 10);
    }

    // §56: print_hex.
    pub fn print_hex(&mut self, n: i32) {
        let s = format!("\"{:X}", n);
        self.print_str(&s);
    }

    // §56: print_roman_int.
    pub fn print_roman_int(&mut self, mut n: i32) {
        const M: &[(i32, &str)] = &[
            (1000, "m"),
            (900, "cm"),
            (500, "d"),
            (400, "cd"),
            (100, "c"),
            (90, "xc"),
            (50, "l"),
            (40, "xl"),
            (10, "x"),
            (9, "ix"),
            (5, "v"),
            (4, "iv"),
            (1, "i"),
        ];
        if n <= 0 {
            return;
        }
        for &(v, s) in M {
            while n >= v {
                self.print_str(s);
                n -= v;
            }
        }
    }

    // §103: print_scaled.
    pub fn print_scaled(&mut self, s: i32) {
        let bytes = format_scaled(s);
        for b in bytes {
            self.print_char(b as i32);
        }
    }

    // §175: print_glue.
    pub fn print_glue(&mut self, d: i32, order: u8, s: &str) {
        self.print_scaled(d);
        if order > 3 {
            self.print_str("foul");
        } else if order > 0 {
            self.print_str("fil");
            let mut order = order;
            while order > 1 {
                self.print_char(b'l' as i32);
                order -= 1;
            }
        } else if !s.is_empty() {
            self.print_str(s);
        }
    }

    // §175: print_spec.
    pub fn print_spec(&mut self, spec: &GlueSpec, s: &str) {
        self.print_scaled(spec.width);
        if !s.is_empty() {
            self.print_str(s);
        }
        if spec.stretch != 0 {
            self.print_str(" plus ");
            self.print_glue(spec.stretch, spec.stretch_order, s);
        }
        if spec.shrink != 0 {
            self.print_str(" minus ");
            self.print_glue(spec.shrink, spec.shrink_order, s);
        }
    }

    // §58: print_nl with an empty string is the usual way to ensure a fresh
    // line; the callers use it directly.

    // §271: begin_diagnostic / end_diagnostic.
    pub fn begin_diagnostic(&mut self) {
        self.old_setting = self.selector;
        if self.eqtb.int_par(TRACING_ONLINE_CODE) <= 0 && self.selector == TERM_AND_LOG {
            self.selector -= 1;
            if self.history == crate::cmd::SPOTLESS {
                self.history = crate::cmd::WARNING_ISSUED;
            }
        }
    }

    pub fn end_diagnostic(&mut self, blank_line: bool) {
        self.print_nl("");
        if blank_line {
            self.print_ln();
        }
        self.selector = self.old_setting;
    }

    // §299: set_trick_count.
    pub fn set_trick_count(&mut self) {
        self.first_count = self.tally;
        self.trick_count = self.tally + 1 + self.error_line - self.half_error_line;
        if self.trick_count < self.error_line {
            self.trick_count = self.error_line;
        }
    }

    // §292: show_token_list.
    pub fn show_token_list(&mut self, list: &[Token], from: usize, q: Option<usize>, l: usize) {
        let mut match_chr = b'#';
        let mut n = b'0';
        self.tally = 0;
        let mut p = from;
        while p < list.len() && self.tally < l {
            if Some(p) == q {
                self.set_trick_count();
            }
            let tok = list[p];
            if !self.display_token(tok, &mut match_chr, &mut n) {
                return;
            }
            p += 1;
        }
        if p < list.len() {
            self.print_esc("ETC.");
        }
    }

    fn display_token(&mut self, tok: Token, match_chr: &mut u8, n: &mut u8) -> bool {
        match tok.kind() {
            TokenKind::Cs(cs) => {
                self.print_cs(cs);
                return true;
            }
            TokenKind::Param(param) => {
                self.print_char(*match_chr as i32);
                if param <= 9 {
                    self.print_char(b'0' as i32 + param as i32);
                } else {
                    self.print_char(b'!' as i32);
                    return false;
                }
            }
            TokenKind::Match(byte) => {
                *match_chr = byte;
                self.print_char(byte as i32);
                *n += 1;
                self.print_char(*n as i32);
                if *n > b'9' {
                    return false;
                }
            }
            TokenKind::EndMatch => self.print_str("->"),
            TokenKind::Char(cat, byte) => match cat {
                LEFT_BRACE | RIGHT_BRACE | MATH_SHIFT | TAB_MARK | SUP_MARK | SUB_MARK | SPACER
                | LETTER | OTHER_CHAR => self.print_byte(byte as i32),
                MAC_PARAM => {
                    self.print_char(byte as i32);
                    self.print_char(byte as i32);
                }
                _ => self.print_esc("BAD."),
            },
        }
        true
    }

    pub fn token_show(&mut self, list: TokenList) {
        self.show_token_list(list.as_slice(), 0, None, 10_000_000);
    }

    // §297: print_meaning.
    pub fn print_meaning(&mut self) {
        let meaning = if self.cur_cs != CsId::NONE {
            self.eqtb.meaning(self.cur_cs).clone()
        } else {
            Meaning::new(self.cur_cmd, Payload::Int(self.cur_chr))
        };
        if !self.print_register_meaning(&meaning.payload) {
            if meaning.cmd >= CALL && meaning.cmd < END_TEMPLATE {
                // etex.ch §49.1295: the protected/long/outer prefix.
                let mut n = meaning.cmd - CALL;
                if meaning.payload.is_protected() {
                    n += 4;
                }
                if (n / 4) % 2 == 1 {
                    self.print_esc("protected");
                }
                if n % 2 == 1 {
                    self.print_esc("long");
                }
                if (n / 2) % 2 == 1 {
                    self.print_esc("outer");
                }
                if n > 0 {
                    self.print_char(b' ' as i32);
                }
                self.print_str("macro");
            } else {
                self.print_cmd_chr(meaning.cmd, meaning.payload.as_value());
            }
        }
        if meaning.cmd >= CALL {
            self.print_char(b':' as i32);
            self.print_ln();
            if let Some(list) = meaning.payload.macro_list() {
                self.token_show(list);
            }
        } else if meaning.cmd == TOP_BOT_MARK && meaning.payload.as_value() < 5 {
            // etex.ch §20.296: only the singular mark primitives get the
            // colon/newline form; \topmarks<n> etc. print as ordinary
            // primitives.
            self.print_char(b':' as i32);
            self.print_ln();
        }
    }

    /// Print the register form of a `\countdef`-style meaning (`\count300`,
    /// `\toks3`, ...), which is not a parameter name and therefore is not
    /// encoded as a bare parameter code (§1225).
    fn print_register_meaning(&mut self, payload: &Payload) -> bool {
        match payload {
            Payload::IntReg(index) => {
                self.print_esc("count");
                self.print_int(*index as i32);
            }
            Payload::DimenReg(index) => {
                self.print_esc("dimen");
                self.print_int(*index as i32);
            }
            Payload::GlueReg(index) => {
                self.print_esc("skip");
                self.print_int(*index as i32);
            }
            Payload::MuGlueReg(index) => {
                self.print_esc("muskip");
                self.print_int(*index as i32);
            }
            Payload::ToksReg(index) => {
                self.print_esc("toks");
                self.print_int(*index as i32);
            }
            Payload::BoxReg(index) => {
                self.print_esc("box");
                self.print_int(*index as i32);
            }
            _ => return false,
        }
        true
    }

    // §221: show_eqtb / typed location display.
    pub fn show_meaning(&mut self, cs: CsId) {
        self.sprint_cs(cs);
        self.print_char(b'=' as i32);
        let meaning = self.eqtb.meaning(cs).clone();
        match &meaning.payload {
            Payload::IntReg(index) => {
                self.print_esc("count");
                self.print_int(*index as i32);
                self.print_char(b'=' as i32);
                self.print_int(self.eqtb.int_regs.get(*index));
            }
            Payload::DimenReg(index) => {
                self.print_esc("dimen");
                self.print_int(*index as i32);
                self.print_char(b'=' as i32);
                self.print_scaled(self.eqtb.dimen_regs.get(*index));
                self.print_str("pt");
            }
            Payload::GlueReg(index) => {
                self.print_esc("skip");
                self.print_int(*index as i32);
                self.print_char(b'=' as i32);
                let spec = self.eqtb.glue_regs.get(*index);
                self.print_spec(&spec, "pt");
            }
            Payload::MuGlueReg(index) => {
                self.print_esc("muskip");
                self.print_int(*index as i32);
                self.print_char(b'=' as i32);
                let spec = self.eqtb.mu_glue_regs.get(*index);
                self.print_spec(&spec, "mu");
            }
            Payload::ToksReg(index) => {
                self.print_esc("toks");
                self.print_int(*index as i32);
                self.print_char(b'=' as i32);
                let list = self.eqtb.toks_regs.get(*index);
                if !list.is_empty() {
                    self.token_show(list);
                }
            }
            Payload::BoxReg(index) => {
                self.print_esc("box");
                self.print_int(*index as i32);
                self.print_char(b'=' as i32);
                if self.eqtb.box_regs.get(*index).is_none() {
                    self.print_str("void");
                }
            }
            _ => {
                self.print_cmd_chr(meaning.cmd, meaning.payload.as_value());
                if meaning.cmd >= CALL {
                    self.print_char(b':' as i32);
                    if let Some(list) = meaning.payload.macro_list() {
                        self.token_show(list);
                    }
                }
            }
        }
    }

    pub fn show_location(&mut self, loc: &Location) {
        match *loc {
            Location::Meaning(cs) => self.show_meaning(cs),
            Location::IntParam(code) => {
                self.print_param(code as usize);
                self.print_char(b'=' as i32);
                self.print_int(self.eqtb.int_par(code as usize));
            }
            Location::DimenParam(code) => {
                self.print_length_param(code as usize);
                self.print_char(b'=' as i32);
                self.print_scaled(self.eqtb.dimen_par(code as usize));
                self.print_str("pt");
            }
            Location::GlueParam(code) => {
                self.print_skip_param(code as usize);
                self.print_char(b'=' as i32);
                let spec = self.eqtb.glue_par(code as usize);
                self.print_spec(&spec, "pt");
            }
            Location::MuGlueParam(code) => {
                self.print_skip_param(15 + code as usize);
                self.print_char(b'=' as i32);
                let spec = self.eqtb.glue_par(15 + code as usize);
                self.print_spec(&spec, "mu");
            }
            Location::ToksParam(code) => {
                self.print_cmd_chr(ASSIGN_TOKS, code as i32);
                self.print_char(b'=' as i32);
                let list = self.eqtb.toks_par(code);
                if !list.is_empty() {
                    self.token_show(list);
                }
            }
            Location::CurFont => {
                self.print_str("current font=");
                self.print_font_id_text(self.eqtb.cur_font());
            }
            Location::MathFont { sub, family } => {
                self.print_cmd_chr(DEF_FAMILY, sub.base());
                self.print_int(family as i32);
                self.print_char(b'=' as i32);
                self.print_font_id_text(self.eqtb.math_font(sub, family));
            }
            Location::IntReg(index) => {
                self.print_esc("count");
                self.print_int(index as i32);
                self.print_char(b'=' as i32);
                self.print_int(self.eqtb.int_regs.get(index));
            }
            Location::DimenReg(index) => {
                self.print_esc("dimen");
                self.print_int(index as i32);
                self.print_char(b'=' as i32);
                self.print_scaled(self.eqtb.dimen_regs.get(index));
                self.print_str("pt");
            }
            Location::GlueReg(index) => {
                self.print_esc("skip");
                self.print_int(index as i32);
                self.print_char(b'=' as i32);
                let spec = self.eqtb.glue_regs.get(index);
                self.print_spec(&spec, "pt");
            }
            Location::MuGlueReg(index) => {
                self.print_esc("muskip");
                self.print_int(index as i32);
                self.print_char(b'=' as i32);
                let spec = self.eqtb.mu_glue_regs.get(index);
                self.print_spec(&spec, "mu");
            }
            Location::ToksReg(index) => {
                self.print_esc("toks");
                self.print_int(index as i32);
                self.print_char(b'=' as i32);
                let list = self.eqtb.toks_regs.get(index);
                if !list.is_empty() {
                    self.token_show(list);
                }
            }
            Location::BoxReg(index) => {
                self.print_esc("box");
                self.print_int(index as i32);
                self.print_char(b'=' as i32);
                if self.eqtb.box_regs.get(index).is_none() {
                    self.print_str("void");
                }
            }
            Location::Code(kind, index) => {
                self.print_cmd_chr(DEF_CODE, kind.base());
                self.print_int(index as i32);
                self.print_char(b'=' as i32);
                self.print_int(self.eqtb.code(kind, index));
            }
            Location::ParShape => {
                self.print_esc("parshape");
                self.print_char(b'=' as i32);
                let count = self.eqtb.par_shape().map(|s| s.len()).unwrap_or(0);
                self.print_int(count as i32);
            }
        }
    }

    pub fn print_param(&mut self, n: usize) {
        match INT_PARAM_NAMES.get(n) {
            Some(name) => self.print_esc(name),
            None => self.print_str("[unknown integer parameter!]"),
        }
    }

    pub fn print_length_param(&mut self, n: usize) {
        match DIMEN_PARAM_NAMES.get(n) {
            Some(name) => self.print_esc(name),
            None => self.print_str("[unknown dimen parameter!]"),
        }
    }

    pub fn print_skip_param(&mut self, n: usize) {
        match GLUE_PARAM_NAMES.get(n) {
            Some(name) => self.print_esc(name),
            None => self.print_str("[unknown glue parameter!]"),
        }
    }

    // §227: print_cmd_chr.
    pub fn print_cmd_chr(&mut self, cmd: u16, chr_code: i32) {
        let chr = chr_code as usize;
        match cmd {
            LEFT_BRACE => self.chr_cmd("begin-group character ", chr_code),
            RIGHT_BRACE => self.chr_cmd("end-group character ", chr_code),
            MATH_SHIFT => self.chr_cmd("math shift character ", chr_code),
            MAC_PARAM => self.chr_cmd("macro parameter character ", chr_code),
            SUP_MARK => self.chr_cmd("superscript character ", chr_code),
            SUB_MARK => self.chr_cmd("subscript character ", chr_code),
            ENDV => self.print_str("end of alignment template"),
            TAB_MARK => {
                if chr_code == crate::cmd::SPAN_CODE {
                    self.print_esc("span");
                } else {
                    self.chr_cmd("alignment tab character ", chr_code);
                }
            }
            CAR_RET => {
                if chr_code == crate::cmd::CR_CODE {
                    self.print_esc("cr");
                } else {
                    self.print_esc("crcr");
                }
            }
            SPACER => self.chr_cmd("blank space ", chr_code),
            LETTER => self.chr_cmd("the letter ", chr_code),
            OTHER_CHAR => self.chr_cmd("the character ", chr_code),
            RELAX => self.print_esc("relax"),
            CHAR_GIVEN => {
                self.print_esc("char");
                self.print_hex(chr_code);
            }
            MATH_GIVEN => {
                self.print_esc("mathchar");
                self.print_hex(chr_code);
            }
            CHAR_NUM => self.print_esc("char"),
            MATH_CHAR_NUM => self.print_esc("mathchar"),
            DELIM_NUM => self.print_esc("delimiter"),
            MARK => self.print_esc(if chr_code == 5 { "marks" } else { "mark" }),
            XRAY => match chr_code {
                0 => self.print_esc("show"),
                1 => self.print_esc("showbox"),
                2 => self.print_esc("showthe"),
                3 => self.print_esc("showlists"),
                4 => self.print_esc("showgroups"),
                5 => self.print_esc("showtokens"),
                6 => self.print_esc("showifs"),
                _ => self.print_esc("show"),
            },
            MAKE_BOX => self.print_esc(match chr_code {
                0 => "box",
                1 => "copy",
                2 => "lastbox",
                3 => "vsplit",
                4 => "vtop",
                6 => "vbox",
                7 => "hbox",
                _ => "box",
            }),
            HMOVE => self.print_esc(if chr_code == 1 {
                "moveleft"
            } else {
                "moveright"
            }),
            VMOVE => self.print_esc(if chr_code == 1 { "raise" } else { "lower" }),
            UN_HBOX => self.print_esc(if chr_code == 0 { "unhbox" } else { "unhcopy" }),
            UN_VBOX => self.print_esc(if chr_code == 0 { "unvbox" } else { "unvcopy" }),
            REMOVE_ITEM => self.print_esc(match chr_code {
                10 => "unskip",
                11 => "unkern",
                12 => "unpenalty",
                _ => "unskip",
            }),
            HSKIP => self.print_esc(match chr_code {
                0 => "hfil",
                1 => "hfill",
                2 => "hss",
                3 => "hfilneg",
                _ => "hskip",
            }),
            VSKIP => self.print_esc(match chr_code {
                0 => "vfil",
                1 => "vfill",
                2 => "vss",
                3 => "vfilneg",
                _ => "vskip",
            }),
            MSKIP => self.print_esc("mskip"),
            KERN => self.print_esc("kern"),
            MKERN => self.print_esc("mkern"),
            LEADER_SHIP => self.print_esc(match chr_code {
                99 => "shipout",
                100 => "leaders",
                101 => "cleaders",
                102 => "xleaders",
                _ => "leaders",
            }),
            HALIGN => self.print_esc("halign"),
            VALIGN => self.print_esc("valign"),
            NO_ALIGN => self.print_esc("noalign"),
            VRULE => self.print_esc("vrule"),
            HRULE => self.print_esc("hrule"),
            INSERT => self.print_esc("insert"),
            VADJUST => self.print_esc("vadjust"),
            IGNORE_SPACES => self.print_esc("ignorespaces"),
            AFTER_ASSIGNMENT => self.print_esc("afterassignment"),
            AFTER_GROUP => self.print_esc("aftergroup"),
            BREAK_PENALTY => self.print_esc("penalty"),
            START_PAR => self.print_esc(if chr_code == 0 { "indent" } else { "noindent" }),
            ITAL_CORR => self.print_esc("/"),
            ACCENT => self.print_esc("accent"),
            MATH_ACCENT => self.print_esc("mathaccent"),
            DISCRETIONARY => self.print_esc(if chr_code == 0 { "-" } else { "discretionary" }),
            EQ_NO => self.print_esc(if chr_code == 0 { "eqno" } else { "leqno" }),
            LEFT_RIGHT => self.print_esc(match chr_code {
                x if x == crate::nodes::LEFT_NOAD as i32 => "left",
                x if x == crate::nodes::MIDDLE_NOAD as i32 => "middle",
                _ => "right",
            }),
            MATH_COMP => self.print_esc(match chr_code {
                0 => "mathord",
                1 => "mathop",
                2 => "mathbin",
                3 => "mathrel",
                4 => "mathopen",
                5 => "mathclose",
                6 => "mathpunct",
                10 => "underline",
                11 => "overline",
                _ => "mathinner",
            }),
            LIMIT_SWITCH => self.print_esc(match chr_code {
                0 => "displaylimits",
                1 => "limits",
                _ => "nolimits",
            }),
            ABOVE => self.print_esc(match chr_code {
                0 => "above",
                1 => "over",
                2 => "atop",
                3 => "abovewithdelims",
                4 => "overwithdelims",
                5 => "atopwithdelims",
                _ => "above",
            }),
            MATH_STYLE => self.print_esc(match chr_code {
                0 => "displaystyle",
                1 => "textstyle",
                2 => "scriptstyle",
                _ => "scriptscriptstyle",
            }),
            MATH_CHOICE => self.print_esc("mathchoice"),
            NON_SCRIPT => self.print_esc("nonscript"),
            VCENTER => self.print_esc("vcenter"),
            CASE_SHIFT => self.print_esc(if chr_code == CodeKind::Lc.base() {
                "lowercase"
            } else {
                "uppercase"
            }),
            MESSAGE => self.print_esc(if chr_code == 0 {
                "message"
            } else {
                "errmessage"
            }),
            EXTENSION => self.print_esc(match chr_code {
                0 => "openout",
                1 => "write",
                2 => "closeout",
                3 => "special",
                5 => "immediate",
                6 => "setlanguage",
                _ if chr_code == crate::pdfext::PDF_OBJ_CODE => "pdfobj",
                _ if chr_code == crate::pdfext::PDF_REFOBJ_NODE => "pdfrefobj",
                _ if chr_code == crate::pdfext::PDF_ANNOT_NODE => "pdfannot",
                _ if chr_code == crate::pdfext::PDF_START_LINK_NODE => "pdfstartlink",
                _ if chr_code == crate::pdfext::PDF_END_LINK_NODE => "pdfendlink",
                _ if chr_code == crate::pdfext::PDF_DEST_NODE => "pdfdest",
                _ if chr_code == crate::pdfext::PDF_OUTLINE_CODE => "pdfoutline",
                _ if chr_code == crate::pdfext::PDF_INFO_CODE => "pdfinfo",
                _ if chr_code == crate::pdfext::PDF_CATALOG_CODE => "pdfcatalog",
                _ if chr_code == crate::pdfext::PDF_NAMES_CODE => "pdfnames",
                _ if chr_code == crate::pdfext::PDF_TRAILER_CODE => "pdftrailer",
                _ if chr_code == crate::pdfext::PDF_TRAILER_ID_CODE => "pdftrailerid",
                _ if chr_code == crate::pdfext::PDF_LITERAL_NODE => "pdfliteral",
                _ if chr_code == crate::pdfext::PDF_COLORSTACK_NODE => "pdfcolorstack",
                _ if chr_code == crate::pdfext::PDF_SETMATRIX_NODE => "pdfsetmatrix",
                _ if chr_code == crate::pdfext::PDF_SAVE_NODE => "pdfsave",
                _ if chr_code == crate::pdfext::PDF_RESTORE_NODE => "pdfrestore",
                _ if chr_code == crate::pdfext::PDF_FONT_EXPAND_CODE => "pdffontexpand",
                _ if chr_code == crate::pdfext::PDF_FONT_ATTR_CODE => "pdffontattr",
                _ if chr_code == crate::pdfext::PDF_NOBUILTIN_TOUNICODE_CODE => {
                    "pdfnobuiltintounicode"
                }
                _ if chr_code == crate::pdfext::PDF_SAVE_POS_NODE => "pdfsavepos",
                _ if chr_code == crate::pdfext::PDF_GLYPH_TO_UNICODE_CODE => "pdfglyphtounicode",
                _ if chr_code == crate::pdfext::PART_TOKEN_NAME_CODE => "partokenname",
                _ => "extension",
            }),
            IN_STREAM => self.print_esc(if chr_code == 0 { "closein" } else { "openin" }),
            BEGIN_GROUP => self.print_esc("begingroup"),
            END_GROUP => self.print_esc("endgroup"),
            OMIT => self.print_esc("omit"),
            EX_SPACE => self.print_esc(" "),
            NO_BOUNDARY => self.print_esc("noboundary"),
            RADICAL => self.print_esc("radical"),
            END_CS_NAME => self.print_esc("endcsname"),
            LAST_ITEM => self.print_esc(match chr_code {
                crate::scan::LAST_PENALTY_CODE => "lastpenalty",
                crate::scan::LAST_KERN_CODE => "lastkern",
                crate::scan::LAST_SKIP_CODE => "lastskip",
                crate::scan::LAST_NODE_TYPE_CODE => "lastnodetype",
                crate::scan::INPUT_LINE_NO_CODE => "inputlineno",
                crate::scan::BADNESS_CODE => "badness",
                crate::scan::ETEX_VERSION_CODE => "eTeXversion",
                crate::scan::CURRENT_GROUP_LEVEL_CODE => "currentgrouplevel",
                crate::scan::CURRENT_GROUP_TYPE_CODE => "currentgrouptype",
                crate::scan::CURRENT_IF_LEVEL_CODE => "currentiflevel",
                crate::scan::CURRENT_IF_TYPE_CODE => "currentiftype",
                crate::scan::CURRENT_IF_BRANCH_CODE => "currentifbranch",
                crate::scan::GLUE_STRETCH_ORDER_CODE => "gluestretchorder",
                crate::scan::GLUE_SHRINK_ORDER_CODE => "glueshrinkorder",
                crate::scan::FONT_CHAR_WD_CODE => "fontcharwd",
                crate::scan::FONT_CHAR_HT_CODE => "fontcharht",
                crate::scan::FONT_CHAR_DP_CODE => "fontchardp",
                crate::scan::FONT_CHAR_IC_CODE => "fontcharic",
                crate::scan::PAR_SHAPE_LENGTH_CODE => "parshapelength",
                crate::scan::PAR_SHAPE_INDENT_CODE => "parshapeindent",
                crate::scan::PAR_SHAPE_DIMEN_CODE => "parshapedimen",
                crate::scan::GLUE_STRETCH_CODE => "gluestretch",
                crate::scan::GLUE_SHRINK_CODE => "glueshrink",
                crate::scan::MU_TO_GLUE_CODE => "mutoglue",
                crate::scan::GLUE_TO_MU_CODE => "gluetomu",
                crate::scan::NUM_EXPR_CODE => "numexpr",
                crate::scan::DIM_EXPR_CODE => "dimexpr",
                crate::scan::GLUE_EXPR_CODE => "glueexpr",
                crate::scan::MU_EXPR_CODE => "muexpr",
                crate::pdfext::PDFTEX_VERSION_CODE => "pdftexversion",
                crate::pdfext::PDF_LAST_OBJ_CODE => "pdflastobj",
                crate::pdfext::PDF_LAST_XFORM_CODE => "pdflastxform",
                crate::pdfext::PDF_LAST_XIMAGE_CODE => "pdflastximage",
                crate::pdfext::PDF_LAST_XIMAGE_PAGES_CODE => "pdflastximagepages",
                crate::pdfext::PDF_LAST_XIMAGE_COLORDEPTH_CODE => "pdflastximagecolordepth",
                crate::pdfext::PDF_LAST_ANNOT_CODE => "pdflastannot",
                crate::pdfext::PDF_RETVAL_CODE => "pdfretval",
                crate::pdfext::PDF_LAST_X_POS_CODE => "pdflastxpos",
                crate::pdfext::PDF_LAST_Y_POS_CODE => "pdflastypos",
                crate::pdfext::PDF_LAST_LINK_CODE => "pdflastlink",
                crate::pdfext::ELAPSED_TIME_CODE => "pdfelapsedtime",
                crate::pdfext::PDF_SHELL_ESCAPE_CODE => "pdfshellescape",
                crate::pdfext::RANDOM_SEED_CODE => "pdfrandomseed",
                _ => "lastitem",
            }),
            TOKS_REGISTER => self.print_esc("toks"),
            ASSIGN_TOKS => {
                if let Payload::ToksReg(n) = self.current_payload() {
                    self.print_esc("toks");
                    self.print_int(n as i32);
                } else if chr < TOKS_PARS {
                    let name = match chr_code as u16 {
                        OUTPUT_ROUTINE_LOC => "output",
                        EVERY_PAR_LOC => "everypar",
                        EVERY_MATH_LOC => "everymath",
                        EVERY_DISPLAY_LOC => "everydisplay",
                        EVERY_HBOX_LOC => "everyhbox",
                        EVERY_VBOX_LOC => "everyvbox",
                        EVERY_JOB_LOC => "everyjob",
                        EVERY_CR_LOC => "everycr",
                        ERR_HELP_LOC => "errhelp",
                        PDF_PAGES_ATTR_LOC => "pdfpagesattr",
                        PDF_PAGE_ATTR_LOC => "pdfpageattr",
                        PDF_PAGE_RESOURCES_LOC => "pdfpageresources",
                        PDF_PK_MODE_LOC => "pdfpkmode",
                        EVERY_EOF_LOC => "everyeof",
                        _ => "everyeof",
                    };
                    self.print_esc(name);
                } else {
                    self.print_esc("toks");
                    self.print_int(chr as i32);
                }
            }
            ASSIGN_INT => {
                // A `\countdef` meaning is an `IntReg` payload; TeX encodes
                // it as `count_base+n`, which is not a parameter code
                // (§1225, §227).  The bare value would alias `\month` etc.
                match self.current_payload() {
                    Payload::IntReg(n) => {
                        self.print_esc("count");
                        self.print_int(n as i32);
                    }
                    _ if chr < INT_PARS => self.print_param(chr),
                    _ => {
                        self.print_esc("count");
                        self.print_int(chr as i32);
                    }
                }
            }
            ASSIGN_DIMEN => match self.current_payload() {
                Payload::DimenReg(n) => {
                    self.print_esc("dimen");
                    self.print_int(n as i32);
                }
                _ if chr < DIMEN_PARS => self.print_length_param(chr),
                _ => {
                    self.print_esc("dimen");
                    self.print_int(chr as i32);
                }
            },
            ASSIGN_GLUE | ASSIGN_MU_GLUE => {
                if let Payload::GlueReg(n) = self.current_payload() {
                    self.print_esc("skip");
                    self.print_int(n as i32);
                } else if let Payload::MuGlueReg(n) = self.current_payload() {
                    self.print_esc("muskip");
                    self.print_int(n as i32);
                } else if chr < GLUE_PARS {
                    self.print_skip_param(chr);
                } else {
                    self.print_esc(if cmd == ASSIGN_MU_GLUE {
                        "muskip"
                    } else {
                        "skip"
                    });
                    self.print_int(chr as i32);
                }
            }
            ASSIGN_FONT_DIMEN => self.print_esc("fontdimen"),
            ASSIGN_FONT_INT => self.print_esc(match chr_code {
                0 => "hyphenchar",
                1 => "skewchar",
                2 => "lpcode",
                3 => "rpcode",
                4 => "efcode",
                _ => "tagcode",
            }),
            SET_AUX => self.print_esc(if chr_code == 0 {
                "spacefactor"
            } else {
                "prevdepth"
            }),
            SET_PREV_GRAF => self.print_esc("prevgraf"),
            SET_PAGE_DIMEN => self.print_esc(match chr_code {
                0 => "pagegoal",
                1 => "pagetotal",
                2 => "pagestretch",
                3 => "pagefilstretch",
                4 => "pagefillstretch",
                5 => "pagefilllstretch",
                6 => "pageshrink",
                _ => "pagedepth",
            }),
            SET_PAGE_INT => self.print_esc(match chr_code {
                0 => "deadcycles",
                1 => "insertpenalties",
                _ => "interactionmode",
            }),
            SET_BOX_DIMEN => self.print_esc(if chr_code == 0 {
                "wd"
            } else if chr_code == 1 {
                "ht"
            } else {
                "dp"
            }),
            SET_SHAPE => self.print_esc("parshape"),
            DEF_CODE => self.print_esc(match chr_code as usize {
                x if x == CodeKind::Cat.base() as usize => "catcode",
                x if x == CodeKind::Math.base() as usize => "mathcode",
                x if x == CodeKind::Lc.base() as usize => "lccode",
                x if x == CodeKind::Uc.base() as usize => "uccode",
                x if x == CodeKind::Sf.base() as usize => "sfcode",
                _ => "delcode",
            }),
            DEF_FAMILY => self.print_esc(match chr {
                x if x < FontSub::Script.base() as usize => "textfont",
                x if x < FontSub::ScriptScript.base() as usize => "scriptfont",
                _ => "scriptscriptfont",
            }),
            SET_FONT => {
                // §1258: "select font <file name>" with the at size when
                // it differs from the design size.
                self.print_str("select font ");
                self.print_font_name(FontId(chr_code as u32));
            }
            DEF_FONT => self.print_esc(if chr_code == 1 {
                "letterspacefont"
            } else {
                "font"
            }),
            REGISTER => self.print_esc(match chr_code {
                0 => "count",
                1 => "dimen",
                2 => "skip",
                _ => "muskip",
            }),
            ADVANCE => self.print_esc("advance"),
            MULTIPLY => self.print_esc("multiply"),
            DIVIDE => self.print_esc("divide"),
            PREFIX => self.print_esc(match chr_code {
                1 => "long",
                2 => "outer",
                4 => "global",
                8 => "protected",
                _ => "prefix",
            }),
            LET => self.print_esc(if chr_code == 0 { "let" } else { "futurelet" }),
            SHORTHAND_DEF => self.print_esc(match chr_code {
                0 => "chardef",
                1 => "mathchardef",
                2 => "countdef",
                3 => "dimendef",
                4 => "skipdef",
                5 => "muskipdef",
                _ => "toksdef",
            }),
            READ_TO_CS => self.print_esc(if chr_code == 1 { "readline" } else { "read" }),
            DEF => self.print_esc(match chr_code {
                0 => "def",
                1 => "gdef",
                2 => "edef",
                3 => "xdef",
                _ => "def",
            }),
            SET_BOX => self.print_esc("setbox"),
            HYPH_DATA => self.print_esc(if chr_code == 0 {
                "hyphenation"
            } else {
                "patterns"
            }),
            SET_INTERACTION => self.print_esc(match chr_code {
                0 => "batchmode",
                1 => "nonstopmode",
                2 => "scrollmode",
                3 => "errorstopmode",
                _ => "interactionmode",
            }),
            UNDEFINED_CS => self.print_str("undefined"),
            EXPAND_AFTER => self.print_esc(if chr_code == 0 {
                "expandafter"
            } else {
                "unless"
            }),
            NO_EXPAND => self.print_esc("noexpand"),
            INPUT => self.print_esc(if chr_code == 0 { "input" } else { "endinput" }),
            IF_TEST => {
                if chr_code >= crate::cond::UNLESS_CODE {
                    self.print_esc("unless");
                }
                let name = crate::cond::if_test_name(chr_code);
                self.print_esc(name);
            }
            FI_OR_ELSE => self.print_esc(match chr_code {
                2 => "fi",
                3 => "else",
                4 => "or",
                _ => "fi",
            }),
            CS_NAME => self.print_esc("csname"),
            CONVERT => self.print_esc(match chr_code {
                0 => "number",
                1 => "romannumeral",
                2 => "string",
                3 => "meaning",
                4 => "fontname",
                5 => "eTeXrevision",
                6 => "expanded",
                7 => "pdftexrevision",
                8 => "pdftexbanner",
                16 => "leftmarginkern",
                17 => "rightmarginkern",
                14 => "pdfescapestring",
                15 => "pdfescapename",
                18 => "pdfstrcmp",
                19 => "pdfcolorstackinit",
                20 => "pdfescapehex",
                21 => "pdfunescapehex",
                22 => "pdfcreationdate",
                23 => "pdffilemoddate",
                24 => "pdffilesize",
                25 => "pdfmdfivesum",
                26 => "pdffiledump",
                27 => "pdfmatch",
                28 => "pdflastmatch",
                29 => "pdfuniformdeviate",
                30 => "pdfnormaldeviate",
                _ => "jobname",
            }),
            THE => self.print_esc(match chr_code {
                // etex.ch §18.266: `\the`, `\unexpanded`, `\detokenize`
                // share the `the` command; chr 5 is `show_tokens`.
                0 => "the",
                1 => "unexpanded",
                _ => "detokenize",
            }),
            TOP_BOT_MARK => {
                let plural = chr_code >= 5;
                self.print_esc(match chr_code % 5 {
                    1 => "firstmark",
                    2 => "botmark",
                    3 => "splitfirstmark",
                    4 => "splitbotmark",
                    _ => "topmark",
                });
                if plural {
                    self.print_char(b's' as i32);
                }
            }
            CALL => self.print_str("macro"),
            LONG_CALL => self.print_esc("long macro"),
            OUTER_CALL => self.print_esc("outer macro"),
            LONG_OUTER_CALL => {
                self.print_esc("long");
                self.print_esc("outer macro");
            }
            END_TEMPLATE => self.print_esc("outer endtemplate"),
            STOP => self.print_esc(if chr_code == 1 { "dump" } else { "end" }),
            PAR_END => self.print_esc("par"),
            _ => self.print_str("[unknown command code!]"),
        }
    }

    fn chr_cmd(&mut self, s: &str, chr: i32) {
        self.print_str(s);
        if chr >= 0 && chr < 256 {
            self.print_char(chr);
        }
    }
}
