//! Assignments, definitions and prefixed commands (`tex.web` §1208-1280).

use crate::cmd::*;
use crate::eqtb::*;
use crate::ids::*;
use crate::nodes::BoxContext;
use crate::registry::Registry;
use crate::token::*;
use crate::{TERM_ONLY, Vm};

impl Vm {
    /// §1208: run `prefixed_command` and insert the token saved by
    /// `\afterassignment`, exactly as `prefixed_command`'s `done` label does.
    pub fn run_prefixed_command(&mut self) {
        self.prefixed_command();
        if let Some(tok) = self.after_token.take() {
            self.cur_tok = tok;
            self.back_input();
            if self.cur_input().state == crate::LexState::TokenList {
                self.cur_input_mut().index = crate::INSERTED;
            }
        }
    }

    /// §1208 `do_assignments`: skip blanks and `\relax`, then execute any
    /// prefixed commands until a token that is not an assignment is current.
    /// Used by `\accent`, which allows assignments between the accent and
    /// the accented character.
    pub fn do_assignments(&mut self) {
        loop {
            loop {
                self.get_x_token();
                if self.done {
                    return;
                }
                if self.cur_cmd != SPACER && self.cur_cmd != RELAX {
                    break;
                }
            }
            if self.cur_cmd <= MAX_NON_PREFIXED_COMMAND {
                return;
            }
            self.set_box_allowed = false;
            self.run_prefixed_command();
            self.set_box_allowed = true;
            if self.done {
                return;
            }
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
            // etex.ch §49.1211: at \tracingcommands=3 e-TeX shows the
            // command after each prefix.
            if self.etex && self.eqtb.int_par(TRACING_COMMANDS_CODE) > 2 {
                self.show_cur_cmd_chr();
            }
        }
        // etex.ch §49.1213: the `\protected` bit is 8, outside the
        // long/outer/global mask.
        let protected = a & 8 != 0;
        if self.cur_cmd != DEF && ((a & 3) != 0 || protected) {
            self.print_err("You can't use `");
            self.print_esc("long");
            self.print_str("' or `");
            self.print_esc("outer");
            if protected {
                self.print_str("' or `");
                self.print_esc("protected");
            }
            self.print_str("' with `");
            self.print_cmd_chr(self.cur_cmd, self.cur_chr);
            self.print_char(b'\'' as i32);
            self.help(&[
                "I'll pretend you didn't say \\long or \\outer or \\global or \\protected.",
            ]);
            self.error();
        }
        let global_defs = self.eqtb.int_par(GLOBAL_DEFS_CODE);
        let mut global = a & 4 != 0;
        if global_defs != 0 {
            global = global_defs > 0;
        }
        a = (a & 3) | if global { 4 } else { 0 } | if protected { 8 } else { 0 };
        // §1208: dispatch by command code through the handler table; a
        // module adds an assignment by registering a handler, not by editing
        // this function.
        let cmd = self.cur_cmd;
        if let Some(handler) = self.handlers.assign(cmd) {
            handler(self, a, global);
        } else {
            self.unimplemented("this prefixed command");
        }
    }

