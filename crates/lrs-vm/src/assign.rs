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
        let mut global = a >= 4;
        match self.cur_cmd {
            DEF => {
                if self.cur_chr % 2 == 1 && !global && global_defs >= 0 {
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
                let meaning = Meaning::new(ty, Payload::Macro(body));
                self.assign_meaning(cs, meaning, global);
            }
            LET => {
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
            SHORTHAND_DEF => {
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
            DEF_CODE => {
                let kind = match self.eqtb.payload(self.cur_cs) {
                    Payload::Code(k) => *k,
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
            ASSIGN_INT => {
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
            ASSIGN_DIMEN => {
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
            ASSIGN_GLUE | ASSIGN_MU_GLUE => {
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
            REGISTER => {
                let kind = match self.eqtb.payload(self.cur_cs) {
                    Payload::Register(k) => *k,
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
            ADVANCE | MULTIPLY | DIVIDE => {
                self.unimplemented("register arithmetic");
            }
            TOKS_REGISTER | ASSIGN_TOKS => {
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
            SET_FONT => {
                let payload = self.eqtb.payload(self.cur_cs).clone();
                if let Payload::Font(font) = payload {
                    self.eqtb.assign_cur_font(font, global);
                } else {
                    self.unimplemented("font selection");
                }
            }
            DEF_FONT => self.new_font(),
            DEF_FAMILY => {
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
            ASSIGN_FONT_DIMEN => {
                // §1279: \fontdimen<n><font> = <dimen>.
                let loc = self.find_font_dimen(true);
                self.scan_optional_equals();
                self.scan_normal_dimen();
                if let Some((fi, pi)) = loc {
                    self.fonts[fi].params[pi] = self.cur_val.int();
                }
            }
            ASSIGN_FONT_INT => {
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
            SET_BOX => {
                self.scan_eight_bit_int();
                let n = self.cur_val.int() as u16;
                self.scan_optional_equals();
                self.scan_box(BoxContext::Register {
                    index: n,
                    global,
                });
            }
            READ_TO_CS | HYPH_DATA | SET_AUX | SET_PREV_GRAF | SET_PAGE_DIMEN
            | SET_PAGE_INT | SET_BOX_DIMEN | SET_SHAPE => {
                self.unimplemented("this assignment");
            }
            _ => {
                self.unimplemented("this prefixed command");
            }
        }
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
