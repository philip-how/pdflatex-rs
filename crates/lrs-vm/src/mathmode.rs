//! Math mode (`tex.web` §1120-1173, §680-767).
//!
//! The scanner side (`scan_math`, `sub_sup`, classes, styles, choices) and
//! the math-list-to-hlist translator (`mlist_to_hlist`) live together here.
//! The translator is a routine-by-routine port of TeX's first and second
//! passes; decoded variables (`cur_style`, `cur_size`, `cur_mu`) are locals
//! rather than global mutable state, and `new_hlist` is stored on the noad.
//!
//! This is the first M2c slice: fractions, radicals, delimiters, accents,
//! over/under lines, `\vcenter` and display-math finishing are deliberately
//! not implemented yet.  They are either unregistered primitives or produce
//! an explicit unsupported error if a noad reaches the translator.

use crate::arith;
use crate::cmd::*;
use crate::eqtb::*;
use crate::fonts::{CharInfo, LIG_TAG, LIST_TAG};
use crate::ids::{CsId, FontId, NodeId};
use crate::nodes::*;
use crate::registry::Registry;
use crate::token::*;
use crate::Vm;

/// §1150: a math code at or above this value is an active character.
const ACTIVE_MATH_CODE: i32 = 0x8000;
/// §1150: a math code at or above this value uses the current family.
const VAR_CODE: i32 = 0x7000;
/// §1120: `inf_penalty`.
const INF_PENALTY: i32 = 10_000;
/// §1150: font size codes.
const TEXT_SIZE: u8 = 0;
const SCRIPT_SIZE: u8 = 16;
const SCRIPT_SCRIPT_SIZE: u8 = 32;
/// §571: the `stop`/`kern` flag in a lig/kern instruction.
const STOP_FLAG: u8 = 128;
const KERN_FLAG: u8 = 128;

/// §680: the inter-element spacing table, indexed by
/// `(effective_type(left)*8 + effective_type(right))`, with noad classes
/// 0=ord .. 7=inner.  Digits have TeX's meaning: 0 none, 1 conditional
/// thin, 2 thin, 3 conditional medium, 4 conditional thick, `*` impossible.
const MATH_SPACING: [u8; 64] = *b"0234000122*4000133**3**344*0400400*000000234000111*1111112341011";

/// §680: style/size/mu at one point of a math list.
#[derive(Clone, Copy, Debug)]
struct MathCtx {
    style: u8,
    size: u8,
    mu: i32,
}

impl MathCtx {
    fn new(vm: &Vm, style: u8) -> MathCtx {
        // §680: "Set up the values of cur_size and cur_mu".
        let size = if style < SCRIPT_STYLE {
            TEXT_SIZE
        } else {
            16 * ((style - TEXT_STYLE) / 2)
        };
        let mut arith_error = false;
        let quad = vm.math_sy(6, size);
        let mu = arith::x_over_n(quad, 18, &mut arith_error).0;
        MathCtx { style, size, mu }
    }
}

/// §107: `half`, TeX's rounding convention for signed odd integers.
fn half(x: i32) -> i32 {
    if x & 1 != 0 {
        (x + 1) / 2
    } else {
        x / 2
    }
}

/// §680: style for a subscript or a superscript.
fn sub_style(style: u8) -> u8 {
    2 * (style / 4) + SCRIPT_STYLE + 1
}

fn sup_style(style: u8) -> u8 {
    2 * (style / 4) + SCRIPT_STYLE + (style % 2)
}

impl Vm {
    // -----------------------------------------------------------------
    // Math mode entry and exit (§1136-1137, §1173).
    // -----------------------------------------------------------------

    /// `hmode+math_shift` / `mmode+math_shift` (§1136-1137).
    pub(crate) fn math_shift(&mut self) {
        if self.mode.abs() == HMODE {
            self.init_math();
        } else if self.mode.abs() == MMODE && self.eqtb.cur_group == MATH_SHIFT_GROUP {
            self.after_math();
        } else if self.mode == VMODE {
            // §1055: vertical mode backs up and starts a paragraph before
            // retrying; that is M2b's `new_graf`.  Do not loop on error
            // recovery here.
            self.unimplemented("$ starting a paragraph in vertical mode (M2b new_graf)");
            // The backed-up math command cannot be retried until vertical
            // paragraph entry exists. Stop this unsupported path explicitly.
            self.done = true;
            self.fatal = true;
        } else {
            self.off_save_math();
        }
    }

    // §1137: init_math.
    fn init_math(&mut self) {
        self.get_token();
        if self.cur_cmd == MATH_SHIFT && self.mode > 0 {
            // Display math finishing needs M2b's paragraph builder
            // (`new_graf`, `line_break`) to measure the interrupted
            // paragraph.  Do not fake a display box.
            self.unimplemented("display math ($$...$$) needs M2b paragraph building");
            return;
        }
        self.back_input();
        self.push_math(MATH_SHIFT_GROUP);
        self.eqtb.assign_int_par(CUR_FAM_CODE, -1, false);
        let every = self.eqtb.toks_par(EVERY_MATH_LOC);
        if !every.is_empty() {
            self.begin_token_list(every, EVERY_MATH_TEXT);
        }
    }

    // §1136: push_math.
    pub(crate) fn push_math(&mut self, group: u8) {
        self.push_nest();
        self.mode = -MMODE;
        self.cur_list.mode = self.mode;
        self.cur_list.incompleat_noad = None;
        self.cur_list.math_target = None;
        self.new_save_level(group);
    }

    // §1173: after_math.
    fn after_math(&mut self) {
        let m = self.mode;
        let danger = self.check_math_fonts();
        let p = self.fin_mlist(None);
        let _ = danger;
        if m < 0 {
            self.finish_math_in_text(p);
        } else {
            self.unimplemented("display math ($$...$$) needs M2b paragraph building");
        }
    }

    /// §1173: the font checks that delete a formula with insufficient symbol
    /// or extension font parameters.
    fn check_math_fonts(&mut self) -> bool {
        let bad_symbols = [TEXT_SIZE, SCRIPT_SIZE, SCRIPT_SCRIPT_SIZE]
            .iter()
            .any(|size| self.font(self.math_font_at(2, *size)).params.len() < 22);
        let bad_extensions = [TEXT_SIZE, SCRIPT_SIZE, SCRIPT_SCRIPT_SIZE]
            .iter()
            .any(|size| self.font(self.math_font_at(3, *size)).params.len() < 13);
        if bad_symbols {
            self.print_err("Math formula deleted: Insufficient symbol fonts");
            self.help(&[
                "Sorry, but I can't typeset math unless \\textfont 2",
                "and \\scriptfont 2 and \\scriptscriptfont 2 have all",
                "the \\fontdimen values needed in math symbol fonts.",
            ]);
            self.error();
            self.flush_math();
            true
        } else if bad_extensions {
            self.print_err("Math formula deleted: Insufficient extension fonts");
            self.help(&[
                "Sorry, but I can't typeset math unless \\textfont 3",
                "and \\scriptfont 3 and \\scriptscriptfont 3 have all",
                "the \\fontdimen values needed in math extension fonts.",
            ]);
            self.error();
            self.flush_math();
            true
        } else {
            false
        }
    }

    /// §1173: `flush_math`.
    fn flush_math(&mut self) {
        let head = self.cur_list.head.take();
        self.cur_list.tail = None;
        self.nodes.flush_node_list(head);
        let inc = self.cur_list.incompleat_noad.take();
        self.nodes.flush_node_list(inc);
    }

    /// §1173: `fin_mlist`.  The optional `p` is a right noad supplied by
    /// `\right` (not implemented in this slice).
    fn fin_mlist(&mut self, p: Option<NodeId>) -> Option<NodeId> {
        let inc = self.cur_list.incompleat_noad.take();
        if let Some(frac) = inc {
            // Compleat the incompleat noad (§1173).
            let denominator = self.cur_list.head.take();
            self.cur_list.tail = None;
            if let Some(Node::Noad(n)) = self.nodes.get_mut(frac) {
                n.subscr = MathField::SubMlist(denominator);
            }
            if p.is_some() {
                self.unimplemented("\\left delimiters around fractions");
            }
            self.pop_nest();
            return Some(frac);
        }
        let tail = self.cur_list.tail;
        let mut head = self.cur_list.head.take();
        self.cur_list.tail = None;
        if let Some(p) = p {
            match tail {
                Some(t) => self.nodes.set_link(t, Some(p)),
                None => head = Some(p),
            }
        }
        self.pop_nest();
        head
    }

