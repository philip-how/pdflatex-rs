//! Conditionals (`tex.web` §487-510, `etex.ch`, `pdftex.web` §28).
//!
//! The condition stack is plain data in `State` so that a format snapshot
//! carries it.  `pass_text` reads through `get_next` exactly like the
//! original; it deliberately does not set `cur_tok`.

use crate::cmd::*;
use crate::eqtb::*;
use crate::ids::*;
use crate::registry::Registry;
use crate::token::*;
use crate::{READ_CLOSED, SKIPPING, Vm};

// §510: if codes.
pub const IF_CHAR_CODE: i32 = 0;
pub const IF_CAT_CODE: i32 = 1;
pub const IF_INT_CODE: i32 = 2;
pub const IF_DIM_CODE: i32 = 3;
pub const IF_ODD_CODE: i32 = 4;
pub const IF_VMODE_CODE: i32 = 5;
pub const IF_HMODE_CODE: i32 = 6;
pub const IF_MMODE_CODE: i32 = 7;
pub const IF_INNER_CODE: i32 = 8;
pub const IF_VOID_CODE: i32 = 9;
pub const IF_HBOX_CODE: i32 = 10;
pub const IF_VBOX_CODE: i32 = 11;
pub const IFX_CODE: i32 = 12;
pub const IF_EOF_CODE: i32 = 13;
pub const IF_TRUE_CODE: i32 = 14;
pub const IF_FALSE_CODE: i32 = 15;
pub const IF_CASE_CODE: i32 = 16;
// e-TeX (`etex.ch` §28) and pdfTeX (`pdftex.web` §28) additions.
pub const IF_DEF_CODE: i32 = 17;
pub const IF_CS_CODE: i32 = 18;
pub const IF_FONT_CHAR_CODE: i32 = 19;
pub const IF_IN_CSNAME_CODE: i32 = 20;
pub const IF_PDFPRIMITIVE_CODE: i32 = 21;
pub const IF_PDFABS_NUM_CODE: i32 = 22;
pub const IF_PDFABS_DIM_CODE: i32 = 23;
pub const UNLESS_CODE: i32 = 32;

// §510: fi_or_else codes.
pub const NORMAL_LIMIT: u8 = 0;
pub const IF_CODE: u8 = 1;
pub const FI_CODE: u8 = 2;
pub const ELSE_CODE: u8 = 3;
pub const OR_CODE: u8 = 4;

/// One level of the condition stack (§510).
#[derive(Clone, Copy, Debug, serde::Serialize, serde::Deserialize)]
pub struct CondLevel {
    pub limit: u8,
    pub cur_if: i32,
    pub line: i32,
}

/// The condition stack plus the per-file bookkeeping of `etex.ch` §28.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct CondStack {
    pub levels: Vec<CondLevel>,
    pub limit: u8,
    pub cur_if: i32,
    pub line: i32,
    pub skip_line: i32,
    /// `grp_stack[index]`: `cur_boundary` when file `index` was opened.
    pub grp_stack: Vec<usize>,
    /// `if_stack[index]`: condition-stack depth when file `index` was opened.
    pub if_stack: Vec<usize>,
}

impl Default for CondStack {
    fn default() -> Self {
        CondStack {
            levels: Vec::new(),
            limit: NORMAL_LIMIT,
            cur_if: 0,
            line: 0,
            skip_line: 0,
            grp_stack: vec![0],
            if_stack: vec![0],
        }
    }
}

impl CondStack {
    #[inline]
    pub fn depth(&self) -> usize {
        self.levels.len()
    }
}

/// `print_cmd_chr(if_test, code)`: the printable name without the escape
/// character and without the `unless` prefix.
pub fn if_test_name(code: i32) -> &'static str {
    match code % UNLESS_CODE {
        IF_CHAR_CODE => "if",
        IF_CAT_CODE => "ifcat",
        IF_INT_CODE => "ifnum",
        IF_DIM_CODE => "ifdim",
        IF_ODD_CODE => "ifodd",
        IF_VMODE_CODE => "ifvmode",
        IF_HMODE_CODE => "ifhmode",
        IF_MMODE_CODE => "ifmmode",
        IF_INNER_CODE => "ifinner",
        IF_VOID_CODE => "ifvoid",
        IF_HBOX_CODE => "ifhbox",
        IF_VBOX_CODE => "ifvbox",
        IFX_CODE => "ifx",
        IF_EOF_CODE => "ifeof",
        IF_TRUE_CODE => "iftrue",
        IF_FALSE_CODE => "iffalse",
        IF_CASE_CODE => "ifcase",
        IF_DEF_CODE => "ifdefined",
        IF_CS_CODE => "ifcsname",
        IF_FONT_CHAR_CODE => "iffontchar",
        IF_IN_CSNAME_CODE => "ifincsname",
        IF_PDFPRIMITIVE_CODE => "ifpdfprimitive",
        IF_PDFABS_NUM_CODE => "ifpdfabsnum",
        IF_PDFABS_DIM_CODE => "ifpdfabsdim",
        _ => "if",
    }
}

