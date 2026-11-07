//! Assignments, definitions and prefixed commands (`tex.web` §1208-1280).

use crate::cmd::*;
use crate::eqtb::*;
use crate::ids::*;
use crate::nodes::BoxContext;
use crate::registry::Registry;
use crate::token::*;
use crate::{TERM_ONLY, Vm};

impl Vm {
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
        let list = self.scan_toks(true, expand);
        let body = TokenList::new(list);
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
            // \futurelet: save the token's complete meaning while
            // looking one token ahead (§1217).
            self.get_token();
            let q_tok = self.cur_tok;
            let q_cs = self.cur_cs;
            let q_cmd = self.cur_cmd;
            let q_chr = self.cur_chr;
            self.get_token();
            self.back_input();
            self.cur_tok = q_tok;
            self.cur_cs = q_cs;
            self.cur_cmd = q_cmd;
            self.cur_chr = q_chr;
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
            CodeKind::Del => 0x7FFF_FFFF,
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
        let payload = self.eqtb.payload(self.cur_cs).clone();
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
        let payload = self.eqtb.payload(self.cur_cs).clone();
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
        let payload = self.eqtb.payload(self.cur_cs).clone();
        let mu = self.cur_cmd == ASSIGN_MU_GLUE;
        let level = if mu {
            crate::scan::ValueLevel::MuGlue
        } else {
            crate::scan::ValueLevel::Glue
        };
        self.scan_optional_equals();
        let spec = self.scan_glue(level);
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
    /// §1208-1280 handler for `REGISTER`.
    fn assign_register(&mut self, _a: i32, global: bool) {
        let kind = match self.cur_chr {
            1 => RegKind::Dimen,
            2 => RegKind::Glue,
            3 => RegKind::MuGlue,
            _ => RegKind::Int,
        };
        self.scan_register_num();
        let n = self.cur_val.int() as u16;
        self.scan_optional_equals();
        match kind {
            RegKind::Int => {
                self.scan_int();
                let v = self.cur_val.int();
                self.assign_int_reg(n, v, global);
            }
            RegKind::Dimen => {
                self.scan_normal_dimen();
                let v = self.cur_val.int();
                self.assign_dimen_reg(n, v, global);
            }
            RegKind::Glue | RegKind::MuGlue => {
                let mu = kind == RegKind::MuGlue;
                let level = if mu {
                    crate::scan::ValueLevel::MuGlue
                } else {
                    crate::scan::ValueLevel::Glue
                };
                let spec = self.scan_glue(level);
                self.assign_glue_reg(n, spec, global, mu);
            }
        }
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
            match self.eqtb.payload(self.cur_cs) {
                Payload::ToksParam(code) => ToksTarget::Param(*code),
                Payload::ToksReg(index) => ToksTarget::Reg(*index),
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
                copied = match self.eqtb.payload(self.cur_cs) {
                    Payload::ToksParam(code) => Some(self.eqtb.toks_par(*code)),
                    Payload::ToksReg(index) => Some(self.eqtb.toks_regs.get(*index)),
                    _ => Some(TokenList::default()),
                };
                done = true;
            }
        }
        if !done {
            self.back_input();
            self.cur_cs = q_cs;
            let list = self.scan_toks(false, false);
            copied = Some(TokenList::new(list));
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
    /// §1208-1280 handler for `DEF_FONT`.
    fn assign_def_font(&mut self, _a: i32, _global: bool) {
        self.new_font()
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
            self.fonts[fi].params[pi] = self.cur_val.int();
        }
    }
    /// §1208-1280 handler for `ASSIGN_FONT_INT`.
    fn assign_assign_font_int(&mut self, _a: i32, _global: bool) {
        // §1279: \hyphenchar / \skewchar.
        let which = self.cur_chr;
        self.scan_font_ident();
        let fi = self.cur_val.font().map(|f| f.0 as usize).unwrap_or(0);
        self.scan_optional_equals();
        self.scan_int();
        let value = self.cur_val.int();
        if which == 0 {
            self.fonts[fi].hyphen_char = value;
        } else {
            self.fonts[fi].skew_char = value;
        }
    }
    /// §1208-1280 handler for `SET_BOX`.
    fn assign_set_box(&mut self, _a: i32, global: bool) {
        self.scan_eight_bit_int();
        let n = self.cur_val.int() as u16;
        self.scan_optional_equals();
        self.scan_box(BoxContext::Register { index: n, global });
    }

    // §1296: \uppercase / \lowercase.
    pub(crate) fn shift_case(&mut self) {
        let kind = match self.eqtb.payload(self.cur_cs) {
            Payload::Code(CodeKind::Lc) => CodeKind::Lc,
            _ => CodeKind::Uc,
        };
        let list = self.scan_toks(false, false);
        let mut out = Vec::with_capacity(list.len());
        for t in list {
            if let Some((cat, c)) = t.as_char() {
                let eq = self.eqtb.code(kind, c);
                if eq != 0 {
                    out.push(Token::char(cat, eq as u8));
                } else {
                    out.push(t);
                }
            } else {
                out.push(t);
            }
        }
        self.back_list(out);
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
    r.assign_handler(REGISTER, Vm::assign_register);
    r.assign_handler(TOKS_REGISTER, Vm::assign_assign_toks);
    r.assign_handler(ASSIGN_TOKS, Vm::assign_assign_toks);
    r.assign_handler(SET_INTERACTION, Vm::assign_set_interaction);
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
    r.primitive("toks", TOKS_REGISTER, 0);
    r.primitive("skipdef", SHORTHAND_DEF, 4);
    r.primitive("muskipdef", SHORTHAND_DEF, 5);
    r.primitive("currentgrouplevel", LAST_ITEM, 1);
    r.primitive("currentgrouptype", LAST_ITEM, 2);
    r.primitive("lowercase", CASE_SHIFT, CodeKind::Lc.base());
    r.primitive("uppercase", CASE_SHIFT, CodeKind::Uc.base());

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
        "lastlinefit",
    ];
    for (i, name) in int_names.iter().enumerate() {
        r.primitive(name, ASSIGN_INT, i as i32);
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
        r.primitive(name, ASSIGN_DIMEN, i as i32);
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
    ];
    for (i, name) in glue_names.iter().enumerate() {
        r.primitive(name, ASSIGN_GLUE, i as i32);
    }
    let mu_glue_names = ["thinmuskip", "medmuskip", "thickmuskip"];
    for (i, name) in mu_glue_names.iter().enumerate() {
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
}
