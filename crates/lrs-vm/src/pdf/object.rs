//! Conventional PDF objects, cross-reference table and trailer (§9).
//!
//! The store is typed: slot indices are PDF object numbers (`1..`), never TeX
//! nodes or font numbers.  Raw `\pdfobj` objects keep their source token lists
//! in a persistent table (pdfTeX dumps `obj_tab`/`pdf_mem` in a format), while
//! page, font and other runtime objects are rebuilt by the backend.  Tokens
//! are expanded at definition time but only rendered to bytes at the source
//! write point, using the live `\escapechar` and printer settings.  An
//! allocated but unwritten slot becomes a conventional free xref entry,
//! exactly as `pdftex.web`'s `<Output the obj_tab>` does; it is never emitted
//! as an in-use empty object.

use serde::{Deserialize, Serialize};

use crate::ids::{TokenCapture, TokenList, TokenRef, TokenResolver};

/// A PDF object number.  `0` is the null object and is never stored.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct PdfObjId(pub u32);

impl PdfObjId {
    pub fn number(self) -> u32 {
        self.0
    }
}

/// An indirect reference (`<number> 0 R`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PdfRef(pub PdfObjId);

impl std::fmt::Display for PdfRef {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} 0 R", self.0.0)
    }
}

/// The source `obj_type_*` class of an object.  Only raw objects are
/// addressable by `\pdfobj`/`\pdfrefobj`; the other kinds exist so allocation
/// points and the persistent object-number sequence match `pdftex.web`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PdfObjectKind {
    Raw,
    Page,
    Pages,
    Font,
    /// `obj_type_dest` (`pdftex.web:16525`): regular numeric/named
    /// destination objects and action-created missing destinations.
    Dest,
    /// `obj_type_thread` (`pdftex.web:16531`): only action references are in
    /// this slice; article-thread construction remains a later layer.
    Thread,
    Other,
    /// `obj_type_outline` (`pdftex.web:16523`): outline entry dictionaries.
    Outline,
}

/// Persistent identifier of a destination, page or thread object
/// (`obj_tab[k].int0`).  Names are the exact `tokens_to_string` bytes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PdfObjIdentifier {
    Num(i32),
    Name(Vec<u8>),
}

/// The live source definition of a raw object (`pdfmem_obj_size` fields).
///
/// `attr` and `data` are the expanded token lists captured by
/// `scan_pdf_ext_toks` (`pdftex.web:34347-34360`).  They are deliberately not
/// byte strings: `pdf_write_obj` (`:19451`) calls `tokens_to_string` when the
/// object is written, so `\escapechar` and other printer settings at that
/// moment determine the bytes.  `Some(TokenList::default())` and `None` are
/// distinct, matching the source's non-null empty list versus `null`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RawObjectDef {
    /// `obj_obj_is_stream`.
    pub stream: bool,
    /// `obj_obj_stream_attr`, expanded at definition time.
    pub attr: Option<TokenList>,
    /// `obj_obj_is_file`.
    pub file: bool,
    /// `obj_obj_data`, expanded at definition time.
    pub data: TokenList,
}

/// Format representation of a raw object definition.  The persisted values
/// are token-list ids, never rendered bytes: capture keeps the expanded token
/// sequence and every control-sequence identity, and load restores it before
/// any write occurs.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FormatRawObjectDef {
    pub stream: bool,
    pub attr: Option<TokenRef>,
    pub file: bool,
    pub data: TokenRef,
}

/// One persistent object slot.  Written status, page bodies and emitted bytes
/// are runtime state; only the source object table survives a format dump.
/// `ident`, `defined` and `annot` mirror `obj_info`/`obj_aux` fields pdfTeX
/// dumps; `scheduled` corresponds to `obj_offset`, which undump resets to -1
/// for every restored slot (`pdftex.web:33275-33280`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PdfPersistentSlot {
    pub kind: PdfObjectKind,
    pub raw: Option<FormatRawObjectDef>,
    pub ident: Option<PdfObjIdentifier>,
    /// A destination has been reached at shipout, or a page has begun.
    pub defined: bool,
    /// `obj_annot_ptr` has been set at least once.
    pub annot: bool,
}

