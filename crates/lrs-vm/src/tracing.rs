//! Tracing and `\show` diagnostics (`tex.web` §1296, `etex.ch`).

use crate::cmd::*;
use crate::eqtb::*;
use crate::ids::*;
use crate::registry::Registry;
use crate::{TERM_AND_LOG, TERM_ONLY, Vm};

impl Vm {
    // §1296: \show and friends.
    pub(crate) fn show_whatever(&mut self) {
        let c = self.cur_chr;
        let mut long_form = false;
        match c {
            0 => {
                self.get_token();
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
                self.begin_diagnostic();
                self.print_nl("> \\box");
                self.print_int(n);
                self.print_char(b'=' as i32);
                match self.eqtb.box_regs.get(n as u16) {
                    None => self.print_str("void"),
                    Some(b) => self.show_box(b),
                }
                long_form = true;
            }
            2 | 5 => {
                let list = self.the_toks();
                self.print_nl("> ");
                self.token_show(list);
            }
            3 => {
                self.begin_diagnostic();
                self.show_activities();
                long_form = true;
            }
            4 => {
                self.begin_diagnostic();
                self.show_save_groups();
                long_form = true;
            }
            6 => {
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
