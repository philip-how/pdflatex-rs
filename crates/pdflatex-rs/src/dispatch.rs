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
        // tex.web §1029: `if every_job<>null then
        // begin_token_list(every_job,every_job_text);`.  A format may leave
        // macros in a temporary state and restore them here; latex.ltx uses
        // exactly that contract for the UTF-8 active-character hooks.
        let every_job = self.eqtb.toks_par(EVERY_JOB_LOC);
        if !every_job.is_empty() {
            self.begin_token_list(every_job, EVERY_JOB_TEXT);
        }
        self.main_control_loop();
    }

    /// Continue an already-started job from a validated checkpoint.  The
    /// `\everyjob` token list was inserted by the original `main_control`
    /// call and may already be half-consumed; injecting it again would replay
    /// tokens.  Only the crate-private checkpoint resume path calls this.
    pub(crate) fn main_control_resume(&mut self) {
        self.main_control_loop();
    }

    /// Run the main control loop until `reached` accepts the state at a
    /// top-of-loop boundary after fetch/reswitch and before dispatch.  Returns
    /// true when paused with the fetched token still pending; false when the
    /// job ended.  The ordinary driver never calls this path.
    pub(crate) fn main_control_until(&mut self, reached: impl FnMut(&Vm) -> bool) -> bool {
        // Insert `\everyjob` exactly once, matching `main_control`; the
        // captured input stack retains any unconsumed everyjob tokens, so a
        // snapshot continuation must never insert them again.
        let every_job = self.eqtb.toks_par(EVERY_JOB_LOC);
        if !every_job.is_empty() {
            self.begin_token_list(every_job, EVERY_JOB_TEXT);
        }
        self.main_control_until_body(reached)
    }

    /// Continue from the exact pause boundary: dispatch the token already
    /// fetched by `main_control_until` once, then fall back to the ordinary
    /// loop.  No fetch or `\everyjob` replay happens for the pending token.
    pub(crate) fn main_control_continue(&mut self) {
        if self.dispatch_pending_token() {
            return;
        }
        self.main_control_loop();
    }

    /// Continue from the exact pause boundary toward the next safe
    /// top-of-loop state accepted by `reached`.  The pending token is fetched
    /// state, not input: dispatch it exactly once, then use the same
    /// pause-capable body as [`Vm::main_control_until`] without inserting
    /// `\everyjob` again.  Returns true when paused with the newly fetched
    /// token pending; false when the job ended.
    pub(crate) fn main_control_continue_until(
        &mut self,
        reached: impl FnMut(&Vm) -> bool,
    ) -> bool {
        if self.dispatch_pending_token() {
            return false;
        }
        self.main_control_until_body(reached)
    }

    /// Dispatch the token already fetched at a pause boundary.  Returns true
    /// when the job has no further main-control work.  Shared by the ordinary
    /// continuation and the progressive continuation so tracing, reswitch and
    /// pending-token handling cannot drift apart.
    fn dispatch_pending_token(&mut self) -> bool {
        if self.eqtb.int_par(TRACING_COMMANDS_CODE) > 0 {
            self.show_cur_cmd_chr();
        }
        self.dispatch() || self.done
    }

    /// Pause-capable loop body: fetch, optionally pause before tracing and
    /// dispatch, then dispatch.  Only the private session snapshot paths call
    /// this; the ordinary loop remains branch- and callback-free per token.
    fn main_control_until_body(&mut self, mut reached: impl FnMut(&Vm) -> bool) -> bool {
        loop {
            if self.reswitch {
                self.reswitch = false;
            } else {
                self.get_x_token();
                if self.done {
                    return false;
                }
            }
            if reached(self) {
                return true;
            }
            if self.eqtb.int_par(TRACING_COMMANDS_CODE) > 0 {
                self.show_cur_cmd_chr();
            }
            if self.dispatch() {
                return false;
            }
            if self.done {
                return false;
            }
        }
    }

    fn main_control_loop(&mut self) {
        loop {
            // Test-only hook: selects a generic validated boundary for the
            // experimental checkpoint profile.  Compiled out of production
            // builds; the profile checks below are the validity condition.
            #[cfg(test)]
            crate::checkpoint::test_hook::step(self);
            if self.reswitch {
                self.reswitch = false;
            } else {
                self.get_x_token();
                if self.done {
                    return;
                }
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
            STOP => match self.mode.abs() {
                HMODE => self.head_for_vmode(),
                // tex.web §1055: `mmode+stop` first closes the formula with
                // the inserted missing `$`.
                MMODE => self.off_save_math(),
                VMODE => {
                    if self.its_all_over() {
                        return true;
                    }
                }
                _ => {}
            },
            // tex.web §1030: the case is `hmode+spacer`, which includes
            // restricted horizontal mode (`abs(mode)`); math and vertical
            // mode ignore spaces.
            SPACER => {
                if self.mode.abs() == HMODE {
                    self.handle_spacer();
                }
            }
            PAR_END => match self.mode.abs() {
                HMODE => {
                    if self.align_state < 0 {
                        self.off_save();
                    }
                    self.end_graf();
                    if self.mode == VMODE {
                        self.build_page();
                    }
                }
                VMODE => {
                    self.normal_paragraph();
                    if self.mode > 0 {
                        self.build_page();
                    }
                }
                // tex.web §1055: `mmode+par_end` inserts the missing `$`
                // before ending the paragraph.
                MMODE => self.off_save_math(),
                _ => self.illegal_case(),
            },
            MATH_SHIFT => {
                if self.mode.abs() == VMODE {
                    self.start_paragraph_from_token();
                } else {
                    self.math_shift();
                }
            }
            LEFT_BRACE => {
                // tex.web §1120: `mmode+left_brace` starts an Ord wrapper
                // whose nucleus is a braced subformula; elsewhere a left
                // brace opens a simple group.
                if self.mode.abs() == MMODE {
                    self.math_left_brace();
                } else {
                    self.new_save_level(SIMPLE_GROUP);
                }
            }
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
                self.run_prefixed_command();
            }
            MAKE_BOX => self.begin_box(BoxContext::Append),
            KERN => {
                // tex.web §1054: `any_mode(kern)`.
                self.scan_normal_dimen();
                let width = self.cur_val.int();
                let n = self.nodes.alloc(crate::nodes::Node::Kern {
                    width,
                    subtype: crate::nodes::EXPLICIT,
                });
                self.tail_append(n);
            }
            MKERN => {
                // tex.web §1054: `mmode+mkern` is math-only; the missing-$
                // recovery reinserts the token after the inserted shift.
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
            HSKIP => {
                // tex.web §1054: `vmode+hskip` starts a paragraph; horizontal
                // and math lists append the glue directly.
                if self.mode.abs() == VMODE {
                    self.start_paragraph_from_token();
                } else {
                    self.append_glue();
                }
            }
            VSKIP => match self.mode.abs() {
                VMODE => {
                    self.append_glue();
                }
                HMODE => self.head_for_vmode(),
                MMODE => self.off_save_math(),
                _ => self.illegal_case(),
            },
            BREAK_PENALTY => {
                self.scan_int();
                let penalty = self.cur_val.int();
                let n = self.nodes.alloc(crate::nodes::Node::Penalty { penalty });
                self.tail_append(n);
                // tex.web §1057: `if mode=vmode then build_page`.
                if self.mode == VMODE {
                    self.build_page();
                }
            }
            VRULE => {
                // tex.web §1074: `vmode+vrule` backs up and starts a
                // paragraph; `hmode+vrule,mmode+vrule` append the rule
                // directly.  A rule is legal in a math list.
                if self.mode.abs() == VMODE {
                    self.start_paragraph_from_token();
                } else {
                    self.append_rule();
                }
            }
            HRULE => match self.mode.abs() {
                VMODE => self.append_rule(),
                HMODE => self.head_for_vmode(),
                // tex.web §1055: `mmode+hrule` is in the math-only
                // wrong-mode list and recovers with an inserted `$`.
                MMODE => self.off_save_math(),
                _ => self.illegal_case(),
            },
            HMOVE => self.move_box(false),
            VMOVE => self.move_box(true),
            UN_HBOX => match self.mode.abs() {
                VMODE => self.start_paragraph_from_token(),
                HMODE | MMODE => self.unpackage(),
                _ => self.illegal_case(),
            },
            UN_VBOX => match self.mode.abs() {
                VMODE => self.unpackage(),
                HMODE => self.head_for_vmode(),
                MMODE => self.off_save_math(),
                _ => self.illegal_case(),
            },
            LETTER | OTHER_CHAR | CHAR_GIVEN => match self.mode.abs() {
                HMODE => self.main_loop(),
                VMODE => self.start_paragraph_from_token(),
                MMODE => self.math_character(),
                _ => self.illegal_case(),
            },
            CHAR_NUM => match self.mode.abs() {
                HMODE => self.main_loop_char_num(),
                VMODE => self.start_paragraph_from_token(),
                MMODE => self.math_char_num(),
                _ => self.illegal_case(),
            },
            EX_SPACE => match self.mode.abs() {
                HMODE | MMODE => self.append_normal_space(),
                VMODE => self.start_paragraph_from_token(),
                _ => self.illegal_case(),
            },
            NO_BOUNDARY => match self.mode.abs() {
                VMODE => self.start_paragraph_from_token(),
                // tex.web §1054: `mmode+no_boundary` does nothing.
                MMODE => {}
                _ => {
                    self.get_x_token();
                    if matches!(self.cur_cmd, LETTER | OTHER_CHAR | CHAR_GIVEN | CHAR_NUM) {
                        self.cancel_boundary = true;
                    }
                    self.reswitch = true;
                }
            },
            START_PAR => match self.mode.abs() {
                VMODE => self.new_graf(self.cur_chr > 0),
                HMODE | MMODE => self.indent_in_hmode(),
                _ => self.illegal_case(),
            },
            DISCRETIONARY => match self.mode.abs() {
                VMODE => self.start_paragraph_from_token(),
                HMODE | MMODE => self.append_discretionary(),
                _ => self.illegal_case(),
            },
            ITAL_CORR => match self.mode.abs() {
                HMODE => self.append_italic_correction(),
                MMODE => {
                    let n = self.nodes.alloc(crate::nodes::Node::Kern {
                        width: 0,
                        subtype: crate::nodes::NORMAL,
                    });
                    self.tail_append(n);
                }
                _ => self.illegal_case(),
            },
            MATH_CHAR_NUM => {
                if self.mode.abs() == MMODE {
                    self.math_char_given();
                } else {
                    self.off_save_math();
                }
            }
            MATH_GIVEN => {
                if self.mode.abs() == MMODE {
                    self.math_char_token();
                } else {
                    self.off_save_math();
                }
            }
            DELIM_NUM => {
                if self.mode.abs() == MMODE {
                    self.math_delimiter_code();
                } else {
                    self.off_save_math();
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
            MATH_ACCENT => {
                if self.mode.abs() == MMODE {
                    self.math_ac();
                } else {
                    self.off_save_math();
                }
            }
            RADICAL => {
                if self.mode.abs() == MMODE {
                    self.math_radical();
                } else {
                    self.off_save_math();
                }
            }
            ABOVE => {
                if self.mode.abs() == MMODE {
                    self.math_fraction();
                } else {
                    self.off_save_math();
                }
            }
            LEFT_RIGHT => {
                if self.mode.abs() == MMODE {
                    self.math_left_right();
                } else {
                    self.off_save_math();
                }
            }
            VCENTER => {
                if self.mode.abs() == MMODE {
                    self.vcenter();
                } else {
                    self.off_save_math();
                }
            }
            EQ_NO => match self.mode.abs() {
                MMODE => self.eq_no(),
                // tex.web §1173: `non_math(eq_no)` is in the forbidden list,
                // so `\eqno` in hmode/vmode is an illegal case, not a
                // missing-`$` insertion.
                HMODE | VMODE => self.report_illegal_case(),
                _ => self.illegal_case(),
            },
            HALIGN => match self.mode.abs() {
                VMODE => self.init_align(),
                HMODE => self.head_for_vmode(),
                MMODE => {
                    // §768: `mmode+halign` requires a privileged mode and
                    // the math-shift group.  Inline math (negative mmode) is
                    // TeX's illegal case, not the missing-$ recovery.
                    if self.mode > 0 && self.eqtb.cur_group == MATH_SHIFT_GROUP {
                        self.init_align();
                    } else if self.mode < 0 {
                        self.illegal_case();
                    } else {
                        self.off_save();
                    }
                }
                _ => self.illegal_case(),
            },
            VALIGN => match self.mode.abs() {
                HMODE => self.init_align(),
                VMODE => self.start_paragraph_from_token(),
                MMODE => self.off_save_math(),
                _ => self.illegal_case(),
            },
            NO_ALIGN => self.no_align_error(),
            OMIT => self.omit_error(),
            CAR_RET | TAB_MARK => self.align_error(),
            ENDV => match self.mode.abs() {
                VMODE | HMODE => self.do_endv(),
                MMODE => self.off_save_math(),
                _ => self.illegal_case(),
            },
            // tex.web §1084/§1120: vertical mode starts a paragraph and
            // rescans the token; horizontal mode uses the text-accent
            // construction; math mode routes to `math_ac`, which complains
            // about the `\accent`/`\mathaccent` mix-up and builds the noad.
            ACCENT => match self.mode.abs() {
                VMODE => self.start_paragraph_from_token(),
                HMODE => self.make_accent(),
                MMODE => self.math_ac(),
                _ => self.illegal_case(),
            },
            MARK => self.make_mark(),
            INSERT => self.begin_insert_or_adjust(),
            VADJUST => match self.mode.abs() {
                HMODE | MMODE => self.begin_insert_or_adjust(),
                VMODE => self.illegal_case(),
                _ => self.illegal_case(),
            },
            LEADER_SHIP => self.leader_ship(),
            // §1257: `\unskip`, `\unkern`, `\unpenalty`.
            REMOVE_ITEM => self.delete_last(),
            _ => {
                self.unimplemented_command();
            }
        }
        false
    }

    fn illegal_case(&mut self) {
        self.print_err("You can't use `");
        self.print_cmd_chr(self.cur_cmd, self.cur_chr);
        self.print_str("' in ");
        self.print_mode(self.mode);
        self.help(&[
            "Sorry, but I'm not programmed to handle this case;",
            "I'll just pretend that you didn't ask for it.",
            "If you're in the wrong mode, you might be able to",
            "return to the right one by typing `I}' or `I$' or `I\\par'.",
        ]);
        self.error();
    }

    pub(crate) fn unimplemented_command(&mut self) {
        self.print_err("pdflatex-rs: command not implemented in this milestone");
        self.help(&["This part of TeX belongs to a later milestone."]);
        self.error();
    }

    fn handle_right_brace(&mut self) {
        match self.eqtb.cur_group {
            HBOX_GROUP => self.package(false),
            ADJUSTED_HBOX_GROUP => {
                // §1057: `adjust_tail:=adjust_head; package(0)`.
                self.adjust_active = true;
                self.package(false);
            }
            VBOX_GROUP => {
                // partoken.ch: with `\partokencontext>0`, a vbox that
                // closes in horizontal mode reinserts the paragraph token
                // and defers packaging until the token has ended the
                // paragraph; otherwise TeX calls `end_graf` directly.
                if !self.partoken_box_close() {
                    self.end_graf();
                    self.package(false);
                }
            }
            VTOP_GROUP => {
                if !self.partoken_box_close() {
                    self.end_graf();
                    self.package(true);
                }
            }
            DISC_GROUP => self.build_discretionary(),
            ALIGN_GROUP => {
                // §768: a right brace inside a row means a missing \cr.
                self.back_input();
                self.cur_tok = Token::cs(CsId(FROZEN_CR as u32));
                self.print_err("Missing ");
                self.print_esc("cr");
                self.print_str(" inserted");
                self.help(&["I'm guessing that you meant to end an alignment here."]);
                self.ins_error();
            }
            NO_ALIGN_GROUP => {
                self.end_graf();
                self.unsave();
                self.align_peek();
            }
            INSERT_GROUP => self.finish_insert_or_adjust(),
            OUTPUT_GROUP => self.resume_after_output(),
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
            VCENTER_GROUP => self.finish_vcenter(),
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

    pub(crate) fn off_save(&mut self) {
        if self.eqtb.cur_group == BOTTOM_LEVEL {
            self.print_err("Extra ");
            self.print_cmd_chr(self.cur_cmd, self.cur_chr);
            self.help(&["Things are pretty mixed up, but I think the worst is over."]);
            self.error();
        } else {
            self.back_input();
            self.print_err("Missing ");
            let mut inserted = Vec::new();
            match self.eqtb.cur_group {
                SEMI_SIMPLE_GROUP => {
                    self.print_esc("endgroup");
                    inserted.push(Token::cs(CsId(FROZEN_END_GROUP as u32)));
                }
                MATH_SHIFT_GROUP => {
                    self.print_char(b'$' as i32);
                    inserted.push(Token::math_shift());
                }
                MATH_LEFT_GROUP => {
                    // tex.web: insert `\right` followed by an implicit `.`
                    // delimiter; the diagnostic prints them as `\right.`.
                    self.print_esc("right.");
                    inserted.push(Token::cs(CsId(FROZEN_RIGHT as u32)));
                    inserted.push(Token::other(b'.'));
                }
                _ => {
                    self.print_char(b'}' as i32);
                    inserted.push(Token::right_brace());
                }
            };
            self.print_str(" inserted");
            let list = TokenList::new(inserted);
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
        register_all(&mut self.state.eqtb, &mut self.handlers);
        self.par_loc = self.eqtb.id_lookup(b"par");
    }
}

/// Register every implemented primitive/handler against a scratch table.
/// Format load uses this to rebuild handler fn pointers without constructing
/// a second host or reading the live environment.
pub(crate) fn fresh_handlers() -> crate::registry::Handlers {
    let mut eqtb = crate::eqtb::Eqtb::new();
    let mut handlers = crate::registry::Handlers::new();
    register_all(&mut eqtb, &mut handlers);
    handlers
}

fn register_all(eqtb: &mut crate::eqtb::Eqtb, handlers: &mut crate::registry::Handlers) {
    let mut r = Registry::new(eqtb, handlers);
    crate::input::register(&mut r);
    crate::expand::register(&mut r);
    crate::cond::register(&mut r);
    crate::expr::register(&mut r);
    crate::pdfext::register(&mut r);
    crate::scan::register(&mut r);
    crate::assign::register(&mut r);
    crate::align::register(&mut r);
    crate::io::register(&mut r);
    crate::fonts::register(&mut r);
    crate::hyph::register(&mut r);
    crate::nodes::register(&mut r);
    crate::page::register(&mut r);
    crate::paragraph::register(&mut r);
    crate::mathmode::register(&mut r);
    crate::tracing::register(&mut r);
}