impl Vm {
    #[inline]
    fn tracing_ifs_on(&self) -> bool {
        self.eqtb.int_par(TRACING_IFS_CODE) > 0
    }

    // §510 / etex.ch: display the current command, including conditional
    // nesting information when `\tracingifs` is positive.
    pub fn show_cur_cmd_chr(&mut self) {
        self.begin_diagnostic();
        self.print_nl("{");
        if self.mode != self.shown_mode {
            self.print_mode(self.mode);
            self.print_str(": ");
            self.shown_mode = self.mode;
        }
        self.print_cmd_chr(self.cur_cmd, self.cur_chr);
        if self.tracing_ifs_on() && (IF_TEST..=FI_OR_ELSE).contains(&self.cur_cmd) {
            self.print_str(": ");
            let (n, l) = if self.cur_cmd == FI_OR_ELSE {
                let cur_if = self.cond.cur_if;
                self.print_cmd_chr(IF_TEST, cur_if);
                self.print_char(b' ' as i32);
                (self.cond.depth(), self.cond.line)
            } else {
                (1 + self.cond.depth(), self.current_line())
            };
            self.print_str("(level ");
            self.print_int(n as i32);
            self.print_char(b')' as i32);
            if l != 0 {
                self.print_str(" entered on line ");
                self.print_int(l);
            }
        }
        self.print_char(b'}' as i32);
        self.end_diagnostic(false);
    }

    // §510: pass_text.
    fn pass_text(&mut self) {
        let save_status = self.scanner_status;
        self.scanner_status = SKIPPING;
        self.cond.skip_line = self.current_line();
        if self.primitive_payload.is_some() {
            self.primitive_payload = None;
        }
        let mut l = 0i32;
        loop {
            if self.pass_text_fast_skip() {
                if self.done {
                    break;
                }
                continue;
            }
            self.get_next();
            if self.done {
                break;
            }
            if self.cur_cmd == FI_OR_ELSE {
                if l == 0 {
                    break;
                }
                if self.cur_chr == FI_CODE as i32 {
                    l -= 1;
                }
            } else if self.cur_cmd == IF_TEST {
                l += 1;
            }
        }
        self.scanner_status = save_status;
        if self.tracing_ifs_on() {
            self.show_cur_cmd_chr();
        }
    }

