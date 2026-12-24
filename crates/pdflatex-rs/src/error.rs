//! Error reporting and diagnostics (`tex.web` §71-98, §311-320).

use crate::cmd::*;
use crate::eqtb::*;
use crate::token::*;
use crate::{
    ABSORBING, ALIGNING, BATCH_MODE, DEFINING, ERROR_STOP_MODE, InputName, InputState, LexState,
    MATCHING, PSEUDO, SCROLL_MODE, TERM_AND_LOG, TERM_ONLY, Vm,
};

impl Vm {
    // §71: print_err.
    pub fn print_err(&mut self, s: &str) {
        if self.interaction == ERROR_STOP_MODE {
            // no terminal wake-up needed for the batch-like skeleton
        }
        self.print_nl("! ");
        self.print_str(s);
    }

    pub fn help(&mut self, lines: &[&str]) {
        // TeX stores help lines in reverse order (help_line[0] last); the
        // printing loop pops from the top, producing the written order.
        self.help_ptr = lines.len();
        let n = lines.len();
        for (i, l) in lines.iter().enumerate() {
            self.help_line[n - 1 - i] = (*l).to_string();
        }
    }

    pub fn clear_help(&mut self) {
        self.help_ptr = 0;
        self.use_err_help = false;
    }

    // §82: error.
    pub fn error(&mut self) {
        // tex.web §62: update_terminal, so the user sees the context at once.
        self.host.flush_term();
        self.host.flush_log();
        if self.history < ERROR_MESSAGE_ISSUED {
            self.history = ERROR_MESSAGE_ISSUED;
        }
        self.print_char(b'.' as i32);
        self.show_context();
        // error_stop_mode is treated like scroll_mode in this skeleton.
        if self.interaction == ERROR_STOP_MODE {
            // fall through without a dialog
        }
        self.error_count += 1;
        if self.error_count == 100 {
            self.print_nl("(That makes 100 errors; please try again.)");
            self.history = FATAL_ERROR_STOP;
            self.done = true;
            self.fatal = true;
        }
        // §82: put help message on the transcript file.
        if self.interaction > BATCH_MODE {
            self.selector -= 1;
        }
        if self.use_err_help {
            self.print_ln();
            self.give_err_help();
            self.use_err_help = false;
        } else {
            while self.help_ptr > 0 {
                self.help_ptr -= 1;
                let line = self.help_line[self.help_ptr].clone();
                self.print_nl(&line);
            }
        }
        self.print_ln();
        if self.interaction > BATCH_MODE {
            self.selector += 1;
        }
        self.print_ln();
    }

    pub fn int_error(&mut self, n: i32) {
        self.print_str(" (");
        self.print_int(n);
        self.print_char(b')' as i32);
        self.error();
    }

    /// `pdftex_warn` (`utils.c:258-273`): two fresh lines, the
    /// `pdfTeX warning: <invocation name>: ` prefix, the raw message bytes,
    /// and a newline.  Parser warnings pass bytes, not formatted UTF-8.
    pub fn pdftex_warn(&mut self, message: &[u8]) {
        self.print_ln();
        self.print_ln();
        self.print_str("pdfTeX warning: ");
        self.print_str(crate::host::invocation_name());
        self.print_str(": ");
        for &b in message.iter().take(1023) {
            self.print_char(b as i32);
        }
        self.print_ln();
    }

    /// `pdftex_warn` with `cur_file_name` active (`utils.c:258-273`), used by
    /// PDF inclusion metadata warnings.
    pub fn pdftex_warn_file(&mut self, file: &[u8], message: &[u8]) {
        self.print_ln();
        self.print_ln();
        self.print_str("pdfTeX warning: ");
        self.print_str(crate::host::invocation_name());
        self.print_str(" (file ");
        for &b in file {
            self.print_char(b as i32);
        }
        self.print_str("): ");
        for &b in message.iter().take(1023) {
            self.print_char(b as i32);
        }
        self.print_ln();
    }

