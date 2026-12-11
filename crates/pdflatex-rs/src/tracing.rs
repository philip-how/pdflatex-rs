//! Tracing and `\show` diagnostics (`tex.web` §1296, `etex.ch`).

use crate::cmd::*;
use crate::eqtb::*;
use crate::ids::*;
use crate::registry::Registry;
use crate::token::Token;
use crate::{BATCH_MODE, NO_PRINT, TERM_AND_LOG, TERM_ONLY, TokenList, Vm};

impl Vm {
    /// `tex.web` §301: the current `input_ptr`.  Our stack keeps the bottom
    /// terminal level at index 0, so the depth is one less than its length.
    fn input_ptr(&self) -> usize {
        self.input_stack.len().saturating_sub(1)
    }

    /// `tracingstacklevels.ch`: `\tracingmacros` logging is truncated once
    /// the input nesting level reaches `\tracingstacklevels`.
    fn tracing_stack_visible(&self) -> bool {
        let levels = self.eqtb.int_par(TRACING_STACK_LEVELS_CODE);
        levels == 0 || (levels > 0 && self.input_ptr() < levels as usize)
    }

    /// `tracingstacklevels.ch` <Show the text of the macro being expanded>:
    /// prefix full expansions with `~` and one dot per input level, or with
    /// `~~` and the control sequence alone when truncated.
    pub(crate) fn trace_macro_expansion(&mut self, body: TokenList) {
        let levels = self.eqtb.int_par(TRACING_STACK_LEVELS_CODE);
        self.begin_diagnostic();
        if levels > 0 {
            let depth = self.input_ptr();
            if depth < levels as usize {
                self.print_ln();
                self.print_char(b'~' as i32);
                for _ in 0..depth {
                    self.print_char(b'.' as i32);
                }
                self.print_cs(self.warning_index);
                self.token_show(body);
            } else {
                self.print_char(b'~' as i32);
                self.print_char(b'~' as i32);
                self.print_cs(self.warning_index);
            }
        } else {
            self.print_ln();
            self.print_cs(self.warning_index);
            self.token_show(body);
        }
        self.end_diagnostic(false);
    }

    /// `tracingstacklevels.ch` <Tidy up the parameter...>: no argument line is
    /// shown once the expansion is truncated.
    pub(crate) fn trace_macro_argument(&mut self, match_chr: u8, n: usize, param: &[Token]) {
        if !self.tracing_stack_visible() {
            return;
        }
        self.begin_diagnostic();
        self.print_nl("");
        self.print_char(match_chr as i32);
        self.print_int(n as i32);
        self.print_str("<-");
        self.show_token_list(param, 0, None, 1000);
        self.end_diagnostic(false);
    }

    /// `tracingstacklevels.ch` in `start_input`: `\input` counts as an input
    /// level even when `\tracingmacros` is zero.
    pub(crate) fn trace_input(&mut self, name: &str, ext: &str) {
        let levels = self.eqtb.int_par(TRACING_STACK_LEVELS_CODE);
        if levels <= 0 {
            return;
        }
        self.begin_diagnostic();
        self.print_ln();
        self.print_char(b'~' as i32);
        // `v := input_ptr-1` after the new file level has been pushed.
        let v = self.input_ptr().saturating_sub(1);
        if v < levels as usize {
            for _ in 0..v {
                self.print_char(b'.' as i32);
            }
        } else {
            self.print_char(b'~' as i32);
        }
        self.print_str("INPUT ");
        self.print_str(name);
        self.print_str(ext);
        self.print_ln();
        self.end_diagnostic(false);
    }

    /// `showstream.ch` <Adjust selector based on show_stream>: only an open
    /// write stream in 0..15 participates; closed streams and 16 stay normal.
    fn adjust_show_selector(&mut self) {
        let stream = self.eqtb.int_par(SHOW_STREAM_CODE);
        if stream >= 0 && stream < NO_PRINT as i32 && self.host.is_out_open(stream as u8) {
            self.selector = stream as u8;
        }
    }

    // §1296: \show and friends.
    pub(crate) fn show_whatever(&mut self) {
        let c = self.cur_chr;
        let mut long_form = false;
        match c {
            0 => {
                self.get_token();
                self.adjust_show_selector();
                self.print_nl("> ");
                if self.cur_cs != CsId::NONE {
                    self.sprint_cs(self.cur_cs);
                    self.print_char(b'=' as i32);
                }
                self.print_meaning();
            }
            1 => {
                // etex.ch §49.1296: \showbox scans an extended register.
                self.scan_register_num();
                let n = self.cur_val.int();
                let box_reg = self.eqtb.box_regs.get(n as u16);
                self.adjust_show_selector();
                self.begin_diagnostic();
                self.print_nl("> \\box");
                self.print_int(n);
                self.print_char(b'=' as i32);
                match box_reg {
                    None => self.print_str("void"),
                    Some(b) => self.show_box(b),
                }
                long_form = true;
            }
            2 | 5 => {
                let list = self.the_toks();
                self.adjust_show_selector();
                self.print_nl("> ");
                self.token_show(list);
            }
            3 => {
                self.adjust_show_selector();
                self.begin_diagnostic();
                self.show_activities();
                long_form = true;
            }
            4 => {
                self.adjust_show_selector();
                self.begin_diagnostic();
                self.show_save_groups();
                long_form = true;
            }
            6 => {
                self.adjust_show_selector();
                self.begin_diagnostic();
                self.show_ifs();
                long_form = true;
            }
            _ => {}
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
        // `showstream.ch` common ending: a redirected \show is not an error.
        // Restore the selector from the interaction mode and log state.
        if self.selector < NO_PRINT {
            self.print_ln();
            self.selector = if self.interaction == BATCH_MODE {
                NO_PRINT
            } else {
                TERM_ONLY
            };
            if self.log_opened {
                self.selector += 2;
            }
            return;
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
}

/// Register implemented diagnostics.
pub fn register(r: &mut Registry) {
    r.primitive("show", XRAY, 0);
    r.primitive("showbox", XRAY, 1);
    r.primitive("showthe", XRAY, 2);
    r.primitive("showlists", XRAY, 3);
    r.primitive("showgroups", XRAY, 4);
    r.primitive("showifs", XRAY, 6);
}
