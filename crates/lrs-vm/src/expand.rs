//! Expansion: macros, `\expandafter`, `\csname`, `\the` (`tex.web` §366-399).

use crate::cmd::*;
use crate::eqtb::*;
use crate::ids::*;
use crate::registry::Registry;
use crate::token::*;
use crate::{
    ABSORBING, INSERTED, InputName, LexState, MACRO, MATCHING, NORMAL, V_TEMPLATE, Vm,
};

// `convert` command codes (`etex.ch` §27.468, `pdftex.web` §50).
pub const ETEX_REVISION_CODE: i32 = 5;
pub const EXPANDED_CODE: i32 = 6;
pub const JOB_NAME_CODE: i32 = 33;
pub const ETEX_REVISION: &str = ".6";

impl Vm {
    // §366: expand.  Save the quantities the basic scanners communicate
    // through globals, so a nested expansion cannot clobber them.
    pub fn expand(&mut self) {
        let cv = self.cur_val.clone();
        let co = self.cur_order;
        let ra = self.radix;
        self.expand_inner();
        self.cur_val = cv;
        self.cur_order = co;
        self.radix = ra;
    }

    /// Re-enter the expansion dispatcher at its `reswitch` label
    /// (`etex.ch` §25.366).
    pub(crate) fn expand_reswitch(&mut self) {
        self.expand_inner();
    }

    fn expand_inner(&mut self) {
        if self.cur_cmd >= CALL && self.cur_cmd < END_TEMPLATE {
            self.macro_call();
            return;
        }
        if self.cur_cmd >= END_TEMPLATE {
            self.cur_cs = CsId(FROZEN_ENDV as u32);
            self.cur_cmd = ENDV;
            self.cur_chr = 0;
            return;
        }
        if self.cur_cmd < CALL {
            // tex.web §366 `<Expand a nonmacro>`: `if tracing_commands>1
            // then show_cur_cmd_chr` before the expandable command runs.
            if self.eqtb.int_par(TRACING_COMMANDS_CODE) > 1 {
                self.show_cur_cmd_chr();
            }
            // §366: the expandable commands are table-driven, so the
            // conditional and input modules can register theirs without
            // editing this dispatcher.
            match self.handlers.expand(self.cur_cmd) {
                Some(handler) => handler(self),
                None => {
                    self.print_err("Undefined control sequence");
                    self.help(&[
                        "The control sequence at the end of the top line",
                        "of your error message was never \\def'ed. If you have",
                        "misspelled it (e.g., `\\hobx'), type `I' and the correct",
                        "spelling (e.g., `I\\hbox'). Otherwise just continue,",
                        "and I'll forget about whatever was undefined.",
                    ]);
                    self.error();
                }
            }
        }
    }

    pub(crate) fn insert_relax(&mut self) {
        let tok = Token::cs(self.cur_cs);
        self.cur_tok = tok;
        self.back_input();
        self.cur_tok = Token::cs(CsId(FROZEN_RELAX as u32));
        self.back_input();
        if self.cur_input().state == LexState::TokenList {
            self.cur_input_mut().index = INSERTED;
        }
    }

    // §368: \csname.
    fn do_cs_name(&mut self) {
        let mut chars: Vec<Token> = Vec::new();
        let saved_in_csname = self.is_in_csname;
        self.is_in_csname = true;
        loop {
            self.get_x_token();
            if self.cur_cs != CsId::NONE {
                break;
            }
            chars.push(self.cur_tok);
        }
        self.is_in_csname = saved_in_csname;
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
        let cs = match chars.len() {
            0 => CsId(NULL_CS as u32),
            1 => CsId((SINGLE_BASE + chars[0].byte().unwrap_or(0) as usize) as u32),
            _ => {
                let mut name = Vec::with_capacity(chars.len());
                for t in &chars {
                    name.push(t.byte().unwrap_or(0));
                }
                self.id_lookup(&name)
            }
        };
        if self.eqtb.cmd(cs) == UNDEFINED_CS {
            self.eq_define(cs, Meaning::new(RELAX, Payload::Int(256)));
        }
        self.cur_cs = cs;
        self.cur_tok = Token::cs(cs);
        self.back_input();
    }

    /// `scan_general_text` (`etex.ch` §27.476): a balanced token list, as
    /// used by `\unexpanded`, `\detokenize` and `\showtokens`.
    pub(crate) fn scan_general_text(&mut self) -> TokenList {
        let save_status = self.scanner_status;
        let save_warning = self.warning_index;
        self.scanner_status = ABSORBING;
        self.warning_index = self.cur_cs;
        self.scan_left_brace();
        let mut list = Vec::new();
        let mut unbalance = 1i32;
        loop {
            self.get_token();
            if self.done {
                break;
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
            }
            list.push(self.cur_tok);
        }
        self.scanner_status = save_status;
        self.warning_index = save_warning;
        TokenList::new(list)
    }

