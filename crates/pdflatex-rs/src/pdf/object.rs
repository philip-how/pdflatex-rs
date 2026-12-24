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

use std::borrow::Cow;
use std::collections::HashMap;
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::ids::{TokenCapture, TokenList, TokenRef, TokenResolver};
use crate::pdf::worker::{DeferredBody, PdfWorkPool};

/// Immutable shared PDF stream body separating the small per-object stream
/// dictionary prefix from the shared payload `Arc<[u8]>`.  Cloning across
/// repeated image/stream references or retained VM snapshots only bumps two
/// `Arc` refcounts and never duplicates payload bytes.
#[derive(Clone, Debug)]
pub(crate) struct SharedStreamBody {
    prefix: Arc<[u8]>,
    payload: Arc<[u8]>,
}

impl SharedStreamBody {
    pub(crate) fn new(header: &[u8], filter: &str, payload: Arc<[u8]>) -> Self {
        let mut prefix = Vec::with_capacity(header.len() + filter.len() + 40);
        prefix.extend_from_slice(b"<<\n");
        prefix.extend_from_slice(header);
        prefix.extend_from_slice(format!("/Length {}\n", payload.len()).as_bytes());
        if !filter.is_empty() {
            prefix.extend_from_slice(filter.as_bytes());
            prefix.push(b'\n');
        }
        prefix.extend_from_slice(b">>\nstream\n");
        Self {
            prefix: Arc::from(prefix),
            payload,
        }
    }

    #[inline]
    pub(crate) fn payload_len(&self) -> usize {
        self.payload.len()
    }

    #[inline]
    pub(crate) fn payload_arc(&self) -> Arc<[u8]> {
        Arc::clone(&self.payload)
    }

    #[inline]
    pub(crate) fn byte_len(&self) -> usize {
        self.prefix.len() + self.payload.len() + b"\nendstream".len()
    }

    #[inline]
    pub(crate) fn write_to(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(&self.prefix);
        out.extend_from_slice(&self.payload);
        out.extend_from_slice(b"\nendstream");
    }

    pub(crate) fn to_vec(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.byte_len());
        self.write_to(&mut out);
        out
    }
}

#[derive(Clone, Debug)]
pub(crate) enum ObjectBody {
    Ready(Vec<u8>),
    SharedStream(SharedStreamBody),
    Pending(Arc<DeferredBody>),
}

impl ObjectBody {
    pub(crate) fn shared_stream(header: &[u8], filter: &str, payload: Arc<[u8]>) -> Self {
        Self::SharedStream(SharedStreamBody::new(header, filter, payload))
    }

    pub(crate) fn stream(
        input: Cow<'_, [u8]>,
        header: Vec<u8>,
        level: i32,
        pool: Option<&PdfWorkPool>,
    ) -> Result<Self, String> {
        Self::stream_with_cache(input, header, level, pool, None)
    }

    pub(crate) fn stream_with_cache(
        input: Cow<'_, [u8]>,
        header: Vec<u8>,
        level: i32,
        pool: Option<&PdfWorkPool>,
        resource_cache: Option<&super::font::PdfResourceCacheHandle>,
    ) -> Result<Self, String> {
        let cache_entry = if level > 0
            && input.len() >= super::font::MIN_CACHED_DEFLATE_INPUT_BYTES
            && input.len() <= super::font::MAX_CACHED_DEFLATE_INPUT_BYTES
        {
            if let Some(compression) = resource_cache
                .and_then(|h| h.lock().ok().map(|c| c.compression_handle()))
            {
                let key = super::font::DeflateStreamCacheKey {
                    sha256: crate::checkpoint::sha256(&input),
                    len: input.len() as u64,
                    level: level.clamp(1, 9),
                };
                if let Some(cached) = compression
                    .lock()
                    .ok()
                    .and_then(|mut c| c.get_deflate_stream(&key))
                {
                    return Ok(Self::shared_stream(
                        &header,
                        "/Filter /FlateDecode",
                        cached,
                    ));
                }
                Some((compression, key))
            } else {
                None
            }
        } else {
            None
        };
        let (input, header) = if let Some(pool) = pool {
            match pool.try_submit_cached(input, header, level, cache_entry.clone()) {
                Ok(body) => return Ok(Self::Pending(body)),
                Err(input) => input,
            }
        } else {
            (input, header)
        };
        if level <= 0 || cache_entry.is_none() {
            return super::worker::build_stream_shared(input, &header, level)
                .map(Self::SharedStream);
        }
        let compressed = super::deflate_bytes(&input, level)?;
        drop(input);
        let payload: Arc<[u8]> = Arc::from(compressed);
        if let Some((compression, key)) = cache_entry {
            if super::font::deflate_payload_fits_cache(payload.len()) {
                if let Ok(mut guard) = compression.lock() {
                    guard.insert_deflate_stream(key, Arc::clone(&payload));
                }
            }
        }
        Ok(Self::shared_stream(&header, "/Filter /FlateDecode", payload))
    }

    pub(crate) fn byte_len(&self) -> Result<usize, String> {
        match self {
            Self::Ready(bytes) => Ok(bytes.len()),
            Self::SharedStream(stream) => Ok(stream.byte_len()),
            Self::Pending(deferred) => Ok(deferred.as_stream()?.byte_len()),
        }
    }

    pub(crate) fn is_empty_and_ends_with_nl(&self) -> Result<(bool, bool), String> {
        match self {
            Self::Ready(bytes) => Ok((bytes.is_empty(), bytes.ends_with(b"\n"))),
            Self::SharedStream(_) => Ok((false, false)),
            Self::Pending(deferred) => {
                let _ = deferred.as_stream()?;
                Ok((false, false))
            }
        }
    }

    pub(crate) fn write_to(&self, out: &mut Vec<u8>) -> Result<(), String> {
        match self {
            Self::Ready(bytes) => {
                out.extend_from_slice(bytes);
                Ok(())
            }
            Self::SharedStream(stream) => {
                stream.write_to(out);
                Ok(())
            }
            Self::Pending(deferred) => {
                deferred.as_stream()?.write_to(out);
                Ok(())
            }
        }
    }

    pub(crate) fn to_vec(&self) -> Result<Vec<u8>, String> {
        match self {
            Self::Ready(bytes) => Ok(bytes.clone()),
            Self::SharedStream(stream) => Ok(stream.to_vec()),
            Self::Pending(deferred) => Ok(deferred.as_stream()?.to_vec()),
        }
    }

    pub(crate) fn as_cow(&self) -> Result<Cow<'_, [u8]>, String> {
        match self {
            Self::Ready(bytes) => Ok(Cow::Borrowed(bytes.as_slice())),
            Self::SharedStream(stream) => Ok(Cow::Owned(stream.to_vec())),
            Self::Pending(deferred) => Ok(Cow::Owned(deferred.as_stream()?.to_vec())),
        }
    }
}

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

/// Crate-private serialized view of the runtime part of one object slot.
///
/// `PdfPersistentSlot` keeps kind/definitions/identifiers/flags inside the
/// schema-33 `FormatState`; emitted bodies, written/scheduled status,
/// object-stream membership and the rejected form marker are runtime-only.
/// The private pre-first-shipout checkpoint profile captures this runtime
/// subset beside the persistent table and validates the two together.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct PdfObjectRuntimeSlot {
    pub body: Option<Vec<u8>>,
    pub used: bool,
    pub scheduled: bool,
    pub rejected: bool,
    /// `(container, zero-based index, debug prefix)` from `ObjStreamMembership`.
    pub os: Option<(PdfObjId, u32, bool)>,
}