    /// §1173: finish an inline formula in the enclosing hlist.
    fn finish_math_in_text(&mut self, p: Option<NodeId>) {
        let surround = self.eqtb.dimen_par(MATH_SURROUND_CODE);
        let before = self.nodes.alloc(Node::Math {
            subtype: 0,
            width: surround,
        });
        self.tail_append(before);
        let penalties = self.mode > 0;
        let list = self.mlist_to_hlist(p, TEXT_STYLE, penalties);
        self.append_math_list(list);
        let after = self.nodes.alloc(Node::Math {
            subtype: 1,
            width: surround,
        });
        self.tail_append(after);
        self.cur_list.space_factor = 1000;
        self.unsave();
    }

    /// §1137/§1055: `off_save` for a missing or extra math shift, following
    /// `insert_dollar_sign`'s observable steps: put the offending token
    /// back, then insert a math shift marked as inserted.  Full wrong-mode
    /// group recovery is outside this slice.
    pub(crate) fn off_save_math(&mut self) {
        // insert_dollar_sign (§1055): `back_input; cur_tok:=math_shift_token`;
        // the offending token is rescanned after the inserted `$`.
        self.back_input();
        self.print_err("Missing $ inserted");
        self.help(&[
            "I've inserted a begin-math/end-math symbol since I think",
            "you left one out. Proceed, with fingers crossed.",
        ]);
        self.cur_tok = Token::math_shift();
        self.back_input();
        if self.cur_input().state == crate::LexState::TokenList {
            self.cur_input_mut().index = INSERTED;
        }
        self.error();
    }

    // -----------------------------------------------------------------
    // Math scanning (§1120-1173).
    // -----------------------------------------------------------------

    /// §1120: `math_comp` for the eight class primitives.
    pub(crate) fn math_comp(&mut self) {
        if self.mode.abs() != MMODE {
            self.off_save_math();
            return;
        }
        let kind = self.cur_chr as u8;
        let n = self.new_noad(kind);
        self.tail_append(n);
        self.scan_math(MathTarget::Field {
            noad: n,
            field: NoadField::Nucleus,
        });
    }

    /// §1120: `math_limit_switch`.
    pub(crate) fn math_limit_switch(&mut self) {
        if self.mode.abs() != MMODE {
            self.off_save_math();
            return;
        }
        let subtype = self.cur_chr as u8;
        if let Some(tail) = self.cur_list.tail {
            let is_op = matches!(self.nodes.get(tail), Some(Node::Noad(n)) if n.kind == OP_NOAD);
            if is_op {
                if let Some(Node::Noad(n)) = self.nodes.get_mut(tail) {
                    n.subtype = subtype;
                }
                return;
            }
        }
        self.print_err("Limit controls must follow a math operator");
        self.help(&["I'm ignoring this misplaced \\limits or \\nolimits command."]);
        self.error();
    }

    /// §1120: `\displaystyle` and friends.
    pub(crate) fn math_style(&mut self) {
        if self.mode.abs() != MMODE {
            self.off_save_math();
            return;
        }
        let subtype = self.cur_chr as u8;
        let n = self.nodes.alloc(Node::Style { subtype });
        self.tail_append(n);
    }

    /// §1120: `\nonscript`.
    pub(crate) fn non_script(&mut self) {
        if self.mode.abs() != MMODE {
            self.off_save_math();
            return;
        }
        let n = self.nodes.alloc(Node::Glue {
            spec: GlueSpec::default(),
            subtype: COND_MATH_GLUE,
            leader: None,
        });
        self.tail_append(n);
    }

    /// §1120: `append_choices` for `\mathchoice`.
    pub(crate) fn append_choices(&mut self) {
        if self.mode.abs() != MMODE {
            self.off_save_math();
            return;
        }
        let n = self.new_choice();
        self.tail_append(n);
        self.push_math(MATH_CHOICE_GROUP);
        self.cur_list.math_target = Some(MathTarget::Choice { noad: n, stage: 0 });
        self.scan_left_brace();
    }

    /// §1120: `sub_sup`.
    pub(crate) fn sub_sup(&mut self) {
        if self.mode.abs() != MMODE {
            self.off_save_math();
            return;
        }
        let field = if self.cur_cmd == SUP_MARK {
            NoadField::Sup
        } else {
            NoadField::Sub
        };
        let mut target = None;
        let mut double = false;
        if let Some(tail) = self.cur_list.tail {
            if let Some(Node::Noad(n)) = self.nodes.get(tail) {
                if n.kind < LEFT_NOAD {
                    if n.field(field).is_empty() {
                        target = Some((tail, field));
                    } else {
                        double = true;
                    }
                }
            }
        }
        if target.is_none() {
            if double {
                if field == NoadField::Sup {
                    self.print_err("Double superscript");
                    self.help(&["I treat `x^1^2' essentially like `x^1{}^2'."]);
                } else {
                    self.print_err("Double subscript");
                    self.help(&["I treat `x_1_2' essentially like `x_1{}_2'."]);
                }
                self.error();
            }
            let n = self.new_noad(ORD_NOAD);
            self.tail_append(n);
            target = Some((n, field));
        }
        let (noad, field) = target.expect("sub_sup target");
        self.scan_math(MathTarget::Field { noad, field });
    }

    /// §1120: `\char` in math mode.
    pub(crate) fn math_char_num(&mut self) {
        if self.mode.abs() != MMODE {
            self.off_save_math();
            return;
        }
        self.scan_char_num();
        // §1120: `cur_chr:=cur_val`, so an active math code expands the
        // character that was actually scanned.
        self.cur_chr = self.cur_val.int();
        let c = self.eqtb.math_code(self.cur_chr as u8);
        self.set_math_char(c);
    }

    /// §1120: `\mathchar`.
    pub(crate) fn math_char_given(&mut self) {
        if self.mode.abs() != MMODE {
            self.off_save_math();
            return;
        }
        self.scan_fifteen_bit_int();
        let c = self.cur_val.int();
        self.set_math_char(c);
    }

    /// §1120: a character token in math mode.
    pub(crate) fn math_character(&mut self) {
        let c = self.eqtb.math_code(self.cur_chr as u8);
        self.set_math_char(c);
    }

    /// §1120: `\delimiter`'s math-code part.
    pub(crate) fn math_delimiter_code(&mut self) {
        if self.mode.abs() != MMODE {
            self.off_save_math();
            return;
        }
        self.scan_twenty_seven_bit_int();
        let c = self.cur_val.int() / 0x1000;
        self.set_math_char(c);
    }

    /// §1120: `\mathchar` from a token list (the `math_given` meaning).
    pub(crate) fn math_char_token(&mut self) {
        if self.mode.abs() != MMODE {
            self.off_save_math();
            return;
        }
        let c = self.cur_chr;
        self.set_math_char(c);
    }

    /// §1150: `set_math_char`.
    pub(crate) fn set_math_char(&mut self, c: i32) {
        if c >= ACTIVE_MATH_CODE {
            self.math_active_char();
            return;
        }
        let (fam, class) = self.math_char_fields(c);
        let kind = if c >= VAR_CODE {
            ORD_NOAD
        } else {
            ORD_NOAD + class
        };
        let n = self.new_noad(kind);
        if let Some(Node::Noad(noad)) = self.nodes.get_mut(n) {
            noad.nucleus = MathField::MathChar {
                fam,
                character: (c & 0xFF) as u8,
            };
        }
        self.tail_append(n);
    }

    /// §1150: family and class of a math code.
    fn math_char_fields(&self, c: i32) -> (u8, u8) {
        let fam_in_range = {
            let fam = self.eqtb.int_par(CUR_FAM_CODE);
            (0..16).contains(&fam)
        };
        let fam = if c >= VAR_CODE && fam_in_range {
            self.eqtb.int_par(CUR_FAM_CODE) as u8
        } else {
            ((c / 256) % 16) as u8
        };
        let class = if c >= VAR_CODE {
            0
        } else {
            ((c / 0x1000) % 8) as u8
        };
        (fam, class)
    }

    /// §1150: treat `cur_chr` as an active character; the meaning replaces
    /// the token and the scanner restarts.
    fn math_active_char(&mut self) {
        // §1150: `cur_cs:=cur_chr+active_base`, then take the meaning and
        // expand it.  `cur_cs` is what `macro_call` uses to find the body.
        self.cur_cs = CsId((ACTIVE_BASE + self.cur_chr as usize) as u32);
        self.cur_cmd = self.eqtb.eq_type(self.cur_cs.0 as usize);
        self.cur_chr = self.eqtb.equiv(self.cur_cs.0 as usize);
        self.x_token();
        self.back_input();
    }