    /// §1208-1280 handler for `DEF`.
    fn assign_def(&mut self, mut a: i32, mut global: bool) {
        let protected = a & 8 != 0;
        a &= 7;
        if self.cur_chr % 2 == 1 && !global && self.eqtb.int_par(GLOBAL_DEFS_CODE) >= 0 {
            a += 4;
            // §1211: the definition itself may have made it global.
            global = a >= 4;
        }
        let expand = self.cur_chr >= 2;
        self.get_r_token();
        let cs = self.cur_cs;
        let body = self.scan_toks_owned(true, expand);
        let ty = CALL + (a % 4) as u16;
        let payload = if protected {
            Payload::ProtectedMacro(body)
        } else {
            Payload::Macro(body)
        };
        let meaning = Meaning::new(ty, payload);
        self.assign_meaning(cs, meaning, global);
    }
    /// §1208-1280 handler for `LET`.
    fn assign_let_cmd(&mut self, _a: i32, global: bool) {
        let n = self.cur_chr;
        self.get_r_token();
        let cs = self.cur_cs;
        if n == 0 {
            loop {
                self.get_token();
                if self.cur_cmd != SPACER {
                    break;
                }
            }
            if self.cur_tok.is_other(b'=') {
                self.get_token();
                if self.cur_cmd == SPACER {
                    self.get_token();
                }
            }
        } else {
            // §1221: look one token ahead, then back up.  The meaning that
            // is assigned is the *second* token's: `back_input` and the
            // restoration of `cur_tok` do not affect cur_cmd/cur_chr, so
            // they still describe the token after the intervening one.
            self.get_token();
            let q_tok = self.cur_tok;
            self.get_token();
            self.back_input();
            self.cur_tok = q_tok;
            self.back_input();
        }
        let meaning = if self.cur_cs != CsId::NONE {
            self.eqtb.meaning(self.cur_cs).clone()
        } else {
            Meaning::new(
                self.cur_cmd,
                Payload::for_command(self.cur_cmd, self.cur_chr),
            )
        };
        self.assign_meaning(cs, meaning, global);
    }
    /// §1208-1280 handler for `SHORTHAND_DEF`.
    fn assign_shorthand_def(&mut self, _a: i32, global: bool) {
        let n = self.cur_chr;
        self.get_r_token();
        let cs = self.cur_cs;
        let relax = Meaning::new(RELAX, Payload::Int(256));
        self.assign_meaning(cs, relax, global);
        self.scan_optional_equals();
        match n {
            0 => {
                self.scan_char_num();
                let v = self.cur_val.int();
                self.assign_meaning(cs, Meaning::new(CHAR_GIVEN, Payload::Char(v)), global);
            }
            1 => {
                self.scan_fifteen_bit_int();
                let v = self.cur_val.int();
                self.assign_meaning(cs, Meaning::new(MATH_GIVEN, Payload::Char(v)), global);
            }
            _ => {
                self.scan_register_num();
                let v = self.cur_val.int() as u16;
                let (ty, payload) = match n {
                    2 => (ASSIGN_INT, Payload::IntReg(v)),
                    3 => (ASSIGN_DIMEN, Payload::DimenReg(v)),
                    4 => (ASSIGN_GLUE, Payload::GlueReg(v)),
                    5 => (ASSIGN_MU_GLUE, Payload::MuGlueReg(v)),
                    _ => (ASSIGN_TOKS, Payload::ToksReg(v)),
                };
                self.assign_meaning(cs, Meaning::new(ty, payload), global);
            }
        }
    }
    /// §1208-1280 handler for `DEF_CODE`.
    fn assign_def_code(&mut self, _a: i32, global: bool) {
        // The primitive value carries the table base, which is also what
        // `\pdfprimitive\catcode` and friends must restore.
        let kind = match self.cur_chr {
            x if x == CodeKind::Lc.base() => CodeKind::Lc,
            x if x == CodeKind::Uc.base() => CodeKind::Uc,
            x if x == CodeKind::Sf.base() => CodeKind::Sf,
            x if x == CodeKind::Math.base() => CodeKind::Math,
            x if x == CodeKind::Del.base() => CodeKind::Del,
            _ => CodeKind::Cat,
        };
        let n = match kind {
            CodeKind::Cat => MAX_CHAR_CODE as i32,
            CodeKind::Math => 0x8000,
            CodeKind::Sf => 0x7FFF,
            CodeKind::Del => 0xFF_FFFF,
            _ => 255,
        };
        self.scan_char_num();
        let index = self.cur_val.int() as u8;
        self.scan_optional_equals();
        self.scan_int();
        let mut v = self.cur_val.int();
        if ((v < 0) && kind != CodeKind::Del) || v > n {
            self.print_err("Invalid code (");
            self.print_int(v);
            if kind != CodeKind::Del {
                self.print_str("), should be in the range 0..");
            } else {
                self.print_str("), should be at most ");
            }
            self.print_int(n);
            self.help(&["I'm going to use 0 instead of that illegal code value."]);
            self.error();
            v = 0;
        }
        self.assign_code(kind, index, v, global);
    }
    /// §1208-1280 handler for `ASSIGN_INT`.
    fn assign_assign_int(&mut self, _a: i32, global: bool) {
        let payload = self.current_payload().clone();
        self.scan_optional_equals();
        self.scan_int();
        let v = self.cur_val.int();
        match payload {
            Payload::IntReg(index) => self.assign_int_reg(index, v, global),
            Payload::IntParam(code) => self.assign_int_par(code as usize, v, global),
            _ => self.unimplemented("integer assignment"),
        }
    }
    /// §1208-1280 handler for `ASSIGN_DIMEN`.
    fn assign_assign_dimen(&mut self, _a: i32, global: bool) {
        let payload = self.current_payload().clone();
        self.scan_optional_equals();
        self.scan_normal_dimen();
        let v = self.cur_val.int();
        match payload {
            Payload::DimenReg(index) => self.assign_dimen_reg(index, v, global),
            Payload::DimenParam(code) => self.assign_dimen_par(code as usize, v, global),
            _ => self.unimplemented("dimension assignment"),
        }
    }
    /// §1208-1280 handler for `ASSIGN_GLUE | ASSIGN_MU_GLUE`.
    fn assign_assign_glue(&mut self, _a: i32, global: bool) {
        let payload = self.current_payload().clone();
        let mu = self.cur_cmd == ASSIGN_MU_GLUE;
        let level = if mu {
            crate::scan::ValueLevel::MuGlue
        } else {
            crate::scan::ValueLevel::Glue
        };
        self.scan_optional_equals();
        let spec = trap_zero_glue(self.scan_glue(level));
        match payload {
            Payload::GlueParam(code) | Payload::MuGlueParam(code) => {
                self.assign_glue_par(code as usize, spec, global, mu)
            }
            Payload::GlueReg(index) | Payload::MuGlueReg(index) => {
                self.assign_glue_reg(index, spec, global, mu)
            }
            _ => self.unimplemented("glue assignment"),
        }
    }
    /// §1236-1240: `do_register_command` for `\register`, `\advance`,
    /// `\multiply` and `\divide`.
    fn assign_register_command(&mut self, _a: i32, global: bool) {
        enum Target {
            IntPar(usize),
            DimenPar(usize),
            GluePar(usize),
            MuGluePar(usize),
            IntReg(u16),
            DimenReg(u16),
            GlueReg(u16),
            MuGlueReg(u16),
        }

        let q = self.cur_cmd;
        let target = if q != REGISTER {
            self.get_x_token();
            if (ASSIGN_INT..=ASSIGN_MU_GLUE).contains(&self.cur_cmd) {
                let payload = self.current_payload().clone();
                Some(match (self.cur_cmd, payload) {
                    (ASSIGN_INT, Payload::IntParam(c)) => Target::IntPar(c as usize),
                    (ASSIGN_INT, Payload::IntReg(i)) => Target::IntReg(i),
                    (ASSIGN_DIMEN, Payload::DimenParam(c)) => Target::DimenPar(c as usize),
                    (ASSIGN_DIMEN, Payload::DimenReg(i)) => Target::DimenReg(i),
                    (ASSIGN_GLUE, Payload::GlueParam(c)) => Target::GluePar(c as usize),
                    (ASSIGN_GLUE, Payload::GlueReg(i)) => Target::GlueReg(i),
                    (ASSIGN_MU_GLUE, Payload::MuGlueParam(c)) => Target::MuGluePar(c as usize),
                    (ASSIGN_MU_GLUE, Payload::MuGlueReg(i)) => Target::MuGlueReg(i),
                    _ => {
                        self.unimplemented("this register assignment");
                        return;
                    }
                })
            } else if self.cur_cmd == REGISTER {
                // The primitive value carries the register family, which is
                // also what `\pdfprimitive\count` and friends must restore.
                let kind = match self.cur_chr {
                    1 => RegKind::Dimen,
                    2 => RegKind::Glue,
                    3 => RegKind::MuGlue,
                    _ => RegKind::Int,
                };
                self.scan_register_num();
                let n = self.cur_val.int() as u16;
                Some(match kind {
                    RegKind::Int => Target::IntReg(n),
                    RegKind::Dimen => Target::DimenReg(n),
                    RegKind::Glue => Target::GlueReg(n),
                    RegKind::MuGlue => Target::MuGlueReg(n),
                })
            } else {
                self.print_err("You can't use `");
                self.print_cmd_chr(self.cur_cmd, self.cur_chr);
                self.print_str("' after ");
                self.print_cmd_chr(q, 0);
                self.help(&["I'm forgetting what you said and not changing anything."]);
                self.error();
                return;
            }
        } else {
            let kind = match self.cur_chr {
                1 => RegKind::Dimen,
                2 => RegKind::Glue,
                3 => RegKind::MuGlue,
                _ => RegKind::Int,
            };
            self.scan_register_num();
            let n = self.cur_val.int() as u16;
            Some(match kind {
                RegKind::Int => Target::IntReg(n),
                RegKind::Dimen => Target::DimenReg(n),
                RegKind::Glue => Target::GlueReg(n),
                RegKind::MuGlue => Target::MuGlueReg(n),
            })
        };
        let Some(target) = target else { return };

        if q == REGISTER {
            self.scan_optional_equals();
        } else {
            // §1237: an optional `by' separates the operand.
            self.scan_keyword("by");
        }

        let mut arith_error = false;
        match target {
            Target::IntPar(code) => {
                let result =
                    self.register_int_operand(self.eqtb.int_par(code), q, &mut arith_error);
                if arith_error {
                    self.arithmetic_overflow();
                } else {
                    self.assign_int_par(code, result, global);
                }
            }
            Target::IntReg(index) => {
                let result =
                    self.register_int_operand(self.eqtb.int_regs.get(index), q, &mut arith_error);
                if arith_error {
                    self.arithmetic_overflow();
                } else {
                    self.assign_int_reg(index, result, global);
                }
            }
            Target::DimenPar(code) => {
                let result =
                    self.register_dimen_operand(self.eqtb.dimen_par(code), q, &mut arith_error);
                if arith_error {
                    self.arithmetic_overflow();
                } else {
                    self.assign_dimen_par(code, result, global);
                }
            }
            Target::DimenReg(index) => {
                let result = self.register_dimen_operand(
                    self.eqtb.dimen_regs.get(index),
                    q,
                    &mut arith_error,
                );
                if arith_error {
                    self.arithmetic_overflow();
                } else {
                    self.assign_dimen_reg(index, result, global);
                }
            }
            Target::GluePar(code) => {
                let result = self.register_glue_operand(
                    self.eqtb.glue_par(code),
                    q,
                    &mut arith_error,
                    false,
                );
                if arith_error {
                    self.arithmetic_overflow();
                } else {
                    self.assign_glue_par(code, trap_zero_glue(result), global, false);
                }
            }
            Target::MuGluePar(code) => {
                let result =
                    self.register_glue_operand(self.eqtb.glue_par(code), q, &mut arith_error, true);
                if arith_error {
                    self.arithmetic_overflow();
                } else {
                    self.assign_glue_par(code, trap_zero_glue(result), global, true);
                }
            }
            Target::GlueReg(index) => {
                let result = self.register_glue_operand(
                    self.eqtb.glue_regs.get(index),
                    q,
                    &mut arith_error,
                    false,
                );
                if arith_error {
                    self.arithmetic_overflow();
                } else {
                    self.assign_glue_reg(index, trap_zero_glue(result), global, false);
                }
            }
            Target::MuGlueReg(index) => {
                let result = self.register_glue_operand(
                    self.eqtb.mu_glue_regs.get(index),
                    q,
                    &mut arith_error,
                    true,
                );
                if arith_error {
                    self.arithmetic_overflow();
                } else {
                    self.assign_glue_reg(index, trap_zero_glue(result), global, true);
                }
            }
        }
    }