/// Crate-private serialized view of the whole runtime object store.
///
/// `dest_names`, completed object streams and the write log are represented
/// so a profile can refuse any non-empty value explicitly instead of silently
/// dropping an owner.  The accepted pre-first-shipout subset has all three
/// empty; the active object stream and per-slot bodies are captured.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct PdfObjectRuntimeTable {
    pub object_stream_level: i32,
    pub object_streams_enabled: bool,
    pub stream_compress_level: i32,
    pub dest_names: Vec<(Vec<u8>, PdfObjId)>,
    pub active_stream: Option<(PdfObjId, Vec<PdfObjId>)>,
    pub completed_streams: Vec<(PdfObjId, Vec<PdfObjId>, i32)>,
    pub write_log: Vec<PdfObjectWriteRecord>,
    pub slots: Vec<PdfObjectRuntimeSlot>,
}

/// Crate-private typed copy of one runtime write-order record.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum PdfObjectWriteRecord {
    Object(PdfObjId),
    ObjectStream(PdfObjId),
}

#[derive(Clone)]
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
    body: Option<ObjectBody>,
    used: bool,
    /// `obj_os_idx`/`obj_offset` after `pdf_os_prepare_obj`: this object was
    /// written into an object stream (runtime-only, like the source's
    /// `pdf_os_*` globals; `undump` resets `obj_offset` to -1).
    os: Option<ObjStreamMembership>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct ObjStreamMembership {
    container: PdfObjId,
    /// Zero-based `/N` index (`obj_os_idx`).
    index: u32,
    /// `pdf_begin_obj` emits its debug prefix using the live parameter,
    /// independently of compression when the containing stream is flushed.
    debug_prefix: bool,
}

/// One buffered `/ObjStm` object (`pdf_os_buf` plus `pdf_os_objnum`).
#[derive(Clone)]
struct ObjStreamBuild {
    object: PdfObjId,
    members: Vec<PdfObjId>,
}

/// Output order of `pdf_write_obj`/`pdf_os_write_objstream` calls.  Bodies are
/// kept in the slots; this log only records when an object or a completed
/// object-stream container was written.
#[derive(Clone)]
enum PdfWriteRecord {
    Object(PdfObjId),
    ObjectStream(PdfObjId),
}

/// A document-owned object table.  Bodies are conventional object payloads;
/// the `N 0 obj` wrapper and final `endobj` are added by `finish`.
#[derive(Clone)]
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
    /// `fixed_pdf_objcompresslevel` (`pdftex.web:15489`; runtime-only).
    object_stream_level: i32,
    /// `pdf_os_enable` (`pdftex.web:15494`; runtime-only).
    object_streams_enabled: bool,
    /// Live `pdf_compress_level` used by an object-stream container and its
    /// optional `% <n> 0 obj` debugging lines. Each member/flush captures
    /// its own value; final serialization must not apply it retroactively.
    stream_compress_level: i32,
    /// `pdf_os_cur_objnum`/`pdf_os_objnum`/`pdf_os_objoff`: the object stream
    /// currently being filled.  Never serialized; a format reload starts with
    /// an empty buffer while reserved container slots remain in `slots`.
    active_stream: Option<ObjStreamBuild>,
    /// Completed object streams in creation order, with their exact member
    /// order.  The container body is rendered at final serialization because
    /// a page object can be begun before its body is available.
    completed_streams: Vec<(PdfObjId, Vec<PdfObjId>, i32)>,
    write_log: Vec<PdfWriteRecord>,
}

impl Default for ObjectStore {
    fn default() -> Self {
        ObjectStore::new()
    }
}

impl ObjectStore {
    /// True only when no PDF object has been allocated, written, buffered
    /// into an object stream, or named.  The initial checkpoint profile
    /// rejects any runtime output state; the persistent typed table alone is
    /// not a PDF transaction.
    pub(crate) fn runtime_is_empty(&self) -> bool {
        self.slots.is_empty()
            && self.user_count == 0
            && self.last_obj == 0
            && self.xform_count == 0
            && self.last_xform == 0
            && self.dest_names.is_empty()
            && self.object_stream_level == 0
            && !self.object_streams_enabled
            && self.stream_compress_level == 0
            && self.active_stream.is_none()
            && self.completed_streams.is_empty()
            && self.write_log.is_empty()
    }

    /// Capture the runtime object table for the private pre-first-shipout
    /// checkpoint profile.  Persistent kind/identifier/flags remain in the
    /// `FormatState` DTO; this is the runtime half.
    pub(crate) fn capture_runtime_table(&self) -> Result<PdfObjectRuntimeTable, String> {
        Ok(PdfObjectRuntimeTable {
            object_stream_level: self.object_stream_level,
            object_streams_enabled: self.object_streams_enabled,
            stream_compress_level: self.stream_compress_level,
            dest_names: self.dest_names.clone(),
            active_stream: self
                .active_stream
                .as_ref()
                .map(|stream| (stream.object, stream.members.clone())),
            completed_streams: self.completed_streams.clone(),
            write_log: self
                .write_log
                .iter()
                .map(|record| match record {
                    PdfWriteRecord::Object(id) => PdfObjectWriteRecord::Object(*id),
                    PdfWriteRecord::ObjectStream(id) => PdfObjectWriteRecord::ObjectStream(*id),
                })
                .collect(),
            slots: self
                .slots
                .iter()
                .map(|slot| {
                    Ok(PdfObjectRuntimeSlot {
                        body: slot
                            .body
                            .as_ref()
                            .map(ObjectBody::to_vec)
                            .transpose()?,
                        used: slot.used,
                        scheduled: slot.scheduled,
                        rejected: slot.rejected,
                        os: slot.os.map(|os| (os.container, os.index, os.debug_prefix)),
                    })
                })
                .collect::<Result<_, String>>()?,
        })
    }

    /// Persistent kind of an object number, as restored from `FormatState`.
    pub(crate) fn persistent_kind(&self, id: PdfObjId) -> Option<PdfObjectKind> {
        id.0.checked_sub(1)
            .and_then(|index| self.slots.get(index as usize))
            .map(|slot| slot.kind)
    }

    pub(crate) fn slot_count(&self) -> usize {
        self.slots.len()
    }

    pub(crate) fn persistent_identifier(&self, id: PdfObjId) -> Option<&PdfObjIdentifier> {
        id.0.checked_sub(1)
            .and_then(|index| self.slots.get(index as usize))
            .and_then(|slot| slot.ident.as_ref())
    }

    pub(crate) fn persistent_flags(&self, id: PdfObjId) -> Option<(bool, bool)> {
        id.0.checked_sub(1)
            .and_then(|index| self.slots.get(index as usize))
            .map(|slot| (slot.defined, slot.annot))
    }

    pub(crate) fn persistent_definitions(&self, id: PdfObjId) -> Option<(bool, bool, bool)> {
        id.0.checked_sub(1)
            .and_then(|index| self.slots.get(index as usize))
            .map(|slot| (slot.raw.is_some(), slot.form.is_some(), slot.ximage.is_some()))
    }

    #[cfg(test)]
    pub(crate) fn set_persistent_kind_for_test(&mut self, id: PdfObjId, kind: PdfObjectKind) {
        if let Some(index) = id.0.checked_sub(1).map(|index| index as usize) {
            if let Some(slot) = self.slots.get_mut(index) {
                slot.kind = kind;
            }
        }
    }

    #[cfg(test)]
    pub(crate) fn clear_dest_names_for_preview(&mut self) {
        self.dest_names.clear();
    }

