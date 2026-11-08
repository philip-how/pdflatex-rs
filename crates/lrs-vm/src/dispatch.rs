//! Central dispatchers (`tex.web` §1029-1054).
//!
//! The owner modules provide the handlers; this file only routes by command
//! code so the hot loop stays small.

use crate::cmd::*;
use crate::eqtb::*;
use crate::ids::*;
use crate::nodes::BoxContext;
use crate::registry::Registry;
use crate::token::*;
use crate::{INSERTED, TERM_AND_LOG, TERM_ONLY, Vm};

impl Vm {
    // §1029: main_control.
    pub fn main_control(&mut self) {
        loop {
            self.get_x_token();
            if self.done {
                return;
            }
            // tex.web §1030: `if tracing_commands>0 then show_cur_cmd_chr`.
            if self.eqtb.int_par(TRACING_COMMANDS_CODE) > 0 {
                self.show_cur_cmd_chr();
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
            SPACER => {
                if self.mode == -HMODE {
                    let spec = self.interword_space();
                    let n = self.nodes.alloc(crate::nodes::Node::Glue {
                        spec,
                        subtype: crate::nodes::NORMAL,
                        leader: None,
                    });
                    self.tail_append(n);
                }
            }
            PAR_END => {}
            MATH_SHIFT => self.math_shift(),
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
                if self.cur_chr == 1 {
                    // pdftex.web §28: the internalised `\pdfprimitive`
                    // marker substitutes the next primitive and re-dispatches.
                    self.resolve_primitive_token();
                    return self.dispatch();
                }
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
            EXTENSION => {
                // pdfTeX owns the high extension codes; track D owns
                // openout/write/closeout/immediate.
                let code = self.cur_chr;
                if !self.do_pdf_extension(code) {
                    self.do_extension(false);
                }
            }
            MESSAGE => self.issue_message(),
            IN_STREAM => self.open_or_close_in(),
            XRAY => self.show_whatever(),
            CASE_SHIFT => self.shift_case(),
            PREFIX | DEF | LET | SHORTHAND_DEF | DEF_CODE | ASSIGN_INT | ASSIGN_DIMEN
            | ASSIGN_GLUE | ASSIGN_MU_GLUE | ASSIGN_FONT_DIMEN | ASSIGN_FONT_INT | REGISTER
            | ADVANCE | MULTIPLY | DIVIDE | SET_INTERACTION | TOKS_REGISTER | ASSIGN_TOKS
            | READ_TO_CS | SET_BOX | HYPH_DATA | DEF_FAMILY | SET_FONT | DEF_FONT | SET_AUX
            | SET_PREV_GRAF | SET_PAGE_DIMEN | SET_PAGE_INT | SET_BOX_DIMEN | SET_SHAPE => {
                self.prefixed_command();
                if let Some(tok) = self.after_token.take() {
                    self.cur_tok = tok;
                    self.back_input();
                    if self.cur_input().state == crate::LexState::TokenList {
                        self.cur_input_mut().index = INSERTED;
                    }
                }
            }
            MAKE_BOX => self.begin_box(BoxContext::Append),
            KERN => {
                self.scan_normal_dimen();
                let width = self.cur_val.int();
                let n = self.nodes.alloc(crate::nodes::Node::Kern {
                    width,
                    subtype: crate::nodes::EXPLICIT,
                });
                self.tail_append(n);
            }
            MKERN => {
                if self.mode.abs() != MMODE {
                    self.off_save_math();
                } else {
                    self.scan_dimen(true, false, false);
                    let width = self.cur_val.int();
                    let n = self.nodes.alloc(crate::nodes::Node::Kern {
                        width,
                        subtype: crate::nodes::MU_GLUE,
                    });
                    self.tail_append(n);
                }
            }
            MSKIP => {
                if self.mode.abs() != MMODE {
                    self.off_save_math();
                } else {
                    let spec = self.scan_glue(crate::scan::ValueLevel::MuGlue);
                    let n = self.nodes.alloc(crate::nodes::Node::Glue {
                        spec,
                        subtype: crate::nodes::MU_GLUE,
                        leader: None,
                    });
                    self.tail_append(n);
                }
            }
            HSKIP | VSKIP => self.append_glue(),
            BREAK_PENALTY => {
                self.scan_int();
                let penalty = self.cur_val.int();
                let n = self.nodes.alloc(crate::nodes::Node::Penalty { penalty });
                self.tail_append(n);
            }
            VRULE | HRULE => self.append_rule(),
            HMOVE => self.move_box(false),
            VMOVE => self.move_box(true),
            UN_HBOX | UN_VBOX => self.unpackage(),
            EX_SPACE => {
                let spec = self.interword_space();
                let n = self.nodes.alloc(crate::nodes::Node::Glue {
                    spec,
                    subtype: crate::nodes::NORMAL,
                    leader: None,
                });
                self.tail_append(n);
                self.cur_list.space_factor = 1000;
            }
            LETTER | OTHER_CHAR | CHAR_GIVEN => {
                if self.mode.abs() == MMODE {
                    self.math_character();
                } else if self.mode == -HMODE {
                    let font = self.eqtb.cur_font();
                    let character = self.cur_chr as u8;
                    if self.font(font).char_exists(character) {
                        let n = self
                            .nodes
                            .alloc(crate::nodes::Node::Char { font, character });
                        self.tail_append(n);
                    } else {
                        self.char_warning(font, character);
                    }
                } else {
                    self.print_err(
                        "lrs-vm: typesetting characters not implemented in this milestone",
                    );
                    self.help(&["The interpreter core is complete; box building comes next."]);
                    self.error();
                }
            }
            CHAR_NUM => {
                if self.mode.abs() == MMODE {
                    self.math_char_num();
                } else {
                    self.unimplemented_command();
                }
            }
            MATH_CHAR_NUM => {
                if self.mode.abs() == MMODE {
                    self.math_char_given();
                } else {
                    self.unimplemented_command();
                }
            }
            MATH_GIVEN => {
                if self.mode.abs() == MMODE {
                    self.math_char_token();
                } else {
                    self.unimplemented_command();
                }
            }
            DELIM_NUM => {
                if self.mode.abs() == MMODE {
                    self.math_delimiter_code();
                } else {
                    self.unimplemented_command();
                }
            }
            MATH_COMP => {
                if self.mode.abs() == MMODE {
                    self.math_comp();
                } else {
                    self.off_save_math();
                }
            }
            LIMIT_SWITCH => self.math_limit_switch(),
            MATH_STYLE => self.math_style(),
            MATH_CHOICE => self.append_choices(),
            NON_SCRIPT => self.non_script(),
            SUB_MARK | SUP_MARK => self.sub_sup(),
            // Typesetting and other later-milestone areas.
            MARK | REMOVE_ITEM | LEADER_SHIP | HALIGN | VALIGN | NO_ALIGN | INSERT | VADJUST
            | START_PAR | ITAL_CORR | ACCENT | MATH_ACCENT | DISCRETIONARY | EQ_NO | LEFT_RIGHT
            | ABOVE | VCENTER => {
                self.unimplemented_command();
            }
            _ => {
                self.unimplemented_command();
            }
        }
        false
    }

    fn unimplemented_command(&mut self) {
        self.print_err("lrs-vm: command not implemented in this milestone");
        self.help(&["This part of TeX belongs to a later milestone."]);
        self.error();
    }

    fn its_all_over(&mut self) -> bool {
        // §1039: page and contribution lists are always empty in the
        // interpreter skeleton, and no output routine is active.
        self.mode > 0 && !self.output_active && self.dead_cycles == 0
    }

    fn handle_right_brace(&mut self) {
        match self.eqtb.cur_group {
            HBOX_GROUP => self.package(false),
            ADJUSTED_HBOX_GROUP => {
                // §1057: `adjust_tail:=adjust_head; package(0)`.
                self.adjust_active = true;
                self.package(false);
            }
            VBOX_GROUP => self.package(false),
            VTOP_GROUP => self.package(true),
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
            MATH_GROUP => self.finish_math_group(),
            MATH_CHOICE_GROUP => self.build_choices(),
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
                    Token::cs(CsId(FROZEN_END_GROUP as u32))
                }
                MATH_SHIFT_GROUP => {
                    self.print_char(b'$' as i32);
                    Token::math_shift()
                }
                _ => {
                    self.print_char(b'}' as i32);
                    Token::right_brace()
                }
            };
            self.print_str(" inserted");
            let list = TokenList::new(vec![tok]);
            self.begin_token_list(list, INSERTED);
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

    // §1335: final_cleanup.
    pub fn final_cleanup(&mut self) {
        let c = self.cur_chr;
        if c != 1 {
            self.eqtb.set_int_par(NEW_LINE_CHAR_CODE, -1);
        }
        if self.job_name.is_empty() {
            self.open_log_file();
        }
        while self.input_stack.len() > 1 {
            if self.cur_input().state == crate::LexState::TokenList {
                self.end_token_list();
            } else {
                self.end_file_reading();
            }
        }
        while self.open_parens > 0 {
            self.print_str(" )");
            self.open_parens -= 1;
        }
        if self.eqtb.cur_level > Level::ONE {
            self.print_nl("(");
            self.print_esc("end occurred ");
            self.print_str("inside a group at level ");
            self.print_int(self.eqtb.cur_level.get() as i32 - 1);
            self.print_char(b')' as i32);
            if self.etex {
                self.show_save_groups();
            }
        }
        // §1335: report every conditional still open at \end.
        self.final_cleanup_conditionals();
        if self.history != SPOTLESS
            && (self.history == crate::cmd::WARNING_ISSUED || self.interaction < ERROR_STOP_MODE)
            && self.selector == TERM_AND_LOG
        {
            self.selector = TERM_ONLY;
            self.print_nl("(see the transcript file for additional information)");
            self.selector = TERM_AND_LOG;
        }
        self.help_ptr = 0;
        if c == 1 {
            if self.ini {
                self.store_fmt_file();
            } else {
                self.print_nl("(\\dump is performed only by INITEX)");
            }
        }
    }

    // §1280: initialize all primitives.  Each owner module registers what it
    // implements; nothing here is a stub.
    pub fn init_primitives(&mut self) {
        let mut r = Registry::new(&mut self.state.eqtb, &mut self.handlers);
        crate::input::register(&mut r);
        crate::expand::register(&mut r);
        crate::cond::register(&mut r);
        crate::expr::register(&mut r);
        crate::pdfext::register(&mut r);
        crate::scan::register(&mut r);
        crate::assign::register(&mut r);
        crate::io::register(&mut r);
        crate::fonts::register(&mut r);
        crate::hyph::register(&mut r);
        crate::nodes::register(&mut r);
        crate::mathmode::register(&mut r);
        crate::tracing::register(&mut r);
        drop(r);
        self.par_loc = self.eqtb.id_lookup(b"par");
    }
}
