//! The input stacks and `get_next` (`tex.web` §300-399).

use crate::cmd::*;
use crate::eqtb::*;
use crate::host::Host;
use crate::ids::*;
use crate::registry::Registry;
use crate::token::*;
use crate::{
    ABSORBING, ALIGNING, BACKED_UP, DEFINING, FileData, FileName, INSERTED, InputName, LexState,
    MACRO, MATCHING, NORMAL, PARAMETER, V_TEMPLATE, Vm,
};

impl Vm {
    pub fn end_line_char(&self) -> u8 {
        self.eqtb.int_par(END_LINE_CHAR_CODE) as u8
    }

    pub fn end_line_char_active(&self) -> bool {
        let c = self.eqtb.int_par(END_LINE_CHAR_CODE);
        (0..=255).contains(&c)
    }

    // §300: push_input/pop_input are in lib.rs; the file-level routines
    // follow.

    pub fn begin_file_reading(&mut self, file: usize) -> usize {
        self.in_open += 1;
        // etex.ch §23.328: remember the group boundary and condition stack
        // of the file that is being opened.
        let file_index = self.in_open;
        if self.cond.grp_stack.len() <= file_index {
            self.cond.grp_stack.resize(file_index + 1, 0);
            self.cond.if_stack.resize(file_index + 1, 0);
        }
        let boundary = self.eqtb.save_stack.len();
        let depth = self.cond.depth();
        self.cond.grp_stack[file_index] = boundary;
        self.cond.if_stack[file_index] = depth;
        let start = self.first;
        let mut lvl = self.cur_input().clone();
        lvl.state = LexState::MidLine;
        lvl.index = self.in_open as u32;
        lvl.start = start;
        lvl.list = TokenList::default();
        lvl.name = InputName::File(file);
        lvl.line = 0;
        self.input_stack.push(lvl);
        self.input_stack.len() - 1
    }

    /// etex.ch §24.362: warn when groups or conditionals opened in the
    /// current file are still incomplete.
    pub fn maybe_file_warning(&mut self) {
        if self.eqtb.int_par(TRACING_NESTING_CODE) > 0
            && self.in_open < self.cond.grp_stack.len()
            && (self.cond.grp_stack[self.in_open] != self.eqtb.save_stack.len()
                || self.cond.if_stack[self.in_open] != self.cond.depth())
        {
            self.file_warning();
        }
    }

    pub fn end_file_reading(&mut self) {
        let start = self.cur_input().start;
        self.first = start;
        // etex.ch §24.362: warn when groups or conditionals begun in this
        // file are still incomplete.
        self.pop_input();
        self.in_open = self.in_open.saturating_sub(1);
        let keep = self.in_open + 1;
        if self.cond.grp_stack.len() > keep {
            self.cond.grp_stack.truncate(keep);
            self.cond.if_stack.truncate(keep);
        }
    }

    /// Read the next line of the current file into the buffer.
    /// Returns false at end of file.
    fn read_next_line(&mut self) -> bool {
        let idx = self.input_stack.len() - 1;
        let fid = match self.input_stack[idx].name {
            InputName::File(f) => f,
            _ => return false,
        };
        let (bytes, available) = {
            let f = &mut self.files[fid];
            if f.next < f.lines.len() {
                let b = f.lines[f.next].clone();
                f.next += 1;
                (b, true)
            } else {
                (Vec::new(), false)
            }
        };
        if !available {
            return false;
        }
        self.input_stack[idx].line += 1;
        let start = self.input_stack[idx].start;
        self.first = start;
        let need = start + bytes.len() + 3;
        if self.buffer.len() < need {
            self.buffer.resize(need, 0);
        }
        self.buffer[start..start + bytes.len()].copy_from_slice(&bytes);
        let last = start + bytes.len();
        let limit;
        if self.end_line_char_active() {
            limit = last;
            let elc = self.end_line_char();
            self.buffer[limit] = elc;
        } else {
            limit = last.saturating_sub(1);
        }
        self.first = limit + 1;
        let level = &mut self.input_stack[idx];
        level.limit = limit;
        level.loc = start;
        true
    }