/// The format-persistent part of `obj_tab` (`pdftex.web:33236-33290`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PdfObjectTable {
    pub slots: Vec<PdfPersistentSlot>,
    /// `pdf_obj_count`.
    pub user_count: i32,
    /// `pdf_last_obj`.
    pub last_obj: i32,
}

struct ObjectEntry {
    kind: PdfObjectKind,
    raw: Option<RawObjectDef>,
    ident: Option<PdfObjIdentifier>,
    defined: bool,
    annot: bool,
    /// `is_obj_scheduled` (`pdftex.web:16516`): the number has been used by a
    /// shipout mark/copy, so another copy must allocate a fresh number.
    scheduled: bool,
    body: Option<Vec<u8>>,
    used: bool,
}

/// A document-owned object table.  Bodies are conventional object payloads;
/// the `N 0 obj` wrapper and final `endobj` are added by `finish`.
pub struct ObjectStore {
    slots: Vec<ObjectEntry>,
    user_count: i32,
    last_obj: i32,
    /// `dest_names` (`pdftex.web:36310`): runtime-only; pdfTeX does not dump
    /// this table.  Entries are appended only when a named destination object
    /// is first created by `get_obj(..., byname)`.
    dest_names: Vec<(Vec<u8>, PdfObjId)>,
}

impl Default for ObjectStore {
    fn default() -> Self {
        ObjectStore::new()
    }
}

impl ObjectStore {
    pub fn new() -> ObjectStore {
        ObjectStore {
            slots: Vec::new(),
            user_count: 0,
            last_obj: 0,
            dest_names: Vec::new(),
        }
    }

    /// Rebuild runtime state from a format table.  pdfTeX undumps the object
    /// numbers/data but resets `obj_offset` to "not written"; emitted bodies
    /// and written flags are therefore deliberately dropped here.  Raw
    /// token lists are resolved through the format's owned token table, so
    /// sharing and control-sequence identities are preserved.
    pub(crate) fn from_table(
        table: PdfObjectTable,
        resolver: &TokenResolver,
    ) -> Result<ObjectStore, String> {
        let mut slots = Vec::with_capacity(table.slots.len());
        for slot in table.slots {
            let raw = match slot.raw {
                Some(def) => Some(RawObjectDef {
                    stream: def.stream,
                    attr: def.attr.map(|id| resolver.resolve(id)).transpose()?,
                    file: def.file,
                    data: resolver.resolve(def.data)?,
                }),
                None => None,
            };
            slots.push(ObjectEntry {
                kind: slot.kind,
                raw,
                ident: slot.ident,
                defined: slot.defined,
                annot: slot.annot,
                // Undump sets `obj_offset := -1` for every restored object,
                // so all loaded ids are already scheduled.
                scheduled: true,
                body: None,
                used: false,
            });
        }
        Ok(ObjectStore {
            slots,
            user_count: table.user_count,
            last_obj: table.last_obj,
            dest_names: Vec::new(),
        })
    }

    /// Capture the format-persistent view.  Raw definitions survive as token
    /// references; runtime bodies, page/font data and written status do not.
    pub(crate) fn capture_table(&self, capture: &mut TokenCapture) -> PdfObjectTable {
        PdfObjectTable {
            slots: self
                .slots
                .iter()
                .map(|slot| PdfPersistentSlot {
                    kind: slot.kind,
                    raw: if slot.kind == PdfObjectKind::Raw {
                        slot.raw.as_ref().map(|def| FormatRawObjectDef {
                            stream: def.stream,
                            attr: def.attr.as_ref().map(|list| capture.intern(list)),
                            file: def.file,
                            data: capture.intern(&def.data),
                        })
                    } else {
                        None
                    },
                    ident: slot.ident.clone(),
                    defined: slot.defined,
                    annot: slot.annot,
                })
                .collect(),
            user_count: self.user_count,
            last_obj: self.last_obj,
        }
    }