    /// `tokens_to_string` (`pdftex.web` §50): print a token list as bytes.
    pub(crate) fn tokens_to_string(&mut self, list: &TokenList) -> Vec<u8> {
        let old = self.selector;
        self.selector = crate::NEW_STRING;
        self.string_buf.clear();
        self.show_token_list(list.as_slice(), 0, None, 10_000_000);
        self.selector = old;
        std::mem::take(&mut self.string_buf)
    }

    /// Convert a string to character tokens, as `str_toks` does.
    pub(crate) fn string_tokens(bytes: &[u8]) -> TokenList {
        TokenList::new(
            bytes
                .iter()
                .map(|&b| if b == b' ' { Token::space() } else { Token::other(b) })
                .collect(),
        )
    }

    // §390-399: macro_call.
    pub fn macro_call(&mut self) {
        let save_status = self.scanner_status;
        let save_warning = self.warning_index;
        self.warning_index = self.cur_cs;
        let body = self
            .eqtb
            .payload(self.cur_cs)
            .macro_list()
            .unwrap_or_default();
        let mut r = 0usize;
        let mut n = 0usize;
        let mut pstack: Vec<Vec<Token>> = Vec::new();
        if self.eqtb.int_par(TRACING_MACROS_CODE) > 0 {
            self.begin_diagnostic();
            self.print_ln();
            self.print_cs(self.warning_index);
            self.token_show(body.clone());
            self.end_diagnostic(false);
        }
        let len = body.len();
        let at = |i: usize| -> Token { body.get(i).copied().unwrap_or(Token::end_match()) };
        if len == 0 || !at(r).is_end_match() {
            self.scanner_status = MATCHING;
            let mut unbalance: i32 = 0;
            self.long_state = self.eqtb.eq_type(self.cur_cs.0 as usize);
            if self.long_state >= OUTER_CALL {
                self.long_state -= 2;
            }
            'outer: loop {
                self.temp_head.clear();
                let tok = at(r);
                let mut s: Option<usize> = None;
                let mut match_chr = b'#';
                if let Some(byte) = tok.match_byte() {
                    match_chr = byte;
                    s = Some(r + 1);
                    r += 1;
                }
                let mut m: i32 = 0;
                'param: loop {
                    self.get_token();
                    if self.done {
                        return;
                    }
                    if self.cur_tok == at(r) {
                        r += 1;
                        let t = at(r);
                        if t.is_match() || t.is_end_match() {
                            if self.cur_tok.is_left_brace() {
                                self.align_state -= 1;
                            }
                            // found
                            if s.is_some() {
                                let mut param = self.temp_head.clone();
                                if m == 1 && param.last().map(|t| t.is_brace()).unwrap_or(false) {
                                    if param.len() >= 2 {
                                        param = param[1..param.len() - 1].to_vec();
                                    } else {
                                        param.clear();
                                    }
                                }
                                pstack.push(param);
                                n += 1;
                                if self.eqtb.int_par(TRACING_MACROS_CODE) > 0 {
                                    self.begin_diagnostic();
                                    self.print_nl("");
                                    self.print_char(match_chr as i32);
                                    self.print_int(n as i32);
                                    self.print_str("<-");
                                    let pl = pstack[n - 1].clone();
                                    self.show_token_list(&pl, 0, None, 1000);
                                    self.end_diagnostic(false);
                                }
                            }
                            if at(r).is_end_match() {
                                break 'outer;
                            }
                            continue 'outer;
                        } else {
                            continue 'param;
                        }
                    }
                    // §391: contribute recently matched tokens.
                    if let Some(sidx) = s {
                        if sidx != r {
                            let mut t = sidx;
                            let mut continue_delim = false;
                            loop {
                                self.temp_head.push(at(t));
                                m += 1;
                                let mut u = t + 1;
                                let mut v = sidx;
                                loop {
                                    if u == r {
                                        if self.cur_tok == at(v) {
                                            r = v + 1;
                                            continue_delim = true;
                                        }
                                        break;
                                    }
                                    if at(u) != at(v) {
                                        break;
                                    }
                                    u += 1;
                                    v += 1;
                                }
                                if continue_delim {
                                    break;
                                }
                                t += 1;
                                if t == r {
                                    break;
                                }
                            }
                            if continue_delim {
                                continue 'param;
                            }
                            r = sidx;
                        }
                    } else {
                        // A compulsory token did not match (s = null).
                        self.print_err("Use of ");
                        self.sprint_cs(self.warning_index);
                        self.print_str(" doesn't match its definition");
                        self.help(&[
                            "If you say, e.g., `\\def\\a1{...}', then you must always",
                            "put `1' after `\\a', since control sequence names are",
                            "made up of letters only. The macro here has not been",
                            "followed by the required stuff, so I'm ignoring it.",
                        ]);
                        self.error();
                        self.scanner_status = save_status;
                        self.warning_index = save_warning;
                        return;
                    }
                    if self.cur_tok == Token::cs(self.par_loc) && self.long_state != LONG_CALL {
                        if self.long_state == CALL {
                            self.runaway();
                            self.print_err("Paragraph ended before ");
                            self.sprint_cs(self.warning_index);
                            self.print_str(" was complete");
                            self.help(&[
                                "I suspect you've forgotten a `}', causing me to apply this",
                                "control sequence to too much text. How can we recover?",
                                "My plan is to forget the whole thing and hope for the best.",
                            ]);
                            self.back_error();
                        }
                        self.align_state -= unbalance;
                        self.scanner_status = save_status;
                        self.warning_index = save_warning;
                        return;
                    }
                    if self.cur_tok.is_brace() {
                        if self.cur_tok.is_left_brace() {
                            // §394: contribute an entire group.
                            unbalance = 1;
                            loop {
                                let tok = self.cur_tok;
                                self.temp_head.push(tok);
                                self.get_token();
                                if self.done {
                                    return;
                                }
                                if self.cur_tok == Token::cs(self.par_loc)
                                    && self.long_state != LONG_CALL
                                {
                                    if self.long_state == CALL {
                                        self.runaway();
                                        self.print_err("Paragraph ended before ");
                                        self.sprint_cs(self.warning_index);
                                        self.print_str(" was complete");
                                        self.help(&[
                                            "I suspect you've forgotten a `}', causing me to apply this",
                                            "control sequence to too much text. How can we recover?",
                                            "My plan is to forget the whole thing and hope for the best.",
                                        ]);
                                        self.back_error();
                                    }
                                    self.align_state -= unbalance;
                                    self.scanner_status = save_status;
                                    self.warning_index = save_warning;
                                    return;
                                }
                                if self.cur_tok.is_brace() {
                                    if self.cur_tok.is_left_brace() {
                                        unbalance += 1;
                                    } else {
                                        unbalance -= 1;
                                        if unbalance == 0 {
                                            break;
                                        }
                                    }
                                }
                            }
                            let tok = self.cur_tok;
                            self.temp_head.push(tok);
                        } else {
                            // §393: report an extra right brace.
                            self.back_input();
                            self.print_err("Argument of ");
                            self.sprint_cs(self.warning_index);
                            self.print_str(" has an extra }");
                            self.help(&[
                                "I've run across a `}' that doesn't seem to match anything.",
                                "For example, `\\def\\a#1{...}' and `\\a}' would produce",
                                "this error. If you simply proceed now, the `\\par' that",
                                "I've just inserted will cause me to report a runaway",
                                "argument that might be the root of the problem. But if",
                                "your `}' was spurious, just type `2' and it will go away.",
                            ]);
                            self.align_state += 1;
                            self.long_state = CALL;
                            self.cur_tok = Token::cs(self.par_loc);
                            self.ins_error();
                            continue 'param;
                        }
                    } else if self.cur_tok.is_space()
                        && matches!(at(r).kind(), TokenKind::Match(_) | TokenKind::EndMatch)
                    {
                        continue 'param;
                    } else {
                        let tok = self.cur_tok;
                        self.temp_head.push(tok);
                    }
                    m += 1;
                    let t = at(r);
                    if !matches!(t.kind(), TokenKind::Match(_) | TokenKind::EndMatch) {
                        continue 'param;
                    }
                    // `found` reached with a delimiter for a non-empty `s`.
                    if s.is_some() {
                        let mut param = self.temp_head.clone();
                        if m == 1 && param.last().map(|t| t.is_brace()).unwrap_or(false) {
                            if param.len() >= 2 {
                                param = param[1..param.len() - 1].to_vec();
                            } else {
                                param.clear();
                            }
                        }
                        pstack.push(param);
                        n += 1;
                        if self.eqtb.int_par(TRACING_MACROS_CODE) > 0 {
                            self.begin_diagnostic();
                            self.print_nl("");
                            self.print_char(match_chr as i32);
                            self.print_int(n as i32);
                            self.print_str("<-");
                            let pl = pstack[n - 1].clone();
                            self.show_token_list(&pl, 0, None, 1000);
                            self.end_diagnostic(false);
                        }
                    }
                    if at(r).is_end_match() {
                        break 'outer;
                    }
                    continue 'outer;
                }
            }
        }
        // §398: feed the macro body and parameters to the scanner.
        while self.cur_input().state == LexState::TokenList
            && self.cur_input().loc >= self.cur_input().list.len()
            && self.cur_input().index != V_TEMPLATE
        {
            self.end_token_list();
        }
        let body_pos = r + 1;
        self.begin_token_list(body, MACRO);
        let idx = self.input_stack.len() - 1;
        self.input_stack[idx].name = InputName::Macro(self.warning_index);
        self.input_stack[idx].loc = body_pos;
        if n > 0 {
            for p in pstack.into_iter().take(n) {
                let list = TokenList::new(p);
                self.param_stack.push(list);
            }
        }
        self.scanner_status = save_status;
        self.warning_index = save_warning;
    }
}

