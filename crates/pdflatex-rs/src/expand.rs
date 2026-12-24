//! Expansion: macros, `\expandafter`, `\csname`, `\the` (`tex.web` §366-399).

use crate::cmd::*;
use crate::eqtb::*;
use crate::ids::*;
use crate::registry::Registry;
use crate::token::*;
use crate::{
    ABSORBING, INSERTED, LexState, MACRO, MATCHING, NORMAL, ParamSpan, SourceKind, U_TEMPLATE,
    V_TEMPLATE, Vm,
};

// `convert` command codes (`etex.ch` §27.468, `pdftex.web` §50).
pub const ETEX_REVISION_CODE: i32 = 5;
pub const EXPANDED_CODE: i32 = 6;
pub const JOB_NAME_CODE: i32 = 33;
pub const ETEX_REVISION: &str = ".6";

struct GroupScanStep {
    copy_end: usize,
    next_idx: usize,
    closed: Option<Token>,
    hit_end: bool,
}

#[inline(always)]
fn scan_macro_group_slice(
    slice: &[Token],
    run_start: usize,
    end: usize,
    fast: &[FastMeaning],
    par_idx: usize,
    allow_par: bool,
    strip_close: bool,
    align_state: &mut i32,
    unbal: &mut i32,
) -> GroupScanStep {
    let mut idx = run_start;
    let mut align = *align_state;
    let mut ub = *unbal;
    while idx < end {
        let t = slice[idx];
        let raw = t.raw();
        if raw >= CS_TOKEN_FLAG {
            let cs_idx = (raw - CS_TOKEN_FLAG) as usize;
            let cmd = fast[cs_idx].cmd;
            if (allow_par || cs_idx != par_idx)
                && cmd < OUTER_CALL
                && (align != 0 || cmd.wrapping_sub(TAB_MARK) > 1)
            {
                idx += 1;
            } else {
                *align_state = align;
                *unbal = ub;
                return GroupScanStep {
                    copy_end: idx,
                    next_idx: idx,
                    closed: None,
                    hit_end: false,
                };
            }
        } else {
            let cat = (raw >> 8) as u16;
            if cat.wrapping_sub(MAC_PARAM) <= (OTHER_CHAR - MAC_PARAM) {
                idx += 1;
            } else if cat == RIGHT_BRACE {
                align -= 1;
                ub -= 1;
                if ub == 0 {
                    *align_state = align;
                    *unbal = 0;
                    return GroupScanStep {
                        copy_end: if strip_close { idx } else { idx + 1 },
                        next_idx: idx + 1,
                        closed: Some(t),
                        hit_end: false,
                    };
                }
                idx += 1;
            } else if cat == LEFT_BRACE {
                align += 1;
                ub += 1;
                idx += 1;
            } else if cat == MATH_SHIFT
                || (cat == TAB_MARK && align != 0)
                || cat == ESCAPE
                || cat == INVALID_CHAR
            {
                idx += 1;
            } else {
                *align_state = align;
                *unbal = ub;
                return GroupScanStep {
                    copy_end: idx,
                    next_idx: idx,
                    closed: None,
                    hit_end: false,
                };
            }
        }
    }
    *align_state = align;
    *unbal = ub;
    GroupScanStep {
        copy_end: end,
        next_idx: end,
        closed: None,
        hit_end: true,
    }
}

/// Small stack-allocated byte buffer for `\csname` / `\ifcsname` names,
/// avoiding a heap allocation for ordinary control-sequence names while
/// falling back to a `Vec` for names longer than 64 bytes.
pub(crate) struct SmallCsName {
    inline: [u8; 64],
    len: usize,
    heap: Vec<u8>,
}

impl SmallCsName {
    #[inline]
    pub(crate) fn new() -> Self {
        Self {
            inline: [0; 64],
            len: 0,
            heap: Vec::new(),
        }
    }

    #[inline(always)]
    pub(crate) fn push(&mut self, b: u8) {
        if self.heap.is_empty() && self.len < self.inline.len() {
            self.inline[self.len] = b;
            self.len += 1;
        } else {
            self.push_slow(b);
        }
    }

    #[cold]
    #[inline(never)]
    fn push_slow(&mut self, b: u8) {
        if self.heap.is_empty() {
            self.heap.reserve(128);
            self.heap.extend_from_slice(&self.inline);
        }
        self.heap.push(b);
    }

    #[inline]
    pub(crate) fn as_slice(&self) -> &[u8] {
        if !self.heap.is_empty() {
            &self.heap
        } else {
            &self.inline[..self.len]
        }
    }
}

