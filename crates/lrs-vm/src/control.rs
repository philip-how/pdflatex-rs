//! Main control, assignments and extensions (`tex.web` §1029-1054,
//! §1208-1281, §1354-1375, §1296).

use crate::cmd::*;
use crate::eqtb::*;
use crate::scan::*;
use crate::token::*;
use crate::{
    Vm, INSERTED, LOG_ONLY, NEW_STRING, TERM_AND_LOG, TERM_ONLY, WRITE_TEXT,
};

impl Vm {
    // §1029: main_control.
    pub fn main_control(&mut self) {
        loop {
            self.get_x_token();
            if self.done {
                return;
            }
            if self.dispatch() {
                return;
            }
            if self.done {
                return;
            }
        }
    }

    fn dispatch(&mut self) -> bool {
        match self.cur_cmd {
            RELAX => {}
            STOP => {
                if self.its_all_over() {
                    return true;
                }
            }
            SPACER => {}
            PAR_END => {}
            LEFT_BRACE => self.new_save_level(SIMPLE_GROUP),
            RIGHT_BRACE => self.handle_right_brace(),
            BEGIN_GROUP => self.new_save_level(SEMI_SIMPLE_GROUP),
            END_GROUP => {
                if self.eqtb.cur_group == SEMI_SIMPLE_GROUP {
                    self.unsave();
                } else {
                    self.off_save();
                }
            }
            AFTER_GROUP => {
                self.get_token();
                self.save_for_after(self.cur_tok);
            }
            AFTER_ASSIGNMENT => {
                self.get_token();
                self.after_token = Some(self.cur_tok);
            }
            IGNORE_SPACES => {
                loop {
                    self.get_x_token();
                    if self.cur_cmd != SPACER {
                        break;
                    }
                }
                if self.done {
                    return false;
                }
                return self.dispatch();
            }
            MESSAGE => self.issue_message(),
            EXTENSION => self.do_extension(false),
            XRAY => self.show_whatever(),
            CASE_SHIFT => self.shift_case(),
            PREFIX | DEF | LET | SHORTHAND_DEF | DEF_CODE | ASSIGN_INT | ASSIGN_DIMEN
            | ASSIGN_GLUE | ASSIGN_MU_GLUE | REGISTER | ADVANCE | MULTIPLY | DIVIDE
            | SET_INTERACTION | TOKS_REGISTER | ASSIGN_TOKS | READ_TO_CS | SET_BOX | HYPH_DATA
            | DEF_FAMILY | SET_FONT | DEF_FONT | SET_AUX | SET_PREV_GRAF | SET_PAGE_DIMEN
            | SET_PAGE_INT | SET_BOX_DIMEN | SET_SHAPE => {
                self.prefixed_command();
                if let Some(tok) = self.after_token.take() {
                    self.cur_tok = tok;
                    self.back_input();
                    if self.cur_input().state == crate::State::TokenList {
                        self.cur_input_mut().index = INSERTED;
                    }
                }
            }
            // Typesetting and other later-milestone areas.
            CHAR_NUM | MATH_CHAR_NUM | MARK | MAKE_BOX | HMOVE | VMOVE | UN_HBOX | UN_VBOX
            | REMOVE_ITEM | HSKIP | VSKIP | MSKIP | KERN | MKERN | LEADER_SHIP | HALIGN
            | VALIGN | NO_ALIGN | VRULE | HRULE | INSERT | VADJUST | BREAK_PENALTY
            | START_PAR | ITAL_CORR | ACCENT | MATH_ACCENT | DISCRETIONARY | EQ_NO
            | LEFT_RIGHT | MATH_COMP | LIMIT_SWITCH | ABOVE | MATH_STYLE | MATH_CHOICE
            | NON_SCRIPT | VCENTER | IN_STREAM => {
                let mut s = String::new();
                self.print_cmd_chr(self.cur_cmd, self.cur_chr);
                s.clear();
                let _ = s;
                self.print_err("lrs-vm: command not implemented in this milestone");
                self.help(&["This part of TeX belongs to a later milestone."]);
                self.error();
            }
            LETTER | OTHER_CHAR | EX_SPACE => {
                // Typesetting is milestone 2; make the unimplemented hook
                // explicit rather than silently dropping text.
                self.print_err("lrs-vm: typesetting characters not implemented in this milestone");
                self.help(&["The interpreter core is complete; box building comes next."]);
                self.error();
            }
            _ => {
                self.print_err("lrs-vm: command not implemented in this milestone");
                self.help(&["This part of TeX belongs to a later milestone."]);
                self.error();
            }
        }
        false
    }

    fn its_all_over(&mut self) -> bool {
        // §1039: page and contribution lists are always empty in the
        // interpreter skeleton, and no output routine is active.
        self.mode > 0 && !self.output_active && self.dead_cycles == 0
    }