    /// Reserve an object number of a runtime kind (page, content stream,
    /// resource dictionary, font, ...).
    pub fn reserve(&mut self, kind: PdfObjectKind) -> PdfObjId {
        self.slots.push(ObjectEntry {
            kind,
            raw: None,
            ident: None,
            defined: false,
            annot: false,
            scheduled: false,
            body: None,
            used: false,
        });
        PdfObjId(self.slots.len() as u32)
    }

    /// `\pdfobj reserveobjnum`: reserve a raw object number and count it.
    pub fn reserve_raw(&mut self) -> PdfObjId {
        let id = self.reserve(PdfObjectKind::Raw);
        self.user_count += 1;
        self.last_obj = id.0 as i32;
        id
    }

    /// Allocate and define a new raw object (`\pdfobj` without useobjnum).
    pub fn add_raw(&mut self, def: RawObjectDef) -> PdfObjId {
        let id = self.reserve_raw();
        self.set_raw_def(id, def);
        id
    }

    pub fn len(&self) -> usize {
        self.slots.len()
    }

    pub fn is_empty(&self) -> bool {
        self.slots.is_empty()
    }

    pub fn next_id(&self) -> u32 {
        self.slots.len() as u32 + 1
    }

    pub fn user_count(&self) -> i32 {
        self.user_count
    }

    pub fn last_obj(&self) -> i32 {
        self.last_obj
    }

    pub fn set_last_obj(&mut self, id: i32) {
        self.last_obj = id;
    }

    pub fn kind(&self, id: i32) -> Option<PdfObjectKind> {
        if id <= 0 {
            return None;
        }
        self.slots.get(id as usize - 1).map(|slot| slot.kind)
    }

    /// `find_obj(t, i, byname)` over the typed identifier table.
    pub fn find_kind_ident(
        &self,
        kind: PdfObjectKind,
        ident: &PdfObjIdentifier,
    ) -> Option<PdfObjId> {
        self.slots
            .iter()
            .position(|slot| slot.kind == kind && slot.ident.as_ref() == Some(ident))
            .map(|index| PdfObjId(index as u32 + 1))
    }

    /// `get_obj` (`pdftex.web:34739`): find or create a typed object slot.
    fn get_or_create_kind_ident(
        &mut self,
        kind: PdfObjectKind,
        ident: PdfObjIdentifier,
    ) -> (PdfObjId, bool) {
        if let Some(id) = self.find_kind_ident(kind, &ident) {
            return (id, false);
        }
        let id = self.reserve(kind);
        self.slots[id.0 as usize - 1].ident = Some(ident);
        (id, true)
    }

    /// `get_obj(obj_type_page, page_number, false)`.
    pub fn get_or_create_page(&mut self, page_number: i32) -> PdfObjId {
        self.get_or_create_kind_ident(PdfObjectKind::Page, PdfObjIdentifier::Num(page_number))
            .0
    }

    /// `get_obj(obj_type_dest, num, false)`.
    pub fn get_or_create_num_dest(&mut self, number: i32) -> PdfObjId {
        self.get_or_create_kind_ident(PdfObjectKind::Dest, PdfObjIdentifier::Num(number))
            .0
    }

    /// `get_obj(obj_type_dest, tokens, true)`: creating a named object also
    /// appends it to the name tree (`append_dest_name`).
    pub fn get_or_create_named_dest(&mut self, name: Vec<u8>) -> PdfObjId {
        let ident = PdfObjIdentifier::Name(name.clone());
        let (id, created) = self.get_or_create_kind_ident(PdfObjectKind::Dest, ident);
        if created {
            self.dest_names.push((name, id));
        }
        id
    }