    /// `pdf_warning(t, p, prepend_nl, append_nl)` from `pdftex.web:15640`
    /// (the web routine, not the C `pdftex_warn`): no invocation name.
    pub(crate) fn pdf_warning_web(
        &mut self,
        tag: &str,
        message: &[u8],
        prepend_nl: bool,
        append_nl: bool,
    ) {
        if self.interaction == ERROR_STOP_MODE {
            self.host.flush_term();
        }
        if prepend_nl {
            self.print_ln();
        }
        self.print_str("pdfTeX warning");
        if !tag.is_empty() {
            self.print_str(" (");
            self.print_str(tag);
            self.print_str(")");
        }
        self.print_str(": ");
        self.print_bytes(&message[..message.len().min(1023)]);
        if append_nl {
            self.print_ln();
        }
        if self.history == SPOTLESS {
            self.history = WARNING_ISSUED;
        }
    }

    fn give_err_help(&mut self) {
        let list = self.eqtb.toks_par(ERR_HELP_LOC);
        if !list.is_empty() {
            self.show_token_list(list.as_slice(), 0, None, 10_000_000);
        }
    }

    // §84: back_error / ins_error.
    pub fn back_error(&mut self) {
        self.back_input();
        self.error();
    }

    pub fn ins_error(&mut self) {
        self.back_input();
        if self.cur_input().state == LexState::TokenList {
            self.cur_input_mut().index = INSERTED;
        }
        self.error();
    }

    // §93: fatal_error / succumb.
    pub fn normalize_selector(&mut self) {
        self.selector = if self.log_opened {
            TERM_AND_LOG
        } else {
            TERM_ONLY
        };
        if self.job_name.is_empty() {
            self.open_log_file();
        }
        if self.interaction == BATCH_MODE {
            self.selector -= 1;
        }
    }

    pub fn fatal_error(&mut self, s: &str) {
        self.normalize_selector();
        self.print_err("Emergency stop");
        self.help(&[s]);
        self.succumb();
    }

    pub fn succumb(&mut self) {
        if self.interaction == ERROR_STOP_MODE {
            self.interaction = SCROLL_MODE;
        }
        if self.log_opened {
            self.error();
        }
        self.history = FATAL_ERROR_STOP;
        self.done = true;
        self.fatal = true;
    }

    pub fn overflow(&mut self, s: &str, n: i32) {
        self.normalize_selector();
        self.print_err("TeX capacity exceeded, sorry [");
        self.print_str(s);
        self.print_char(b'=' as i32);
        self.print_int(n);
        self.print_char(b']' as i32);
        self.help(&[
            "If you really absolutely need more capacity,",
            "you can ask a wizard to enlarge me.",
        ]);
        self.succumb();
    }

    // §311: runaway.
    pub fn runaway(&mut self) {
        if self.scanner_status > crate::SKIPPING {
            self.print_nl("Runaway ");
            let (what, list) = match self.scanner_status {
                MATCHING => {
                    let toks = if self.state.param_tokens_pin != usize::MAX {
                        let mut v = Vec::new();
                        if self.param_scan_open_brace != Token::none() {
                            v.push(self.param_scan_open_brace);
                        }
                        v.extend_from_slice(&self.state.param_tokens[self.param_scan_arg_start..]);
                        v
                    } else {
                        self.temp_head.clone()
                    };
                    ("argument", toks)
                }
                DEFINING => ("definition", self.scan_toks_head.clone()),
                ALIGNING => ("preamble", Vec::new()),
                ABSORBING => ("text", self.scan_toks_head.clone()),
                _ => ("text", Vec::new()),
            };
            self.print_str(what);
            self.print_char(b'?' as i32);
            self.print_ln();
            self.show_token_list(&list, 0, None, self.error_line - 10);
        }
    }

    // §313: show_context.
    pub fn show_context(&mut self) {
        let input_ptr = self.input_stack.len() - 1;
        let mut nn: i32 = -1;
        let mut bottom_line = false;
        let mut base_ptr = input_ptr;
        loop {
            let level = self.input_stack[base_ptr].clone();
            if level.state != LexState::TokenList {
                if matches!(level.name, InputName::File(_)) || base_ptr == 0 {
                    bottom_line = true;
                }
            }
            let ctx_lines = self.eqtb.int_par(ERROR_CONTEXT_LINES_CODE);
            if base_ptr == input_ptr || bottom_line || nn < ctx_lines {
                let displayed = self.display_context(&level, base_ptr == input_ptr);
                if displayed {
                    nn += 1;
                }
            } else if nn == ctx_lines {
                self.print_nl("...");
                nn += 1;
            }
            if bottom_line || base_ptr == 0 {
                break;
            }
            base_ptr -= 1;
        }
    }