    fn handle_right_brace(&mut self) {
        match self.eqtb.cur_group {
            SIMPLE_GROUP => self.unsave(),
            BOTTOM_LEVEL => {
                self.print_err("Too many }'s");
                self.help(&[
                    "You've closed more groups than you opened.",
                    "Such booboos are generally harmless, so keep going.",
                ]);
                self.error();
            }
            SEMI_SIMPLE_GROUP => self.extra_right_brace("endgroup"),
            MATH_SHIFT_GROUP => self.extra_right_brace("$"),
            MATH_LEFT_GROUP => self.extra_right_brace("right"),
            _ => self.extra_right_brace(""),
        }
    }

    fn extra_right_brace(&mut self, what: &str) {
        self.print_err("Extra }, or forgotten ");
        if what == "$" {
            self.print_char(b'$' as i32);
        } else if !what.is_empty() {
            // `endgroup` and `right` are control words.
            self.print_esc(what);
        }
        self.help(&[
            "I've deleted a group-closing symbol because it seems to be",
            "spurious, as in `$x}$'. But perhaps the } is legitimate and",
            "you forgot something else, as in `\\hbox{$x}'. In such cases",
            "the way to recover is to insert both the forgotten and the",
            "deleted material, e.g., by typing `I$}'.",
        ]);
        self.error();
        self.align_state += 1;
    }

    fn off_save(&mut self) {
        if self.eqtb.cur_group == BOTTOM_LEVEL {
            self.print_err("Extra ");
            self.print_cmd_chr(self.cur_cmd, self.cur_chr);
            self.help(&["Things are pretty mixed up, but I think the worst is over."]);
            self.error();
        } else {
            self.back_input();
            self.print_err("Missing ");
            let tok = match self.eqtb.cur_group {
                SEMI_SIMPLE_GROUP => {
                    self.print_esc("endgroup");
                    Token::cs_token(FROZEN_END_GROUP as u32)
                }
                MATH_SHIFT_GROUP => {
                    self.print_char(b'$' as i32);
                    Token::char_token(MATH_SHIFT, b'$')
                }
                _ => {
                    self.print_char(b'}' as i32);
                    Token::char_token(RIGHT_BRACE, b'}')
                }
            };
            self.print_str(" inserted");
            let id = self.new_token_list(vec![tok]);
            self.begin_token_list(id, INSERTED);
            self.help(&[
                "I've inserted something that you may have forgotten.",
                "(See the <inserted text> above.)",
                "With luck, this will get me unwedged. But if you",
                "really didn't forget anything, try typing `2' now; then",
                "my insertion and my current dilemma will both disappear.",
            ]);
            self.error();
        }
    }