    /// §1150: `scan_math`.  The field is either filled directly or, for a
    /// braced subformula, by the matching `math_group` close.
    pub(crate) fn scan_math(&mut self, target: MathTarget) {
        'restart: loop {
            // Get the next non-blank non-relax token.
            loop {
                self.get_x_token();
                if self.cur_cmd != SPACER && self.cur_cmd != RELAX {
                    break;
                }
            }
            // `reswitch` (§1150): `char_num` changes the current command to
            // `char_given` and re-enters the switch without fetching again.
            let c = 'reswitch: loop {
                match self.cur_cmd {
                    LETTER | OTHER_CHAR | CHAR_GIVEN => {
                        let c = self.eqtb.math_code(self.cur_chr as u8);
                        if c == ACTIVE_MATH_CODE {
                            self.math_active_char();
                            continue 'restart;
                        }
                        break 'reswitch c;
                    }
                    CHAR_NUM => {
                        self.scan_char_num();
                        self.cur_chr = self.cur_val.int();
                        self.cur_cmd = CHAR_GIVEN;
                        continue 'reswitch;
                    }
                    MATH_CHAR_NUM => {
                        self.scan_fifteen_bit_int();
                        break 'reswitch self.cur_val.int();
                    }
                    MATH_GIVEN => break 'reswitch self.cur_chr,
                    DELIM_NUM => {
                        self.scan_twenty_seven_bit_int();
                        break 'reswitch self.cur_val.int() / 0x1000;
                    }
                    _ => {
                        self.back_input();
                        self.scan_left_brace();
                        self.push_math(MATH_GROUP);
                        self.cur_list.math_target = Some(target);
                        return;
                    }
                }
            };
            let (fam, _class) = self.math_char_fields(c);
            let field = MathField::MathChar {
                fam,
                character: (c & 0xFF) as u8,
            };
            if let MathTarget::Field { noad, field: which } = target {
                if let Some(Node::Noad(n)) = self.nodes.get_mut(noad) {
                    *n.field_mut(which) = field;
                }
            }
            return;
        }
    }

    /// §1173: `math_group` at `}`.
    pub(crate) fn finish_math_group(&mut self) {
        self.unsave();
        let target = self.cur_list.math_target.take();
        let p = self.fin_mlist(None);
        let Some(MathTarget::Field { noad, field }) = target else {
            // A math group always has a field target; if not, preserve the
            // list rather than silently dropping it.
            if let Some(head) = p {
                self.nodes.flush_node_list(Some(head));
            }
            return;
        };
        let value = self.math_group_field(noad, p);
        if let Some(Node::Noad(n)) = self.nodes.get_mut(noad) {
            *n.field_mut(field) = value;
        }
    }

    /// §1173: the single-Ord simplification for a braced subformula.
    fn math_group_field(&mut self, _target: NodeId, p: Option<NodeId>) -> MathField {
        if let Some(id) = p {
            if self.nodes.link(id).is_none() {
                if let Some(Node::Noad(n)) = self.nodes.get(id) {
                    if n.kind == ORD_NOAD && n.subscr.is_empty() && n.supscr.is_empty() {
                        let value = n.nucleus.clone();
                        self.nodes.free_node(id);
                        return value;
                    }
                }
            }
            MathField::SubMlist(Some(id))
        } else {
            MathField::SubMlist(None)
        }
    }

    /// §1173: `build_choices` at `}`.
    pub(crate) fn build_choices(&mut self) {
        self.unsave();
        let target = self.cur_list.math_target.take();
        let p = self.fin_mlist(None);
        let Some(MathTarget::Choice { noad, stage }) = target else {
            if let Some(head) = p {
                self.nodes.flush_node_list(Some(head));
            }
            return;
        };
        if let Some(Node::Choice {
            display,
            text,
            script,
            script_script,
        }) = self.nodes.get_mut(noad)
        {
            match stage {
                0 => *display = p,
                1 => *text = p,
                2 => *script = p,
                _ => *script_script = p,
            }
        }
        if stage < 3 {
            self.push_math(MATH_CHOICE_GROUP);
            self.cur_list.math_target = Some(MathTarget::Choice {
                noad,
                stage: stage + 1,
            });
            self.scan_left_brace();
        }
    }

    // -----------------------------------------------------------------
    // Font helpers and math construction (§680).
    // -----------------------------------------------------------------

    fn new_noad(&mut self, kind: u8) -> NodeId {
        self.nodes.alloc(Node::Noad(NoadNode::new(kind)))
    }

    fn new_choice(&mut self) -> NodeId {
        self.nodes.alloc(Node::Choice {
            display: None,
            text: None,
            script: None,
            script_script: None,
        })
    }

    /// §680: `fam_fnt`.
    fn math_font_at(&self, fam: u8, size: u8) -> FontId {
        let sub = match size {
            TEXT_SIZE => FontSub::Text,
            SCRIPT_SIZE => FontSub::Script,
            _ => FontSub::ScriptScript,
        };
        self.eqtb.math_font(sub, fam as u16)
    }

    /// §680: a math-symbol font parameter (`mathsy`), family 2.
    fn math_sy(&self, n: i32, size: u8) -> i32 {
        self.font_param(self.math_font_at(2, size), n).unwrap_or(0)
    }

    /// §680: a math-extension font parameter (`mathex`), family 3.
    fn math_ex(&self, n: i32, size: u8) -> i32 {
        self.font_param(self.math_font_at(3, size), n).unwrap_or(0)
    }

    fn default_rule_thickness(&self, size: u8) -> i32 {
        self.math_ex(8, size)
    }

    fn axis_height(&self, size: u8) -> i32 {
        self.math_sy(22, size)
    }

    fn math_x_height(&self, size: u8) -> i32 {
        self.math_sy(5, size)
    }

    /// §680: `fetch`.
    fn fetch(&mut self, field: &MathField, ctx: MathCtx) -> Option<(FontId, u8, CharInfo)> {
        let (fam, character) = field.math_char()?;
        let f = self.math_font_at(fam, ctx.size);
        if f == FontId::NULL {
            self.print_err("");
            self.print_size(ctx.size);
            self.print_char(b' ' as i32);
            self.print_int(fam as i32);
            self.print_str(" is undefined (character ");
            self.print_char(character as i32);
            self.print_char(b')' as i32);
            self.help(&[
                "Somewhere in the math formula just ended, you used the",
                "stated character from an undefined font family. For example,",
                "plain TeX doesn't allow \\it or \\sl in subscripts. Proceed,",
                "and I'll try to forget that I needed that character.",
            ]);
            self.error();
            return None;
        }
        if self.font(f).char_exists(character) {
            Some((f, character, self.font(f).char_info(character)))
        } else {
            self.char_warning(f, character);
            None
        }
    }

    /// §680: `char_warning`.
    pub(crate) fn char_warning(&mut self, f: FontId, c: u8) {
        if self.eqtb.int_par(TRACING_LOST_CHARS_CODE) > 0 {
            self.begin_diagnostic();
            self.print_nl("Missing character: There is no ");
            self.print_char(c as i32);
            self.print_str(" in font ");
            let name = self.font(f).name.clone();
            self.slow_print(&name);
            self.print_char(b'!' as i32);
            self.end_diagnostic(false);
        }
    }

    /// §457: `print_size`.
    fn print_size(&mut self, size: u8) {
        self.print_esc(match size {
            TEXT_SIZE => "textfont",
            SCRIPT_SIZE => "scriptfont",
            _ => "scriptscriptfont",
        });
    }

    /// §680: `new_character`.
    fn new_character(&mut self, f: FontId, c: u8) -> Option<NodeId> {
        if self.font(f).char_exists(c) {
            Some(self.nodes.alloc(Node::Char {
                font: f,
                character: c,
            }))
        } else {
            self.char_warning(f, c);
            None
        }
    }

    fn set_shift(&mut self, id: NodeId, amount: i32) {
        match self.nodes.get_mut(id) {
            Some(Node::HList(b)) | Some(Node::VList(b)) => b.shift = amount,
            Some(Node::Unset(u)) => u.shift = amount,
            _ => {}
        }
    }

    /// §680: `math_glue`.
    fn math_glue(&self, spec: GlueSpec, m: i32) -> GlueSpec {
        let mut arith_error = false;
        let (mut n, mut f) = arith::x_over_n(m, 0x10000, &mut arith_error);
        if f < 0 {
            n -= 1;
            f += 0x10000;
        }
        let mu_mult = |v: i32| -> i32 {
            let mut err = false;
            arith::nx_plus_y(n, v, arith::xn_over_d(v, f, 0x10000, &mut err).0, &mut err)
        };
        GlueSpec {
            width: mu_mult(spec.width),
            stretch: if spec.stretch_order == 0 {
                mu_mult(spec.stretch)
            } else {
                spec.stretch
            },
            shrink: if spec.shrink_order == 0 {
                mu_mult(spec.shrink)
            } else {
                spec.shrink
            },
            stretch_order: spec.stretch_order,
            shrink_order: spec.shrink_order,
        }
    }

    /// §680: `new_kern`.
    fn new_kern(&mut self, width: i32, subtype: u8) -> NodeId {
        self.nodes.alloc(Node::Kern { width, subtype })
    }

    /// §680: `clean_box`.
    fn clean_box(&mut self, field: MathField, s: u8) -> NodeId {
        let list = match field {
            MathField::Empty => {
                let b = self.nodes.alloc(Node::HList(BoxNode::empty(0)));
                return b;
            }
            MathField::SubBox(id) => Some(id),
            MathField::MathChar { .. } | MathField::MathTextChar { .. } => {
                let n = self.new_noad(ORD_NOAD);
                if let Some(Node::Noad(noad)) = self.nodes.get_mut(n) {
                    noad.nucleus = field;
                }
                self.mlist_to_hlist(Some(n), s, false)
            }
            MathField::SubMlist(inner) => self.mlist_to_hlist(inner, s, false),
        };
        self.clean_box_found(list)
    }

    fn clean_box_found(&mut self, list: Option<NodeId>) -> NodeId {
        let x = match list {
            None => self.hpack(None, 0, PackMode::Additional),
            Some(id) => {
                let first_is_char = matches!(self.nodes.get(id), Some(Node::Char { .. }));
                if first_is_char {
                    self.hpack(Some(id), 0, PackMode::Additional)
                } else if self.nodes.link(id).is_none() {
                    let clean = matches!(
                        self.nodes.get(id),
                        Some(Node::HList(b)) | Some(Node::VList(b)) if b.shift == 0
                    );
                    if clean {
                        id
                    } else {
                        self.hpack(Some(id), 0, PackMode::Additional)
                    }
                } else {
                    self.hpack(Some(id), 0, PackMode::Additional)
                }
            }
        };
        // §680: "Simplify a trivial box": drop an unneeded italic-correction
        // kern after a lone character.
        if let Some(Node::HList(b)) = self.nodes.get(x).cloned() {
            if let Some(q) = b.list {
                if matches!(self.nodes.get(q), Some(Node::Char { .. })) {
                    if let Some(r) = self.nodes.link(q) {
                        if self.nodes.link(r).is_none()
                            && matches!(self.nodes.get(r), Some(Node::Kern { .. }))
                        {
                            self.nodes.free_node(r);
                            self.nodes.set_link(q, None);
                        }
                    }
                }
            }
        }
        x
    }

    /// §680: `rebox`.
    fn rebox(&mut self, b: NodeId, w: i32) -> NodeId {
        let width = match self.nodes.get(b) {
            Some(Node::HList(x)) | Some(Node::VList(x)) => x.width,
            _ => 0,
        };
        let list = match self.nodes.get(b) {
            Some(Node::HList(x)) | Some(Node::VList(x)) => x.list,
            _ => None,
        };
        if width == w || list.is_none() {
            if let Some(Node::HList(x)) | Some(Node::VList(x)) = self.nodes.get_mut(b) {
                x.width = w;
            }
            return b;
        }
        let mut b = b;
        if matches!(self.nodes.get(b), Some(Node::VList(_))) {
            b = self.hpack(Some(b), 0, PackMode::Additional);
        }
        let p = match self.nodes.get(b) {
            Some(Node::HList(x)) => x.list,
            _ => None,
        };
        if let Some(p) = p {
            if matches!(self.nodes.get(p), Some(Node::Char { .. })) && self.nodes.link(p).is_none()
            {
                let v = match self.nodes.get(p) {
                    Some(Node::Char { font, character }) => self.font(*font).char_width(*character),
                    _ => 0,
                };
                if v != width {
                    let k = self.new_kern(width - v, NORMAL);
                    self.nodes.set_link(p, Some(k));
                }
            }
        }
        // Free the old box wrapper but keep its list.
        let inner = match self.nodes.get(b) {
            Some(Node::HList(x)) | Some(Node::VList(x)) => x.list,
            _ => None,
        };
        if matches!(self.nodes.get(b), Some(Node::HList(_))) {
            self.nodes.free_node(b);
        }
        let ss = GlueSpec {
            width: 0,
            stretch: 65536,
            shrink: 65536,
            stretch_order: 1,
            shrink_order: 1,
        };
        let left = self.nodes.alloc(Node::Glue {
            spec: ss,
            subtype: NORMAL,
            leader: None,
        });
        self.nodes.set_link(left, inner);
        let mut tail = left;
        while let Some(next) = self.nodes.link(tail) {
            tail = next;
        }
        let right = self.nodes.alloc(Node::Glue {
            spec: ss,
            subtype: NORMAL,
            leader: None,
        });
        self.nodes.set_link(tail, Some(right));
        self.hpack(Some(left), w, PackMode::Exactly)
    }

    /// §680: `make_over` (not reachable until overlines are scanned).
    fn make_over(&mut self, _q: NodeId, _ctx: MathCtx) {
        self.unimplemented("\\overline");
    }

    /// §680: `make_under` (not reachable until underlines are scanned).
    fn make_under(&mut self, _q: NodeId, _ctx: MathCtx) {
        self.unimplemented("\\underline");
    }

    /// §680: `make_vcenter` (not reachable until `\vcenter` is scanned).
    fn make_vcenter(&mut self, _q: NodeId, _ctx: MathCtx) {
        self.unimplemented("\\vcenter");
    }

    /// §680: `make_radical` (not reachable until radicals are scanned).
    fn make_radical(&mut self, _q: NodeId, _ctx: MathCtx) {
        self.unimplemented("\\radical");
    }

    /// §680: `make_fraction` (not reachable until fractions are scanned).
    fn make_fraction(&mut self, _q: NodeId, _ctx: MathCtx) {
        self.unimplemented("\\over/\\above fractions");
    }

    /// §680: `make_op`.
    fn make_op(&mut self, q: NodeId, ctx: MathCtx) -> i32 {
        let mut subtype = match self.nodes.get(q) {
            Some(Node::Noad(n)) => n.subtype,
            _ => NOAD_NORMAL,
        };
        if subtype == NOAD_NORMAL && ctx.style < TEXT_STYLE {
            subtype = NOAD_LIMITS;
            if let Some(Node::Noad(n)) = self.nodes.get_mut(q) {
                n.subtype = NOAD_LIMITS;
            }
        }
        let nucleus = match self.nodes.get(q) {
            Some(Node::Noad(n)) => n.nucleus.clone(),
            _ => MathField::Empty,
        };
        let has_sub = !self.field_empty(q, NoadField::Sub);
        let has_sup = !self.field_empty(q, NoadField::Sup);
        let mut delta = 0;
        if let Some((fam, mut character)) = nucleus.math_char() {
            let f = self.math_font_at(fam, ctx.size);
            if f != FontId::NULL && self.font(f).char_exists(character) {
                let mut info = self.font(f).char_info(character);
                if ctx.style < TEXT_STYLE && info.tag == LIST_TAG {
                    let large = info.remainder;
                    if self.font(f).char_exists(large) {
                        character = large;
                        info = self.font(f).char_info(large);
                        if let Some(Node::Noad(n)) = self.nodes.get_mut(q) {
                            if let MathField::MathChar { character, .. } = &mut n.nucleus {
                                *character = large;
                            }
                        }
                    }
                }
                delta = self.font(f).char_italic(character);
                let _ = info;
                let x = self.clean_box(MathField::MathChar { fam, character }, ctx.style);
                if !self.field_empty(q, NoadField::Sub) && subtype != NOAD_LIMITS {
                    if let Some(Node::HList(b)) | Some(Node::VList(b)) = self.nodes.get_mut(x) {
                        b.width -= delta;
                    }
                }
                let h = match self.nodes.get(x) {
                    Some(Node::HList(b)) | Some(Node::VList(b)) => b.height,
                    _ => 0,
                };
                let d = match self.nodes.get(x) {
                    Some(Node::HList(b)) | Some(Node::VList(b)) => b.depth,
                    _ => 0,
                };
                self.set_shift(x, half(h - d) - self.axis_height(ctx.size));
                self.set_field(q, NoadField::Nucleus, MathField::SubBox(x));
            } else {
                let empty = self.clean_box(MathField::Empty, ctx.style);
                self.set_field(q, NoadField::Nucleus, MathField::SubBox(empty));
            }
        }
        if subtype == NOAD_LIMITS {
            self.make_limits(q, ctx, delta, has_sup, has_sub);
        }
        delta
    }

    fn field_empty(&self, q: NodeId, field: NoadField) -> bool {
        match self.nodes.get(q) {
            Some(Node::Noad(n)) => n.field(field).is_empty(),
            _ => true,
        }
    }

    fn set_field(&mut self, q: NodeId, field: NoadField, value: MathField) {
        if let Some(Node::Noad(n)) = self.nodes.get_mut(q) {
            *n.field_mut(field) = value;
        }
    }

    fn take_field(&mut self, q: NodeId, field: NoadField) -> MathField {
        match self.nodes.get_mut(q) {
            Some(Node::Noad(n)) => std::mem::replace(n.field_mut(field), MathField::Empty),
            _ => MathField::Empty,
        }
    }

    /// §680: `make_op`'s displayed-limits construction.
    fn make_limits(&mut self, q: NodeId, ctx: MathCtx, delta: i32, has_sup: bool, has_sub: bool) {
        let sup = if has_sup {
            self.take_field(q, NoadField::Sup)
        } else {
            MathField::Empty
        };
        let sub = if has_sub {
            self.take_field(q, NoadField::Sub)
        } else {
            MathField::Empty
        };
        let nucleus = self.take_field(q, NoadField::Nucleus);
        let mut x = self.clean_box(sup, sup_style(ctx.style));
        let mut y = self.clean_box(nucleus, ctx.style);
        let mut z = self.clean_box(sub, sub_style(ctx.style));
        let mut w = box_width(self, y);
        w = w.max(box_width(self, x));
        w = w.max(box_width(self, z));
        x = self.rebox(x, w);
        y = self.rebox(y, w);
        z = self.rebox(z, w);
        self.set_shift(x, half(delta));
        self.set_shift(z, -half(delta));
        let mut height = box_height(self, y);
        let mut depth = box_depth(self, y);
        let mut list = Some(y);
        if has_sup {
            let shift_up =
                (self.math_ex(11, ctx.size) - box_depth(self, x)).max(self.math_ex(9, ctx.size));
            let k1 = self.new_kern(shift_up, NORMAL);
            self.nodes.set_link(k1, Some(y));
            self.nodes.set_link(x, Some(k1));
            let k5 = self.new_kern(self.math_ex(13, ctx.size), NORMAL);
            self.nodes.set_link(k5, Some(x));
            list = Some(k5);
            height +=
                self.math_ex(13, ctx.size) + box_height(self, x) + box_depth(self, x) + shift_up;
        } else {
            self.nodes.free_node(x);
        }
        if has_sub {
            let shift_down =
                (self.math_ex(12, ctx.size) - box_height(self, z)).max(self.math_ex(10, ctx.size));
            let mut tail = list.expect("limits list");
            while let Some(next) = self.nodes.link(tail) {
                tail = next;
            }
            let k2 = self.new_kern(shift_down, NORMAL);
            self.nodes.set_link(tail, Some(k2));
            self.nodes.set_link(k2, Some(z));
            let k5 = self.new_kern(self.math_ex(13, ctx.size), NORMAL);
            self.nodes.set_link(z, Some(k5));
            depth +=
                self.math_ex(13, ctx.size) + box_height(self, z) + box_depth(self, z) + shift_down;
        } else {
            self.nodes.free_node(z);
        }
        let mut b = BoxNode::empty(w);
        b.height = height;
        b.depth = depth;
        b.list = list;
        let v = self.nodes.alloc(Node::VList(b));
        self.set_field(q, NoadField::Nucleus, MathField::Empty);
        if let Some(Node::Noad(n)) = self.nodes.get_mut(q) {
            n.new_hlist = Some(v);
        }
    }

    /// §680: `make_ord`'s ligature/kern program.
    fn make_ord(&mut self, q: NodeId, ctx: MathCtx) {
        let noad = match self.nodes.get(q) {
            Some(Node::Noad(n)) => n,
            _ => return,
        };
        // §680: the pair is considered only while `nucleus(q)` is a plain
        // `math_char` (a `math_text_char` has already been marked).
        let (fam, character) = match noad.nucleus {
            MathField::MathChar { fam, character } => (fam, character),
            _ => return,
        };
        if !self.field_empty(q, NoadField::Sub) || !self.field_empty(q, NoadField::Sup) {
            return;
        }
        let Some(p) = self.nodes.link(q) else { return };
        let p_char = match self.nodes.get(p) {
            Some(Node::Noad(n)) if (ORD_NOAD..=PUNCT_NOAD).contains(&n.kind) => {
                match n.nucleus {
                    MathField::MathChar {
                        fam: pfam,
                        character: pch,
                    } if pfam == fam => pch,
                    _ => return,
                }
            }
            _ => return,
        };
        // §680: mark the first character as `math_text_char` as soon as the
        // adjacent-noad condition holds, before checking whether this font
        // actually has a ligature/kern program.  That suppresses the italic
        // correction in mid-word text fonts even when no program matches.
        self.set_field(
            q,
            NoadField::Nucleus,
            MathField::MathTextChar { fam, character },
        );
        let field = match self.nodes.get(q) {
            Some(Node::Noad(n)) => n.nucleus.clone(),
            _ => return,
        };
        let (f, _c, info) = match self.fetch(&field, ctx) {
            Some(v) => v,
            None => {
                // fetch (§680) forgets an unavailable character, so nucleus
                // conversion must not diagnose that same character again.
                self.set_field(q, NoadField::Nucleus, MathField::Empty);
                return;
            }
        };
        if info.tag != LIG_TAG {
            return;
        }
        // §680: `a:=lig_kern_start`; if the first instruction relocates the
        // program (`skip_byte>stop_flag`), restart at
        // `256*op_byte+remainder` relative to `lig_kern_base` (§571).
        let mut a = info.remainder as usize;
        match self.font(f).lig_kern.get(a) {
            Some(first) => {
                if let Some(restart) = first.restart_index() {
                    a = restart;
                }
            }
            None => return,
        }
        loop {
            let Some(ins) = self.font(f).lig_kern.get(a).copied() else {
                return;
            };
            if ins.next_char == p_char && ins.skip_byte <= STOP_FLAG {
                if ins.op_byte >= KERN_FLAG {
                    // §571: in a kern step the value is
                    // `kern[256*(op_byte-128)+remainder]`.
                    let idx = ins.kern_index().expect("kern instruction");
                    let width = self.font(f).kern.get(idx).copied().unwrap_or(0);
                    let k = self.new_kern(width, NORMAL);
                    let after = self.nodes.link(q);
                    self.nodes.set_link(q, Some(k));
                    self.nodes.set_link(k, after);
                    return;
                }
                match ins.op_byte {
                    1 | 5 => self.set_math_field_char(q, ins.remainder),
                    2 | 6 => self.set_math_field_char(p, ins.remainder),
                    3 | 7 | 11 => {
                        let r = self.new_noad(ORD_NOAD);
                        if let Some(Node::Noad(n)) = self.nodes.get_mut(r) {
                            n.nucleus = MathField::MathChar {
                                fam,
                                character: ins.remainder,
                            };
                        }
                        let after = self.nodes.link(p);
                        self.nodes.set_link(q, Some(r));
                        self.nodes.set_link(r, Some(p));
                        let _ = after;
                        if ins.op_byte == 11 {
                            if let Some(Node::Noad(n)) = self.nodes.get_mut(r) {
                                n.nucleus = MathField::MathTextChar {
                                    fam,
                                    character: ins.remainder,
                                };
                            }
                        }
                    }
                    _ => {
                        let after = self.nodes.link(p);
                        self.nodes.set_link(q, after);
                        self.set_math_field_char(q, ins.remainder);
                        let (psub, psup) = match self.nodes.get(p) {
                            Some(Node::Noad(n)) => (n.subscr.clone(), n.supscr.clone()),
                            _ => (MathField::Empty, MathField::Empty),
                        };
                        if let Some(Node::Noad(n)) = self.nodes.get_mut(q) {
                            n.subscr = psub;
                            n.supscr = psup;
                        }
                        self.nodes.free_node(p);
                    }
                }
                if ins.op_byte > 3 {
                    return;
                }
                self.mark_math_char(q);
                // Restart the whole ligature search (§680 `goto restart`).
                self.make_ord(q, ctx);
                return;
            }
            if ins.skip_byte >= STOP_FLAG {
                return;
            }
            a += ins.skip_byte as usize + 1;
        }
    }

    fn mark_math_char(&mut self, q: NodeId) {
        if let Some(Node::Noad(n)) = self.nodes.get_mut(q) {
            if let MathField::MathTextChar { fam, character } = n.nucleus {
                n.nucleus = MathField::MathChar { fam, character };
            }
        }
    }

    fn set_math_field_char(&mut self, q: NodeId, c: u8) {
        if let Some(Node::Noad(n)) = self.nodes.get_mut(q) {
            if let MathField::MathChar { character, .. }
            | MathField::MathTextChar { character, .. } = &mut n.nucleus
            {
                *character = c;
            }
        }
    }

    /// §680: convert a noad's nucleus to an hlist and attach scripts.
    fn convert_nucleus_and_scripts(
        &mut self,
        q: NodeId,
        ctx: MathCtx,
        delta_override: Option<i32>,
    ) {
        let field = self.take_field(q, NoadField::Nucleus);
        let mut delta = delta_override.unwrap_or(0);
        let p = match field {
            MathField::Empty => None,
            MathField::SubBox(id) => Some(id),
            MathField::SubMlist(inner) => {
                let list = self.mlist_to_hlist(inner, ctx.style, false);
                Some(self.hpack(list, 0, PackMode::Additional))
            }
            MathField::MathChar { .. } | MathField::MathTextChar { .. } => {
                let is_text = matches!(field, MathField::MathTextChar { .. });
                match self.fetch(&field, ctx) {
                    Some((f, c, info)) => {
                        if delta_override.is_none() {
                            delta = self.font(f).char_italic(c);
                            if is_text && self.font_param(f, 2).unwrap_or(0) != 0 {
                                delta = 0;
                            }
                        }
                        let p = self.new_character(f, c);
                        if let Some(p) = p {
                            if self.field_empty(q, NoadField::Sub) && delta != 0 {
                                let k = self.new_kern(delta, NORMAL);
                                self.nodes.set_link(p, Some(k));
                                delta = 0;
                            }
                        }
                        let _ = info;
                        p
                    }
                    None => None,
                }
            }
        };
        if let Some(Node::Noad(n)) = self.nodes.get_mut(q) {
            n.new_hlist = p;
        }
        if self.field_empty(q, NoadField::Sub) && self.field_empty(q, NoadField::Sup) {
            return;
        }
        self.make_scripts(q, ctx, delta);
    }

    /// §680: `make_scripts`.
    fn make_scripts(&mut self, q: NodeId, ctx: MathCtx, delta: i32) {
        let p = match self.nodes.get(q) {
            Some(Node::Noad(n)) => n.new_hlist,
            _ => None,
        };
        let (mut shift_up, mut shift_down) = if p
            .map(|id| matches!(self.nodes.get(id), Some(Node::Char { .. })))
            .unwrap_or(false)
        {
            (0, 0)
        } else {
            let z = self.hpack(p, 0, PackMode::Additional);
            let t = if ctx.style < SCRIPT_STYLE {
                SCRIPT_SIZE
            } else {
                SCRIPT_SCRIPT_SIZE
            };
            let shift_up = box_height(self, z) - self.math_sy(18, t);
            let shift_down = box_depth(self, z) + self.math_sy(19, t);
            self.nodes.free_node(z);
            (shift_up, shift_down)
        };
        let script_space = self.eqtb.dimen_par(SCRIPT_SPACE_CODE);
        let sup = self.take_field(q, NoadField::Sup);
        let sub = self.take_field(q, NoadField::Sub);
        let x;
        if sup.is_empty() {
            // Subscript without superscript (§680).
            x = self.clean_box(sub, sub_style(ctx.style));
            add_box_width(self, x, script_space);
            shift_down = shift_down.max(self.math_sy(16, ctx.size));
            let clr = box_height(self, x) - (self.math_x_height(ctx.size).abs() * 4) / 5;
            shift_down = shift_down.max(clr);
            self.set_shift(x, shift_down);
        } else {
            x = self.clean_box(sup, sup_style(ctx.style));
            add_box_width(self, x, script_space);
            let mut clr = if ctx.style % 2 == 1 {
                self.math_sy(15, ctx.size)
            } else if ctx.style < TEXT_STYLE {
                self.math_sy(13, ctx.size)
            } else {
                self.math_sy(14, ctx.size)
            };
            shift_up = shift_up.max(clr);
            clr = box_depth(self, x) + self.math_x_height(ctx.size).abs() / 4;
            shift_up = shift_up.max(clr);
            if sub.is_empty() {
                self.set_shift(x, -shift_up);
            } else {
                let y = self.clean_box(sub, sub_style(ctx.style));
                add_box_width(self, y, script_space);
                shift_down = shift_down.max(self.math_sy(17, ctx.size));
                let mut clr = 4 * self.default_rule_thickness(ctx.size)
                    - ((shift_up - box_depth(self, x)) - (box_height(self, y) - shift_down));
                if clr > 0 {
                    shift_down += clr;
                    clr = (self.math_x_height(ctx.size).abs() * 4) / 5
                        - (shift_up - box_depth(self, x));
                    if clr > 0 {
                        shift_up += clr;
                        shift_down -= clr;
                    }
                }
                self.set_shift(x, delta);
                let k = self.new_kern(
                    (shift_up - box_depth(self, x)) - (box_height(self, y) - shift_down),
                    NORMAL,
                );
                self.nodes.set_link(x, Some(k));
                self.nodes.set_link(k, Some(y));
                let v = self.vpack(Some(x), 0, PackMode::Additional, MAX_DIMEN);
                self.set_shift(v, shift_down);
                attach_new_hlist(self, q, v);
                return;
            }
        }
        attach_new_hlist(self, q, x);
    }

    /// §680: `mlist_to_hlist`.
    pub fn mlist_to_hlist(
        &mut self,
        mlist: Option<NodeId>,
        style: u8,
        penalties: bool,
    ) -> Option<NodeId> {
        let mut ctx = MathCtx::new(self, style);
        let mut q = mlist;
        let mut r: Option<NodeId> = None;
        let mut r_type = OP_NOAD;
        let mut max_h = 0;
        let mut max_d = 0;

        while let Some(id) = q {
            let node = self.nodes.get(id).cloned();
            let mut advance = true;
            match node {
                Some(Node::Noad(noad)) => {
                    let mut kind = noad.kind;
                    if kind == BIN_NOAD
                        && matches!(
                            r_type,
                            BIN_NOAD | OP_NOAD | REL_NOAD | OPEN_NOAD | PUNCT_NOAD | LEFT_NOAD
                        )
                    {
                        kind = ORD_NOAD;
                        self.set_noad_kind(id, kind);
                    }
                    let mut done_with_noad = false;
                    if matches!(kind, REL_NOAD | CLOSE_NOAD | PUNCT_NOAD | RIGHT_NOAD) {
                        if r_type == BIN_NOAD {
                            if let Some(rr) = r {
                                self.set_noad_kind(rr, ORD_NOAD);
                            }
                        }
                        if kind == RIGHT_NOAD {
                            done_with_noad = true;
                        }
                    }
                    if !done_with_noad {
                        match kind {
                            LEFT_NOAD => done_with_noad = true,
                            FRACTION_NOAD => {
                                self.make_fraction(id, ctx);
                                done_with_noad = true;
                            }
                            RADICAL_NOAD => {
                                self.make_radical(id, ctx);
                                done_with_noad = true;
                            }
                            UNDER_NOAD => {
                                self.make_under(id, ctx);
                                done_with_noad = true;
                            }
                            OVER_NOAD => {
                                self.make_over(id, ctx);
                                done_with_noad = true;
                            }
                            ACCENT_NOAD => {
                                self.unimplemented("math accents");
                                return None;
                            }
                            VCENTER_NOAD => {
                                self.make_vcenter(id, ctx);
                                done_with_noad = true;
                            }
                            OP_NOAD => {
                                let delta = self.make_op(id, ctx);
                                let subtype = match self.nodes.get(id) {
                                    Some(Node::Noad(n)) => n.subtype,
                                    _ => NOAD_NORMAL,
                                };
                                if subtype == NOAD_LIMITS {
                                    done_with_noad = true;
                                } else {
                                    self.convert_nucleus_and_scripts(id, ctx, Some(delta));
                                }
                            }
                            ORD_NOAD => {
                                self.make_ord(id, ctx);
                                self.convert_nucleus_and_scripts(id, ctx, None);
                            }
                            BIN_NOAD | REL_NOAD | CLOSE_NOAD | PUNCT_NOAD | OPEN_NOAD
                            | INNER_NOAD => {
                                self.convert_nucleus_and_scripts(id, ctx, None);
                            }
                            _ => {
                                self.unimplemented("unknown math noad");
                                return None;
                            }
                        }
                        if !done_with_noad {
                            self.check_dimensions(id, &mut max_h, &mut max_d);
                        } else if matches!(
                            kind,
                            FRACTION_NOAD | RADICAL_NOAD | UNDER_NOAD | OVER_NOAD | VCENTER_NOAD
                        ) {
                            // The construction procedures above set
                            // new_hlist directly; account for its dimensions.
                            self.check_dimensions(id, &mut max_h, &mut max_d);
                        }
                    }
                    r = Some(id);
                    r_type = match self.nodes.get(id) {
                        Some(Node::Noad(n)) => n.kind,
                        _ => kind,
                    };
                }
                Some(Node::Style { subtype }) => {
                    ctx = MathCtx::new(self, subtype);
                }
                Some(Node::Choice {
                    display,
                    text,
                    script,
                    script_script,
                }) => {
                    let chosen = match ctx.style / 2 {
                        0 => display,
                        1 => text,
                        2 => script,
                        _ => script_script,
                    };
                    // §680: change the choice node to a style node followed
                    // by the chosen mlist; flush the other three.
                    for list in [display, text, script, script_script] {
                        if list != chosen {
                            self.nodes.flush_node_list(list);
                        }
                    }
                    let old_next = self.nodes.link(id);
                    if let Some(Node::Choice { .. }) = self.nodes.get(id) {
                        if let Some(slot) = self.nodes.get_mut(id) {
                            *slot = Node::Style { subtype: ctx.style };
                        }
                    }
                    let mut tail = id;
                    if let Some(first) = chosen {
                        self.nodes.set_link(id, Some(first));
                        tail = first;
                        while let Some(next) = self.nodes.link(tail) {
                            tail = next;
                        }
                    }
                    self.nodes.set_link(tail, old_next);
                    advance = false;
                    q = self.nodes.link(id);
                }
                Some(Node::Rule { height, depth, .. }) => {
                    max_h = max_h.max(height);
                    max_d = max_d.max(depth);
                }
                Some(Node::Glue {
                    spec,
                    subtype,
                    leader,
                }) => {
                    if subtype == MU_GLUE {
                        let spec = self.math_glue(spec, ctx.mu);
                        if let Some(Node::Glue {
                            spec: s, subtype, ..
                        }) = self.nodes.get_mut(id)
                        {
                            *s = spec;
                            *subtype = NORMAL;
                        }
                    } else if subtype == COND_MATH_GLUE && ctx.size != TEXT_SIZE {
                        if let Some(next) = self.nodes.link(id) {
                            let drop = matches!(
                                self.nodes.get(next),
                                Some(Node::Glue { .. }) | Some(Node::Kern { .. })
                            );
                            if drop {
                                let after = self.nodes.link(next);
                                self.nodes.set_link(id, after);
                                self.nodes.free_node(next);
                            }
                        }
                    }
                    let _ = leader;
                }
                Some(Node::Kern { width, subtype }) => {
                    if subtype == MU_GLUE {
                        let mut arith_error = false;
                        let (mut n, mut f) =
                            arith::x_over_n(ctx.mu, 0x10000, &mut arith_error);
                        if f < 0 {
                            n -= 1;
                            f += 0x10000;
                        }
                        let w = arith::nx_plus_y(
                            n,
                            width,
                            arith::xn_over_d(width, f, 0x10000, &mut arith_error).0,
                            &mut arith_error,
                        );
                        if let Some(Node::Kern { width, subtype }) = self.nodes.get_mut(id) {
                            *width = w;
                            *subtype = EXPLICIT;
                        }
                    }
                }
                Some(Node::Char { .. }) => {
                    self.print_err("lrs-vm: character node in a math list");
                    self.help(&["This can't happen (mlist1)."]);
                    self.error();
                }
                _ => {}
            }
            if advance {
                q = self.nodes.link(id);
            }
        }

        // §680: a final bin noad becomes an ord noad.
        if r_type == BIN_NOAD {
            if let Some(r) = r {
                self.set_noad_kind(r, ORD_NOAD);
            }
        }

        self.math_second_pass(mlist, style, penalties, ctx)
    }

    fn set_noad_kind(&mut self, id: NodeId, kind: u8) {
        if let Some(Node::Noad(n)) = self.nodes.get_mut(id) {
            n.kind = kind;
        }
    }

    /// §680: `check_dimensions`.
    fn check_dimensions(&mut self, q: NodeId, max_h: &mut i32, max_d: &mut i32) {
        let list = match self.nodes.get(q) {
            Some(Node::Noad(n)) => n.new_hlist,
            _ => None,
        };
        let z = self.hpack(list, 0, PackMode::Additional);
        let h = box_height(self, z);
        let d = box_depth(self, z);
        *max_h = (*max_h).max(h);
        *max_d = (*max_d).max(d);
        // Free only the wrapper; the translated list stays owned by the noad.
        self.nodes.free_node(z);
    }

    /// §680: the second pass.
    fn math_second_pass(
        &mut self,
        mlist: Option<NodeId>,
        style: u8,
        penalties: bool,
        _first_ctx: MathCtx,
    ) -> Option<NodeId> {
        let mut ctx = MathCtx::new(self, style);
        let mut q = mlist;
        let mut r_type: Option<u8> = None;
        let mut head: Option<NodeId> = None;
        let mut tail: Option<NodeId> = None;

        while let Some(id) = q {
            let next = self.nodes.link(id);
            let node = self.nodes.get(id).cloned();
            match node {
                Some(Node::Style { subtype }) => {
                    ctx = MathCtx::new(self, subtype);
                    self.nodes.free_node(id);
                    q = next;
                    continue;
                }
                Some(Node::Noad(n)) => {
                    let mut t = ORD_NOAD;
                    let mut pen = INF_PENALTY;
                    match n.kind {
                        OP_NOAD | OPEN_NOAD | CLOSE_NOAD | PUNCT_NOAD | INNER_NOAD => t = n.kind,
                        BIN_NOAD => {
                            t = BIN_NOAD;
                            pen = self.eqtb.int_par(BIN_OP_PENALTY_CODE);
                        }
                        REL_NOAD => {
                            t = REL_NOAD;
                            pen = self.eqtb.int_par(REL_PENALTY_CODE);
                        }
                        _ => {}
                    }
                    if let Some(rt) = r_type {
                        self.append_math_spacing(&mut head, &mut tail, rt, t, ctx);
                    }
                    if let Some(h) = n.new_hlist {
                        self.out_append_list(&mut head, &mut tail, h);
                    }
                    if penalties {
                        if let Some(after) = next {
                            let skip = match self.nodes.get(after) {
                                Some(Node::Penalty { .. }) => true,
                                Some(Node::Noad(x)) => x.kind == REL_NOAD,
                                _ => false,
                            };
                            if pen < INF_PENALTY && !skip {
                                let z = self.nodes.alloc(Node::Penalty { penalty: pen });
                                self.out_append(&mut head, &mut tail, z);
                            }
                        }
                    }
                    r_type = Some(t);
                    self.nodes.free_node(id);
                }
                Some(other) => {
                    // §680: all remaining node kinds pass through unchanged.
                    let _ = other;
                    self.nodes.set_link(id, None);
                    self.out_append(&mut head, &mut tail, id);
                }
                None => {}
            }
            q = next;
        }
        head
    }

    fn append_math_spacing(
        &mut self,
        head: &mut Option<NodeId>,
        tail: &mut Option<NodeId>,
        left: u8,
        right: u8,
        ctx: MathCtx,
    ) {
        let digit = MATH_SPACING[(left as usize) * 8 + right as usize];
        let code = match digit {
            b'0' => None,
            b'1' => {
                if ctx.style < SCRIPT_STYLE {
                    Some(THIN_MU_SKIP_CODE)
                } else {
                    None
                }
            }
            b'2' => Some(THIN_MU_SKIP_CODE),
            b'3' => {
                if ctx.style < SCRIPT_STYLE {
                    Some(MED_MU_SKIP_CODE)
                } else {
                    None
                }
            }
            b'4' => {
                if ctx.style < SCRIPT_STYLE {
                    Some(THICK_MU_SKIP_CODE)
                } else {
                    None
                }
            }
            _ => None,
        };
        if let Some(code) = code {
            let spec = self.math_glue(self.eqtb.glue_par(code), ctx.mu);
            let z = self.nodes.alloc(Node::Glue {
                spec,
                subtype: code as u8 + 1,
                leader: None,
            });
            self.out_append(head, tail, z);
        }
    }

    fn out_append(&mut self, head: &mut Option<NodeId>, tail: &mut Option<NodeId>, id: NodeId) {
        self.nodes.set_link(id, None);
        match *tail {
            Some(t) => self.nodes.set_link(t, Some(id)),
            None => *head = Some(id),
        }
        *tail = Some(id);
    }

    fn out_append_list(
        &mut self,
        head: &mut Option<NodeId>,
        tail: &mut Option<NodeId>,
        list: NodeId,
    ) {
        let mut last = list;
        while let Some(next) = self.nodes.link(last) {
            last = next;
        }
        match *tail {
            Some(t) => self.nodes.set_link(t, Some(list)),
            None => *head = Some(list),
        }
        *tail = Some(last);
    }

    fn append_math_list(&mut self, list: Option<NodeId>) {
        let Some(mut last) = list else { return };
        while let Some(next) = self.nodes.link(last) {
            last = next;
        }
        match self.cur_list.tail {
            Some(tail) => self.nodes.set_link(tail, list),
            None => self.cur_list.head = list,
        }
        self.cur_list.tail = Some(last);
    }
}

