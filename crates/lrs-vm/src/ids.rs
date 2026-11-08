//! Shared interpreter handles.
//!
//! These are opaque newtypes, not integers: code outside the owning module
//! must go through the typed APIs.  They stay plain `u32`/`Rc` data so the
//! whole interpreter state can be snapshotted later.

use std::cell::RefCell;
use std::collections::HashMap;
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

/// Format snapshots must preserve sharing: `\def\a{x}\let\b\a` compares
/// the two macro meanings with `ptr_eq` after a reload (§1213).  Each list
/// is stored once per snapshot and referenced by id thereafter.
struct TokenListSer {
    ids: HashMap<usize, u32>,
    next: u32,
}

struct TokenListDe {
    lists: Vec<TokenList>,
}

thread_local! {
    static TOKEN_LIST_SER: RefCell<Option<TokenListSer>> = const { RefCell::new(None) };
    static TOKEN_LIST_DE: RefCell<Option<TokenListDe>> = const { RefCell::new(None) };
}

/// Start/end a snapshot (called by `dump.rs` around bincode).
pub(crate) fn begin_token_list_serialize() {
    TOKEN_LIST_SER.with(|s| {
        *s.borrow_mut() = Some(TokenListSer {
            ids: HashMap::new(),
            next: 0,
        })
    });
}

pub(crate) fn end_token_list_serialize() {
    TOKEN_LIST_SER.with(|s| *s.borrow_mut() = None);
}

pub(crate) fn begin_token_list_deserialize() {
    TOKEN_LIST_DE.with(|s| *s.borrow_mut() = Some(TokenListDe { lists: Vec::new() }));
}

pub(crate) fn end_token_list_deserialize() {
    TOKEN_LIST_DE.with(|s| *s.borrow_mut() = None);
}

impl serde::Serialize for TokenList {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let id = TOKEN_LIST_SER.with(|s| {
            let mut s = s.borrow_mut();
            let Some(state) = s.as_mut() else {
                return None;
            };
            let ptr = Rc::as_ptr(&self.0) as *const () as usize;
            if let Some(&id) = state.ids.get(&ptr) {
                Some((id, false))
            } else {
                let id = state.next;
                state.next += 1;
                state.ids.insert(ptr, id);
                Some((id, true))
            }
        });
        match id {
            Some((id, true)) => {
                (id, Some(self.0.as_ref())).serialize(serializer)
            }
            Some((id, false)) => (id, Option::<&[Token]>::None).serialize(serializer),
            None => self.0.as_ref().serialize(serializer),
        }
    }
}

impl<'de> serde::Deserialize<'de> for TokenList {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<TokenList, D::Error> {
        use serde::de::Error as _;
        if !TOKEN_LIST_DE.with(|s| s.borrow().is_some()) {
            let tokens: Vec<Token> = serde::Deserialize::deserialize(deserializer)?;
            return Ok(TokenList::new(tokens));
        }
        let (id, tokens): (u32, Option<Vec<Token>>) =
            serde::Deserialize::deserialize(deserializer)?;
        TOKEN_LIST_DE.with(|s| {
            let mut s = s.borrow_mut();
            let state = s.as_mut().expect("deserializer context");
            match tokens {
                Some(tokens) => {
                    if id as usize != state.lists.len() {
                        return Err(D::Error::custom("token-list id out of order"));
                    }
                    let list = TokenList::new(tokens);
                    state.lists.push(list.clone());
                    Ok(list)
                }
                None => state.lists.get(id as usize).cloned().ok_or_else(|| {
                    D::Error::custom(format!(
                        "unknown token-list id {id} (have {})",
                        state.lists.len()
                    ))
                }),
            }
        })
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

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(serde::Serialize, serde::Deserialize)]
    struct Pair {
        a: TokenList,
        b: TokenList,
    }

    #[test]
    fn snapshot_preserves_token_list_identity() {
        let list = TokenList::new(vec![Token::letter(b'x')]);
        let pair = Pair {
            a: list.clone(),
            b: list,
        };
        begin_token_list_serialize();
        let mut bytes = Vec::new();
        bincode::serialize_into(&mut bytes, &pair).unwrap();
        end_token_list_serialize();
        begin_token_list_deserialize();
        let out: Pair = bincode::deserialize(&bytes).unwrap();
        end_token_list_deserialize();
        assert!(out.a.ptr_eq(&out.b));
    }
}
