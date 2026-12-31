//! Math mode (`tex.web` §1120-1173, §680-767).
//!
//! The scanner side (`scan_math`, `sub_sup`, classes, styles, choices) and
//! the math-list-to-hlist translator (`mlist_to_hlist`) live together here.
//! The translator is a routine-by-routine port of TeX's first and second
//! passes; decoded variables (`cur_style`, `cur_size`, `cur_mu`) are locals
//! rather than global mutable state, and `new_hlist` is stored on the noad.
//!
//! This slice covers accents, fractions, radicals, delimiters/`\left`/
//! `\right`, over/under lines, `\vcenter`, and inline/display finishing.
//! Page building for a top-level display is M2e; `\accent` in text mode is
//! a separate slice and remains undefined rather than a stub.

use crate::arith;
use crate::cmd::*;
use crate::eqtb::*;
use crate::fonts::{CharInfo, Exten, EXT_TAG, LIG_TAG, LIST_TAG};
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

/// §680: `cramped_style`.
fn cramped_style(style: u8) -> u8 {
    2 * (style / 2) + 1
}

/// §680: `num_style`.
fn num_style(style: u8) -> u8 {
    style + 2 - 2 * (style / 6)
}

/// §680: `denom_style`.
fn denom_style(style: u8) -> u8 {
    2 * (style / 2) + 3 - 2 * (style / 6)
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
            // retrying the shift.  The M2b paragraph builder supplies
            // `new_graf`; the backed-up token is then rescanned in hmode.
            self.start_paragraph_from_token();
        } else {
            // tex.web §1055/§1173: `mmode+math_shift` outside the formula's
            // own group is a missing-group error, not a missing `$`.
            self.off_save();
        }
    }

    // §1137: init_math.
    fn init_math(&mut self) {
        self.get_token();
        if self.cur_cmd == MATH_SHIFT && self.mode > 0 {
            self.begin_display_math();
        } else {
            self.back_input();
            self.push_math(MATH_SHIFT_GROUP);
            self.eqtb.assign_int_par(CUR_FAM_CODE, -1, false);
            let every = self.eqtb.toks_par(EVERY_MATH_LOC);
            if !every.is_empty() {
                self.begin_token_list(every, EVERY_MATH_TEXT);
            }
        }
    }

    /// §1137: the `$$` branch of `init_math`.
    fn begin_display_math(&mut self) {
        let w;
        if self.cur_list.head.is_none() {
            // `\noindent$$` or `${ }$$`: no partial paragraph.
            self.pop_nest();
            w = -MAX_DIMEN;
        } else {
            let widow = self.eqtb.int_par(DISPLAY_WIDOW_PENALTY_CODE);
            let just_box = self.line_break(widow);
            w = match just_box {
                Some(b) => self.pre_display_size(b),
                None => -MAX_DIMEN,
            };
        }
        let (l, s) = self.display_line_shape();
        self.push_math(MATH_SHIFT_GROUP);
        self.mode = MMODE;
        self.cur_list.mode = MMODE;
        self.eqtb.assign_int_par(CUR_FAM_CODE, -1, false);
        self.eqtb
            .assign_dimen_par(PRE_DISPLAY_SIZE_CODE, w, false);
        self.eqtb.assign_dimen_par(DISPLAY_WIDTH_CODE, l, false);
        self.eqtb.assign_dimen_par(DISPLAY_INDENT_CODE, s, false);
        let every = self.eqtb.toks_par(EVERY_DISPLAY_LOC);
        if !every.is_empty() {
            self.begin_token_list(every, EVERY_DISPLAY_TEXT);
        }
        // §1137: `if nest_ptr=1 then build_page`.
        if self.nest.len() == 1 {
            self.build_page();
        }
    }

    /// §1137: the natural width `w` by which the interrupted paragraph's
    /// final line extends past the reference point, plus two ems.
    fn pre_display_size(&mut self, just_box: NodeId) -> i32 {
        let (shift, list, sign, order) = match self.nodes.get(just_box) {
            Some(Node::HList(b)) | Some(Node::VList(b)) => {
                (b.shift, b.list, b.glue_sign, b.glue_order)
            }
            _ => (0, None, NORMAL, NORMAL),
        };
        let mut v = shift + 2 * self.quad();
        let mut w = -MAX_DIMEN;
        let mut p = list;
        while let Some(id) = p {
            let next = self.nodes.link(id);
            let (d, visible) = match self.nodes.get(id).cloned() {
                Some(Node::Char { font, character }) => (self.font(font).char_width(character), true),
                Some(Node::HList(b)) | Some(Node::VList(b)) => (b.width, true),
                Some(Node::Rule { width, .. }) => (width, true),
                Some(Node::Ligature {
                    font, character, ..
                }) => (self.font(font).char_width(character), true),
                Some(Node::Kern { width, .. })
                | Some(Node::MarginKern { width, .. })
                | Some(Node::Math { width, .. }) => (width, false),
                Some(Node::Glue { spec, subtype, .. }) => {
                    let mut stretch = false;
                    if sign == STRETCHING
                        && order == spec.stretch_order
                        && spec.stretch != 0
                    {
                        stretch = true;
                    } else if sign == SHRINKING
                        && order == spec.shrink_order
                        && spec.shrink != 0
                    {
                        stretch = true;
                    }
                    if stretch {
                        v = MAX_DIMEN;
                    }
                    (spec.width, subtype >= A_LEADERS)
                }
                _ => (0, false),
            };
            if visible {
                if v < MAX_DIMEN {
                    v += d;
                    w = v;
                } else {
                    w = MAX_DIMEN;
                    break;
                }
            } else if v < MAX_DIMEN {
                v += d;
            }
            p = next;
        }
        w
    }

    /// §1137: length and shift of the display lines (`prev_graf+2`).
    fn display_line_shape(&self) -> (i32, i32) {
        let hsize = self.eqtb.dimen_par(HSIZE_CODE);
        let pg = self.cur_list.prev_graf;
        match self.eqtb.par_shape() {
            None => {
                let indent = self.eqtb.dimen_par(HANG_INDENT_CODE);
                let after = self.eqtb.int_par(HANG_AFTER_CODE);
                if indent != 0
                    && (((after >= 0) && (pg + 2 > after)) || (pg + 1 < -after))
                {
                    let l = hsize - indent.abs();
                    let s = if indent > 0 { indent } else { 0 };
                    (l, s)
                } else {
                    (hsize, 0)
                }
            }
            Some(shape) => {
                if shape.is_empty() {
                    (hsize, 0)
                } else {
                    let n = shape.len() as i32;
                    // TeX selects the pair for display line `prev_graf+2`
                    // (1-based in the parshape); our vector is 0-based.
                    let idx = if pg + 2 >= n {
                        shape.len() - 1
                    } else {
                        (pg + 1).clamp(0, n - 1) as usize
                    };
                    let (s, l) = shape[idx];
                    (l, s)
                }
            }
        }
    }

    /// §1173: `check that another $ follows`.
    pub(crate) fn check_another_dollar(&mut self) {
        self.get_x_token();
        if self.cur_cmd != MATH_SHIFT {
            self.print_err("Display math should end with $$");
            self.help(&[
                "The `$' that I just saw supposedly matches a previous `$$'.",
                "So I shall assume that you typed `$$' both times.",
            ]);
            self.back_error();
        }
    }

    // §1173: after_math.
    fn after_math(&mut self) {
        let mut danger = self.check_math_fonts();
        let mut m = self.mode;
        let mut l = false;
        let mut a: Option<NodeId> = None;
        let mut p = self.fin_mlist(None);
        if self.mode == -m {
            // End of an equation number (\eqno/\leqno).
            self.check_another_dollar();
            let list = self.mlist_to_hlist(p, TEXT_STYLE, false);
            a = Some(self.hpack(list, 0, PackMode::Additional));
            if let Some(num) = a {
                if let Some(Node::HList(b)) = self.nodes.get_mut(num) {
                    b.subtype = DLIST;
                }
            }
            self.unsave();
            l = self.eqno.pop() == Some(1);
            // `check_math_fonts` returns the complete danger state; TeX's
            // explicit `danger:=false` before the second check is included
            // in this return value.
            danger = self.check_math_fonts();
            m = self.mode;
            p = self.fin_mlist(None);
        }
        if m < 0 {
            self.finish_math_in_text(p);
        } else {
            if a.is_none() {
                self.check_another_dollar();
            }
            self.finish_displayed_math(p, a, l, danger);
            self.resume_after_display();
        }
    }

    /// §1173: `finish displayed math`.
    fn finish_displayed_math(
        &mut self,
        p: Option<NodeId>,
        a: Option<NodeId>,
        l: bool,
        danger: bool,
    ) {
        let list = self.mlist_to_hlist(p, DISPLAY_STYLE, false);
        self.adjust_active = true;
        self.adjust_head = None;
        self.adjust_tail = None;
        let mut b = self.hpack(list, 0, PackMode::Additional);
        // §1173: migrating material leaves the formula list during hpack.
        let adjustments = self.adjust_head.take();
        self.adjust_tail = None;
        self.adjust_active = false;
        let mut inner = match self.nodes.get(b) {
            Some(Node::HList(x)) => x.list,
            _ => None,
        };
        let mut w = box_width(self, b);
        let z = self.eqtb.dimen_par(DISPLAY_WIDTH_CODE);
        let s = self.eqtb.dimen_par(DISPLAY_INDENT_CODE);
        let mut e = 0;
        let mut q = 0;
        if let (Some(num), false) = (a, danger) {
            e = box_width(self, num);
            q = e + self.math_sy(6, TEXT_SIZE);
        }
        if w + q > z {
            let shrink = self.list_total_shrink(inner);
            if e != 0
                && (w - shrink[0] + q <= z
                    || shrink[1] != 0
                    || shrink[2] != 0
                    || shrink[3] != 0)
            {
                self.nodes.free_node(b);
                b = self.hpack(inner, z - q, PackMode::Exactly);
            } else {
                e = 0;
                if w > z {
                    self.nodes.free_node(b);
                    b = self.hpack(inner, z, PackMode::Exactly);
                }
            }
            w = box_width(self, b);
            inner = match self.nodes.get(b) {
                Some(Node::HList(x)) => x.list,
                _ => None,
            };
        }
        let mut d = half(z - w);
        if e > 0 && d < 2 * e {
            d = half(z - w - e);
            if let Some(first) = inner {
                if matches!(self.nodes.get(first), Some(Node::Glue { .. })) {
                    d = 0;
                }
            }
        }
        let pre_size = self.eqtb.dimen_par(PRE_DISPLAY_SIZE_CODE);
        // pdftex.web: `set_box_lr(b)(dlist)` for the display box.
        if let Some(Node::HList(x)) = self.nodes.get_mut(b) {
            x.subtype = DLIST;
        }
        let (g1, g2) = if d + s <= pre_size || l {
            (ABOVE_DISPLAY_SKIP_CODE, BELOW_DISPLAY_SKIP_CODE)
        } else {
            (
                ABOVE_DISPLAY_SHORT_SKIP_CODE,
                BELOW_DISPLAY_SHORT_SKIP_CODE,
            )
        };
        let pre_pen = self.eqtb.int_par(PRE_DISPLAY_PENALTY_CODE);
        let pen = self.nodes.alloc(Node::Penalty {
            penalty: pre_pen,
        });
        self.tail_append(pen);
        let mut g2 = g2;
        if l && e == 0 {
            if let Some(num) = a {
                self.set_shift(num, s);
                self.append_to_vlist(num);
                let inf = self.nodes.alloc(Node::Penalty { penalty: INF_PENALTY });
                self.tail_append(inf);
            }
        } else {
            let glue = self.new_param_glue(g1);
            self.tail_append(glue);
        }
        if e != 0 {
            let kern = self.new_kern(z - w - e - d, NORMAL);
            if l {
                if let Some(num) = a {
                    self.nodes.set_link(num, Some(kern));
                    self.nodes.set_link(kern, Some(b));
                    b = num;
                }
                d = 0;
            } else {
                self.nodes.set_link(b, Some(kern));
                if let Some(num) = a {
                    self.nodes.set_link(kern, Some(num));
                }
            }
            b = self.hpack(Some(b), 0, PackMode::Additional);
        }
        self.set_shift(b, s + d);
        self.append_to_vlist(b);
        if let (Some(num), true, false) = (a, e == 0, l) {
            let inf = self.nodes.alloc(Node::Penalty { penalty: INF_PENALTY });
            self.tail_append(inf);
            let shift = s + z - box_width(self, num);
            self.set_shift(num, shift);
            self.append_to_vlist(num);
            g2 = 0;
        }
        if let Some(head) = adjustments {
            self.append_list(Some(head));
        }
        let post_pen = self.eqtb.int_par(POST_DISPLAY_PENALTY_CODE);
        let pen = self.nodes.alloc(Node::Penalty {
            penalty: post_pen,
        });
        self.tail_append(pen);
        if g2 > 0 {
            let glue = self.new_param_glue(g2);
            self.tail_append(glue);
        }
    }

    /// §1173: `resume_after_display`.
    pub(crate) fn resume_after_display(&mut self) {
        if self.eqtb.cur_group != MATH_SHIFT_GROUP {
            self.print_err("This can't happen (display)");
            self.help(&["I'm broken. Please show this to someone who can fix it."]);
            self.error();
        }
        self.unsave();
        self.cur_list.prev_graf += 3;
        self.push_nest();
        self.mode = HMODE;
        self.cur_list.mode = HMODE;
        self.cur_list.space_factor = 1000;
        let language = self.eqtb.int_par(LANGUAGE_CODE);
        self.hyph.set_cur_lang(language);
        let l = crate::hyph::norm_min(self.eqtb.int_par(LEFT_HYPHEN_MIN_CODE)) as i32;
        let r = crate::hyph::norm_min(self.eqtb.int_par(RIGHT_HYPHEN_MIN_CODE)) as i32;
        let lang = if (0..=255).contains(&language) {
            language
        } else {
            0
        };
        self.cur_list.prev_graf = (l * 64 + r) * 65_536 + lang;
        self.cur_list.clang = lang;
        self.scan_optional_space();
        // §1173: `if nest_ptr=1 then build_page`.
        if self.nest.len() == 1 {
            self.build_page();
        }
    }

    fn list_total_shrink(&self, mut p: Option<NodeId>) -> [i32; 4] {
        let mut total = [0i32; 4];
        while let Some(id) = p {
            if let Some(Node::Glue { spec, .. }) = self.nodes.get(id) {
                total[(spec.shrink_order as usize).min(3)] += spec.shrink;
            }
            p = self.nodes.link(id);
        }
        total
    }


    // §1136: push_math.
    pub(crate) fn push_math(&mut self, group: u8) {
        self.push_nest();
        self.mode = -MMODE;
        self.cur_list.mode = self.mode;
        self.cur_list.incompleat_noad = None;
        self.cur_list.math_target = None;
        self.cur_list.delim_ptr = None;
        self.new_save_level(group);
    }

    /// §1173: the font checks that delete a formula with insufficient symbol
    /// or extension font parameters.
    fn check_math_fonts(&mut self) -> bool {
        let bad_symbols = [TEXT_SIZE, SCRIPT_SIZE, SCRIPT_SCRIPT_SIZE]
            .iter()
            .any(|size| self.font(self.math_font_at(2, *size)).param_count < 22);
        let bad_extensions = [TEXT_SIZE, SCRIPT_SIZE, SCRIPT_SCRIPT_SIZE]
            .iter()
            .any(|size| self.font(self.math_font_at(3, *size)).param_count < 13);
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
    pub(crate) fn flush_math(&mut self) {
        let head = self.cur_list.head.take();
        self.cur_list.tail = None;
        self.nodes.flush_node_list(head);
        let inc = self.cur_list.incompleat_noad.take();
        self.nodes.flush_node_list(inc);
    }

    /// §1173: `fin_mlist`.  The optional `p` is a right noad supplied by
    /// `\right`.
    fn fin_mlist(&mut self, p: Option<NodeId>) -> Option<NodeId> {
        let inc = self.cur_list.incompleat_noad.take();
        if let Some(frac) = inc {
            // Compleat the incompleat noad (§1173): the denominator is the
            // mlist scanned since `\over`.
            let denominator = self.cur_list.head.take();
            self.cur_list.tail = None;
            if let Some(Node::Noad(n)) = self.nodes.get_mut(frac) {
                n.subscr = MathField::SubMlist(denominator);
            }
            let q = match p {
                None => Some(frac),
                Some(p) => {
                    let numerator = match self.nodes.get(frac) {
                        Some(Node::Noad(n)) => n.nucleus.clone(),
                        _ => MathField::Empty,
                    };
                    let first = match numerator {
                        MathField::SubMlist(list) => list,
                        _ => None,
                    };
                    let delim = self.cur_list.delim_ptr;
                    let Some(first) = first else {
                        self.print_err("This can't happen (right)");
                        self.help(&["I'm broken. Please show this to someone who can fix it."]);
                        self.error();
                        self.pop_nest();
                        return None;
                    };
                    if !matches!(self.nodes.get(first), Some(Node::Noad(n)) if n.kind == LEFT_NOAD)
                        || delim.is_none()
                    {
                        self.print_err("This can't happen (right)");
                        self.help(&["I'm broken. Please show this to someone who can fix it."]);
                        self.error();
                    }
                    // §1173/etex.ch: the fraction replaces everything after
                    // the most recent `\left` or `\middle`, not necessarily
                    // everything after the leftmost noad.
                    let delim = delim.unwrap_or(first);
                    let rest = self.nodes.link(delim);
                    if let Some(Node::Noad(n)) = self.nodes.get_mut(frac) {
                        n.nucleus = MathField::SubMlist(rest);
                    }
                    self.nodes.set_link(delim, Some(frac));
                    self.nodes.set_link(frac, Some(p));
                    Some(first)
                }
            };
            self.pop_nest();
            return q;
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
            spec: GlueSpec::shared_zero(),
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

    /// §1120: `math_ac` for `\mathaccent` (also `\accent` in math mode).
    pub(crate) fn math_ac(&mut self) {
        if self.mode.abs() != MMODE {
            self.off_save_math();
            return;
        }
        if self.cur_cmd == ACCENT {
            self.print_err("Please use ");
            self.print_esc("mathaccent");
            self.print_str(" for accents in math mode");
            self.help(&[
                "I'm changing \\accent to \\mathaccent here; wish me luck.",
                "(Accents are not the same in formulas as they are in text.)",
            ]);
            self.error();
        }
        let n = self.new_noad(ACCENT_NOAD);
        self.tail_append(n);
        self.scan_fifteen_bit_int();
        let c = self.cur_val.int();
        let fam = if c >= VAR_CODE && self.fam_in_range() {
            self.eqtb.int_par(CUR_FAM_CODE) as u8
        } else {
            ((c / 256) % 16) as u8
        };
        self.set_field(
            n,
            NoadField::Accent,
            MathField::MathChar {
                fam,
                character: (c & 0xFF) as u8,
            },
        );
        self.scan_math(MathTarget::Field {
            noad: n,
            field: NoadField::Nucleus,
        });
    }

    /// §1120: `math_radical`.
    pub(crate) fn math_radical(&mut self) {
        if self.mode.abs() != MMODE {
            self.off_save_math();
            return;
        }
        let n = self.new_noad(RADICAL_NOAD);
        self.tail_append(n);
        let d = self.scan_delimiter(true);
        if let Some(Node::Noad(noad)) = self.nodes.get_mut(n) {
            noad.left_delimiter = d;
        }
        self.scan_math(MathTarget::Field {
            noad: n,
            field: NoadField::Nucleus,
        });
    }

    /// §1120/§1173: `math_fraction` for `\above`, `\over`, `\atop` and the
    /// three `withdelims` variants.
    pub(crate) fn math_fraction(&mut self) {
        if self.mode.abs() != MMODE {
            self.off_save_math();
            return;
        }
        let c = self.cur_chr;
        if self.cur_list.incompleat_noad.is_some() {
            if c >= DELIMITED_CODE {
                self.scan_delimiter(false);
                self.scan_delimiter(false);
            }
            if c % DELIMITED_CODE == ABOVE_CODE {
                self.scan_normal_dimen();
            }
            self.print_err("Ambiguous; you need another { and }");
            self.help(&[
                "I'm ignoring this fraction specification, since I don't",
                "know whether a construction like `x \\over y \\over z'",
                "means `{x \\over y} \\over z' or `x \\over {y \\over z}'.",
            ]);
            self.error();
            return;
        }
        let frac = self.new_noad(FRACTION_NOAD);
        // §1173: the numerator is the mlist scanned so far.
        let numerator = self.cur_list.head.take();
        self.cur_list.tail = None;
        if let Some(Node::Noad(noad)) = self.nodes.get_mut(frac) {
            noad.nucleus = MathField::SubMlist(numerator);
        }
        self.cur_list.incompleat_noad = Some(frac);
        let mut left = Delimiter::default();
        let mut right = Delimiter::default();
        if c >= DELIMITED_CODE {
            left = self.scan_delimiter(false);
            right = self.scan_delimiter(false);
        }
        let thickness = match c % DELIMITED_CODE {
            ABOVE_CODE => {
                self.scan_normal_dimen();
                self.cur_val.int()
            }
            OVER_CODE => DEFAULT_CODE,
            _ => 0,
        };
        if let Some(Node::Noad(noad)) = self.nodes.get_mut(frac) {
            noad.left_delimiter = left;
            noad.right_delimiter = right;
            noad.thickness = thickness;
        }
    }

    /// §1120: `math_left_right` for `\left`, `\middle` and `\right`.
    pub(crate) fn math_left_right(&mut self) {
        if self.mode.abs() != MMODE {
            self.off_save_math();
            return;
        }
        let t = self.cur_chr as u8;
        if t != LEFT_NOAD && self.eqtb.cur_group != MATH_LEFT_GROUP {
            if self.eqtb.cur_group == MATH_SHIFT_GROUP {
                self.scan_delimiter(false);
                self.print_err("Extra ");
                if t == MIDDLE_NOAD {
                    self.print_esc("middle");
                    self.help(&["I'm ignoring a \\middle that had no matching \\left."]);
                } else {
                    self.print_esc("right");
                    self.help(&["I'm ignoring a \\right that had no matching \\left."]);
                }
                self.error();
            } else {
                self.off_save();
            }
            return;
        }
        // pdftex.web §1120: for `\middle`, `new_noad` starts as an op noad
        // but is immediately retyped as a `right_noad` with subtype
        // `middle_noad`; no observer sees the intermediate type.
        let kind = if t == LEFT_NOAD { LEFT_NOAD } else { RIGHT_NOAD };
        let p = self.new_noad(kind);
        let d = self.scan_delimiter(false);
        if let Some(Node::Noad(noad)) = self.nodes.get_mut(p) {
            noad.left_delimiter = d;
            if t == MIDDLE_NOAD {
                noad.subtype = MIDDLE_NOAD;
            }
        }
        if t == LEFT_NOAD {
            self.push_math(MATH_LEFT_GROUP);
            self.cur_list.head = Some(p);
            self.cur_list.tail = Some(p);
            self.cur_list.delim_ptr = Some(p);
        } else {
            let list = self.fin_mlist(Some(p));
            self.unsave();
            if t != RIGHT_NOAD {
                // `\middle`: the completed mlist (left delimiter, material,
                // this middle noad) becomes the head of a fresh
                // `math_left_group`; scanning continues after it.
                self.push_math(MATH_LEFT_GROUP);
                self.cur_list.head = list;
                self.cur_list.tail = Some(p);
                self.cur_list.delim_ptr = Some(p);
            } else {
                let inner = self.new_noad(INNER_NOAD);
                self.set_field(inner, NoadField::Nucleus, MathField::SubMlist(list));
                self.tail_append(inner);
            }
        }
    }

    /// §1120: a bare left brace in math mode (Ord wrapper).
    pub(crate) fn math_left_brace(&mut self) {
        let n = self.new_noad(ORD_NOAD);
        self.tail_append(n);
        self.back_input();
        self.scan_math(MathTarget::Field {
            noad: n,
            field: NoadField::Nucleus,
        });
    }

    /// §1155: `scan_delimiter`.
    pub(crate) fn scan_delimiter(&mut self, radical: bool) -> Delimiter {
        let val;
        if radical {
            self.scan_twenty_seven_bit_int();
            val = self.cur_val.int();
        } else {
            loop {
                self.get_x_token();
                if self.cur_cmd != SPACER && self.cur_cmd != RELAX {
                    break;
                }
            }
            val = match self.cur_cmd {
                LETTER | OTHER_CHAR => self.eqtb.del_code(self.cur_chr as u8),
                DELIM_NUM => {
                    self.scan_twenty_seven_bit_int();
                    self.cur_val.int()
                }
                _ => -1,
            };
            if val < 0 {
                self.print_err("Missing delimiter (. inserted)");
                self.help(&[
                    "I was expecting to see something like `(' or `\\{' or",
                    "`\\}' here. If you typed, e.g., `{' instead of `\\{', you",
                    "should probably delete the `{' by typing `1' now, so that",
                    "braces don't get unbalanced. Otherwise just proceed.",
                    "Acceptable delimiters are characters whose \\delcode is",
                    "nonnegative, or you can use `\\delimiter <delimiter code>'.",
                ]);
                self.back_error();
                return Delimiter::default();
            }
        }
        Delimiter {
            small_fam: ((val / 0x10_0000) % 16) as u8,
            small_char: ((val / 0x1000) % 256) as u8,
            large_fam: ((val / 256) % 16) as u8,
            large_char: (val % 256) as u8,
        }
    }

    /// §1120: `\eqno`/`\leqno` (`start_eq_no`).
    pub(crate) fn eq_no(&mut self) {
        if !self.privileged() {
            return;
        }
        if self.eqtb.cur_group != MATH_SHIFT_GROUP {
            self.off_save();
            return;
        }
        self.eqno.push(self.cur_chr as u8);
        // §1173: "Go into ordinary math mode" for the equation number.
        self.push_math(MATH_SHIFT_GROUP);
        self.eqtb.assign_int_par(CUR_FAM_CODE, -1, false);
        let every = self.eqtb.toks_par(EVERY_MATH_LOC);
        if !every.is_empty() {
            self.begin_token_list(every, EVERY_MATH_TEXT);
        }
    }

    /// §1120: `\vcenter` starts an internal vlist in a new semantic level.
    pub(crate) fn vcenter(&mut self) {
        if self.mode.abs() != MMODE {
            self.off_save_math();
            return;
        }
        self.scan_spec(VCENTER_GROUP, false);
        self.normal_paragraph();
        self.push_nest();
        self.mode = -VMODE;
        self.cur_list.mode = -VMODE;
        self.cur_list.prev_depth = IGNORE_DEPTH;
        let every = self.eqtb.toks_par(EVERY_VBOX_LOC);
        if !every.is_empty() {
            self.begin_token_list(every, EVERY_VBOX_TEXT);
        }
    }

    /// §1120: the `vcenter_group` closing brace.
    pub(crate) fn finish_vcenter(&mut self) {
        if self.partoken_box_close() {
            return;
        }
        self.end_graf();
        self.unsave();
        let (code, val) = self.box_specs.pop().unwrap_or((1, 0));
        let list = self.take_current_list();
        self.pop_nest();
        let b = self.vpack(list, val, PackMode::from_spec_code(code), MAX_DIMEN);
        let n = self.new_noad(VCENTER_NOAD);
        self.set_field(n, NoadField::Nucleus, MathField::SubBox(b));
        self.tail_append(n);
    }

    /// §1120: `fam_in_range`.
    fn fam_in_range(&self) -> bool {
        (0..16).contains(&self.eqtb.int_par(CUR_FAM_CODE))
    }

    /// §1173: `privileged` reports an illegal case in an internal mode.
    fn privileged(&mut self) -> bool {
        if self.mode > 0 {
            true
        } else {
            self.report_illegal_case();
            false
        }
    }

    pub(crate) fn report_illegal_case(&mut self) {
        self.you_cant();
        self.help(&[
            "Sorry, but I'm not programmed to handle this case;",
            "I'll just pretend that you didn't ask for it.",
            "If you're in the wrong mode, you might be able to",
            "return to the right one by typing `I}' or `I$' or `I\\par'.",
        ]);
        self.error();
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
        // §1173: a braced group that is exactly one accent noad replaces
        // the Ord wrapper whose nucleus it was scanning.
        if let Some(p) = p {
            if field == NoadField::Nucleus
                && self.nodes.link(p).is_none()
                && matches!(self.nodes.get(p), Some(Node::Noad(n)) if n.kind == ACCENT_NOAD)
                && matches!(self.cur_list.tail, Some(t) if t == noad)
                && matches!(self.nodes.get(noad), Some(Node::Noad(n)) if n.kind == ORD_NOAD)
            {
                let mut prev = None;
                let mut walk = self.cur_list.head;
                while let Some(w) = walk {
                    if w == noad {
                        break;
                    }
                    prev = Some(w);
                    walk = self.nodes.link(w);
                }
                match prev {
                    Some(pr) => self.nodes.set_link(pr, Some(p)),
                    None => self.cur_list.head = Some(p),
                }
                self.cur_list.tail = Some(p);
                self.nodes.free_node(noad);
                return;
            }
        }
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
            self.print_byte_public(character as i32);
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
            shared_zero: false,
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
        let strip_trailing_kern = match self.nodes.get(x) {
            Some(Node::HList(b)) => b.list.is_some_and(|q| {
                matches!(self.nodes.get(q), Some(Node::Char { .. }))
                    && self.nodes.link(q).is_some_and(|r| {
                        self.nodes.link(r).is_none()
                            && matches!(self.nodes.get(r), Some(Node::Kern { .. }))
                    })
            }),
            _ => false,
        };
        if strip_trailing_kern {
            if let Some(q) = self.nodes.detach_box_list(x) {
                if let Some(r) = self.nodes.link(q) {
                    self.nodes.free_node(r);
                    self.nodes.set_link(q, None);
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
            Some(Node::HList(_)) => self.nodes.detach_box_list(b),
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
            shared_zero: false,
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

    /// §680: `make_math_accent`.
    fn make_math_accent(&mut self, q: NodeId, ctx: MathCtx) {
        let accent_field = self.take_field(q, NoadField::Accent);
        let Some((f, mut c, mut info)) = self.fetch(&accent_field, ctx) else {
            self.set_field(q, NoadField::Accent, MathField::Empty);
            return;
        };
        let mut s = 0;
        let nucleus = self.field_value(q, NoadField::Nucleus);
        if matches!(nucleus, MathField::MathChar { .. }) {
            match self.fetch(&nucleus, ctx) {
                Some((nf, _nc, ni)) => {
                    if ni.tag == LIG_TAG {
                        s = self.math_accent_skew(nf, ni);
                    }
                }
                None => {
                    // fetch forgets an unavailable character.
                    self.set_field(q, NoadField::Nucleus, MathField::Empty);
                }
            }
        }
        let cramped = cramped_style(ctx.style);
        let mut x = self.clean_box(self.field_value(q, NoadField::Nucleus), cramped);
        let w = box_width(self, x);
        let mut h = box_height(self, x);
        // Switch to a larger accent if the font's list chain has one that
        // is not wider than the accentee.
        while info.tag == LIST_TAG {
            let y = info.remainder;
            if !self.font(f).char_exists(y) || self.font(f).char_width(y) > w {
                break;
            }
            c = y;
            info = self.font(f).char_info(y);
        }
        let x_height = self.font_param(f, 5).unwrap_or(0);
        let mut delta = if h < x_height { h } else { x_height };
        let has_scripts =
            !self.field_empty(q, NoadField::Sup) || !self.field_empty(q, NoadField::Sub);
        if has_scripts && matches!(self.field_value(q, NoadField::Nucleus), MathField::MathChar { .. })
        {
            // §680: swap the subscript and superscript into box x.
            self.nodes.flush_node_list(Some(x));
            let scripted = self.new_noad(ORD_NOAD);
            let (nucleus, sup, sub) = match self.nodes.get(q) {
                Some(Node::Noad(n)) => (n.nucleus.clone(), n.supscr.clone(), n.subscr.clone()),
                _ => (MathField::Empty, MathField::Empty, MathField::Empty),
            };
            if let Some(Node::Noad(n)) = self.nodes.get_mut(scripted) {
                n.nucleus = nucleus;
                n.supscr = sup;
                n.subscr = sub;
            }
            self.set_field(q, NoadField::Sup, MathField::Empty);
            self.set_field(q, NoadField::Sub, MathField::Empty);
            self.set_field(
                q,
                NoadField::Nucleus,
                MathField::SubMlist(Some(scripted)),
            );
            x = self.clean_box(MathField::SubMlist(Some(scripted)), ctx.style);
            delta += box_height(self, x) - h;
            h = box_height(self, x);
        }
        let y = self.char_box(f, c);
        let shift = s + half(w - box_width(self, y));
        self.set_shift(y, shift);
        if let Some(Node::HList(b)) | Some(Node::VList(b)) = self.nodes.get_mut(y) {
            b.width = 0;
        }
        let p = self.new_kern(-delta, NORMAL);
        self.nodes.set_link(p, Some(x));
        self.nodes.set_link(y, Some(p));
        let vb = self.vpack(Some(y), 0, PackMode::Additional, MAX_DIMEN);
        let xw = box_width(self, x);
        if let Some(Node::VList(b)) = self.nodes.get_mut(vb) {
            b.width = xw;
        }
        if box_height(self, vb) < h {
            let k = self.new_kern(h - box_height(self, vb), NORMAL);
            let list = match self.nodes.get(vb) {
                Some(Node::VList(b)) => b.list,
                _ => None,
            };
            self.nodes.set_link(k, list);
            if let Some(Node::VList(b)) = self.nodes.get_mut(vb) {
                b.list = Some(k);
                b.height = h;
            }
        }
        self.set_field(q, NoadField::Nucleus, MathField::SubBox(vb));
    }

    /// §680: the skew-char kern lookup in `make_math_accent`.
    fn math_accent_skew(&mut self, f: FontId, info: CharInfo) -> i32 {
        let skew = self.font(f).skew_char;
        let mut a = info.remainder as usize;
        if let Some(first) = self.font(f).lig_kern.get(a).copied() {
            if let Some(restart) = first.restart_index() {
                a = restart;
            }
        }
        loop {
            let Some(ins) = self.font(f).lig_kern.get(a).copied() else {
                return 0;
            };
            if ins.next_char as i32 == skew {
                if ins.op_byte >= KERN_FLAG && ins.skip_byte <= STOP_FLAG {
                    if let Some(idx) = ins.kern_index() {
                        return self.font(f).kern.get(idx).copied().unwrap_or(0);
                    }
                }
                return 0;
            }
            if ins.skip_byte >= STOP_FLAG {
                return 0;
            }
            a += ins.skip_byte as usize + 1;
        }
    }

    fn field_value(&self, q: NodeId, field: NoadField) -> MathField {
        match self.nodes.get(q) {
            Some(Node::Noad(n)) => n.field(field).clone(),
            _ => MathField::Empty,
        }
    }

    /// §680: `make_over`.
    fn make_over(&mut self, q: NodeId, ctx: MathCtx) {
        let nucleus = self.take_field(q, NoadField::Nucleus);
        let x = self.clean_box(nucleus, cramped_style(ctx.style));
        let drt = self.default_rule_thickness(ctx.size);
        let y = self.overbar(x, 3 * drt, drt);
        self.set_field(q, NoadField::Nucleus, MathField::SubBox(y));
    }

    /// §680: `make_under`.
    fn make_under(&mut self, q: NodeId, ctx: MathCtx) {
        let nucleus = self.take_field(q, NoadField::Nucleus);
        let x = self.clean_box(nucleus, ctx.style);
        let drt = self.default_rule_thickness(ctx.size);
        let p = self.new_kern(3 * drt, NORMAL);
        self.nodes.set_link(x, Some(p));
        let rule = self.fraction_rule(drt);
        self.nodes.set_link(p, Some(rule));
        let y = self.vpack(Some(x), 0, PackMode::Additional, MAX_DIMEN);
        let delta = box_height(self, y) + box_depth(self, y) + drt;
        let hx = box_height(self, x);
        if let Some(Node::VList(b)) = self.nodes.get_mut(y) {
            b.height = hx;
            b.depth = delta - b.height;
        }
        self.set_field(q, NoadField::Nucleus, MathField::SubBox(y));
    }

    /// §680: `make_vcenter`.
    fn make_vcenter(&mut self, q: NodeId, ctx: MathCtx) {
        let v = match self.nodes.get(q) {
            Some(Node::Noad(n)) => match n.nucleus {
                MathField::SubBox(id) => id,
                _ => {
                    self.print_err("This can't happen (vcenter)");
                    self.help(&["I'm broken. Please show this to someone who can fix it."]);
                    self.error();
                    return;
                }
            },
            _ => return,
        };
        let (height, depth) = match self.nodes.get(v) {
            Some(Node::VList(b)) => (b.height, b.depth),
            _ => {
                self.print_err("This can't happen (vcenter)");
                self.help(&["I'm broken. Please show this to someone who can fix it."]);
                self.error();
                return;
            }
        };
        let delta = height + depth;
        let axis = self.axis_height(ctx.size);
        if let Some(Node::VList(b)) = self.nodes.get_mut(v) {
            b.height = axis + half(delta);
            b.depth = delta - b.height;
        }
    }

    /// §680: `make_radical`.
    fn make_radical(&mut self, q: NodeId, ctx: MathCtx) {
        let nucleus = self.take_field(q, NoadField::Nucleus);
        let x = self.clean_box(nucleus, cramped_style(ctx.style));
        let drt = self.default_rule_thickness(ctx.size);
        let mut clr = if ctx.style < TEXT_STYLE {
            drt + self.math_x_height(ctx.size).abs() / 4
        } else {
            drt + drt.abs() / 4
        };
        let v = box_height(self, x) + box_depth(self, x) + clr + drt;
        let delim = match self.nodes.get(q) {
            Some(Node::Noad(n)) => n.left_delimiter,
            _ => Delimiter::default(),
        };
        let y = self.var_delimiter(delim, ctx.size, v);
        let delta = box_depth(self, y) - (box_height(self, x) + box_depth(self, x) + clr);
        if delta > 0 {
            clr += half(delta);
        }
        self.set_shift(y, -(box_height(self, x) + clr));
        let bar = self.overbar(x, clr, box_height(self, y));
        self.nodes.set_link(y, Some(bar));
        let h = self.hpack(Some(y), 0, PackMode::Additional);
        self.set_field(q, NoadField::Nucleus, MathField::SubBox(h));
    }

    /// §680: `make_fraction`.
    fn make_fraction(&mut self, q: NodeId, ctx: MathCtx) {
        let mut thickness = match self.nodes.get(q) {
            Some(Node::Noad(n)) => n.thickness,
            _ => 0,
        };
        let drt = self.default_rule_thickness(ctx.size);
        if thickness == DEFAULT_CODE {
            thickness = drt;
            if let Some(Node::Noad(n)) = self.nodes.get_mut(q) {
                n.thickness = thickness;
            }
        }
        let numerator = self.take_field(q, NoadField::Nucleus);
        let denominator = self.take_field(q, NoadField::Sub);
        let mut x = self.clean_box(numerator, num_style(ctx.style));
        let mut z = self.clean_box(denominator, denom_style(ctx.style));
        if box_width(self, x) < box_width(self, z) {
            let w = box_width(self, z);
            x = self.rebox(x, w);
        } else {
            let w = box_width(self, x);
            z = self.rebox(z, w);
        }
        let (mut shift_up, mut shift_down);
        if ctx.style < TEXT_STYLE {
            shift_up = self.math_sy(8, ctx.size);
            shift_down = self.math_sy(11, ctx.size);
        } else {
            shift_down = self.math_sy(12, ctx.size);
            shift_up = if thickness != 0 {
                self.math_sy(9, ctx.size)
            } else {
                self.math_sy(10, ctx.size)
            };
        }
        let axis = self.axis_height(ctx.size);
        let delta;
        if thickness == 0 {
            let clr = if ctx.style < TEXT_STYLE {
                7 * drt
            } else {
                3 * drt
            };
            delta = half(
                clr - ((shift_up - box_depth(self, x)) - (box_height(self, z) - shift_down)),
            );
            if delta > 0 {
                shift_up += delta;
                shift_down += delta;
            }
        } else {
            let clr = if ctx.style < TEXT_STYLE {
                3 * thickness
            } else {
                thickness
            };
            delta = half(thickness);
            let delta1 =
                clr - ((shift_up - box_depth(self, x)) - (axis + delta));
            let delta2 =
                clr - ((axis - delta) - (box_height(self, z) - shift_down));
            if delta1 > 0 {
                shift_up += delta1;
            }
            if delta2 > 0 {
                shift_down += delta2;
            }
        }
        let mut v = BoxNode::empty(box_width(self, x));
        v.height = shift_up + box_height(self, x);
        v.depth = box_depth(self, z) + shift_down;
        if thickness == 0 {
            let p = self.new_kern(
                (shift_up - box_depth(self, x)) - (box_height(self, z) - shift_down),
                NORMAL,
            );
            self.nodes.set_link(p, Some(z));
            self.nodes.set_link(x, Some(p));
        } else {
            let rule = self.fraction_rule(thickness);
            let p = self.new_kern(
                (axis - delta) - (box_height(self, z) - shift_down),
                NORMAL,
            );
            self.nodes.set_link(rule, Some(p));
            self.nodes.set_link(p, Some(z));
            let p = self.new_kern(
                (shift_up - box_depth(self, x)) - (axis + delta),
                NORMAL,
            );
            self.nodes.set_link(p, Some(rule));
            self.nodes.set_link(x, Some(p));
        }
        v.list = Some(x);
        let vb = self.nodes.alloc(Node::VList(v));
        let delim = if ctx.style < TEXT_STYLE {
            self.math_sy(20, ctx.size)
        } else {
            self.math_sy(21, ctx.size)
        };
        let (left, right) = match self.nodes.get(q) {
            Some(Node::Noad(n)) => (n.left_delimiter, n.right_delimiter),
            _ => (Delimiter::default(), Delimiter::default()),
        };
        let lbox = self.var_delimiter(left, ctx.size, delim);
        let rbox = self.var_delimiter(right, ctx.size, delim);
        self.nodes.set_link(lbox, Some(vb));
        self.nodes.set_link(vb, Some(rbox));
        let h = self.hpack(Some(lbox), 0, PackMode::Additional);
        if let Some(Node::Noad(n)) = self.nodes.get_mut(q) {
            n.new_hlist = Some(h);
        }
    }

    /// §680: `fraction_rule`.
    fn fraction_rule(&mut self, t: i32) -> NodeId {
        self.nodes.alloc(Node::Rule {
            width: NULL_FLAG,
            height: t,
            depth: 0,
        })
    }

    /// §680: `overbar`.
    fn overbar(&mut self, b: NodeId, k: i32, t: i32) -> NodeId {
        let p = self.new_kern(k, NORMAL);
        self.nodes.set_link(p, Some(b));
        let q = self.fraction_rule(t);
        self.nodes.set_link(q, Some(p));
        let p = self.new_kern(t, NORMAL);
        self.nodes.set_link(p, Some(q));
        self.vpack(Some(p), 0, PackMode::Additional, MAX_DIMEN)
    }

    /// §680: `char_box`.
    fn char_box(&mut self, f: FontId, c: u8) -> NodeId {
        let width = self.font(f).char_width(c) + self.font(f).char_italic(c);
        let height = self.font(f).char_height(c);
        let depth = self.font(f).char_depth(c);
        let ch = self.nodes.alloc(Node::Char {
            font: f,
            character: c,
        });
        let b = BoxNode {
            width,
            height,
            depth,
            list: Some(ch),
            ..BoxNode::empty(width)
        };
        self.nodes.alloc(Node::HList(b))
    }

    /// §680: `height_plus_depth`.
    fn height_plus_depth(&self, f: FontId, c: u8) -> i32 {
        self.font(f).char_height(c) + self.font(f).char_depth(c)
    }

    /// §680: `var_delimiter`, including TFM extensible recipes.
    fn var_delimiter(&mut self, d: Delimiter, s: u8, v: i32) -> NodeId {
        let mut f = FontId::NULL;
        let mut c = 0u8;
        let mut chosen_info = CharInfo::default();
        let mut w = 0i32;
        let mut large_attempt = false;
        let mut z = d.small_fam;
        let mut x = d.small_char;
        'outer: loop {
            if z != 0 || x != 0 {
                z = z.wrapping_add(s).wrapping_add(16);
                while z >= 16 {
                    z -= 16;
                    let sub = match z / 16 {
                        0 => FontSub::Text,
                        1 => FontSub::Script,
                        _ => FontSub::ScriptScript,
                    };
                    let g = self.eqtb.math_font(sub, (z % 16) as u16);
                    if g == FontId::NULL {
                        continue;
                    }
                    let font = self.font(g).clone();
                    if x < font.bc || x > font.ec {
                        continue;
                    }
                    let mut y = x;
                    loop {
                        let q = font.char_info(y);
                        if !q.exists() {
                            break;
                        }
                        if q.tag == EXT_TAG {
                            f = g;
                            c = y;
                            chosen_info = q;
                            break 'outer;
                        }
                        let u = font.heights[q.height_index as usize]
                            + font.depths[q.depth_index as usize];
                        if u > w {
                            f = g;
                            c = y;
                            chosen_info = q;
                            w = u;
                            if u >= v {
                                break 'outer;
                            }
                        }
                        if q.tag == LIST_TAG {
                            y = q.remainder;
                            if y < font.bc || y > font.ec {
                                break;
                            }
                            continue;
                        }
                        break;
                    }
                }
            }
            if large_attempt {
                break;
            }
            large_attempt = true;
            z = d.large_fam;
            x = d.large_char;
        }
        let b = if f != FontId::NULL {
            if chosen_info.tag == EXT_TAG {
                let recipe = self.font(f).exten[chosen_info.remainder as usize];
                self.extensible_box(f, recipe, v)
            } else {
                self.char_box(f, c)
            }
        } else {
            let width = self.eqtb.dimen_par(NULL_DELIMITER_SPACE_CODE);
            self.nodes.alloc(Node::HList(BoxNode::empty(width)))
        };
        let h = box_height(self, b);
        let depth = box_depth(self, b);
        self.set_shift(b, half(h - depth) - self.axis_height(s));
        b
    }

    /// §680: `<Construct an extensible character in a new box>`.
    fn extensible_box(&mut self, f: FontId, r: Exten, v: i32) -> NodeId {
        let rep = r.repeat;
        let u = self.height_plus_depth(f, rep);
        let width = {
            let q = self.font(f).char_info(rep);
            self.font(f).widths[q.width_index as usize]
                + self.font(f).italics[q.italic_index as usize]
        };
        let mut w = 0;
        if r.bottom != 0 {
            w += self.height_plus_depth(f, r.bottom);
        }
        if r.middle != 0 {
            w += self.height_plus_depth(f, r.middle);
        }
        if r.top != 0 {
            w += self.height_plus_depth(f, r.top);
        }
        let mut n = 0;
        if u > 0 {
            while w < v {
                w += u;
                n += 1;
                if r.middle != 0 {
                    w += u;
                }
            }
        }
        let mut b = BoxNode::empty(width);
        if r.bottom != 0 {
            self.stack_into_box(&mut b, f, r.bottom);
        }
        for _ in 0..n {
            self.stack_into_box(&mut b, f, rep);
        }
        if r.middle != 0 {
            self.stack_into_box(&mut b, f, r.middle);
            for _ in 0..n {
                self.stack_into_box(&mut b, f, rep);
            }
        }
        if r.top != 0 {
            self.stack_into_box(&mut b, f, r.top);
        }
        b.depth = w - b.height;
        self.nodes.alloc(Node::VList(b))
    }

    /// §680: `stack_into_box`.
    fn stack_into_box(&mut self, b: &mut BoxNode, f: FontId, c: u8) {
        let p = self.char_box(f, c);
        let h = box_height(self, p);
        let list = b.list;
        self.nodes.set_link(p, list);
        b.list = Some(p);
        b.height = h;
    }

    /// §680: `make_left_right`.
    fn make_left_right(&mut self, q: NodeId, style: u8, max_d: i32, max_h: i32) -> u8 {
        let cur_size = if style < SCRIPT_STYLE {
            TEXT_SIZE
        } else {
            16 * ((style - TEXT_STYLE) / 2)
        };
        let axis = self.axis_height(cur_size);
        let delta2 = max_d + axis;
        let mut delta1 = max_h + max_d - delta2;
        if delta2 > delta1 {
            delta1 = delta2;
        }
        let factor = self.eqtb.int_par(DELIMITER_FACTOR_CODE);
        let shortfall = self.eqtb.dimen_par(DELIMITER_SHORTFALL_CODE);
        let mut delta = (delta1 / 500) * factor;
        let delta2 = delta1 + delta1 - shortfall;
        if delta < delta2 {
            delta = delta2;
        }
        let d = match self.nodes.get(q) {
            Some(Node::Noad(n)) => n.left_delimiter,
            _ => Delimiter::default(),
        };
        let b = self.var_delimiter(d, cur_size, delta);
        if let Some(Node::Noad(n)) = self.nodes.get_mut(q) {
            n.new_hlist = Some(b);
        }
        if match self.nodes.get(q) {
            Some(Node::Noad(n)) => n.kind,
            _ => LEFT_NOAD,
        } == LEFT_NOAD
        {
            OPEN_NOAD
        } else {
            CLOSE_NOAD
        }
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
            Some(Node::Noad(n)) if (ORD_NOAD..=PUNCT_NOAD).contains(&n.kind) => match n.nucleus {
                MathField::MathChar {
                    fam: pfam,
                    character: pch,
                } if pfam == fam => pch,
                _ => return,
            },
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
                                self.convert_nucleus_and_scripts(id, ctx, None);
                            }
                            UNDER_NOAD => {
                                self.make_under(id, ctx);
                                self.convert_nucleus_and_scripts(id, ctx, None);
                            }
                            OVER_NOAD => {
                                self.make_over(id, ctx);
                                self.convert_nucleus_and_scripts(id, ctx, None);
                            }
                            ACCENT_NOAD => {
                                self.make_math_accent(id, ctx);
                                self.convert_nucleus_and_scripts(id, ctx, None);
                            }
                            VCENTER_NOAD => {
                                self.make_vcenter(id, ctx);
                                self.convert_nucleus_and_scripts(id, ctx, None);
                            }
                            OP_NOAD => {
                                let delta = self.make_op(id, ctx);
                                let subtype = match self.nodes.get(id) {
                                    Some(Node::Noad(n)) => n.subtype,
                                    _ => NOAD_NORMAL,
                                };
                                if subtype == NOAD_LIMITS {
                                    // §680: `make_op` already built the
                                    // displayed-limits hlist; the WEB goes
                                    // straight to `check_dimensions` so the
                                    // limits contribute to `max_h`/`max_d`.
                                    self.check_dimensions(id, &mut max_h, &mut max_d);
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
                        } else if kind == FRACTION_NOAD {
                            // `make_fraction` sets `new_hlist` directly.
                            self.check_dimensions(id, &mut max_h, &mut max_d);
                        }
                    }
                    r = Some(id);
                    r_type = match self.nodes.get(id) {
                        Some(Node::Noad(n)) => n.kind,
                        _ => kind,
                    };
                    // pdftex.web §680: a `right_noad` (including a
                    // `\middle`) is a left delimiter for the bin/ord context
                    // of the following noad, and the first pass resumes at
                    // the mlist's original style; only the second pass lets
                    // a preceding style node persist across the middle.
                    if r_type == RIGHT_NOAD {
                        r_type = LEFT_NOAD;
                        ctx = MathCtx::new(self, style);
                    }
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
                        let (mut n, mut f) = arith::x_over_n(ctx.mu, 0x10000, &mut arith_error);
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
                    self.print_err("pdflatex-rs: character node in a math list");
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

        self.math_second_pass(mlist, style, penalties, ctx, max_h, max_d)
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
        max_h: i32,
        max_d: i32,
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
                        LEFT_NOAD | RIGHT_NOAD => {
                            t = self.make_left_right(id, style, max_d, max_h);
                        }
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
                    let new_hlist = match self.nodes.get(id) {
                        Some(Node::Noad(noad)) => noad.new_hlist,
                        _ => None,
                    };
                    if let Some(h) = new_hlist {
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
                    // pdftex.web §680: after a `right_noad` (including
                    // `\middle`) the effective class for the next spacing
                    // decision is `open_noad`.
                    if n.kind == RIGHT_NOAD {
                        t = OPEN_NOAD;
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
    r.primitive("mathaccent", MATH_ACCENT, 0);
    r.primitive("overline", MATH_COMP, OVER_NOAD as i32);
    r.primitive("underline", MATH_COMP, UNDER_NOAD as i32);
    r.primitive("over", ABOVE, OVER_CODE);
    r.primitive("atop", ABOVE, ATOP_CODE);
    r.primitive("above", ABOVE, ABOVE_CODE);
    r.primitive("overwithdelims", ABOVE, DELIMITED_CODE + OVER_CODE);
    r.primitive("atopwithdelims", ABOVE, DELIMITED_CODE + ATOP_CODE);
    r.primitive("abovewithdelims", ABOVE, DELIMITED_CODE + ABOVE_CODE);
    r.primitive("radical", RADICAL, 0);
    r.primitive("left", LEFT_RIGHT, LEFT_NOAD as i32);
    r.primitive("right", LEFT_RIGHT, RIGHT_NOAD as i32);
    // pdftex.web §1120 (`etex.ch`): `\middle` shares the `left_right`
    // command with `\left`/`\right`; its chr code is `middle_noad` (1).
    r.primitive("middle", LEFT_RIGHT, MIDDLE_NOAD as i32);
    // tex.web §1173: `eqtb[frozen_right]:=eqtb[cur_val]`; off_save inserts
    // this frozen control sequence for a missing `\right`.
    r.frozen(FROZEN_RIGHT, "right", LEFT_RIGHT, RIGHT_NOAD as i32);
    r.primitive("vcenter", VCENTER, 0);
    r.primitive("eqno", EQ_NO, 0);
    r.primitive("leqno", EQ_NO, 1);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn middle_primitive_is_registered_as_a_left_right_noad() {
        // pdftex.web §1120 (`etex.ch`): `primitive("middle",left_right,
        // middle_noad)`; the chr code is right_noad subtype 1.
        let mut vm = Vm::new(BATCH_MODE, true).expect("test startup environment");
        let cs = vm.eqtb.id_lookup(b"middle");
        let meaning = vm.eqtb.meaning(cs);
        assert_eq!(meaning.cmd, LEFT_RIGHT);
        assert_eq!(meaning.payload.as_value(), MIDDLE_NOAD as i32);
        // The old `\left`/`\right` meanings are unchanged.
        let left = vm.eqtb.id_lookup(b"left");
        assert_eq!(vm.eqtb.meaning(left).payload.as_value(), LEFT_NOAD as i32);
        let right = vm.eqtb.id_lookup(b"right");
        assert_eq!(vm.eqtb.meaning(right).payload.as_value(), RIGHT_NOAD as i32);
    }

    #[test]
    fn math_code_fields_use_tex_bit_layout() {
        let mut vm = Vm::new(BATCH_MODE, true).expect("test startup environment");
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
    fn pre_display_size_counts_margin_kern_widths() {
        // pdftex.web:30657-30673 (`init_math`): a `margin_kern_node` advances
        // the natural width like a `kern_node`, but is not itself visible.
        // The preceding line's edge protrusion changes the short-display
        // decision, so omitting it moves a display onto the long skips.
        let mut vm = Vm::new(BATCH_MODE, true).expect("test startup environment");
        let build = |vm: &mut Vm, margin: Option<i32>| {
            let rule = vm.nodes.alloc(Node::Rule {
                width: 10_000,
                height: 0,
                depth: 0,
            });
            let first = if let Some(width) = margin {
                let kern = vm.nodes.alloc(Node::MarginKern {
                    width,
                    font: FontId::NULL,
                    character: 0,
                    side: MarginSide::Left,
                });
                vm.nodes.set_link(kern, Some(rule));
                kern
            } else {
                rule
            };
            let mut boxed = BoxNode::empty(0);
            boxed.list = Some(first);
            vm.nodes.alloc(Node::HList(boxed))
        };
        let with_margin = build(&mut vm, Some(-3942));
        let without_margin = build(&mut vm, None);
        assert_eq!(
            vm.pre_display_size(without_margin) - vm.pre_display_size(with_margin),
            3942,
            "pre_display_size must include the negative left-margin kern"
        );
    }

    #[test]
    fn second_pass_inserts_rel_penalty_and_frees_mlist() {
        let mut vm = Vm::new(BATCH_MODE, true).expect("test startup environment");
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
    fn constructed_math_noads_own_and_free_every_field() {
        use crate::eqtb::FontSub;
        use crate::fonts::FontInfo;

        let mut vm = Vm::new(BATCH_MODE, true).expect("test startup environment");
        let mut font = FontInfo::null();
        font.bc = 1;
        font.ec = 2;
        font.widths = vec![0, 10, 20];
        font.heights = vec![0, 5, 6];
        font.depths = vec![0, 1, 2];
        font.italics = vec![0, 0, 0];
        font.char_info.set(1, CharInfo {
            width_index: 1,
            height_index: 1,
            depth_index: 1,
            italic_index: 0,
            tag: 0,
            remainder: 0,
        });
        font.char_info.set(2, CharInfo {
            width_index: 2,
            height_index: 2,
            depth_index: 2,
            italic_index: 0,
            tag: 0,
            remainder: 0,
        });
        font.param_table = vm.alloc_font_param_table(vec![0; 22]);
        font.param_count = 22;
        vm.fonts.push(font);
        let fid = vm.font_ptr();
        for sub in [FontSub::Text, FontSub::Script, FontSub::ScriptScript] {
            for fam in 0..16 {
                vm.eqtb.set_math_font(sub, fam, fid);
            }
        }

        let char_field = MathField::MathChar {
            fam: 0,
            character: 1,
        };
        let ord = |character| {
            let mut n = NoadNode::new(ORD_NOAD);
            n.nucleus = MathField::MathChar { fam: 0, character };
            n
        };

        // Accent: nucleus and accent fields, plus scripts moved into the
        // accentee box.
        let script = vm.nodes.alloc(Node::Noad(ord(1)));
        let accent = vm.nodes.alloc(Node::Noad(NoadNode {
            accent: MathField::MathChar {
                fam: 0,
                character: 2,
            },
            nucleus: char_field.clone(),
            supscr: MathField::SubMlist(Some(script)),
            ..NoadNode::new(ACCENT_NOAD)
        }));
        let out = vm.mlist_to_hlist(Some(accent), TEXT_STYLE, false).unwrap();
        vm.nodes.flush_node_list(Some(out));
        assert_eq!(vm.nodes.live_count(), 0, "accent translation leaked");

        // Fraction with withdelims fields.
        let num = vm.nodes.alloc(Node::Noad(ord(1)));
        let den = vm.nodes.alloc(Node::Noad(ord(2)));
        let frac = vm.nodes.alloc(Node::Noad(NoadNode {
            nucleus: MathField::SubMlist(Some(num)),
            subscr: MathField::SubMlist(Some(den)),
            thickness: DEFAULT_CODE,
            left_delimiter: Delimiter {
                small_fam: 0,
                small_char: 1,
                large_fam: 0,
                large_char: 2,
            },
            right_delimiter: Delimiter {
                small_fam: 0,
                small_char: 2,
                large_fam: 0,
                large_char: 1,
            },
            ..NoadNode::new(FRACTION_NOAD)
        }));
        let out = vm.mlist_to_hlist(Some(frac), TEXT_STYLE, false).unwrap();
        vm.nodes.flush_node_list(Some(out));
        assert_eq!(vm.nodes.live_count(), 0, "fraction translation leaked");

        // A `\left...\right` pair with extensible/null delimiters.
        let mut left = NoadNode::new(LEFT_NOAD);
        left.left_delimiter = Delimiter {
            small_fam: 0,
            small_char: 1,
            large_fam: 0,
            large_char: 2,
        };
        let left = vm.nodes.alloc(Node::Noad(left));
        let inner = vm.nodes.alloc(Node::Noad(ord(1)));
        vm.nodes.set_link(left, Some(inner));
        let mut right = NoadNode::new(RIGHT_NOAD);
        right.left_delimiter = Delimiter {
            small_fam: 0,
            small_char: 2,
            large_fam: 0,
            large_char: 1,
        };
        let right = vm.nodes.alloc(Node::Noad(right));
        vm.nodes.set_link(left, Some(inner));
        vm.nodes.set_link(inner, Some(right));
        let out = vm.mlist_to_hlist(Some(left), TEXT_STYLE, false).unwrap();
        vm.nodes.flush_node_list(Some(out));
        assert_eq!(vm.nodes.live_count(), 0, "left/right translation leaked");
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
