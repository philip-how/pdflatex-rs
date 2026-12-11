//! e-TeX expressions (`etex.ch` §27.494-27.510).
//!
//! The recursive structure mirrors `scan_expr`: a parenthesized
//! subexpression starts a new level, while the operators are evaluated with
//! TeX's exact integer algorithms (`add_or_sub`, `quotient`, `fract`).

use crate::Vm;
use crate::cmd::*;
use crate::eqtb::GlueSpec;
use crate::registry::Registry;
use crate::scan::{ScannedValue, ValueLevel};

// eTeX `last_item` codes, canonical `pdftex.web` §51 numbering: the shared
// values live in `scan` and the expression codes follow `eTeX_expr`.
pub const ETEX_INT: i32 = crate::scan::ETEX_VERSION_CODE;
pub const ETEX_DIM: i32 = crate::scan::FONT_CHAR_WD_CODE;
pub const ETEX_GLUE: i32 = crate::scan::MU_TO_GLUE_CODE;
pub const ETEX_MU: i32 = crate::scan::GLUE_TO_MU_CODE;
pub const ETEX_EXPR: i32 = crate::scan::NUM_EXPR_CODE;

pub const CURRENT_IF_LEVEL_CODE: i32 = crate::scan::CURRENT_IF_LEVEL_CODE;
pub const CURRENT_IF_TYPE_CODE: i32 = crate::scan::CURRENT_IF_TYPE_CODE;
pub const CURRENT_IF_BRANCH_CODE: i32 = crate::scan::CURRENT_IF_BRANCH_CODE;
pub const GLUE_STRETCH_ORDER_CODE: i32 = crate::scan::GLUE_STRETCH_ORDER_CODE;
pub const GLUE_SHRINK_ORDER_CODE: i32 = crate::scan::GLUE_SHRINK_ORDER_CODE;
pub const GLUE_STRETCH_CODE: i32 = crate::scan::GLUE_STRETCH_CODE;
pub const GLUE_SHRINK_CODE: i32 = crate::scan::GLUE_SHRINK_CODE;
pub const MU_TO_GLUE_CODE: i32 = crate::scan::MU_TO_GLUE_CODE;
pub const GLUE_TO_MU_CODE: i32 = crate::scan::GLUE_TO_MU_CODE;

pub const NUM_EXPR_CODE: i32 = crate::scan::NUM_EXPR_CODE;
pub const DIM_EXPR_CODE: i32 = crate::scan::DIM_EXPR_CODE;
pub const GLUE_EXPR_CODE: i32 = crate::scan::GLUE_EXPR_CODE;
pub const MU_EXPR_CODE: i32 = crate::scan::MU_EXPR_CODE;

pub const MAX_DIMEN: i32 = 0x3FFF_FFFF;
pub const INFINITY: i32 = i32::MAX;

const EXPR_NONE: u8 = 0;
const EXPR_ADD: u8 = 1;
const EXPR_SUB: u8 = 2;
const EXPR_MULT: u8 = 3;
const EXPR_DIV: u8 = 4;
const EXPR_SCALE: u8 = 5;

#[derive(Clone, Copy, Debug)]
enum Val {
    Int(i32),
    Glue(GlueSpec),
}

impl Val {
    fn zero(level: ValueLevel) -> Val {
        if level >= ValueLevel::Glue {
            Val::Glue(GlueSpec::default())
        } else {
            Val::Int(0)
        }
    }
    fn int(self) -> i32 {
        match self {
            Val::Int(v) => v,
            Val::Glue(_) => 0,
        }
    }
    fn glue(self) -> GlueSpec {
        match self {
            Val::Glue(g) => g,
            Val::Int(_) => GlueSpec::default(),
        }
    }
}

fn normalize_glue(g: &mut GlueSpec) {
    if g.stretch == 0 {
        g.stretch_order = 0;
    }
    if g.shrink == 0 {
        g.shrink_order = 0;
    }
}

/// `add_or_sub` (`etex.ch` §27.507).
fn add_or_sub(x: i32, y: i32, max_answer: i32, negative: bool, error: &mut bool) -> i32 {
    let y = if negative { -y } else { y };
    if x >= 0 {
        if y <= max_answer - x {
            x + y
        } else {
            *error = true;
            0
        }
    } else if y >= -max_answer - x {
        x + y
    } else {
        *error = true;
        0
    }
}

