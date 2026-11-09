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
//! shared by every inclusion of the same file, exactly like `InObj`.

use std::collections::{HashMap, HashSet};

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

pub struct SourceDocument {
    pub doc: Document,
    /// `InObj` destination identity map shared by all inclusions.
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
        let media = self
            .inherited_box(dict, b"MediaBox")
            .ok_or_else(|| ImportError::Type("PDF inclusion: invalid page box".to_string()))?;
        let crop = self.inherited_box(dict, b"CropBox").unwrap_or(media);
        let bleed = self.inherited_box(dict, b"BleedBox").unwrap_or(crop);
        let trim = self.inherited_box(dict, b"TrimBox").unwrap_or(crop);
        let art = self.inherited_box(dict, b"ArtBox").unwrap_or(crop);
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
                orig_x: bp2int(x1),
                orig_y: bp2int(y1),
                width: bp2int(x2 - x1),
                height: bp2int(y2 - y1),
                has_group,
                user_unit,
            },
            warnings,
        ))
    }

    fn inherited_box(&self, page: &Dictionary, key: &[u8]) -> Option<[f64; 4]> {
        self.inherited(page, key).and_then(|obj| {
            let obj = self.resolve(obj)?;
            let array = obj.as_array().ok()?;
            if array.len() < 4 {
                return None;
            }
            let mut values = [0.0; 4];
            for (slot, obj) in values.iter_mut().zip(array.iter()) {
                let obj = self.resolve(obj)?;
                *slot = object_number(obj)?;
            }
            Some(values)
        })
    }

    fn inherited_int(&self, page: &Dictionary, key: &[u8]) -> Option<i32> {
        self.inherited(page, key)
            .and_then(|obj| self.resolve(obj))
            .and_then(|obj| object_number(obj).map(|n| n as i32))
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

fn object_number(obj: &Object) -> Option<f64> {
    match obj {
        Object::Integer(v) => Some(*v as f64),
        Object::Real(v) => Some(*v as f64),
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
        Object::Real(value) => copy_real(*value as f64, out),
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
        objects.put(id, body);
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
                let decoded = stream
                    .decompressed_content()
                    .unwrap_or_else(|_| stream.content.clone());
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

/// `copyFontResources` followed by `copyOtherResources` (`pdftoepdf.cc`).
/// Copied font programs are the source program bytes; the map-driven
/// replacement path is documented as a profile boundary.
pub fn write_page_resources(
    doc: &Document,
    objects: &mut ObjectStore,
    map: &mut HashMap<ObjectId, PdfObjId>,
    queue: &mut Vec<(PdfObjId, ObjectId)>,
    resources: &Dictionary,
    warnings: &mut Vec<Vec<u8>>,
) -> Result<Vec<u8>, ImportError> {
    let mut out = b"/Resources <<\n".to_vec();
    for (key, value) in resources.iter() {
        if key == b"Font" {
            let resolved = resolve_in(doc, value).unwrap_or(value);
            let dict = resolved.as_dict().map_err(|_| {
                ImportError::Type(
                    "PDF inclusion: invalid font resources dict type <non-dict>".to_string(),
                )
            })?;
            out.extend_from_slice(b"/Font << ");
            for (name, font) in dict.iter() {
                match font {
                    Object::Reference(_) => {
                        copy_name(name, &mut out);
                        out.push(b' ');
                        let text = copy_object(doc, objects, map, queue, font)?;
                        out.extend_from_slice(&text);
                        out.push(b' ');
                    }
                    Object::Dictionary(_) => {
                        copy_name(name, &mut out);
                        out.push(b' ');
                        let text = copy_object(doc, objects, map, queue, font)?;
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
            let resolved = resolve_in(doc, value).unwrap_or(value);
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
            let resolved = resolve_in(doc, value).unwrap_or(value);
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
            let text = copy_object(doc, objects, map, queue, resolved)?;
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
