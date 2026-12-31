//! Native PDF-page inclusion through `\pdfximage` (`read_pdf_info` + the
//! object copying half of pinned `pdftoepdf.cc`).
//!
//! The source delegates PDF parsing to poppler/xpdf and then emits the
//! selected page as a real Form XObject: the page box, rotation matrix,
//! copied page-dictionary entries, inherited resources, font programs,
//! content streams and the entire reachable indirect-object graph.  This
//! module keeps the same boundary with the pure-Rust `lopdf` object/stream
//! reader (xref tables *and* xref/object streams, references, page tree and
//! inherited attributes).  It deliberately contains no old `lrs-layout`
//! placement, trim, calibration or rasterisation policy.
//!
//! Byte formatting follows `pdftoepdf.cc`'s `copyObject`, `copyName`,
//! `convertNumToPDF`, `stripzeros` and the source header order.  Object
//! numbers are destination IDs from the VM object table; the source
//! document-to-destination identity map lives in [`SourceDocument`] and is
//! shared by the inclusions that are active together (`InObj`), then freed
//! by [`SourceCache`]'s `epdf_delete` transition.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use lopdf::{Dictionary, Document, Object, ObjectId, Stream};

use crate::pdf::object::{ObjectStore, PdfObjId, PdfObjectKind};

/// Source `pdf_box_spec_*` codes (`pdftex.web:16767-16771`).
pub const BOX_SPEC_MEDIA: i32 = 1;
pub const BOX_SPEC_CROP: i32 = 2;
pub const BOX_SPEC_BLEED: i32 = 3;
pub const BOX_SPEC_TRIM: i32 = 4;
pub const BOX_SPEC_ART: i32 = 5;

#[derive(Clone, Debug, PartialEq)]
pub enum ImportError {
    /// Source `xpdf: reading PDF image failed` (unreadable, encrypted with a
    /// non-empty user password, unsupported security handler).
    ReadingFailed,
    /// `PDF inclusion: found PDF version <...>, but at most version <...> allowed`
    Version { found: f64, wanted: f64 },
    /// `PDF inclusion: required page does not exist <num_pages>`
    MissingPage(i32),
    /// `PDF inclusion: invalid destination <name>`
    InvalidDestination(Vec<u8>),
    /// `PDF inclusion: destination is not a page <name>`
    DestinationNotPage(Vec<u8>),
    /// `PDF inclusion: unknown value of pagebox spec (<n>)`
    UnknownPageBox(i32),
    /// A source-level type error in the page/resources graph.  The source
    /// formats these with its own text; they are fatal (`pdftex_fail`).
    Type(String),
}

impl ImportError {
    pub fn message(&self) -> Vec<u8> {
        match self {
            ImportError::ReadingFailed => b"xpdf: reading PDF image failed".to_vec(),
            ImportError::Version { found, wanted } => format!(
                "PDF inclusion: found PDF version <{found:.1}>, but at most version <{wanted:.1}> allowed"
            )
            .into_bytes(),
            ImportError::MissingPage(pages) => {
                format!("PDF inclusion: required page does not exist <{pages}>").into_bytes()
            }
            ImportError::InvalidDestination(name) => {
                let mut out = b"PDF inclusion: invalid destination <".to_vec();
                out.extend_from_slice(name);
                out.push(b'>');
                out
            }
            ImportError::DestinationNotPage(name) => {
                let mut out = b"PDF inclusion: destination is not a page <".to_vec();
                out.extend_from_slice(name);
                out.push(b'>');
                out
            }
            ImportError::UnknownPageBox(code) => {
                format!("PDF inclusion: unknown value of pagebox spec ({code})").into_bytes()
            }
            ImportError::Type(text) => text.clone().into_bytes(),
        }
    }
}

/// Selected-page information returned by `read_pdf_info`.
#[derive(Clone, Debug, PartialEq)]
pub struct PageInfo {
    pub page_number: i32,
    pub pages: i32,
    /// Effective selected box in source `PDFRectangle` order.
    pub bbox: [f64; 4],
    /// Normalized `epdf_rotate` (`%360`, negative made positive).
    pub rotate: i32,
    /// The raw page `/Rotate` used by `write_epdf`'s matrix switch.
    pub raw_rotate: i32,
    /// Source `bp2int` values (`epdf_orig_x`, `epdf_orig_y`).
    pub orig_x: i32,
    pub orig_y: i32,
    pub width: i32,
    pub height: i32,
    pub has_group: bool,
    /// Raw `/UserUnit`, retained for evidence only: pinned xpdf/pdfTeX does
    /// not apply it to the page box.
    pub user_unit: f64,
}

#[derive(Clone)]
pub struct SourceDocument {
    pub doc: Document,
    /// `InObj` destination identity map shared while this record is active;
    /// `reset_copied_objects` is `free_in_obj_list`.
    pub map: HashMap<ObjectId, PdfObjId>,
    /// Destination objects allocated but not yet written.
    pub queue: Vec<(PdfObjId, ObjectId)>,
    pub written: HashSet<PdfObjId>,
}

impl SourceDocument {
    pub fn open(bytes: &[u8]) -> Result<SourceDocument, ImportError> {
        let doc = Document::load_mem(bytes).map_err(|_| ImportError::ReadingFailed)?;
        // The source opens PDFDoc without a password and requires
        // `okToPrint()`.  A document whose security handler cannot be
        // satisfied by the empty user password is unreadable.
        if doc.trailer.get(b"Encrypt").is_ok() && doc.encryption_state.is_none() {
            return Err(ImportError::ReadingFailed);
        }
        Ok(SourceDocument {
            doc,
            map: HashMap::new(),
            queue: Vec::new(),
            written: HashSet::new(),
        })
    }

    /// `free_in_obj_list` (`pdftoepdf.cc:227-235`): forget which source
    /// objects were copied while keeping the parsed document for the next
    /// `find_add_document` reuse.
    pub fn reset_copied_objects(&mut self) {
        self.map.clear();
        self.queue.clear();
        self.written.clear();
    }

    /// `read_pdf_info` (`pdftoepdf.cc:758-851`): version check, page/named
    /// selection, effective page box, rotation and page group.
    pub fn page_info(
        &self,
        page_name: Option<&[u8]>,
        page_num: i32,
        pagebox_spec: i32,
        major: i32,
        minor: i32,
    ) -> Result<(PageInfo, Vec<ImportError>), ImportError> {
        let mut warnings = Vec::new();
        let pages_map = self.doc.get_pages();
        let page_count = pages_map.len() as i32;
        let wanted = major as f64 + minor as f64 * 0.1;
        let found = parse_pdf_version(&self.doc.version);
        // `pdf_version_found > pdf_version_wanted + 0.01`.
        if found > wanted + 0.01 {
            warnings.push(ImportError::Version { found, wanted });
        }

        let (page_number, page_id) = if let Some(name) = page_name {
            let target = self.named_destination_page(name)?;
            let number = pages_map
                .iter()
                .position(|(_, id)| *id == target)
                .map(|index| index as i32 + 1)
                .ok_or_else(|| ImportError::DestinationNotPage(name.to_vec()))?;
            (number, target)
        } else {
            if page_num <= 0 || page_num > page_count {
                return Err(ImportError::MissingPage(page_count));
            }
            (
                page_num,
                *pages_map
                    .get(&(page_num as u32))
                    .ok_or(ImportError::MissingPage(page_count))?,
            )
        };

        let dict = self
            .doc
            .get_dictionary(page_id)
            .map_err(|_| ImportError::ReadingFailed)?;
        // Poppler `PageAttrs`: MediaBox and CropBox are inherited page-tree
        // attributes; an invalid local box is ignored and the parent value
        // remains in effect.  The default MediaBox is US Letter.
        let mut media = self
            .inherited_box(dict, b"MediaBox")
            .unwrap_or([0.0, 0.0, 612.0, 792.0]);
        let mut crop = self.inherited_box(dict, b"CropBox").unwrap_or(media);
        // `PageAttrs` clamps the page's CropBox extents to MediaBox before
        // clipping all selected boxes.  The dimension check is the source
        // `isPage` branch (only a /Type /Page node).
        if is_page_dict(dict) {
            if crop[2] - crop[0] > media[2] - media[0] {
                crop[0] = media[0];
                crop[2] = media[2];
            }
            if crop[3] - crop[1] > media[3] - media[1] {
                crop[1] = media[1];
                crop[3] = media[3];
            }
        }
        // Bleed/Trim/Art are not inherited attributes in Poppler: each starts
        // from the effective CropBox, then a valid local box replaces it.
        let bleed = self.local_box(dict, b"BleedBox").unwrap_or(crop);
        let trim = self.local_box(dict, b"TrimBox").unwrap_or(crop);
        let art = self.local_box(dict, b"ArtBox").unwrap_or(crop);
        // `PageAttrs::clipBoxes()` clamps every effective box to MediaBox.
        media = clip_box(media, media);
        crop = clip_box(crop, media);
        let bleed = clip_box(bleed, media);
        let trim = clip_box(trim, media);
        let art = clip_box(art, media);
        let bbox = match pagebox_spec {
            BOX_SPEC_MEDIA => media,
            BOX_SPEC_CROP => crop,
            BOX_SPEC_BLEED => bleed,
            BOX_SPEC_TRIM => trim,
            BOX_SPEC_ART => art,
            other => return Err(ImportError::UnknownPageBox(other)),
        };
        // Source swaps a descending box so width/height stay positive.
        let (x1, x2) = if bbox[2] > bbox[0] {
            (bbox[0], bbox[2])
        } else {
            (bbox[2], bbox[0])
        };
        let (y1, y2) = if bbox[3] > bbox[1] {
            (bbox[1], bbox[3])
        } else {
            (bbox[3], bbox[1])
        };
        let raw_rotate = self.inherited_int(dict, b"Rotate").unwrap_or(0);
        let rotate = raw_rotate.rem_euclid(360);
        let has_group = dict
            .get(b"Group")
            .ok()
            .and_then(|value| self.resolve(value))
            .is_some_and(|value| value.as_dict().is_ok());
        let user_unit = self.inherited_number(dict, b"UserUnit").unwrap_or(1.0);
        Ok((
            PageInfo {
                page_number,
                pages: page_count,
                bbox: [x1, y1, x2, y2],
                rotate,
                raw_rotate,
                orig_x: bp2int(epdf_float(x1)),
                orig_y: bp2int(epdf_float(y1)),
                width: bp2int(epdf_float(x2 - x1)),
                height: bp2int(epdf_float(y2 - y1)),
                has_group,
                user_unit,
            },
            warnings,
        ))
    }