    fn display_context(&mut self, level: &InputState, current: bool) -> bool {
        // §313: omit backed-up token lists that have already been read.
        if !(current
            || level.state != LexState::TokenList
            || level.index != BACKED_UP
            || level.loc < level.token_list_len())
        {
            return false;
        }
        self.tally = 0;
        let old_setting = self.selector;
        if level.state != LexState::TokenList {
            self.print_location(level);
            self.pseudoprint_line(level);
        } else {
            self.print_type_of_token_list(level);
            self.pseudoprint_token_list(level);
        }
        self.selector = old_setting;
        self.print_two_lines();
        true
    }

    fn print_location(&mut self, level: &InputState) {
        match &level.name {
            InputName::Terminal => {
                self.print_nl("<*>");
            }
            InputName::File(_) => {
                self.print_nl("l.");
                self.print_int(level.line);
            }
            InputName::Read(m) => {
                self.print_nl("<read ");
                if *m == 16 {
                    self.print_char(b'*' as i32);
                } else {
                    self.print_int(*m as i32);
                }
                self.print_char(b'>' as i32);
            }
            InputName::Pseudo(_) => {
                self.print_nl("l.");
                self.print_int(level.line);
            }
            InputName::Macro(_) => {}
        }
        self.print_char(b' ' as i32);
    }

    fn print_type_of_token_list(&mut self, level: &InputState) {
        match level.index {
            PARAMETER => self.print_nl("<argument> "),
            U_TEMPLATE | V_TEMPLATE => self.print_nl("<template> "),
            BACKED_UP => {
                if level.loc >= level.token_list_len() {
                    self.print_nl("<recently read> ");
                } else {
                    self.print_nl("<to be read again> ");
                }
            }
            INSERTED => self.print_nl("<inserted text> "),
            MACRO => {
                self.print_ln();
                if let InputName::Macro(cs) = level.name {
                    self.print_cs(cs);
                }
            }
            OUTPUT_TEXT => self.print_nl("<output> "),
            EVERY_PAR_TEXT => self.print_nl("<everypar> "),
            EVERY_MATH_TEXT => self.print_nl("<everymath> "),
            EVERY_DISPLAY_TEXT => self.print_nl("<everydisplay> "),
            EVERY_HBOX_TEXT => self.print_nl("<everyhbox> "),
            EVERY_VBOX_TEXT => self.print_nl("<everyvbox> "),
            EVERY_JOB_TEXT => self.print_nl("<everyjob> "),
            EVERY_CR_TEXT => self.print_nl("<everycr> "),
            MARK_TEXT => self.print_nl("<mark> "),
            WRITE_TEXT => self.print_nl("<write> "),
            crate::token::EVERY_EOF_TEXT => self.print_nl("<everyeof> "),
            _ => self.print_nl("?"),
        }
    }

    // §313: begin_pseudoprint.
    fn begin_pseudoprint(&mut self) -> usize {
        let l = self.tally;
        self.tally = 0;
        self.selector = PSEUDO;
        self.trick_count = 1_000_000;
        self.context_l = l;
        l
    }

    fn pseudoprint_line(&mut self, level: &InputState) {
        let _l = self.begin_pseudoprint();
        let limit = level.limit;
        let elc = self.end_line_char();
        let j = if self.buffer.get(limit) == Some(&elc) {
            limit
        } else {
            limit + 1
        };
        if j > 0 {
            for i in level.start..j {
                if i == level.loc {
                    self.set_trick_count();
                }
                let c = self.buffer.get(i).copied().unwrap_or(0);
                self.print_byte_public(c as i32);
            }
        }
    }