// §366-368: expandable non-macro handlers.

fn expand_after(vm: &mut Vm) {
    vm.get_token();
    let t = vm.cur_tok;
    vm.get_token();
    if vm.cur_cmd > MAX_COMMAND {
        vm.expand();
    } else {
        vm.back_input();
    }
    vm.cur_tok = t;
    vm.back_input();
}

/// §366 / etex.ch §25.367: `\expandafter` and the `\unless` prefix share
/// one command code; `chr_code` selects the behaviour.
pub(crate) fn expand_after_dispatch(vm: &mut Vm) {
    if vm.cur_chr == 0 {
        expand_after(vm);
    } else {
        vm.do_unless();
    }
}

fn expand_no_expand(vm: &mut Vm) {
    if vm.cur_chr == 1 {
        vm.do_pdfprimitive();
        return;
    }
    let save = vm.scanner_status;
    vm.scanner_status = NORMAL;
    vm.get_token();
    vm.scanner_status = save;
    let t = vm.cur_tok;
    vm.back_input();
    if t.is_cs() {
        let marker = Token::cs(CsId(FROZEN_DONT_EXPAND as u32));
        let list = TokenList::new(vec![marker, t]);
        let idx = vm.input_stack.len() - 1;
        let level = &mut vm.input_stack[idx];
        level.list = list;
        level.start = 0;
        level.loc = 0;
    }
}