    /// Inherited box with Poppler `readBox` validation.  A malformed local
    /// box does not mask a valid ancestor value, and all-zero boxes are
    /// invalid.  Coordinates are normalized to increasing order.
    fn inherited_box(&self, page: &Dictionary, key: &[u8]) -> Option<[f64; 4]> {
        let mut dict = page;
        for _ in 0..64 {
            if let Ok(obj) = dict.get(key) {
                if let Some(bbox) = self.read_box(obj) {
                    return Some(bbox);
                }
            }
            let parent = dict.get(b"Parent").ok()?.as_reference().ok()?;
            dict = self.doc.get_dictionary(parent).ok()?;
        }
        None
    }

    /// Non-inherited page box (`BleedBox`/`TrimBox`/`ArtBox`).
    fn local_box(&self, page: &Dictionary, key: &[u8]) -> Option<[f64; 4]> {
        page.get(key).ok().and_then(|obj| self.read_box(obj))
    }

    fn read_box(&self, obj: &Object) -> Option<[f64; 4]> {
        let obj = self.resolve(obj)?;
        let array = obj.as_array().ok()?;
        if array.len() != 4 {
            return None;
        }
        let mut values = [0.0; 4];
        for (slot, obj) in values.iter_mut().zip(array.iter()) {
            let obj = self.resolve(obj)?;
            *slot = object_number(obj)?;
        }
        // Poppler rejects an all-zero box, then normalizes descending values.
        if values == [0.0, 0.0, 0.0, 0.0] {
            return None;
        }
        if values[0] > values[2] {
            values.swap(0, 2);
        }
        if values[1] > values[3] {
            values.swap(1, 3);
        }
        Some(values)
    }

    fn inherited_int(&self, page: &Dictionary, key: &[u8]) -> Option<i32> {
        let mut dict = page;
        for _ in 0..64 {
            if let Ok(obj) = dict.get(key) {
                if let Some(value) = self.resolve(obj).and_then(|obj| match obj {
                    Object::Integer(value) => Some(*value as i32),
                    _ => None,
                }) {
                    return Some(value);
                }
            }
            let parent = dict.get(b"Parent").ok()?.as_reference().ok()?;
            dict = self.doc.get_dictionary(parent).ok()?;
        }
        None
    }

    fn inherited_number(&self, page: &Dictionary, key: &[u8]) -> Option<f64> {
        self.inherited(page, key)
            .and_then(|obj| self.resolve(obj))
            .and_then(object_number)
    }

    /// Walk the page tree for an inheritable attribute (`PageAttrs`).
    fn inherited<'a>(&'a self, page: &'a Dictionary, key: &[u8]) -> Option<&'a Object> {
        let mut dict = page;
        for _ in 0..64 {
            if let Ok(obj) = dict.get(key) {
                return Some(obj);
            }
            let parent = dict.get(b"Parent").ok()?.as_reference().ok()?;
            dict = self.doc.get_dictionary(parent).ok()?;
        }
        None
    }

    /// Catalog named destinations (`/Dests` or `/Names << /Dests ... >>`)
    /// resolve to a page object reference, the subset of `findDest` needed by
    /// page selection.
    fn named_destination_page(&self, name: &[u8]) -> Result<ObjectId, ImportError> {
        let catalog = self.doc.catalog().map_err(|_| ImportError::ReadingFailed)?;
        if let Ok(dests) = catalog.get(b"Dests") {
            let dests = self.resolve(dests);
            if let Some(dict) = dests.and_then(|o| o.as_dict().ok()) {
                if let Ok(value) = dict.get(name) {
                    return self.destination_page(value, name);
                }
            }
        }
        if let Ok(names) = catalog.get(b"Names") {
            let names = self.resolve(names);
            if let Some(dict) = names.and_then(|o| o.as_dict().ok()) {
                if let Ok(tree) = dict.get(b"Dests") {
                    if let Some(tree) = self.resolve(tree).and_then(|o| o.as_dict().ok()) {
                        if let Some(value) = self.name_tree_lookup(tree, name, 0) {
                            return self.destination_page(value, name);
                        }
                    }
                }
            }
        }
        Err(ImportError::InvalidDestination(name.to_vec()))
    }

    fn name_tree_lookup<'a>(
        &'a self,
        tree: &'a Dictionary,
        name: &[u8],
        depth: usize,
    ) -> Option<&'a Object> {
        if depth > 64 {
            return None;
        }
        if let Ok(names) = tree.get(b"Names").and_then(Object::as_array) {
            for pair in names.chunks_exact(2) {
                if pair[0].as_str().ok() == Some(name) {
                    return Some(&pair[1]);
                }
            }
        }
        if let Ok(kids) = tree.get(b"Kids").and_then(Object::as_array) {
            for kid in kids {
                let kid = self.resolve(kid)?.as_dict().ok()?;
                if let Ok(limits) = kid.get(b"Limits").and_then(Object::as_array) {
                    if limits.len() == 2 {
                        let lo = limits[0].as_str().unwrap_or_default();
                        let hi = limits[1].as_str().unwrap_or_default();
                        if name < lo || name > hi {
                            continue;
                        }
                    }
                }
                if let Some(found) = self.name_tree_lookup(kid, name, depth + 1) {
                    return Some(found);
                }
            }
        }
        None
    }

    fn destination_page(&self, value: &Object, name: &[u8]) -> Result<ObjectId, ImportError> {
        let value = self.resolve(value).unwrap_or(value);
        if let Ok(dict) = value.as_dict() {
            if let Ok(dest) = dict.get(b"D") {
                return self.destination_page(dest, name);
            }
            if let Ok(dest) = dict.get(b"Dest") {
                return self.destination_page(dest, name);
            }
        }
        if let Ok(array) = value.as_array() {
            if let Some(first) = array.first() {
                if let Ok(id) = first.as_reference() {
                    return Ok(id);
                }
            }
        }
        Err(ImportError::DestinationNotPage(name.to_vec()))
    }

    /// Decode one Contents stream through its full `/Filter` chain.  This
    /// extends lopdf's Flate/LZW/ASCII85 coverage with ASCIIHexDecode and
    /// RunLengthDecode and honours a per-filter `/DecodeParms` array.  An
    /// absent filter means the bytes are already content; a present but
    /// undecodable filter is an error, never permission to copy encoded
    /// bytes into an unfiltered Form stream.
    pub(crate) fn decode_stream(&self, stream: &Stream) -> Result<Vec<u8>, ImportError> {
        let Some(filter) = stream.dict.get(b"Filter").ok() else {
            return Ok(stream.content.clone());
        };
        let filter = self.resolve(filter).unwrap_or(filter);
        if matches!(filter, Object::Null) {
            return Ok(stream.content.clone());
        }
        let names: Vec<Vec<u8>> = match filter {
            Object::Name(name) => vec![name.clone()],
            Object::Array(items) => {
                let mut names = Vec::with_capacity(items.len());
                for item in items {
                    let item = self.resolve(item).unwrap_or(item);
                    let name = item.as_name().map_err(|_| {
                        ImportError::Type(
                            "PDF inclusion: invalid content stream filter".to_string(),
                        )
                    })?;
                    names.push(name.to_vec());
                }
                names
            }
            _ => {
                return Err(ImportError::Type(
                    "PDF inclusion: invalid content stream filter".to_string(),
                ));
            }
        };
        let params = stream
            .dict
            .get(b"DecodeParms")
            .ok()
            .map(|value| self.resolve(value).unwrap_or(value));
        let mut input = stream.content.as_slice();
        let mut output = Vec::new();
        for (index, name) in names.iter().enumerate() {
            let filter_params = decode_params(params, index, names.len(), self);
            output = decode_filter(name, filter_params, input)?;
            input = &output;
        }
        Ok(output)
    }

    pub fn resolve<'a>(&'a self, obj: &'a Object) -> Option<&'a Object> {
        let mut obj = obj;
        for _ in 0..64 {
            match obj {
                Object::Reference(id) => obj = self.doc.get_object(*id).ok()?,
                _ => return Some(obj),
            }
        }
        None
    }
}