/// `quotient` (`etex.ch` §27.508).
fn quotient(n: i32, d: i32, error: &mut bool) -> i32 {
    if d == 0 {
        *error = true;
        return 0;
    }
    let mut negative = d < 0;
    let d = d.wrapping_abs();
    let mut n = n;
    if n < 0 {
        n = n.wrapping_neg();
        negative = !negative;
    }
    let mut a = n / d;
    n -= a * d;
    let d = n - d;
    if d + n >= 0 {
        a += 1;
    }
    if negative { -a } else { a }
}

/// `fract` (`etex.ch` §27.508): `floor(x*n/d + 1/2)`.
fn fract(x: i32, n: i32, d: i32, max_answer: i32, error: &mut bool) -> i32 {
    if d == 0 {
        *error = true;
        return 0;
    }
    let mut negative = d < 0;
    let d = d.wrapping_abs();
    let mut x = x;
    if x < 0 {
        x = x.wrapping_neg();
        negative = !negative;
    } else if x == 0 {
        return 0;
    }
    let mut n = n;
    if n < 0 {
        n = n.wrapping_neg();
        negative = !negative;
    }
    let mut a;
    let mut t = n / d;
    if t > max_answer / x {
        *error = true;
        return 0;
    }
    a = t * x;
    n -= t * d;
    if n == 0 {
        return if negative { -a } else { a };
    }
    t = x / d;
    if t > (max_answer - a) / n {
        *error = true;
        return 0;
    }
    a += t * n;
    x -= t * d;
    if x == 0 {
        return if negative { -a } else { a };
    }
    if x < n {
        std::mem::swap(&mut x, &mut n);
    }
    // Compute f = floor(x*n/d + 1/2) for 0 < n <= x < d.
    let mut f = 0i32;
    let mut r = (d / 2) - d;
    let h = -r;
    loop {
        if n & 1 != 0 {
            r += x;
            if r >= 0 {
                r -= d;
                f += 1;
            }
        }
        n /= 2;
        if n == 0 {
            break;
        }
        if x < h {
            x += x;
        } else {
            let t = x - d;
            x = t + x;
            f += n;
            if x < n {
                if x == 0 {
                    break;
                }
                std::mem::swap(&mut x, &mut n);
            }
        }
    }
    if f > max_answer - a {
        *error = true;
        return 0;
    }
    a += f;
    if negative { -a } else { a }
}

impl Vm {
    fn expr_next_nonblank(&mut self) {
        loop {
            self.get_x_token();
            if self.cur_cmd != SPACER {
                break;
            }
        }
    }

    fn scan_expr_factor(&mut self, level: ValueLevel) -> Val {
        self.expr_next_nonblank();
        if self.cur_tok.is_other(b'(') {
            return self.scan_expr_level(level, false);
        }
        self.back_input();
        match level {
            ValueLevel::Int => {
                self.scan_int();
                Val::Int(self.cur_val.int())
            }
            ValueLevel::Dimen => {
                self.scan_normal_dimen();
                Val::Int(self.cur_val.int())
            }
            ValueLevel::Glue => Val::Glue(self.scan_glue(ValueLevel::Glue)),
            _ => Val::Glue(self.scan_glue(ValueLevel::MuGlue)),
        }
    }

    /// `@<Scan the next operator and set |o|@>` (`etex.ch` §27.505).
    fn scan_expr_operator(&mut self, top: bool) -> u8 {
        self.expr_next_nonblank();
        if self.cur_tok.is_other(b'+') {
            EXPR_ADD
        } else if self.cur_tok.is_other(b'-') {
            EXPR_SUB
        } else if self.cur_tok.is_other(b'*') {
            EXPR_MULT
        } else if self.cur_tok.is_other(b'/') {
            EXPR_DIV
        } else {
            if top {
                if self.cur_cmd != RELAX {
                    self.back_input();
                }
            } else if !self.cur_tok.is_other(b')') {
                self.print_err("Missing ) inserted for expression");
                self.help(&["I was expecting to see `+', `-', `*', `/', or `)'. Didn't."]);
                self.back_error();
            }
            EXPR_NONE
        }
    }