fn expand_cs_name(vm: &mut Vm) {
    vm.do_cs_name();
}

fn expand_convert(vm: &mut Vm) {
    vm.conv_toks();
}

fn expand_the(vm: &mut Vm) {
    vm.ins_the_toks();
}

/// Register the expansion primitives this module implements.
pub fn register(r: &mut Registry) {
    r.frozen(FROZEN_RELAX, "relax", RELAX, 256);
    r.frozen(FROZEN_END_TEMPLATE, "endtemplate", END_TEMPLATE, 0);
    r.frozen(FROZEN_ENDV, "endtemplate", ENDV, 0);
    r.frozen(FROZEN_DONT_EXPAND, "notexpanded:", DONT_EXPAND, 0);
    r.primitive("relax", RELAX, 256);
    r.primitive("expandafter", EXPAND_AFTER, 0);
    r.primitive("noexpand", NO_EXPAND, 0);
    r.primitive("csname", CS_NAME, 0);
    r.primitive("endcsname", END_CS_NAME, 0);
    r.primitive("the", THE, 0);
    r.primitive("number", CONVERT, 0);
    r.primitive("romannumeral", CONVERT, 1);
    r.primitive("string", CONVERT, 2);
    r.primitive("meaning", CONVERT, 3);
    r.primitive("eTeXrevision", CONVERT, ETEX_REVISION_CODE);
    r.primitive("expanded", CONVERT, EXPANDED_CODE);
    r.primitive("jobname", CONVERT, JOB_NAME_CODE);
    r.expand_handler(CONVERT, expand_convert);
    r.primitive("unexpanded", THE, 1);
    r.primitive("detokenize", THE, 5);
    r.primitive("showtokens", XRAY, 5);
    r.expand_handler(EXPAND_AFTER, expand_after_dispatch);
    r.expand_handler(NO_EXPAND, expand_no_expand);
    r.expand_handler(CS_NAME, expand_cs_name);
    r.expand_handler(CONVERT, expand_convert);
    r.expand_handler(THE, expand_the);
}