/// `struct stat` fields compared by `find_add_document` when a released
/// document is considered for reuse (`pdftoepdf.cc:186-226`).  The source
/// checks device, inode, modification time and size, not file contents.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SourceFileStat {
    dev: u64,
    ino: u64,
    mtime: i64,
    size: u64,
}

impl SourceFileStat {
    /// Synthetic stat for a session-created overlay target.  A stable
    /// attempt-local inode plus the current logical length/mtime makes a
    /// released-document reuse decision observe later writes instead of
    /// pretending the durable file already changed.
    pub(crate) fn from_overlay(size: u64, mtime: i64, ino: u64) -> SourceFileStat {
        SourceFileStat {
            dev: 0,
            ino,
            mtime,
            size,
        }
    }
}

pub(crate) fn source_file_stat(path: &Path) -> Option<SourceFileStat> {
    use std::os::unix::fs::MetadataExt;
    let meta = std::fs::metadata(path).ok()?;
    Some(SourceFileStat {
        dev: meta.dev(),
        ino: meta.ino(),
        mtime: meta.mtime(),
        size: meta.len(),
    })
}

/// One open `PdfDocument` record (`pdftoepdf.cc:145-163`).  `occurrences`
/// and the released/stat fields are runtime-only; the parsed document and
/// `InObj` map are shared by every inclusion of the same resolved filename.
#[derive(Clone)]
pub struct SourceEntry {
    pub source: SourceDocument,
    /// Source `occurences`: each `find_add_document` increments and each
    /// written Form XObject decrements.  The map is released when it becomes
    /// negative after a write (`epdf_delete`).
    pub occurrences: i32,
    /// Resolved name used by `stat_file` when the released document is
    /// considered for reuse.  `None` only for synthetic entries.
    pub path: Option<PathBuf>,
    /// Stat captured by `epdf_delete` when this entry became the source
    /// global `releasedDocument`.
    pub released_stat: Option<SourceFileStat>,
    /// This entry is the single `releasedDocument`: its `InObj` map has been
    /// freed and may be reused only if the file stat is unchanged.
    pub released: bool,
}

impl SourceEntry {
    pub fn open(source: SourceDocument, path: Option<PathBuf>, occurrences: i32) -> SourceEntry {
        SourceEntry {
            source,
            occurrences,
            path,
            released_stat: None,
            released: false,
        }
    }

    /// `find_add_document` clears the source global `releasedDocument` before
    /// reuse; the record itself is open again and has no release stat.
    fn mark_open(&mut self) {
        self.released = false;
        self.released_stat = None;
    }
}

/// Runtime counterpart of the source `pdfDocuments` list plus the single
/// `releasedDocument` pointer.  Entries are keyed by the exact resolved
/// filename bytes used by `img_name`.
#[derive(Default)]
#[derive(Clone)]
pub struct SourceCache {
    entries: HashMap<Vec<u8>, SourceEntry>,
    released: Option<Vec<u8>>,
}

impl SourceCache {
    /// Test-only count of cached/open imported documents.
    #[cfg(test)]
    pub(crate) fn open_count(&self) -> usize {
        self.entries.len()
    }

    /// Test-only destructive mutation used to prove branch isolation.
    #[cfg(test)]
    pub(crate) fn clear_for_test(&mut self) {
        self.entries.clear();
        self.released = None;
    }

    /// True only before any included PDF was opened.  The initial checkpoint
    /// profile excludes imports entirely; their lopdf documents and object
    /// identity maps are not serializable.
    pub(crate) fn is_empty(&self) -> bool {
        self.entries.is_empty() && self.released.is_none()
    }

    /// True if any open imported PDF still has queued indirect objects that
    /// have not yet been flushed into the destination `ObjectStore`.
    pub(crate) fn has_pending_queue(&self) -> bool {
        self.entries
            .values()
            .any(|entry| !entry.source.queue.is_empty())
    }

    /// `find_add_document` (`pdftoepdf.cc:186-226`).  Reuse an open document
    /// without touching its copied-object map; reuse a released document only
    /// when the file has not changed, then the caller starts with an empty
    /// map because `free_in_obj_list` already ran.
    pub fn find_add(
        &mut self,
        name: Vec<u8>,
        path: Option<PathBuf>,
        bytes: &[u8],
    ) -> Result<&mut SourceEntry, ImportError> {
        self.find_add_with_stat(name, path, bytes, None)
    }

    /// Session-aware `find_add`: `stat` is the current attempt view's stat of
    /// the source PDF, or `None` for a path with no identity.
    pub(crate) fn find_add_with_stat(
        &mut self,
        name: Vec<u8>,
        path: Option<PathBuf>,
        bytes: &[u8],
        stat: Option<SourceFileStat>,
    ) -> Result<&mut SourceEntry, ImportError> {
        let released_here = self.released.as_deref() == Some(name.as_slice());
        if released_here {
            // The source clears `releasedDocument` before stat'ing the file.
            self.released = None;
            let unchanged = self
                .entries
                .get(&name)
                .and_then(|entry| {
                    let current =
                        stat.or_else(|| entry.path.as_deref().and_then(source_file_stat))?;
                    Some(entry.released_stat == Some(current))
                })
                .unwrap_or(false);
            if !unchanged {
                // `delete_document`: the old record and its freed map are
                // gone; the next read opens a fresh PDFDoc.
                self.entries.remove(&name);
            }
        }
        match self.entries.entry(name) {
            std::collections::hash_map::Entry::Occupied(mut occupied) => {
                let entry = occupied.get_mut();
                entry.occurrences = entry.occurrences.saturating_add(1);
                entry.mark_open();
                Ok(occupied.into_mut())
            }
            std::collections::hash_map::Entry::Vacant(vacant) => {
                let source = SourceDocument::open(bytes)?;
                Ok(vacant.insert(SourceEntry::open(source, path, 0)))
            }
        }
    }

    /// `undumpimagemeta` reopens each dumped PDF image through
    /// `read_pdf_info`, so every stored row is one `find_add_document`
    /// occurrence.  The document parsed by `ImageStore::from_table` is kept
    /// only for the first row of a filename.
    pub fn find_add_opened(
        &mut self,
        name: Vec<u8>,
        path: Option<PathBuf>,
        source: SourceDocument,
    ) -> &mut SourceEntry {
        match self.entries.entry(name) {
            std::collections::hash_map::Entry::Occupied(mut occupied) => {
                let entry = occupied.get_mut();
                entry.occurrences = entry.occurrences.saturating_add(1);
                entry.mark_open();
                occupied.into_mut()
            }
            std::collections::hash_map::Entry::Vacant(vacant) => {
                vacant.insert(SourceEntry::open(source, path, 0))
            }
        }
    }

    pub fn from_loaded(loaded: Vec<(Vec<u8>, Option<PathBuf>, SourceDocument)>) -> SourceCache {
        let mut cache = SourceCache::default();
        for (name, path, source) in loaded {
            cache.find_add_opened(name, path, source);
        }
        cache
    }

    /// Remove an entry for writing.  The caller decrements `occurrences`
    /// exactly where `write_epdf` does and hands it back to [`finish_write`].
    pub fn entry(&self, name: &[u8]) -> Option<&SourceEntry> {
        self.entries.get(name)
    }

    pub fn take(&mut self, name: &[u8]) -> Option<SourceEntry> {
        if self.released.as_deref() == Some(name) {
            self.released = None;
        }
        let mut entry = self.entries.remove(name);
        if let Some(entry) = entry.as_mut() {
            entry.mark_open();
        }
        entry
    }