    /// `get_obj(obj_type_thread, ...)`.
    pub fn get_or_create_thread(&mut self, named: Option<Vec<u8>>, num: Option<i32>) -> PdfObjId {
        let ident = match named {
            Some(name) => PdfObjIdentifier::Name(name),
            None => PdfObjIdentifier::Num(num.unwrap_or(0)),
        };
        self.get_or_create_kind_ident(PdfObjectKind::Thread, ident)
            .0
    }

    /// Runtime `dest_names` view used to build the name tree.
    pub fn dest_names(&self) -> &[(Vec<u8>, PdfObjId)] {
        &self.dest_names
    }

    pub fn is_defined(&self, id: PdfObjId) -> bool {
        self.slots
            .get(id.0 as usize - 1)
            .is_some_and(|slot| slot.defined)
    }

    pub fn mark_defined(&mut self, id: PdfObjId) {
        if let Some(slot) = self.slots.get_mut(id.0 as usize - 1) {
            slot.defined = true;
        }
    }

    /// `is_obj_scheduled`: another copy of this object number needs a fresh
    /// object (`do_annot`/`do_link`).
    pub fn is_scheduled(&self, id: PdfObjId) -> bool {
        self.slots
            .get(id.0 as usize - 1)
            .is_some_and(|slot| slot.scheduled)
    }

    pub fn mark_scheduled(&mut self, id: PdfObjId) {
        if let Some(slot) = self.slots.get_mut(id.0 as usize - 1) {
            slot.scheduled = true;
        }
    }

    /// `\pdfannot useobjnum` validity: the object exists and no earlier
    /// annotation claimed it (`obj_annot_ptr(k) = 0`).
    pub fn annot_available(&self, id: i32) -> bool {
        id > 0
            && self
                .slots
                .get(id as usize - 1)
                .is_some_and(|slot| !slot.annot)
    }

    pub fn mark_annot(&mut self, id: PdfObjId) {
        if let Some(slot) = self.slots.get_mut(id.0 as usize - 1) {
            slot.annot = true;
        }
    }

    /// Persistent objects of a kind in creation order (object number
    /// ascending).  `head_tab` prepends, so source traversals that walk that
    /// list run in reverse creation order.
    pub fn objects_of_kind(
        &self,
        kind: PdfObjectKind,
    ) -> Vec<(PdfObjId, Option<&PdfObjIdentifier>, bool)> {
        self.slots
            .iter()
            .enumerate()
            .filter(|(_, slot)| slot.kind == kind)
            .map(|(index, slot)| {
                (
                    PdfObjId(index as u32 + 1),
                    slot.ident.as_ref(),
                    slot.defined,
                )
            })
            .collect()
    }

    pub fn is_raw(&self, id: i32) -> bool {
        self.kind(id) == Some(PdfObjectKind::Raw)
    }

    /// `useobjnum` validity: the slot must be a reserved raw object whose
    /// `obj_data_ptr` is still zero.  The source's raw-object path is the
    /// documented contract; non-raw slots are not user object numbers.
    pub fn raw_slot_available(&self, id: i32) -> bool {
        if id <= 0 {
            return false;
        }
        self.slots
            .get(id as usize - 1)
            .is_some_and(|slot| slot.kind == PdfObjectKind::Raw && slot.raw.is_none())
    }

    pub fn set_raw_def(&mut self, id: PdfObjId, def: RawObjectDef) -> bool {
        let Some(slot) = self.slots.get_mut(id.0 as usize - 1) else {
            return false;
        };
        if slot.kind != PdfObjectKind::Raw || slot.raw.is_some() {
            return false;
        }
        slot.raw = Some(def);
        true
    }