fn box_width(vm: &Vm, id: NodeId) -> i32 {
    match vm.nodes.get(id) {
        Some(Node::HList(b)) | Some(Node::VList(b)) => b.width,
        Some(Node::Rule { width, .. }) => *width,
        _ => 0,
    }
}

fn box_height(vm: &Vm, id: NodeId) -> i32 {
    match vm.nodes.get(id) {
        Some(Node::HList(b)) | Some(Node::VList(b)) => b.height,
        Some(Node::Rule { height, .. }) => *height,
        _ => 0,
    }
}

fn box_depth(vm: &Vm, id: NodeId) -> i32 {
    match vm.nodes.get(id) {
        Some(Node::HList(b)) | Some(Node::VList(b)) => b.depth,
        Some(Node::Rule { depth, .. }) => *depth,
        _ => 0,
    }
}

fn add_box_width(vm: &mut Vm, id: NodeId, amount: i32) {
    match vm.nodes.get_mut(id) {
        Some(Node::HList(b)) | Some(Node::VList(b)) => b.width += amount,
        _ => {}
    }
}

fn attach_new_hlist(vm: &mut Vm, q: NodeId, x: NodeId) {
    let existing = match vm.nodes.get(q) {
        Some(Node::Noad(n)) => n.new_hlist,
        _ => None,
    };
    match existing {
        None => {
            if let Some(Node::Noad(n)) = vm.nodes.get_mut(q) {
                n.new_hlist = Some(x);
            }
        }
        Some(mut p) => {
            while let Some(next) = vm.nodes.link(p) {
                p = next;
            }
            vm.nodes.set_link(p, Some(x));
        }
    }
}