    fn pseudoprint_token_list(&mut self, level: &InputState) {
        let _l = self.begin_pseudoprint();
        if let Some(list) = &level.list {
            self.show_token_list(list.as_slice(), 0, Some(level.loc), 100_000);
            return;
        }
        match level.source_kind {
            crate::SourceKind::BackedUp => {
                let token = crate::token::Token::from_raw(level.aux);
                self.show_token_list(std::slice::from_ref(&token), 0, Some(level.loc), 100_000);
            }
            crate::SourceKind::DontExpand => {
                let pair = [
                    crate::token::Token::cs(crate::ids::CsId(crate::eqtb::FROZEN_DONT_EXPAND as u32)),
                    crate::token::Token::from_raw(level.aux),
                ];
                self.show_token_list(&pair, 0, Some(level.loc), 100_000);
            }
            crate::SourceKind::Param => {
                let tokens = self
                    .state
                    .param_tokens
                    .get(level.start..level.aux as usize)
                    .unwrap_or_default()
                    .to_vec();
                self.show_token_list(&tokens, 0, Some(level.loc), 100_000);
            }
            crate::SourceKind::List | crate::SourceKind::None => {
                self.show_token_list(&[], 0, Some(level.loc), 100_000);
            }
        }
    }

    // §313: print two lines using the pseudoprinted information.
    fn print_two_lines(&mut self) {
        if self.trick_count == 1_000_000 {
            self.set_trick_count();
        }
        let m = if self.tally < self.trick_count {
            self.tally as i64 - self.first_count as i64
        } else {
            self.trick_count as i64 - self.first_count as i64
        };
        let l = self.context_l;
        let n;
        let p;
        if l + self.first_count <= self.half_error_line {
            p = 0usize;
            n = l + self.first_count;
        } else {
            self.print_str("...");
            p = l + self.first_count - self.half_error_line + 3;
            n = self.half_error_line;
        }
        for q in p..self.first_count {
            let c = self.trick_buf[q % self.error_line];
            self.print_char(c as i32);
        }
        self.print_ln();
        for _ in 0..n {
            self.print_char(b' ' as i32);
        }
        let p_end = if m + n as i64 <= self.error_line as i64 {
            self.first_count as i64 + m
        } else {
            self.first_count as i64 + (self.error_line as i64 - n as i64 - 3)
        };
        let p_end = p_end.max(0) as usize;
        for q in self.first_count..p_end {
            let c = self.trick_buf[q % self.error_line];
            self.print_char(c as i32);
        }
        if m + n as i64 > self.error_line as i64 {
            self.print_str("...");
        }
    }

    // §668: print_mode.
    pub fn print_mode(&mut self, m: i32) {
        if m > 0 {
            match m / (MAX_COMMAND as i32 + 1) {
                0 => self.print_str("vertical"),
                1 => self.print_str("horizontal"),
                _ => self.print_str("display math"),
            }
        } else if m == 0 {
            self.print_str("no");
        } else {
            match (-m) / (MAX_COMMAND as i32 + 1) {
                0 => self.print_str("internal vertical"),
                1 => self.print_str("restricted horizontal"),
                _ => self.print_str("math"),
            }
        }
        self.print_str(" mode");
    }

    // e-TeX §; print_group and show_save_groups.
    pub fn print_group(&mut self, group: u8, level: u16, line: i32, entering: bool) {
        match group {
            BOTTOM_LEVEL => {
                self.print_str("bottom level");
                return;
            }
            SIMPLE_GROUP => self.print_str("simple"),
            SEMI_SIMPLE_GROUP => self.print_str("semi simple"),
            HBOX_GROUP => self.print_str("hbox"),
            ADJUSTED_HBOX_GROUP => self.print_str("adjusted hbox"),
            VBOX_GROUP => self.print_str("vbox"),
            VTOP_GROUP => self.print_str("vtop"),
            ALIGN_GROUP => self.print_str("align"),
            NO_ALIGN_GROUP => self.print_str("no align"),
            OUTPUT_GROUP => self.print_str("output"),
            DISC_GROUP => self.print_str("disc"),
            INSERT_GROUP => self.print_str("insert"),
            VCENTER_GROUP => self.print_str("vcenter"),
            MATH_GROUP => self.print_str("math"),
            MATH_CHOICE_GROUP => self.print_str("math choice"),
            MATH_SHIFT_GROUP => self.print_str("math shift"),
            MATH_LEFT_GROUP => self.print_str("math left"),
            _ => self.print_str("?"),
        }
        self.print_str(" group (level ");
        self.print_int(level as i32);
        self.print_char(b')' as i32);
        if line != 0 {
            if entering {
                self.print_str(" entered at line ");
            } else {
                self.print_str(" at line ");
            }
            self.print_int(line);
        }
    }