    /// `delete_image`/`epdf_delete` after `write_epdf`.  In INI mode the
    /// source `deleteimage` returns before `epdf_delete`, so maps survive the
    /// whole run; otherwise a non-negative occurrence count keeps the map for
    /// later inclusions, while the first write past zero frees it and keeps
    /// the parsed document as the reusable released record.
    pub fn finish_write(&mut self, name: Vec<u8>, entry: SourceEntry, ini: bool) {
        let stat = entry.path.as_deref().and_then(source_file_stat);
        self.finish_write_with_stat(name, entry, ini, stat)
    }

    /// Session-aware `finish_write`: the attempt view supplies `stat`.
    pub(crate) fn finish_write_with_stat(
        &mut self,
        name: Vec<u8>,
        mut entry: SourceEntry,
        ini: bool,
        stat: Option<SourceFileStat>,
    ) {
        if ini {
            entry.mark_open();
            self.entries.insert(name, entry);
            return;
        }
        if entry.occurrences < 0 && !entry.released {
            // Only one releasedDocument is retained; releasing another one
            // deletes the previous record first.
            if let Some(previous) = self.released.take() {
                self.entries.remove(&previous);
            }
            if let Some(stat) = stat {
                entry.source.reset_copied_objects();
                entry.released = true;
                entry.released_stat = Some(stat);
                self.released = Some(name.clone());
            } else {
                // `stat_file` failed: the source deletes the document rather
                // than retaining an unusable released record.
                return;
            }
        } else {
            entry.mark_open();
        }
        self.entries.insert(name, entry);
    }
}

fn is_page_dict(dict: &Dictionary) -> bool {
    matches!(dict.get(b"Type"), Ok(Object::Name(name)) if name == b"Page")
}

/// Poppler `PDFRectangle::clipTo`: clamp each coordinate to the enclosing
/// rectangle independently.  A crossing box can therefore collapse/descend;
/// the caller's later normalization matches `read_pdf_info`.
fn clip_box(mut bbox: [f64; 4], outer: [f64; 4]) -> [f64; 4] {
    if bbox[0] < outer[0] {
        bbox[0] = outer[0];
    } else if bbox[0] > outer[2] {
        bbox[0] = outer[2];
    }
    if bbox[2] < outer[0] {
        bbox[2] = outer[0];
    } else if bbox[2] > outer[2] {
        bbox[2] = outer[2];
    }
    if bbox[1] < outer[1] {
        bbox[1] = outer[1];
    } else if bbox[1] > outer[3] {
        bbox[1] = outer[3];
    }
    if bbox[3] < outer[1] {
        bbox[3] = outer[1];
    } else if bbox[3] > outer[3] {
        bbox[3] = outer[3];
    }
    bbox
}

fn object_number(obj: &Object) -> Option<f64> {
    match obj {
        Object::Integer(v) => Some(*v as f64),
        Object::Real(v) => Some(*v),
        _ => None,
    }
}

fn parse_pdf_version(version: &str) -> f64 {
    version.parse::<f64>().unwrap_or_else(|_| {
        let mut parts = version.split('.');
        let major = parts
            .next()
            .and_then(|p| p.parse::<f64>().ok())
            .unwrap_or(1.0);
        let minor = parts
            .next()
            .and_then(|p| p.parse::<f64>().ok())
            .unwrap_or(0.0);
        major + minor * 0.1
    })
}

/// Source `float epdf_width/epdf_height/epdf_orig_x/epdf_orig_y`
/// (`writeimg.c:34-38`).  `read_pdf_info` assigns the Poppler `double`
/// box values/differences to those C `float` globals (`pdftoepdf.cc:768-781`);
/// `bp2int` then receives the promoted `double` (`writeimg.c:25,320-325`).
/// Keep the f64 box-selection/clipping arithmetic intact and narrow only at
/// these four assignments.
fn epdf_float(value: f64) -> f64 {
    value as f32 as f64
}

/// Source `bp2int(p) = round(p*(onehundredbp/100.0))`; `round` is half away
/// from zero.
pub fn bp2int(value: f64) -> i32 {
    (value * 65_781.76).round() as i32
}

/// `stripzeros` for a complete number string.  The source scans a whole
/// dictionary/array line, but `/BBox` and `/Matrix` contain only numbers and
/// punctuation, where per-number trimming is equivalent.
pub fn strip_zeros(text: String) -> String {
    let mut out = String::with_capacity(text.len());
    let mut start = 0usize;
    let bytes = text.as_bytes();
    while start < bytes.len() {
        if bytes[start].is_ascii_digit()
            || (bytes[start] == b'-'
                && start + 1 < bytes.len()
                && bytes[start + 1].is_ascii_digit())
        {
            let mut end = start;
            if bytes[end] == b'-' {
                end += 1;
            }
            while end < bytes.len() && bytes[end].is_ascii_digit() {
                end += 1;
            }
            if end < bytes.len() && bytes[end] == b'.' {
                end += 1;
                while end < bytes.len() && bytes[end].is_ascii_digit() {
                    end += 1;
                }
            }
            let number = &text[start..end];
            let trimmed = if number.contains('.') {
                number.trim_end_matches('0').trim_end_matches('.')
            } else {
                number
            };
            let trimmed = if trimmed == "-0" { "0" } else { trimmed };
            out.push_str(trimmed);
            start = end;
        } else {
            out.push(bytes[start] as char);
            start += 1;
        }
    }
    out
}

/// `convertStringToPDFString` (`utils.c:431`) for PTEX filename metadata.
pub fn pdf_string(bytes: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(bytes.len());
    for &b in bytes {
        if !(0x21..=0x7e).contains(&b) {
            out.extend_from_slice(format!("\\{b:03o}").as_bytes());
        } else if b == b'(' || b == b')' {
            out.push(b'\\');
            out.push(b);
        } else if b == b'\\' {
            out.extend_from_slice(b"\\\\");
        } else {
            out.push(b);
        }
    }
    out
}

/// `copyName` (`pdftoepdf.cc:349-360`).
pub fn copy_name(name: &[u8], out: &mut Vec<u8>) {
    out.push(b'/');
    for &b in name {
        if b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b'-' | b'+') {
            out.push(b);
        } else {
            out.extend_from_slice(format!("#{b:02X}").as_bytes());
        }
    }
}

/// `copyObject` string branch: literal when there is no embedded NUL, with
/// parentheses/backslash escapes and octal control bytes; otherwise hex.
pub fn copy_string(bytes: &[u8], out: &mut Vec<u8>) {
    if !bytes.contains(&0) {
        out.push(b'(');
        for &b in bytes {
            match b {
                b'(' | b')' | b'\\' => {
                    out.push(b'\\');
                    out.push(b);
                }
                0x00..=0x1f | 0x80..=0xff => {
                    out.extend_from_slice(format!("\\{b:03o}").as_bytes());
                }
                _ => out.push(b),
            }
        }
        out.push(b')');
    } else {
        out.push(b'<');
        for &b in bytes {
            out.extend_from_slice(format!("{b:02x}").as_bytes());
        }
        out.push(b'>');
    }
}

/// `convertNumToPDF` (`pdftoepdf.cc:551-598`): fixed 6 fractional digits,
/// trailing zeroes removed, near-zero prints `0`.  This is only used for
/// copied real numbers, never for TeX coordinates.
pub fn copy_real(value: f64, out: &mut Vec<u8>) {
    const EPSILON: f64 = 0.5e-6;
    if value.abs() < EPSILON {
        out.push(b'0');
        return;
    }
    let negative = value < 0.0;
    let mut value = value.abs() + EPSILON;
    let integer = value.floor();
    value -= integer;
    let fraction = (value * 1_000_000.0).floor() as u64;
    if negative {
        out.push(b'-');
    }
    out.extend_from_slice(format!("{integer:.0}").as_bytes());
    if fraction != 0 {
        let mut digits = format!("{fraction:06}");
        while digits.ends_with('0') {
            digits.pop();
        }
        out.push(b'.');
        out.extend_from_slice(digits.as_bytes());
    }
}

/// `copyObject` (`pdftoepdf.cc:600-676`) for every non-reference object.
/// References go through `addOther`, which allocates a destination object.
pub fn copy_object(
    doc: &Document,
    objects: &mut ObjectStore,
    map: &mut HashMap<ObjectId, PdfObjId>,
    queue: &mut Vec<(PdfObjId, ObjectId)>,
    obj: &Object,
) -> Result<Vec<u8>, ImportError> {
    let mut out = Vec::new();
    copy_object_into(doc, objects, map, queue, obj, &mut out)?;
    Ok(out)
}