impl Vm {
    // §366: expand.  Save the quantities the basic scanners communicate
    // through globals, so a nested expansion cannot clobber them.
    pub fn expand(&mut self) {
        let cv = std::mem::replace(&mut self.cur_val, crate::scan::ScannedValue::Int(0));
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
            // §366 `<Insert a token containing frozen_endv>`: insert the
            // ordinary endv token and leave the endtemplate command current.
            // `x_token` then completes the conversion on its next get_next;
            // `get_x_token` has its own direct branch for this case.
            self.cur_cs = CsId(FROZEN_ENDV as u32);
            self.cur_tok = Token::cs(CsId(FROZEN_ENDV as u32));
            self.back_input();
            self.cur_cmd = END_TEMPLATE;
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

    /// Consume the literal letter/other prefix of a name directly from a
    /// token list. Those tokens can neither expand nor change alignment.
    pub(crate) fn append_csname_chars(&mut self, name: &mut SmallCsName) {
        if self.primitive_payload.is_some() {
            return;
        }
        let state = &mut self.state;
        let Some(lvl) = state.input_stack.last_mut() else {
            return;
        };
        if lvl.state != LexState::TokenList {
            return;
        }
        let remaining = if let Some(list) = &lvl.list {
            list.as_slice().get(lvl.loc..).unwrap_or_default()
        } else if lvl.source_kind == SourceKind::Param {
            let pos = lvl.start + lvl.loc;
            let end = (lvl.aux as usize).min(state.param_tokens.len());
            if pos < end {
                &state.param_tokens[pos..end]
            } else {
                &[]
            }
        } else {
            return;
        };
        let mut consumed = 0;
        let mut last = Token::none();
        for &token in remaining {
            let raw = token.raw();
            let cat = raw >> 8;
            if cat != LETTER as u32 && cat != OTHER_CHAR as u32 {
                break;
            }
            name.push(raw as u8);
            last = token;
            consumed += 1;
        }
        if consumed != 0 {
            // The next expansion sees the same current token as when
            // get_x_token delivers each character individually.
            lvl.loc += consumed;
            state.cur_tok = last;
            state.cur_cs = CsId::NONE;
            state.cur_cmd = (last.raw() >> 8) as u16;
            state.cur_chr = last.raw() as u8 as i32;
        }
    }

    // §368: \csname.  The name is a byte string, so the scan collects the
    // same `byte().unwrap_or(0)` values directly: no token vector plus a
    // second byte copy for multiletter names.  `Token::byte` is pure and
    // `get_x_token` has already fixed `cur_tok` at this point.
    fn do_cs_name(&mut self) {
        let mut name = SmallCsName::new();
        let saved_in_csname = self.is_in_csname;
        self.is_in_csname = true;
        loop {
            self.append_csname_chars(&mut name);
            self.get_x_token();
            if self.cur_cs != CsId::NONE {
                break;
            }
            name.push(self.cur_tok.byte().unwrap_or(0));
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
        let name_bytes = name.as_slice();
        let cs = match name_bytes.len() {
            0 => CsId(NULL_CS as u32),
            1 => CsId((SINGLE_BASE + name_bytes[0] as usize) as u32),
            _ => self.id_lookup(name_bytes),
        };
        if self.eqtb.cmd(cs) == UNDEFINED_CS {
            self.eq_define(cs, Meaning::new(RELAX, Payload::Int(256)));
        }
        self.cur_cs = cs;
        self.cur_tok = Token::cs(cs);
        self.back_input();
    }

    /// `scan_general_text` (`etex.ch` §27.476): append a balanced token list
    /// into `out`, using the fast token-list scanner for contiguous runs.
    pub(crate) fn scan_general_text_into(&mut self, out: &mut Vec<Token>) {
        let save_status = self.scanner_status;
        let save_warning = self.warning_index;
        self.scanner_status = ABSORBING;
        self.warning_index = self.cur_cs;
        self.scan_left_brace();
        let mut unbalance = 1i32;
        loop {
            if self.primitive_payload.is_some() {
                self.clear_primitive_payload();
            }
            if self.scan_balanced_tokens_fast(false, &mut unbalance, out) {
                break;
            }
            if self.done {
                break;
            }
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
            out.push(self.cur_tok);
        }
        self.scanner_status = save_status;
        self.warning_index = save_warning;
    }

    /// `scan_general_text` (`etex.ch` §27.476): a balanced token list, as
    /// used by `\unexpanded`, `\detokenize` and `\showtokens`.
    pub(crate) fn scan_general_text(&mut self) -> TokenList {
        let mut buf = self.take_scan_toks_buf();
        self.scan_general_text_into(&mut buf);
        let list = TokenList::from_slice(&buf);
        self.put_scan_toks_buf(buf);
        list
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

    /// Pop exhausted token-list frames before installing a macro expansion
    /// (§390), checking the top frame with a single stack lookup per iteration.
    #[inline]
    fn pop_exhausted_for_macro(&mut self) {
        loop {
            let state = &mut self.state;
            let Some(lvl) = state.input_stack.last() else {
                return;
            };
            if lvl.state != LexState::TokenList
                || lvl.loc < lvl.token_list_len()
                || lvl.index == V_TEMPLATE
            {
                return;
            }
            if state.input_stack.len() <= 1 || lvl.index == U_TEMPLATE {
                self.end_token_list();
            } else {
                if lvl.index == MACRO {
                    let param_start = lvl.limit;
                    state.release_macro_arguments(param_start);
                }
                state.input_stack.pop();
            }
        }
    }

    #[cold]
    #[inline(never)]
    fn abort_macro_arg_scan(
        &mut self,
        call_tok_base: usize,
        saved_pin: usize,
        saved_reclaim: usize,
        saved_arg_start: usize,
        saved_open_brace: Token,
    ) {
        let reclaim = self.state.param_reclaim_to;
        self.state.param_tokens_pin = saved_pin;
        self.state.param_reclaim_to = saved_reclaim;
        self.param_scan_arg_start = saved_arg_start;
        self.param_scan_open_brace = saved_open_brace;
        if saved_pin == usize::MAX {
            self.state.param_tokens.truncate(reclaim);
        } else {
            self.state.param_tokens.truncate(call_tok_base);
            self.state.param_reclaim_to = self.state.param_reclaim_to.min(reclaim);
        }
    }

    // §390-399: macro_call.
    pub fn macro_call(&mut self) {
        // Fast path for zero-parameter macros without tracing: no argument
        // scanning, no `param_stack` traffic, and empty bodies skip even
        // touching `eqtb.meanings` or pushing a level.
        let cs = self.cur_cs;
        let tracing_macros = self.eqtb.int_par(TRACING_MACROS_CODE) > 0;
        if !tracing_macros {
            let fm = self.eqtb.fast[cs.0 as usize];
            if fm.is_no_args() {
                self.pop_exhausted_for_macro();
                if !fm.is_empty_body() {
                    let body = self.eqtb.payload(cs).macro_list().unwrap_or_default();
                    self.begin_macro_token_list(body, cs, 1);
                }
                return;
            }
        }

        // Arguments are scanned directly into `param_tokens` above a pinned
        // watermark so ordinary (non-tail) calls do a single copy with zero
        // intermediate staging traffic. Any exhausted parent macro frames
        // popped during scanning or tail-call cleanup defer `param_tokens`
        // reclamation into `param_reclaim_to`, compacted once at commit time.
        let save_status = self.scanner_status;
        let save_warning = self.warning_index;
        self.warning_index = cs;
        let body = self.eqtb.payload(cs).macro_list().unwrap_or_default();
        let mut r = 0usize;
        let call_tok_base = self.state.param_tokens.len();
        let saved_pin = self.state.param_tokens_pin;
        let saved_reclaim = self.state.param_reclaim_to;
        let saved_arg_start = self.param_scan_arg_start;
        let saved_open_brace = self.param_scan_open_brace;
        self.state.param_tokens_pin = call_tok_base;
        self.state.param_reclaim_to = call_tok_base;
        let mut arg_spans = [ParamSpan { start: 0, end: 0 }; 9];
        let mut n_args = 0usize;
        if tracing_macros {
            self.trace_macro_expansion(body.clone());
        }
        let body_slice = body.as_slice();
        let len = body_slice.len();
        let at = |i: usize| -> Token { body_slice.get(i).copied().unwrap_or(Token::end_match()) };
        if len == 0 || !at(r).is_end_match() {
            self.scanner_status = MATCHING;
            let mut unbalance: i32 = 0;
            self.long_state = self.eqtb.fast[cs.0 as usize].cmd;
            if self.long_state >= OUTER_CALL {
                self.long_state -= 2;
            }
            'outer: loop {
                let arg_start = self.state.param_tokens.len();
                self.param_scan_arg_start = arg_start;
                self.param_scan_open_brace = Token::none();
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
                        self.abort_macro_arg_scan(
                            call_tok_base,
                            saved_pin,
                            saved_reclaim,
                            saved_arg_start,
                            saved_open_brace,
                        );
                        return;
                    }
                    if self.cur_tok == at(r) {
                        r += 1;
                        let t = at(r);
                        if t.is_match() || t.is_end_match() {
                            if self.cur_tok.is_left_brace() {
                                self.align_state -= 1;
                            }
                            let is_end = t.is_end_match();
                            // found (delimited parameter or mandatory delimiter)
                            if s.is_some() {
                                let mut end = self.state.param_tokens.len();
                                if m == 1
                                    && end >= arg_start + 2
                                    && self.state.param_tokens[end - 1].is_brace()
                                {
                                    self.state
                                        .param_tokens
                                        .copy_within(arg_start + 1..end - 1, arg_start);
                                    end -= 2;
                                    self.state.param_tokens.truncate(end);
                                }
                                arg_spans[n_args] = ParamSpan {
                                    start: arg_start as u32,
                                    end: end as u32,
                                };
                                n_args += 1;
                                if tracing_macros {
                                    let arg = self.state.param_tokens[arg_start..end].to_vec();
                                    self.trace_macro_argument(match_chr, n_args, &arg);
                                }
                            }
                            if is_end {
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
                                self.state.param_tokens.push(at(t));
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
                        self.abort_macro_arg_scan(
                            call_tok_base,
                            saved_pin,
                            saved_reclaim,
                            saved_arg_start,
                            saved_open_brace,
                        );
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
                        self.abort_macro_arg_scan(
                            call_tok_base,
                            saved_pin,
                            saved_reclaim,
                            saved_arg_start,
                            saved_open_brace,
                        );
                        self.align_state -= unbalance;
                        self.scanner_status = save_status;
                        self.warning_index = save_warning;
                        return;
                    }
                    if self.cur_tok.is_brace() {
                        if self.cur_tok.is_left_brace() {
                            // §394: contribute an entire group.
                            unbalance = 1;
                            let open_tok = self.cur_tok;
                            let next_t = at(r);
                            let strip_outer =
                                m == 0 && (next_t.is_match() || next_t.is_end_match());
                            if strip_outer {
                                self.param_scan_open_brace = open_tok;
                            } else {
                                self.state.param_tokens.push(open_tok);
                            }
                            if self.primitive_payload.is_some() {
                                self.primitive_payload = None;
                            }
                            loop {
                                if self.scan_macro_group_fast(&mut unbalance, strip_outer) {
                                    break;
                                }
                                if self.done {
                                    self.abort_macro_arg_scan(
                                        call_tok_base,
                                        saved_pin,
                                        saved_reclaim,
                                        saved_arg_start,
                                        saved_open_brace,
                                    );
                                    return;
                                }
                                self.get_token();
                                if self.done {
                                    self.abort_macro_arg_scan(
                                        call_tok_base,
                                        saved_pin,
                                        saved_reclaim,
                                        saved_arg_start,
                                        saved_open_brace,
                                    );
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
                                    self.abort_macro_arg_scan(
                                        call_tok_base,
                                        saved_pin,
                                        saved_reclaim,
                                        saved_arg_start,
                                        saved_open_brace,
                                    );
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
                                            if !strip_outer {
                                                let tok = self.cur_tok;
                                                self.state.param_tokens.push(tok);
                                            }
                                            break;
                                        }
                                    }
                                }
                                let tok = self.cur_tok;
                                self.state.param_tokens.push(tok);
                            }
                            if strip_outer {
                                self.param_scan_open_brace = Token::none();
                            }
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
                        && (at(r).is_match() || at(r).is_end_match())
                    {
                        continue 'param;
                    } else {
                        let tok = self.cur_tok;
                        self.state.param_tokens.push(tok);
                    }
                    m += 1;
                    let t = at(r);
                    if !t.is_match() && !t.is_end_match() {
                        continue 'param;
                    }
                    let is_end = t.is_end_match();
                    // `found` reached for an undelimited parameter: `s` is
                    // always `Some` here (mandatory mismatches returned above),
                    // and any braced group already stripped its outer `{`/`}`.
                    let end = self.state.param_tokens.len();
                    arg_spans[n_args] = ParamSpan {
                        start: arg_start as u32,
                        end: end as u32,
                    };
                    n_args += 1;
                    if tracing_macros {
                        let arg = self.state.param_tokens[arg_start..end].to_vec();
                        self.trace_macro_argument(match_chr, n_args, &arg);
                    }
                    if is_end {
                        break 'outer;
                    }
                    continue 'outer;
                }
            }
        }
        // §398: feed the macro body and parameters to the scanner.
        self.pop_exhausted_for_macro();
        let dest = self.state.param_reclaim_to;
        self.state.param_tokens_pin = saved_pin;
        self.state.param_reclaim_to = saved_reclaim;
        self.param_scan_arg_start = saved_arg_start;
        self.param_scan_open_brace = saved_open_brace;
        let warning = self.warning_index;
        self.begin_macro_token_list(body, warning, r + 1);
        if n_args > 0 {
            if dest == call_tok_base {
                self.state
                    .param_stack
                    .extend_from_slice(&arg_spans[..n_args]);
            } else {
                let cur_end = self.state.param_tokens.len();
                let count = cur_end - call_tok_base;
                if count > 0 {
                    self.state
                        .param_tokens
                        .copy_within(call_tok_base..cur_end, dest);
                }
                self.state.param_tokens.truncate(dest + count);
                let shift = (call_tok_base - dest) as u32;
                for span in &arg_spans[..n_args] {
                    self.state.param_stack.push(ParamSpan {
                        start: span.start - shift,
                        end: span.end - shift,
                    });
                }
            }
        } else if dest < call_tok_base {
            self.state.param_tokens.truncate(dest);
        }
        self.scanner_status = save_status;
        self.warning_index = save_warning;
    }

    /// Fast token-list scanner for a balanced `{...}` group inside
    /// `macro_call`: copies contiguous token runs straight from the active
    /// `List`/`Param` slice into `param_tokens` until the matching `}` closes
    /// (`return true`) or a special token requires `get_token` (`return false`).
    fn scan_macro_group_fast(&mut self, unbalance: &mut i32, strip_close: bool) -> bool {
        loop {
            let state = &mut self.state;
            let lvl = state.input_stack.last_mut().expect("input stack never empty");
            if lvl.state != LexState::TokenList {
                return false;
            }
            let par_idx = state.par_loc.0 as usize;
            let allow_par = state.long_state == LONG_CALL;
            let mut align_state = state.align_state;
            let mut unbal = *unbalance;
            let step = if let Some(list) = &lvl.list {
                let slice = list.as_slice();
                let run_start = lvl.loc;
                let end = slice.len();
                if run_start < end {
                    let s = scan_macro_group_slice(
                        slice,
                        run_start,
                        end,
                        &state.eqtb.fast,
                        par_idx,
                        allow_par,
                        strip_close,
                        &mut align_state,
                        &mut unbal,
                    );
                    if s.copy_end > run_start {
                        state
                            .param_tokens
                            .extend_from_slice(&slice[run_start..s.copy_end]);
                    }
                    lvl.loc = s.next_idx;
                    Some(s)
                } else {
                    None
                }
            } else if lvl.source_kind == SourceKind::Param {
                let base = lvl.start;
                let end = (lvl.aux as usize).min(state.param_tokens.len());
                if base > end {
                    return false;
                }
                let run_start = base + lvl.loc;
                if run_start < end {
                    let s = scan_macro_group_slice(
                        &state.param_tokens,
                        run_start,
                        end,
                        &state.eqtb.fast,
                        par_idx,
                        allow_par,
                        strip_close,
                        &mut align_state,
                        &mut unbal,
                    );
                    if s.copy_end > run_start {
                        state
                            .param_tokens
                            .extend_from_within(run_start..s.copy_end);
                    }
                    lvl.loc = s.next_idx - base;
                    Some(s)
                } else {
                    None
                }
            } else {
                return false;
            };
            if let Some(s) = step {
                state.align_state = align_state;
                *unbalance = unbal;
                if let Some(close_tok) = s.closed {
                    state.cur_cs = CsId::NONE;
                    state.cur_cmd = RIGHT_BRACE;
                    state.cur_chr = (close_tok.raw() & 0xff) as i32;
                    state.cur_tok = close_tok;
                    return true;
                }
                if !s.hit_end {
                    return false;
                }
            }
            if !self.state.pop_exhausted_token_list_fast() {
                self.end_token_list();
                if self.done {
                    return false;
                }
            }
        }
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
        let idx = vm.input_stack.len() - 1;
        let level = &mut vm.input_stack[idx];
        level.set_source(crate::TokenSource::DontExpand(t));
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cmd::BATCH_MODE;
    use crate::snapshot::FormatState;
    use crate::{InputState, TokenSource, Vm};

    fn run_tex(src: &str) -> Vm {
        let mut vm = Vm::new(BATCH_MODE, true).expect("test startup environment");
        vm.history = crate::cmd::SPOTLESS;
        let line = format!(
            "\\catcode`\\{{=1 \\catcode`\\}}=2 \\catcode`\\#=6 \\catcode`\\&=4 {src}\\end"
        );
        vm.store_line(line.as_bytes());
        vm.cur_input_mut().state = LexState::NewLine;
        vm.main_control();
        vm
    }

    fn macro_body_string(vm: &mut Vm, name: &[u8]) -> String {
        let cs = vm.eqtb.lookup(name).expect("macro should exist");
        let list = vm
            .eqtb
            .payload(cs)
            .macro_list()
            .expect("expected macro payload");
        let body = TokenList::from_slice(&list.as_slice()[1..]);
        String::from_utf8_lossy(&vm.tokens_to_string(&body)).into_owned()
    }

    #[test]
    fn token_expansion_hot_path_preserves_tex_semantics_and_snapshots() {
        // 1. Nested non-tail calls, tail recursion, empty/1-tok/multi-tok args,
        //    zero-arg empty/non-empty macros, braced-group scanning, scan_toks
        //    with explicit/implicit #, local/global eqtb.cmds sync, pass_text
        //    with nested conditionals + braces + params, \ifx (ptr_eq, equal
        //    bodies, protected vs unprotected), short + >64-byte \csname/\ifcsname,
        //    and alignment & across expansion/conditional skipping.
        let long_name = "a".repeat(80);
        let tex = format!(
            concat!(
                "\\def\\empty{{}}",
                "\\def\\zero{{Z}}",
                "\\def\\inner#1#2{{[#1|#2]}}",
                "\\def\\outerfn#1#2{{\\inner{{#2}}{{#1}}-#1-#2}}",
                "\\def\\skipcheck#1{{\\iffalse \\iftrue {{{{#1}}}}\\fi \\else OK(#1)\\fi}}",
                "\\def\\a{{foo}}\\let\\b=\\a \\def\\c{{foo}}\\protected\\def\\p{{foo}}",
                "\\let\\hash=# \\def\\withhash#1{{\\def\\mk\\hash\\hash1{{(##1|#1)}}}}",
                "\\withhash{{Q}}",
                "\\def\\localfn{{OUTER}}",
                "{{\\def\\localfn{{INNER}}\\xdef\\resGOne{{\\localfn}}}}",
                "\\xdef\\resGTwo{{\\localfn}}",
                "\\edef\\resNest{{\\outerfn{{}}{{ab}}}}",
                "\\edef\\resZero{{\\empty\\zero}}",
                "\\edef\\resSkip{{\\skipcheck{{hi}}}}",
                "\\edef\\resIfx{{\\ifx\\a\\b 1\\else 0\\fi\\ifx\\a\\c 1\\else 0\\fi\\ifx\\a\\p 1\\else 0\\fi}}",
                "\\edef\\resHash{{\\mk{{R}}}}",
                "\\def\\tailres#1{{\\xdef\\resTail{{#1}}}}",
                "\\def\\tailrun#1#2{{\\ifnum#1>0 \\count0=#1 \\advance\\count0 by -1 ",
                "\\expandafter\\tailrun\\expandafter{{\\the\\count0}}{{#2x}}\\else \\tailres{{#2}}\\fi}}",
                "\\tailrun{{5}}{{}}",
                "\\expandafter\\def\\csname {long}\\endcsname{{LONGVAL}}",
                "\\edef\\resCs{{\\ifcsname {long}\\endcsname Y\\else N\\fi:\\csname {long}\\endcsname}}",
                "\\def\\row{{x\\iffalse {{a&b}}\\else L\\fi & R\\cr}}",
                "\\setbox0=\\vbox{{\\halign{{<#>&<#>\\cr \\row}}}}",
                "\\edef\\resAlign{{\\ifvoid0 V\\else B\\fi}}",
            ),
            long = long_name
        );
        let mut vm = run_tex(&tex);
        assert!(
            !vm.exit_failure(),
            "unexpected TeX failure: fatal={} history={} errors={} help={:?}",
            vm.fatal,
            vm.history,
            vm.error_count,
            vm.help_line
        );
        assert_eq!(macro_body_string(&mut vm, b"resGOne"), "INNER");
        assert_eq!(macro_body_string(&mut vm, b"resGTwo"), "OUTER");
        assert_eq!(macro_body_string(&mut vm, b"resNest"), "[ab|]--ab");
        assert_eq!(macro_body_string(&mut vm, b"resZero"), "Z");
        assert_eq!(macro_body_string(&mut vm, b"resTail"), "xxxxx");
        assert_eq!(macro_body_string(&mut vm, b"resSkip"), "OK(hi)");
        assert_eq!(macro_body_string(&mut vm, b"resIfx"), "110");
        assert_eq!(macro_body_string(&mut vm, b"resHash"), "(R|Q)");
        assert_eq!(macro_body_string(&mut vm, b"resCs"), "Y:LONGVAL");
        assert_eq!(macro_body_string(&mut vm, b"resAlign"), "B");
        assert!(vm.param_stack.is_empty(), "param_stack leaked");
        assert!(vm.param_tokens.is_empty(), "param_tokens leaked");
        // Verify eqtb.fast stays synchronized with eqtb.meanings across
        // local/global definitions and group restores.
        assert_eq!(vm.eqtb.fast.len(), vm.eqtb.meanings.len());
        for (i, m) in vm.eqtb.meanings.iter().enumerate() {
            assert_eq!(
                vm.eqtb.fast[i],
                crate::eqtb::FastMeaning::from_meaning(m),
                "fast[{i}] drifted from meanings[{i}]"
            );
        }

        // 2. Non-\long macro rejects \par inside braced argument while \long accepts it,
        //    and \outer is still caught inside braced arguments and pass_text.
        let vm_par = run_tex("\\def\\nonlong#1{\\def\\tmp{#1}}\\nonlong{a\\par}");
        assert!(vm_par.exit_failure(), "expected runaway \\par error");
        assert!(
            vm_par
                .help_line
                .iter()
                .any(|l| l.contains("causing me to apply this")),
            "unexpected non-\\long help: {:?}",
            vm_par.help_line
        );
        let mut vm_long = run_tex(
            "\\long\\def\\yeslong#1{\\def\\tmp{#1}}\\yeslong{a\\par b}\\def\\resLong{OK}",
        );
        assert!(!vm_long.exit_failure(), "unexpected \\long failure");
        assert_eq!(macro_body_string(&mut vm_long, b"resLong"), "OK");

        let vm_outer = run_tex(
            "\\def\\boom{x}\\def\\wrap#1{\\def\\tmp{#1}}\\def\\go{\\wrap{a\\boom b}}\\outer\\def\\boom{x}\\setbox0=\\vbox{\\go}",
        );
        assert!(vm_outer.exit_failure(), "expected \\outer error in braced arg");
        assert!(
            vm_outer
                .help_line
                .iter()
                .any(|l| l.contains("forgotten a `}'")),
            "unexpected \\outer help: {:?}",
            vm_outer.help_line
        );

        let vm_skip_outer = run_tex(
            "\\def\\boom{x}\\def\\go{\\iffalse a\\boom b\\fi}\\outer\\def\\boom{x}\\setbox0=\\vbox{\\go}",
        );
        assert!(vm_skip_outer.exit_failure(), "expected \\outer error in pass_text");
        assert!(
            vm_skip_outer
                .help_line
                .iter()
                .any(|l| l.contains("forbidden control sequence occurred in skipped text")),
            "unexpected skipped \\outer help: {:?}",
            vm_skip_outer.help_line
        );

        // Bare `&` at align_state == 0 inside a skipped token-list conditional still
        // triggers `insert_v_template` (TeXbook Ch. 22 alignment boundary).
        let vm_skip_align = run_tex(
            "\\def\\badrow{x\\iffalse a&b\\fi\\cr}\\setbox0=\\vbox{\\halign{#&#\\cr\\badrow}}",
        );
        assert!(
            vm_skip_align.exit_failure(),
            "expected alignment/incomplete-if error for bare & inside skipped branch"
        );

        // 3. Structural snapshot capture/restore preserves active ParamSpan & TokenSource::Param.
        let mut snap_vm = Vm::new(BATCH_MODE, true).expect("test startup environment");
        let arg_toks = [Token::letter(b'x'), Token::letter(b'y')];
        snap_vm.state.param_tokens.extend_from_slice(&arg_toks);
        let span = ParamSpan { start: 0, end: 2 };
        snap_vm.state.param_stack.push(span);
        snap_vm.begin_param_token_list(span);
        snap_vm.cur_input_mut().loc = 1;
        assert!(matches!(
            snap_vm.cur_input().source(),
            TokenSource::Param { start: 0, end: 2 }
        ));

        let format = FormatState::capture(snap_vm.state);
        let restored = format.restore().expect("restore structural snapshot");
        assert_eq!(restored.param_stack, vec![ParamSpan { start: 0, end: 2 }]);
        assert_eq!(restored.param_tokens, arg_toks);
        let top: &InputState = restored.input_stack.last().expect("param level");
        assert_eq!(top.index, crate::PARAMETER);
        assert_eq!(top.loc, 1);
        assert_eq!(top.token_list_len(), 2);
        assert_eq!(top.token_at(0, &restored.param_tokens), Some(arg_toks[0]));
        assert_eq!(top.token_at(1, &restored.param_tokens), Some(arg_toks[1]));
    }

    #[test]
    fn get_next_fast_path_handles_backed_up_noexpand_params_braces_and_align_tab() {
        // Exercises try_get_next_fast + get_next_slow + end_token_list across:
        // - List, Param, and BackedUp sources (\expandafter, \noexpand)
        // - Character tokens (LETTER, OTHER_CHAR, SPACER, LEFT_BRACE, RIGHT_BRACE, MATH_SHIFT)
        // - Non-macro CS payloads (\chardef, \countdef, \let to &)
        // - Alignment tab via macro expansion (`\let\tab=&`) at align_state == 0
        let mut vm = run_tex(
            "\\chardef\\cA=65 \\countdef\\cnt=0 \\cnt=7 \\count1=123 \\def\\foo{x}\
             \\def\\wrap#1#2{\\expandafter\\ifx#1#2T\\else F\\fi}\
             \\edef\\res{\\wrap\\foo x|\\wrap\\foo y|\\number\\cA|\\the\\cnt|\\the\\count1|\\string a|\\detokenize{ab}}\
             \\edef\\kept{\\noexpand\\foo}\
             \\let\\tab=&\
             \\setbox0=\\vbox{\\halign{#\\hfil\\tab#\\hfil\\cr a\\tab b\\cr}}\
             \\setbox1=\\hbox{$x+y$}",
        );
        assert!(
            !vm.exit_failure(),
            "unexpected error: {:?} {:?}",
            vm.help_line,
            vm.history
        );
        let res_cs = vm.eqtb.lookup(b"res").expect("res defined");
        let res_str = match vm.eqtb.payload(res_cs).macro_slice() {
            Some(s) => s
                .iter()
                .skip(1)
                .filter_map(|t| t.byte())
                .collect::<Vec<u8>>(),
            None => panic!("expected macro for \\res"),
        };
        assert_eq!(res_str, b"T|F|65|7|123|a|ab");
        let foo_cs = vm.eqtb.lookup(b"foo").expect("foo defined");
        let kept_cs = vm.eqtb.lookup(b"kept").expect("kept defined");
        assert_eq!(
            vm.eqtb.payload(kept_cs).macro_slice(),
            Some(&[Token::end_match(), Token::cs(foo_cs)][..])
        );
        assert!(vm.eqtb.void_box_reg(0).is_some(), "alignment box produced");
        assert!(vm.eqtb.void_box_reg(1).is_some(), "math box produced");
        assert_eq!(vm.eqtb.fast.len(), vm.eqtb.meanings.len());

        // Structural snapshot round-trip of inline `TokenSource::DontExpand`.
        let mut snap_vm = Vm::new(BATCH_MODE, true).expect("test startup environment");
        let marker = Token::cs(CsId(FROZEN_DONT_EXPAND as u32));
        let target = Token::cs(CsId(crate::eqtb::FROZEN_RELAX as u32));
        snap_vm.push_backed_up_token(target);
        snap_vm.cur_input_mut().set_source(TokenSource::DontExpand(target));
        assert_eq!(snap_vm.cur_input().token_list_len(), 2);
        assert_eq!(snap_vm.cur_input().token_list_get(0), Some(marker));
        assert_eq!(snap_vm.cur_input().token_list_get(1), Some(target));
        let restored = FormatState::capture(snap_vm.state)
            .restore()
            .expect("restore DontExpand snapshot");
        let top = restored.input_stack.last().expect("restored top");
        assert_eq!(top.token_list_len(), 2);
        assert_eq!(top.token_list_get(0), Some(marker));
        assert_eq!(top.token_list_get(1), Some(target));
    }

    #[test]
    fn empty_replacement_parameterized_macros_preserve_semantics_tracing_and_errors() {
        // Empty-replacement macros with undelimited and delimited arguments,
        // \expandafter interaction, tail cleanup, \long, \tracingmacros, and errors.
        let mut vm = run_tex(concat!(
            "\\def\\gob#1{}",
            "\\def\\gobtwo#1#2{}",
            "\\def\\dgob#1;{}",
            "\\long\\def\\lgob#1{}",
            "\\def\\wrap#1{\\gob{#1}}",
            "\\def\\next{OK}",
            "\\edef\\rOne{\\expandafter\\next\\gob{abc}Z}",
            "\\edef\\rTwo{\\gobtwo{a{b}c}{d}\\dgob foo;\\lgob{x\\par y}\\wrap{tail}W}",
            "\\tracingmacros=1 \\gob{traced}\\tracingmacros=0 ",
        ));
        assert!(
            !vm.exit_failure(),
            "unexpected failure: history={} help={:?}",
            vm.history,
            vm.help_line
        );
        assert_eq!(macro_body_string(&mut vm, b"rOne"), "OKZ");
        assert_eq!(macro_body_string(&mut vm, b"rTwo"), "W");
        assert!(vm.param_stack.is_empty(), "param_stack leaked");
        assert!(vm.param_tokens.is_empty(), "param_tokens leaked");
        assert_eq!(vm.state.param_tokens_pin, usize::MAX, "pin leaked");

        // Non-\long empty-replacement macro still rejects \par inside argument.
        let vm_par = run_tex("\\def\\gob#1{}\\gob{a\\par b}");
        assert!(vm_par.exit_failure(), "expected runaway \\par error");
        assert!(
            vm_par
                .help_line
                .iter()
                .any(|l| l.contains("causing me to apply this")),
            "unexpected non-\\long help: {:?}",
            vm_par.help_line
        );

        // \outer macro inside empty-replacement argument is still caught.
        let vm_outer = run_tex(
            "\\def\\boom{x}\\def\\gob#1{}\\def\\go{\\gob{a\\boom b}}\\outer\\def\\boom{x}\\setbox0=\\vbox{\\go}",
        );
        assert!(vm_outer.exit_failure(), "expected \\outer error");

        // Extra right brace in empty-replacement argument still errors.
        let vm_brace = run_tex("\\def\\gob#1{}\\gob}");
        assert!(vm_brace.exit_failure(), "expected extra }} error");
    }

    #[test]
    fn empty_replacement_macro_call_retains_frame_for_show_context() {
        let mut vm = Vm::new(NONSTOP_MODE, true).expect("test startup environment");
        vm.selector = crate::TERM_ONLY;
        vm.history = 0;
        vm.files.push(crate::FileData {
            name: "main".to_string(),
            display: "main.tex".to_string(),
            lines: Vec::new(),
            next: 0,
        });
        vm.begin_file_reading(0);
        vm.cur_input_mut().line = 42;
        let cs = vm.id_lookup(b"gobble");
        vm.geq_define(
            cs,
            Meaning {
                cmd: CALL,
                payload: Payload::Macro(TokenList::new(vec![
                    Token::match_marker(b'#'),
                    Token::end_match(),
                ])),
                level: Level::ONE,
            },
        );
        vm.begin_token_list(TokenList::new(vec![Token::letter(b'a')]), INSERTED);
        vm.cur_cs = cs;
        vm.macro_call();
        assert!(matches!(vm.cur_input().name, crate::InputName::Macro(id) if id == cs));
        vm.selector = crate::NEW_STRING;
        vm.string_buf.clear();
        vm.show_context();
        let output = String::from_utf8_lossy(&vm.string_buf);
        assert!(
            output.contains("\\gobble #1->"),
            "expected \\gobble #1-> in show_context output, got:\n{output}"
        );
    }

    #[test]
    fn direct_param_tokens_scan_cross_frame_delimited_and_runaway_diagnostics() {
        // 1. Cross-frame parent-macro pop mid-argument with an ancestor still
        //    live below it, plus delimited single-brace stripping and partial
        //    delimiter rollback.
        let mut vm = run_tex(concat!(
            "\\def\\keep#1#2#3{(#1:",
            "\\mid{#2}{#3}",
            ":#1)}",
            "\\def\\mid#1{\\inner#1}",
            "\\def\\inner#1#2{[#1|#2]}",
            "\\edef\\resCross{\\keep{ANC}{{a{b}c}}{tail}}",
            "\\def\\delim#1,#2;{<#1/#2>}",
            "\\edef\\resDelim{\\delim{ab},{cd};\\delim{a}{b},c;\\delim{{x}},{y};\\delim{},;}",
            "\\def\\part#1ab{[#1]}",
            "\\edef\\resPart{\\part a{x}ab}",
        ));
        assert!(
            !vm.exit_failure(),
            "unexpected failure: history={} help={:?}",
            vm.history,
            vm.help_line
        );
        assert_eq!(macro_body_string(&mut vm, b"resCross"), "(ANC:[a{b}c|tail]:ANC)");
        assert_eq!(
            macro_body_string(&mut vm, b"resDelim"),
            "<ab/cd><{a}{b}/c><{x}/y></>"
        );
        assert_eq!(macro_body_string(&mut vm, b"resPart"), "[a{x}]");
        assert!(vm.param_stack.is_empty(), "param_stack leaked");
        assert!(vm.param_tokens.is_empty(), "param_tokens leaked");
        assert_eq!(vm.state.param_tokens_pin, usize::MAX, "pin leaked");

        // 2. Runaway diagnostics must preserve the omitted leading `{` for
        //    undelimited braced arguments, isolate the failing argument from
        //    prior arguments, and clean up `param_tokens` on abort.
        let run_capture = |src: &str| -> (Vm, String) {
            let mut vm = Vm::new(BATCH_MODE, true).expect("test startup environment");
            vm.history = crate::cmd::SPOTLESS;
            vm.selector = crate::NEW_STRING;
            vm.string_buf.clear();
            let line = format!(
                "\\catcode`\\{{=1 \\catcode`\\}}=2 \\catcode`\\#=6 \\catcode`\\&=4 {src}\\end"
            );
            vm.store_line(line.as_bytes());
            vm.cur_input_mut().state = LexState::NewLine;
            vm.main_control();
            let out = String::from_utf8_lossy(&vm.string_buf).into_owned();
            (vm, out)
        };

        // 2a. Non-\long \par inside undelimited braced arg includes `{`.
        // Note: `selector = NEW_STRING` omits newlines in `print_ln`.
        let (vm_par, out_par) = run_capture("\\def\\nonlong#1{#1}\\nonlong{abc\\par}");
        assert!(vm_par.exit_failure());
        assert!(
            out_par.contains("Runaway argument?{abc! Paragraph ended before \\nonlong was complete."),
            "unexpected runaway output for undelimited \\par:\n{out_par}"
        );
        assert!(vm_par.param_stack.is_empty());
        assert!(vm_par.param_tokens.is_empty());
        assert_eq!(vm_par.state.param_tokens_pin, usize::MAX);

        // 2b. Error in 2nd undelimited arg shows only 2nd arg (not 1st arg).
        let (vm_second, out_second) = run_capture("\\def\\two#1#2{#1#2}\\two{first}{def\\par}");
        assert!(vm_second.exit_failure());
        assert!(
            out_second.contains("Runaway argument?{def! Paragraph ended before \\two was complete."),
            "unexpected runaway output for 2nd arg:\n{out_second}"
        );
        assert!(!out_second.contains("Runaway argument?first"));
        assert!(vm_second.param_stack.is_empty());
        assert!(vm_second.param_tokens.is_empty());
        assert_eq!(vm_second.state.param_tokens_pin, usize::MAX);

        // 2c. \outer macro inside undelimited braced arg includes `{`.
        let (vm_outer, out_outer) = run_capture(
            "\\def\\boom{x}\\def\\wrap#1{#1}\\def\\go{\\wrap{abc\\boom d}}\\outer\\def\\boom{x}\\setbox0=\\vbox{\\go}",
        );
        assert!(vm_outer.exit_failure());
        assert!(
            out_outer.contains("Runaway argument?{abc! Forbidden control sequence found while scanning use of \\wrap."),
            "unexpected runaway output for \\outer:\n{out_outer}"
        );
        assert!(vm_outer.param_stack.is_empty());
        assert!(vm_outer.param_tokens.is_empty());
        assert_eq!(vm_outer.state.param_tokens_pin, usize::MAX);

        // 2d. Delimited arg runaway preserves explicit braces and text.
        let (vm_delim_par, out_delim_par) = run_capture("\\def\\dpar#1,{#1}\\dpar{a}b\\par,");
        assert!(vm_delim_par.exit_failure());
        assert!(
            out_delim_par.contains("Runaway argument?{a}b! Paragraph ended before \\dpar was complete."),
            "unexpected runaway output for delimited \\par:\n{out_delim_par}"
        );
        assert!(vm_delim_par.param_stack.is_empty());
        assert!(vm_delim_par.param_tokens.is_empty());
        assert_eq!(vm_delim_par.state.param_tokens_pin, usize::MAX);

        // 2e. Extra `}` in delimited arg triggers extra-brace + runaway diagnostics.
        let (vm_extra, out_extra) = run_capture("\\def\\dext#1,{#1}\\dext a}");
        assert!(vm_extra.exit_failure());
        assert!(
            out_extra.contains("! Argument of \\dext has an extra }."),
            "missing extra-brace error:\n{out_extra}"
        );
        assert!(
            out_extra.contains("Runaway argument?a! Paragraph ended before \\dext was complete."),
            "unexpected runaway output after extra }}:\n{out_extra}"
        );
        assert!(vm_extra.param_stack.is_empty());
        assert!(vm_extra.param_tokens.is_empty());
        assert_eq!(vm_extra.state.param_tokens_pin, usize::MAX);

        // 2f. \tracingmacros=1 prints exact stripped arguments for undelimited & delimited calls.
        let (vm_trace, out_trace) = run_capture(
            "\\def\\tr#1#2,{#1+#2}\\tracingmacros=1 \\edef\\r{\\tr{xy}{zw},}\\tracingmacros=0 ",
        );
        assert!(!vm_trace.exit_failure(), "unexpected trace failure:\n{out_trace}");
        assert!(
            out_trace.contains("#1<-xy#2<-zw"),
            "unexpected tracingmacros output:\n{out_trace}"
        );
    }
}
