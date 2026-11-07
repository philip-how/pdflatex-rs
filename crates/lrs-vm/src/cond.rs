//! Conditionals (`tex.web` §487-510, `etex.ch`).
//!
//! Track B owns the conditional stack and the `\if...` handlers.  Until they
//! land, the dispatcher entries report the same error as before rather than
//! pretending a condition was evaluated.

use crate::Vm;
use crate::cmd::{FI_OR_ELSE, IF_TEST};
use crate::registry::Registry;

pub fn expand_if(vm: &mut Vm) {
    vm.unimplemented("\\if...");
}

pub fn expand_fi_or_else(vm: &mut Vm) {
    vm.unimplemented("\\fi/\\else");
}

pub fn register(r: &mut Registry) {
    r.expand_handler(IF_TEST, expand_if);
    r.expand_handler(FI_OR_ELSE, expand_fi_or_else);
}