fn copy_object_into(
    doc: &Document,
    objects: &mut ObjectStore,
    map: &mut HashMap<ObjectId, PdfObjId>,
    queue: &mut Vec<(PdfObjId, ObjectId)>,
    obj: &Object,
    out: &mut Vec<u8>,
) -> Result<(), ImportError> {
    match obj {
        Object::Null => out.extend_from_slice(b"null"),
        Object::Boolean(value) => {
            out.extend_from_slice(if *value { b"true" } else { b"false" });
        }
        Object::Integer(value) => out.extend_from_slice(value.to_string().as_bytes()),
        Object::Real(value) => copy_real(*value, out),
        Object::Name(name) => copy_name(name, out),
        Object::String(bytes, _) => copy_string(bytes, out),
        Object::Array(array) => {
            out.push(b'[');
            for item in array {
                if !matches!(item, Object::Name(_)) {
                    out.push(b' ');
                }
                copy_object_into(doc, objects, map, queue, item, out)?;
            }
            out.push(b']');
        }
        Object::Dictionary(dict) => {
            out.extend_from_slice(b"<<\n");
            for (key, value) in dict.iter() {
                copy_name(key, out);
                out.push(b' ');
                copy_object_into(doc, objects, map, queue, value, out)?;
                out.push(b'\n');
            }
            out.extend_from_slice(b">>");
        }
        Object::Stream(stream) => {
            out.extend_from_slice(b"<<\n");
            for (key, value) in stream.dict.iter() {
                copy_name(key, out);
                out.push(b' ');
                copy_object_into(doc, objects, map, queue, value, out)?;
                out.push(b'\n');
            }
            out.extend_from_slice(b">>\nstream\n");
            out.extend_from_slice(&stream.content);
            out.extend_from_slice(b"\nendstream");
        }
        Object::Reference((num, generation)) => {
            if *num == 0 {
                return Err(ImportError::Type(
                    "PDF inclusion: reference to invalid object (is the included pdf broken?)"
                        .to_string(),
                ));
            }
            let id = copy_reference(objects, map, queue, (*num, *generation));
            out.extend_from_slice(format!("{} 0 R", id.number()).as_bytes());
        }
    }
    Ok(())
}

/// `addOther`: allocate on first encounter, reuse the destination number for
/// every later reference to the same source object.
pub fn copy_reference(
    objects: &mut ObjectStore,
    map: &mut HashMap<ObjectId, PdfObjId>,
    queue: &mut Vec<(PdfObjId, ObjectId)>,
    source: ObjectId,
) -> PdfObjId {
    if let Some(id) = map.get(&source) {
        return *id;
    }
    let id = objects.reserve(PdfObjectKind::Other);
    map.insert(source, id);
    queue.push((id, source));
    id
}

/// Source `writeRefs`: write every queued destination once, appending newly
/// discovered references to the same list while iterating.
pub fn write_references(
    source: &mut SourceDocument,
    objects: &mut ObjectStore,
) -> Result<(), ImportError> {
    let mut index = 0usize;
    while index < source.queue.len() {
        let (id, src) = source.queue[index];
        index += 1;
        if source.written.contains(&id) {
            continue;
        }
        let source_obj = source
            .doc
            .get_object(src)
            .map_err(|_| ImportError::ReadingFailed)?
            .clone();
        let mut body = Vec::new();
        // `writeRefs` uses `copyObject` for streams too; its stream branch
        // includes the `<<...>> stream ... endstream` wrapper.
        copy_object_into(
            &source.doc,
            objects,
            &mut source.map,
            &mut source.queue,
            &source_obj,
            &mut body,
        )?;
        objects.put_level(
            id,
            body,
            if matches!(source_obj, Object::Stream(_)) {
                0
            } else {
                2
            },
        );
        source.written.insert(id);
    }
    source.queue.clear();
    Ok(())
}

/// Selected page contents in the shape `write_epdf` distinguishes.
pub enum PageContents {
    /// A single stream: copy its dictionary filters and raw bytes unchanged.
    Single(Stream),
    /// An array or missing contents: decoded streams are concatenated and
    /// re-compressed under the live `\pdfcompresslevel`.
    Decoded(Vec<u8>),
}

pub fn page_contents(
    source: &SourceDocument,
    page_id: ObjectId,
) -> Result<PageContents, ImportError> {
    let page = source
        .doc
        .get_dictionary(page_id)
        .map_err(|_| ImportError::ReadingFailed)?;
    let contents = match page.get(b"Contents") {
        Ok(value) => value,
        Err(_) => return Ok(PageContents::Decoded(Vec::new())),
    };
    let resolved = source.resolve(contents).unwrap_or(contents);
    match resolved {
        Object::Stream(stream) => {
            let external = stream
                .dict
                .get(b"F")
                .ok()
                .and_then(|value| resolve_in(&source.doc, value))
                .is_some_and(|value| !matches!(value, Object::Null));
            if external {
                return Err(ImportError::Type(
                    "PDF inclusion: Unsupported external stream".to_string(),
                ));
            }
            Ok(PageContents::Single(stream.clone()))
        }
        Object::Array(array) => {
            let mut out = Vec::new();
            for (index, item) in array.iter().enumerate() {
                let item = source.resolve(item).unwrap_or(item);
                let stream = item.as_stream().map_err(|_| {
                    ImportError::Type("PDF inclusion: invalid content stream type".to_string())
                })?;
                let decoded = source.decode_stream(stream)?;
                out.extend_from_slice(&decoded);
                if index + 1 < array.len() {
                    out.push(b'\n');
                }
            }
            Ok(PageContents::Decoded(out))
        }
        // The contents are optional; the source includes an empty stream.
        _ => Ok(PageContents::Decoded(Vec::new())),
    }
}

fn decode_params<'a>(
    params: Option<&'a Object>,
    index: usize,
    count: usize,
    source: &'a SourceDocument,
) -> Option<&'a Dictionary> {
    let params = params?;
    match params {
        Object::Array(items) if count > 1 => {
            let item = items.get(index)?;
            source.resolve(item)?.as_dict().ok()
        }
        Object::Array(items) => {
            let item = items.first()?;
            source.resolve(item)?.as_dict().ok()
        }
        Object::Dictionary(dict) => Some(dict),
        _ => None,
    }
}

/// One lossless content-stream filter.  Flate/LZW/ASCII85 keep the reviewed
/// lopdf decoder; ASCIIHex and RunLength implement the pinned xpdf stream
/// semantics (whitespace, optional `>` terminator, odd-nibble padding and the
/// 0x80 RunLength EOD).
fn decode_filter(
    name: &[u8],
    params: Option<&Dictionary>,
    input: &[u8],
) -> Result<Vec<u8>, ImportError> {
    let mut temp = Stream::new(Dictionary::new(), input.to_vec());
    match name {
        b"ASCIIHexDecode" | b"AHx" => decode_ascii_hex(input),
        b"RunLengthDecode" | b"RL" => Ok(decode_run_length(input)),
        b"FlateDecode" | b"Fl" | b"LZWDecode" | b"LZW" | b"ASCII85Decode" | b"A85" => {
            let filter_name = match name {
                b"Fl" => b"FlateDecode".as_slice(),
                b"LZW" => b"LZWDecode".as_slice(),
                b"A85" => b"ASCII85Decode".as_slice(),
                other => other,
            };
            temp.dict.set("Filter", Object::Name(filter_name.to_vec()));
            if let Some(params) = params {
                temp.dict
                    .set("DecodeParms", Object::Dictionary(params.clone()));
            }
            temp.decompressed_content().map_err(|_| {
                ImportError::Type(format!(
                    "PDF inclusion: cannot decode content stream filter <{}>",
                    String::from_utf8_lossy(name)
                ))
            })
        }
        other => Err(ImportError::Type(format!(
            "PDF inclusion: unsupported content stream filter <{}>",
            String::from_utf8_lossy(other)
        ))),
    }
}

fn hex_value(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        _ => None,
    }
}

fn decode_ascii_hex(input: &[u8]) -> Result<Vec<u8>, ImportError> {
    let mut out = Vec::with_capacity(input.len() / 2);
    let mut high: Option<u8> = None;
    for &byte in input {
        if byte.is_ascii_whitespace() {
            continue;
        }
        if byte == b'>' {
            break;
        }
        let value = hex_value(byte).ok_or_else(|| {
            ImportError::Type(format!(
                "PDF inclusion: invalid ASCIIHex content stream byte <{byte:02x}>"
            ))
        })?;
        match high.take() {
            Some(high) => out.push((high << 4) | value),
            None => high = Some(value),
        }
    }
    if let Some(high) = high {
        // The PDF spec pads a final odd nibble with zero.
        out.push(high << 4);
    }
    Ok(out)
}

fn decode_run_length(input: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut index = 0usize;
    while index < input.len() {
        let length = input[index];
        index += 1;
        if length == 0x80 {
            break;
        }
        if length < 0x80 {
            let count = length as usize + 1;
            let end = (index + count).min(input.len());
            out.extend_from_slice(&input[index..end]);
            index = end;
        } else {
            let count = 0x101 - length as usize;
            let Some(&byte) = input.get(index) else {
                break;
            };
            index += 1;
            out.extend(std::iter::repeat_n(byte, count));
        }
    }
    out
}