    /// §1238: the scalar half of `do_register_command`.  Integer `\advance`
    /// is plain word arithmetic (it wraps), while `\multiply`/`\divide`
    /// report `arith_error`.
    fn register_int_operand(&mut self, old: i32, q: u16, arith_error: &mut bool) -> i32 {
        if q == ADVANCE {
            self.scan_int();
            return old.wrapping_add(self.cur_val.int());
        }
        self.scan_int();
        if q == REGISTER {
            return self.cur_val.int();
        }
        let n = self.cur_val.int();
        if q == MULTIPLY {
            crate::arith::mult_and_add(old, n, 0, 0x7FFF_FFFF, arith_error)
        } else {
            crate::arith::x_over_n(old, n, arith_error).0
        }
    }

    /// §1239: `\advance`, `\multiply` and `\divide` on a dimension.
    fn register_dimen_operand(&mut self, old: i32, q: u16, arith_error: &mut bool) -> i32 {
        if q == ADVANCE {
            self.scan_normal_dimen();
            return old.wrapping_add(self.cur_val.int());
        }
        if q == REGISTER {
            self.scan_normal_dimen();
            return self.cur_val.int();
        }
        self.scan_int();
        let n = self.cur_val.int();
        if q == MULTIPLY {
            crate::arith::nx_plus_y(old, n, 0, arith_error)
        } else {
            crate::arith::x_over_n(old, n, arith_error).0
        }
    }