    pub fn raw_def(&self, id: i32) -> Option<&RawObjectDef> {
        if id <= 0 {
            return None;
        }
        self.slots
            .get(id as usize - 1)
            .filter(|slot| slot.kind == PdfObjectKind::Raw)
            .and_then(|slot| slot.raw.as_ref())
    }

    pub fn raw_is_written(&self, id: i32) -> bool {
        if id <= 0 {
            return false;
        }
        self.slots
            .get(id as usize - 1)
            .is_some_and(|slot| slot.kind == PdfObjectKind::Raw && slot.used)
    }

    pub fn mark_raw_written(&mut self, id: i32, body: Vec<u8>) -> bool {
        if id <= 0 {
            return false;
        }
        let Some(slot) = self.slots.get_mut(id as usize - 1) else {
            return false;
        };
        if slot.kind != PdfObjectKind::Raw || slot.used {
            return false;
        }
        slot.body = Some(body);
        slot.used = true;
        // The rendered body is runtime-only; the expanded definition stays
        // in the persistent table.  pdfTeX's `delete_toks` frees the token
        // list after rendering, after which a later reference in a reloaded
        // format reads freed memory (a source crash/`\CLOBBERED.` edge).
        // Keeping the real tokens is the bounded recovery: it never persists
        // rendered bytes, and a dump/load cannot invent a body the source
        // definition did not contain.
        true
    }

    /// Fill a runtime object.  This is the only path that marks a non-raw
    /// object in-use; a referenced raw object must use `mark_raw_written`.
    pub fn put(&mut self, id: PdfObjId, body: Vec<u8>) {
        let index = id.0 as usize;
        assert!(
            index > 0 && index <= self.slots.len(),
            "invalid PDF object id"
        );
        self.slots[index - 1].body = Some(body);
        self.slots[index - 1].used = true;
    }

    pub fn add(&mut self, kind: PdfObjectKind, body: Vec<u8>) -> PdfObjId {
        let id = self.reserve(kind);
        self.put(id, body);
        id
    }

    #[cfg(test)]
    pub fn bodies(&self) -> impl Iterator<Item = &Vec<u8>> {
        self.slots.iter().filter_map(|slot| slot.body.as_ref())
    }

