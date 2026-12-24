//! The input stacks and `get_next` (`tex.web` §300-399).

use crate::cmd::*;
use crate::eqtb::*;
use crate::ids::*;
use crate::registry::Registry;
use crate::token::*;
#[cfg(test)]
use crate::ParamSpan;
use crate::{
    ABSORBING, ALIGNING, BACKED_UP, DEFINING, FileData, FileName, INSERTED, InputName, InputState,
    LexState, MACRO, MATCHING, NORMAL, PARAMETER, READ_CLOSED, READ_NORMAL, SourceKind,
    V_TEMPLATE, Vm,
};

enum FileNext {
    Token,
    Restart,
    Return,
}

impl crate::State {
    #[inline]
    pub(crate) fn release_macro_arguments(&mut self, param_start: usize) {
        if let Some(span) = self.param_stack.get(param_start) {
            let start = span.start as usize;
            if self.param_tokens_pin == usize::MAX {
                self.param_tokens.truncate(start);
            } else {
                self.param_reclaim_to = self.param_reclaim_to.min(start);
            }
            self.param_stack.truncate(param_start);
        }
    }

    /// Pop an exhausted token-list level that has no template side-effects
    /// (`MACRO`, `PARAMETER`, `BACKED_UP`, `INSERTED`, etc.).  Returns `false`
    /// when `end_token_list` must handle `U_TEMPLATE`/`V_TEMPLATE` or when the
    /// stack has only one level left.
    #[inline]
    pub(crate) fn pop_exhausted_token_list_fast(&mut self) -> bool {
        let len = self.input_stack.len();
        if len <= 1 {
            return false;
        }
        let lvl = &self.input_stack[len - 1];
        if matches!(lvl.index, U_TEMPLATE | V_TEMPLATE) {
            return false;
        }
        if lvl.index == MACRO {
            let param_start = lvl.limit;
            self.release_macro_arguments(param_start);
        }
        self.input_stack.truncate(len - 1);
        true
    }
}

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
        let fid = u32::try_from(file).expect("input file index exceeds u32::MAX");
        self.begin_named_reading(InputName::File(fid))
    }

    /// §300/§1253: a new input level for a non-file source (`\read` or a
    /// pseudo file).  `end_file_reading` pops it symmetrically.
    pub fn begin_named_reading(&mut self, name: InputName) -> usize {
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
        let (loc, limit) = {
            let cur = self.cur_input();
            (cur.loc, cur.limit)
        };
        let in_open = self.in_open as u32;
        self.input_stack.push(InputState::new_file(
            LexState::MidLine,
            in_open,
            start,
            loc,
            limit,
            name,
            0,
            false,
        ));
        self.input_stack.len() - 1
    }

    /// etex.ch §24.362: warn when groups or conditionals opened in the
    /// current file are still incomplete.
    pub fn maybe_file_warning(&mut self) {
        if self.eqtb.int_par(TRACING_NESTING_CODE) > 0
            && self.in_open < self.cond.grp_stack.len()
            && (self.eqtb.save_stack.len() > self.cond.grp_stack[self.in_open]
                || self.cond.depth() > self.cond.if_stack[self.in_open])
        {
            self.file_warning();
        }
    }

    pub fn end_file_reading(&mut self) {
        if let InputName::File(fid) = self.cur_input().name {
            let fid = fid as usize;
            let next = self.files.get(fid).map_or(0, |file| file.next);
            self.host.note_source_consumed(fid, next);
        }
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

    /// Read the next line of the current file directly into the buffer
    /// without cloning the source line vector.  Returns false at end of file.
    fn read_next_line(&mut self) -> bool {
        let idx = self.input_stack.len() - 1;
        let fid = match self.input_stack[idx].name {
            InputName::File(f) => f as usize,
            _ => return false,
        };
        let line_count = self.state.file_lines(fid).len();
        let line_idx = {
            let f = &mut self.state.files[fid];
            if f.next < line_count {
                let i = f.next;
                f.next += 1;
                i
            } else {
                return false;
            }
        };
        let end_line_active = self.end_line_char_active();
        let elc = if end_line_active {
            self.end_line_char()
        } else {
            0
        };
        let state = &mut self.state;
        let bytes = crate::file_lines_from_parts(
            &state.files,
            state.shared_file_lines.as_deref(),
            fid,
        )[line_idx]
            .as_slice();
        let start = state.input_stack[idx].start;
        let need = start + bytes.len() + 3;
        if state.buffer.len() < need {
            state.buffer.resize(need, 0);
        }
        state.buffer[start..start + bytes.len()].copy_from_slice(bytes);
        let last = start + bytes.len();
        let limit = if end_line_active {
            state.buffer[last] = elc;
            last
        } else {
            last.saturating_sub(1)
        };
        state.first = limit + 1;
        let level = &mut state.input_stack[idx];
        level.line += 1;
        level.limit = limit;
        level.loc = start;
        true
    }

    /// Copy one physical line into the buffer at the current level's
    /// `start`, appending `\endlinechar` (§31, §309).
    pub fn store_line(&mut self, bytes: &[u8]) {
        let idx = self.input_stack.len() - 1;
        let start = self.input_stack[idx].start;
        self.first = start;
        let need = start + bytes.len() + 3;
        if self.buffer.len() < need {
            self.buffer.resize(need, 0);
        }
        self.buffer[start..start + bytes.len()].copy_from_slice(bytes);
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
    }

    /// `etex.ch` §24.362 `pseudo_input`: read the next line of the top
    /// pseudo file into the buffer.
    fn pseudo_read_line(&mut self) -> bool {
        let Some(file) = self.pseudo_files.last_mut() else {
            return false;
        };
        if file.is_empty() {
            return false;
        }
        let line = file.remove(0);
        let idx = self.input_stack.len() - 1;
        self.input_stack[idx].line += 1;
        self.store_line(&line);
        true
    }

    /// `etex.ch` §24.362: the first time a file level reaches EOF, fake an
    /// empty line and insert `\everyeof` as a token list.
    fn maybe_every_eof(&mut self) -> bool {
        let list = self.eqtb.toks_par(EVERY_EOF_LOC);
        if list.is_empty() || self.cur_input().eof_seen {
            return false;
        }
        self.cur_input_mut().eof_seen = true;
        self.cur_input_mut().limit = self.first.saturating_sub(1);
        self.begin_token_list(list, crate::token::EVERY_EOF_TEXT);
        true
    }

    // §309: start_input.
    pub fn start_input(&mut self) {
        let fname = self.scan_file_name();
        let scanned = fname.clone();
        let mut fname = fname;
        if fname.ext.is_empty() {
            fname.ext = ".tex".to_string();
        }
        let full = fname.full();
        if self.shell_escape.enabled() && full.starts_with('|') {
            // pdfTeX would call `runpopen` in restricted mode.  This engine
            // has no pipe execution primitive, so say that explicitly
            // instead of misreporting the pipe command as a missing file.
            self.print_err(
                "pdflatex-rs: pipe input is not supported under restricted shell escape",
            );
            self.help(&[
                "The engine reports the source-compatible restricted status",
                "but does not execute external commands or read pipes.",
                "Use -no-shell-escape so packages skip shell-dependent input.",
            ]);
            self.fatal_error("*** (job aborted, unsupported pipe input)");
            return;
        }
        let Some((path, display)) = self.host.find_file_io(&full, pdflatex_rs_kpse::Format::Tex)
        else {
            // §537 `prompt_file_name`: the attempted name (without the
            // default .tex), the current line, then the batch-mode abort.
            self.print_err("I can't find file `");
            self.print_str(&scanned.display());
            self.print_str("'.");
            self.show_context();
            self.print_nl("(Press Enter to retry, or Control-D to exit)");
            self.print_nl("Please type another input file name");
            self.fatal_error("*** (job aborted, file error in nonstop mode)");
            return;
        };
        if self.job_name.is_empty() {
            self.job_name = fname.name.clone();
            self.open_log_file();
        }
        let tracked_aux = self.loaded_aux_input_candidate(&path, &display);
        let session = self.host.in_session();
        let (lines, raw_bytes) = if session || tracked_aux.is_some() {
            let (bytes, lines) = self.host.read_file_lines_io(&path);
            (lines, Some(bytes))
        } else {
            (self.host.read_file_lines(&path), None)
        };
        let file = self.files.len();
        if session {
            let raw = raw_bytes.as_deref().unwrap_or(&[]);
            self.host.note_source_open(file, &path, raw, &lines);
        }
        self.files.push(FileData {
            name: fname.name.clone(),
            display: display.clone(),
            lines,
            next: 0,
        });
        if let (Some(canonical), Some(bytes)) = (tracked_aux, raw_bytes) {
            self.note_loaded_input_read(canonical, &display, file, bytes);
        }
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
        self.host.flush_term(); // tex.web §537: update_terminal after the file name
        let trace_name = fname.name.clone();
        let trace_ext = fname.ext.clone();
        self.trace_input(&trace_name, &trace_ext);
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
    #[cold]
    #[inline(never)]
    pub(crate) fn clear_primitive_payload(&mut self) {
        self.primitive_payload = None;
    }

    #[cold]
    #[inline(never)]
    fn finish_cs_token_slow(&mut self) -> bool {
        let cmd = self.state.cur_cmd;
        if cmd >= OUTER_CALL {
            if cmd == DONT_EXPAND {
                self.handle_dont_expand();
            } else {
                self.check_outer_validity();
            }
        }
        if self.cur_cmd <= CAR_RET && self.cur_cmd >= TAB_MARK && self.align_state == 0 {
            self.insert_v_template();
            return self.done;
        }
        true
    }

    #[inline(never)]
    fn finish_non_cs_token_slow(&mut self, t: Token) -> Option<Token> {
        self.cur_cs = CsId::NONE;
        match t.kind() {
            TokenKind::Char(cat, byte) => {
                self.cur_cmd = cat;
                self.cur_chr = byte as i32;
                match cat {
                    LEFT_BRACE => {
                        self.align_state += 1;
                        Some(t)
                    }
                    RIGHT_BRACE => {
                        self.align_state -= 1;
                        Some(t)
                    }
                    TAB_MARK | CAR_RET if self.align_state == 0 => {
                        self.insert_v_template();
                        self.done.then(|| self.pack_current_token())
                    }
                    _ => Some(t),
                }
            }
            TokenKind::Param(n) => self.finish_param_token(n),
            _ => {
                if self.cur_cmd <= CAR_RET && self.cur_cmd >= TAB_MARK && self.align_state == 0 {
                    self.insert_v_template();
                    return self.done.then(|| self.pack_current_token());
                }
                Some(self.pack_current_token())
            }
        }
    }

    #[inline(never)]
    fn finish_param_token(&mut self, n: u8) -> Option<Token> {
        let mut cur_n = n;
        loop {
            let state = &mut self.state;
            let top = state.input_stack.last()?;
            let start = top.limit;
            let span = cur_n
                .checked_sub(1)
                .and_then(|k| state.param_stack.get(start + k as usize))
                .copied();
            if let Some(span) = span {
                if !span.is_empty() {
                    if let Some(&first) = state.param_tokens.get(span.start as usize) {
                        let (name, line, eof_seen, file_line_inherited) =
                            (top.name, top.line, top.eof_seen, top.file_line_inherited);
                        let param_ptr = state.param_stack.len();
                        state.input_stack.push(InputState {
                            list: None,
                            start: span.start as usize,
                            loc: 1,
                            limit: param_ptr,
                            name,
                            aux: span.end,
                            index: PARAMETER,
                            line,
                            state: LexState::TokenList,
                            source_kind: SourceKind::Param,
                            eof_seen,
                            file_line_inherited,
                        });
                        if (first.raw() >> 8) == OUT_PARAM as u32 {
                            cur_n = first.raw() as u8;
                            continue;
                        }
                        return self.decode_fast_token(first);
                    }
                }
            }
            // Empty or missing parameter: read the next token directly from
            // the active frame without bouncing through `get_next_slow`.
            let next = match state.input_stack.last_mut() {
                Some(lvl) => {
                    if let Some(list) = &lvl.list {
                        list.as_slice().get(lvl.loc).copied().inspect(|_| {
                            lvl.loc += 1;
                        })
                    } else if lvl.source_kind == SourceKind::Param {
                        let idx = lvl.start + lvl.loc;
                        if idx < lvl.aux as usize {
                            state.param_tokens.get(idx).copied().inspect(|_| {
                                lvl.loc += 1;
                            })
                        } else {
                            None
                        }
                    } else {
                        None
                    }
                }
                None => None,
            };
            if let Some(next) = next {
                if (next.raw() >> 8) == OUT_PARAM as u32 {
                    cur_n = next.raw() as u8;
                    continue;
                }
                return self.decode_fast_token(next);
            }
            // The next frame may end with another empty argument. Let
            // get_next_slow unwind those frames iteratively.
            return None;
        }
    }

    #[inline(always)]
    fn decode_fast_token(&mut self, t: Token) -> Option<Token> {
        let raw = t.raw();
        let state = &mut self.state;
        if raw >= CS_TOKEN_FLAG {
            let p = (raw - CS_TOKEN_FLAG) as usize;
            let fm = state.eqtb.fast[p];
            let cmd = fm.cmd;
            state.cur_cs = CsId(p as u32);
            state.cur_cmd = cmd;
            state.cur_chr = fm.chr;
            if cmd < OUTER_CALL && (state.align_state != 0 || cmd.wrapping_sub(TAB_MARK) > 1) {
                return Some(if p == 0 {
                    self.pack_current_token()
                } else {
                    t
                });
            }
            return self
                .finish_cs_token_slow()
                .then(|| self.pack_current_token());
        }
        let cat = (raw >> 8) as u16;
        if cat.wrapping_sub(MAC_PARAM) <= (OTHER_CHAR - MAC_PARAM) {
            state.cur_cs = CsId::NONE;
            state.cur_cmd = cat;
            state.cur_chr = raw as u8 as i32;
            return Some(t);
        }
        match cat {
            OUT_PARAM => return self.finish_param_token(raw as u8),
            LEFT_BRACE => state.align_state += 1,
            RIGHT_BRACE => state.align_state -= 1,
            MATH_SHIFT => {}
            _ => return self.finish_non_cs_token_slow(t),
        }
        state.cur_cs = CsId::NONE;
        state.cur_cmd = cat;
        state.cur_chr = raw as u8 as i32;
        Some(t)
    }

    /// Fetch from the active inline token-list frame on `State`.  The original
    /// packed token is reused after decoding unless the scanner changes the
    /// meaning of the input (for example when inserting an alignment template).
    #[inline(always)]
    pub(crate) fn try_get_next_fast(&mut self) -> Option<Token> {
        if self.primitive_payload.is_none() {
            let state = &mut self.state;
            if let Some(lvl) = state.input_stack.last_mut() {
                if let Some(list) = &lvl.list {
                    if let Some(&t) = list.as_slice().get(lvl.loc) {
                        lvl.loc += 1;
                        return self.decode_fast_token(t);
                    }
                } else if lvl.source_kind == SourceKind::Param {
                    let idx = lvl.start + lvl.loc;
                    if idx < lvl.aux as usize {
                        if let Some(&t) = state.param_tokens.get(idx) {
                            lvl.loc += 1;
                            return self.decode_fast_token(t);
                        }
                    }
                }
            }
        }
        self.try_get_next_refill()
    }

    /// Handle frame boundaries, backed-up tokens, and pending primitive
    /// payloads out of line so `try_get_next_fast` stays compact in callers.
    #[inline(never)]
    fn try_get_next_refill(&mut self) -> Option<Token> {
        if self.primitive_payload.is_some() {
            self.clear_primitive_payload();
        }
        let state = &mut self.state;
        let t = loop {
            let lvl = state.input_stack.last_mut()?;
            if let Some(list) = &lvl.list {
                if let Some(&token) = list.as_slice().get(lvl.loc) {
                    lvl.loc += 1;
                    break token;
                }
                if lvl.index == MACRO {
                    let param_start = lvl.limit;
                    state.release_macro_arguments(param_start);
                } else if matches!(lvl.index, U_TEMPLATE | V_TEMPLATE) {
                    return None;
                }
            } else {
                match lvl.source_kind {
                    SourceKind::Param => {
                        let idx = lvl.start + lvl.loc;
                        if idx < lvl.aux as usize {
                            if let Some(&token) = state.param_tokens.get(idx) {
                                lvl.loc += 1;
                                break token;
                            }
                        }
                        if lvl.index != PARAMETER {
                            return None;
                        }
                    }
                    SourceKind::BackedUp => {
                        if lvl.loc == 0 {
                            lvl.loc = 1;
                            break Token::from_raw(lvl.aux);
                        }
                        if !matches!(lvl.index, BACKED_UP | INSERTED) {
                            return None;
                        }
                    }
                    // File/terminal levels and suppressed control sequences use the slow scanner.
                    _ => return None,
                }
            }
            let len = state.input_stack.len();
            if len <= 1 {
                return None;
            }
            state.input_stack.truncate(len - 1);
        };
        self.decode_fast_token(t)
    }

    pub fn get_next(&mut self) {
        if self.try_get_next_fast().is_none() {
            self.get_next_slow();
        }
    }

    #[inline(never)]
    pub(crate) fn get_next_slow(&mut self) {
        'restart: loop {
            self.cur_cs = CsId::NONE;
            let state = &mut self.state;
            let lvl = state
                .input_stack
                .last_mut()
                .expect("input stack never empty");
            if lvl.state == LexState::TokenList {
                // §340: input from a token list.
                let t = if let Some(list) = &lvl.list {
                    let slice = list.as_slice();
                    let loc = lvl.loc;
                    if loc < slice.len() {
                        lvl.loc = loc + 1;
                        slice[loc]
                    } else {
                        self.end_token_list();
                        continue 'restart;
                    }
                } else if lvl.source_kind == SourceKind::Param {
                    let idx = lvl.start + lvl.loc;
                    if idx < lvl.aux as usize {
                        if let Some(&tok) = state.param_tokens.get(idx) {
                            lvl.loc += 1;
                            tok
                        } else {
                            self.end_token_list();
                            continue 'restart;
                        }
                    } else {
                        self.end_token_list();
                        continue 'restart;
                    }
                } else if lvl.source_kind == SourceKind::BackedUp {
                    if lvl.loc == 0 {
                        lvl.loc = 1;
                        Token::from_raw(lvl.aux)
                    } else {
                        self.end_token_list();
                        continue 'restart;
                    }
                } else if lvl.source_kind == SourceKind::DontExpand {
                    let tok = Token::from_raw(lvl.aux);
                    if lvl.loc == 0 {
                        lvl.loc = 2;
                        let p = (tok.raw() - CS_TOKEN_FLAG) as usize;
                        let fm = state.eqtb.fast[p];
                        state.cur_cs = CsId(p as u32);
                        if fm.cmd > MAX_COMMAND {
                            state.cur_cmd = RELAX;
                            state.cur_chr = NO_EXPAND_FLAG;
                            return;
                        }
                        state.cur_cmd = fm.cmd;
                        state.cur_chr = fm.chr;
                        if self.cur_cmd <= CAR_RET
                            && self.cur_cmd >= TAB_MARK
                            && self.align_state == 0
                        {
                            self.insert_v_template();
                            if self.done {
                                return;
                            }
                            continue 'restart;
                        }
                        return;
                    } else if lvl.loc == 1 {
                        lvl.loc = 2;
                        tok
                    } else {
                        self.end_token_list();
                        continue 'restart;
                    }
                } else {
                    self.end_token_list();
                    continue 'restart;
                };
                let raw = t.raw();
                if raw >= CS_TOKEN_FLAG {
                    let p = (raw - CS_TOKEN_FLAG) as usize;
                    let fm = state.eqtb.fast[p];
                    let cmd = fm.cmd;
                    state.cur_cs = CsId(p as u32);
                    state.cur_cmd = cmd;
                    state.cur_chr = fm.chr;
                    if cmd >= OUTER_CALL {
                        if cmd == DONT_EXPAND {
                            self.handle_dont_expand();
                        } else {
                            self.check_outer_validity();
                        }
                    }
                    if self.cur_cmd <= CAR_RET && self.cur_cmd >= TAB_MARK && self.align_state == 0
                    {
                        self.insert_v_template();
                        if self.done {
                            return;
                        }
                        continue 'restart;
                    }
                    return;
                }
                if self.finish_non_cs_token_slow(t).is_some() {
                    return;
                }
                continue 'restart;
            } else {
                match self.get_next_from_file() {
                    FileNext::Token => {}
                    FileNext::Restart => continue 'restart,
                    FileNext::Return => return,
                }
            }
            // §340: if an alignment entry has just ended, insert the
            // \<v_j> template and retry the delimiter token.
            if self.cur_cmd <= CAR_RET && self.cur_cmd >= TAB_MARK && self.align_state == 0 {
                self.insert_v_template();
                if self.done {
                    return;
                }
                continue 'restart;
            }
            return;
        }
    }

    #[cold]
    fn handle_dont_expand(&mut self) {
        // §341: get next token suppressing expansion.
        let (l, len, next) = {
            let state = &self.state;
            let lvl = state.input_stack.last().expect("input stack never empty");
            (
                lvl.loc,
                lvl.token_list_len(),
                lvl.token_at(lvl.loc, &state.param_tokens),
            )
        };
        if l < len {
            let nt = next.expect("token-list position in range");
            if let Some(cs2) = nt.cs_id() {
                self.cur_cs = cs2;
                self.cur_input_mut().loc = len;
                let m = &self.state.eqtb.meanings[cs2.0 as usize];
                let cmd = m.cmd;
                let chr = m.payload.as_value();
                self.state.cur_cmd = cmd;
                self.state.cur_chr = chr;
                if self.cur_cmd > MAX_COMMAND {
                    self.cur_cmd = RELAX;
                    self.cur_chr = NO_EXPAND_FLAG;
                }
            }
        }
    }

    #[inline(never)]
    fn get_next_from_file(&mut self) -> FileNext {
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
                        return FileNext::Token;
                    }
                    if cat == ACTIVE_CHAR {
                        let cs = CsId((ACTIVE_BASE + chr as usize) as u32);
                        self.cur_cs = cs;
                        let fm = self.state.eqtb.fast[cs.0 as usize];
                        self.state.cur_cmd = fm.cmd;
                        self.state.cur_chr = fm.chr;
                        self.cur_input_mut().state = LexState::MidLine;
                        if self.cur_cmd >= OUTER_CALL {
                            self.check_outer_validity();
                        }
                        return FileNext::Token;
                    }
                    if cat == SUP_MARK {
                        // §334: expanded character codes.
                        let loc2 = self.cur_input().loc;
                        let limit2 = self.cur_input().limit;
                        if chr == self.buffer.get(loc2).copied().unwrap_or(0) && loc2 < limit2 {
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
                        return FileNext::Token;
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
                        return FileNext::Restart;
                    }
                    // §335: spaces, braces and changes of state.
                    if state == LexState::MidLine && cat == SPACER {
                        self.cur_input_mut().state = LexState::SkipBlanks;
                        self.cur_chr = b' ' as i32;
                        return FileNext::Token;
                    }
                    if state == LexState::MidLine && cat == CAR_RET {
                        let limit = self.cur_input().limit;
                        self.cur_input_mut().loc = limit + 1;
                        self.cur_cmd = SPACER;
                        self.cur_chr = b' ' as i32;
                        return FileNext::Token;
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
                        let fm = self.state.eqtb.fast[par];
                        self.state.cur_cmd = fm.cmd;
                        self.state.cur_chr = fm.chr;
                        if self.cur_cmd >= OUTER_CALL {
                            self.check_outer_validity();
                        }
                        return FileNext::Token;
                    }
                    if cat == LEFT_BRACE {
                        if state != LexState::MidLine {
                            self.cur_input_mut().state = LexState::MidLine;
                        }
                        self.align_state += 1;
                        return FileNext::Token;
                    }
                    if cat == RIGHT_BRACE {
                        if state != LexState::MidLine {
                            self.cur_input_mut().state = LexState::MidLine;
                        }
                        self.align_state -= 1;
                        return FileNext::Token;
                    }
                    if (state == LexState::SkipBlanks || state == LexState::NewLine)
                        && matches!(
                            cat,
                            MATH_SHIFT | TAB_MARK | MAC_PARAM | SUB_MARK | LETTER | OTHER_CHAR
                        )
                    {
                        self.cur_input_mut().state = LexState::MidLine;
                        return FileNext::Token;
                    }
                    return FileNext::Token;
                }
            } else {
                // §336: move to the next line of the file.
                self.cur_input_mut().state = LexState::NewLine;
                match self.cur_input().name {
                    InputName::File(_) => {
                        if !self.force_eof && self.read_next_line() {
                            continue 'switch;
                        }
                        if !self.force_eof && self.maybe_every_eof() {
                            return FileNext::Restart;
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
                            return FileNext::Return;
                        }
                        return FileNext::Restart;
                    }
                    InputName::Pseudo(traced) => {
                        if !self.force_eof && self.pseudo_read_line() {
                            continue 'switch;
                        }
                        if !self.force_eof && self.maybe_every_eof() {
                            return FileNext::Restart;
                        }
                        self.force_eof = false;
                        self.pseudo_files.pop();
                        if traced {
                            self.print_char(b')' as i32);
                            self.open_parens = self.open_parens.saturating_sub(1);
                        }
                        self.end_file_reading();
                        self.check_outer_validity();
                        if self.done {
                            return FileNext::Return;
                        }
                        return FileNext::Restart;
                    }
                    InputName::Read(_) => {
                        // §336: a `\read` line has ended; `get_token`
                        // returns the zero token, and `read_toks`
                        // closes the level.
                        self.cur_cmd = 0;
                        self.cur_chr = 0;
                        return FileNext::Return;
                    }
                    _ => {
                        self.fatal_error("*** (job aborted, no legal \\end found)");
                        return FileNext::Return;
                    }
                }
            }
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
                        let cs = self.state.eqtb.id_lookup(&self.state.buffer[loc..k]);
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
        let fm = self.state.eqtb.fast[p];
        self.state.cur_cmd = fm.cmd;
        self.state.cur_chr = fm.chr;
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

    /// Reuse a consumed inline backup when it is the only level §325
    /// would remove. The new backup inherits the underlying frame's context.
    #[inline(never)]
    fn rearm_inline_backup(&mut self) -> bool {
        let state = &mut self.state;
        let [.., parent, top] = state.input_stack.as_mut_slice() else {
            return false;
        };
        if parent.state == LexState::TokenList
            && parent.index != V_TEMPLATE
            && parent.loc >= parent.token_list_len()
        {
            return false;
        }
        let tok = state.cur_tok;
        state.align_state += Self::backup_brace_delta(tok);
        top.index = BACKED_UP;
        top.loc = 0;
        top.limit = parent.limit;
        top.name = parent.name;
        top.line = parent.line;
        top.eof_seen = parent.eof_seen;
        top.file_line_inherited = parent.file_line_inherited;
        top.list = None;
        top.aux = tok.raw();
        top.source_kind = SourceKind::BackedUp;
        true
    }

    #[inline]
    fn backup_brace_delta(tok: Token) -> i32 {
        match tok.raw() >> 8 {
            cat if cat == LEFT_BRACE as u32 => -1,
            cat if cat == RIGHT_BRACE as u32 => 1,
            _ => 0,
        }
    }

    // §325: back_input.
    pub fn back_input(&mut self) {
        while self.cur_input().state == LexState::TokenList
            && self.cur_input().loc >= self.cur_input().token_list_len()
            && self.cur_input().index != V_TEMPLATE
        {
            let top = self.cur_input();
            if matches!(top.index, BACKED_UP | INSERTED)
                && top.is_backed_up_token()
                && self.rearm_inline_backup()
            {
                return;
            }
            self.end_token_list();
        }
        let tok = self.cur_tok;
        self.state.align_state += Self::backup_brace_delta(tok);
        let (limit, name, line, eof_seen, file_line_inherited) = {
            let parent = self.cur_input();
            (
                parent.limit,
                parent.name,
                parent.line,
                parent.eof_seen,
                parent.file_line_inherited,
            )
        };
        self.input_stack.push(InputState {
            list: None,
            start: 0,
            loc: 0,
            limit,
            name,
            aux: tok.raw(),
            index: BACKED_UP,
            line,
            state: LexState::TokenList,
            source_kind: SourceKind::BackedUp,
            eof_seen,
            file_line_inherited,
        });
    }

    pub fn new_token_list(&mut self, tokens: Vec<Token>) -> TokenList {
        TokenList::new(tokens)
    }

    /// Push a single backed-up token without touching `align_state` or
    /// allocating a `TokenList` (used by `back_list`, `\the`, and `conv_toks`).
    #[inline]
    pub(crate) fn push_backed_up_token(&mut self, tok: Token) {
        let param_ptr = self.param_stack.len();
        let (name, line, eof_seen, file_line_inherited) = {
            let parent = self.cur_input();
            (
                parent.name,
                parent.line,
                parent.eof_seen,
                parent.file_line_inherited,
            )
        };
        self.input_stack.push(InputState {
            list: None,
            start: 0,
            loc: 0,
            limit: param_ptr,
            name,
            aux: tok.raw(),
            index: BACKED_UP,
            line,
            state: LexState::TokenList,
            source_kind: SourceKind::BackedUp,
            eof_seen,
            file_line_inherited,
        });
    }

    // §323: begin_token_list.
    pub fn begin_token_list(&mut self, p: TokenList, t: u32) {
        let param_ptr = self.param_stack.len();
        let (name, line, eof_seen, file_line_inherited) = {
            let parent = self.cur_input();
            (
                parent.name,
                parent.line,
                parent.eof_seen,
                parent.file_line_inherited,
            )
        };
        self.input_stack.push(InputState {
            list: Some(p),
            start: 0,
            loc: 0,
            limit: param_ptr,
            name,
            aux: 0,
            index: t,
            line,
            state: LexState::TokenList,
            source_kind: SourceKind::List,
            eof_seen,
            file_line_inherited,
        });
    }

    /// Push a macro body onto the input stack without cloning the parent level's token list.
    #[inline]
    pub(crate) fn begin_macro_token_list(&mut self, body: TokenList, cs: CsId, body_pos: usize) {
        let param_ptr = self.param_stack.len();
        let (line, eof_seen, file_line_inherited) = {
            let parent = self.cur_input();
            (parent.line, parent.eof_seen, parent.file_line_inherited)
        };
        self.input_stack.push(InputState {
            list: Some(body),
            start: 0,
            loc: body_pos,
            limit: param_ptr,
            name: InputName::Macro(cs),
            aux: 0,
            index: MACRO,
            line,
            state: LexState::TokenList,
            source_kind: SourceKind::List,
            eof_seen,
            file_line_inherited,
        });
    }

    /// Push a `PARAMETER` level referencing a span inside `param_tokens` (no `Rc` clone).
    #[cfg(test)]
    #[inline]
    pub(crate) fn begin_param_token_list(&mut self, span: ParamSpan) {
        let param_ptr = self.param_stack.len();
        let (name, line, eof_seen, file_line_inherited) = {
            let parent = self.cur_input();
            (
                parent.name,
                parent.line,
                parent.eof_seen,
                parent.file_line_inherited,
            )
        };
        self.input_stack.push(InputState {
            list: None,
            start: span.start as usize,
            loc: 0,
            limit: param_ptr,
            name,
            aux: span.end,
            index: PARAMETER,
            line,
            state: LexState::TokenList,
            source_kind: SourceKind::Param,
            eof_seen,
            file_line_inherited,
        });
    }

    #[cold]
    #[inline(never)]
    fn end_u_template(&mut self) {
        // §768: the scanner sets align_state to zero when the \<u_j>
        // template ends; an unbalanced template is an interwoven
        // preamble.
        if self.align_state > 500_000 {
            self.align_state = 0;
        } else {
            self.fatal_error("(interwoven alignment preambles are not allowed)");
        }
    }

    // §324: end_token_list.
    pub fn end_token_list(&mut self) {
        let top = self.cur_input();
        let token_type = top.index;
        if token_type == MACRO {
            let param_start = top.limit;
            self.state.release_macro_arguments(param_start);
        } else if token_type == U_TEMPLATE {
            self.end_u_template();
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
                        // §311: insert `\cr}` and reset align_state so the
                        // runaway preamble ends at the next row boundary.
                        let cr = Token::cs(CsId(FROZEN_CR as u32));
                        let right = Token::right_brace();
                        let list = TokenList::new(vec![cr, right]);
                        self.begin_token_list(list, INSERTED);
                        self.align_state = -1_000_000;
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

    #[inline]
    pub(crate) fn pack_current_token(&self) -> Token {
        let state = &self.state;
        if state.cur_cs != CsId::NONE {
            Token::cs(state.cur_cs)
        } else {
            Token::char(state.cur_cmd, state.cur_chr as u8)
        }
    }

    // §342: get_token.
    pub fn get_token(&mut self) {
        self.state.cur_tok = match self.try_get_next_fast() {
            Some(token) => token,
            None => {
                self.get_next_slow();
                self.pack_current_token()
            }
        };
    }

    /// e-TeX `get_x_or_protected` (pdftex.web:38763-38775).
    /// Alignment lookahead must leave protected macros for the cell body.
    pub(crate) fn get_x_or_protected(&mut self) {
        loop {
            self.get_token();
            if self.cur_cmd <= MAX_COMMAND
                || (self.cur_cmd >= CALL
                    && self.cur_cmd < END_TEMPLATE
                    && self.eqtb.fast[self.cur_cs.0 as usize].is_protected())
            {
                return;
            }
            self.expand();
            if self.done {
                return;
            }
        }
    }

    pub fn get_x_token(&mut self) {
        self.state.cur_tok = loop {
            let token = self.try_get_next_fast();
            if token.is_none() {
                self.get_next_slow();
            }
            if self.state.cur_cmd <= MAX_COMMAND {
                break token.unwrap_or_else(|| self.pack_current_token());
            }
            if self.state.cur_cmd >= CALL && self.state.cur_cmd < END_TEMPLATE {
                self.macro_call();
            } else if self.state.cur_cmd >= END_TEMPLATE {
                self.state.cur_cs = CsId(FROZEN_ENDV as u32);
                self.state.cur_cmd = ENDV;
                break Token::cs(self.state.cur_cs);
            } else {
                self.expand();
            }
            if self.state.done {
                return;
            }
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

    // `etex.ch` §24.358: \scantokens creates a pseudo file from the text of
    // the balanced token list, split at \newlinechar.
    pub fn pseudo_start(&mut self) {
        let list = self.scan_toks(false, false);
        let old = self.selector;
        self.selector = crate::NEW_STRING;
        self.string_buf.clear();
        self.token_show(TokenList::new(list));
        self.selector = old;
        let bytes = std::mem::take(&mut self.string_buf);
        let nl = self.eqtb.int_par(NEW_LINE_CHAR_CODE);
        let mut lines: Vec<Vec<u8>> = Vec::new();
        if (0..=255).contains(&nl) {
            let mut cur = Vec::new();
            for &b in &bytes {
                if b as i32 == nl {
                    lines.push(std::mem::take(&mut cur));
                } else {
                    cur.push(b);
                }
            }
            if !cur.is_empty() {
                lines.push(cur);
            }
        } else if !bytes.is_empty() {
            lines.push(bytes);
        }
        self.pseudo_files.push(lines);
        let traced = self.eqtb.int_par(TRACING_SCAN_TOKENS_CODE) > 0;
        self.begin_named_reading(InputName::Pseudo(traced));
        let idx = self.input_stack.len() - 1;
        let start = self.input_stack[idx].start;
        let level = &mut self.input_stack[idx];
        level.line = 0;
        level.limit = start;
        level.loc = start + 1;
        level.state = LexState::NewLine;
        if traced {
            if self.term_offset > self.max_print_line - 3 {
                self.print_ln();
            } else if self.term_offset > 0 || self.file_offset > 0 {
                self.print_char(b' ' as i32);
            }
            self.print_char(b'(' as i32);
            self.print_char(b' ' as i32);
            self.open_parens += 1;
        }
    }

    // §482-486: read_toks.  `readline` (e-TeX \readline) stores the line's
    // characters verbatim instead of tokenizing them.
    pub fn read_toks(&mut self, n: i32, r: CsId, readline: bool) -> TokenList {
        let m = if (0..=15).contains(&n) { n as u8 } else { 16 };
        let saved_status = self.scanner_status;
        let saved_warning = self.warning_index;
        let saved_align = self.align_state;
        self.scanner_status = DEFINING;
        self.warning_index = r;
        self.align_state = 1_000_000;
        let mut tokens: Vec<Token> = vec![Token::end_match()];
        loop {
            self.begin_named_reading(InputName::Read(m));
            let idx = self.input_stack.len() - 1;
            let start = self.input_stack[idx].start;
            let status = self.read_open[m as usize];
            let line = if status == READ_CLOSED {
                if self.interaction > crate::cmd::NONSTOP_MODE {
                    self.read_terminal_line()
                } else {
                    self.fatal_error("*** (cannot \\read from terminal in nonstop modes)");
                    Vec::new()
                }
            } else if let Some(line) = self.host.next_in_line(m) {
                self.read_open[m as usize] = READ_NORMAL;
                line
            } else {
                self.host.close_in(m);
                self.read_open[m as usize] = READ_CLOSED;
                Vec::new()
            };
            {
                let level = &mut self.input_stack[idx];
                level.state = LexState::NewLine;
                level.line = 1;
                level.start = start;
            }
            self.store_line(&line);
            self.cur_input_mut().state = LexState::NewLine;
            if readline {
                loop {
                    let (loc, limit) = (self.cur_input().loc, self.cur_input().limit);
                    if loc > limit {
                        break;
                    }
                    let b = self.buffer.get(loc).copied().unwrap_or(0);
                    self.cur_input_mut().loc += 1;
                    tokens.push(if b == b' ' {
                        Token::space()
                    } else {
                        Token::other(b)
                    });
                }
            } else {
                loop {
                    self.get_token();
                    if self.cur_tok == Token::none() {
                        break;
                    }
                    if self.align_state < 1_000_000 {
                        loop {
                            self.get_token();
                            if self.cur_tok == Token::none() {
                                break;
                            }
                        }
                        self.align_state = 1_000_000;
                        break;
                    }
                    tokens.push(self.cur_tok);
                }
            }
            self.end_file_reading();
            if self.align_state == 1_000_000 {
                break;
            }
        }
        self.scanner_status = saved_status;
        self.warning_index = saved_warning;
        self.align_state = saved_align;
        TokenList::new(tokens)
    }

    fn read_terminal_line(&mut self) -> Vec<u8> {
        self.print_ln();
        self.host.flush_term(); // tex.web §62: update_terminal before input
        self.host.read_stdin_line()
    }

    // double quote toggles TeX's quoted state and is not part of the name;
    // spaces end the name only outside quotes.  The area ends at the last
    // directory separator and the extension starts at the last dot.
    pub fn scan_file_name(&mut self) -> FileName {
        self.name_in_progress = true;
        loop {
            self.get_x_token();
            if self.cur_cmd != SPACER {
                break;
            }
        }
        // `tex.ch` §29.526: a left brace begins a balanced, expanded token
        // list whose text is the file name (spaces allowed).
        if self.cur_cmd == LEFT_BRACE {
            self.back_input();
            let saved_status = self.scanner_status;
            let saved_warning = self.warning_index;
            let list = self.scan_toks(false, true);
            self.scanner_status = saved_status;
            self.warning_index = saved_warning;
            let old = self.selector;
            self.selector = crate::NEW_STRING;
            self.string_buf.clear();
            self.token_show(TokenList::new(list));
            self.selector = old;
            let chars = std::mem::take(&mut self.string_buf);
            self.name_in_progress = false;
            return compose_file_name(&chars, false);
        }
        let mut bytes = Vec::new();
        let mut quoted = false;
        let mut area_delimiter = 0usize;
        let mut ext_delimiter = 0usize;
        loop {
            if self.cur_cmd > OTHER_CHAR || self.cur_chr > 255 {
                self.back_input();
                break;
            }
            let c = self.cur_chr as u8;
            if c == b' ' && !quoted {
                break;
            }
            if c == b'"' {
                quoted = !quoted;
            } else {
                bytes.push(c);
                let len = bytes.len();
                if c == b'/' {
                    area_delimiter = len;
                    ext_delimiter = 0;
                } else if c == b'.' {
                    ext_delimiter = len;
                }
            }
            self.get_x_token();
        }
        self.name_in_progress = false;
        let s = String::from_utf8_lossy(&bytes).into_owned();
        let (area, name, ext) = if ext_delimiter == 0 {
            (
                s[..area_delimiter].to_string(),
                s[area_delimiter..].to_string(),
                String::new(),
            )
        } else {
            (
                s[..area_delimiter].to_string(),
                s[area_delimiter..ext_delimiter - 1].to_string(),
                s[ext_delimiter - 1..].to_string(),
            )
        };
        FileName { area, name, ext }
    }
}

/// Build one `FileName` from scanned characters (`more_name`/`end_name`,
/// `tex.ch` §29.516-517).  Quotes toggle the quoted state and are dropped;
/// spaces end the name when `stop_at_space` is set; the area ends at the last
/// `/` and the extension starts at the last dot after it.
fn compose_file_name(chars: &[u8], stop_at_space: bool) -> FileName {
    let mut bytes = Vec::new();
    let mut quoted = false;
    let mut area_delimiter = 0usize;
    let mut ext_delimiter = 0usize;
    for &c in chars {
        if c == b' ' && stop_at_space && !quoted {
            break;
        }
        if c == b'"' {
            quoted = !quoted;
            continue;
        }
        bytes.push(c);
        let len = bytes.len();
        if c == b'/' {
            area_delimiter = len;
            ext_delimiter = 0;
        } else if c == b'.' {
            ext_delimiter = len;
        }
    }
    let s = String::from_utf8_lossy(&bytes).into_owned();
    let (area, name, ext) = if ext_delimiter == 0 {
        (
            s[..area_delimiter].to_string(),
            s[area_delimiter..].to_string(),
            String::new(),
        )
    } else {
        (
            s[..area_delimiter].to_string(),
            s[area_delimiter..ext_delimiter - 1].to_string(),
            s[ext_delimiter - 1..].to_string(),
        )
    };
    FileName { area, name, ext }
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
    match vm.cur_chr {
        1 => vm.force_eof = true,
        2 => vm.pseudo_start(),
        _ => {
            if vm.name_in_progress {
                vm.insert_relax();
            } else {
                vm.start_input();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Vm;
    use crate::cmd::BATCH_MODE;

    fn u_template(byte: u8) -> TokenList {
        TokenList::new(vec![Token::other(byte)])
    }

    #[test]
    fn public_input_frames_can_be_replaced_between_token_reads() {
        let mut vm = Vm::new(BATCH_MODE, true).expect("test startup environment");
        vm.begin_token_list(
            TokenList::new(vec![Token::letter(b'a'), Token::letter(b'b')]),
            INSERTED,
        );
        vm.get_token();
        assert_eq!(vm.cur_tok, Token::letter(b'a'));
        assert_eq!(vm.cur_input().loc, 1);

        let frame = vm.state.input_stack.last_mut().unwrap();
        frame.set_source(crate::TokenSource::List(TokenList::new(vec![Token::letter(b'c')])));
        frame.loc = 0;
        vm.get_token();
        assert_eq!(vm.cur_tok, Token::letter(b'c'));
    }

    #[test]
    fn replacing_or_mutating_vm_state_between_token_fetches_is_sound() {
        let mut vm = Vm::new(BATCH_MODE, true).expect("test startup environment");
        vm.begin_token_list(
            TokenList::new(vec![
                Token::letter(b'a'),
                Token::letter(b'b'),
                Token::letter(b'c'),
            ]),
            INSERTED,
        );
        vm.get_token();
        assert_eq!(vm.cur_tok, Token::letter(b'a'));

        // Replace the entire `vm.state` mid-stream, read from the replacement,
        // then swap the saved state back in and verify it continues at `b`.
        let mut alt_vm = Vm::new(BATCH_MODE, true).expect("test startup environment");
        alt_vm.begin_token_list(
            TokenList::new(vec![Token::letter(b'x'), Token::letter(b'y')]),
            INSERTED,
        );
        let mut saved_state = std::mem::replace(&mut vm.state, alt_vm.state);

        vm.get_token();
        assert_eq!(vm.cur_tok, Token::letter(b'x'));
        vm.get_token();
        assert_eq!(vm.cur_tok, Token::letter(b'y'));

        // Mutate `saved_state`'s input stack directly while detached, then swap
        // it back into `vm.state`.
        saved_state.input_stack.push(InputState {
            list: None,
            start: 0,
            loc: 0,
            limit: 0,
            name: InputName::Terminal,
            aux: Token::letter(b'z').raw(),
            index: BACKED_UP,
            line: 0,
            state: LexState::TokenList,
            source_kind: SourceKind::BackedUp,
            eof_seen: false,
            file_line_inherited: false,
        });
        vm.state = saved_state;
        vm.get_token();
        assert_eq!(vm.cur_tok, Token::letter(b'z'));
        vm.get_token();
        assert_eq!(vm.cur_tok, Token::letter(b'b'));

        // Push a parameter frame, read one token, then truncate `param_tokens`
        // publicly between fetches: the scanner must not panic or read stale data.
        vm.state.param_tokens.extend_from_slice(&[
            Token::letter(b'p'),
            Token::letter(b'q'),
            Token::letter(b'r'),
        ]);
        vm.begin_param_token_list(ParamSpan { start: 0, end: 3 });
        vm.get_token();
        assert_eq!(vm.cur_tok, Token::letter(b'p'));

        // Truncate the parameter backing buffer beneath the active frame.
        vm.state.param_tokens.truncate(1);
        vm.get_token();
        // Exhausted/truncated param frame pops cleanly back to `c` on the outer list.
        assert_eq!(vm.cur_tok, Token::letter(b'c'));

        // Round-trip `vm.state` through `FormatState::capture` / `restore` mid-list.
        vm.begin_token_list(
            TokenList::new(vec![Token::letter(b'm'), Token::letter(b'n')]),
            INSERTED,
        );
        vm.get_token();
        assert_eq!(vm.cur_tok, Token::letter(b'm'));
        let snapshot = crate::snapshot::FormatState::capture(vm.state);
        vm.state = snapshot.restore().expect("format restore");
        vm.get_token();
        assert_eq!(vm.cur_tok, Token::letter(b'n'));
    }

    #[test]
    fn nested_backed_up_tokens_keep_stack_order_without_allocated_lists() {
        let mut vm = Vm::new(BATCH_MODE, true).expect("test startup environment");
        let first = Token::other(b'a');
        let second = Token::other(b'b');
        vm.cur_tok = first;
        vm.back_input();
        vm.cur_tok = second;
        vm.back_input();
        let top = vm.input_stack.len() - 1;
        assert_eq!(vm.input_stack[top].backed_up_token(), Some(second));
        assert_eq!(vm.input_stack[top].token_list_get(0), Some(second));
        assert_eq!(vm.input_stack[top].token_list_len(), 1);
        assert_eq!(vm.input_stack[top - 1].backed_up_token(), Some(first));
        assert_eq!(vm.input_stack[top - 1].token_list_get(0), Some(first));
        vm.end_token_list();
        assert_eq!(vm.cur_input().backed_up_token(), Some(first));
    }

    #[test]
    fn exhausted_empty_parameter_frames_unwind_iteratively() {
        let mut vm = Vm::new(BATCH_MODE, true).expect("test startup environment");
        let body = TokenList::new(vec![Token::param(1)]);
        let next = Token::letter(b'x');
        vm.begin_token_list(TokenList::new(vec![next]), INSERTED);
        for _ in 0..100_000 {
            vm.begin_macro_token_list(body.clone(), CsId::NONE, 0);
            vm.param_stack.push(ParamSpan { start: 0, end: 0 });
        }
        vm.get_token();
        assert_eq!(vm.cur_tok, next);
        assert!(vm.param_stack.is_empty());
    }

    #[test]
    fn u_template_end_restores_canonical_zero() {
        let mut vm = Vm::new(BATCH_MODE, true).expect("test startup environment");
        for entry in [1_000_000, 1_000_001, 1_000_002] {
            vm.align_state = entry;
            vm.begin_token_list(u_template(b'a'), U_TEMPLATE);
            vm.end_token_list();
            assert_eq!(vm.align_state, 0);
        }
    }

    #[test]
    fn compact_input_state_preserves_current_line_and_snapshot_round_trip() {
        #[cfg(target_pointer_width = "64")]
        assert_eq!(std::mem::size_of::<InputState>(), 64);
        assert!(std::mem::size_of::<InputState>() <= 64);

        let mut vm = Vm::new(BATCH_MODE, true).expect("test startup environment");
        vm.files.push(FileData {
            name: "main".to_string(),
            display: "main.tex".to_string(),
            lines: vec![b"line1".to_vec(), b"line2".to_vec()],
            next: 0,
        });
        vm.files.push(FileData {
            name: "sub".to_string(),
            display: "sub.tex".to_string(),
            lines: vec![b"sub1".to_vec()],
            next: 0,
        });
        let cs = vm.id_lookup(b"testmacro");
        vm.geq_define(
            cs,
            Meaning {
                cmd: CALL,
                payload: Payload::Macro(TokenList::new(vec![
                    Token::end_match(),
                    Token::letter(b'a'),
                ])),
                level: Level::ONE,
            },
        );
        vm.begin_file_reading(0);
        vm.cur_input_mut().line = 42;
        assert_eq!(vm.current_line(), 42);

        // Nested macro and parameter frames inherit the enclosing file line.
        vm.begin_macro_token_list(TokenList::new(vec![Token::letter(b'a')]), cs, 0);
        assert_eq!(vm.current_line(), 42);
        vm.state.param_tokens.extend_from_slice(&[Token::letter(b'p')]);
        vm.begin_param_token_list(ParamSpan { start: 0, end: 1 });
        assert_eq!(vm.current_line(), 42);

        // Pseudo-file (\scantokens) and token/macro frames above it fall back
        // to the enclosing file line, while a nested File inside Pseudo reports
        // the inner file's line until closed.
        vm.pseudo_files.push(vec![b"x".to_vec()]);
        vm.begin_named_reading(InputName::Pseudo(false));
        vm.cur_input_mut().line = 7;
        assert_eq!(vm.current_line(), 42);
        vm.cur_cs = cs;
        vm.macro_call();
        assert!(matches!(vm.cur_input().name, InputName::Macro(_)));
        assert_eq!(vm.current_line(), 42);
        vm.begin_file_reading(1);
        vm.cur_input_mut().line = 9;
        assert_eq!(vm.current_line(), 9);
        vm.cur_cs = cs;
        vm.macro_call();
        assert_eq!(vm.current_line(), 9);
        vm.end_token_list();
        vm.end_file_reading();
        assert_eq!(vm.current_line(), 42);
        vm.end_token_list();
        vm.pseudo_files.pop();
        vm.end_file_reading();
        assert_eq!(vm.current_line(), 42);

        // \read and macro/backed-up/rearmed frames above \read must preserve
        // the enclosing file line (42, not Read's line 1).
        vm.begin_named_reading(InputName::Read(0));
        vm.cur_input_mut().line = 1;
        assert_eq!(vm.current_line(), 42);
        vm.cur_cs = cs;
        vm.macro_call();
        assert!(matches!(vm.cur_input().name, InputName::Macro(_)));
        assert_eq!(vm.current_line(), 42);
        vm.cur_tok = Token::letter(b'q');
        vm.back_input();
        assert_eq!(vm.current_line(), 42);
        // Consume the inline backup so a second back_input exercises rearm_inline_backup.
        vm.get_token();
        vm.cur_tok = Token::letter(b'r');
        vm.back_input();
        assert_eq!(vm.current_line(), 42);
        vm.end_token_list();
        vm.end_token_list();
        vm.end_file_reading();
        assert_eq!(vm.current_line(), 42);

        // Snapshot wire round-trip preserves File(u32) -> FormatInputName::File(usize),
        // Param start=0, and current_line() even when a restored Macro frame sits above
        // a Read frame with a different line number.
        vm.begin_named_reading(InputName::Read(0));
        vm.cur_input_mut().line = 1;
        vm.cur_cs = cs;
        vm.macro_call();
        let mut wire = Vec::new();
        let mut captured = crate::snapshot::FormatState::capture(vm.state);
        captured.write_format(&mut wire).unwrap();
        let mut reader = crate::dump::SliceBincodeReader::new(&wire);
        let restored = crate::snapshot::FormatState::read_format(&mut reader)
            .unwrap()
            .restore()
            .unwrap();
        assert!(matches!(restored.input_stack[1].name, InputName::File(0)));
        assert_eq!(restored.input_stack[1].line, 42);
        assert_eq!(restored.input_stack[3].start, 0);
        assert_eq!(
            restored.input_stack[3].token_list_get(0),
            Some(Token::letter(b'p'))
        );
        let mut restored_vm = Vm::new(BATCH_MODE, true).expect("test startup environment");
        restored_vm.state = restored;
        assert!(matches!(restored_vm.cur_input().name, InputName::Macro(_)));
        assert_eq!(restored_vm.current_line(), 42);
        restored_vm.end_token_list();
        restored_vm.end_file_reading();
        assert_eq!(restored_vm.current_line(), 42);
    }
}

pub fn register(r: &mut Registry) {
    r.primitive(" ", EX_SPACE, 0);
    r.primitive("input", INPUT, 0);
    r.primitive("endinput", INPUT, 1);
    r.primitive("scantokens", INPUT, 2);
    r.primitive("ignorespaces", IGNORE_SPACES, 0);
    r.primitive("par", PAR_END, 256);
    r.primitive("end", STOP, 0);
    r.primitive("dump", STOP, 1);
    r.expand_handler(INPUT, expand_input);
}