    /// Fast token-list skip for `pass_text`: advances directly through active
    /// `List`/`Param` slices until a token that can affect conditional nesting,
    /// outer-macro checks, parameter expansion, or alignment state is reached
    /// (leaving that token for `get_next`).  Returns `true` when at least one
    /// token list was popped and `pass_text` should keep checking.
    fn pass_text_fast_skip(&mut self) -> bool {
        let mut popped = false;
        loop {
            let state = &mut self.state;
            let lvl = state.input_stack.last_mut().expect("input stack never empty");
            if lvl.state != crate::LexState::TokenList {
                return popped;
            }
            let (slice, base, end) = match &lvl.source {
                crate::TokenSource::List(list) => (list.as_slice(), 0usize, list.len()),
                crate::TokenSource::Param { start, end } => {
                    let s = *start as usize;
                    let e = (*end as usize).min(state.param_tokens.len());
                    if s <= e {
                        (&state.param_tokens[..], s, e)
                    } else {
                        return popped;
                    }
                }
                _ => return popped,
            };
            let mut idx = base + lvl.loc;
            if idx < end {
                let fast = &state.eqtb.fast;
                let mut align_state = state.align_state;
                while idx < end {
                    let raw = slice[idx].raw();
                    if raw >= CS_TOKEN_FLAG {
                        let cs_idx = (raw - CS_TOKEN_FLAG) as usize;
                        let cmd = fast[cs_idx].cmd;
                        if cmd != IF_TEST
                            && cmd != FI_OR_ELSE
                            && cmd < OUTER_CALL
                            && (align_state != 0 || cmd.wrapping_sub(TAB_MARK) > 1)
                        {
                            idx += 1;
                        } else {
                            lvl.loc = idx - base;
                            state.align_state = align_state;
                            return false;
                        }
                    } else {
                        let cat = (raw >> 8) as u16;
                        if cat.wrapping_sub(MAC_PARAM) <= (OTHER_CHAR - MAC_PARAM) {
                            idx += 1;
                        } else if cat == LEFT_BRACE {
                            align_state += 1;
                            idx += 1;
                        } else if cat == RIGHT_BRACE {
                            align_state -= 1;
                            idx += 1;
                        } else if cat == MATH_SHIFT
                            || (cat == TAB_MARK && align_state != 0)
                            || cat == ESCAPE
                            || cat == INVALID_CHAR
                        {
                            idx += 1;
                        } else {
                            lvl.loc = idx - base;
                            state.align_state = align_state;
                            return false;
                        }
                    }
                }
                lvl.loc = end - base;
                state.align_state = align_state;
            }
            if !self.state.pop_exhausted_token_list_fast() {
                self.end_token_list();
                if self.done {
                    return true;
                }
            }
            popped = true;
        }
    }

    // §510: change_if_limit.
    fn change_if_limit(&mut self, l: u8, p: usize) {
        if p == self.cond.depth() {
            self.cond.limit = l;
        } else if p >= 1 && p < self.cond.depth() {
            // The saved limit of level `p` lives at `levels[p]`: pushing
            // level p+1 stores it there (§510 `type(q)` where
            // `link(q) == p`).
            self.cond.levels[p].limit = l;
        }
    }

    // §510: pop the condition stack, with the e-TeX cross-file warning.
    fn pop_condition(&mut self) {
        let before = self.cond.depth();
        let file = self.in_open;
        if file < self.cond.if_stack.len() && self.cond.if_stack[file] == before {
            self.if_warning();
            if file < self.cond.if_stack.len() {
                self.cond.if_stack[file] = before.saturating_sub(1);
            }
        }
        if let Some(level) = self.cond.levels.pop() {
            self.cond.line = level.line;
            self.cond.cur_if = level.cur_if;
            self.cond.limit = level.limit;
        }
    }

    // §510: conditional.
    fn conditional(&mut self) {
        if self.tracing_ifs_on() && self.eqtb.int_par(TRACING_COMMANDS_CODE) <= 1 {
            self.show_cur_cmd_chr();
        }
        let pushed = CondLevel {
            limit: self.cond.limit,
            cur_if: self.cond.cur_if,
            line: self.cond.line,
        };
        self.cond.levels.push(pushed);
        let save_cond_ptr = self.cond.depth();
        let is_unless = self.cur_chr >= UNLESS_CODE;
        let this_if = self.cur_chr % UNLESS_CODE;
        self.cond.cur_if = self.cur_chr;
        self.cond.limit = IF_CODE;
        self.cond.line = self.current_line();

        let mut b = match this_if {
            IF_CHAR_CODE | IF_CAT_CODE => self.test_char_condition(this_if),
            IF_INT_CODE | IF_DIM_CODE => self.test_relation(this_if),
            IF_ODD_CODE => {
                self.scan_int();
                self.cur_val.int() % 2 != 0
            }
            IF_VMODE_CODE => self.mode.abs() == VMODE,
            IF_HMODE_CODE => self.mode.abs() == HMODE,
            IF_MMODE_CODE => self.mode.abs() == MMODE,
            IF_INNER_CODE => self.mode < 0,
            IF_VOID_CODE | IF_HBOX_CODE | IF_VBOX_CODE => self.test_box_condition(this_if),
            IFX_CODE => self.test_ifx(),
            IF_EOF_CODE => self.if_eof_condition(),
            IF_TRUE_CODE => true,
            IF_FALSE_CODE => false,
            IF_DEF_CODE => {
                let save = self.scanner_status;
                self.scanner_status = crate::NORMAL;
                self.get_next();
                self.scanner_status = save;
                self.cur_cmd != UNDEFINED_CS
            }
            IF_CS_CODE => self.test_ifcsname(),
            IF_FONT_CHAR_CODE => {
                self.scan_font_ident();
                let f = self.cur_val.font().unwrap_or(FontId::NULL);
                self.scan_char_num();
                let c = self.cur_val.int();
                let fi = &self.fonts[f.0 as usize];
                (fi.bc as i32 <= c) && (c <= fi.ec as i32) && fi.char_exists(c as u8)
            }
            IF_IN_CSNAME_CODE => self.is_in_csname,
            IF_PDFPRIMITIVE_CODE => self.test_ifpdfprimitive(),
            IF_PDFABS_NUM_CODE | IF_PDFABS_DIM_CODE => self.test_abs_relation(this_if),
            IF_CASE_CODE => {
                self.select_case(save_cond_ptr);
                return;
            }
            _ => false,
        };
        if is_unless {
            b = !b;
        }
        if self.eqtb.int_par(TRACING_COMMANDS_CODE) > 1 {
            self.begin_diagnostic();
            if b {
                self.print_str("{true}");
            } else {
                self.print_str("{false}");
            }
            self.end_diagnostic(false);
        }
        if b {
            self.change_if_limit(ELSE_CODE, save_cond_ptr);
            return;
        }
        // §510: skip to \else or \fi.
        loop {
            self.pass_text();
            if self.done {
                return;
            }
            if self.cond.depth() == save_cond_ptr {
                if self.cur_chr != OR_CODE as i32 {
                    break;
                }
                self.print_err("Extra ");
                self.print_esc("or");
                self.help(&["I'm ignoring this; it doesn't match any \\if."]);
                self.error();
            } else if self.cur_chr == FI_CODE as i32 {
                self.pop_condition();
            }
        }
        // common_ending
        if self.cur_chr == FI_CODE as i32 {
            self.pop_condition();
        } else {
            self.cond.limit = FI_CODE;
        }
    }