pub fn page_dictionary<'a>(
    source: &'a SourceDocument,
    page_id: ObjectId,
) -> Result<&'a Dictionary, ImportError> {
    source
        .doc
        .get_dictionary(page_id)
        .map_err(|_| ImportError::ReadingFailed)
}

/// Inherited `/Resources`, or `None` (the source warns and omits the key).
pub fn page_resources<'a>(source: &'a SourceDocument, page_id: ObjectId) -> Option<&'a Dictionary> {
    let mut dict = source.doc.get_dictionary(page_id).ok()?;
    for _ in 0..64 {
        if let Ok(value) = dict.get(b"Resources") {
            if let Some(resolved) = source.resolve(value) {
                return resolved.as_dict().ok();
            }
        }
        let parent = dict.get(b"Parent").ok()?.as_reference().ok()?;
        dict = source.doc.get_dictionary(parent).ok()?;
    }
    None
}

/// `/Group` value is resolved like `pageDict->lookup("Group")`; the caller
/// copies the direct dictionary into the separate page-group object.
pub fn page_group<'a>(source: &'a SourceDocument, page_id: ObjectId) -> Option<&'a Dictionary> {
    let page = source.doc.get_dictionary(page_id).ok()?;
    let value = page.get(b"Group").ok()?;
    source.resolve(value)?.as_dict().ok()
}

pub fn page_key_object<'a>(
    source: &'a SourceDocument,
    page_id: ObjectId,
    key: &[u8],
) -> Option<&'a Object> {
    source.doc.get_dictionary(page_id).ok()?.get(key).ok()
}

fn source_type_name(obj: &Object) -> &'static str {
    match obj {
        Object::Null => "null",
        Object::Boolean(_) => "boolean",
        Object::Integer(_) | Object::Real(_) => "number",
        Object::Name(_) => "name",
        Object::String(_, _) => "string",
        Object::Array(_) => "array",
        Object::Dictionary(_) => "dict",
        Object::Stream(_) => "stream",
        Object::Reference(_) => "ref",
    }
}

struct ReplacementInfo {
    face: std::sync::Arc<crate::pdf::font::FontFace>,
    encoding: crate::pdf::sourcefont::SourceEncoding,
    source_stem_v: i32,
    /// Source `/CharSet` names (`epdf_mark_glyphs`) when the source font is
    /// already subsetted; `None` selects `embed_whole_font` (`all_glyphs`).
    source_charset: Option<Vec<Vec<u8>>>,
    descriptor_ref: ObjectId,
    font_dict: Dictionary,
}

/// `copyFont` eligibility (`pdftoepdf.cc:439-489`): default
/// `fixedinclusioncopyfont=0`, an indirect Type1 dictionary whose descriptor
/// has a Type1 (`FontFile`) or Type1C (`FontFile3 /Subtype /Type1C`) program,
/// and a `lookup_fontmap(BaseFont)` hit whose program file exists.
fn replacement_info(
    source: &SourceDocument,
    font_id: ObjectId,
    faces: &mut crate::pdf::font::FontCache,
    host: &mut crate::host::Host,
) -> Result<Option<ReplacementInfo>, ImportError> {
    let font_dict = match source.doc.get_object(font_id) {
        Ok(Object::Dictionary(dict)) => dict,
        _ => return Ok(None),
    };
    let subtype = font_dict
        .get(b"Subtype")
        .ok()
        .and_then(|value| resolve_in(&source.doc, value))
        .and_then(|value| value.as_name().ok());
    if subtype != Some(b"Type1".as_slice()) {
        return Ok(None);
    }
    let Some(base_font) = font_dict
        .get(b"BaseFont")
        .ok()
        .and_then(|value| resolve_in(&source.doc, value))
        .and_then(|value| value.as_name().ok())
    else {
        return Ok(None);
    };
    let Some(descriptor_ref) = font_dict.get(b"FontDescriptor").ok().and_then(|value| {
        if let Object::Reference(id) = value {
            Some(*id)
        } else {
            None
        }
    }) else {
        return Ok(None);
    };
    let descriptor = match source.doc.get_object(descriptor_ref) {
        Ok(Object::Dictionary(dict)) => dict,
        _ => return Ok(None),
    };
    let has_font_file = descriptor
        .get(b"FontFile")
        .ok()
        .and_then(|value| resolve_in(&source.doc, value))
        .is_some_and(|value| matches!(value, Object::Stream(_)));
    let has_type1c = descriptor
        .get(b"FontFile3")
        .ok()
        .and_then(|value| resolve_in(&source.doc, value))
        .and_then(|value| value.as_stream().ok())
        .is_some_and(|stream| {
            stream
                .dict
                .get(b"Subtype")
                .ok()
                .and_then(|value| resolve_in(&source.doc, value))
                .and_then(|value| value.as_name().ok())
                == Some(b"Type1C".as_slice())
        });
    if !has_font_file && !has_type1c {
        return Ok(None);
    }
    let base_font = String::from_utf8_lossy(base_font).into_owned();
    let Some(face) = faces
        .replacement_face_io(host, &base_font)
        .map_err(|error| ImportError::Type(error.0))?
    else {
        return Ok(None);
    };
    let source_stem_v = descriptor
        .get(b"StemV")
        .ok()
        .and_then(|value| resolve_in(&source.doc, value))
        .and_then(object_number)
        .unwrap_or(0.0)
        .round() as i32;
    let encoding = crate::pdf::sourcefont::source_font_encoding(source, font_dict, descriptor);
    let source_charset = descriptor
        .get(b"CharSet")
        .ok()
        .and_then(|value| resolve_in(&source.doc, value))
        .and_then(|value| match value {
            Object::String(bytes, _) => Some(parse_char_set(bytes)),
            _ => None,
        });
    Ok(Some(ReplacementInfo {
        face,
        encoding,
        source_stem_v,
        source_charset,
        descriptor_ref,
        font_dict: font_dict.clone(),
    }))
}

/// `epdf_mark_glyphs` name splitting: generic spaces and `/` delimit glyph
/// names (`/a/b/c`, `/a /b` and newlines all work).
fn parse_char_set(bytes: &[u8]) -> Vec<Vec<u8>> {
    bytes
        .split(|&byte| byte == b'/' || matches!(byte, b' ' | b'\t' | b'\n' | b'\r' | 0x0c))
        .filter(|name| !name.is_empty())
        .map(|name| name.to_vec())
        .collect()
}

fn write_replacement_font(
    source: &mut SourceDocument,
    objects: &mut ObjectStore,
    font_id: ObjectId,
    info: ReplacementInfo,
    faces: &mut crate::pdf::font::FontCache,
) -> Result<PdfObjId, ImportError> {
    let face = info.face;
    let descriptor_key = face.descriptor_key.clone();
    faces.register_imported(
        objects,
        &face,
        info.source_stem_v,
        info.source_charset.clone(),
    );
    let shared = faces
        .shared_font_objects(&descriptor_key)
        .expect("registered above");
    let name_id = shared.name.expect("imported descriptor has a name");
    let descriptor_id = shared.descriptor;
    // `addFontDesc`: references to the source descriptor resolve to this
    // replacement descriptor instead of copying the original.  An earlier
    // generic copy wins, as in the source InObj list.
    source
        .map
        .entry(info.descriptor_ref)
        .or_insert(descriptor_id);

    let encoding_id = objects.add_level(
        PdfObjectKind::Other,
        crate::pdf::sourcefont::encoding_differences(&info.encoding),
        1,
    );

    let mut body = b"<<\n".to_vec();
    for (key, value) in info.font_dict.iter() {
        if key.starts_with(b"FontDescriptor")
            || key.starts_with(b"BaseFont")
            || key.starts_with(b"Encoding")
        {
            continue;
        }
        copy_name(key, &mut body);
        body.push(b' ');
        let text = copy_object(
            &source.doc,
            objects,
            &mut source.map,
            &mut source.queue,
            value,
        )?;
        body.extend_from_slice(&text);
        body.push(b'\n');
    }
    body.extend_from_slice(
        format!(
            "/FontDescriptor {} 0 R\n/BaseFont {} 0 R\n/Encoding {} 0 R\n>>",
            descriptor_id.number(),
            name_id.number(),
            encoding_id.number()
        )
        .as_bytes(),
    );
    let id = objects.reserve(PdfObjectKind::Other);
    source.map.insert(font_id, id);
    objects.put_level(id, body, 2);
    Ok(id)
}