    // §1208: prefixed_command.
    pub fn prefixed_command(&mut self) {
        let mut a: i32 = 0;
        while self.cur_cmd == PREFIX {
            let chr = self.cur_chr;
            if (a / chr) % 2 == 0 {
                a += chr;
            }
            loop {
                self.get_x_token();
                if self.cur_cmd != SPACER && self.cur_cmd != RELAX {
                    break;
                }
            }
            if self.done {
                return;
            }
            if self.cur_cmd <= MAX_NON_PREFIXED_COMMAND {
                self.print_err("You can't use a prefix with `");
                self.print_cmd_chr(self.cur_cmd, self.cur_chr);
                self.print_char(b'\'' as i32);
                self.help(&["I'll pretend you didn't say \\long or \\outer or \\global."]);
                self.back_error();
                return;
            }
        }
        if self.cur_cmd != DEF && a % 4 != 0 {
            self.print_err("You can't use `");
            self.print_esc("long");
            self.print_str("' or `");
            self.print_esc("outer");
            self.print_str("' with `");
            self.print_cmd_chr(self.cur_cmd, self.cur_chr);
            self.print_char(b'\'' as i32);
            self.help(&["I'll pretend you didn't say \\long or \\outer here."]);
            self.error();
        }
        let global_defs = self.eqtb.int_par(GLOBAL_DEFS_CODE);
        if global_defs != 0 {
            if global_defs < 0 {
                if a >= 4 {
                    a -= 4;
                }
            } else if a < 4 {
                a += 4;
            }
        }
        let global = a >= 4;
        match self.cur_cmd {
            DEF => {
                if self.cur_chr % 2 == 1 && !global && global_defs >= 0 {
                    a += 4;
                }
                let expand = self.cur_chr >= 2;
                self.get_r_token();
                let p = self.cur_cs as usize;
                let list = self.scan_toks(true, expand);
                let id = self.new_token_list(list);
                let ty = CALL + (a % 4) as u16;
                if global {
                    self.geq_define(p, ty, id as i32);
                } else {
                    self.eq_define(p, ty, id as i32);
                }
            }
            LET => {
                let n = self.cur_chr;
                self.get_r_token();
                let p = self.cur_cs as usize;
                if n == 0 {
                    loop {
                        self.get_token();
                        if self.cur_cmd != SPACER {
                            break;
                        }
                    }
                    if self.cur_tok.0 == OTHER_TOKEN + b'=' as u32 {
                        self.get_token();
                        if self.cur_cmd == SPACER {
                            self.get_token();
                        }
                    }
                } else {
                    self.get_token();
                    let q = self.cur_tok;
                    self.get_token();
                    self.back_input();
                    self.cur_tok = q;
                    self.back_input();
                }
                let ty = self.cur_cmd;
                let eq = self.cur_chr;
                if global {
                    self.geq_define(p, ty, eq);
                } else {
                    self.eq_define(p, ty, eq);
                }
            }
            SHORTHAND_DEF => {
                let n = self.cur_chr;
                self.get_r_token();
                let p = self.cur_cs as usize;
                if global {
                    self.geq_define(p, RELAX, 256);
                } else {
                    self.eq_define(p, RELAX, 256);
                }
                self.scan_optional_equals();
                match n {
                    0 => {
                        self.scan_char_num();
                        let v = self.cur_val;
                        self.define(p, CHAR_GIVEN, v, global);
                    }
                    1 => {
                        self.scan_fifteen_bit_int();
                        let v = self.cur_val;
                        self.define(p, MATH_GIVEN, v, global);
                    }
                    _ => {
                        self.scan_eight_bit_int();
                        let v = self.cur_val as usize;
                        let (ty, eq) = match n {
                            2 => (ASSIGN_INT, COUNT_BASE + v),
                            3 => (ASSIGN_DIMEN, SCALED_BASE + v),
                            4 => (ASSIGN_GLUE, SKIP_BASE + v),
                            5 => (ASSIGN_MU_GLUE, MU_SKIP_BASE + v),
                            _ => (ASSIGN_TOKS, TOKS_BASE + v),
                        };
                        self.define(p, ty, eq as i32, global);
                    }
                }
            }
            DEF_CODE => {
                let p0 = self.cur_chr;
                let n = if p0 == CAT_CODE_BASE as i32 {
                    MAX_CHAR_CODE as i32
                } else if p0 == MATH_CODE_BASE as i32 {
                    0x8000
                } else if p0 == SF_CODE_BASE as i32 {
                    0x7FFF
                } else if p0 == DEL_CODE_BASE as i32 {
                    0x7FFF_FFFF
                } else {
                    255
                };
                self.scan_char_num();
                let p = p0 + self.cur_val;
                self.scan_optional_equals();
                self.scan_int();
                let mut v = self.cur_val;
                if ((v < 0) && (p < DEL_CODE_BASE as i32)) || v > n {
                    self.print_err("Invalid code (");
                    self.print_int(v);
                    if p < DEL_CODE_BASE as i32 {
                        self.print_str("), should be in the range 0..");
                    } else {
                        self.print_str("), should be at most ");
                    }
                    self.print_int(n);
                    self.help(&["I'm going to use 0 instead of that illegal code value."]);
                    self.error();
                    v = 0;
                }
                let p = p as usize;
                if p < MATH_CODE_BASE {
                    self.define(p, DATA, v, global);
                } else if p < DEL_CODE_BASE {
                    self.define(p, DATA, v, global);
                } else if global {
                    self.geq_word_define(p, v);
                } else {
                    self.eq_word_define(p, v);
                }
            }
            ASSIGN_INT => {
                let p = self.cur_chr as usize;
                self.scan_optional_equals();
                self.scan_int();
                let v = self.cur_val;
                if global {
                    self.geq_word_define(p, v);
                } else {
                    self.eq_word_define(p, v);
                }
            }
            ASSIGN_DIMEN => {
                let p = self.cur_chr as usize;
                self.scan_optional_equals();
                self.scan_normal_dimen();
                let v = self.cur_val;
                if global {
                    self.geq_word_define(p, v);
                } else {
                    self.eq_word_define(p, v);
                }
            }
            ASSIGN_GLUE | ASSIGN_MU_GLUE => {
                self.unimplemented("glue assignment");
            }
            REGISTER => {
                let ty = self.cur_chr;
                self.scan_eight_bit_int();
                let n = self.cur_val as usize;
                self.scan_optional_equals();
                match ty as u8 {
                    INT_VAL => {
                        self.scan_int();
                        let v = self.cur_val;
                        let p = COUNT_BASE + n;
                        if global {
                            self.geq_word_define(p, v);
                        } else {
                            self.eq_word_define(p, v);
                        }
                    }
                    DIMEN_VAL => {
                        self.scan_normal_dimen();
                        let v = self.cur_val;
                        let p = SCALED_BASE + n;
                        if global {
                            self.geq_word_define(p, v);
                        } else {
                            self.eq_word_define(p, v);
                        }
                    }
                    _ => self.unimplemented("glue register assignment"),
                }
            }
            ADVANCE | MULTIPLY | DIVIDE => {
                self.unimplemented("register arithmetic");
            }
            TOKS_REGISTER | ASSIGN_TOKS => {
                let q_cs = self.cur_cs;
                let p = if self.cur_cmd == TOKS_REGISTER {
                    self.scan_eight_bit_int();
                    TOKS_BASE + self.cur_val as usize
                } else {
                    self.cur_chr as usize
                };
                self.scan_optional_equals();
                loop {
                    self.get_x_token();
                    if self.cur_cmd != SPACER && self.cur_cmd != RELAX {
                        break;
                    }
                }
                let mut done = false;
                if self.cur_cmd != LEFT_BRACE {
                    if self.cur_cmd == TOKS_REGISTER {
                        self.scan_eight_bit_int();
                        self.cur_cmd = ASSIGN_TOKS;
                        self.cur_chr = (TOKS_BASE + self.cur_val as usize) as i32;
                    }
                    if self.cur_cmd == ASSIGN_TOKS {
                        let id = self.eqtb.equiv(self.cur_chr as usize);
                        if id == 0 {
                            self.define(p, UNDEFINED_CS, 0, global);
                        } else {
                            self.define(p, CALL, id, global);
                        }
                        done = true;
                    }
                }
                if !done {
                    self.back_input();
                    self.cur_cs = q_cs;
                    let list = self.scan_toks(false, false);
                    if list.is_empty() {
                        self.define(p, UNDEFINED_CS, 0, global);
                    } else {
                        let id = self.new_token_list(list);
                        self.define(p, CALL, id as i32, global);
                    }
                }
            }
            SET_INTERACTION => {
                self.print_ln();
                self.interaction = self.cur_chr as u8;
                self.selector = if self.interaction == BATCH_MODE {
                    crate::NO_PRINT
                } else {
                    TERM_ONLY
                };
                if self.log_opened {
                    self.selector += 2;
                }
            }
            READ_TO_CS | SET_BOX | HYPH_DATA | DEF_FAMILY | SET_FONT | DEF_FONT | SET_AUX
            | SET_PREV_GRAF | SET_PAGE_DIMEN | SET_PAGE_INT | SET_BOX_DIMEN | SET_SHAPE => {
                self.unimplemented("this assignment");
            }
            _ => {
                self.unimplemented("this prefixed command");
            }
        }
    }