    /// §1239-1240: arithmetic on glue keeps the order of infinity; an
    /// `\advance` sum drops an order whose component becomes zero.
    fn register_glue_operand(
        &mut self,
        old: GlueSpec,
        q: u16,
        arith_error: &mut bool,
        mu: bool,
    ) -> GlueSpec {
        let level = if mu {
            crate::scan::ValueLevel::MuGlue
        } else {
            crate::scan::ValueLevel::Glue
        };
        if q == REGISTER || q == ADVANCE {
            let scanned = self.scan_glue(level);
            if q == REGISTER {
                return scanned;
            }
            return add_glue(old, scanned);
        }
        self.scan_int();
        let n = self.cur_val.int();
        let mut spec = GlueSpec {
            stretch_order: old.stretch_order,
            shrink_order: old.shrink_order,
            ..GlueSpec::default()
        };
        if q == MULTIPLY {
            spec.width = crate::arith::nx_plus_y(old.width, n, 0, arith_error);
            spec.stretch = crate::arith::nx_plus_y(old.stretch, n, 0, arith_error);
            spec.shrink = crate::arith::nx_plus_y(old.shrink, n, 0, arith_error);
        } else {
            spec.width = crate::arith::x_over_n(old.width, n, arith_error).0;
            spec.stretch = crate::arith::x_over_n(old.stretch, n, arith_error).0;
            spec.shrink = crate::arith::x_over_n(old.shrink, n, arith_error).0;
        }
        spec
    }

    fn arithmetic_overflow(&mut self) {
        self.print_err("Arithmetic overflow");
        self.help(&[
            "I can't carry out that multiplication or division,",
            "since the result is out of range.",
        ]);
        self.error();
    }

    /// §1208-1280 handler for `SET_AUX` (`\spacefactor` or `\prevdepth`).
    fn assign_set_aux(&mut self, _a: i32, _global: bool) {
        let want = if self.cur_chr == 0 { HMODE } else { VMODE };
        if want != self.mode.abs() {
            self.print_err("You can't use `");
            self.print_cmd_chr(SET_AUX, self.cur_chr);
            self.print_str("' in ");
            self.print_mode(self.mode);
            self.help(&[
                "Sorry, but I'm not programmed to handle this case;",
                "I'll just pretend that you didn't ask for it.",
                "If you're in the wrong mode, you might be able to",
                "return to the right one by typing `I}' or `I$' or `I\\par'.",
            ]);
            self.error();
            return;
        }
        self.scan_optional_equals();
        if want == VMODE {
            self.scan_normal_dimen();
            self.cur_list.prev_depth = self.cur_val.int();
        } else {
            self.scan_int();
            let v = self.cur_val.int();
            if v <= 0 || v > 32767 {
                self.print_err("Bad space factor");
                self.help(&["I allow only values in the range 1..32767 here."]);
                self.int_error(v);
            } else {
                self.cur_list.space_factor = v;
            }
        }
    }

    /// §1208-1280 handler for `SET_PREV_GRAF`.
    fn assign_set_prev_graf(&mut self, _a: i32, _global: bool) {
        self.scan_optional_equals();
        self.scan_int();
        let v = self.cur_val.int();
        if v < 0 {
            self.print_err("Bad ");
            self.print_esc("prevgraf");
            self.help(&["I allow only nonnegative values here."]);
            self.int_error(v);
        } else if self.cur_list.mode.abs() == VMODE {
            self.cur_list.prev_graf = v;
        } else if let Some(n) = self.nest.iter_mut().rev().find(|n| n.mode.abs() == VMODE) {
            n.prev_graf = v;
        }
    }

    /// §1208-1280 handler for `SET_PAGE_INT` (`\deadcycles`,
    /// `\insertpenalties` and e-TeX's `\interactionmode`).
    fn assign_set_page_int(&mut self, _a: i32, _global: bool) {
        let c = self.cur_chr;
        self.scan_optional_equals();
        self.scan_int();
        let v = self.cur_val.int();
        match c {
            0 => self.dead_cycles = v,
            1 => self.insert_penalties = v,
            _ => {
                // etex.ch: new_interaction.
                self.print_ln();
                self.interaction = v as u8;
                self.selector = if self.interaction == BATCH_MODE {
                    crate::NO_PRINT
                } else {
                    TERM_ONLY
                };
                if self.log_opened {
                    self.selector += 2;
                }
            }
        }
    }

