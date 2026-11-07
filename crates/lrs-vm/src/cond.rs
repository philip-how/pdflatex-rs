//! Conditional processing (`tex.web` §487-510).
//!
//! Track B owns the complete conditional set.  Track D adds the file test
//! `\ifeof` and the stack machinery it needs; the remaining `\if...` tests
//! stay unregistered rather than pretending a value.

use crate::cmd::{FI_OR_ELSE, IF_TEST};
use crate::registry::Registry;
use crate::{READ_CLOSED, Vm};

// §510: `if_limit` values.
pub const IF_CODE: u8 = 1;
pub const FI_CODE: u8 = 2;
pub const ELSE_CODE: u8 = 3;
pub const OR_CODE: u8 = 4;

/// One level of the conditional stack (`if_node_size` in §510).
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct CondFrame {
    /// Upper bound on the `\fi`/`\else`/`\or` code that belongs here.
    pub limit: u8,
    /// The `\if...` code that started this level.
    pub code: i32,
    /// Line where the conditional began.
    pub line: i32,
}

impl Vm {
    // §510: pass_text.
    pub fn pass_text(&mut self) {
        let saved_status = self.scanner_status;
        self.scanner_status = crate::SKIPPING;
        let mut level = 0i32;
        loop {
            self.get_next();
            if self.cur_cmd == FI_OR_ELSE {
                if level == 0 {
                    break;
                }
                if self.cur_chr == FI_CODE as i32 {
                    level -= 1;
                }
            } else if self.cur_cmd == IF_TEST {
                level += 1;
            }
        }
        self.scanner_status = saved_status;
    }

    // §510: conditional.
    fn conditional(&mut self, b: bool) {
        let code = self.cur_chr;
        let line = self.current_line();
        self.if_stack.push(CondFrame {
            limit: IF_CODE,
            code,
            line,
        });
        if b {
            self.if_stack.last_mut().unwrap().limit = ELSE_CODE;
            return;
        }
        loop {
            self.pass_text();
            if self.if_stack.is_empty() {
                return;
            }
            if self.cur_chr == OR_CODE as i32 {
                self.print_err("Extra ");
                self.print_esc("or");
                self.help(&["I'm ignoring this; it doesn't match any \\if."]);
                self.error();
            } else if self.cur_chr == FI_CODE as i32 {
                self.if_stack.pop();
                return;
            } else {
                self.if_stack.last_mut().unwrap().limit = FI_CODE;
                return;
            }
        }
    }

    // §510: the `\fi_or_else` handler.
    fn terminate_conditional(&mut self) {
        let code = self.cur_chr as u8;
        let Some(frame) = self.if_stack.last() else {
            self.print_err("Extra ");
            self.print_cmd_chr(self.cur_cmd, self.cur_chr);
            self.help(&["I'm ignoring this; it doesn't match any \\if."]);
            self.error();
            return;
        };
        if code > frame.limit {
            if frame.limit == IF_CODE {
                self.insert_relax();
            } else {
                self.print_err("Extra ");
                self.print_cmd_chr(self.cur_cmd, self.cur_chr);
                self.help(&["I'm ignoring this; it doesn't match any \\if."]);
                self.error();
            }
        } else {
            while self.cur_chr != FI_CODE as i32 {
                self.pass_text();
            }
            self.if_stack.pop();
        }
    }
}

pub fn expand_if(vm: &mut Vm) {
    // §510: if_eof_code = 13.
    if vm.cur_chr == 13 {
        vm.scan_four_bit_int();
        let n = vm.cur_val.int() as usize;
        let b = n < vm.read_open.len() && vm.read_open[n] == READ_CLOSED;
        vm.conditional(b);
    } else {
        vm.unimplemented("\\if...");
    }
}

pub fn expand_fi_or_else(vm: &mut Vm) {
    vm.terminate_conditional();
}

pub fn register(r: &mut Registry) {
    r.primitive("ifeof", IF_TEST, 13);
    r.primitive("else", FI_OR_ELSE, ELSE_CODE as i32);
    r.primitive("fi", FI_OR_ELSE, FI_CODE as i32);
    r.expand_handler(IF_TEST, expand_if);
    r.expand_handler(FI_OR_ELSE, expand_fi_or_else);
}