    fn define(&mut self, p: usize, ty: u16, eq: i32, global: bool) {
        if global {
            self.geq_define(p, ty, eq);
        } else {
            self.eq_define(p, ty, eq);
        }
    }

    // §1296: \message and \errmessage.
    fn issue_message(&mut self) {
        let c = self.cur_chr;
        let list = self.scan_toks(false, true);
        let old = self.selector;
        self.selector = NEW_STRING;
        self.string_buf.clear();
        self.tally = 0;
        self.show_token_list(&list, 0, None, 1_000_000);
        self.selector = old;
        let s = String::from_utf8_lossy(&std::mem::take(&mut self.string_buf)).to_string();
        if c == 0 {
            if self.term_offset + s.len() > self.max_print_line - 2 {
                self.print_ln();
            } else if self.term_offset > 0 || self.file_offset > 0 {
                self.print_char(b' ' as i32);
            }
            self.slow_print(&s);
        } else {
            self.print_err("");
            self.slow_print(&s);
            self.help(&[
                "This error message was generated by an \\errmessage",
                "command, so I can't give any explicit help.",
                "Pretend that you're Hercule Poirot: Examine all clues,",
                "and deduce the truth by order and method.",
            ]);
            self.error();
        }
    }

    // §1296: \uppercase / \lowercase.
    fn shift_case(&mut self) {
        let b = self.cur_chr as usize;
        let list = self.scan_toks(false, false);
        let mut out = Vec::with_capacity(list.len());
        for t in list {
            if t.0 < CS_TOKEN_FLAG + SINGLE_BASE as u32 {
                let c = t.chr();
                let eq = self.eqtb.entries[b + c as usize].equiv;
                if eq != 0 {
                    out.push(Token(t.0 - c as u32 + eq as u32));
                } else {
                    out.push(t);
                }
            } else {
                out.push(t);
            }
        }
        self.back_list(out);
    }

    // §1354: do_extension.
    pub fn do_extension(&mut self, immediate: bool) {
        match self.cur_chr {
            1 => {
                // \write
                let save_cs = self.cur_cs;
                self.scan_int();
                let mut stream = self.cur_val;
                if stream < 0 {
                    stream = 17;
                } else if stream > 15 {
                    stream = 16;
                }
                self.cur_cs = save_cs;
                let list = self.scan_toks(false, false);
                if immediate {
                    self.write_out(list, stream);
                }
            }
            4 => {
                // \immediate
                self.get_x_token();
                if self.cur_cmd == EXTENSION && self.cur_chr <= 2 {
                    self.do_extension(true);
                } else {
                    self.back_input();
                }
            }
            0 | 2 => {
                self.unimplemented("\\openout/\\closeout");
            }
            3 => {
                self.unimplemented("\\special");
            }
            5 => {
                self.unimplemented("\\setlanguage");
            }
            _ => self.unimplemented("extension"),
        }
    }

