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
    /// `obj_type_xform` (`pdftex.web:16528`): reusable Form XObjects.
    Form,
    /// `obj_type_ximage` (`pdftex.web:16529`): native PNG/JPEG Image
    /// XObjects.  The object owns the source image-table index and scanned
    /// width/height/depth plus optional expanded `attr` tokens.
    XImage,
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

/// The live source `pdfmem_xform_size` fields for `obj_type_xform`
/// (`pdftex.web:16603-16616`).
///
/// `box` is the source's `obj_xform_box` pointer.  It is owned by the object
/// table: `\pdfxform` performs `fetch_box(p); ... change_box(null)`, so the
/// box register becomes void and must not flush this node a second time.
/// `attr`/`resources` are the expanded token lists captured by
/// `scan_pdf_ext_toks`; they are rendered only at the source write point.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FormDef {
    pub width: i32,
    pub height: i32,
    pub depth: i32,
    pub box_node: crate::ids::NodeId,
    pub attr: Option<TokenList>,
    pub resources: Option<TokenList>,
}

/// Persisted view of [`FormDef`].  pdfTeX dumps `pdf_mem` (including
/// `obj_xform_box`) and TeX node memory, so the box id and the expanded
/// token-list identities survive a format.  Rendered bytes never do.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FormatFormDef {
    pub width: i32,
    pub height: i32,
    pub depth: i32,
    pub box_node: crate::ids::NodeId,
    pub attr: Option<TokenRef>,
    pub resources: Option<TokenRef>,
}

/// Live `obj_type_ximage` fields (`pdftex.web:16622-16627`): the image-table
/// index plus `obj_ximage_width/height/depth` and the expanded attr tokens.
/// The actual file metadata lives in `pdf::image::ImageStore`, matching the
/// source split between `obj_tab`/`pdf_mem` and `image_array`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct XImageDef {
    pub image: usize,
    pub width: i32,
    pub height: i32,
    pub depth: i32,
    pub attr: Option<TokenList>,
}

/// Persisted view of [`XImageDef`].  `pdf_mem` stores the data pointer and
/// the three dimension words; `attr` is an expanded token list, never
/// rendered bytes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FormatXImageDef {
    pub image: u32,
    pub width: i32,
    pub height: i32,
    pub depth: i32,
    pub attr: Option<TokenRef>,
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
    /// `obj_xform_*` fields for `obj_type_xform`.
    pub form: Option<FormatFormDef>,
    /// `obj_ximage_*` fields for `obj_type_ximage`.
    pub ximage: Option<FormatXImageDef>,
    pub ident: Option<PdfObjIdentifier>,
    /// A destination has been reached at shipout, or a page has begun.
    pub defined: bool,
    /// `obj_annot_ptr` has been set at least once.
    pub annot: bool,
}

/// The format-persistent part of `obj_tab`/`pdf_mem` (`pdftex.web:33236-33290`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PdfObjectTable {
    pub slots: Vec<PdfPersistentSlot>,
    /// `pdf_obj_count`.
    pub user_count: i32,
    /// `pdf_last_obj`.
    pub last_obj: i32,
    /// `pdf_xform_count`.
    pub xform_count: i32,
    /// `pdf_last_xform`.
    pub last_xform: i32,
}

