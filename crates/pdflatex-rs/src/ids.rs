//! Shared interpreter handles.
//!
//! These are opaque newtypes, not integers: code outside the owning module
//! must go through the typed APIs.  They stay plain `u32`/`Rc` data so the
//! whole interpreter state can be snapshotted later.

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

/// A typed reference to one entry of a snapshot's owned token-list table.
///
/// This is the only token-list representation that crosses the format
/// boundary; it never carries a process address.  Entries are assigned and
/// resolved by an explicitly owned [`TokenCapture`] or [`TokenResolver`],
/// so no ambient state or process-wide mode is involved.
#[derive(
    Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, serde::Serialize, serde::Deserialize,
)]
pub struct TokenRef(u64);

impl TokenRef {
    #[inline]
    pub(crate) const fn from_raw(raw: u64) -> Self {
        Self(raw)
    }

    /// The table entry this handle names.
    #[inline]
    pub fn index(self) -> usize {
        usize::try_from(self.0).unwrap_or(usize::MAX)
    }
}

/// Owned capture table used while building a format snapshot.
///
/// Sharing is detected with the `Rc` address, which lives only in this
/// in-memory map and is never serialized.  The first occurrence of a list
/// appends its handle to `lists`; later occurrences reuse the id.  Keeping
/// the handles alive for the whole capture also means a dropped entry's
/// allocation cannot be reused by another entry.
#[derive(Default)]
pub(crate) struct TokenCapture {
    ids: HashMap<usize, TokenRef>,
    lists: Vec<TokenList>,
}

impl TokenCapture {
    pub(crate) fn new() -> TokenCapture {
        TokenCapture::default()
    }

    /// Assign the id for `list`, recording its handle on first use.
    pub(crate) fn intern(&mut self, list: &TokenList) -> TokenRef {
        let key = Rc::as_ptr(&list.0) as *const () as usize;
        if let Some(&id) = self.ids.get(&key) {
            return id;
        }
        let id = TokenRef(self.lists.len() as u64);
        self.lists.push(list.clone());
        self.ids.insert(key, id);
        id
    }

    /// Finish the capture and return the table in id order.
    pub(crate) fn into_table(self) -> TokenTable {
        TokenTable { lists: self.lists }
    }
}

/// Owned token-list table in a format snapshot.
///
/// Serialization writes each list once, in id order; resolution recreates
/// exactly one `TokenList` per entry so every reference shares its `Rc`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct TokenTable {
    lists: Vec<TokenList>,
}

impl serde::Serialize for TokenTable {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeSeq as _;
        let mut seq = serializer.serialize_seq(Some(self.lists.len()))?;
        for list in &self.lists {
            seq.serialize_element(list.as_slice())?;
        }
        seq.end()
    }
}

impl<'de> serde::Deserialize<'de> for TokenTable {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<TokenTable, D::Error> {
        struct ScratchList<'a>(&'a mut Vec<Token>);

        impl<'de> serde::de::DeserializeSeed<'de> for ScratchList<'_> {
            type Value = TokenList;

            fn deserialize<D: serde::Deserializer<'de>>(
                self,
                deserializer: D,
            ) -> Result<Self::Value, D::Error> {
                struct ListVisitor<'a>(&'a mut Vec<Token>);
                impl<'de> serde::de::Visitor<'de> for ListVisitor<'_> {
                    type Value = TokenList;

                    fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                        f.write_str("a sequence of tokens")
                    }

                    fn visit_seq<A: serde::de::SeqAccess<'de>>(
                        self,
                        mut seq: A,
                    ) -> Result<Self::Value, A::Error> {
                        self.0.clear();
                        if let Some(hint) = seq.size_hint() {
                            let reserve = hint.min(1 << 16);
                            if self.0.capacity() < reserve {
                                self.0.reserve(reserve - self.0.len());
                            }
                        }
                        while let Some(tok) = seq.next_element()? {
                            self.0.push(tok);
                        }
                        Ok(TokenList::from_slice(self.0))
                    }
                }
                deserializer.deserialize_seq(ListVisitor(self.0))
            }
        }

        struct TableVisitor;
        impl<'de> serde::de::Visitor<'de> for TableVisitor {
            type Value = TokenTable;

            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("a token-list table")
            }

            fn visit_seq<A: serde::de::SeqAccess<'de>>(
                self,
                mut seq: A,
            ) -> Result<Self::Value, A::Error> {
                let cap = seq.size_hint().unwrap_or(0).min(1 << 16);
                let mut lists = Vec::with_capacity(cap);
                let mut scratch = Vec::with_capacity(64);
                while let Some(list) = seq.next_element_seed(ScratchList(&mut scratch))? {
                    lists.push(list);
                }
                Ok(TokenTable { lists })
            }
        }

        deserializer.deserialize_seq(TableVisitor)
    }
}

impl TokenTable {
    pub(crate) fn read_format(
        reader: &mut crate::dump::SliceBincodeReader<'_>,
    ) -> bincode::Result<Self> {
        let count = reader.sequence_len(8)?;
        let mut lists = Vec::with_capacity(count);
        let mut tokens = Vec::new();
        for _ in 0..count {
            let bytes = reader.take_elements(4)?;
            // When the payload is aligned, copy straight into the final Rc.
            // The fallback also handles arbitrary caller-owned byte slices.
            #[cfg(target_endian = "little")]
            if let Ok(words) = bytemuck::try_cast_slice(bytes) {
                lists.push(TokenList::from_slice(words));
                continue;
            }
            tokens.clear();
            tokens.extend(
                bytes
                    .chunks_exact(4)
                    .map(|bytes| Token::from_format_bytes(bytes.try_into().unwrap())),
            );
            lists.push(TokenList::from_slice(&tokens));
        }
        Ok(Self { lists })
    }