    // §1354: write_out.
    fn write_out(&mut self, list: Vec<Token>, stream: i32) {
        // Build `{ <tokens> } \endwrite` and expand it.
        let mut combined = Vec::with_capacity(list.len() + 4);
        combined.push(Token::char_token(LEFT_BRACE, b'{'));
        combined.extend(list);
        combined.push(Token::char_token(RIGHT_BRACE, b'}'));
        combined.push(Token::cs_token(END_WRITE as u32));
        let id = self.new_token_list(combined);
        self.begin_token_list(id, WRITE_TEXT);
        let old_mode = self.mode;
        self.mode = 0;
        let expanded = self.scan_toks(false, true);
        self.get_token();
        if self.cur_tok.0 != CS_TOKEN_FLAG + END_WRITE as u32 {
            self.print_err("Unbalanced write command");
            self.help(&[
                "On this page there's a \\write with fewer real {'s than }'s.",
                "I can't handle that very well; good luck.",
            ]);
            self.error();
        }
        self.mode = old_mode;
        self.end_token_list();
        let old = self.selector;
        if stream == 17 && self.selector == TERM_AND_LOG {
            self.selector = LOG_ONLY;
        }
        self.print_nl("");
        let expanded_id = self.new_token_list(expanded);
        self.token_show(expanded_id);
        self.print_ln();
        self.selector = old;
    }

    // §1296: \show and friends.
    fn show_whatever(&mut self) {
        let c = self.cur_chr;
        let mut long_form = false;
        match c {
            0 => {
                self.get_token();
                self.print_nl("> ");
                if self.cur_cs != 0 {
                    self.sprint_cs(self.cur_cs);
                    self.print_char(b'=' as i32);
                }
                self.print_meaning();
            }
            2 => {
                let list = self.the_toks();
                self.print_nl("> ");
                let id = self.new_token_list(list);
                self.token_show(id);
            }
            1 => {
                self.scan_eight_bit_int();
                self.begin_diagnostic();
                self.print_nl("> \\box");
                self.print_int(self.cur_val);
                self.print_char(b'=' as i32);
                let p = self.eqtb.equiv(BOX_BASE + self.cur_val as usize);
                if p == 0 {
                    self.print_str("void");
                }
                long_form = true;
            }
            3 => {
                self.begin_diagnostic();
                self.show_activities();
                long_form = true;
            }
            4 => {
                self.begin_diagnostic();
                self.show_save_groups();
                long_form = true;
            }
            _ => {
                long_form = true;
            }
        }
        if long_form {
            self.end_diagnostic(true);
            self.print_err("OK");
            if self.selector == TERM_AND_LOG && self.eqtb.int_par(TRACING_ONLINE_CODE) <= 0 {
                self.selector = TERM_ONLY;
                self.print_str(" (see the transcript file)");
                self.selector = TERM_AND_LOG;
            }
        }
        if self.interaction < ERROR_STOP_MODE {
            self.help_ptr = 0;
            self.error_count -= 1;
        } else if self.eqtb.int_par(TRACING_ONLINE_CODE) > 0 {
            self.help(&[
                "This isn't an error message; I'm just \\showing something.",
                "Type `I\\show...' to show more (e.g., \\show\\cs,",
                "\\showthe\\count10, \\showbox255, \\showlists).",
            ]);
        } else {
            self.help(&[
                "This isn't an error message; I'm just \\showing something.",
                "Type `I\\show...' to show more (e.g., \\show\\cs,",
                "\\showthe\\count10, \\showbox255, \\showlists).",
                "And type `I\\tracingonline=1\\show...' to show boxes and",
                "lists on your terminal as well as in the transcript file.",
            ]);
        }
        self.error();
    }

    // §1335: final_cleanup.
    pub fn final_cleanup(&mut self) {
        self.eqtb.set_int_par(NEW_LINE_CHAR_CODE, -1);
        if self.job_name.is_empty() {
            self.open_log_file();
        }
        while self.input_stack.len() > 1 {
            if self.cur_input().state == crate::State::TokenList {
                self.end_token_list();
            } else {
                self.end_file_reading();
            }
        }
        while self.open_parens > 0 {
            self.print_str(" )");
            self.open_parens -= 1;
        }
        if self.eqtb.cur_level > 1 {
            self.print_nl("(");
            self.print_esc("end occurred ");
            self.print_str("inside a group at level ");
            self.print_int((self.eqtb.cur_level - 1) as i32);
            self.print_char(b')' as i32);
            if self.etex {
                self.show_save_groups();
            }
        }
        if self.history != SPOTLESS
            && (self.history == crate::cmd::WARNING_ISSUED || self.interaction < ERROR_STOP_MODE)
            && self.selector == TERM_AND_LOG
        {
            self.selector = TERM_ONLY;
            self.print_nl("(see the transcript file for additional information)");
            self.selector = TERM_AND_LOG;
        }
        self.help_ptr = 0;
    }

