//! Conditionals (`tex.web` §487-510, `etex.ch`).
//!
//! No conditional primitive is registered yet: an unimplemented `\if` must
//! stay undefined rather than pretend to evaluate.  The module exists so the
//! conditional stack and handlers land here.

use crate::registry::Registry;

pub fn register(_r: &mut Registry) {}