    // §510: select the appropriate \ifcase branch.
    fn select_case(&mut self, save_cond_ptr: usize) {
        self.scan_int();
        let mut n = self.cur_val.int();
        if self.eqtb.int_par(TRACING_COMMANDS_CODE) > 1 {
            self.begin_diagnostic();
            self.print_str("{case ");
            self.print_int(n);
            self.print_char(b'}' as i32);
            self.end_diagnostic(false);
        }
        while n != 0 {
            self.pass_text();
            if self.done {
                return;
            }
            if self.cond.depth() == save_cond_ptr {
                if self.cur_chr == OR_CODE as i32 {
                    n -= 1;
                } else {
                    if self.cur_chr == FI_CODE as i32 {
                        self.pop_condition();
                    } else {
                        self.cond.limit = FI_CODE;
                    }
                    return;
                }
            } else if self.cur_chr == FI_CODE as i32 {
                self.pop_condition();
            }
        }
        self.change_if_limit(OR_CODE, save_cond_ptr);
    }

    fn get_x_token_or_active_char(&mut self) {
        self.get_x_token();
        if self.cur_cmd == RELAX && self.cur_chr == NO_EXPAND_FLAG {
            self.cur_cmd = ACTIVE_CHAR;
            self.cur_chr = self.cur_cs.0 as i32 - ACTIVE_BASE as i32;
        }
    }

    fn test_char_condition(&mut self, this_if: i32) -> bool {
        self.get_x_token_or_active_char();
        let (m, n) = if self.cur_cmd > ACTIVE_CHAR || self.cur_chr > 255 {
            (RELAX, 256)
        } else {
            (self.cur_cmd, self.cur_chr)
        };
        self.get_x_token_or_active_char();
        if self.cur_cmd > ACTIVE_CHAR || self.cur_chr > 255 {
            self.cur_cmd = RELAX;
            self.cur_chr = 256;
        }
        if this_if == IF_CHAR_CODE {
            n == self.cur_chr
        } else {
            m == self.cur_cmd
        }
    }

    fn next_nonblank(&mut self) {
        loop {
            self.get_x_token();
            if self.cur_cmd != SPACER {
                break;
            }
        }
    }

