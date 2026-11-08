//! Math-mode entry and exit (`tex.web` §1136-1137, §1173).
//!
//! The mode/group transitions of `$...$` are ported here so that
//! `\ifmmode` and `\ifinner` behave correctly inside boxes.  Building the
//! math list itself belongs to the typesetting milestone; this module only
//! maintains the semantic nest and save stack, and flushes an empty list.

use crate::Vm;
use crate::cmd::*;
use crate::eqtb::*;
use crate::token::*;

impl Vm {
    /// `hmode+math_shift` / `mmode+math_shift` (§1136-1137).
    pub(crate) fn math_shift(&mut self) {
        if self.mode.abs() == HMODE {
            self.init_math();
        } else if self.mode.abs() == MMODE && self.eqtb.cur_group == MATH_SHIFT_GROUP {
            self.after_math();
        } else {
            self.off_save_math();
        }
    }

    // §1137: init_math.
    fn init_math(&mut self) {
        self.get_token();
        if self.cur_cmd == MATH_SHIFT && self.mode > 0 {
            // Display math needs the paragraph builder and display lists,
            // which are part of the typesetting milestone.
            self.unimplemented("display math ($$...$$)");
            return;
        }
        self.back_input();
        self.push_math();
        let every = self.eqtb.toks_par(EVERY_MATH_LOC);
        if !every.is_empty() {
            self.begin_token_list(every, EVERY_MATH_TEXT);
        }
    }

    // §1136: push_math.
    fn push_math(&mut self) {
        self.push_nest();
        self.mode = -MMODE;
        self.cur_list.mode = self.mode;
        self.new_save_level(MATH_SHIFT_GROUP);
    }

    // §1173: after_math, restricted to the inline, empty-list case.
    fn after_math(&mut self) {
        // fin_mlist / mlist_to_hlist are not part of this milestone; the
        // (empty) math nest is flushed and the mode returns to horizontal.
        self.pop_nest();
        self.unsave();
    }

    fn off_save_math(&mut self) {
        self.print_err("Missing $ inserted");
        self.help(&[
            "I've inserted a begin-math/end-math symbol since I think",
            "you left one out. Proceed, with fingers crossed.",
        ]);
        self.cur_tok = Token::math_shift();
        self.back_input();
        self.error();
    }
}