    // §309: start_input.
    pub fn start_input(&mut self) {
        let fname = self.scan_file_name();
        let mut fname = fname;
        if fname.ext.is_empty() {
            fname.ext = ".tex".to_string();
        }
        let full = fname.full();
        let Some((path, display)) = Host::find_file(&full, lrs_kpse::Format::Tex) else {
            self.print_err("I can't find file `");
            self.print_str(&full);
            self.print_str("'.");
            self.help(&[
                "I can't find the file you asked for.",
                "Please type another input file name.",
            ]);
            self.fatal_error("*** (job aborted, file error in nonstop mode)");
            return;
        };
        if self.job_name.is_empty() {
            self.job_name = fname.name.clone();
            self.open_log_file();
        }
        let lines = Host::read_file_lines(&path);
        let file = self.files.len();
        self.files.push(FileData {
            name: fname.name.clone(),
            display: display.clone(),
            lines,
            next: 0,
        });
        self.begin_file_reading(file);
        // §309: print `(name` with the usual line-fill conventions.
        let nlen = display.len();
        if self.term_offset + nlen > self.max_print_line - 2 {
            self.print_ln();
        } else if self.term_offset > 0 || self.file_offset > 0 {
            self.print_char(b' ' as i32);
        }
        self.print_char(b'(' as i32);
        self.open_parens += 1;
        let disp = display.clone();
        self.slow_print(&disp);
        self.cur_input_mut().state = LexState::NewLine;
        if !self.read_next_line() {
            // An empty file is treated as a single blank line.
            let idx = self.input_stack.len() - 1;
            let start = self.input_stack[idx].start;
            if self.buffer.len() <= start + 1 {
                self.buffer.resize(start + 2, 0);
            }
            if self.end_line_char_active() {
                let elc = self.end_line_char();
                self.buffer[start] = elc;
            }
            let level = &mut self.input_stack[idx];
            level.limit = start;
            level.loc = start;
            level.line = 1;
        }
    }