    // §1280: initialize all primitives.
    pub fn init_primitives(&mut self) {
        // Frozen control sequences (§226, §257).
        self.frozen(FROZEN_PROTECTION, "inaccessible", UNDEFINED_CS, 0);
        self.frozen(FROZEN_CR, "cr", CAR_RET, 0);
        self.frozen(FROZEN_END_GROUP, "endgroup", END_GROUP, 0);
        self.frozen(FROZEN_RIGHT, "right", LEFT_RIGHT, 1);
        self.frozen(FROZEN_FI, "fi", FI_OR_ELSE, 0);
        self.frozen(FROZEN_END_TEMPLATE, "endtemplate", END_TEMPLATE, 0);
        self.frozen(FROZEN_ENDV, "endtemplate", ENDV, 0);
        self.frozen(FROZEN_RELAX, "relax", RELAX, 256);
        self.frozen(END_WRITE, "endwrite", OUTER_CALL, 0);
        self.frozen(FROZEN_DONT_EXPAND, "notexpanded:", DONT_EXPAND, 0);
        self.frozen(FROZEN_NULL_FONT, "nullfont", SET_FONT, FONT_BASE as i32);

        // §232: simple primitives.
        self.primitive(" ", EX_SPACE, 0);
        self.primitive("/", ITAL_CORR, 0);
        self.primitive("accent", ACCENT, 0);
        self.primitive("advance", ADVANCE, 0);
        self.primitive("afterassignment", AFTER_ASSIGNMENT, 0);
        self.primitive("aftergroup", AFTER_GROUP, 0);
        self.primitive("begingroup", BEGIN_GROUP, 0);
        self.primitive("char", CHAR_NUM, 0);
        self.primitive("csname", CS_NAME, 0);
        self.primitive("delimiter", DELIM_NUM, 0);
        self.primitive("divide", DIVIDE, 0);
        self.primitive("endcsname", END_CS_NAME, 0);
        self.primitive("endgroup", END_GROUP, 0);
        self.primitive("expandafter", EXPAND_AFTER, 0);
        self.primitive("font", DEF_FONT, 0);
        self.primitive("fontdimen", ASSIGN_FONT_DIMEN, 0);
        self.primitive("halign", HALIGN, 0);
        self.primitive("hrule", HRULE, 0);
        self.primitive("ignorespaces", IGNORE_SPACES, 0);
        self.primitive("insert", INSERT, 0);
        self.primitive("mark", MARK, 0);
        self.primitive("mathaccent", MATH_ACCENT, 0);
        self.primitive("mathchar", MATH_CHAR_NUM, 0);
        self.primitive("mathchoice", MATH_CHOICE, 0);
        self.primitive("multiply", MULTIPLY, 0);
        self.primitive("noalign", NO_ALIGN, 0);
        self.primitive("noboundary", NO_BOUNDARY, 0);
        self.primitive("noexpand", NO_EXPAND, 0);
        self.primitive("nonscript", NON_SCRIPT, 0);
        self.primitive("omit", OMIT, 0);
        self.primitive("parshape", SET_SHAPE, 0);
        self.primitive("penalty", BREAK_PENALTY, 0);
        self.primitive("prevgraf", SET_PREV_GRAF, 0);
        self.primitive("radical", RADICAL, 0);
        self.primitive("read", READ_TO_CS, 0);
        self.primitive("relax", RELAX, 256);
        self.primitive("setbox", SET_BOX, 0);
        self.primitive("the", THE, 0);
        self.primitive("toks", TOKS_REGISTER, 0);
        self.primitive("vadjust", VADJUST, 0);
        self.primitive("valign", VALIGN, 0);
        self.primitive("vcenter", VCENTER, 0);
        self.primitive("vrule", VRULE, 0);

        // §232: align/box/etc.
        self.primitive("moveleft", HMOVE, 1);
        self.primitive("moveright", HMOVE, 0);
        self.primitive("raise", VMOVE, 1);
        self.primitive("lower", VMOVE, 0);
        self.primitive("box", MAKE_BOX, 0);
        self.primitive("copy", MAKE_BOX, 1);
        self.primitive("lastbox", MAKE_BOX, 2);
        self.primitive("vsplit", MAKE_BOX, 3);
        self.primitive("vtop", MAKE_BOX, 4);
        self.primitive("vbox", MAKE_BOX, 6);
        self.primitive("hbox", MAKE_BOX, 7);
        self.primitive("shipout", LEADER_SHIP, 0);
        self.primitive("leaders", LEADER_SHIP, 1);
        self.primitive("cleaders", LEADER_SHIP, 2);
        self.primitive("xleaders", LEADER_SHIP, 3);
        self.primitive("hskip", HSKIP, 4);
        self.primitive("hfil", HSKIP, 0);
        self.primitive("hfill", HSKIP, 1);
        self.primitive("hss", HSKIP, 2);
        self.primitive("hfilneg", HSKIP, 3);
        self.primitive("vskip", VSKIP, 4);
        self.primitive("vfil", VSKIP, 0);
        self.primitive("vfill", VSKIP, 1);
        self.primitive("vss", VSKIP, 2);
        self.primitive("vfilneg", VSKIP, 3);
        self.primitive("mskip", MSKIP, 5);
        self.primitive("kern", KERN, 0);
        self.primitive("mkern", MKERN, 0);
        self.primitive("unhbox", UN_HBOX, 0);
        self.primitive("unhcopy", UN_HBOX, 1);
        self.primitive("unvbox", UN_VBOX, 0);
        self.primitive("unvcopy", UN_VBOX, 1);
        self.primitive("unskip", REMOVE_ITEM, 0);
        self.primitive("unkern", REMOVE_ITEM, 1);
        self.primitive("unpenalty", REMOVE_ITEM, 3);
        self.primitive("indent", START_PAR, 0);
        self.primitive("noindent", START_PAR, 1);
        self.primitive("discretionary", DISCRETIONARY, 1);
        self.primitive("-", DISCRETIONARY, 0);
        self.primitive("eqno", EQ_NO, 0);
        self.primitive("leqno", EQ_NO, 1);
        self.primitive("left", LEFT_RIGHT, 0);
        self.primitive("right", LEFT_RIGHT, 1);
        self.primitive("mathord", MATH_COMP, 0);
        self.primitive("mathop", MATH_COMP, 1);
        self.primitive("mathbin", MATH_COMP, 2);
        self.primitive("mathrel", MATH_COMP, 3);
        self.primitive("mathopen", MATH_COMP, 4);
        self.primitive("mathclose", MATH_COMP, 5);
        self.primitive("mathpunct", MATH_COMP, 6);
        self.primitive("mathinner", MATH_COMP, 7);
        self.primitive("displaylimits", LIMIT_SWITCH, 0);
        self.primitive("limits", LIMIT_SWITCH, 1);
        self.primitive("nolimits", LIMIT_SWITCH, 2);
        self.primitive("above", ABOVE, 0);
        self.primitive("over", ABOVE, 1);
        self.primitive("atop", ABOVE, 2);
        self.primitive("displaystyle", MATH_STYLE, 0);
        self.primitive("textstyle", MATH_STYLE, 1);
        self.primitive("scriptstyle", MATH_STYLE, 2);
        self.primitive("scriptscriptstyle", MATH_STYLE, 3);
        self.primitive("vcenter", VCENTER, 0);

        // §232: messages and extensions.
        self.primitive("message", MESSAGE, 0);
        self.primitive("errmessage", MESSAGE, 1);
        self.primitive("openout", EXTENSION, 0);
        self.primitive("write", EXTENSION, 1);
        self.primitive("closeout", EXTENSION, 2);
        self.primitive("special", EXTENSION, 3);
        self.primitive("immediate", EXTENSION, 4);
        self.primitive("setlanguage", EXTENSION, 5);
        self.primitive("openin", IN_STREAM, 1);
        self.primitive("closein", IN_STREAM, 0);

        // §232: definitions and interactions.
        self.primitive("long", PREFIX, 1);
        self.primitive("outer", PREFIX, 2);
        self.primitive("global", PREFIX, 4);
        self.primitive("def", DEF, 0);
        self.primitive("gdef", DEF, 1);
        self.primitive("edef", DEF, 2);
        self.primitive("xdef", DEF, 3);
        self.primitive("let", LET, 0);
        self.primitive("futurelet", LET, 1);
        self.primitive("chardef", SHORTHAND_DEF, 0);
        self.primitive("mathchardef", SHORTHAND_DEF, 1);
        self.primitive("countdef", SHORTHAND_DEF, 2);
        self.primitive("dimendef", SHORTHAND_DEF, 3);
        self.primitive("skipdef", SHORTHAND_DEF, 4);
        self.primitive("muskipdef", SHORTHAND_DEF, 5);
        self.primitive("toksdef", SHORTHAND_DEF, 6);
        self.primitive("catcode", DEF_CODE, CAT_CODE_BASE as i32);
        self.primitive("mathcode", DEF_CODE, MATH_CODE_BASE as i32);
        self.primitive("lccode", DEF_CODE, LC_CODE_BASE as i32);
        self.primitive("uccode", DEF_CODE, UC_CODE_BASE as i32);
        self.primitive("sfcode", DEF_CODE, SF_CODE_BASE as i32);
        self.primitive("delcode", DEF_CODE, DEL_CODE_BASE as i32);
        self.primitive("textfont", DEF_FAMILY, MATH_FONT_BASE as i32);
        self.primitive("scriptfont", DEF_FAMILY, (MATH_FONT_BASE + 16) as i32);
        self.primitive("scriptscriptfont", DEF_FAMILY, (MATH_FONT_BASE + 32) as i32);
        self.primitive("count", REGISTER, INT_VAL as i32);
        self.primitive("dimen", REGISTER, DIMEN_VAL as i32);
        self.primitive("skip", REGISTER, GLUE_VAL as i32);
        self.primitive("muskip", REGISTER, MU_VAL as i32);
        self.primitive("batchmode", SET_INTERACTION, BATCH_MODE as i32);
        self.primitive("nonstopmode", SET_INTERACTION, crate::NONSTOP_MODE as i32);
        self.primitive("scrollmode", SET_INTERACTION, crate::SCROLL_MODE as i32);
        self.primitive("errorstopmode", SET_INTERACTION, ERROR_STOP_MODE as i32);
        self.primitive("end", STOP, 0);
        self.primitive("dump", STOP, 1);

        // §232: return/expand/convert.
        self.primitive("input", INPUT, 0);
        self.primitive("endinput", INPUT, 1);
        self.primitive("number", CONVERT, 0);
        self.primitive("romannumeral", CONVERT, 1);
        self.primitive("string", CONVERT, 2);
        self.primitive("meaning", CONVERT, 3);
        self.primitive("fontname", CONVERT, 4);
        self.primitive("jobname", CONVERT, 5);
        self.primitive("lowercase", CASE_SHIFT, LC_CODE_BASE as i32);
        self.primitive("uppercase", CASE_SHIFT, UC_CODE_BASE as i32);
        self.primitive("show", XRAY, 0);
        self.primitive("showbox", XRAY, 1);
        self.primitive("showthe", XRAY, 2);
        self.primitive("showlists", XRAY, 3);
        self.primitive("showgroups", XRAY, 4);
        self.primitive("showtokens", XRAY, 5);

        // §232: integer parameters.
        let int_names = [
            "pretolerance",
            "tolerance",
            "linepenalty",
            "hyphenpenalty",
            "exhyphenpenalty",
            "clubpenalty",
            "widowpenalty",
            "displaywidowpenalty",
            "brokenpenalty",
            "binoppenalty",
            "relpenalty",
            "predisplaypenalty",
            "postdisplaypenalty",
            "interlinepenalty",
            "doublehyphendemerits",
            "finalhyphendemerits",
            "adjdemerits",
            "mag",
            "delimiterfactor",
            "looseness",
            "time",
            "day",
            "month",
            "year",
            "showboxbreadth",
            "showboxdepth",
            "hbadness",
            "vbadness",
            "pausing",
            "tracingonline",
            "tracingmacros",
            "tracingstats",
            "tracingparagraphs",
            "tracingpages",
            "tracingoutput",
            "tracinglostchars",
            "tracingcommands",
            "tracingrestores",
            "uchyph",
            "outputpenalty",
            "maxdeadcycles",
            "hangafter",
            "floatingpenalty",
            "globaldefs",
            "fam",
            "escapechar",
            "defaulthyphenchar",
            "defaultskewchar",
            "endlinechar",
            "newlinechar",
            "language",
            "lefthyphenmin",
            "righthyphenmin",
            "holdinginserts",
            "errorcontextlines",
            "tracinggroups",
            "tracingifs",
            "tracingnesting",
            "tracingassigns",
        ];
        for (i, name) in int_names.iter().enumerate() {
            self.primitive(name, ASSIGN_INT, (INT_BASE + i) as i32);
        }
        let dimen_names = [
            "parindent",
            "mathsurround",
            "lineskiplimit",
            "hsize",
            "vsize",
            "maxdepth",
            "splitmaxdepth",
            "boxmaxdepth",
            "hfuzz",
            "vfuzz",
            "delimitershortfall",
            "nulldelimiterspace",
            "scriptspace",
            "predisplaysize",
            "displaywidth",
            "displayindent",
            "overfullrule",
            "hangindent",
            "hoffset",
            "voffset",
            "emergencystretch",
        ];
        for (i, name) in dimen_names.iter().enumerate() {
            self.primitive(name, ASSIGN_DIMEN, (DIMEN_BASE + i) as i32);
        }
        let glue_names = [
            "lineskip",
            "baselineskip",
            "parskip",
            "abovedisplayskip",
            "belowdisplayskip",
            "abovedisplayshortskip",
            "belowdisplayshortskip",
            "leftskip",
            "rightskip",
            "topskip",
            "splittopskip",
            "tabskip",
            "spaceskip",
            "xspaceskip",
            "parfillskip",
            "thinmuskip",
            "medmuskip",
            "thickmuskip",
        ];
        for (i, name) in glue_names.iter().enumerate() {
            let ty = if i >= 15 {
                ASSIGN_MU_GLUE
            } else {
                ASSIGN_GLUE
            };
            self.primitive(name, ty, (GLUE_BASE + i) as i32);
        }
        // §224: token-list parameters.
        self.primitive("output", ASSIGN_TOKS, OUTPUT_ROUTINE_LOC as i32);
        self.primitive("everypar", ASSIGN_TOKS, EVERY_PAR_LOC as i32);
        self.primitive("everymath", ASSIGN_TOKS, EVERY_MATH_LOC as i32);
        self.primitive("everydisplay", ASSIGN_TOKS, EVERY_DISPLAY_LOC as i32);
        self.primitive("everyhbox", ASSIGN_TOKS, EVERY_HBOX_LOC as i32);
        self.primitive("everyvbox", ASSIGN_TOKS, EVERY_VBOX_LOC as i32);
        self.primitive("everyjob", ASSIGN_TOKS, EVERY_JOB_LOC as i32);
        self.primitive("everycr", ASSIGN_TOKS, EVERY_CR_LOC as i32);
        self.primitive("errhelp", ASSIGN_TOKS, ERR_HELP_LOC as i32);
        self.primitive("par", PAR_END, 256);
        self.par_loc = self.id_lookup("par");
    }

    fn frozen(&mut self, index: usize, name: &str, ty: u16, eq: i32) {
        if index < self.texts.len() {
            self.texts[index] = Some(name.to_string());
        }
        self.eqtb.entries[index] = EqEntry {
            level: 1,
            ty,
            equiv: eq,
        };
    }

}