    fn scan_relation(&mut self, this_if: i32) -> i32 {
        self.next_nonblank();
        if self.cur_tok.is_other(b'<') {
            b'<' as i32
        } else if self.cur_tok.is_other(b'=') {
            b'=' as i32
        } else if self.cur_tok.is_other(b'>') {
            b'>' as i32
        } else {
            self.print_err("Missing = inserted for ");
            self.print_cmd_chr(IF_TEST, this_if);
            self.help(&["I was expecting to see `<', `=', or `>'. Didn't."]);
            self.back_error();
            b'=' as i32
        }
    }

    fn test_relation(&mut self, this_if: i32) -> bool {
        if this_if == IF_INT_CODE {
            self.scan_int();
        } else {
            self.scan_normal_dimen();
        }
        let n = self.cur_val.int();
        let r = self.scan_relation(this_if);
        if this_if == IF_INT_CODE {
            self.scan_int();
        } else {
            self.scan_normal_dimen();
        }
        let m = self.cur_val.int();
        match r as u8 {
            b'<' => n < m,
            b'>' => n > m,
            _ => n == m,
        }
    }

    fn test_abs_relation(&mut self, this_if: i32) -> bool {
        if this_if == IF_PDFABS_NUM_CODE {
            self.scan_int();
        } else {
            self.scan_normal_dimen();
        }
        let mut n = self.cur_val.int();
        if n < 0 {
            n = -n;
        }
        let r = self.scan_relation(this_if);
        if this_if == IF_PDFABS_NUM_CODE {
            self.scan_int();
        } else {
            self.scan_normal_dimen();
        }
        let mut m = self.cur_val.int();
        if m < 0 {
            m = -m;
        }
        match r as u8 {
            b'<' => n < m,
            b'>' => n > m,
            _ => n == m,
        }
    }

    fn test_box_condition(&mut self, this_if: i32) -> bool {
        self.scan_register_num();
        let n = self.cur_val.int() as u16;
        let node = self.eqtb.box_regs.get(n);
        match node {
            None => this_if == IF_VOID_CODE,
            Some(id) => match self.nodes.get(id) {
                Some(crate::nodes::Node::HList { .. }) => this_if == IF_HBOX_CODE,
                Some(crate::nodes::Node::VList { .. }) => this_if == IF_VBOX_CODE,
                _ => false,
            },
        }
    }

    /// The typed payload of the token just read.  §510 compares the whole
    /// eqtb location, so a register (`\countdef\a=0`) differs from a
    /// parameter (`\pretolerance`) even when their numeric indices match.
    fn ifx_payload(&self) -> Payload {
        if let Some(payload) = &self.primitive_payload {
            payload.clone()
        } else if self.cur_cs != CsId::NONE {
            self.eqtb.meaning(self.cur_cs).payload.clone()
        } else {
            Payload::for_command(self.cur_cmd, self.cur_chr)
        }
    }

    fn test_ifx(&mut self) -> bool {
        let save = self.scanner_status;
        self.scanner_status = crate::NORMAL;
        self.get_next();
        let n = self.cur_cs;
        let p = self.cur_cmd;
        let q = self.cur_chr;
        self.get_next();
        self.scanner_status = save;
        if self.cur_cmd != p {
            return false;
        }
        if self.cur_cmd < CALL {
            return match (n != CsId::NONE, self.cur_cs != CsId::NONE) {
                (true, true) => self
                    .eqtb
                    .meaning(n)
                    .payload
                    .equiv(&self.eqtb.meaning(self.cur_cs).payload),
                (false, false) => Payload::for_command(p, q)
                    .equiv(&Payload::for_command(self.cur_cmd, self.cur_chr)),
                (true, false) => self
                    .eqtb
                    .meaning(n)
                    .payload
                    .equiv(&Payload::for_command(self.cur_cmd, self.cur_chr)),
                (false, true) => Payload::for_command(p, q)
                    .equiv(&self.eqtb.meaning(self.cur_cs).payload),
            };
        }
        match (
            &self.eqtb.meaning(n).payload,
            &self.eqtb.meaning(self.cur_cs).payload,
        ) {
            (Payload::Macro(a), Payload::Macro(b))
            | (Payload::ProtectedMacro(a), Payload::ProtectedMacro(b)) => {
                a.ptr_eq(b) || a.as_slice() == b.as_slice()
            }
            _ => false,
        }
    }