struct ObjectEntry {
    kind: PdfObjectKind,
    raw: Option<RawObjectDef>,
    form: Option<FormDef>,
    ximage: Option<XImageDef>,
    /// Source `pdf_ship_out` flushes a huge form's `obj_xform_box` after the
    /// recoverable rejection.  The object slot/counter survive, but the
    /// definition cannot: retaining it would point at freed node memory (or a
    /// later reused arena slot).  This state is runtime-only; schema 27
    /// represents it as a form slot without a definition.
    rejected: bool,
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
    xform_count: i32,
    last_xform: i32,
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
            xform_count: 0,
            last_xform: 0,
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
            let rejected = slot.kind == PdfObjectKind::Form && slot.form.is_none();
            let raw = match slot.raw {
                Some(def) => Some(RawObjectDef {
                    stream: def.stream,
                    attr: def.attr.map(|id| resolver.resolve(id)).transpose()?,
                    file: def.file,
                    data: resolver.resolve(def.data)?,
                }),
                None => None,
            };
            let form = match slot.form {
                Some(def) => Some(FormDef {
                    width: def.width,
                    height: def.height,
                    depth: def.depth,
                    box_node: def.box_node,
                    attr: def.attr.map(|id| resolver.resolve(id)).transpose()?,
                    resources: def.resources.map(|id| resolver.resolve(id)).transpose()?,
                }),
                None => None,
            };
            let ximage = match slot.ximage {
                Some(def) => Some(XImageDef {
                    image: def.image as usize,
                    width: def.width,
                    height: def.height,
                    depth: def.depth,
                    attr: def.attr.map(|id| resolver.resolve(id)).transpose()?,
                }),
                None => None,
            };
            slots.push(ObjectEntry {
                kind: slot.kind,
                raw,
                form,
                ximage,
                rejected,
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
            xform_count: table.xform_count,
            last_xform: table.last_xform,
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
                    form: if slot.kind == PdfObjectKind::Form {
                        slot.form.as_ref().map(|def| FormatFormDef {
                            width: def.width,
                            height: def.height,
                            depth: def.depth,
                            box_node: def.box_node,
                            attr: def.attr.as_ref().map(|list| capture.intern(list)),
                            resources: def.resources.as_ref().map(|list| capture.intern(list)),
                        })
                    } else {
                        None
                    },
                    ximage: if slot.kind == PdfObjectKind::XImage {
                        slot.ximage.as_ref().map(|def| FormatXImageDef {
                            image: def.image as u32,
                            width: def.width,
                            height: def.height,
                            depth: def.depth,
                            attr: def.attr.as_ref().map(|list| capture.intern(list)),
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
            xform_count: self.xform_count,
            last_xform: self.last_xform,
        }
    }

    /// Reserve an object number of a runtime kind (page, content stream,
    /// resource dictionary, font, ...).
    pub fn reserve(&mut self, kind: PdfObjectKind) -> PdfObjId {
        self.slots.push(ObjectEntry {
            kind,
            raw: None,
            form: None,
            ximage: None,
            rejected: false,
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

    pub fn xform_count(&self) -> i32 {
        self.xform_count
    }

    pub fn last_xform(&self) -> i32 {
        self.last_xform
    }

    /// `incr(pdf_xform_count); pdf_create_obj(obj_type_xform,
    /// pdf_xform_count)` (`pdftex.web:34413-34414`).  The object exists before
    /// `attr`/`resources`/the register are scanned; `pdf_last_xform` is set
    /// only after the box is fetched.
    pub fn reserve_form(&mut self) -> PdfObjId {
        self.xform_count += 1;
        let id = self.reserve(PdfObjectKind::Form);
        self.slots[id.0 as usize - 1].ident = Some(PdfObjIdentifier::Num(self.xform_count));
        id
    }

    pub fn set_form_def(&mut self, id: PdfObjId, def: FormDef) -> bool {
        let Some(slot) = self.slots.get_mut(id.0 as usize - 1) else {
            return false;
        };
        if slot.kind != PdfObjectKind::Form || slot.form.is_some() || slot.rejected {
            return false;
        }
        slot.form = Some(def);
        true
    }

    /// Recoverable huge-form rejection: retire the definition and retain the
    /// source object slot/counter for queries and the conventional free xref
    /// entry.  The caller owns and must flush the retired definition's box
    /// list exactly once; no definition may keep pointing at it.
    pub(crate) fn reject_form(&mut self, id: PdfObjId) -> bool {
        let Some(slot) =
            id.0.checked_sub(1)
                .and_then(|index| self.slots.get_mut(index as usize))
        else {
            return false;
        };
        if slot.kind != PdfObjectKind::Form || slot.form.is_none() {
            return false;
        }
        slot.form = None;
        slot.rejected = true;
        true
    }

    /// True after a recoverable source rejection (for example a huge form).
    /// The slot and `pdf_xform_count` counter remain, but no definition/box is
    /// live, so a later reference is a typed fatal rather than a stale box.
    pub fn form_is_rejected(&self, id: PdfObjId) -> bool {
        id.0.checked_sub(1)
            .and_then(|index| self.slots.get(index as usize))
            .is_some_and(|slot| slot.kind == PdfObjectKind::Form && slot.rejected)
    }

    pub fn set_last_xform(&mut self, id: PdfObjId) {
        self.last_xform = id.0 as i32;
    }

    pub fn is_form(&self, id: i32) -> bool {
        self.kind(id) == Some(PdfObjectKind::Form) && self.form_def(id).is_some()
    }

    pub fn form_def(&self, id: i32) -> Option<&FormDef> {
        if id <= 0 {
            return None;
        }
        self.slots
            .get(id as usize - 1)
            .filter(|slot| slot.kind == PdfObjectKind::Form)
            .and_then(|slot| slot.form.as_ref())
    }

    /// `obj_info` of an `obj_type_xform`: the `pdf_xform_count` value used
    /// in `/Fm<number>` resource names and by `\pdfxformname`.
    pub fn form_info(&self, id: PdfObjId) -> Option<i32> {
        let slot = self.slots.get(id.0.checked_sub(1)? as usize)?;
        if slot.kind != PdfObjectKind::Form {
            return None;
        }
        match slot.ident.as_ref()? {
            PdfObjIdentifier::Num(number) => Some(*number),
            PdfObjIdentifier::Name(_) => None,
        }
    }

    /// `incr(pdf_ximage_count); pdf_create_obj(obj_type_ximage,
    /// pdf_ximage_count)` (`pdftex.web:34624-34625`).  The object exists
    /// before the file is read; `pdf_last_ximage` is set only after a
    /// successful read/scale.
    pub fn reserve_ximage(&mut self, info: i32) -> PdfObjId {
        let id = self.reserve(PdfObjectKind::XImage);
        self.slots[id.0 as usize - 1].ident = Some(PdfObjIdentifier::Num(info));
        id
    }

    pub fn set_ximage_def(&mut self, id: PdfObjId, def: XImageDef) -> bool {
        let Some(slot) =
            id.0.checked_sub(1)
                .and_then(|i| self.slots.get_mut(i as usize))
        else {
            return false;
        };
        if slot.kind != PdfObjectKind::XImage || slot.ximage.is_some() {
            return false;
        }
        slot.ximage = Some(def);
        true
    }

    pub fn ximage_def(&self, id: i32) -> Option<&XImageDef> {
        if id <= 0 {
            return None;
        }
        self.slots
            .get(id as usize - 1)
            .filter(|slot| slot.kind == PdfObjectKind::XImage)
            .and_then(|slot| slot.ximage.as_ref())
    }

    pub fn is_ximage(&self, id: i32) -> bool {
        self.ximage_def(id).is_some()
    }

    /// `obj_info` of an `obj_type_ximage`: `pdf_ximage_count`, used in
    /// `/Im<number>` resource names.
    pub fn ximage_info(&self, id: PdfObjId) -> Option<i32> {
        let slot = self.slots.get(id.0.checked_sub(1)? as usize)?;
        if slot.kind != PdfObjectKind::XImage {
            return None;
        }
        match slot.ident.as_ref()? {
            PdfObjIdentifier::Num(number) => Some(*number),
            PdfObjIdentifier::Name(_) => None,
        }
    }

    /// `is_obj_written` for an Image XObject.  Runtime-only, like forms.
    pub fn ximage_is_written(&self, id: PdfObjId) -> bool {
        id.0.checked_sub(1)
            .and_then(|index| self.slots.get(index as usize))
            .is_some_and(|slot| slot.kind == PdfObjectKind::XImage && slot.used)
    }

    /// `is_obj_written` for a Form XObject.  pdfTeX resets the written flag on
    /// undump, so this is deliberately runtime-only.
    pub fn form_is_written(&self, id: PdfObjId) -> bool {
        id.0.checked_sub(1)
            .and_then(|index| self.slots.get(index as usize))
            .is_some_and(|slot| slot.kind == PdfObjectKind::Form && slot.used)
    }

    /// Typed recovery for a corrupted/invalid persisted form graph.  Valid
    /// formats never fail this check:
    ///
    /// * every Form slot keeps its source counter (a rejected form retains the
    ///   slot/counter but deliberately has no definition);
    /// * every defined form owns one unique live box node;
    /// * every persisted `\pdfrefxform` whatsit in every live arena slot names
    ///   a live, defined, correctly-typed form;
    /// * the form-ownership graph is acyclic.
    ///
    /// The scan is linear in the restored arena and runs only at format load,
    /// never on the shipout hot path.  It does not inspect raw object/resource
    /// token payloads, so legitimate unwritten reserved resources and token
    /// aliases are not rejected.
    pub(crate) fn validate_form_graph(
        &self,
        nodes: &crate::nodes::NodeArena,
    ) -> Result<(), String> {
        use crate::nodes::{Node, PdfWhatsit, Whatsit};
        use std::collections::HashSet;

        let mut form_indices = Vec::new();
        let mut box_owners = HashSet::new();
        for (index, slot) in self.slots.iter().enumerate() {
            if slot.kind != PdfObjectKind::Form {
                continue;
            }
            let object = index + 1;
            match slot.ident.as_ref() {
                Some(PdfObjIdentifier::Num(number)) if *number > 0 => {}
                _ => {
                    return Err(format!(
                        "form object {object} has a missing or invalid counter"
                    ));
                }
            }
            if let Some(def) = slot.form.as_ref() {
                match nodes.get(def.box_node) {
                    Some(Node::HList(_)) | Some(Node::VList(_)) => {}
                    _ => {
                        return Err(format!(
                            "form object {object} references missing box node {}",
                            def.box_node.0
                        ));
                    }
                }
                if !box_owners.insert(def.box_node) {
                    return Err(format!(
                        "form object {object} shares box node {} with another form",
                        def.box_node.0
                    ));
                }
            }
            form_indices.push(index);
        }

        // Scan the whole live arena, including registered boxes and nodes that
        // are not reachable from a form root.  A persisted reference must never
        // be able to index a reused/free slot or a non-form object.
        for (node_id, node) in nodes.live_nodes() {
            if let Node::Whatsit(Whatsit::Pdf(PdfWhatsit::RefXform { object, .. })) = node {
                self.validate_form_reference(*object, node_id, nodes)?;
            }
        }

        let mut edges = vec![Vec::new(); self.slots.len()];
        for &index in &form_indices {
            let Some(def) = self.slots[index].form.as_ref() else {
                // Rejected form: no owned box remains to recurse through.
                continue;
            };
            let mut refs = Vec::new();
            let mut stack = vec![def.box_node];
            let mut visited = HashSet::new();
            while let Some(node_id) = stack.pop() {
                if !visited.insert(node_id) {
                    continue;
                }
                let Some(node) = nodes.get(node_id) else {
                    return Err(format!(
                        "form object {} references missing node {}",
                        index + 1,
                        node_id.0
                    ));
                };
                if let Node::Whatsit(Whatsit::Pdf(PdfWhatsit::RefXform { object, .. })) = node {
                    refs.push(self.validate_form_reference(*object, node_id, nodes)?);
                }
                if let Some(link) = nodes.link(node_id) {
                    stack.push(link);
                }
                push_form_children(node, &mut stack);
            }
            refs.sort_unstable();
            refs.dedup();
            edges[index] = refs;
        }

        let mut color = vec![0u8; self.slots.len()];
        for &start in &form_indices {
            if self.slots[start].form.is_none() || color[start] == 2 {
                continue;
            }
            color[start] = 1;
            let mut stack: Vec<(usize, usize)> = vec![(start, 0)];
            while let Some((vertex, next)) = stack.last_mut() {
                if *next >= edges[*vertex].len() {
                    color[*vertex] = 2;
                    stack.pop();
                    continue;
                }
                let target = edges[*vertex][*next];
                *next += 1;
                match color[target] {
                    1 => {
                        return Err(format!(
                            "form XObject cycle detected in saved form graph involving object {}",
                            target + 1
                        ));
                    }
                    0 => {
                        color[target] = 1;
                        stack.push((target, 0));
                    }
                    _ => {}
                }
            }
        }
        Ok(())
    }

    /// Typed validation of the persisted image-object graph.  `undumpimagemeta`
    /// restores the image table before `obj_tab`; a missing image/index or a
    /// stale `\pdfrefximage` is never allowed to reach shipout.
    pub(crate) fn validate_image_graph(
        &self,
        nodes: &crate::nodes::NodeArena,
        images: &crate::pdf::image::ImageStore,
    ) -> Result<(), String> {
        use crate::nodes::{Node, PdfWhatsit, Whatsit};
        if images.count() != images.len() as i32 {
            return Err(format!(
                "image table counter {} does not match {} entries",
                images.count(),
                images.len()
            ));
        }
        if images.last() < 0 {
            return Err(format!(
                "image table has a negative last image {}",
                images.last()
            ));
        }
        if images.last() > 0 && !self.is_ximage(images.last()) {
            return Err(format!(
                "image table last image {} names a missing image object",
                images.last()
            ));
        }
        let image_count = images.len();
        for (index, slot) in self.slots.iter().enumerate() {
            if slot.kind != PdfObjectKind::XImage {
                continue;
            }
            let object = index + 1;
            match slot.ident.as_ref() {
                Some(PdfObjIdentifier::Num(number)) if *number > 0 => {}
                _ => {
                    return Err(format!(
                        "image object {object} has a missing or invalid counter"
                    ));
                }
            }
            let Some(def) = slot.ximage.as_ref() else {
                return Err(format!("image object {object} has no image definition"));
            };
            if def.image >= image_count {
                return Err(format!(
                    "image object {object} references missing image table entry {}",
                    def.image
                ));
            }
        }
        for entry in 0..images.len() {
            if let Some(image) = images.get(entry) {
                if image.group_ref > 0 {
                    let group = image.group_ref as usize;
                    if group > self.slots.len() {
                        return Err(format!(
                            "image entry {entry} references missing page group {}",
                            image.group_ref
                        ));
                    }
                }
            }
        }
        for (node_id, node) in nodes.live_nodes() {
            if let Node::Whatsit(Whatsit::Pdf(PdfWhatsit::RefXimage { object, .. })) = node {
                let Some(index) = object.0.checked_sub(1).map(|index| index as usize) else {
                    return Err(format!(
                        "image reference at node {} names the null object",
                        node_id.0
                    ));
                };
                let Some(slot) = self.slots.get(index) else {
                    return Err(format!(
                        "image reference at node {} names missing object {}",
                        node_id.0, object.0
                    ));
                };
                if slot.kind != PdfObjectKind::XImage || slot.ximage.is_none() {
                    return Err(format!(
                        "image reference at node {} names object {} without an image definition",
                        node_id.0, object.0
                    ));
                }
            }
        }
        Ok(())
    }

    fn validate_form_reference(
        &self,
        object: PdfObjId,
        at: crate::ids::NodeId,
        nodes: &crate::nodes::NodeArena,
    ) -> Result<usize, String> {
        let Some(index) = object.0.checked_sub(1).map(|index| index as usize) else {
            return Err(format!(
                "form reference at node {} names the null object",
                at.0
            ));
        };
        let Some(slot) = self.slots.get(index) else {
            return Err(format!(
                "form reference at node {} names missing object {}",
                at.0, object.0
            ));
        };
        if slot.kind != PdfObjectKind::Form {
            return Err(format!(
                "form reference at node {} names non-form object {}",
                at.0, object.0
            ));
        }
        let Some(def) = slot.form.as_ref() else {
            return Err(format!(
                "form reference at node {} names form object {} without a definition",
                at.0, object.0
            ));
        };
        match nodes.get(def.box_node) {
            Some(crate::nodes::Node::HList(_)) | Some(crate::nodes::Node::VList(_)) => {}
            _ => {
                return Err(format!(
                    "form reference at node {} names form object {} with missing box node {}",
                    at.0, object.0, def.box_node.0
                ));
            }
        }
        Ok(index)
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
        out.extend_from_slice(format!(" >>\nstartxref\n{}\n%%EOF\n", xref_offset).as_bytes());
        Ok(out)
    }
}

/// Push every owned child list root of a node.  Sibling links are followed by
/// the caller; this mirrors `flush_node_list`'s ownership edges and is used
/// only by load-time form-graph validation.
fn push_form_children(node: &crate::nodes::Node, stack: &mut Vec<crate::ids::NodeId>) {
    use crate::nodes::{MathField, Node};

    match node {
        Node::HList(b) | Node::VList(b) => {
            if let Some(list) = b.list {
                stack.push(list);
            }
        }
        Node::Unset(u) => {
            if let Some(list) = u.list {
                stack.push(list);
            }
            if let Some(span) = u.span_head {
                stack.push(span);
            }
        }
        Node::Ins { list, .. } | Node::Adjust(list) => {
            if let Some(list) = list {
                stack.push(*list);
            }
        }
        Node::Ligature { list, .. } => {
            if let Some(list) = list {
                stack.push(*list);
            }
        }
        Node::Disc {
            pre_break,
            post_break,
            ..
        } => {
            if let Some(list) = pre_break {
                stack.push(*list);
            }
            if let Some(list) = post_break {
                stack.push(*list);
            }
        }
        Node::Glue { leader, .. } => {
            if let Some(list) = leader {
                stack.push(*list);
            }
        }
        Node::Noad(n) => {
            for field in [&n.nucleus, &n.supscr, &n.subscr, &n.accent] {
                match field {
                    MathField::SubBox(id) => stack.push(*id),
                    MathField::SubMlist(list) => {
                        if let Some(list) = list {
                            stack.push(*list);
                        }
                    }
                    _ => {}
                }
            }
            if let Some(list) = n.new_hlist {
                stack.push(list);
            }
        }
        Node::Choice {
            display,
            text,
            script,
            script_script,
        } => {
            for list in [display, text, script, script_script].into_iter().flatten() {
                stack.push(*list);
            }
        }
        _ => {}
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
    fn form_table_roundtrips_dimensions_box_and_token_aliases() {
        // pdfTeX dumps pdf_mem's obj_xform_* words (including the box pointer)
        // and the expanded attribute/resource token lists.  Sharing must
        // survive as one token-table entry and restore as one Rc.
        let mut store = ObjectStore::new();
        let shared = tokens(b"/Shared 1");
        let form = store.reserve_form();
        assert_eq!(form.number(), 1);
        assert_eq!(store.xform_count(), 1);
        assert!(store.set_form_def(
            form,
            FormDef {
                width: 10,
                height: 20,
                depth: 3,
                box_node: crate::ids::NodeId(42),
                attr: Some(shared.clone()),
                resources: Some(shared.clone()),
            }
        ));
        store.set_last_xform(form);
        assert_eq!(store.form_info(form), Some(1));
        assert!(store.is_form(1));

        let mut capture = TokenCapture::new();
        let table = store.capture_table(&mut capture);
        assert_eq!(table.xform_count, 1);
        assert_eq!(table.last_xform, 1);
        let saved = table.slots[0].form.as_ref().expect("form DTO");
        assert_eq!(saved.width, 10);
        assert_eq!(saved.box_node, crate::ids::NodeId(42));
        assert_eq!(saved.attr, saved.resources);
        let resolver = TokenResolver::new(capture.into_table());
        let restored = ObjectStore::from_table(table, &resolver).unwrap();
        assert_eq!(restored.xform_count(), 1);
        assert_eq!(restored.last_xform(), 1);
        let def = restored.form_def(1).expect("restored form");
        assert_eq!((def.width, def.height, def.depth), (10, 20, 3));
        assert_eq!(def.box_node, crate::ids::NodeId(42));
        assert!(
            def.attr
                .as_ref()
                .unwrap()
                .ptr_eq(&def.resources.as_ref().unwrap())
        );
    }

    #[test]
    fn form_validation_rejects_a_missing_box_node_and_accepts_a_live_box() {
        let mut nodes = crate::nodes::NodeArena::new();
        let box_node = nodes.alloc(crate::nodes::Node::HList(crate::nodes::BoxNode::empty(0)));
        let mut store = ObjectStore::new();
        let form = store.reserve_form();
        assert!(store.set_form_def(
            form,
            FormDef {
                width: 1,
                height: 2,
                depth: 3,
                box_node,
                attr: None,
                resources: None,
            }
        ));
        store.validate_form_graph(&nodes).unwrap();
        assert!(
            store.set_form_def(
                form,
                FormDef {
                    width: 1,
                    height: 2,
                    depth: 3,
                    box_node,
                    attr: None,
                    resources: None,
                }
            ) == false
        );

        let invalid = ObjectStore::from_table(
            PdfObjectTable {
                slots: vec![PdfPersistentSlot {
                    kind: PdfObjectKind::Form,
                    raw: None,
                    form: Some(FormatFormDef {
                        width: 1,
                        height: 2,
                        depth: 3,
                        box_node: crate::ids::NodeId(999),
                        attr: None,
                        resources: None,
                    }),
                    ximage: None,
                    ident: Some(PdfObjIdentifier::Num(1)),
                    defined: false,
                    annot: false,
                }],
                user_count: 0,
                last_obj: 0,
                xform_count: 1,
                last_xform: 1,
            },
            &TokenResolver::new(TokenCapture::new().into_table()),
        )
        .unwrap();
        assert!(invalid.validate_form_graph(&nodes).is_err());
    }

    fn refxform_node(nodes: &mut crate::nodes::NodeArena, object: PdfObjId) -> crate::ids::NodeId {
        nodes.alloc(crate::nodes::Node::Whatsit(crate::nodes::Whatsit::Pdf(
            crate::nodes::PdfWhatsit::RefXform {
                object,
                width: 1,
                height: 2,
                depth: 3,
            },
        )))
    }

    fn form_with_box(
        nodes: &mut crate::nodes::NodeArena,
        list: Option<crate::ids::NodeId>,
    ) -> (ObjectStore, PdfObjId, crate::ids::NodeId) {
        let mut body = crate::nodes::BoxNode::empty(0);
        body.list = list;
        let box_node = nodes.alloc(crate::nodes::Node::HList(body));
        let mut store = ObjectStore::new();
        let form = store.reserve_form();
        assert!(store.set_form_def(
            form,
            FormDef {
                width: 1,
                height: 2,
                depth: 3,
                box_node,
                attr: None,
                resources: None,
            }
        ));
        (store, form, box_node)
    }

    #[test]
    fn form_reference_validation_rejects_zero_range_kind_dangling_and_cycles() {
        assert_eq!(ObjectStore::new().form_info(PdfObjId(0)), None);
        assert!(!ObjectStore::new().form_is_written(PdfObjId(0)));
        assert!(!ObjectStore::new().form_is_rejected(PdfObjId(0)));

        // Null and out-of-range object IDs are typed load errors.
        for object in [PdfObjId(0), PdfObjId(99)] {
            let mut nodes = crate::nodes::NodeArena::new();
            let reference = refxform_node(&mut nodes, object);
            let (store, _, _) = form_with_box(&mut nodes, Some(reference));
            let error = store.validate_form_graph(&nodes).unwrap_err();
            let expected = if object.0 == 0 {
                "null object".to_string()
            } else {
                object.0.to_string()
            };
            assert!(
                error.contains("form reference") && error.contains(&expected),
                "{error}"
            );
        }

        // A reference to a raw object is not a Form XObject.
        let mut nodes = crate::nodes::NodeArena::new();
        let mut store = ObjectStore::new();
        let raw = store.reserve_raw();
        let reference = refxform_node(&mut nodes, raw);
        let box_node = nodes.alloc(crate::nodes::Node::HList({
            let mut body = crate::nodes::BoxNode::empty(0);
            body.list = Some(reference);
            body
        }));
        let form = store.reserve_form();
        assert!(store.set_form_def(
            form,
            FormDef {
                width: 1,
                height: 2,
                depth: 3,
                box_node,
                attr: None,
                resources: None,
            }
        ));
        let error = store.validate_form_graph(&nodes).unwrap_err();
        assert!(error.contains("non-form object"), "{error}");

        // A rejected form retains its counter/query identity but no definition.
        let mut nodes = crate::nodes::NodeArena::new();
        let (mut store, form, box_node) = form_with_box(&mut nodes, None);
        assert!(store.reject_form(form));
        assert!(store.form_is_rejected(form));
        assert!(store.form_def(form.number() as i32).is_none());
        assert_eq!(store.form_info(form), Some(1));
        assert!(nodes.get(box_node).is_some());
        assert!(store.validate_form_graph(&nodes).is_ok());

        // Any persisted reference to that rejected slot must reject the load.
        let mut nodes = crate::nodes::NodeArena::new();
        let mut store = ObjectStore::new();
        let first = store.reserve_form();
        let rejected = store.reserve_form();
        let reference = refxform_node(&mut nodes, rejected);
        let box_node = nodes.alloc(crate::nodes::Node::HList({
            let mut body = crate::nodes::BoxNode::empty(0);
            body.list = Some(reference);
            body
        }));
        assert!(store.set_form_def(
            first,
            FormDef {
                width: 1,
                height: 2,
                depth: 3,
                box_node,
                attr: None,
                resources: None,
            }
        ));
        // A Form slot with no definition is the persisted rejected-form shape.
        assert!(store.form_def(rejected.number() as i32).is_none());
        let error = store.validate_form_graph(&nodes).unwrap_err();
        assert!(error.contains("without a definition"), "{error}");

        // A corrupted ownership graph cycle is a typed error, not recursion.
        let mut nodes = crate::nodes::NodeArena::new();
        let mut store = ObjectStore::new();
        let form = store.reserve_form();
        let reference = refxform_node(&mut nodes, form);
        let box_node = nodes.alloc(crate::nodes::Node::HList({
            let mut body = crate::nodes::BoxNode::empty(0);
            body.list = Some(reference);
            body
        }));
        assert!(store.set_form_def(
            form,
            FormDef {
                width: 1,
                height: 2,
                depth: 3,
                box_node,
                attr: None,
                resources: None,
            }
        ));
        let error = store.validate_form_graph(&nodes).unwrap_err();
        assert!(error.contains("cycle detected"), "{error}");
    }

    #[test]
    fn form_validation_accepts_aliases_copies_and_unwritten_forms() {
        let mut nodes = crate::nodes::NodeArena::new();
        let mut store = ObjectStore::new();
        let first_box = nodes.alloc(crate::nodes::Node::HList(crate::nodes::BoxNode::empty(0)));
        let second_box = nodes.alloc(crate::nodes::Node::VList(crate::nodes::BoxNode::empty(0)));
        let first = store.reserve_form();
        let second = store.reserve_form();
        for (id, box_node) in [(first, first_box), (second, second_box)] {
            assert!(store.set_form_def(
                id,
                FormDef {
                    width: 1,
                    height: 2,
                    depth: 3,
                    box_node,
                    attr: None,
                    resources: None,
                }
            ));
        }
        let copy = refxform_node(&mut nodes, first);
        let alias = refxform_node(&mut nodes, first);
        let other = refxform_node(&mut nodes, second);
        nodes.set_link(copy, Some(alias));
        nodes.set_link(alias, Some(other));
        assert!(store.validate_form_graph(&nodes).is_ok());

        // Sharing one owned box between two forms is not a legal source copy.
        let mut nodes = crate::nodes::NodeArena::new();
        let box_node = nodes.alloc(crate::nodes::Node::HList(crate::nodes::BoxNode::empty(0)));
        let mut store = ObjectStore::new();
        let first = store.reserve_form();
        let second = store.reserve_form();
        for id in [first, second] {
            assert!(store.set_form_def(
                id,
                FormDef {
                    width: 1,
                    height: 2,
                    depth: 3,
                    box_node,
                    attr: None,
                    resources: None,
                }
            ));
        }
        let error = store.validate_form_graph(&nodes).unwrap_err();
        assert!(error.contains("shares box node"), "{error}");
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
        assert_eq!(
            restored.kind(outline.number() as i32),
            Some(PdfObjectKind::Outline)
        );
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