    /// §314 `show_activities`: the current list and every saved semantic
    /// nest level, innermost first.
    pub fn show_activities(&mut self) {
        let mut levels = self.nest.clone();
        levels.push(self.cur_list.clone());
        self.print_nl("");
        self.print_ln();
        let last = levels.len().saturating_sub(1);
        for (index, level) in levels.iter().rev().enumerate() {
            self.print_nl("### ");
            self.print_mode(level.mode);
            self.print_str(" entered at line ");
            self.print_int(level.mode_line.abs());
            if level.mode_line < 0 {
                self.print_str(" (\\output routine)");
            }
            // pdftex.web §314: horizontal levels carry the encoded initial
            // language and hyphen minima in prev_graf.
            if level.mode == crate::cmd::HMODE && level.prev_graf != 0o40600000 {
                self.print_str(" (language");
                self.print_int(level.prev_graf % 0o200000);
                self.print_str(":hyphenmin");
                self.print_int(level.prev_graf / 0o20000000);
                self.print_char(b',' as i32);
                self.print_int((level.prev_graf / 0o200000) % 0o100);
                self.print_char(b')' as i32);
            }
            // §314: at the outermost level, show the current page and then
            // the recent contributions (the list shown by show_box below).
            if index == last {
                self.show_page_status();
                if self.outer_head().is_some() {
                    self.print_nl("### recent contributions:");
                }
            }
            // §314 calls show_box for each semantic level, which reads
            // the current diagnostic limits rather than stale box state.
            self.depth_threshold = self.eqtb.int_par(crate::eqtb::SHOW_BOX_DEPTH_CODE);
            self.breadth_max = self.eqtb.int_par(crate::eqtb::SHOW_BOX_BREADTH_CODE);
            if self.breadth_max <= 0 {
                self.breadth_max = 5;
            }
            self.display_prefix.clear();
            self.show_node_list(level.head);
            self.print_ln();
            if level.mode.abs() == crate::cmd::VMODE {
                self.print_nl("prevdepth ");
                if level.prev_depth <= crate::nodes::IGNORE_DEPTH {
                    self.print_str("ignored");
                } else {
                    // tex.web §314 prints the bare scaled value here (no
                    // unit); the box display routines add units elsewhere.
                    self.print_scaled(level.prev_depth);
                }
            } else if level.mode.abs() == crate::cmd::HMODE {
                self.print_nl("spacefactor ");
                self.print_int(level.space_factor);
            } else if let Some(frac) = level.incompleat_noad {
                self.print_str("this will begin denominator of:");
                self.show_box(frac);
            }
        }
    }

    pub fn show_save_groups(&mut self) {
        self.print_nl("");
        self.print_ln();
        let mut group = self.eqtb.cur_group;
        let mut level = self.eqtb.cur_level.get().saturating_sub(1);
        let mut boundary = self.eqtb.cur_boundary;
        loop {
            let line = match self.eqtb.save_stack.get(boundary) {
                Some(SaveEntry::LevelBoundary { line, .. }) => *line,
                _ => 0,
            };
            self.print_nl("### ");
            self.print_group(group, level, line, true);
            if group == BOTTOM_LEVEL {
                break;
            }
            // Context in parentheses.
            self.print_str(" (");
            match group {
                SEMI_SIMPLE_GROUP => self.print_esc("begingroup"),
                SIMPLE_GROUP => self.print_char(b'{' as i32),
                MATH_SHIFT_GROUP => self.print_char(b'$' as i32),
                _ => {}
            }
            self.print_char(b')' as i32);
            let prev = match self.eqtb.save_stack.get(boundary) {
                Some(SaveEntry::LevelBoundary {
                    group, boundary, ..
                }) => (*group, *boundary),
                _ => (BOTTOM_LEVEL, 0),
            };
            group = prev.0;
            boundary = prev.1;
            level = level.saturating_sub(1);
        }
    }

    pub fn unimplemented(&mut self, what: &str) {
        self.print_err("pdflatex-rs: unimplemented in this milestone: ");
        self.print_str(what);
        self.help(&["This part of the interpreter has not been ported yet."]);
        self.error();
    }
}