    /// `\ifcsname` (`etex.ch` §28).  No new control sequence is interned.
    fn test_ifcsname(&mut self) -> bool {
        let mut chars = crate::expand::SmallCsName::new();
        let saved = self.is_in_csname;
        self.is_in_csname = true;
        loop {
            self.append_csname_chars(&mut chars);
            self.get_x_token();
            if self.cur_cs != CsId::NONE {
                break;
            }
            if let Some(b) = self.cur_tok.byte() {
                chars.push(b);
            }
        }
        self.is_in_csname = saved;
        if self.cur_cmd != END_CS_NAME {
            self.print_err("Missing ");
            self.print_esc("endcsname");
            self.print_str(" inserted");
            self.help(&[
                "The control sequence marked <to be read again> should",
                "not appear between \\csname and \\endcsname.",
            ]);
            self.back_error();
        }
        let bytes = chars.as_slice();
        let cs = match bytes.len() {
            0 => Some(CsId(NULL_CS as u32)),
            1 => Some(CsId((SINGLE_BASE + bytes[0] as usize) as u32)),
            _ => self.eqtb.lookup(bytes),
        };
        match cs {
            Some(cs) => {
                let p = cs.0 as usize;
                p >= self.eqtb.meanings.len() || self.eqtb.eq_type(p) != UNDEFINED_CS
            }
            None => false,
        }
    }

    /// `\ifpdfprimitive` (`pdftex.web` §28): does the token currently have
    /// the meaning of the primitive with the same name?
    fn test_ifpdfprimitive(&mut self) -> bool {
        let save = self.scanner_status;
        self.scanner_status = crate::NORMAL;
        self.get_next();
        self.scanner_status = save;
        if self.cur_cmd == UNDEFINED_CS {
            return false;
        }
        let name = self.cs_display_name(self.cur_cs);
        match self.eqtb.primitives.get(&name) {
            Some(&(cmd, value)) => {
                // pdftex.web §28 compares the whole primitive meaning, not
                // just the numeric index: `\countdef\tolerance=1` is not
                // `\tolerance`, even though both carry chr 1.
                self.cur_cmd == cmd
                    && self
                        .ifx_payload()
                        .equiv(&Payload::for_command(cmd, value))
            }
            None => false,
        }
    }

    /// `\ifeof` (§510, `if_eof_code`): true when the stream has been
    /// closed.  Track D's `read_open` table drives it.
    fn if_eof_condition(&mut self) -> bool {
        self.scan_four_bit_int();
        let n = self.cur_val.int() as usize;
        n < self.read_open.len() && self.read_open[n] == READ_CLOSED
    }

    // §510: \fi, \else, \or.
    fn do_fi_or_else(&mut self) {
        if self.tracing_ifs_on() && self.eqtb.int_par(TRACING_COMMANDS_CODE) <= 1 {
            self.show_cur_cmd_chr();
        }
        if self.cur_chr as u8 > self.cond.limit {
            if self.cond.limit == IF_CODE {
                self.insert_relax();
            } else {
                self.print_err("Extra ");
                self.print_cmd_chr(FI_OR_ELSE, self.cur_chr);
                self.help(&["I'm ignoring this; it doesn't match any \\if."]);
                self.error();
            }
        } else {
            while self.cur_chr != FI_CODE as i32 {
                self.pass_text();
                if self.done {
                    return;
                }
            }
            self.pop_condition();
        }
    }

    // §510: `\unless` prefix (etex.ch §28).
    pub(crate) fn do_unless(&mut self) {
        self.get_token();
        if self.cur_cmd == IF_TEST && self.cur_chr != IF_CASE_CODE {
            self.cur_chr += UNLESS_CODE;
            self.expand_reswitch();
            return;
        }
        self.print_err("You can't use `");
        self.print_esc("unless");
        self.print_str("' before `");
        self.print_cmd_chr(self.cur_cmd, self.cur_chr);
        self.print_char(b'\'' as i32);
        self.help(&["Continue, and I'll forget that it ever happened."]);
        self.back_error();
    }

    /// e-TeX `\showifs`.
    pub fn show_ifs(&mut self) {
        self.print_nl("");
        self.print_ln();
        if self.cond.levels.is_empty() {
            self.print_nl("### ");
            self.print_str("no active conditionals");
            return;
        }
        let depth = self.cond.depth();
        let mut t = self.cond.cur_if;
        let mut l = self.cond.line;
        let mut m = self.cond.limit;
        for k in 0..depth {
            self.print_nl("### level ");
            self.print_int((depth - k) as i32);
            self.print_str(": ");
            self.print_cmd_chr(IF_TEST, t);
            if m == FI_CODE {
                self.print_esc("else");
            }
            if l != 0 {
                self.print_str(" entered on line ");
                self.print_int(l);
            }
            if k + 1 < depth {
                let level = self.cond.levels[depth - 1 - k];
                t = level.cur_if;
                l = level.line;
                m = level.limit;
            }
        }
    }

