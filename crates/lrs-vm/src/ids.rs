//! Shared interpreter handles.
//!
//! These are opaque newtypes, not integers: code outside the owning module
//! must go through the typed APIs.  They stay plain `u32`/`Rc` data so the
//! whole interpreter state can be snapshotted later.

use std::rc::Rc;

use crate::token::Token;

/// Interned control-sequence name (`tex.web` §256).  The low ids are fixed:
/// active characters, one-character control sequences and the frozen
/// primitives.  Multiletter names are allocated from `hash_base` upwards
/// with no fixed ceiling.
#[derive(
    Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, serde::Serialize, serde::Deserialize,
)]
pub struct CsId(pub u32);

impl CsId {
    /// `cur_cs = 0` means "the current token is not a control sequence".
    pub const NONE: CsId = CsId(0);
}

/// A shareable, immutable token list (`tex.web` §200).  Cloning the handle
/// shares the list; the last reference frees it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct TokenList(pub Rc<[Token]>);

impl serde::Serialize for TokenList {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serde::Serialize::serialize(self.0.as_ref(), serializer)
    }
}

impl<'de> serde::Deserialize<'de> for TokenList {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<TokenList, D::Error> {
        let tokens: Vec<Token> = serde::Deserialize::deserialize(deserializer)?;
        Ok(TokenList::new(tokens))
    }
}

impl std::ops::Index<usize> for TokenList {
    type Output = Token;
    fn index(&self, index: usize) -> &Token {
        &self.0[index]
    }
}

impl Default for TokenList {
    fn default() -> TokenList {
        TokenList(Rc::from(Vec::new()))
    }
}

impl TokenList {
    pub fn new(tokens: Vec<Token>) -> TokenList {
        TokenList(Rc::from(tokens))
    }

    #[inline]
    pub fn as_slice(&self) -> &[Token] {
        &self.0
    }

    #[inline]
    pub fn get(&self, index: usize) -> Option<&Token> {
        self.0.get(index)
    }

    #[inline]
    pub fn len(&self) -> usize {
        self.0.len()
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// `tex.web` compares a macro's `equiv` pointer, not its contents
    /// (§1213); `\def\a{x}` twice therefore prints "changing", not
    /// "reassigning".
    #[inline]
    pub fn ptr_eq(&self, other: &TokenList) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

/// A node in the list arena.  Typesetting fills the arena; until then the
/// handle keeps the interface stable.
#[derive(
    Clone,
    Copy,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Hash,
    Debug,
    Default,
    serde::Serialize,
    serde::Deserialize,
)]
pub struct NodeId(pub u32);

/// A glue specification in the glue arena.
#[derive(
    Clone,
    Copy,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Hash,
    Debug,
    Default,
    serde::Serialize,
    serde::Deserialize,
)]
pub struct GlueSpecId(pub u32);

/// A font identifier.  Id 0 is the null font (§222).
#[derive(
    Clone,
    Copy,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Hash,
    Debug,
    Default,
    serde::Serialize,
    serde::Deserialize,
)]
pub struct FontId(pub u32);

impl FontId {
    pub const NULL: FontId = FontId(0);
}