    /// §1208-1280 handler for `SET_BOX_DIMEN` (`\wd`, `\ht`, `\dp`).
    fn assign_set_box_dimen(&mut self, _a: i32, _global: bool) {
        let which = self.cur_chr;
        self.scan_register_num();
        let n = self.cur_val.int() as u16;
        self.scan_optional_equals();
        self.scan_normal_dimen();
        let v = self.cur_val.int();
        let Some(id) = self.eqtb.box_regs.get(n) else {
            return;
        };
        match self.nodes.get_mut(id) {
            Some(crate::nodes::Node::HList(b)) | Some(crate::nodes::Node::VList(b)) => {
                match which {
                    0 => b.width = v,
                    1 => b.height = v,
                    _ => b.depth = v,
                }
            }
            Some(crate::nodes::Node::Unset(b)) => match which {
                0 => b.width = v,
                1 => b.height = v,
                _ => b.depth = v,
            },
            _ => {}
        }
    }

    /// §1208-1280 handler for `SET_SHAPE` (`\parshape`).
    fn assign_set_shape(&mut self, _a: i32, global: bool) {
        self.scan_optional_equals();
        self.scan_int();
        let n = self.cur_val.int();
        let mut shape = Vec::new();
        if n > 0 {
            for _ in 0..n {
                self.scan_normal_dimen();
                let indent = self.cur_val.int();
                self.scan_normal_dimen();
                let width = self.cur_val.int();
                shape.push((indent, width));
            }
        }
        let value = if n <= 0 { None } else { Some(shape) };
        self.eqtb.assign_par_shape(value, global);
    }