/// Register the math primitives that this slice implements (§1120-1173).
pub fn register(r: &mut Registry) {
    r.primitive("mathord", MATH_COMP, ORD_NOAD as i32);
    r.primitive("mathop", MATH_COMP, OP_NOAD as i32);
    r.primitive("mathbin", MATH_COMP, BIN_NOAD as i32);
    r.primitive("mathrel", MATH_COMP, REL_NOAD as i32);
    r.primitive("mathopen", MATH_COMP, OPEN_NOAD as i32);
    r.primitive("mathclose", MATH_COMP, CLOSE_NOAD as i32);
    r.primitive("mathpunct", MATH_COMP, PUNCT_NOAD as i32);
    r.primitive("mathinner", MATH_COMP, INNER_NOAD as i32);
    r.primitive("displaystyle", MATH_STYLE, DISPLAY_STYLE as i32);
    r.primitive("textstyle", MATH_STYLE, TEXT_STYLE as i32);
    r.primitive("scriptstyle", MATH_STYLE, SCRIPT_STYLE as i32);
    r.primitive("scriptscriptstyle", MATH_STYLE, SCRIPT_SCRIPT_STYLE as i32);
    r.primitive("mathchoice", MATH_CHOICE, 0);
    r.primitive("nonscript", NON_SCRIPT, 0);
    r.primitive("char", CHAR_NUM, 0);
    r.primitive("mathchar", MATH_CHAR_NUM, 0);
    r.primitive("delimiter", DELIM_NUM, 0);
    r.primitive("mkern", MKERN, 0);
    r.primitive("mskip", MSKIP, 0);
    r.primitive("limits", LIMIT_SWITCH, NOAD_LIMITS as i32);
    r.primitive("nolimits", LIMIT_SWITCH, NOAD_NO_LIMITS as i32);
    r.primitive("displaylimits", LIMIT_SWITCH, NOAD_NORMAL as i32);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn math_code_fields_use_tex_bit_layout() {
        let mut vm = Vm::new(BATCH_MODE, true);
        // INITEX digits are ord/family 0; letters are ord/family 1.
        assert_eq!(vm.math_char_fields(0x7030), (0, 0));
        // Entering math sets \fam=-1; only then is the encoded family used.
        vm.eqtb.assign_int_par(CUR_FAM_CODE, -1, false);
        assert_eq!(vm.math_char_fields(0x7161), (1, 0));
        // "1350 is class 1 (op), family 3, character "50.
        assert_eq!(vm.math_char_fields(0x1350), (3, 1));
        // Values at/above var_code use \fam when it is in range.
        vm.eqtb.assign_int_par(CUR_FAM_CODE, 5, false);
        assert_eq!(vm.math_char_fields(0x7161), (5, 0));
        vm.eqtb.assign_int_par(CUR_FAM_CODE, 16, false);
        assert_eq!(vm.math_char_fields(0x7161), (1, 0));
    }

    #[test]
    fn second_pass_inserts_rel_penalty_and_frees_mlist() {
        let mut vm = Vm::new(BATCH_MODE, true);
        vm.eqtb.assign_int_par(REL_PENALTY_CODE, 501, false);
        let a = vm.nodes.alloc(Node::Noad(NoadNode::new(ORD_NOAD)));
        let rel = vm.nodes.alloc(Node::Noad(NoadNode::new(REL_NOAD)));
        let b = vm.nodes.alloc(Node::Noad(NoadNode::new(ORD_NOAD)));
        vm.nodes.set_link(a, Some(rel));
        vm.nodes.set_link(rel, Some(b));
        let out = vm.mlist_to_hlist(Some(a), TEXT_STYLE, true).unwrap();
        let mut found = false;
        let mut p = Some(out);
        while let Some(id) = p {
            if let Some(Node::Penalty { penalty }) = vm.nodes.get(id) {
                if *penalty == 501 {
                    found = true;
                }
            }
            p = vm.nodes.link(id);
        }
        assert!(found, "rel penalty missing from second pass");
        vm.nodes.flush_node_list(Some(out));
        assert_eq!(vm.nodes.live_count(), 0, "mlist_to_hlist leaked nodes");
    }

    #[test]
    fn math_spacing_table_is_the_tex_table() {
        assert_eq!(MATH_SPACING.len(), 64);
        // ord-bin is a conditional medium space, rel-ord a conditional
        // thick space, bin-op is impossible.
        assert_eq!(
            MATH_SPACING[ORD_NOAD as usize * 8 + BIN_NOAD as usize],
            b'3'
        );
        assert_eq!(
            MATH_SPACING[REL_NOAD as usize * 8 + ORD_NOAD as usize],
            b'4'
        );
        assert_eq!(
            MATH_SPACING[BIN_NOAD as usize * 8 + BIN_NOAD as usize],
            b'*'
        );
    }
}
