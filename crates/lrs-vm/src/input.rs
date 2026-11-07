//! The input stacks and `get_next` (`tex.web` §300-399).

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::cmd::*;
use crate::eqtb::*;
use crate::ids::*;
use crate::token::*;
use crate::{
    FileData, FileName, InputName, State, Vm, ABSORBING, ALIGNING, BACKED_UP, DEFINING,
    INSERTED, MACRO, MATCHING, NORMAL, PARAMETER, V_TEMPLATE,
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
        let start = self.first;
        let mut lvl = self.cur_input().clone();
        lvl.state = State::MidLine;
        lvl.index = self.in_open as u32;
        lvl.start = start;
        lvl.list = 0;
        lvl.name = InputName::File(file);
        lvl.line = 0;
        self.input_stack.push(lvl);
        self.input_stack.len() - 1
    }

    pub fn end_file_reading(&mut self) {
        let start = self.cur_input().start;
        self.first = start;
        self.pop_input();
        self.in_open = self.in_open.saturating_sub(1);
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

    // §315-320: file lookup.  The native TEXMF lookup will replace the
    // `kpsewhich` subprocess later; it is behind this one function.
    pub fn find_file(name: &str) -> Option<(PathBuf, String)> {
        let p = Path::new(name);
        if p.is_file() {
            let display = if p.components().count() == 1 {
                format!("./{name}")
            } else {
                name.to_string()
            };
            return Some((p.to_path_buf(), display));
        }
        if let Ok(out) = Command::new("kpsewhich").arg(name).output() {
            if out.status.success() {
                let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
                if !s.is_empty() && Path::new(&s).is_file() {
                    return Some((PathBuf::from(s.clone()), s));
                }
            }
        }
        None
    }

    fn read_file_lines(path: &Path) -> Vec<Vec<u8>> {
        let data = std::fs::read(path).unwrap_or_default();
        let mut lines = Vec::new();
        let mut cur = Vec::new();
        for &b in &data {
            if b == b'\n' {
                if cur.last() == Some(&b'\r') {
                    cur.pop();
                }
                lines.push(std::mem::take(&mut cur));
            } else {
                cur.push(b);
            }
        }
        if !cur.is_empty() {
            lines.push(cur);
        }
        if lines.is_empty() {
            lines.push(Vec::new());
        }
        lines
    }

    // §309: start_input.
    pub fn start_input(&mut self) {
        let fname = self.scan_file_name();
        let mut fname = fname;
        if fname.ext.is_empty() {
            fname.ext = ".tex".to_string();
        }
        let full = fname.full();
        let Some((path, display)) = Self::find_file(&full) else {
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
        let lines = Self::read_file_lines(&path);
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
        self.cur_input_mut().state = State::NewLine;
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
            if state != State::TokenList {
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
                            if (state == State::SkipBlanks || state == State::NewLine)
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
                                self.cur_input_mut().state = State::MidLine;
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
                                    if let Some(v) = expanded {
                                        chr = v;
                                        continue 'reswitch;
                                    }
                                }
                                self.cur_input_mut().state = State::MidLine;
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
                            if state == State::MidLine && cat == SPACER {
                                self.cur_input_mut().state = State::SkipBlanks;
                                self.cur_chr = b' ' as i32;
                                break 'switch;
                            }
                            if state == State::MidLine && cat == CAR_RET {
                                let limit = self.cur_input().limit;
                                self.cur_input_mut().loc = limit + 1;
                                self.cur_cmd = SPACER;
                                self.cur_chr = b' ' as i32;
                                break 'switch;
                            }
                            if (state == State::SkipBlanks && cat == CAR_RET) || cat == COMMENT {
                                let limit = self.cur_input().limit;
                                self.cur_input_mut().loc = limit + 1;
                                continue 'switch;
                            }
                            if state == State::NewLine && cat == CAR_RET {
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
                                if state != State::MidLine {
                                    self.cur_input_mut().state = State::MidLine;
                                }
                                self.align_state += 1;
                                break 'switch;
                            }
                            if cat == RIGHT_BRACE {
                                if state != State::MidLine {
                                    self.cur_input_mut().state = State::MidLine;
                                }
                                self.align_state -= 1;
                                break 'switch;
                            }
                            if (state == State::SkipBlanks || state == State::NewLine)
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
                                self.cur_input_mut().state = State::MidLine;
                                break 'switch;
                            }
                            break 'switch;
                        }
                    } else {
                        // §336: move to the next line of the file.
                        self.cur_input_mut().state = State::NewLine;
                        let is_file = matches!(self.cur_input().name, InputName::File(_));
                        if is_file {
                            if !self.force_eof && self.read_next_line() {
                                continue 'switch;
                            }
                            self.force_eof = false;
                            // File ended: `goto restart` after cleanup.
                            self.print_char(b')' as i32);
                            self.open_parens = self.open_parens.saturating_sub(1);
                            self.end_file_reading();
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
                let (loc, listid) = {
                    let lvl = self.cur_input();
                    (lvl.loc, lvl.list)
                };
                let len = self.token_lists[listid as usize].len();
                if loc < len {
                    let t = self.token_lists[listid as usize][loc];
                    self.cur_input_mut().loc += 1;
                    match t.kind() {
                        TokenKind::Cs(cs) => {
                            self.cur_cs = cs;
                            self.cur_cmd = self.eqtb.eq_type(cs.0 as usize);
                            self.cur_chr = self.eqtb.equiv(cs.0 as usize);
                            if self.cur_cmd >= OUTER_CALL {
                                if self.cur_cmd == DONT_EXPAND {
                                    // §341: get next token suppressing expansion.
                                    let (l, id) = {
                                        let lvl = self.cur_input();
                                        (lvl.loc, lvl.list)
                                    };
                                    if l < self.token_lists[id as usize].len() {
                                        let nt = self.token_lists[id as usize][l];
                                        if let Some(cs2) = nt.cs_id() {
                                            self.cur_cs = cs2;
                                            self.cur_input_mut().loc =
                                                self.token_lists[id as usize].len();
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
                            let id = self
                                .param_stack
                                .get(start + n as usize - 1)
                                .copied()
                                .unwrap_or(0);
                            self.begin_token_list(id, PARAMETER);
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
        let limit = self.cur_input().limit;
        if loc > limit {
            self.cur_cs = CsId(NULL_CS as u32);
        } else {
            let loc = loc;
            loop {
                // start_cs
                let mut k = loc;
                let cur_chr = self.buffer[k];
                let cat = self.eqtb.cat_code(cur_chr);
                self.cur_chr = cur_chr as i32;
                k += 1;
                let new_state = if cat == LETTER || cat == SPACER {
                    State::SkipBlanks
                } else {
                    State::MidLine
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
        while self.cur_input().state == State::TokenList
            && self.cur_input().loc >= self.token_lists[self.cur_input().list as usize].len()
            && self.cur_input().index != V_TEMPLATE
        {
            self.end_token_list();
        }
        let tok = self.cur_tok;
        let id = self.new_token_list(vec![tok]);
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
        level.state = State::TokenList;
        level.start = 0;
        level.list = id;
        level.index = BACKED_UP;
        level.loc = 0;
    }

    pub fn new_token_list(&mut self, tokens: Vec<Token>) -> TokenListId {
        let id = self.token_lists.len() as TokenListId;
        self.token_lists.push(tokens);
        id
    }

    // §323: begin_token_list.
    pub fn begin_token_list(&mut self, p: TokenListId, t: u32) {
        self.push_input();
        let param_ptr = self.param_stack.len();
        let idx = self.input_stack.len() - 1;
        let level = &mut self.input_stack[idx];
        level.state = State::TokenList;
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
                let id = self.new_token_list(vec![tok]);
                self.begin_token_list(id, BACKED_UP);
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
                        let id = self.new_token_list(vec![tok]);
                        self.begin_token_list(id, INSERTED);
                    }
                    MATCHING => {
                        self.print_str("use");
                        self.long_state = OUTER_CALL;
                        let tok = Token::cs(self.par_loc);
                        let id = self.new_token_list(vec![tok]);
                        self.begin_token_list(id, INSERTED);
                    }
                    ALIGNING => {
                        self.print_str("preamble");
                    }
                    ABSORBING => {
                        self.print_str("text");
                        let tok = Token::right_brace();
                        let id = self.new_token_list(vec![tok]);
                        self.begin_token_list(id, INSERTED);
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

    // §366: expand.
    pub fn expand(&mut self) {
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
            match self.cur_cmd {
                TOP_BOT_MARK => {
                    self.unimplemented("\\topmark");
                }
                EXPAND_AFTER => {
                    self.get_token();
                    let t = self.cur_tok;
                    self.get_token();
                    if self.cur_cmd > MAX_COMMAND {
                        self.expand();
                    } else {
                        self.back_input();
                    }
                    self.cur_tok = t;
                    self.back_input();
                }
                NO_EXPAND => {
                    let save = self.scanner_status;
                    self.scanner_status = NORMAL;
                    self.get_token();
                    self.scanner_status = save;
                    let t = self.cur_tok;
                    self.back_input();
                    if t.is_cs() {
                        let marker = Token::cs(CsId(FROZEN_DONT_EXPAND as u32));
                        let id = self.new_token_list(vec![marker, t]);
                        let idx = self.input_stack.len() - 1;
                        let level = &mut self.input_stack[idx];
                        level.list = id;
                        level.start = 0;
                        level.loc = 0;
                    }
                }
                CS_NAME => self.do_cs_name(),
                CONVERT => self.conv_toks(),
                THE => self.ins_the_toks(),
                IF_TEST => {
                    self.unimplemented("\\if...");
                }
                FI_OR_ELSE => {
                    self.unimplemented("\\fi/\\else");
                }
                INPUT => {
                    if self.cur_chr > 0 {
                        self.force_eof = true;
                    } else if self.name_in_progress {
                        self.insert_relax();
                    } else {
                        self.start_input();
                    }
                }
                _ => {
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

    fn insert_relax(&mut self) {
        let tok = Token::cs(self.cur_cs);
        self.cur_tok = tok;
        self.back_input();
        self.cur_tok = Token::cs(CsId(FROZEN_RELAX as u32));
        self.back_input();
        if self.cur_input().state == State::TokenList {
            self.cur_input_mut().index = INSERTED;
        }
    }

    // §368: \csname.
    fn do_cs_name(&mut self) {
        let mut chars: Vec<Token> = Vec::new();
        loop {
            self.get_x_token();
            if self.cur_cs != CsId::NONE {
                break;
            }
            chars.push(self.cur_tok);
        }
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

    // §390-399: macro_call.
    pub fn macro_call(&mut self) {
        let save_status = self.scanner_status;
        let save_warning = self.warning_index;
        self.warning_index = self.cur_cs;
        let ref_count = self.cur_chr as TokenListId;
        let mut r = 0usize;
        let mut n = 0usize;
        let mut pstack: Vec<Vec<Token>> = Vec::new();
        if self.eqtb.int_par(TRACING_MACROS_CODE) > 0 {
            self.begin_diagnostic();
            self.print_ln();
            self.print_cs(self.warning_index);
            self.token_show(ref_count);
            self.end_diagnostic(false);
        }
        let len = self.token_lists[ref_count as usize].len();
        let at = |vm: &Vm, i: usize| -> Token {
            vm.token_lists[ref_count as usize]
                .get(i)
                .copied()
                .unwrap_or(Token::end_match())
        };
        if len == 0 || !at(self, r).is_end_match() {
            self.scanner_status = MATCHING;
            let mut unbalance: i32 = 0;
            self.long_state = self.eqtb.eq_type(self.cur_cs.0 as usize);
            if self.long_state >= OUTER_CALL {
                self.long_state -= 2;
            }
            'outer: loop {
                self.temp_head.clear();
                let tok = at(self, r);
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
                    if self.cur_tok == at(self, r) {
                        r += 1;
                        let t = at(self, r);
                        if t.is_match() || t.is_end_match() {
                            if self.cur_tok.is_left_brace() {
                                self.align_state -= 1;
                            }
                            // found
                            if s.is_some() {
                                let mut param = self.temp_head.clone();
                                if m == 1
                                    && param
                                        .last()
                                        .map(|t| t.is_brace())
                                        .unwrap_or(false)
                                {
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
                            if at(self, r).is_end_match() {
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
                                self.temp_head.push(at(self, t));
                                m += 1;
                                let mut u = t + 1;
                                let mut v = sidx;
                                let mut done = false;
                                loop {
                                    if u == r {
                                        if self.cur_tok != at(self, v) {
                                            done = true;
                                            break;
                                        } else {
                                            r = v + 1;
                                            continue_delim = true;
                                            break;
                                        }
                                    }
                                    if at(self, u) != at(self, v) {
                                        done = true;
                                        break;
                                    }
                                    u += 1;
                                    v += 1;
                                }
                                if continue_delim || done {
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
                        let _ = unbalance;
                        self.scanner_status = save_status;
                        self.warning_index = save_warning;
                        return;
                    }
                    if self.cur_tok.is_brace() {
                        if self.cur_tok.is_left_brace() {
                            // §394: contribute an entire group.
                            unbalance = 1;
                            loop {
                                self.temp_head.push(self.cur_tok);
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
                            self.temp_head.push(self.cur_tok);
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
                        && matches!(at(self, r).kind(), TokenKind::Match(_) | TokenKind::EndMatch)
                    {
                        continue 'param;
                    } else {
                        self.temp_head.push(self.cur_tok);
                    }
                    m += 1;
                    let t = at(self, r);
                    if !matches!(t.kind(), TokenKind::Match(_) | TokenKind::EndMatch) {
                        continue 'param;
                    }
                    // `found` reached with a delimiter for a non-empty `s`.
                    if s.is_some() {
                        let mut param = self.temp_head.clone();
                        if m == 1
                            && param
                                .last()
                                .map(|t| t.is_brace())
                                .unwrap_or(false)
                        {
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
                    if at(self, r).is_end_match() {
                        break 'outer;
                    }
                    continue 'outer;
                }
            }
        }
        // §398: feed the macro body and parameters to the scanner.
        while self.cur_input().state == State::TokenList
            && self.cur_input().loc >= self.token_lists[self.cur_input().list as usize].len()
            && self.cur_input().index != V_TEMPLATE
        {
            self.end_token_list();
        }
        let body_pos = r + 1;
        self.begin_token_list(ref_count, MACRO);
        let idx = self.input_stack.len() - 1;
        self.input_stack[idx].name = InputName::Macro(self.warning_index);
        self.input_stack[idx].loc = body_pos;
        if n > 0 {
            for p in pstack.into_iter().take(n) {
                let id = self.new_token_list(p);
                self.param_stack.push(id);
            }
        }
        self.scanner_status = save_status;
        self.warning_index = save_warning;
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