    /// Serialize the header, every in-use object, the conventional `xref`
    /// table and the trailer.  Allocated-but-unwritten slots become free
    /// entries (pdfTeX's `is_obj_written` test).  `catalog` must be filled.
    /// `info`, custom trailer token bytes and the final `/ID` bytes follow
    /// `<Output the trailer>` (`pdftex.web:20475-20496`).
    pub fn finish(
        &self,
        catalog: PdfObjId,
        info: Option<PdfObjId>,
        trailer_toks: Option<&[u8]>,
        trailer_id: Option<&[u8]>,
        major: i32,
        minor: i32,
    ) -> Result<Vec<u8>, String> {
        for (index, slot) in self.slots.iter().enumerate() {
            if slot.used && slot.body.is_none() {
                return Err(format!(
                    "PDF object {} was marked used but never filled",
                    index + 1
                ));
            }
        }
        let mut out = Vec::with_capacity(
            256 + self
                .slots
                .iter()
                .filter_map(|s| s.body.as_ref())
                .map(Vec::len)
                .sum::<usize>(),
        );
        out.extend_from_slice(format!("%PDF-{major}.{minor}\n").as_bytes());
        // Binary marker, as pdfTeX writes; not semantically meaningful.
        out.extend_from_slice(b"%\xE2\xE3\xCF\xD3\n");

        let mut offsets = vec![0usize; self.slots.len() + 1];
        for (index, slot) in self.slots.iter().enumerate() {
            if !slot.used {
                continue;
            }
            let number = index + 1;
            offsets[number] = out.len();
            out.extend_from_slice(format!("{number} 0 obj\n").as_bytes());
            let body = slot.body.as_ref().expect("checked above");
            out.extend_from_slice(body);
            if !body.is_empty() && !body.ends_with(b"\n") {
                out.push(b'\n');
            }
            out.extend_from_slice(b"endobj\n");
        }

        // Conventional free list: object 0 links to the first free object;
        // each free object links to the next.
        let mut free_next = vec![0usize; self.slots.len() + 1];
        let mut first_free = 0usize;
        for number in (1..=self.slots.len()).rev() {
            if offsets[number] == 0 {
                free_next[number] = first_free;
                first_free = number;
            }
        }
        free_next[0] = first_free;

        let xref_offset = out.len();
        out.extend_from_slice(format!("xref\n0 {}\n", self.slots.len() + 1).as_bytes());
        out.extend_from_slice(format!("{:010} 65535 f \n", free_next[0]).as_bytes());
        for number in 1..=self.slots.len() {
            if offsets[number] != 0 {
                out.extend_from_slice(format!("{:010} 00000 n \n", offsets[number]).as_bytes());
            } else {
                out.extend_from_slice(format!("{:010} 00000 f \n", free_next[number]).as_bytes());
            }
        }
        out.extend_from_slice(b"trailer\n<< /Size ");
        out.extend_from_slice((self.slots.len() + 1).to_string().as_bytes());
        out.push(b'\n');
        out.extend_from_slice(format!("/Root {} 0 R\n", catalog.0).as_bytes());
        if let Some(info) = info {
            out.extend_from_slice(format!("/Info {} 0 R\n", info.0).as_bytes());
        }
        if let Some(toks) = trailer_toks {
            if !toks.is_empty() {
                // `pdf_print_toks_ln`: one newline after the rendered bytes
                // even if the user's bytes already end with one.
                out.extend_from_slice(toks);
                out.push(b'\n');
            }
        }
        if let Some(id) = trailer_id {
            out.extend_from_slice(b"/ID [<");
            out.extend_from_slice(id);
            out.extend_from_slice(b"> <");
            out.extend_from_slice(id);
            out.extend_from_slice(b">]\n");
        }
        out.extend_from_slice(
            format!(" >>\nstartxref\n{}\n%%EOF\n", xref_offset).as_bytes(),
        );
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::token::Token;

    fn tokens(bytes: &[u8]) -> TokenList {
        TokenList::new(bytes.iter().copied().map(Token::other).collect())
    }

    fn def(data: &[u8]) -> RawObjectDef {
        RawObjectDef {
            stream: false,
            attr: None,
            file: false,
            data: tokens(data),
        }
    }

    fn roundtrip(store: &ObjectStore) -> ObjectStore {
        let mut capture = TokenCapture::new();
        let table = store.capture_table(&mut capture);
        let resolver = TokenResolver::new(capture.into_table());
        ObjectStore::from_table(table, &resolver).expect("resolve object table")
    }

    #[test]
    fn unfilled_slots_become_free_entries() {
        let mut store = ObjectStore::new();
        let reserved = store.reserve_raw();
        let raw = store.add_raw(def(b"<< /A 1 >>"));
        let catalog = store.add(PdfObjectKind::Other, b"<< /Type /Catalog >>".to_vec());
        let bytes = store.finish(catalog, None, None, None, 1, 4).unwrap();
        let text = String::from_utf8_lossy(&bytes);
        assert!(text.contains(&format!("{:010} 00000 f", 0)), "{text}");
        assert_eq!(reserved.number(), 1);
        assert_eq!(raw.number(), 2);
        // Only the catalog is in-use; both raw objects were never referenced.
        assert_eq!(text.matches(" 00000 n ").count(), 1, "{text}");
    }

    #[test]
    fn conventional_xref_points_at_each_in_use_object() {
        let mut store = ObjectStore::new();
        let first = store.add(PdfObjectKind::Other, b"<< /A 1 >>".to_vec());
        let catalog = store.add(PdfObjectKind::Other, b"<< /Type /Catalog >>".to_vec());
        let bytes = store.finish(catalog, None, None, None, 1, 4).unwrap();
        let text = String::from_utf8_lossy(&bytes);
        assert!(text.starts_with("%PDF-1.4\n"));
        let first_offset = bytes
            .windows(b"1 0 obj".len())
            .position(|w| w == b"1 0 obj")
            .unwrap();
        assert!(text.contains(&format!("{first_offset:010} 00000 n")));
        assert!(text.contains(&format!("/Root {} 0 R", catalog.number())));
        assert_eq!(first.number(), 1);
    }

    #[test]
    fn persistent_table_round_trips_expanded_tokens_and_numbering() {
        let mut store = ObjectStore::new();
        let reserved = store.reserve_raw();
        let defined = store.add_raw(RawObjectDef {
            stream: true,
            attr: Some(tokens(b"/Type /Demo")),
            file: false,
            data: tokens(b"DATA"),
        });
        {
            let mut capture = TokenCapture::new();
            let table = store.capture_table(&mut capture);
            assert_eq!(table.slots.len(), 2);
            assert_eq!(table.last_obj, defined.number() as i32);
            assert!(table.slots[0].raw.is_none());
            let resolver = TokenResolver::new(capture.into_table());
            let saved = table.slots[1].raw.as_ref().unwrap();
            assert_eq!(
                resolver.resolve(saved.data).unwrap().as_slice(),
                tokens(b"DATA").as_slice()
            );
            assert_eq!(
                resolver.resolve(saved.attr.unwrap()).unwrap().as_slice(),
                tokens(b"/Type /Demo").as_slice()
            );
        }
        let restored = roundtrip(&store);
        assert_eq!(restored.len(), 2);
        assert_eq!(restored.last_obj(), defined.number() as i32);
        assert!(!restored.raw_is_written(defined.number() as i32));
        assert!(restored.raw_def(defined.number() as i32).is_some());
        assert_eq!(restored.next_id(), 3);
        assert_eq!(reserved.number(), 1);
        let def = restored.raw_def(defined.number() as i32).unwrap();
        assert_eq!(def.data.as_slice(), tokens(b"DATA").as_slice());
        assert_eq!(
            def.attr.as_ref().unwrap().as_slice(),
            tokens(b"/Type /Demo").as_slice()
        );
    }

    #[test]
    fn shared_raw_token_lists_keep_one_format_entry_and_alias_after_load() {
        // Token lists are reference-counted.  Two object slots that share one
        // expanded list must serialize as one table entry and resolve back to
        // a single shared `Rc`, exactly like every other token-bearing field.
        let mut store = ObjectStore::new();
        let shared = tokens(b"SHARED");
        let first = store.reserve_raw();
        assert!(store.set_raw_def(
            first,
            RawObjectDef {
                stream: false,
                attr: None,
                file: false,
                data: shared.clone(),
            }
        ));
        let second = store.reserve_raw();
        assert!(store.set_raw_def(
            second,
            RawObjectDef {
                stream: true,
                attr: Some(shared.clone()),
                file: false,
                data: shared.clone(),
            }
        ));
        let mut capture = TokenCapture::new();
        let table = store.capture_table(&mut capture);
        let first_def = table.slots[0].raw.as_ref().unwrap();
        let second_def = table.slots[1].raw.as_ref().unwrap();
        assert_eq!(first_def.data, second_def.data);
        assert_eq!(first_def.data, second_def.attr.unwrap());
        let resolver = TokenResolver::new(capture.into_table());
        let restored = ObjectStore::from_table(table, &resolver).unwrap();
        let a = restored.raw_def(first.number() as i32).unwrap();
        let b = restored.raw_def(second.number() as i32).unwrap();
        assert!(a.data.ptr_eq(&b.data));
        assert!(a.data.ptr_eq(b.attr.as_ref().unwrap()));
    }

    #[test]
    fn destination_page_and_thread_identifiers_survive_capture_and_load() {
        let mut store = ObjectStore::new();
        let page = store.get_or_create_page(3);
        let named = store.get_or_create_named_dest(b"Na\xffme".to_vec());
        let numeric = store.get_or_create_num_dest(7);
        let thread = store.get_or_create_thread(None, Some(4));
        store.mark_defined(named);
        store.mark_annot(numeric);
        assert_eq!(store.dest_names(), &[(b"Na\xffme".to_vec(), named)]);

        let mut restored = roundtrip(&store);
        assert_eq!(restored.len(), store.len());
        assert_eq!(
            restored.get_or_create_page(3),
            page,
            "page identifier must find the loaded slot"
        );
        assert_eq!(
            restored.get_or_create_named_dest(b"Na\xffme".to_vec()),
            named
        );
        assert_eq!(restored.get_or_create_num_dest(7), numeric);
        assert_eq!(restored.get_or_create_thread(None, Some(4)), thread);
        assert!(restored.is_defined(named), "obj_aux destination flag");
        assert!(
            restored.annot_available(numeric.number() as i32) == false,
            "obj_annot_ptr flag must survive"
        );
        // `dest_names` is a C global that pdfTeX does not dump; loaded named
        // destinations remain findable by identifier but start outside the
        // new run's name-tree list.
        assert!(restored.dest_names().is_empty());
        for id in 1..=store.len() {
            assert!(
                restored.is_scheduled(PdfObjId(id as u32)),
                "undump sets obj_offset = -1 for every restored slot"
            );
        }
    }

    #[test]
    fn outline_object_kind_survives_the_format_slot_table() {
        // `\pdfoutline` creates obj_type_outline slots immediately; the kind
        // is part of the dumped obj_tab even though the outline linked list
        // itself is a runtime C global.
        let mut store = ObjectStore::new();
        let outline = store.reserve(PdfObjectKind::Outline);
        store.put(outline, b"<< /Title 2 0 R >>".to_vec());
        let mut capture = TokenCapture::new();
        let table = store.capture_table(&mut capture);
        assert_eq!(table.slots[0].kind, PdfObjectKind::Outline);
        let resolver = TokenResolver::new(capture.into_table());
        let restored = ObjectStore::from_table(table, &resolver).unwrap();
        assert_eq!(restored.kind(outline.number() as i32), Some(PdfObjectKind::Outline));
        assert!(restored.is_scheduled(outline));
        assert_eq!(restored.next_id(), outline.number() + 1);
    }

    #[test]
    fn written_objects_keep_expanded_tokens_for_a_later_dump() {
        // Only the rendered body is runtime state.  A dump still stores the
        // real expanded definition, never the rendered bytes; source
        // `delete_toks` would leave a freed/NULL list here, which the port
        // deliberately keeps as its bounded recovery.
        let mut store = ObjectStore::new();
        let defined = store.add_raw(RawObjectDef {
            stream: true,
            attr: Some(tokens(b"/A 1")),
            file: false,
            data: tokens(b"DATA"),
        });
        assert!(store.mark_raw_written(defined.number() as i32, b"body".to_vec()));
        let mut capture = TokenCapture::new();
        let table = store.capture_table(&mut capture);
        let resolver = TokenResolver::new(capture.into_table());
        let saved = table.slots[0].raw.as_ref().unwrap();
        assert_eq!(
            resolver.resolve(saved.data).unwrap().as_slice(),
            tokens(b"DATA").as_slice()
        );
        assert_eq!(
            resolver.resolve(saved.attr.unwrap()).unwrap().as_slice(),
            tokens(b"/A 1").as_slice()
        );
        let restored = roundtrip(&store);
        assert_eq!(
            restored
                .raw_def(defined.number() as i32)
                .unwrap()
                .data
                .as_slice(),
            tokens(b"DATA").as_slice()
        );
    }
}