    /// §1335: incomplete conditionals at `\end`.
    pub fn final_cleanup_conditionals(&mut self) {
        while !self.cond.levels.is_empty() {
            self.print_nl("(");
            self.print_esc("end occurred ");
            self.print_str("when ");
            self.print_cmd_chr(IF_TEST, self.cond.cur_if);
            if self.cond.line != 0 {
                self.print_str(" on line ");
                self.print_int(self.cond.line);
            }
            self.print_str(" was incomplete)");
            self.pop_condition();
        }
    }

    // etex.ch §28: file_warning, for `\tracingnesting>0`.
    pub fn file_warning(&mut self) {
        let file = self.in_open;
        if file >= self.cond.if_stack.len() {
            return;
        }
        // Incomplete groups: walk the save-stack boundary chain.  The
        // per-file record is the save-stack *length* at file entry, which
        // avoids TeX's `cur_boundary == 0` ambiguity at the first level.
        let start_len = self.cond.grp_stack[file];
        let mut remaining = self.eqtb.save_stack.len().saturating_sub(start_len);
        let mut boundary = self.eqtb.cur_boundary;
        let mut group = self.eqtb.cur_group;
        let mut level = self.eqtb.cur_level.get().saturating_sub(1);
        while remaining > 0 {
            self.print_nl("Warning: end of file when ");
            let line = match self.eqtb.save_stack.get(boundary) {
                Some(SaveEntry::LevelBoundary { line, .. }) => *line,
                _ => 0,
            };
            self.print_group(group, level, line, true);
            self.print_str(" is incomplete");
            let prev = match self.eqtb.save_stack.get(boundary) {
                Some(SaveEntry::LevelBoundary {
                    group: g,
                    boundary: b,
                    ..
                }) => (*g, *b),
                _ => (BOTTOM_LEVEL, 0),
            };
            group = prev.0;
            boundary = prev.1;
            level = level.saturating_sub(1);
            remaining -= 1;
        }
        // Incomplete conditionals.
        let start_depth = self.cond.if_stack[file];
        let mut depth = self.cond.depth();
        let mut t = self.cond.cur_if;
        let mut l = self.cond.line;
        let mut m = self.cond.limit;
        while depth > start_depth {
            self.print_nl("Warning: end of file when ");
            self.print_cmd_chr(IF_TEST, t);
            if m == FI_CODE {
                self.print_esc("else");
            }
            if l != 0 {
                self.print_str(" entered on line ");
                self.print_int(l);
            }
            self.print_str(" is incomplete");
            let level = self.cond.levels[depth - 1];
            t = level.cur_if;
            l = level.line;
            m = level.limit;
            depth -= 1;
        }
        self.print_ln();
        if self.eqtb.int_par(TRACING_NESTING_CODE) > 1 {
            self.show_context();
        }
        if self.history == SPOTLESS {
            self.history = WARNING_ISSUED;
        }
    }

    // etex.ch §28: if_warning, when a conditional ends that began in a
    // different input file.
    pub fn if_warning(&mut self) {
        let file = self.in_open;
        if file >= self.cond.if_stack.len() {
            return;
        }
        let mut i = file;
        let mut warned = false;
        let depth = self.cond.depth();
        while i > 0 && i < self.cond.if_stack.len() && self.cond.if_stack[i] == depth {
            warned = true;
            self.cond.if_stack[i] = depth.saturating_sub(1);
            i -= 1;
        }
        if warned && self.eqtb.int_par(TRACING_NESTING_CODE) > 0 {
            self.print_nl("Warning: end of ");
            self.print_cmd_chr(IF_TEST, self.cond.cur_if);
            if self.cond.line != 0 {
                self.print_str(" entered on line ");
                self.print_int(self.cond.line);
            }
            self.print_str(" of a different file");
            self.print_ln();
            if self.eqtb.int_par(TRACING_NESTING_CODE) > 1 {
                self.show_context();
            }
            if self.history == SPOTLESS {
                self.history = WARNING_ISSUED;
            }
        }
    }

