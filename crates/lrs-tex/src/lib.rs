//! TeX tokenization, macro expansion, and LaTeX parsing.

pub mod ast;
pub mod diag;
pub mod expander;
pub mod lexer;
pub mod math;
pub mod parser;
pub mod symbols;
pub mod token;

pub use ast::*;
pub use diag::{Diagnostic, Diagnostics, Severity};
pub use lexer::lex;
pub use parser::{parse, ParseOptions};

/// A stable hash of a hashable value.  Cache keys only need to be stable within
/// one process, but keeping this in one place makes it easy to swap hashers.
pub fn hash<T: std::hash::Hash>(value: &T) -> u64 {
    use std::hash::Hasher;
    let mut h = std::collections::hash_map::DefaultHasher::new();
    value.hash(&mut h);
    h.finish()
}