    /// Number of owned token lists in the table.
    pub(crate) fn len(&self) -> usize {
        self.lists.len()
    }

    /// True when the table owns no token list.
    pub(crate) fn is_empty(&self) -> bool {
        self.lists.is_empty()
    }

    /// Read-only access to one owned list by table index.
    pub(crate) fn get(&self, index: usize) -> Option<&TokenList> {
        self.lists.get(index)
    }
}

/// Owned resolution table used while restoring a format snapshot.
///
/// Every table entry is exactly one `TokenList`; references clone that
/// handle.
pub(crate) struct TokenResolver {
    lists: Vec<TokenList>,
}

impl TokenResolver {
    pub(crate) fn new(table: TokenTable) -> TokenResolver {
        TokenResolver { lists: table.lists }
    }

    /// Resolve a snapshot reference, reporting a clean error for bad ids.
    pub(crate) fn resolve(&self, id: TokenRef) -> Result<TokenList, String> {
        self.lists.get(id.index()).cloned().ok_or_else(|| {
            format!(
                "unknown token-list id {} (have {})",
                id.index(),
                self.lists.len()
            )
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

    /// Build a shareable list by copying `tokens` once into the `Rc` slice.
    /// Callers that already own the tokens in reusable scratch storage use
    /// this instead of cloning into an intermediate `Vec` first.
    pub(crate) fn from_slice(tokens: &[Token]) -> TokenList {
        TokenList(Rc::from(tokens))
    }

    /// Build a shareable character-token list directly from output bytes
    /// (`str_toks` §464) in a single `Rc<[Token]>` allocation without an
    /// intermediate `Vec<Token>`.
    pub(crate) fn from_bytes(bytes: &[u8]) -> TokenList {
        TokenList(
            bytes
                .iter()
                .map(|&b| {
                    if b == b' ' {
                        Token::space()
                    } else {
                        Token::other(b)
                    }
                })
                .collect(),
        )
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

/// A typed handle to one persistent font-parameter table.
///
/// pdfTeX stores each font's `\fontdimen` values in `font_info` and names
/// the block with `param_base[f]`.  `auto_expand_font` copies
/// `param_base[k] := param_base[f]` (`pdftex.web:17440`), so the synthesized
/// font and its base share one mutable table; a real TFM keeps its own.
/// `store_fmt_file` dumps `param_base[k]` (`pdftex.web:33127`), so the table
/// identity is persistent format state even though the expansion runtime
/// arrays are not.  This handle names one entry in
/// [`crate::State::font_param_tables`]; it is not a `FontId`, a process address or
/// a packed `font_info` offset.
#[derive(
    Clone,
    Copy,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Hash,
    Debug,
    serde::Serialize,
    serde::Deserialize,
)]
pub struct FontParamTableId(pub u32);

impl FontParamTableId {
    /// A not-yet-installed parsed TFM.  Production state never contains this
    /// handle: [`crate::fonts::read_font_info`] returns an uninstalled record
    /// and the VM allocates a real table before the font enters the pool.
    pub const UNASSIGNED: FontParamTableId = FontParamTableId(u32::MAX);

    #[inline]
    pub fn index(self) -> usize {
        self.0 as usize
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn token_list(text: &[u8]) -> TokenList {
        TokenList::new(text.iter().map(|&b| Token::letter(b)).collect())
    }

    #[test]
    fn capture_preserves_aliases_and_separates_equal_contents() {
        let shared = token_list(b"x");
        let alias = shared.clone();
        let equal_but_distinct = token_list(b"x");
        let mut capture = TokenCapture::new();
        let a = capture.intern(&shared);
        let b = capture.intern(&alias);
        let c = capture.intern(&equal_but_distinct);
        assert_eq!(a, b);
        assert_ne!(a, c);

        let resolver = TokenResolver::new(capture.into_table());
        let restored_a = resolver.resolve(a).unwrap();
        let restored_b = resolver.resolve(b).unwrap();
        let restored_c = resolver.resolve(c).unwrap();
        assert!(restored_a.ptr_eq(&restored_b));
        assert!(!restored_a.ptr_eq(&restored_c));
        assert_eq!(restored_a.as_slice(), restored_c.as_slice());
    }

    #[test]
    fn separate_snapshots_do_not_share_a_context() {
        let list = token_list(b"y");
        let mut first = TokenCapture::new();
        let first_ref = first.intern(&list);
        let first_bytes = bincode::serialize(&first.into_table()).unwrap();

        let mut second = TokenCapture::new();
        let second_ref = second.intern(&list);
        let second_bytes = bincode::serialize(&second.into_table()).unwrap();

        let first_resolver = TokenResolver::new(bincode::deserialize(&first_bytes).unwrap());
        let second_resolver = TokenResolver::new(bincode::deserialize(&second_bytes).unwrap());

        assert_eq!(first_ref, second_ref);
        let first_list = first_resolver.resolve(first_ref).unwrap();
        let second_list = second_resolver.resolve(second_ref).unwrap();
        assert!(!first_list.ptr_eq(&second_list));
        assert_eq!(first_list.as_slice(), second_list.as_slice());
    }

    #[test]
    fn bad_reference_is_reported_without_poisoning_the_table() {
        let capture = TokenCapture::new();
        let resolver = TokenResolver::new(capture.into_table());
        assert!(resolver.resolve(TokenRef(0)).is_err());
        assert!(resolver.resolve(TokenRef(7)).is_err());
    }
}