    /// etex.ch §28 `group_warning`: a group entered in one file ended in
    /// another.  Only reported when `\tracingnesting>0`.
    pub fn group_warning(&mut self, group: u8, line: i32) {
        let tracing = self.eqtb.int_par(TRACING_NESTING_CODE);
        if tracing <= 0 {
            return;
        }
        let level = self.eqtb.cur_level.get();
        self.print_nl("Warning: end of ");
        self.print_group(group, level, line, true);
        self.print_str(" of a different file");
        self.print_ln();
        if tracing > 1 {
            self.show_context();
        }
        if self.history == SPOTLESS {
            self.history = WARNING_ISSUED;
        }
    }

}

pub fn expand_if(vm: &mut Vm) {
    vm.conditional();
}

pub fn expand_fi_or_else(vm: &mut Vm) {
    vm.do_fi_or_else();
}

pub fn expand_unless(vm: &mut Vm) {
    vm.do_unless();
}

pub fn register(r: &mut Registry) {
    r.primitive("if", IF_TEST, IF_CHAR_CODE);
    r.primitive("ifcat", IF_TEST, IF_CAT_CODE);
    r.primitive("ifnum", IF_TEST, IF_INT_CODE);
    r.primitive("ifdim", IF_TEST, IF_DIM_CODE);
    r.primitive("ifodd", IF_TEST, IF_ODD_CODE);
    r.primitive("ifvmode", IF_TEST, IF_VMODE_CODE);
    r.primitive("ifhmode", IF_TEST, IF_HMODE_CODE);
    r.primitive("ifmmode", IF_TEST, IF_MMODE_CODE);
    r.primitive("ifinner", IF_TEST, IF_INNER_CODE);
    r.primitive("ifvoid", IF_TEST, IF_VOID_CODE);
    r.primitive("ifhbox", IF_TEST, IF_HBOX_CODE);
    r.primitive("ifvbox", IF_TEST, IF_VBOX_CODE);
    r.primitive("ifx", IF_TEST, IFX_CODE);
    r.primitive("ifeof", IF_TEST, IF_EOF_CODE);
    r.primitive("iftrue", IF_TEST, IF_TRUE_CODE);
    r.primitive("iffalse", IF_TEST, IF_FALSE_CODE);
    r.primitive("ifcase", IF_TEST, IF_CASE_CODE);
    r.primitive("fi", FI_OR_ELSE, FI_CODE as i32);
    r.primitive("or", FI_OR_ELSE, OR_CODE as i32);
    r.primitive("else", FI_OR_ELSE, ELSE_CODE as i32);
    r.primitive("unless", EXPAND_AFTER, 1);
    r.primitive("ifdefined", IF_TEST, IF_DEF_CODE);
    r.primitive("ifcsname", IF_TEST, IF_CS_CODE);
    r.primitive("iffontchar", IF_TEST, IF_FONT_CHAR_CODE);
    r.primitive("ifincsname", IF_TEST, IF_IN_CSNAME_CODE);
    r.primitive("ifpdfprimitive", IF_TEST, IF_PDFPRIMITIVE_CODE);
    r.primitive("ifpdfabsnum", IF_TEST, IF_PDFABS_NUM_CODE);
    r.primitive("ifpdfabsdim", IF_TEST, IF_PDFABS_DIM_CODE);
    r.expand_handler(IF_TEST, expand_if);
    r.expand_handler(FI_OR_ELSE, expand_fi_or_else);
    r.expand_handler(EXPAND_AFTER, crate::expand::expand_after_dispatch);
}

/// `\currentiflevel`, `\currentiftype` and `\currentifbranch`
/// (`etex.ch` §28).  Called from the scanner with the command code.
pub fn current_if_level(vm: &Vm) -> i32 {
    vm.cond.depth() as i32
}

pub fn current_if_type(vm: &Vm) -> i32 {
    if vm.cond.levels.is_empty() {
        0
    } else if vm.cond.cur_if < UNLESS_CODE {
        vm.cond.cur_if + 1
    } else {
        -(vm.cond.cur_if - UNLESS_CODE + 1)
    }
}

pub fn current_if_branch(vm: &Vm) -> i32 {
    match vm.cond.limit {
        OR_CODE | ELSE_CODE => 1,
        FI_CODE => -1,
        _ => 0,
    }
}