    pub(crate) fn raw_object_counters(&self) -> (i32, i32, i32, i32) {
        (self.user_count, self.last_obj, self.xform_count, self.last_xform)
    }

    /// Runtime body of an object number after a successful table application.
    pub(crate) fn object_body(&self, id: PdfObjId) -> Option<Cow<'_, [u8]>> {
        id.0.checked_sub(1)
            .and_then(|index| self.slots.get(index as usize))
            .and_then(|slot| slot.body.as_ref())
            .and_then(|body| body.as_cow().ok())
    }

    pub(crate) fn has_body(&self, id: PdfObjId) -> bool {
        id.0.checked_sub(1)
            .and_then(|index| self.slots.get(index as usize))
            .is_some_and(|slot| slot.body.is_some())
    }

    /// Runtime written status after a successful table application.
    pub(crate) fn object_used(&self, id: PdfObjId) -> bool {
        id.0.checked_sub(1)
            .and_then(|index| self.slots.get(index as usize))
            .is_some_and(|slot| slot.used)
    }

    /// Fail closed if any slot marked `used` has no filled body (excluding
    /// completed `/ObjStm` containers whose bodies are synthesized at finish).
    pub(crate) fn check_no_unfilled_used_objects(&self) -> Result<(), String> {
        for (index, slot) in self.slots.iter().enumerate() {
            if !slot.used || slot.body.is_some() {
                continue;
            }
            let is_completed_container = self.object_streams_enabled
                && slot.os.is_none()
                && self
                    .completed_streams
                    .iter()
                    .any(|(container, _, _)| container.0 as usize == index + 1);
            if !is_completed_container {
                return Err(format!(
                    "PDF object {} was marked used but never filled",
                    index + 1
                ));
            }
        }
        Ok(())
    }

    /// Clone only the serialization-relevant state needed to finalize a
    /// standalone one-page preview without mutating the live owner.
    ///
    /// Persistent raw/form/ximage token definitions, object identifiers and
    /// named destinations are omitted because preview finalization only fills
    /// font objects, the one-page `/Pages` node, the catalog and xref/object
    /// streams, and never emits a cross-page name tree.
    pub(crate) fn clone_for_preview_finalization(&self) -> ObjectStore {
        let slots = self
            .slots
            .iter()
            .map(|slot| ObjectEntry {
                kind: slot.kind,
                raw: None,
                form: None,
                ximage: None,
                rejected: false,
                ident: None,
                defined: false,
                annot: false,
                scheduled: false,
                body: slot.body.clone(),
                used: slot.used,
                os: slot.os,
            })
            .collect();
        ObjectStore {
            slots,
            user_count: 0,
            last_obj: 0,
            xform_count: 0,
            last_xform: 0,
            dest_names: Vec::new(),
            object_stream_level: self.object_stream_level,
            object_streams_enabled: self.object_streams_enabled,
            stream_compress_level: self.stream_compress_level,
            active_stream: self.active_stream.clone(),
            completed_streams: self.completed_streams.clone(),
            write_log: self.write_log.clone(),
        }
    }

    /// Build a sparse, conventional-xref `ObjectStore` for crate-private
    /// one-page preview export, retaining only the provably reachable
    /// committed bodies (`keep_bodies`) and preserving slot numbering up to
    /// `self.slots.len()` so existing indirect object numbers remain intact.
    ///
    /// Every other slot remains unused (`used = false`, `body = None`).
    /// Object streams and stream compression are disabled for the ephemeral
    /// in-memory preview.
    pub(crate) fn clone_sparse_for_preview(
        &self,
        keep_bodies: &[PdfObjId],
        keep_reserved: &[PdfObjId],
    ) -> Result<ObjectStore, String> {
        let empty = ObjectEntry {
            kind: PdfObjectKind::Other,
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
            os: None,
        };
        let mut slots = vec![empty; self.slots.len()];
        let mut kept_reserved = vec![false; self.slots.len()];

        for &id in keep_bodies {
            let index = id
                .0
                .checked_sub(1)
                .map(|v| v as usize)
                .filter(|&v| v < self.slots.len())
                .ok_or_else(|| format!("sparse preview object {} is out of range", id.0))?;
            if slots[index].used {
                return Err(format!("duplicate sparse preview body object {}", id.0));
            }
            let orig = &self.slots[index];
            let Some(body) = orig.body.as_ref() else {
                return Err(format!("sparse preview object {} has no body", id.0));
            };
            if !orig.used {
                return Err(format!("sparse preview object {} is not marked used", id.0));
            }
            slots[index].kind = orig.kind;
            slots[index].body = Some(body.clone());
            slots[index].used = true;
        }

        for &id in keep_reserved {
            let index = id
                .0
                .checked_sub(1)
                .map(|v| v as usize)
                .filter(|&v| v < self.slots.len())
                .ok_or_else(|| format!("sparse preview reserved object {} is out of range", id.0))?;
            if slots[index].used || kept_reserved[index] {
                return Err(format!(
                    "duplicate or conflicting sparse preview reserved object {}",
                    id.0
                ));
            }
            let orig = &self.slots[index];
            if orig.used || orig.body.is_some() {
                return Err(format!(
                    "sparse preview reserved object {} is already written",
                    id.0
                ));
            }
            slots[index].kind = orig.kind;
            kept_reserved[index] = true;
        }

        Ok(ObjectStore {
            slots,
            user_count: 0,
            last_obj: 0,
            xform_count: 0,
            last_xform: 0,
            dest_names: Vec::new(),
            object_stream_level: 0,
            object_streams_enabled: false,
            stream_compress_level: 0,
            active_stream: None,
            completed_streams: Vec::new(),
            write_log: Vec::new(),
        })
    }

    /// Validate a runtime table against this persistent object table without
    /// changing either side.  The rules are the measured pre-first-shipout
    /// subset: only Raw/Other slots plus an unwritten reserved Page slot,
    /// bodies only inside the one active object stream, and no named
    /// destinations, completed streams or write-log records.
    pub(crate) fn validate_runtime_table(
        &self,
        table: &PdfObjectRuntimeTable,
    ) -> Result<(), String> {
        self.validate_runtime_table_policy(table, false)
    }

    /// Two-output private profile variant.  It accepts the measured reserved
    /// `Dest`/`Outline` persistent kinds and a named-destination table; the
    /// stricter V10 method above is unchanged.  Object graph/metadata
    /// associations are validated by the checkpoint module after this
    /// persistent/runtime consistency check.
    pub(crate) fn validate_two_output_runtime_table(
        &self,
        table: &PdfObjectRuntimeTable,
    ) -> Result<(), String> {
        self.validate_runtime_table_policy(table, true)
    }

    fn validate_runtime_table_policy(
        &self,
        table: &PdfObjectRuntimeTable,
        allow_outline: bool,
    ) -> Result<(), String> {
        if table.slots.len() != self.slots.len() {
            return Err(format!(
                "object runtime has {} slots for persistent table {}",
                table.slots.len(),
                self.slots.len()
            ));
        }
        if !table.dest_names.is_empty() && !allow_outline {
            return Err(format!(
                "named-destination table has {} live entries",
                table.dest_names.len()
            ));
        }
        if !table.completed_streams.is_empty() {
            return Err(format!(
                "{} completed object streams are outside the accepted subset",
                table.completed_streams.len()
            ));
        }
        if !table.write_log.is_empty() {
            return Err(format!(
                "{} object write-log records are outside the accepted subset",
                table.write_log.len()
            ));
        }
        if !(0..=3).contains(&table.object_stream_level)
            || table.object_streams_enabled != (table.object_stream_level > 0)
        {
            return Err(format!(
                "object-stream configuration level={} enabled={} is inconsistent",
                table.object_stream_level, table.object_streams_enabled
            ));
        }
        if !(0..=9).contains(&table.stream_compress_level) {
            return Err(format!(
                "object-stream compression level {} is outside 0..=9",
                table.stream_compress_level
            ));
        }
        if self.xform_count != 0 || self.last_xform != 0 {
            return Err(format!(
                "form-object counters xform_count={} last_xform={} are outside the accepted subset",
                self.xform_count, self.last_xform
            ));
        }
        if self.user_count < 0 || self.last_obj < 0 {
            return Err(format!(
                "raw-object counters user_count={} last_obj={} are negative",
                self.user_count, self.last_obj
            ));
        }
        let raw_slots = self
            .slots
            .iter()
            .filter(|slot| slot.kind == PdfObjectKind::Raw)
            .count();
        if self.user_count as usize != raw_slots {
            return Err(format!(
                "raw-object counter {} does not match {} persistent Raw slots",
                self.user_count, raw_slots
            ));
        }
        if raw_slots == 0 {
            if self.last_obj != 0 {
                return Err(format!(
                    "last raw object {} exists without a Raw slot",
                    self.last_obj
                ));
            }
        } else {
            let last = self.last_obj as usize;
            if last == 0
                || last > self.slots.len()
                || self.slots[last - 1].kind != PdfObjectKind::Raw
            {
                return Err(format!(
                    "last raw object {} does not name a persistent Raw slot",
                    self.last_obj
                ));
            }
        }

        for (index, (slot, runtime)) in self.slots.iter().zip(&table.slots).enumerate() {
            let id = PdfObjId(index as u32 + 1);
            if slot.raw.is_some() != (slot.kind == PdfObjectKind::Raw) {
                return Err(format!(
                    "object {id:?} raw definition is inconsistent with kind {:?}",
                    slot.kind
                ));
            }
            if slot.form.is_some() || slot.ximage.is_some() {
                return Err(format!(
                    "object {id:?} carries a form/image definition outside the accepted subset"
                ));
            }
            if slot.defined || slot.annot {
                return Err(format!(
                    "object {id:?} persistent defined={} annot={} is outside the accepted subset",
                    slot.defined, slot.annot
                ));
            }
            match slot.kind {
                PdfObjectKind::Raw | PdfObjectKind::Other => {
                    if slot.ident.is_some() {
                        return Err(format!(
                            "object {id:?} ({:?}) has a persistent identifier outside the accepted subset",
                            slot.kind
                        ));
                    }
                }
                PdfObjectKind::Page => {
                    if !matches!(&slot.ident, Some(PdfObjIdentifier::Num(_))) {
                        return Err(format!(
                            "reserved Page object {id:?} has no numeric persistent identifier"
                        ));
                    }
                    if runtime.body.is_some()
                        || runtime.used
                        || runtime.scheduled
                        || runtime.rejected
                        || runtime.os.is_some()
                    {
                        return Err(format!(
                            "reserved Page object {id:?} has live runtime state"
                        ));
                    }
                    continue;
                }
                PdfObjectKind::Dest | PdfObjectKind::Outline if allow_outline => {
                    if slot.kind == PdfObjectKind::Dest {
                        if !matches!(
                            &slot.ident,
                            Some(PdfObjIdentifier::Name(_)) | Some(PdfObjIdentifier::Num(_))
                        ) {
                            return Err(format!(
                                "reserved Dest object {id:?} has no persistent identifier"
                            ));
                        }
                    } else if slot.ident.is_some() {
                        return Err(format!(
                            "Outline object {id:?} has a persistent identifier"
                        ));
                    }
                    if runtime.body.is_some()
                        || runtime.used
                        || runtime.scheduled
                        || runtime.rejected
                        || runtime.os.is_some()
                    {
                        return Err(format!(
                            "{:?} object {id:?} has live runtime state outside the \
                             accepted outline subset",
                            slot.kind
                        ));
                    }
                    continue;
                }
                other => {
                    return Err(format!(
                        "object {id:?} kind {:?} is outside the accepted subset",
                        other
                    ));
                }
            }
            if runtime.scheduled || runtime.rejected {
                return Err(format!(
                    "object {id:?} runtime scheduled={} rejected={} is outside the accepted subset",
                    runtime.scheduled, runtime.rejected
                ));
            }
            match (runtime.used, runtime.body.is_some(), runtime.os) {
                (false, false, None) => {}
                (true, true, Some(_)) => {}
                (false, true, _) => {
                    return Err(format!("object {id:?} has a body but is not marked used"));
                }
                (true, false, _) => {
                    return Err(format!(
                        "object {id:?} is marked used without a complete body"
                    ));
                }
                (true, true, None) => {
                    return Err(format!(
                        "object {id:?} has a standalone body but no write-log record"
                    ));
                }
                (false, false, Some(_)) => {
                    return Err(format!(
                        "object {id:?} has object-stream membership without a written body"
                    ));
                }
            }
        }

        let debug_prefix = table.stream_compress_level == 0;
        match &table.active_stream {
            None => {
                if table.slots.iter().enumerate().any(|(index, slot)| {
                    slot.os.is_some() && self.slots[index].kind != PdfObjectKind::Page
                }) {
                    return Err(
                        "object-stream membership exists without an active container".to_string(),
                    );
                }
            }
            Some((container, members)) => {
                if !table.object_streams_enabled {
                    return Err(
                        "active object stream exists while object streams are disabled".to_string(),
                    );
                }
                let container_index = container
                    .0
                    .checked_sub(1)
                    .map(|index| index as usize)
                    .filter(|index| *index < self.slots.len())
                    .ok_or_else(|| {
                        format!("active object-stream container {container:?} is out of range")
                    })?;
                if self.slots[container_index].kind != PdfObjectKind::Other {
                    return Err(format!(
                        "active object-stream container {container:?} has persistent kind {:?}",
                        self.slots[container_index].kind
                    ));
                }
                let container_runtime = &table.slots[container_index];
                if container_runtime.body.is_some()
                    || container_runtime.used
                    || container_runtime.scheduled
                    || container_runtime.rejected
                    || container_runtime.os.is_some()
                {
                    return Err(format!(
                        "active object-stream container {container:?} has live member runtime"
                    ));
                }
                if members.is_empty() {
                    return Err("active object stream has no members".to_string());
                }
                let mut seen = std::collections::BTreeSet::new();
                for (index, member) in members.iter().enumerate() {
                    if member == container {
                        return Err(format!(
                            "object-stream container {container:?} lists itself as a member"
                        ));
                    }
                    if !seen.insert(*member) {
                        return Err(format!(
                            "object-stream container {container:?} lists member {member:?} twice"
                        ));
                    }
                    let member_index = member
                        .0
                        .checked_sub(1)
                        .map(|value| value as usize)
                        .filter(|value| *value < self.slots.len())
                        .ok_or_else(|| {
                            format!(
                                "object-stream container {container:?} lists out-of-range member \
                                 {member:?}"
                            )
                        })?;
                    if matches!(
                        self.slots[member_index].kind,
                        PdfObjectKind::Page | PdfObjectKind::Dest | PdfObjectKind::Outline
                    ) {
                        return Err(format!(
                            "object-stream member {member:?} is a reserved {:?} object",
                            self.slots[member_index].kind
                        ));
                    }
                    let runtime = &table.slots[member_index];
                    if !runtime.used || runtime.body.is_none() {
                        return Err(format!(
                            "object-stream member {member:?} has no complete body"
                        ));
                    }
                    if runtime.os != Some((*container, index as u32, debug_prefix)) {
                        return Err(format!(
                            "object-stream member {member:?} membership {:?} differs from \
                             container {container:?} order/index/debug {}",
                            runtime.os, index
                        ));
                    }
                }
                for (index, runtime) in table.slots.iter().enumerate() {
                    if let Some((container_id, member_index, debug)) = runtime.os {
                        if container_id != *container
                            || member_index as usize >= members.len()
                            || members[member_index as usize] != PdfObjId(index as u32 + 1)
                            || debug != debug_prefix
                        {
                            return Err(format!(
                                "object {} has stale object-stream membership {:?}",
                                index + 1,
                                runtime.os
                            ));
                        }
                    }
                }
            }
        }
        if allow_outline {
            let mut names = std::collections::BTreeSet::new();
            let mut targets = std::collections::BTreeSet::new();
            for (name, target) in &table.dest_names {
                if name.is_empty() || !names.insert(name.clone()) {
                    return Err(
                        "named-destination table contains an empty or duplicate name".to_string(),
                    );
                }
                let index = target
                    .0
                    .checked_sub(1)
                    .map(|value| value as usize)
                    .filter(|value| *value < self.slots.len())
                    .ok_or_else(|| {
                        format!("named destination {target:?} is out of range")
                    })?;
                let slot = &self.slots[index];
                if slot.kind != PdfObjectKind::Dest
                    || slot.ident != Some(PdfObjIdentifier::Name(name.clone()))
                    || slot.defined
                    || slot.annot
                {
                    return Err(format!(
                        "named destination {target:?} does not match a reserved Dest object                          with the same name"
                    ));
                }
                if !targets.insert(*target) {
                    return Err(format!(
                        "named destination {target:?} is claimed by more than one name"
                    ));
                }
            }
            // The persistent identifier lookup alone cannot rebuild a lost
            // name-tree entry: get_or_create_named_dest appends only on create.
            // Require both directions of the live V11 association. Numeric
            // destinations deliberately have no named-destination entry.
            for (index, slot) in self.slots.iter().enumerate() {
                if slot.kind == PdfObjectKind::Dest
                    && matches!(&slot.ident, Some(PdfObjIdentifier::Name(_)))
                    && !targets.contains(&PdfObjId(index as u32 + 1))
                {
                    return Err(format!(
                        "named destination {:?} is missing from the runtime name table",
                        PdfObjId(index as u32 + 1)
                    ));
                }
            }
        }
        Ok(())
    }

    /// Validate and apply a runtime table onto a persistent table restored
    /// from `FormatState`.  This is the only publication seam; a rejected
    /// table leaves the store unchanged.
    pub(crate) fn apply_runtime_table(
        &mut self,
        table: &PdfObjectRuntimeTable,
    ) -> Result<(), String> {
        self.validate_runtime_table(table)?;
        self.apply_validated_runtime_table(table);
        Ok(())
    }

    /// Two-output profile variant of [`Self::apply_runtime_table`].
    pub(crate) fn apply_two_output_runtime_table(
        &mut self,
        table: &PdfObjectRuntimeTable,
    ) -> Result<(), String> {
        self.validate_two_output_runtime_table(table)?;
        self.apply_validated_runtime_table(table);
        Ok(())
    }

    fn apply_validated_runtime_table(&mut self, table: &PdfObjectRuntimeTable) {
        self.object_stream_level = table.object_stream_level;
        self.object_streams_enabled = table.object_streams_enabled;
        self.stream_compress_level = table.stream_compress_level;
        self.dest_names = table.dest_names.clone();
        self.active_stream = table
            .active_stream
            .as_ref()
            .map(|(object, members)| ObjStreamBuild {
                object: *object,
                members: members.clone(),
            });
        self.completed_streams = table.completed_streams.clone();
        self.write_log = table
            .write_log
            .iter()
            .map(|record| match record {
                PdfObjectWriteRecord::Object(id) => PdfWriteRecord::Object(*id),
                PdfObjectWriteRecord::ObjectStream(id) => PdfWriteRecord::ObjectStream(*id),
            })
            .collect();
        for (slot, runtime) in self.slots.iter_mut().zip(&table.slots) {
            slot.body = runtime.body.clone().map(ObjectBody::Ready);
            slot.used = runtime.used;
            slot.scheduled = runtime.scheduled;
            slot.rejected = runtime.rejected;
            slot.os = runtime
                .os
                .map(|(container, index, debug_prefix)| ObjStreamMembership {
                    container,
                    index,
                    debug_prefix,
                });
        }
    }

    pub fn new() -> ObjectStore {
        ObjectStore {
            slots: Vec::new(),
            user_count: 0,
            last_obj: 0,
            xform_count: 0,
            last_xform: 0,
            dest_names: Vec::new(),
            object_stream_level: 0,
            object_streams_enabled: false,
            stream_compress_level: 0,
            active_stream: None,
            completed_streams: Vec::new(),
            write_log: Vec::new(),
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
                os: None,
            });
        }
        Ok(ObjectStore {
            slots,
            user_count: table.user_count,
            last_obj: table.last_obj,
            xform_count: table.xform_count,
            last_xform: table.last_xform,
            dest_names: Vec::new(),
            object_stream_level: 0,
            object_streams_enabled: false,
            stream_compress_level: 0,
            active_stream: None,
            completed_streams: Vec::new(),
            write_log: Vec::new(),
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
            os: None,
        });
        PdfObjId(self.slots.len() as u32)
    }

    /// Freeze the source `fixed_pdf_objcompresslevel`/`pdf_os_enable` values
    /// (`check_pdfversion`, `pdftex.web:15489-15500`).  Runtime-only: a format
    /// reload reconfigures from the live parameters at its first output.
    pub fn configure_object_streams(&mut self, level: i32, compress_level: i32) {
        self.object_stream_level = level.clamp(0, 3);
        self.object_streams_enabled = self.object_stream_level > 0;
        self.stream_compress_level = compress_level;
    }

    pub fn object_stream_level(&self) -> i32 {
        self.object_stream_level
    }

    pub fn object_streams_enabled(&self) -> bool {
        self.object_streams_enabled
    }

    pub fn set_stream_compress_level(&mut self, level: i32) {
        self.stream_compress_level = level;
    }

    /// `pdf_begin_obj`/`pdf_begin_dict` (`pdftex.web:16904-16951`): claim the
    /// source write point before the body is available.  The page object uses
    /// this to allocate its object-stream container before
    /// `<Generate parent pages object>` allocates the Pages object.
    pub fn begin_object(&mut self, id: PdfObjId, os_level: i32) {
        let index = id.0 as usize - 1;
        if index >= self.slots.len() || self.slots[index].used || self.slots[index].os.is_some() {
            return;
        }
        self.record_write(id, os_level, None);
    }

    /// `pdf_write_obj`/`pdf_end_obj`: write an object body at the source point,
    /// either standalone (`obj_os_idx = -1`) or into the current `/ObjStm`.
    pub fn put_level(&mut self, id: PdfObjId, body: Vec<u8>, os_level: i32) {
        self.put_body_level(id, ObjectBody::Ready(body), os_level);
    }

    /// Record a standalone write in source order, even when its bytes
    /// are still being compressed.
    pub(crate) fn put_standalone_body(&mut self, id: PdfObjId, body: ObjectBody) {
        self.put_body_level(id, body, 0);
    }

    fn put_body_level(&mut self, id: PdfObjId, body: ObjectBody, os_level: i32) {
        let index = id.0 as usize - 1;
        assert!(
            index < self.slots.len() && id.0 > 0,
            "invalid PDF object id"
        );
        if self.slots[index].used || self.slots[index].os.is_some() {
            self.slots[index].body = Some(body);
            return;
        }
        self.record_write(id, os_level, Some(body));
    }

    fn record_write(&mut self, id: PdfObjId, os_level: i32, body: Option<ObjectBody>) {
        let index = id.0 as usize - 1;
        let compressed =
            self.object_streams_enabled && os_level > 0 && self.object_stream_level >= os_level;
        if compressed {
            if self.active_stream.is_none() {
                let container = self.reserve(PdfObjectKind::Other);
                self.active_stream = Some(ObjStreamBuild {
                    object: container,
                    members: Vec::new(),
                });
            }
            let stream = self.active_stream.as_mut().expect("created above");
            let member_index = stream.members.len() as u32;
            stream.members.push(id);
            self.slots[index].os = Some(ObjStreamMembership {
                container: stream.object,
                index: member_index,
                debug_prefix: self.stream_compress_level == 0,
            });
            self.slots[index].used = true;
            self.slots[index].body = body;
            if stream.members.len() == 100 {
                self.flush_object_stream();
            }
        } else {
            self.slots[index].used = true;
            self.slots[index].body = body;
            self.write_log.push(PdfWriteRecord::Object(id));
        }
    }

    /// `pdf_os_write_objstream` (`pdftex.web:16975-17022`): close the current
    /// container.  The body is rendered in `finish`, after every deferred page
    /// object body has arrived.
    pub fn flush_object_stream(&mut self) {
        let Some(mut stream) = self.active_stream.take() else {
            return;
        };
        stream.members.shrink_to_fit();
        let container = stream.object;
        let index = container.0 as usize - 1;
        self.slots[index].used = true;
        self.completed_streams
            .push((container, stream.members, self.stream_compress_level));
        self.write_log.push(PdfWriteRecord::ObjectStream(container));
    }

    /// Build the uncompressed `/ObjStm` header and payload for one completed
    /// container.  Called at final serialization, when all member bodies are
    /// final.
    fn object_stream_body(
        &self,
        container: PdfObjId,
        members: &[PdfObjId],
        compress_level: i32,
        pool: Option<&PdfWorkPool>,
        resource_cache: Option<&super::font::PdfResourceCacheHandle>,
    ) -> Result<ObjectBody, String> {
        let mut offsets = Vec::with_capacity(members.len());
        let mut payload = Vec::new();
        for member in members {
            let slot = &self.slots[member.0 as usize - 1];
            let body = slot
                .body
                .as_ref()
                .ok_or_else(|| {
                    format!(
                        "PDF object {} in object stream {} was never filled",
                        member.0, container.0
                    )
                })?;
            offsets.push(payload.len());
            if slot.os.expect("object-stream member").debug_prefix {
                payload.extend_from_slice(format!("% {} 0 obj\n", member.0).as_bytes());
            }
            let body_start = payload.len();
            body.write_to(&mut payload)?;
            if !payload[body_start..].ends_with(b"\n") {
                payload.push(b'\n');
            }
        }
        let mut header = Vec::new();
        for (index, (member, offset)) in members.iter().zip(offsets.iter()).enumerate() {
            header.extend_from_slice(format!("{} {}", member.0, offset).as_bytes());
            if index % 10 == 9 {
                header.push(b'\n');
            } else {
                header.push(b' ');
            }
        }
        if header.is_empty() {
            return Ok(ObjectBody::Ready(Vec::new()));
        }
        *header.last_mut().expect("non-empty") = b'\n';
        let first = header.len();
        let mut data = header;
        data.extend_from_slice(&payload);
        // `sup_pdf_os_buf_size` (`pdftex.web:15352`): the source grows the
        // object-stream buffer up to this hard limit and then overflows.
        if data.len() > 5_000_000 {
            return Err("PDF object stream buffer overflow".to_string());
        }
        let header = format!("/Type /ObjStm\n/N {}\n/First {first}\n", members.len());
        ObjectBody::stream_with_cache(
            Cow::Owned(data),
            header.into_bytes(),
            compress_level,
            pool,
            resource_cache,
        )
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
    /// undump, so this is deliberately runtime-only.  The body is the
    /// completion marker: a form is marked `used` when its stream write
    /// begins, but a recursive reference during that traversal must still be
    /// rejected as a typed cycle rather than silently skipped.
    pub fn form_is_written(&self, id: PdfObjId) -> bool {
        id.0.checked_sub(1)
            .and_then(|index| self.slots.get(index as usize))
            .is_some_and(|slot| {
                slot.kind == PdfObjectKind::Form && slot.used && slot.body.is_some()
            })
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
        self.mark_raw_body_written(id, ObjectBody::Ready(body))
    }

    pub(crate) fn mark_raw_body_written(&mut self, id: i32, body: ObjectBody) -> bool {
        if id <= 0 {
            return false;
        }
        let Some(slot) = self.slots.get(id as usize - 1) else {
            return false;
        };
        if slot.kind != PdfObjectKind::Raw || slot.used {
            return false;
        }
        // `pdf_write_obj` (`pdftex.web:19451`): a stream object uses
        // `pdf_begin_dict(n, 0)`; a plain object uses `pdf_begin_obj(n, 1)`.
        let level = if slot.raw.as_ref().is_some_and(|def| def.stream) {
            0
        } else {
            1
        };
        self.put_body_level(PdfObjId(id as u32), body, level);
        // The rendered body is runtime-only; the expanded definition stays
        // in the persistent table.  pdfTeX's `delete_toks` frees the token
        // list after rendering, after which a later reference in a reloaded
        // format reads freed memory (a source crash/`\CLOBBERED.` edge).
        // Keeping the real tokens is the bounded recovery: it never persists
        // rendered bytes, and a dump/load cannot invent a body the source
        // definition did not contain.
        true
    }

    /// Fill a standalone runtime object (`obj_os_idx = -1`).  This is the
    /// stream-object path (page/form content, images, font programs, CMaps).
    pub fn put(&mut self, id: PdfObjId, body: Vec<u8>) {
        self.put_level(id, body, 0);
    }

    pub fn add(&mut self, kind: PdfObjectKind, body: Vec<u8>) -> PdfObjId {
        let id = self.reserve(kind);
        self.put(id, body);
        id
    }

    pub fn add_level(&mut self, kind: PdfObjectKind, body: Vec<u8>, level: i32) -> PdfObjId {
        let id = self.reserve(kind);
        self.put_level(id, body, level);
        id
    }

    #[cfg(test)]
    pub fn bodies(&self) -> impl Iterator<Item = Cow<'_, [u8]>> {
        self.slots
            .iter()
            .filter_map(|slot| slot.body.as_ref())
            .map(|body| body.as_cow().unwrap())
    }

    /// Serialize the header, every in-use object and either the source
    /// conventional xref table or the `pdf_os_enable` xref stream.  `catalog`
    /// must be filled.  `info`, custom trailer token bytes and the final `/ID`
    /// bytes follow `<Output the trailer>` (`pdftex.web:20475-20496`).
    pub fn finish(
        &mut self,
        catalog: PdfObjId,
        info: Option<PdfObjId>,
        trailer_toks: Option<&[u8]>,
        trailer_id: Option<&[u8]>,
        major: i32,
        minor: i32,
    ) -> Result<Vec<u8>, String> {
        self.finish_with_pool(catalog, info, trailer_toks, trailer_id, major, minor, None)
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn finish_with_pool(
        &mut self,
        catalog: PdfObjId,
        info: Option<PdfObjId>,
        trailer_toks: Option<&[u8]>,
        trailer_id: Option<&[u8]>,
        major: i32,
        minor: i32,
        pool: Option<&PdfWorkPool>,
    ) -> Result<Vec<u8>, String> {
        self.finish_with_pool_and_cache(
            catalog,
            info,
            trailer_toks,
            trailer_id,
            major,
            minor,
            pool,
            None,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn finish_with_pool_and_cache(
        &mut self,
        catalog: PdfObjId,
        info: Option<PdfObjId>,
        trailer_toks: Option<&[u8]>,
        trailer_id: Option<&[u8]>,
        major: i32,
        minor: i32,
        pool: Option<&PdfWorkPool>,
        resource_cache: Option<&super::font::PdfResourceCacheHandle>,
    ) -> Result<Vec<u8>, String> {
        if self.object_streams_enabled {
            self.finish_object_streams(
                catalog,
                info,
                trailer_toks,
                trailer_id,
                major,
                minor,
                pool,
                resource_cache,
            )
        } else {
            self.finish_conventional(catalog, info, trailer_toks, trailer_id, major, minor, pool)
        }
    }

    /// `<Output the |obj_tab|>` (`pdftex.web:20409-20425`).  The zero-object
    /// behavior is unchanged from every earlier conventional slice.
    #[allow(clippy::too_many_arguments)]
    fn finish_conventional(
        &self,
        catalog: PdfObjId,
        info: Option<PdfObjId>,
        trailer_toks: Option<&[u8]>,
        trailer_id: Option<&[u8]>,
        major: i32,
        minor: i32,
        pool: Option<&PdfWorkPool>,
    ) -> Result<Vec<u8>, String> {
        if let Some(pool) = pool {
            pool.help_drain();
        }
        for (index, slot) in self.slots.iter().enumerate() {
            if slot.used && slot.body.is_none() {
                return Err(format!(
                    "PDF object {} was marked used but never filled",
                    index + 1
                ));
            }
        }
        let capacity = self.slots.iter().filter_map(|slot| slot.body.as_ref()).try_fold(
            256,
            |size, body| Ok::<_, String>(size + body.byte_len()?),
        )?;
        let mut out = Vec::with_capacity(capacity);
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
            body.write_to(&mut out)?;
            let (is_empty, ends_nl) = body.is_empty_and_ends_with_nl()?;
            if !is_empty && !ends_nl {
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

    /// `<Output the cross-reference stream dictionary@>` and `<Output the
    /// trailer@>` when `pdf_os_enable` is true (`pdftex.web:20427-20498`).
    /// Objects are emitted in source write order, not object-number order, so
    /// `/ObjStm` containers occupy exactly the file position of
    /// `pdf_os_write_objstream`.
    #[allow(clippy::too_many_arguments)]
    fn finish_object_streams(
        &mut self,
        catalog: PdfObjId,
        info: Option<PdfObjId>,
        trailer_toks: Option<&[u8]>,
        trailer_id: Option<&[u8]>,
        major: i32,
        minor: i32,
        pool: Option<&PdfWorkPool>,
        resource_cache: Option<&super::font::PdfResourceCacheHandle>,
    ) -> Result<Vec<u8>, String> {
        // `<Finish the PDF file>` flushes the final buffered object stream
        // before allocating the xref stream object.
        self.flush_object_stream();

        for (index, slot) in self.slots.iter().enumerate() {
            if slot.used
                && slot.body.is_none()
                && slot.os.is_none()
                && !self
                    .completed_streams
                    .iter()
                    .any(|(container, _, _)| container.0 as usize == index + 1)
            {
                return Err(format!(
                    "PDF object {} was marked used but never filled",
                    index + 1
                ));
            }
        }

        let objstm_pool = pool.filter(|p| self.completed_streams.len() > 1 || p.is_active());
        let mut container_bodies = HashMap::with_capacity(self.completed_streams.len());
        for (container, members, compress_level) in &self.completed_streams {
            let body = self.object_stream_body(
                *container,
                members,
                *compress_level,
                objstm_pool,
                resource_cache,
            )?;
            container_bodies.insert(*container, body);
        }

        if let Some(pool) = pool {
            pool.help_drain();
        }

        let capacity = self.slots.iter().filter_map(|slot| slot.body.as_ref()).try_fold(
            512,
            |size, body| Ok::<_, String>(size + body.byte_len()?),
        )?;
        let mut out = Vec::with_capacity(capacity);
        out.extend_from_slice(format!("%PDF-{major}.{minor}\n").as_bytes());
        out.extend_from_slice(b"%\xE2\xE3\xCF\xD3\n");

        let mut offsets = vec![0usize; self.slots.len() + 1];
        for record in &self.write_log {
            let (id, body) = match *record {
                PdfWriteRecord::Object(id) => {
                    let number = id.0 as usize;
                    let body = self.slots[number - 1]
                        .body
                        .as_ref()
                        .ok_or_else(|| format!("PDF object {number} was never filled"))?;
                    (id, body)
                }
                PdfWriteRecord::ObjectStream(id) => {
                    let body = container_bodies
                        .get(&id)
                        .ok_or_else(|| format!("object stream {} has no rendered body", id.0))?;
                    (id, body)
                }
            };
            let number = id.0 as usize;
            offsets[number] = out.len();
            out.extend_from_slice(format!("{number} 0 obj\n").as_bytes());
            body.write_to(&mut out)?;
            let (is_empty, ends_nl) = body.is_empty_and_ends_with_nl()?;
            if !is_empty && !ends_nl {
                out.push(b'\n');
            }
            out.extend_from_slice(b"endobj\n");
        }

        // The xref object is allocated after the final object-stream flush,
        // so it is the last system object (`pdf_new_dict(..., 0)`).
        let xref = self.reserve(PdfObjectKind::Other);
        let xref_number = xref.0 as usize;
        offsets.push(0);
        let xref_offset = out.len();
        offsets[xref_number] = xref_offset;
        self.slots[xref_number - 1].used = true;

        let width = if xref_offset / 256 > 16_777_215 {
            5
        } else if xref_offset > 16_777_215 {
            4
        } else if xref_offset > 65_535 {
            3
        } else {
            2
        };

        // `<Build a linked list of free objects>`: 1..sys_obj_ptr, ascending
        // chain; object 0 links to the first free object.
        let mut free_next = vec![0usize; self.slots.len() + 1];
        let mut first_free = 0usize;
        for number in (1..=self.slots.len()).rev() {
            if !self.slots[number - 1].used {
                free_next[number] = first_free;
                first_free = number;
            }
        }
        free_next[0] = first_free;

        let entry_width = 1 + width + 1;
        let mut payload = Vec::with_capacity((self.slots.len() + 1) * entry_width);
        for number in 0..=self.slots.len() {
            let push = |kind: u8, field2: usize, field3: u8, payload: &mut Vec<u8>| {
                payload.push(kind);
                for shift in (0..width).rev() {
                    payload.push(((field2 >> (8 * shift)) & 0xff) as u8);
                }
                payload.push(field3);
            };
            if number == 0 {
                push(0, free_next[0], 255, &mut payload);
            } else if number == xref_number {
                push(1, xref_offset, 0, &mut payload);
            } else if !self.slots[number - 1].used {
                push(0, free_next[number], 255, &mut payload);
            } else if let Some(os) = self.slots[number - 1].os {
                push(2, os.container.0 as usize, os.index as u8, &mut payload);
            } else {
                push(1, offsets[number], 0, &mut payload);
            }
        }
        let (compressed, filter) = crate::pdf::compress_bytes(&payload, self.stream_compress_level);
        let size = self.slots.len() + 1;
        let mut body = format!(
            "<<\n/Type /XRef\n/Index [0 {size}]\n/Size {size}\n/W [1 {width} 1]\n/Root {} 0 R\n",
            catalog.0
        )
        .into_bytes();
        if let Some(info) = info {
            body.extend_from_slice(format!("/Info {} 0 R\n", info.0).as_bytes());
        }
        if let Some(toks) = trailer_toks {
            if !toks.is_empty() {
                body.extend_from_slice(toks);
                body.push(b'\n');
            }
        }
        if let Some(id) = trailer_id {
            body.extend_from_slice(b"/ID [<");
            body.extend_from_slice(id);
            body.extend_from_slice(b"> <");
            body.extend_from_slice(id);
            body.extend_from_slice(b">]\n");
        }
        body.extend_from_slice(format!("/Length {}\n", compressed.len()).as_bytes());
        if !filter.is_empty() {
            body.extend_from_slice(filter.as_bytes());
            body.push(b'\n');
        }
        body.extend_from_slice(b">>\nstream\n");
        body.extend_from_slice(&compressed);
        body.extend_from_slice(b"\nendstream");
        let final_body = body;
        out.extend_from_slice(format!("{xref_number} 0 obj\n").as_bytes());
        out.extend_from_slice(&final_body);
        out.extend_from_slice(b"\nendobj\n");
        out.extend_from_slice(format!("startxref\n{}\n%%EOF\n", offsets[xref_number]).as_bytes());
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
    fn two_output_runtime_requires_every_named_destination() {
        let mut store = ObjectStore::new();
        store.get_or_create_named_dest(b"first".to_vec());
        store.get_or_create_named_dest(b"second".to_vec());
        store.get_or_create_num_dest(7);
        let complete = store.capture_runtime_table().unwrap();
        assert!(store.validate_two_output_runtime_table(&complete).is_ok());
        for remaining in [0, 1] {
            let mut missing = complete.clone();
            missing.dest_names.truncate(remaining);
            assert!(store.validate_two_output_runtime_table(&missing)
                .unwrap_err().contains("missing from the runtime name table"));
        }
        // Numeric destinations do not belong in the name tree.
        let mut numeric = ObjectStore::new();
        numeric.get_or_create_num_dest(7);
        assert!(numeric.validate_two_output_runtime_table(
            &numeric.capture_runtime_table().unwrap()).is_ok());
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
        assert!(def
            .attr
            .as_ref()
            .unwrap()
            .ptr_eq(&def.resources.as_ref().unwrap()));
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
    fn empty_object_stream_member_has_its_own_newline() {
        let mut store = ObjectStore::new();
        store.configure_object_streams(3, 0);
        store.add_level(PdfObjectKind::Other, Vec::new(), 1);
        let catalog = store.add_level(PdfObjectKind::Other, b"<< /Type /Catalog >>".to_vec(), 1);
        let bytes = store.finish(catalog, None, None, None, 1, 7).unwrap();
        let text = String::from_utf8_lossy(&bytes);
        assert!(text.contains("1 0 3 11\n% 1 0 obj\n\n% 3 0 obj\n"), "{text}");
    }

    #[test]
    fn object_stream_levels_allocate_source_container_numbers() {
        let mut store = ObjectStore::new();
        store.configure_object_streams(2, 0);
        let first = store.add_level(PdfObjectKind::Other, b"<< /A 1 >>".to_vec(), 1);
        // `pdf_os_prepare_obj` allocates the container with `pdf_new_objnum`
        // on the first eligible write, after the member's own number.
        assert_eq!(first.number(), 1);
        assert_eq!(store.len(), 2, "container takes the next object number");
        assert_eq!(store.next_id(), 3);
        let standalone = store.add_level(PdfObjectKind::Other, b"<< /B 2 >>".to_vec(), 3);
        assert_eq!(standalone.number(), 3, "level 3 exceeds fixed level 2");
        let second = store.add_level(PdfObjectKind::Other, b"<< /C 3 >>".to_vec(), 2);
        assert_eq!(second.number(), 4);
        let catalog = store.add_level(PdfObjectKind::Other, b"<< /Type /Catalog >>".to_vec(), 1);
        assert_eq!(catalog.number(), 5);
        let bytes = store.finish(catalog, None, None, None, 1, 7).unwrap();
        let text = String::from_utf8_lossy(&bytes);
        assert!(
            text.contains("2 0 obj\n<<\n/Type /ObjStm\n/N 3\n"),
            "{text}"
        );
        assert!(
            text.contains("3 0 obj\n<< /B 2 >>"),
            "level-3 object is standalone"
        );
        assert!(text.contains("/Type /XRef"), "{text}");
        assert!(
            text.contains("/Size 7"),
            "xref object numbers include container/xref: {text}"
        );
        assert!(
            !text.contains("\nxref\n"),
            "no conventional xref with os_enable"
        );
    }

    #[test]
    fn object_stream_flushes_after_the_source_100_object_limit() {
        let mut store = ObjectStore::new();
        store.configure_object_streams(1, 0);
        for index in 0..105 {
            store.add_level(
                PdfObjectKind::Other,
                format!("<< /N {index} >>").into_bytes(),
                1,
            );
        }
        let catalog = store.add_level(PdfObjectKind::Other, b"<< /Type /Catalog >>".to_vec(), 3);
        let bytes = store.finish(catalog, None, None, None, 1, 7).unwrap();
        let text = String::from_utf8_lossy(&bytes);
        assert!(text.contains("/Type /ObjStm"), "{text}");
        assert_eq!(text.matches("/N 100\n").count(), 1, "{text}");
        assert_eq!(text.matches("/N 5\n").count(), 1, "{text}");
        // First container is object 2; the second follows the 100th member
        // (`pdf_os_max_objs` is a source constant).
        assert!(text.contains("2 0 obj\n<<\n/Type /ObjStm"), "{text}");
        assert!(text.contains("103 0 obj\n<<\n/Type /ObjStm"), "{text}");
    }

    #[test]
    fn object_stream_buffers_are_runtime_only_but_container_slots_persist() {
        let mut store = ObjectStore::new();
        store.configure_object_streams(2, 0);
        let first = store.add_level(PdfObjectKind::Other, b"<< /A 1 >>".to_vec(), 1);
        let second = store.add_level(PdfObjectKind::Other, b"<< /B 2 >>".to_vec(), 1);
        assert_eq!((first.number(), second.number()), (1, 3));
        assert_eq!(store.next_id(), 4);

        let restored = roundtrip(&store);
        assert_eq!(restored.len(), 3, "container slot is part of obj_tab");
        assert_eq!(restored.next_id(), 4, "sys_obj_ptr survives the dump");
        assert!(!restored.object_streams_enabled());
        assert_eq!(restored.object_stream_level(), 0);
        let next = restored.next_id();
        let mut restored = restored;
        let object = restored.add_level(PdfObjectKind::Other, b"<< /C 3 >>".to_vec(), 1);
        assert_eq!(object.number(), next, "reload starts a fresh buffer");
        let catalog = restored.add_level(PdfObjectKind::Other, b"<< /Type /Catalog >>".to_vec(), 1);
        let bytes = restored.finish(catalog, None, None, None, 1, 7).unwrap();
        // A reloaded format reconfigures at its first output, so this direct
        // unit path stays conventional and the old container is a free entry.
        let text = String::from_utf8_lossy(&bytes);
        assert!(text.contains("\nxref\n"), "{text}");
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