/// `copyFontResources` followed by `copyOtherResources` (`pdftoepdf.cc`).
/// With `copy_fonts` false, eligible embedded Type1/Type1C fonts are
/// replaced through `pdftex.map`; every other font is copied verbatim.
pub fn write_page_resources(
    source: &mut SourceDocument,
    objects: &mut ObjectStore,
    resources: &Dictionary,
    faces: &mut crate::pdf::font::FontCache,
    host: &mut crate::host::Host,
    copy_fonts: bool,
    warnings: &mut Vec<Vec<u8>>,
) -> Result<Vec<u8>, ImportError> {
    let mut out = b"/Resources <<\n".to_vec();
    for (key, value) in resources.iter() {
        if key == b"Font" {
            let resolved = resolve_in(&source.doc, value).unwrap_or(value);
            let dict = resolved
                .as_dict()
                .map_err(|_| {
                    ImportError::Type(
                        "PDF inclusion: invalid font resources dict type <non-dict>".to_string(),
                    )
                })?
                .clone();
            out.extend_from_slice(b"/Font << ");
            for (name, font) in dict.iter() {
                match font {
                    Object::Reference(font_id) => {
                        copy_name(name, &mut out);
                        out.push(b' ');
                        let id = if let Some(id) = source.map.get(font_id) {
                            *id
                        } else {
                            let replacement = if copy_fonts {
                                None
                            } else {
                                replacement_info(source, *font_id, faces, host)?
                            };
                            match replacement {
                                Some(info) => {
                                    write_replacement_font(source, objects, *font_id, info, faces)?
                                }
                                None => {
                                    let id = copy_reference(
                                        objects,
                                        &mut source.map,
                                        &mut source.queue,
                                        *font_id,
                                    );
                                    id
                                }
                            }
                        };
                        out.extend_from_slice(format!("{} 0 R ", id.number()).as_bytes());
                    }
                    Object::Dictionary(_) => {
                        copy_name(name, &mut out);
                        out.push(b' ');
                        let text = copy_object(
                            &source.doc,
                            objects,
                            &mut source.map,
                            &mut source.queue,
                            font,
                        )?;
                        out.extend_from_slice(&text);
                        out.push(b' ');
                    }
                    other => {
                        return Err(ImportError::Type(format!(
                            "PDF inclusion: invalid font in reference type <{}>",
                            source_type_name(other)
                        )));
                    }
                }
            }
            out.extend_from_slice(b">>\n");
        } else if key == b"ProcSet" {
            let resolved = resolve_in(&source.doc, value).unwrap_or(value);
            let array = resolved.as_array().map_err(|_| {
                ImportError::Type(
                    "PDF inclusion: invalid ProcSet array type <non-array>".to_string(),
                )
            })?;
            out.extend_from_slice(b"/ProcSet [ ");
            for entry in array {
                let name = entry.as_name().map_err(|_| {
                    ImportError::Type(
                        "PDF inclusion: invalid ProcSet entry type <non-name>".to_string(),
                    )
                })?;
                copy_name(name, &mut out);
                out.push(b' ');
            }
            out.extend_from_slice(b"]\n");
        } else {
            let resolved = resolve_in(&source.doc, value).unwrap_or(value);
            if key == b"Subtype" && !matches!(resolved, Object::Name(_)) {
                warnings.push(
                    format!(
                        "PDF inclusion: Subtype in Resources dict is not a name (key '{}', type <{}>); ignored.",
                        String::from_utf8_lossy(key),
                        source_type_name(resolved)
                    )
                    .into_bytes(),
                );
                continue;
            }
            if !matches!(resolved, Object::Dictionary(_)) {
                warnings.push(
                    format!(
                        "PDF inclusion: invalid other resource which is no dict (key '{}', type <{}>); ignored.",
                        String::from_utf8_lossy(key),
                        source_type_name(resolved)
                    )
                    .into_bytes(),
                );
                continue;
            }
            copy_name(key, &mut out);
            out.push(b' ');
            let text = copy_object(
                &source.doc,
                objects,
                &mut source.map,
                &mut source.queue,
                resolved,
            )?;
            out.extend_from_slice(&text);
            out.push(b'\n');
        }
    }
    out.extend_from_slice(b">>\n");
    Ok(out)
}

pub fn resolve_in<'a>(doc: &'a Document, obj: &'a Object) -> Option<&'a Object> {
    let mut obj = obj;
    for _ in 0..64 {
        match obj {
            Object::Reference(id) => obj = doc.get_object(*id).ok()?,
            _ => return Some(obj),
        }
    }
    None
}

/// `copyObject` for a resolved group dictionary (source writes it as a
/// separate indirect object).
pub fn copy_direct_dictionary(
    doc: &Document,
    objects: &mut ObjectStore,
    map: &mut HashMap<ObjectId, PdfObjId>,
    queue: &mut Vec<(PdfObjId, ObjectId)>,
    dict: &Dictionary,
) -> Result<Vec<u8>, ImportError> {
    copy_object(doc, objects, map, queue, &Object::Dictionary(dict.clone()))
}

#[cfg(test)]
mod real_format_tests {
    use super::copy_real;

    #[test]
    fn copy_real_matches_pinned_convert_num_to_pdf() {
        // Values cross the source `epsilon = 0.5e-6` boundary, negative sign,
        // near-zero, integer carry and trailing-zero trimming.  The end-to-end
        // parser/formatter proof is the pinned pdfTeX oracle fixture
        // `m311-pdf-real-precision`.
        for (value, expected) in [
            (0.0196075, "0.019608"),
            (0.019607499, "0.019607"),
            (-0.0196075, "-0.019608"),
            (0.0000004, "0"),
            (0.0000005, "0.000001"),
            (1.9999996, "2"),
            (1.9999994, "1.999999"),
            (0.123456789, "0.123457"),
            (0.5, "0.5"),
            (-0.0, "0"),
            (1.0000004, "1"),
            (1.0000006, "1.000001"),
            (0.1200004, "0.12"),
            (42.0, "42"),
        ] {
            let mut out = Vec::new();
            copy_real(value, &mut out);
            assert_eq!(String::from_utf8(out).unwrap(), expected, "{value:?}");
        }
    }
}

#[cfg(test)]
mod lifecycle_tests {
    use super::*;

    const PDF_TEXT: &[u8] = include_bytes!("../../tests/pdf/assets/pdf-text.pdf");
    const PDF_FONTSOURCE: &[u8] = include_bytes!("../../tests/pdf/assets/pdf-fontsource.pdf");
    const PDF_INFODICT: &[u8] = include_bytes!("../../tests/pdf/assets/pdf-infodict.pdf");

    #[test]
    fn source_document_selects_the_xref_object_stream_revision() {
        let source = SourceDocument::open(PDF_INFODICT).expect("open fixture");
        let info_ref = source
            .doc
            .trailer
            .get(b"Info")
            .expect("trailer Info")
            .as_reference()
            .expect("indirect Info");
        assert_eq!(info_ref, (5, 0));
        let info = source.doc.get_dictionary(info_ref).expect("Info dict");
        assert_eq!(
            info.get(b"CreationDate").unwrap().as_str().unwrap(),
            b"D:20010101000000Z"
        );
        // The first revision's object stream 6 stores CreationDate in
        // ModDate; the later xref section selects the replacement in object
        // stream 8, whose ModDate is a distinct indirect string.
        let mod_date = info.get(b"ModDate").expect("ModDate");
        assert_eq!(mod_date.as_reference().unwrap(), (10, 0));
        assert_eq!(
            source.resolve(mod_date).unwrap().as_str().unwrap(),
            b"D:20020202000000Z"
        );
        assert_eq!(
            info.get(b"Subject").unwrap().as_str().unwrap(),
            b"caf\xe9 direct"
        );
        assert_eq!(
            info.get(b"Keywords").unwrap().as_str().unwrap(),
            b"\x00\xff\x00\x7f@"
        );
    }

    fn temp_path(tag: &str) -> PathBuf {
        std::env::temp_dir().join(format!("lrs-source-cache-{}-{tag}.pdf", std::process::id()))
    }

    fn seed_map(entry: &mut SourceEntry) {
        entry.source.map.insert((1, 0), PdfObjId(90));
        entry.source.queue.push((PdfObjId(90), (1, 0)));
        entry.source.written.insert(PdfObjId(90));
    }

    fn assert_map_empty(entry: &SourceEntry) {
        assert!(entry.source.map.is_empty());
        assert!(entry.source.queue.is_empty());
        assert!(entry.source.written.is_empty());
    }