    /// `@<Make sure that |f| is in the proper range@>`.
    fn check_expr_range(&mut self, f: Val, level: ValueLevel, s: u8, error: &mut bool) {
        if level == ValueLevel::Int || s > EXPR_SUB {
            if f.int() > INFINITY || f.int() < -INFINITY {
                *error = true;
            }
        } else if level == ValueLevel::Dimen {
            if f.int().wrapping_abs() > MAX_DIMEN {
                *error = true;
            }
        } else {
            let g = f.glue();
            if g.width.wrapping_abs() > MAX_DIMEN
                || g.stretch.wrapping_abs() > MAX_DIMEN
                || g.shrink.wrapping_abs() > MAX_DIMEN
            {
                *error = true;
            }
        }
    }

    fn expr_combine(
        &mut self,
        mut e: Val,
        t: Val,
        r: u8,
        level: ValueLevel,
        error: &mut bool,
    ) -> Val {
        let negative = r == EXPR_SUB;
        if level == ValueLevel::Int {
            return Val::Int(add_or_sub(e.int(), t.int(), INFINITY, negative, error));
        }
        if level == ValueLevel::Dimen {
            return Val::Int(add_or_sub(e.int(), t.int(), MAX_DIMEN, negative, error));
        }
        let g = e.glue();
        let h = t.glue();
        let mut out = GlueSpec {
            width: add_or_sub(g.width, h.width, MAX_DIMEN, negative, error),
            ..g
        };
        if g.stretch_order == h.stretch_order {
            out.stretch = add_or_sub(g.stretch, h.stretch, MAX_DIMEN, negative, error);
        } else if g.stretch_order < h.stretch_order && h.stretch != 0 {
            out.stretch = if negative { -h.stretch } else { h.stretch };
            out.stretch_order = h.stretch_order;
        }
        if g.shrink_order == h.shrink_order {
            out.shrink = add_or_sub(g.shrink, h.shrink, MAX_DIMEN, negative, error);
        } else if g.shrink_order < h.shrink_order && h.shrink != 0 {
            out.shrink = if negative { -h.shrink } else { h.shrink };
            out.shrink_order = h.shrink_order;
        }
        normalize_glue(&mut out);
        e = Val::Glue(out);
        e
    }

    fn expr_mult(&mut self, t: Val, f: i32, level: ValueLevel, error: &mut bool) -> Val {
        let max = if level == ValueLevel::Int {
            INFINITY
        } else {
            MAX_DIMEN
        };
        let mul = |x: i32, err: &mut bool| crate::arith::mult_and_add(x, f, 0, max, err);
        if level < ValueLevel::Glue {
            Val::Int(mul(t.int(), error))
        } else {
            let g = t.glue();
            Val::Glue(GlueSpec {
                width: mul(g.width, error),
                stretch: mul(g.stretch, error),
                shrink: mul(g.shrink, error),
                ..g
            })
        }
    }

    fn expr_div(&mut self, t: Val, f: i32, level: ValueLevel, error: &mut bool) -> Val {
        if level < ValueLevel::Glue {
            Val::Int(quotient(t.int(), f, error))
        } else {
            let g = t.glue();
            Val::Glue(GlueSpec {
                width: quotient(g.width, f, error),
                stretch: quotient(g.stretch, f, error),
                shrink: quotient(g.shrink, f, error),
                ..g
            })
        }
    }

    fn expr_scale(&mut self, t: Val, n: i32, f: i32, level: ValueLevel, error: &mut bool) -> Val {
        let max = if level == ValueLevel::Int {
            INFINITY
        } else {
            MAX_DIMEN
        };
        let sc = |x: i32, err: &mut bool| fract(x, n, f, max, err);
        if level < ValueLevel::Glue {
            Val::Int(sc(t.int(), error))
        } else {
            let g = t.glue();
            Val::Glue(GlueSpec {
                width: sc(g.width, error),
                stretch: sc(g.stretch, error),
                shrink: sc(g.shrink, error),
                ..g
            })
        }
    }