    /// §1208-1280 handler for `TOKS_REGISTER | ASSIGN_TOKS`.
    fn assign_assign_toks(&mut self, _a: i32, global: bool) {
        let q_cs = self.cur_cs;
        enum ToksTarget {
            Param(u16),
            Reg(u16),
        }
        let target = if self.cur_cmd == TOKS_REGISTER {
            self.scan_register_num();
            ToksTarget::Reg(self.cur_val.int() as u16)
        } else {
            match self.current_payload() {
                Payload::ToksParam(code) => ToksTarget::Param(code),
                Payload::ToksReg(index) => ToksTarget::Reg(index),
                _ => ToksTarget::Param(0),
            }
        };
        self.scan_optional_equals();
        loop {
            self.get_x_token();
            if self.cur_cmd != SPACER && self.cur_cmd != RELAX {
                break;
            }
        }
        let mut done = false;
        let mut copied: Option<TokenList> = None;
        if self.cur_cmd != LEFT_BRACE {
            if self.cur_cmd == TOKS_REGISTER {
                self.scan_register_num();
                let src = self.cur_val.int() as u16;
                copied = Some(self.eqtb.toks_regs.get(src));
                done = true;
            } else if self.cur_cmd == ASSIGN_TOKS {
                copied = match self.current_payload() {
                    Payload::ToksParam(code) => Some(self.eqtb.toks_par(code)),
                    Payload::ToksReg(index) => Some(self.eqtb.toks_regs.get(index)),
                    _ => Some(TokenList::default()),
                };
                done = true;
            }
        }
        if !done {
            self.back_input();
            self.cur_cs = q_cs;
            let is_output =
                matches!(&target, ToksTarget::Param(code) if *code == OUTPUT_ROUTINE_LOC);
            copied = Some(if is_output {
                // §1221: `\output` is stored with enclosing braces, because
                // `fire_up` starts it with `scan_left_brace`.
                let mut list = self.scan_toks(false, false);
                if !list.is_empty() {
                    let mut wrapped = Vec::with_capacity(list.len() + 2);
                    wrapped.push(Token::left_brace());
                    wrapped.append(&mut list);
                    wrapped.push(Token::right_brace());
                    list = wrapped;
                }
                TokenList::new(list)
            } else {
                self.scan_toks_owned(false, false)
            });
        }
        let id = copied.unwrap_or_default();
        match target {
            ToksTarget::Param(code) => self.eqtb.assign_toks_par(code, id, global),
            ToksTarget::Reg(index) => self.eqtb.assign_toks_reg(index, id, global),
        }
    }
    /// §1208-1280 handler for `SET_INTERACTION`.
    fn assign_set_interaction(&mut self, _a: i32, _global: bool) {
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
    /// §1208-1280 handler for `SET_FONT`.
    fn assign_set_font(&mut self, _a: i32, global: bool) {
        // The primitive value is the font id (`\pdfprimitive\tenrm` must
        // also work after the name has been redefined).
        let font = self.cur_chr;
        if font >= 0 {
            self.eqtb.assign_cur_font(FontId(font as u32), global);
        } else {
            self.unimplemented("font selection");
        }
    }
    /// §1257 handler for `DEF_FONT`: `define` obeys the `\global` prefix.
    /// pdfTeX registers `letterspacefont` on the same command with chr 1
    /// (`pdftex.web:6845`), so both share this entry point exactly as the
    /// source's `@<Assignments@>` cases do.
    fn assign_def_font(&mut self, _a: i32, global: bool) {
        if self.cur_chr == 1 {
            self.new_letterspaced_font(global);
        } else {
            self.new_font(global);
        }
    }
    /// §1208-1280 handler for `DEF_FAMILY`.
    fn assign_def_family(&mut self, _a: i32, global: bool) {
        // §1255: \textfont<4-bit family> = <font identifier>.
        let base = self.cur_chr;
        self.scan_four_bit_int();
        let family = self.cur_val.int() as u16;
        self.scan_optional_equals();
        self.scan_font_ident();
        let font = self.cur_val.font().unwrap_or(FontId::NULL);
        let sub = match base {
            0 => FontSub::Text,
            256 => FontSub::Script,
            _ => FontSub::ScriptScript,
        };
        self.eqtb.assign_math_font(sub, family, font, global);
    }
    /// §1208-1280 handler for `ASSIGN_FONT_DIMEN`.
    fn assign_assign_font_dimen(&mut self, _a: i32, _global: bool) {
        // §1279: \fontdimen<n><font> = <dimen>.
        let loc = self.find_font_dimen(true);
        self.scan_optional_equals();
        self.scan_normal_dimen();
        if let Some((fi, pi)) = loc {
            let value = self.cur_val.int();
            self.set_font_param(fi, pi, value);
        }
    }
    /// §1208-1280 handler for `ASSIGN_FONT_INT`.
    fn assign_assign_font_int(&mut self, _a: i32, _global: bool) {
        // §1279: \hyphenchar, \skewchar, and pdfTeX's lp/rp/ef codes.
        // `pdf_font_lp_base` etc. are C arrays, not eqtb: assignments ignore
        // grouping and `\global`, exactly as in the source.
        let which = self.cur_chr;
        self.scan_font_ident();
        let fi = self.cur_val.font().unwrap_or(FontId::NULL);
        if which < 2 {
            self.scan_optional_equals();
            self.scan_int();
            let value = self.cur_val.int();
            if which == 0 {
                self.fonts[fi.0 as usize].hyphen_char = value;
            } else {
                self.fonts[fi.0 as usize].skew_char = value;
            }
            return;
        }
        self.scan_char_num();
        let c = self.cur_val.int().clamp(0, 255) as u8;
        self.scan_optional_equals();
        self.scan_int();
        let value = self.cur_val.int();
        match which {
            2 => self.font_codes.set_lp(fi, c, value),
            3 => self.font_codes.set_rp(fi, c, value),
            4 => self.font_codes.set_ef(fi, c, value),
            5 => self.fonts[fi.0 as usize].set_tag_code(c, value),
            _ => {}
        }
    }
    /// §1208-1280 handler for `SET_BOX`; etex.ch §49.1241 scans an extended
    /// register number (0..32767).
    fn assign_set_box(&mut self, _a: i32, global: bool) {
        self.scan_register_num();
        let n = self.cur_val.int() as u16;
        self.scan_optional_equals();
        if self.set_box_allowed {
            self.scan_box(BoxContext::Register { index: n, global });
        } else {
            self.print_err("Improper ");
            self.print_esc("setbox");
            self.help(&[
                "Sorry, \\setbox is not allowed after \\halign in a display,",
                "or between \\accent and an accented character.",
            ]);
            self.error();
        }
    }

    // §1296: \uppercase / \lowercase.
    pub(crate) fn shift_case(&mut self) {
        let kind = match self.current_payload() {
            Payload::Code(CodeKind::Lc) => CodeKind::Lc,
            _ => CodeKind::Uc,
        };
        let list = self.scan_toks(false, false);
        let mut out = Vec::with_capacity(list.len());
        for t in list {
            // §1296: `t<cs_token_flag+single_base` covers character tokens
            // and the active-character half of the control-sequence table
            // (active_base..single_base-1).  `match`/`end_match` tokens are
            // above that threshold in tex.web; the typed representation
            // keeps them apart from the low out_param encoding.
            match t.kind() {
                TokenKind::Char(cat, c) => {
                    let mapped = self.eqtb.code(kind, c);
                    out.push(if mapped != 0 {
                        Token::char(cat, mapped as u8)
                    } else {
                        t
                    });
                }
                // tex.web's out_param token is `2^8*out_param+c`, below
                // `cs_token_flag+single_base`; the low byte participates in
                // the same mapping.
                TokenKind::Param(c) => {
                    let mapped = self.eqtb.code(kind, c);
                    out.push(if mapped != 0 {
                        Token::param(mapped as u8)
                    } else {
                        t
                    });
                }
                TokenKind::Cs(id)
                    if (id.0 as usize) >= ACTIVE_BASE && (id.0 as usize) < SINGLE_BASE =>
                {
                    let c = (id.0 as usize - ACTIVE_BASE) as u8;
                    let mapped = self.eqtb.code(kind, c);
                    out.push(if mapped != 0 {
                        // The source preserves the top bits: the replacement
                        // is `cs_token_flag+active_base+equiv`, i.e. the
                        // active character with the mapped byte code, not the
                        // one-character control-sequence slot.
                        Token::cs(CsId((ACTIVE_BASE as i32 + mapped) as u32))
                    } else {
                        t
                    });
                }
                _ => out.push(t),
            }
        }
        self.back_list(out);
    }
}

/// §1240: the sum of two glue specs.  A component that becomes zero loses
/// its order of infinity; a larger order replaces a smaller one.
fn add_glue(a: GlueSpec, b: GlueSpec) -> GlueSpec {
    let mut out = GlueSpec {
        width: a.width.wrapping_add(b.width),
        stretch: a.stretch,
        stretch_order: a.stretch_order,
        shrink: a.shrink,
        shrink_order: a.shrink_order,
        // Arithmetic produces a fresh specification in TeX (`new_spec`).
        shared_zero: false,
    };
    if out.stretch == 0 {
        out.stretch_order = 0;
    }
    if out.stretch_order == b.stretch_order {
        out.stretch = out.stretch.wrapping_add(b.stretch);
    } else if out.stretch_order < b.stretch_order && b.stretch != 0 {
        out.stretch = b.stretch;
        out.stretch_order = b.stretch_order;
    }
    if out.shrink == 0 {
        out.shrink_order = 0;
    }
    if out.shrink_order == b.shrink_order {
        out.shrink = out.shrink.wrapping_add(b.shrink);
    } else if out.shrink_order < b.shrink_order && b.shrink != 0 {
        out.shrink = b.shrink;
        out.shrink_order = b.shrink_order;
    }
    out
}

/// §1241 `trap_zero_glue`: an all-zero specification reverts to `zero_glue`
/// so its order fields are normal.
fn trap_zero_glue(spec: GlueSpec) -> GlueSpec {
    if spec.width == 0 && spec.stretch == 0 && spec.shrink == 0 {
        GlueSpec::shared_zero()
    } else {
        // Arithmetic may have been seeded by `zero_glue`, but the result is
        // a fresh specification in TeX.
        GlueSpec {
            shared_zero: false,
            ..spec
        }
    }
}

/// Register the assignment primitives this module implements (§1208-1280).
pub fn register(r: &mut Registry) {
    // §1208-1280: one handler per assignment command code.
    r.assign_handler(DEF, Vm::assign_def);
    r.assign_handler(LET, Vm::assign_let_cmd);
    r.assign_handler(SHORTHAND_DEF, Vm::assign_shorthand_def);
    r.assign_handler(DEF_CODE, Vm::assign_def_code);
    r.assign_handler(ASSIGN_INT, Vm::assign_assign_int);
    r.assign_handler(ASSIGN_DIMEN, Vm::assign_assign_dimen);
    r.assign_handler(ASSIGN_GLUE, Vm::assign_assign_glue);
    r.assign_handler(ASSIGN_MU_GLUE, Vm::assign_assign_glue);
    r.assign_handler(REGISTER, Vm::assign_register_command);
    r.assign_handler(ADVANCE, Vm::assign_register_command);
    r.assign_handler(MULTIPLY, Vm::assign_register_command);
    r.assign_handler(DIVIDE, Vm::assign_register_command);
    r.assign_handler(TOKS_REGISTER, Vm::assign_assign_toks);
    r.assign_handler(ASSIGN_TOKS, Vm::assign_assign_toks);
    r.assign_handler(SET_INTERACTION, Vm::assign_set_interaction);
    r.assign_handler(SET_AUX, Vm::assign_set_aux);
    r.assign_handler(SET_PREV_GRAF, Vm::assign_set_prev_graf);
    r.assign_handler(SET_PAGE_INT, Vm::assign_set_page_int);
    r.assign_handler(SET_BOX_DIMEN, Vm::assign_set_box_dimen);
    r.assign_handler(SET_SHAPE, Vm::assign_set_shape);
    r.assign_handler(SET_FONT, Vm::assign_set_font);
    r.assign_handler(DEF_FONT, Vm::assign_def_font);
    r.assign_handler(DEF_FAMILY, Vm::assign_def_family);
    r.assign_handler(ASSIGN_FONT_DIMEN, Vm::assign_assign_font_dimen);
    r.assign_handler(ASSIGN_FONT_INT, Vm::assign_assign_font_int);
    r.assign_handler(SET_BOX, Vm::assign_set_box);

    r.frozen(FROZEN_PROTECTION, "inaccessible", UNDEFINED_CS, 0);
    r.frozen(FROZEN_END_GROUP, "endgroup", END_GROUP, 0);
    r.frozen(FROZEN_RIGHT, "right", UNDEFINED_CS, 0);

    r.primitive("setbox", SET_BOX, 0);
    r.primitive("begingroup", BEGIN_GROUP, 0);
    r.primitive("endgroup", END_GROUP, 0);
    r.primitive("afterassignment", AFTER_ASSIGNMENT, 0);
    r.primitive("aftergroup", AFTER_GROUP, 0);

    r.primitive("long", PREFIX, 1);
    r.primitive("outer", PREFIX, 2);
    r.primitive("global", PREFIX, 4);
    r.primitive("protected", PREFIX, 8);
    r.primitive("def", DEF, 0);
    r.primitive("gdef", DEF, 1);
    r.primitive("edef", DEF, 2);
    r.primitive("xdef", DEF, 3);
    r.primitive("let", LET, 0);
    r.primitive("futurelet", LET, 1);
    r.primitive("chardef", SHORTHAND_DEF, 0);
    r.primitive("mathchardef", SHORTHAND_DEF, 1);
    r.primitive("countdef", SHORTHAND_DEF, 2);
    r.primitive("dimendef", SHORTHAND_DEF, 3);
    r.primitive("toksdef", SHORTHAND_DEF, 6);
    r.primitive("catcode", DEF_CODE, CodeKind::Cat.base());
    r.primitive("mathcode", DEF_CODE, CodeKind::Math.base());
    r.primitive("lccode", DEF_CODE, CodeKind::Lc.base());
    r.primitive("uccode", DEF_CODE, CodeKind::Uc.base());
    r.primitive("sfcode", DEF_CODE, CodeKind::Sf.base());
    r.primitive("delcode", DEF_CODE, CodeKind::Del.base());
    r.primitive("count", REGISTER, RegKind::Int as i32);
    r.primitive("dimen", REGISTER, RegKind::Dimen as i32);
    r.primitive("skip", REGISTER, RegKind::Glue as i32);
    r.primitive("muskip", REGISTER, RegKind::MuGlue as i32);
    r.primitive("advance", ADVANCE, 0);
    r.primitive("multiply", MULTIPLY, 0);
    r.primitive("divide", DIVIDE, 0);
    r.primitive("toks", TOKS_REGISTER, 0);
    r.primitive("skipdef", SHORTHAND_DEF, 4);
    r.primitive("muskipdef", SHORTHAND_DEF, 5);
    r.primitive("batchmode", SET_INTERACTION, BATCH_MODE as i32);
    r.primitive("nonstopmode", SET_INTERACTION, NONSTOP_MODE as i32);
    r.primitive("scrollmode", SET_INTERACTION, SCROLL_MODE as i32);
    r.primitive("errorstopmode", SET_INTERACTION, ERROR_STOP_MODE as i32);
    r.primitive(
        "currentgrouplevel",
        LAST_ITEM,
        crate::scan::CURRENT_GROUP_LEVEL_CODE,
    );
    r.primitive(
        "currentgrouptype",
        LAST_ITEM,
        crate::scan::CURRENT_GROUP_TYPE_CODE,
    );
    r.primitive("lastpenalty", LAST_ITEM, crate::scan::LAST_PENALTY_CODE);
    r.primitive("lastkern", LAST_ITEM, crate::scan::LAST_KERN_CODE);
    r.primitive("lastskip", LAST_ITEM, crate::scan::LAST_SKIP_CODE);
    r.primitive("lastnodetype", LAST_ITEM, crate::scan::LAST_NODE_TYPE_CODE);
    r.primitive("inputlineno", LAST_ITEM, crate::scan::INPUT_LINE_NO_CODE);
    r.primitive("badness", LAST_ITEM, crate::scan::BADNESS_CODE);
    r.primitive("eTeXversion", LAST_ITEM, crate::scan::ETEX_VERSION_CODE);
    r.primitive("fontcharwd", LAST_ITEM, crate::scan::FONT_CHAR_WD_CODE);
    r.primitive("fontcharht", LAST_ITEM, crate::scan::FONT_CHAR_HT_CODE);
    r.primitive("fontchardp", LAST_ITEM, crate::scan::FONT_CHAR_DP_CODE);
    r.primitive("fontcharic", LAST_ITEM, crate::scan::FONT_CHAR_IC_CODE);
    r.primitive(
        "parshapelength",
        LAST_ITEM,
        crate::scan::PAR_SHAPE_LENGTH_CODE,
    );
    r.primitive(
        "parshapeindent",
        LAST_ITEM,
        crate::scan::PAR_SHAPE_INDENT_CODE,
    );
    r.primitive(
        "parshapedimen",
        LAST_ITEM,
        crate::scan::PAR_SHAPE_DIMEN_CODE,
    );
    r.primitive("spacefactor", SET_AUX, 0);
    r.primitive("prevdepth", SET_AUX, 1);
    r.primitive("prevgraf", SET_PREV_GRAF, 0);
    r.primitive("deadcycles", SET_PAGE_INT, 0);
    r.primitive("insertpenalties", SET_PAGE_INT, 1);
    r.primitive("interactionmode", SET_PAGE_INT, 2);
    r.primitive("wd", SET_BOX_DIMEN, 0);
    r.primitive("ht", SET_BOX_DIMEN, 1);
    r.primitive("dp", SET_BOX_DIMEN, 2);
    r.primitive("parshape", SET_SHAPE, 0);
    r.primitive("lowercase", CASE_SHIFT, CodeKind::Lc.base());
    r.primitive("uppercase", CASE_SHIFT, CodeKind::Uc.base());

    for (i, name) in INT_PARAM_NAMES.iter().enumerate() {
        r.primitive(name, ASSIGN_INT, i as i32);
    }
    // pdfTeX keeps its old spelling as a second primitive on the same
    // integer (§pdftex: \pdfoptionpdfminorversion).
    r.primitive(
        "pdfoptionpdfminorversion",
        ASSIGN_INT,
        PDF_MINOR_VERSION_CODE as i32,
    );
    for (i, name) in DIMEN_PARAM_NAMES.iter().enumerate() {
        r.primitive(name, ASSIGN_DIMEN, i as i32);
    }
    // The first fifteen glue parameters are ordinary glue, the last three
    // are muglue (§232).
    for (i, name) in GLUE_PARAM_NAMES.iter().take(15).enumerate() {
        r.primitive(name, ASSIGN_GLUE, i as i32);
    }
    for (i, name) in GLUE_PARAM_NAMES.iter().skip(15).enumerate() {
        r.primitive(name, ASSIGN_MU_GLUE, (15 + i) as i32);
    }
    r.primitive("output", ASSIGN_TOKS, OUTPUT_ROUTINE_LOC as i32);
    r.primitive("everypar", ASSIGN_TOKS, EVERY_PAR_LOC as i32);
    r.primitive("everymath", ASSIGN_TOKS, EVERY_MATH_LOC as i32);
    r.primitive("everydisplay", ASSIGN_TOKS, EVERY_DISPLAY_LOC as i32);
    r.primitive("everyhbox", ASSIGN_TOKS, EVERY_HBOX_LOC as i32);
    r.primitive("everyvbox", ASSIGN_TOKS, EVERY_VBOX_LOC as i32);
    r.primitive("everyjob", ASSIGN_TOKS, EVERY_JOB_LOC as i32);
    r.primitive("everycr", ASSIGN_TOKS, EVERY_CR_LOC as i32);
    r.primitive("errhelp", ASSIGN_TOKS, ERR_HELP_LOC as i32);
    r.primitive("pdfpagesattr", ASSIGN_TOKS, PDF_PAGES_ATTR_LOC as i32);
    r.primitive("pdfpageattr", ASSIGN_TOKS, PDF_PAGE_ATTR_LOC as i32);
    r.primitive(
        "pdfpageresources",
        ASSIGN_TOKS,
        PDF_PAGE_RESOURCES_LOC as i32,
    );
    r.primitive("pdfpkmode", ASSIGN_TOKS, PDF_PK_MODE_LOC as i32);
    r.primitive("everyeof", ASSIGN_TOKS, EVERY_EOF_LOC as i32);
}