    #[test]
    fn released_source_keeps_the_latest_xref_selected_info_dict() {
        let path = temp_path("infodict");
        std::fs::write(&path, PDF_INFODICT).unwrap();
        let name = b"./infodict.pdf".to_vec();
        let mut cache = SourceCache::default();
        {
            let entry = cache
                .find_add(name.clone(), Some(path.clone()), PDF_INFODICT)
                .unwrap();
            seed_map(entry);
        }
        let mut entry = cache.take(&name).unwrap();
        entry.occurrences = -1;
        cache.finish_write(name.clone(), entry, false);
        let entry = cache
            .find_add(name.clone(), Some(path.clone()), PDF_INFODICT)
            .unwrap();
        assert!(!entry.released);
        assert_map_empty(entry);
        let info_ref = entry
            .source
            .doc
            .trailer
            .get(b"Info")
            .unwrap()
            .as_reference()
            .unwrap();
        let info = entry.source.doc.get_dictionary(info_ref).unwrap();
        assert_eq!(
            entry
                .source
                .resolve(info.get(b"ModDate").unwrap())
                .unwrap()
                .as_str()
                .unwrap(),
            b"D:20020202000000Z"
        );
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn source_cache_keeps_map_for_open_writes_and_releases_on_last_one() {
        let path = temp_path("open");
        std::fs::write(&path, PDF_TEXT).unwrap();
        let name = b"./open.pdf".to_vec();
        let mut cache = SourceCache::default();
        {
            let first = cache
                .find_add(name.clone(), Some(path.clone()), PDF_TEXT)
                .unwrap();
            assert_eq!(first.occurrences, 0);
            seed_map(first);
        }
        let second = cache
            .find_add(name.clone(), Some(path.clone()), PDF_TEXT)
            .unwrap();
        assert_eq!(second.occurrences, 1);

        // First Form write of a two-inclusion cycle leaves occ = 0.
        let mut entry = cache.take(&name).unwrap();
        entry.occurrences -= 1;
        cache.finish_write(name.clone(), entry, false);
        let entry = cache.entry(&name).unwrap();
        assert_eq!(entry.occurrences, 0);
        assert!(!entry.released);
        assert!(!entry.source.map.is_empty(), "map released too early");

        // Second write reaches -1 and frees the copied-object identity map.
        let mut entry = cache.take(&name).unwrap();
        entry.occurrences -= 1;
        cache.finish_write(name.clone(), entry, false);
        let entry = cache.entry(&name).unwrap();
        assert!(entry.released);
        assert_eq!(entry.occurrences, -1);
        assert_map_empty(entry);
        assert!(entry.source.doc.version.contains("1.5"));

        // The retained parsed document is reused when the stat is unchanged;
        // reuse clears `releasedDocument` and the map is already empty.
        let entry = cache
            .find_add(name.clone(), Some(path.clone()), PDF_TEXT)
            .unwrap();
        assert_eq!(entry.occurrences, 0);
        assert!(!entry.released);
        assert_map_empty(entry);
        assert!(entry.source.doc.version.contains("1.5"));
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn source_cache_ini_never_releases_and_stat_change_reopens() {
        let path = temp_path("ini");
        std::fs::write(&path, PDF_TEXT).unwrap();
        let name = b"./ini.pdf".to_vec();
        let mut cache = SourceCache::default();
        {
            let entry = cache
                .find_add(name.clone(), Some(path.clone()), PDF_TEXT)
                .unwrap();
            seed_map(entry);
        }
        let mut entry = cache.take(&name).unwrap();
        entry.occurrences -= 1;
        cache.finish_write(name.clone(), entry, true);
        assert!(
            !cache.entry(&name).unwrap().source.map.is_empty(),
            "INI mode released the map"
        );

        // Ordinary run: release, then change the file before the next read.
        let mut entry = cache.take(&name).unwrap();
        entry.occurrences = -1;
        cache.finish_write(name.clone(), entry, false);
        std::fs::write(&path, PDF_FONTSOURCE).unwrap();
        let entry = cache
            .find_add(name.clone(), Some(path.clone()), PDF_FONTSOURCE)
            .unwrap();
        assert_eq!(entry.occurrences, 0);
        assert!(!entry.released);
        assert_map_empty(entry);
        assert!(
            entry.source.doc.version.contains("1.4"),
            "changed source file was not reopened: {}",
            entry.source.doc.version
        );
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn lopdf_slice_parser_preserves_names_comments_streams_and_all_object_types() {
        // Build a synthetic PDF exercising non-stream dictionaries, `#XX` escaped names,
        // `%` comments (\n, \r\n, \r), missing `/Length` stream recovery at non-zero offset,
        // negative `/Length` rejection, and every direct object kind.
        let mut pdf = Vec::new();
        pdf.extend_from_slice(b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n");
        let mut offsets = Vec::new();

        // 1 0 obj: Catalog
        offsets.push(pdf.len());
        pdf.extend_from_slice(b"1 0 obj\n% comment lf\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n");
        // 2 0 obj: Pages
        offsets.push(pdf.len());
        pdf.extend_from_slice(b"2 0 obj\r\n% comment crlf\r\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\r\nendobj\r\n");
        // 3 0 obj: Page with all direct object value kinds & escaped name
        offsets.push(pdf.len());
        pdf.extend_from_slice(
            b"3 0 obj\r% comment cr\r<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100.5 200] \
              /Esc#20Name /Val#231 /NullVal null /BoolT true /BoolF false \
              /Nums [-5 +7 .25 -.5 10.] /Hex <4142> /Lit (hi \\(ok\\)) \
              /Contents 4 0 R /BadStream 5 0 R >>\nendobj\n",
        );
        // 4 0 obj: Stream with indirect `/Length 6 0 R` at non-zero offset
        offsets.push(pdf.len());
        pdf.extend_from_slice(b"4 0 obj\n<< /Length 6 0 R >>\nstream\nBT ET\nendstream\nendobj\n");
        // 5 0 obj: Stream with negative /Length (must fail object load cleanly, not parse as dict)
        offsets.push(pdf.len());
        pdf.extend_from_slice(b"5 0 obj\n<< /Length -4 >>\nstream\nabcd\nendstream\nendobj\n");
        // 6 0 obj: Indirect length for stream 4
        offsets.push(pdf.len());
        pdf.extend_from_slice(b"6 0 obj\n5\nendobj\n");
        // 7 0 obj: Stream missing `/Length` (records exact `start_position` offset)
        offsets.push(pdf.len());
        pdf.extend_from_slice(b"7 0 obj\n<< /Custom 1 >>\nstream\n");
        let stream7_start = pdf.len();
        pdf.extend_from_slice(b"XYZ\nendstream\nendobj\n");

        let xref_off = pdf.len();
        pdf.extend_from_slice(format!("xref\n0 {}\n", offsets.len() + 1).as_bytes());
        pdf.extend_from_slice(b"0000000000 65535 f \n");
        for off in &offsets {
            pdf.extend_from_slice(format!("{off:010} 00000 n \n").as_bytes());
        }
        pdf.extend_from_slice(
            format!(
                "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref_off}\n%%EOF\n",
                offsets.len() + 1
            )
            .as_bytes(),
        );

        let src = SourceDocument::open(&pdf).expect("valid synthetic PDF");
        let (info, warnings) = src.page_info(None, 1, BOX_SPEC_MEDIA, 1, 7).unwrap();
        assert!(warnings.is_empty());
        assert_eq!(info.bbox, [0.0, 0.0, 100.5, 200.0]);

        let page = src.doc.get_dictionary((3, 0)).unwrap();
        assert_eq!(page.get(b"Esc Name").unwrap().as_name().unwrap(), b"Val#1");
        assert!(matches!(page.get(b"NullVal").unwrap(), Object::Null));
        assert_eq!(page.get(b"BoolT").unwrap().as_bool().unwrap(), true);
        assert_eq!(page.get(b"BoolF").unwrap().as_bool().unwrap(), false);
        assert_eq!(page.get(b"Hex").unwrap().as_str().unwrap(), b"AB");
        assert_eq!(page.get(b"Lit").unwrap().as_str().unwrap(), b"hi (ok)");
        let nums = page.get(b"Nums").unwrap().as_array().unwrap();
        assert_eq!(nums[0].as_i64().unwrap(), -5);
        assert_eq!(nums[1].as_i64().unwrap(), 7);
        assert_eq!(nums[2].as_float().unwrap(), 0.25);
        assert_eq!(nums[3].as_float().unwrap(), -0.5);
        assert_eq!(nums[4].as_float().unwrap(), 10.0);

        let stream4 = src.doc.get_object((4, 0)).unwrap().as_stream().unwrap();
        assert_eq!(stream4.content.as_slice(), b"BT ET");
        // Negative /Length stream fails object load instead of falling back to Dictionary.
        assert!(src.doc.get_object((5, 0)).is_err());
        // Missing /Length stream preserves exact file-relative `start_position`.
        let stream7 = src.doc.get_object((7, 0)).unwrap().as_stream().unwrap();
        assert_eq!(stream7.start_position, Some(stream7_start));
    }
}