    /// One expression level (`scan_expr`, `etex.ch` §27.506).
    fn scan_expr_level(&mut self, initial: ValueLevel, top: bool) -> Val {
        let level = initial;
        let (mut r, mut s) = (EXPR_NONE, EXPR_NONE);
        let mut e = Val::zero(level);
        let mut t = Val::zero(level);
        let mut n = 0i32;
        let mut error = false;
        loop {
            // `continue:`
            let o_type = if s == EXPR_NONE {
                level
            } else {
                ValueLevel::Int
            };
            let mut f = self.scan_expr_factor(o_type);
            // `found:`
            let mut o = self.scan_expr_operator(top);
            self.check_expr_range(f, level, s, &mut error);
            match s {
                EXPR_NONE => {
                    if level >= ValueLevel::Glue && o != EXPR_NONE {
                        let mut g = f.glue();
                        g.shared_zero = false; // e-TeX new_spec before arithmetic.
                        normalize_glue(&mut g);
                        t = Val::Glue(g);
                    } else {
                        t = f;
                    }
                }
                EXPR_MULT => {
                    if o == EXPR_DIV {
                        n = f.int();
                        o = EXPR_SCALE;
                    } else {
                        t = self.expr_mult(t, f.int(), level, &mut error);
                    }
                }
                EXPR_DIV => {
                    t = self.expr_div(t, f.int(), level, &mut error);
                }
                EXPR_SCALE => {
                    t = self.expr_scale(t, n, f.int(), level, &mut error);
                }
                _ => {}
            }
            if o > EXPR_SUB {
                s = o;
            } else {
                // Evaluate the current expression.
                s = EXPR_NONE;
                if r == EXPR_NONE {
                    e = t;
                } else {
                    e = self.expr_combine(e, t, r, level, &mut error);
                }
                r = o;
            }
            if o == EXPR_NONE {
                break;
            }
            // A parenthesized subexpression returns f and then continues at
            // `found`; the recursion above has already consumed `)` in the
            // operator scan, so there is nothing else to do here.
            let _ = &mut f;
        }
        if error {
            e = Val::zero(level);
        }
        self.expr_had_error |= error;
        e
    }

    /// `scan_expr` (`etex.ch` §27.506).  Sets `cur_val` and reports
    /// arithmetic overflow once, at the end.
    pub fn scan_expr(&mut self, level: ValueLevel) {
        self.expr_had_error = false;
        let result = self.scan_expr_level(level, true);
        if self.expr_had_error {
            self.print_err("Arithmetic overflow");
            self.help(&[
                "I can't evaluate this expression,",
                "since the result is out of range.",
            ]);
            self.error();
        }
        self.cur_val = match level {
            ValueLevel::Int => ScannedValue::Int(result.int()),
            ValueLevel::Dimen => ScannedValue::Dimen(result.int()),
            ValueLevel::Glue => ScannedValue::Glue(result.glue()),
            _ => ScannedValue::MuGlue(result.glue()),
        };
    }
}

/// `\numexpr`, `\dimexpr`, `\glueexpr`, `\muexpr` are `last_item`
/// commands; this helper maps their code to an expression level.
pub fn expr_level(code: i32) -> Option<ValueLevel> {
    match code {
        NUM_EXPR_CODE => Some(ValueLevel::Int),
        DIM_EXPR_CODE => Some(ValueLevel::Dimen),
        GLUE_EXPR_CODE => Some(ValueLevel::Glue),
        MU_EXPR_CODE => Some(ValueLevel::MuGlue),
        _ => None,
    }
}

pub fn register(r: &mut Registry) {
    r.primitive("numexpr", LAST_ITEM, NUM_EXPR_CODE);
    r.primitive("dimexpr", LAST_ITEM, DIM_EXPR_CODE);
    r.primitive("glueexpr", LAST_ITEM, GLUE_EXPR_CODE);
    r.primitive("muexpr", LAST_ITEM, MU_EXPR_CODE);
    r.primitive("gluestretch", LAST_ITEM, GLUE_STRETCH_CODE);
    r.primitive("glueshrink", LAST_ITEM, GLUE_SHRINK_CODE);
    r.primitive("gluestretchorder", LAST_ITEM, GLUE_STRETCH_ORDER_CODE);
    r.primitive("glueshrinkorder", LAST_ITEM, GLUE_SHRINK_ORDER_CODE);
    r.primitive("mutoglue", LAST_ITEM, MU_TO_GLUE_CODE);
    r.primitive("gluetomu", LAST_ITEM, GLUE_TO_MU_CODE);
    r.primitive("currentiflevel", LAST_ITEM, CURRENT_IF_LEVEL_CODE);
    r.primitive("currentiftype", LAST_ITEM, CURRENT_IF_TYPE_CODE);
    r.primitive("currentifbranch", LAST_ITEM, CURRENT_IF_BRANCH_CODE);
}