    // §332-365: get_next.
    pub fn get_next(&mut self) {
        'restart: loop {
            self.cur_cs = CsId::NONE;
            let state = self.cur_input().state;
            if state != LexState::TokenList {
                'switch: loop {
                    let loc = self.cur_input().loc;
                    let limit = self.cur_input().limit;
                    if loc <= limit {
                        let mut chr = self.buffer.get(loc).copied().unwrap_or(0);
                        self.cur_input_mut().loc += 1;
                        'reswitch: loop {
                            self.cur_chr = chr as i32;
                            let cat = self.eqtb.cat_code(chr);
                            self.cur_cmd = cat;
                            let state = self.cur_input().state;
                            // §333: the 48-way switch.
                            if cat == IGNORE {
                                continue 'switch;
                            }
                            if (state == LexState::SkipBlanks || state == LexState::NewLine)
                                && cat == SPACER
                            {
                                continue 'switch;
                            }
                            if cat == ESCAPE {
                                self.scan_cs();
                                break 'switch;
                            }
                            if cat == ACTIVE_CHAR {
                                let cs = CsId((ACTIVE_BASE + chr as usize) as u32);
                                self.cur_cs = cs;
                                self.cur_cmd = self.eqtb.eq_type(cs.0 as usize);
                                self.cur_chr = self.eqtb.equiv(cs.0 as usize);
                                self.cur_input_mut().state = LexState::MidLine;
                                if self.cur_cmd >= OUTER_CALL {
                                    self.check_outer_validity();
                                }
                                break 'switch;
                            }
                            if cat == SUP_MARK {
                                // §334: expanded character codes.
                                let loc2 = self.cur_input().loc;
                                let limit2 = self.cur_input().limit;
                                if chr == self.buffer.get(loc2).copied().unwrap_or(0)
                                    && loc2 < limit2
                                {
                                    let c = self.buffer.get(loc2 + 1).copied().unwrap_or(0);
                                    let newloc = loc2 + 2;
                                    let mut expanded = None;
                                    if c < 128 {
                                        if is_hex(c) && newloc <= limit2 {
                                            let cc = self.buffer.get(newloc).copied().unwrap_or(0);
                                            if is_hex(cc) {
                                                self.cur_input_mut().loc = newloc + 1;
                                                expanded = Some(hex_value(c, cc));
                                            }
                                        }
                                        if expanded.is_none() {
                                            self.cur_input_mut().loc = newloc;
                                            expanded = Some(if c < 64 { c + 64 } else { c - 64 });
                                        }
                                    }
                                    if let Some(v) = expanded {
                                        chr = v;
                                        continue 'reswitch;
                                    }
                                }
                                self.cur_input_mut().state = LexState::MidLine;
                                break 'switch;
                            }
                            if cat == INVALID_CHAR {
                                self.print_err("Text line contains an invalid character");
                                self.help(&[
                                    "A funny symbol that I can't read has just been input.",
                                    "Continue, and I'll forget that it ever happened.",
                                ]);
                                self.deletions_allowed = false;
                                self.error();
                                self.deletions_allowed = true;
                                continue 'restart;
                            }
                            // §335: spaces, braces and changes of state.
                            if state == LexState::MidLine && cat == SPACER {
                                self.cur_input_mut().state = LexState::SkipBlanks;
                                self.cur_chr = b' ' as i32;
                                break 'switch;
                            }
                            if state == LexState::MidLine && cat == CAR_RET {
                                let limit = self.cur_input().limit;
                                self.cur_input_mut().loc = limit + 1;
                                self.cur_cmd = SPACER;
                                self.cur_chr = b' ' as i32;
                                break 'switch;
                            }
                            if (state == LexState::SkipBlanks && cat == CAR_RET) || cat == COMMENT {
                                let limit = self.cur_input().limit;
                                self.cur_input_mut().loc = limit + 1;
                                continue 'switch;
                            }
                            if state == LexState::NewLine && cat == CAR_RET {
                                let limit = self.cur_input().limit;
                                self.cur_input_mut().loc = limit + 1;
                                let par = self.par_loc.0 as usize;
                                self.cur_cs = self.par_loc;
                                self.cur_cmd = self.eqtb.eq_type(par);
                                self.cur_chr = self.eqtb.equiv(par);
                                if self.cur_cmd >= OUTER_CALL {
                                    self.check_outer_validity();
                                }
                                break 'switch;
                            }
                            if cat == LEFT_BRACE {
                                if state != LexState::MidLine {
                                    self.cur_input_mut().state = LexState::MidLine;
                                }
                                self.align_state += 1;
                                break 'switch;
                            }
                            if cat == RIGHT_BRACE {
                                if state != LexState::MidLine {
                                    self.cur_input_mut().state = LexState::MidLine;
                                }
                                self.align_state -= 1;
                                break 'switch;
                            }
                            if (state == LexState::SkipBlanks || state == LexState::NewLine)
                                && matches!(
                                    cat,
                                    MATH_SHIFT
                                        | TAB_MARK
                                        | MAC_PARAM
                                        | SUB_MARK
                                        | LETTER
                                        | OTHER_CHAR
                                )
                            {
                                self.cur_input_mut().state = LexState::MidLine;
                                break 'switch;
                            }
                            break 'switch;
                        }
                    } else {
                        // §336: move to the next line of the file.
                        self.cur_input_mut().state = LexState::NewLine;
                        let is_file = matches!(self.cur_input().name, InputName::File(_));
                        if is_file {
                            if !self.force_eof && self.read_next_line() {
                                continue 'switch;
                            }
                            self.force_eof = false;
                            // etex.ch §24.362: give the nesting warning
                            // before the closing parenthesis.
                            self.maybe_file_warning();
                            // File ended: `goto restart` after cleanup.
                            self.print_char(b')' as i32);
                            self.open_parens = self.open_parens.saturating_sub(1);
                            self.end_file_reading();
                            self.cur_cs = CsId::NONE;
                            self.check_outer_validity();
                            if self.done {
                                return;
                            }
                            continue 'restart;
                        } else {
                            self.fatal_error("*** (job aborted, no legal \\end found)");
                            return;
                        }
                    }
                }
            } else {
                // §340: input from a token list.
                let (loc, list) = {
                    let lvl = self.cur_input();
                    (lvl.loc, lvl.list.clone())
                };
                let len = list.len();
                if loc < len {
                    let t = list[loc];
                    self.cur_input_mut().loc += 1;
                    match t.kind() {
                        TokenKind::Cs(cs) => {
                            self.cur_cs = cs;
                            self.cur_cmd = self.eqtb.eq_type(cs.0 as usize);
                            self.cur_chr = self.eqtb.equiv(cs.0 as usize);
                            if self.cur_cmd >= OUTER_CALL {
                                if self.cur_cmd == DONT_EXPAND {
                                    // §341: get next token suppressing expansion.
                                    let (l, list) = {
                                        let lvl = self.cur_input();
                                        (lvl.loc, lvl.list.clone())
                                    };
                                    if l < list.len() {
                                        let nt = list[l];
                                        if let Some(cs2) = nt.cs_id() {
                                            self.cur_cs = cs2;
                                            self.cur_input_mut().loc = list.len();
                                            self.cur_cmd = self.eqtb.eq_type(cs2.0 as usize);
                                            self.cur_chr = self.eqtb.equiv(cs2.0 as usize);
                                            if self.cur_cmd > MAX_COMMAND {
                                                self.cur_cmd = RELAX;
                                                self.cur_chr = NO_EXPAND_FLAG;
                                            }
                                        }
                                    }
                                } else {
                                    self.check_outer_validity();
                                }
                            }
                        }
                        TokenKind::Char(cat, byte) => {
                            self.cur_cmd = cat;
                            self.cur_chr = byte as i32;
                            match cat {
                                LEFT_BRACE => self.align_state += 1,
                                RIGHT_BRACE => self.align_state -= 1,
                                _ => {}
                            }
                        }
                        TokenKind::Param(n) => {
                            let start = self.cur_input().limit;
                            let list = self
                                .param_stack
                                .get(start + n as usize - 1)
                                .cloned()
                                .unwrap_or_default();
                            self.begin_token_list(list, PARAMETER);
                            continue 'restart;
                        }
                        _ => {}
                    }
                } else {
                    self.end_token_list();
                    continue 'restart;
                }
            }
            // §340: if an alignment entry has just ended, take appropriate
            // action.  Alignments are not part of this milestone.
            return;
        }
    }

    // §356: scan a control sequence.
    fn scan_cs(&mut self) {
        let loc = self.cur_input().loc;
        let limit0 = self.cur_input().limit;
        if loc > limit0 {
            self.cur_cs = CsId(NULL_CS as u32);
        } else {
            let loc = loc;
            loop {
                // start_cs; the limit may have shrunk after a reduction.
                let limit = self.cur_input().limit;
                let mut k = loc;
                let cur_chr = self.buffer[k];
                let cat = self.eqtb.cat_code(cur_chr);
                self.cur_chr = cur_chr as i32;
                k += 1;
                let new_state = if cat == LETTER || cat == SPACER {
                    LexState::SkipBlanks
                } else {
                    LexState::MidLine
                };
                self.cur_input_mut().state = new_state;
                if cat == LETTER && k <= limit {
                    // §357: scan ahead in the buffer until a nonletter.
                    let mut cat2;
                    loop {
                        let c = self.buffer[k];
                        cat2 = self.eqtb.cat_code(c);
                        self.cur_chr = c as i32;
                        k += 1;
                        if cat2 != LETTER || k > limit {
                            break;
                        }
                    }
                    if self.reduce_expanded(k, cat2, limit) {
                        continue;
                    }
                    if cat2 != LETTER {
                        k -= 1;
                    }
                    if k > loc + 1 {
                        let name = self.buffer[loc..k].to_vec();
                        let cs = self.id_lookup(&name);
                        self.cur_input_mut().loc = k;
                        self.cur_cs = cs;
                        break;
                    }
                } else if self.reduce_expanded(k, cat, limit) {
                    continue;
                }
                let c = self.buffer[loc];
                self.cur_cs = CsId((SINGLE_BASE + c as usize) as u32);
                self.cur_input_mut().loc = loc + 1;
                break;
            }
        }
        let p = self.cur_cs.0 as usize;
        self.cur_cmd = self.eqtb.eq_type(p);
        self.cur_chr = self.eqtb.equiv(p);
        if self.cur_cmd >= OUTER_CALL {
            self.check_outer_validity();
        }
    }

    // §358: reduce an expanded code like ^^41 inside a control sequence.
    fn reduce_expanded(&mut self, k: usize, cat: u16, limit: usize) -> bool {
        let cur_chr = self.cur_chr as u8;
        if self.buffer.get(k).copied() != Some(cur_chr) || cat != SUP_MARK || k >= limit {
            return false;
        }
        let c = self.buffer.get(k + 1).copied().unwrap_or(0);
        if c >= 128 {
            return false;
        }
        let mut d = 2usize;
        let mut newch = if c < 64 { c + 64 } else { c - 64 };
        if is_hex(c) && k + 2 <= limit {
            let cc = self.buffer.get(k + 2).copied().unwrap_or(0);
            if is_hex(cc) {
                d = 3;
                newch = hex_value(c, cc);
            }
        }
        self.buffer[k - 1] = newch;
        let new_limit = limit - d;
        let mut i = k;
        while i <= new_limit {
            let v = self.buffer.get(i + d).copied().unwrap_or(0);
            self.buffer[i] = v;
            i += 1;
        }
        self.first = self.first.saturating_sub(d);
        let idx = self.input_stack.len() - 1;
        self.input_stack[idx].limit = new_limit;
        true
    }

    // §325: back_input.
    pub fn back_input(&mut self) {
        while self.cur_input().state == LexState::TokenList
            && self.cur_input().loc >= self.cur_input().list.len()
            && self.cur_input().index != V_TEMPLATE
        {
            self.end_token_list();
        }
        let tok = self.cur_tok;
        let list = TokenList::new(vec![tok]);
        if tok.is_brace() {
            if tok.is_left_brace() {
                self.align_state -= 1;
            } else {
                self.align_state += 1;
            }
        }
        self.push_input();
        let idx = self.input_stack.len() - 1;
        let level = &mut self.input_stack[idx];
        level.state = LexState::TokenList;
        level.start = 0;
        level.list = list;
        level.index = BACKED_UP;
        level.loc = 0;
    }

    pub fn new_token_list(&mut self, tokens: Vec<Token>) -> TokenList {
        TokenList::new(tokens)
    }

    // §323: begin_token_list.
    pub fn begin_token_list(&mut self, p: TokenList, t: u32) {
        self.push_input();
        let param_ptr = self.param_stack.len();
        let idx = self.input_stack.len() - 1;
        let level = &mut self.input_stack[idx];
        level.state = LexState::TokenList;
        level.start = 0;
        level.list = p;
        level.index = t;
        level.loc = 0;
        level.limit = param_ptr;
        if t >= MACRO {
            if t == MACRO {
                // the caller sets `loc` to the macro body and `name`
            }
        }
    }

    // §324: end_token_list.
    pub fn end_token_list(&mut self) {
        let token_type = self.cur_input().index;
        if token_type >= BACKED_UP {
            if token_type == MACRO {
                let param_start = self.cur_input().limit;
                while self.param_stack.len() > param_start {
                    self.param_stack.pop();
                }
            }
        }
        self.pop_input();
    }

    // §354: check_outer_validity.
    pub fn check_outer_validity(&mut self) {
        if self.scanner_status != NORMAL {
            self.deletions_allowed = false;
            if self.cur_cs != CsId::NONE {
                let tok = Token::cs(self.cur_cs);
                let list = TokenList::new(vec![tok]);
                self.begin_token_list(list, BACKED_UP);
            }
            self.cur_cmd = SPACER;
            self.cur_chr = b' ' as i32;
            if self.scanner_status > crate::SKIPPING {
                self.runaway();
                if self.cur_cs == CsId::NONE {
                    self.print_err("File ended");
                } else {
                    self.cur_cs = CsId::NONE;
                    self.print_err("Forbidden control sequence found");
                }
                self.print_str(" while scanning ");
                match self.scanner_status {
                    DEFINING => {
                        self.print_str("definition");
                        let tok = Token::right_brace();
                        let list = TokenList::new(vec![tok]);
                        self.begin_token_list(list, INSERTED);
                    }
                    MATCHING => {
                        self.print_str("use");
                        self.long_state = OUTER_CALL;
                        let tok = Token::cs(self.par_loc);
                        let list = TokenList::new(vec![tok]);
                        self.begin_token_list(list, INSERTED);
                    }
                    ALIGNING => {
                        self.print_str("preamble");
                    }
                    ABSORBING => {
                        self.print_str("text");
                        let tok = Token::right_brace();
                        let list = TokenList::new(vec![tok]);
                        self.begin_token_list(list, INSERTED);
                    }
                    _ => {}
                }
                self.print_str(" of ");
                self.sprint_cs(self.warning_index);
                self.help(&[
                    "I suspect you have forgotten a `}', causing me",
                    "to read past where you wanted me to stop.",
                    "I'll try to recover; but if the error is serious,",
                    "you'd better type `E' or `X' now and fix your file.",
                ]);
                self.error();
            } else {
                // §311 / §510: the file ended while skipping conditional text.
                self.print_err("Incomplete ");
                self.print_cmd_chr(IF_TEST, self.cond.cur_if);
                self.print_str("; all text was ignored after line ");
                let skip_line = self.cond.skip_line;
                self.print_int(skip_line);
                self.help(&[
                    "A forbidden control sequence occurred in skipped text.",
                    "This kind of error happens when you say `\\if...' and forget",
                    "the matching `\\fi'. I've inserted a `\\fi'; this might work.",
                ]);
                if self.cur_cs != CsId::NONE {
                    self.cur_cs = CsId::NONE;
                } else {
                    self.help_line[2] =
                        "The file ended while I was skipping conditional text.".to_string();
                }
                self.cur_tok = Token::cs(CsId(FROZEN_FI as u32));
                self.ins_error();
            }
            self.deletions_allowed = true;
        }
    }

    // §342: get_token.
    pub fn get_token(&mut self) {
        self.get_next();
        self.cur_tok = if self.cur_cs != CsId::NONE {
            Token::cs(self.cur_cs)
        } else {
            Token::char(self.cur_cmd, self.cur_chr as u8)
        };
    }

    pub fn get_x_token(&mut self) {
        loop {
            self.get_next();
            if self.cur_cmd <= MAX_COMMAND {
                break;
            }
            if self.cur_cmd >= CALL && self.cur_cmd < END_TEMPLATE {
                self.macro_call();
            } else if self.cur_cmd >= END_TEMPLATE {
                self.cur_cs = CsId(FROZEN_ENDV as u32);
                self.cur_cmd = ENDV;
                break;
            } else {
                self.expand();
            }
            if self.done {
                return;
            }
        }
        self.cur_tok = if self.cur_cs != CsId::NONE {
            Token::cs(self.cur_cs)
        } else {
            Token::char(self.cur_cmd, self.cur_chr as u8)
        };
    }

    pub fn x_token(&mut self) {
        while self.cur_cmd > MAX_COMMAND {
            self.expand();
            if self.done {
                return;
            }
            self.get_next();
        }
        self.cur_tok = if self.cur_cs != CsId::NONE {
            Token::cs(self.cur_cs)
        } else {
            Token::char(self.cur_cmd, self.cur_chr as u8)
        };
    }

    // §328: \input file-name scanning.
    pub fn scan_file_name(&mut self) -> FileName {
        self.name_in_progress = true;
        loop {
            self.get_x_token();
            if self.cur_cmd != SPACER {
                break;
            }
        }
        let mut bytes = Vec::new();
        loop {
            if self.cur_cmd > OTHER_CHAR || self.cur_chr > 255 {
                self.back_input();
                break;
            }
            let c = self.cur_chr as u8;
            if c == b' ' {
                break;
            }
            bytes.push(c);
            self.get_x_token();
        }
        self.name_in_progress = false;
        let s = String::from_utf8_lossy(&bytes).into_owned();
        let (area, rest) = match s.rfind(|c| c == '>' || c == ':') {
            Some(i) => (s[..=i].to_string(), s[i + 1..].to_string()),
            None => (String::new(), s),
        };
        let (name, ext) = match rest.find('.') {
            Some(i) => (rest[..i].to_string(), rest[i..].to_string()),
            None => (rest, String::new()),
        };
        FileName { area, name, ext }
    }
}

fn is_hex(c: u8) -> bool {
    c.is_ascii_digit() || (b'a'..=b'f').contains(&c)
}

fn hex_value(c: u8, cc: u8) -> u8 {
    let a = if c <= b'9' { c - b'0' } else { c - b'a' + 10 };
    let b = if cc <= b'9' {
        cc - b'0'
    } else {
        cc - b'a' + 10
    };
    16 * a + b
}

/// Register the input/lexer primitives this module implements.
/// §366: `\input` / `\endinput` as an expandable handler.
pub fn expand_input(vm: &mut Vm) {
    if vm.cur_chr > 0 {
        vm.force_eof = true;
    } else if vm.name_in_progress {
        vm.insert_relax();
    } else {
        vm.start_input();
    }
}

pub fn register(r: &mut Registry) {
    r.primitive(" ", EX_SPACE, 0);
    r.primitive("input", INPUT, 0);
    r.primitive("endinput", INPUT, 1);
    r.primitive("ignorespaces", IGNORE_SPACES, 0);
    r.primitive("par", PAR_END, 256);
    r.primitive("end", STOP, 0);
    r.expand_handler(INPUT, expand_input);
}
