//! Type 1 font resolution for the PDF backend (`pdftex.map`, encodings and
//! PFB programs).
//!
//! This is runtime-only state: the persistent format keeps `FontInfo` records
//! and VM font IDs, and the face cache is rebuilt after a format load
//! (design §4.2).  Map selection is by the exact TFM name; there is no
//! fallback face, T1/OT1 table or AFM-advance placement.  TFM `FontInfo`
//! widths remain authoritative.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::rc::Rc;

use crate::host::Host;
use crate::ids::FontId;
use crate::pdf::object::{ObjectStore, PdfObjectKind};
use crate::pdf::type1subset::make_subset_tag;

/// One `pdftex.map` entry selected for a TFM name.
#[derive(Clone, Debug)]
pub struct MapEntry {
    pub tfm_name: String,
    pub ps_name: String,
    /// `<fontfile` token, e.g. `cmr10.pfb`.
    pub font_file: String,
    /// `.enc` file from a `ReEncodeFont` map line, if any.
    pub encoding_file: Option<String>,
    /// Source map embedding flags (`mapfile.c:526-546`): `<` includes and
    /// subsets, `<<`/`<[` includes the whole program.
    pub included: bool,
    pub subsetted: bool,
}

/// Source identity of a font program: the exact `<fontfile` token
/// (`fm->ff_name`).  Pinned `mapfile.c`'s `ff_tree` and `writefont.c`'s
/// `comp_fd_entry` compare this string, not the PostScript name or the
/// resolved kpathsea path.  Two map aliases that spell the same file
/// differently are distinct source programs; two map entries that repeat
/// the same token share it.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct FontProgramKey {
    pub font_file: String,
}

/// Source `fd_tree` key (`comp_fd_entry`): font file plus slant/extend.
/// Transformed map entries are rejected before a [`MapEntry`] is built, so
/// accepted entries always have zero slant/extend; keeping the fields in the
/// key prevents a future accepted transformation from silently merging with
/// an untransformed face.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct FontDescriptorKey {
    pub program: FontProgramKey,
    pub slant: i32,
    pub extend: i32,
}

impl MapEntry {
    pub fn program_key(&self) -> FontProgramKey {
        FontProgramKey {
            font_file: self.font_file.clone(),
        }
    }

    pub fn descriptor_key(&self) -> FontDescriptorKey {
        FontDescriptorKey {
            program: self.program_key(),
            slant: 0,
            extend: 0,
        }
    }
}

/// Parsed map lines, first occurrence per TFM name.
#[derive(Clone, Debug, Default)]
pub struct FontMap {
    entries: HashMap<String, MapEntry>,
    /// First map entry per source PostScript link, in file order, restricted
    /// to embedded Type 1 programs.  This is the source `ps_tree` used by
    /// `lookup_fontmap` for PDF font replacement.  The key includes
    /// slant/extend exactly like `comp_fm_entry_ps`; accepted entries always
    /// use `(ps_name, 0, 0)` because transformed entries are rejected.
    ps_entries: HashMap<(String, i32, i32), MapEntry>,
    invalid: HashMap<String, String>,
}

impl FontMap {
    pub fn get(&self, tfm: &str) -> Option<&MapEntry> {
        self.entries.get(tfm)
    }

    pub fn error_for(&self, tfm: &str) -> Option<&str> {
        self.invalid.get(tfm).map(String::as_str)
    }

    /// `lookup_fontmap(ps_name)` selects a Type 1 map entry by PostScript
    /// name, independent of the TFM key.  Map lines with transformations or
    /// non-Type1 formats are absent from this table, as in the source
    /// `ps_tree`.
    pub fn replacement_entry(&self, ps_name: &str) -> Option<&MapEntry> {
        self.ps_entries.get(&(ps_name.to_string(), 0, 0))
    }
}

/// Why a font face could not be resolved.  These are visible fatal errors;
/// no substitute face or encoding is ever invented.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FontError(pub String);

impl FontError {
    fn new(message: impl Into<String>) -> FontError {
        FontError(message.into())
    }
}

/// A loaded Type 1 face and its actual 256-slot encoding.
#[derive(Clone, Debug)]
pub struct FontFace {
    pub tfm_name: String,
    pub ps_name: String,
    /// Source map program identity and descriptor identity for the runtime
    /// `ff_tree`/`fd_tree` caches.
    pub program_key: FontProgramKey,
    pub descriptor_key: FontDescriptorKey,
    /// Clear + encrypted Type 1 program (PFB markers removed).
    pub program: Vec<u8>,
    pub len1: u32,
    pub len2: u32,
    pub len3: u32,
    /// Effective glyph name per code; `None` is `.notdef`.
    pub encoding: [Option<Vec<u8>>; 256],
    /// The program's own encoding, used to rewrite the embedded
    /// `/Encoding` when subsetting; independent of a map `.enc`.
    pub builtin_encoding: [Option<Vec<u8>>; 256],
    pub builtin_is_standard: bool,
    /// `.enc` name from the map line, used for the CMap name.
    pub enc_file: Option<String>,
    /// Source `<` vs `<<` policy.
    pub included: bool,
    pub subsetted: bool,
    pub bbox: [i32; 4],
    pub italic_angle: i32,
    /// Type 1 descriptor keys read like `writefont.c`'s `t1_scan_keys`.
    /// `None` means the key is absent and `fix_fontmetrics` supplies the
    /// source FontBBox fallback.
    pub ascent: Option<i32>,
    pub cap_height: Option<i32>,
    pub descent: Option<i32>,
    /// `/StdVW` from the encrypted Private dictionary, if present.
    pub stem_v: Option<i32>,
    pub x_height: Option<i32>,
}

/// Runtime face cache.  Not serialized; rebuilt from persistent fonts.
#[derive(Default)]
pub struct FontCache {
    map: Option<FontMap>,
    faces: HashMap<FontId, Rc<FontFace>>,
    /// Embedded-PDF replacement faces keyed by source BaseFont without a
    /// subset tag.  Shared across every inclusion and page selection.
    replacement_faces: HashMap<String, Option<Rc<FontFace>>>,
    /// Source `fd_tree`: descriptor state keyed by font file plus
    /// slant/extend, shared across embedded-PDF replacement and native Type 1
    /// fonts.  Never keyed by the PostScript name alone: distinct files may
    /// legitimately carry the same FontName.
    descriptors: HashMap<FontDescriptorKey, DescriptorState>,
    /// Subset tags already used in this document (`make_subset_tag`'s
    /// process-global collision table).
    used_tags: HashSet<String>,
    warnings: Vec<String>,
}

/// Object numbers shared for one source descriptor.  `name` is present only
/// when an embedded-PDF replacement allocated the indirect `/BaseFont` name
/// object; the native writer writes that name directly in its font
/// dictionary.
#[derive(Clone, Copy, Debug)]
pub struct SharedFontObjects {
    pub font_file: crate::pdf::PdfObjId,
    pub descriptor: crate::pdf::PdfObjId,
    pub name: Option<crate::pdf::PdfObjId>,
}

/// How a shared `/FontDescriptor` was first registered.  The source
/// `fd_tree` is keyed only by font file plus slant/extend; the first font
/// dictionary that creates the descriptor fixes its metric fallbacks
/// (`preset_fontmetrics` for native TFM fonts, source `/StemV` for imported
/// PDF replacement fonts).
#[derive(Clone)]
pub enum DescriptorStyle {
    Tfm(crate::fonts::FontInfo),
    Imported { source_stem_v: i32 },
}

pub struct DescriptorState {
    pub face: Rc<FontFace>,
    pub style: DescriptorStyle,
    pub objects: SharedFontObjects,
    /// Source `gl_tree`: top-level used encoding names (before seac closure).
    pub glyphs: BTreeSet<Vec<u8>>,
    /// Source `fd->all_glyphs`: imported font without a source `/CharSet`.
    pub all_glyphs: bool,
    pub tag: Option<String>,
    pub charset: BTreeSet<Vec<u8>>,
}

impl FontCache {
    /// Resolve and cache the face for one VM font record.
    pub fn face(
        &mut self,
        id: FontId,
        info: &crate::fonts::FontInfo,
    ) -> Result<Rc<FontFace>, FontError> {
        if let Some(face) = self.faces.get(&id) {
            return Ok(face.clone());
        }
        if self.map.is_none() {
            self.map = Some(load_default_map()?);
        }
        let map = self.map.as_ref().expect("loaded");
        let entry = map.get(&info.name).ok_or_else(|| {
            if let Some(error) = map.error_for(&info.name) {
                FontError::new(error.to_string())
            } else {
                FontError::new(format!("font {} is not in pdftex.map", display_name(info)))
            }
        })?;
        let face = load_face(entry)?;
        let face = Rc::new(face);
        self.faces.insert(id, face.clone());
        Ok(face)
    }

    pub fn shared_font_objects(&self, key: &FontDescriptorKey) -> Option<SharedFontObjects> {
        self.descriptors.get(key).map(|state| state.objects)
    }

    /// Register a native TFM face and collect its used encoding names into
    /// the source `fd_tree` glyph set.  The first registration fixes the
    /// descriptor object numbers and metric fallbacks.  Full-embedding
    /// (`<<`) descriptors keep no used-glyph set because no subset is written.
    pub fn mark_native_used(
        &mut self,
        objects: &mut ObjectStore,
        face: &Rc<FontFace>,
        info: &crate::fonts::FontInfo,
        used: &BTreeSet<u8>,
    ) {
        let key = face.descriptor_key.clone();
        if !self.descriptors.contains_key(&key) {
            let objects = SharedFontObjects {
                font_file: objects.reserve(PdfObjectKind::Other),
                descriptor: objects.reserve(PdfObjectKind::Other),
                name: None,
            };
            self.descriptors.insert(
                key.clone(),
                DescriptorState {
                    face: face.clone(),
                    style: DescriptorStyle::Tfm(info.clone()),
                    objects,
                    glyphs: BTreeSet::new(),
                    all_glyphs: false,
                    tag: None,
                    charset: BTreeSet::new(),
                },
            );
        }
        if !face.subsetted {
            return;
        }
        let state = self.descriptors.get_mut(&key).expect("registered above");
        for code in used {
            match &face.encoding[*code as usize] {
                Some(name) => {
                    state.glyphs.insert(name.clone());
                }
                // `t1_subset_ascii_part` takes non-reencoded codes through
                // the program's builtin names; an absent slot is `.notdef`.
                None if face.enc_file.is_none() => {
                    state.glyphs.insert(b".notdef".to_vec());
                }
                None => {}
            }
        }
    }

    /// Register an embedded-PDF replacement face (`epdf_create_fontdescriptor`
    /// + `epdf_mark_glyphs`/`embed_whole_font`).  A source `/CharSet` marks
    /// those glyph names; without one the whole program is marked
    /// (`all_glyphs`).  The descriptor, program and indirect BaseFont name
    /// objects are reserved in the source allocation order used by the
    /// previous importer: program, name, descriptor.
    pub fn register_imported(
        &mut self,
        objects: &mut ObjectStore,
        face: &Rc<FontFace>,
        source_stem_v: i32,
        source_charset: Option<Vec<Vec<u8>>>,
    ) {
        let key = face.descriptor_key.clone();
        let state = if let Some(state) = self.descriptors.get_mut(&key) {
            state
        } else {
            let font_file = objects.reserve(PdfObjectKind::Other);
            let name = objects.reserve(PdfObjectKind::Other);
            let descriptor = objects.reserve(PdfObjectKind::Other);
            self.descriptors.insert(
                key.clone(),
                DescriptorState {
                    face: face.clone(),
                    style: DescriptorStyle::Imported { source_stem_v },
                    objects: SharedFontObjects {
                        font_file,
                        descriptor,
                        name: Some(name),
                    },
                    glyphs: BTreeSet::new(),
                    all_glyphs: false,
                    tag: None,
                    charset: BTreeSet::new(),
                },
            );
            self.descriptors.get_mut(&key).expect("just inserted")
        };
        if state.objects.name.is_none() {
            state.objects.name = Some(objects.reserve(PdfObjectKind::Other));
        }
        if !face.subsetted {
            return;
        }
        match source_charset {
            Some(names) => state.glyphs.extend(names),
            None => state.all_glyphs = true,
        }
    }

    /// Source `writefontstuff` order: programs/descriptors in `fd_tree` key
    /// order (font file, slant, extend), then the font dictionaries in the
    /// caller.  Subset tags are computed here after every native/imported
    /// reference has contributed its used glyphs.
    pub fn write_shared_font_objects(
        &mut self,
        objects: &mut ObjectStore,
        compress_level: i32,
        omit_charset: bool,
    ) -> Result<(), String> {
        let mut keys: Vec<FontDescriptorKey> = self.descriptors.keys().cloned().collect();
        keys.sort_by(|a, b| {
            (a.program.font_file.as_str(), a.slant, a.extend).cmp(&(
                b.program.font_file.as_str(),
                b.slant,
                b.extend,
            ))
        });
        for key in keys {
            let (face, glyphs, all_glyphs, style, shared) = {
                let state = self.descriptors.get(&key).expect("collected above");
                (
                    state.face.clone(),
                    state.glyphs.clone(),
                    state.all_glyphs,
                    state.style.clone(),
                    state.objects,
                )
            };
            let mut tag = None;
            let mut charset = None;
            let mut program = face.program.clone();
            let (mut len1, mut len2, mut len3) = (face.len1, face.len2, face.len3);
            if face.subsetted {
                let subset_tag =
                    make_subset_tag(&glyphs, face.ps_name.as_bytes(), &mut self.used_tags);
                let output = super::type1subset::subset_program(
                    &face.program,
                    face.len1,
                    face.len2,
                    &face.builtin_encoding,
                    face.builtin_is_standard,
                    &glyphs,
                    all_glyphs,
                    &subset_tag,
                )?;
                self.warnings.extend(output.warnings);
                tag = Some(subset_tag);
                charset = Some(output.charset.clone());
                program = output.program;
                len1 = output.len1;
                len2 = output.len2;
                len3 = output.len3;
            }
            let (payload, filter) = crate::pdf::compress_bytes(&program, compress_level);
            objects.put(
                shared.font_file,
                crate::pdf::stream_body_with_header(
                    &payload,
                    filter,
                    format!("/Length1 {len1}\n/Length2 {len2}\n/Length3 {len3}\n").as_bytes(),
                ),
            );
            let state = self.descriptors.get_mut(&key).expect("collected above");
            state.tag = tag.clone();
            state.charset = charset.clone().unwrap_or_default();
            let name = tagged_name(&face.ps_name, tag.as_deref());
            if let Some(name_object) = shared.name {
                objects.put(name_object, format!("/{name}").into_bytes());
            }
            let charset_block = if face.subsetted && !omit_charset {
                charset.as_ref().map(|chars| {
                    let mut block = b"/CharSet (".to_vec();
                    for glyph in chars {
                        block.push(b'/');
                        block.extend_from_slice(glyph);
                    }
                    block.extend_from_slice(b")\n");
                    block
                })
            } else {
                None
            };
            let descriptor = descriptor_body(&face, &style, &name, charset_block, shared.font_file);
            objects.put(shared.descriptor, descriptor);
        }
        Ok(())
    }

    /// Glyph name used in `/BaseFont`, `/FontName` and the indirect name
    /// object: `TAG+Name` for a subsetted descriptor.
    pub fn font_name(&self, key: &FontDescriptorKey) -> Option<String> {
        self.descriptors
            .get(key)
            .map(|state| tagged_name(&state.face.ps_name, state.tag.as_deref()))
    }

    pub fn take_warnings(&mut self) -> Vec<String> {
        std::mem::take(&mut self.warnings)
    }

    /// `lookup_fontmap` for embedded-PDF Type 1 replacement: strip the
    /// optional six-uppercase-letter subset tag, then select a map entry by
    /// its PostScript name.  A map entry whose program file is unavailable
    /// is not eligible and the source font is copied instead.
    pub fn replacement_face(&mut self, base_font: &str) -> Result<Option<Rc<FontFace>>, FontError> {
        let name = strip_subset_tag(base_font);
        if let Some(cached) = self.replacement_faces.get(name) {
            return Ok(cached.clone());
        }
        if self.map.is_none() {
            self.map = Some(load_default_map()?);
        }
        let entry = self
            .map
            .as_ref()
            .and_then(|map| map.replacement_entry(name));
        let face = match entry {
            Some(entry) if Host::find_file(&entry.font_file, lrs_kpse::Format::Type1).is_some() => {
                Some(Rc::new(load_face(entry)?))
            }
            _ => None,
        };
        self.replacement_faces
            .insert(name.to_string(), face.clone());
        Ok(face)
    }
}

fn tagged_name(ps_name: &str, tag: Option<&str>) -> String {
    match tag {
        Some(tag) => format!("{tag}+{ps_name}"),
        None => ps_name.to_string(),
    }
}

/// `write_fontdescriptor` (`writefont.c:434`): descriptor metrics come from
/// the style that created the shared descriptor, then FontName, CharSet and
/// FontFile.  `CharSet` is printed between `/XHeight` and `/FontFile`.
fn descriptor_body(
    face: &FontFace,
    style: &DescriptorStyle,
    name: &str,
    charset: Option<Vec<u8>>,
    font_file: crate::pdf::PdfObjId,
) -> Vec<u8> {
    use crate::pdf::content::divide_scaled;
    let bbox = face.bbox;
    let italic = face.italic_angle;
    let mut body = format!(
        "<< /Type /FontDescriptor\n/FontName /{name}\n/Flags 4\n/FontBBox [{} {} {} {}]\n",
        bbox[0], bbox[1], bbox[2], bbox[3]
    )
    .into_bytes();
    match style {
        DescriptorStyle::Tfm(info) => {
            let size = info.size.max(1);
            let height = |c: u8| -> i32 {
                if info.char_exists(c) {
                    divide_scaled(info.char_height(c), size, 3).0
                } else {
                    0
                }
            };
            let depth = |c: u8| -> i32 {
                if info.char_exists(c) {
                    divide_scaled(info.char_depth(c), size, 3).0
                } else {
                    0
                }
            };
            let width = |c: u8| -> i32 {
                if info.char_exists(c) {
                    divide_scaled(info.char_width(c) / 3, size, 3).0
                } else {
                    0
                }
            };
            let ascent = height(b'h');
            let cap_height = height(b'H');
            let x_height = info
                .params
                .get(4)
                .map(|v| divide_scaled(*v, size, 3).0)
                .unwrap_or(0);
            let descent = -depth(b'y');
            let stem_v = width(b'.');
            body.extend_from_slice(
                format!(
                    "/Ascent {ascent}\n/CapHeight {cap_height}\n/Descent {descent}\n/ItalicAngle {italic}\n/StemV {stem_v}\n/XHeight {x_height}\n"
                )
                .as_bytes(),
            );
        }
        DescriptorStyle::Imported { source_stem_v } => {
            let ascent = face.ascent.unwrap_or(bbox[3]);
            let cap_height = face.cap_height.unwrap_or(bbox[3]);
            let descent = face.descent.unwrap_or(bbox[1]);
            let stem_v = face.stem_v.unwrap_or(*source_stem_v);
            body.extend_from_slice(
                format!(
                    "/Ascent {ascent}\n/CapHeight {cap_height}\n/Descent {descent}\n/ItalicAngle {italic}\n/StemV {stem_v}\n"
                )
                .as_bytes(),
            );
            if let Some(x_height) = face.x_height {
                body.extend_from_slice(format!("/XHeight {x_height}\n").as_bytes());
            }
        }
    }
    if let Some(charset) = charset {
        body.extend_from_slice(&charset);
    }
    body.extend_from_slice(format!("/FontFile {} 0 R\n>>", font_file.0).as_bytes());
    body
}

/// Source `lookup_fontmap` skips an `ABCDEF+` subset tag before matching.
pub fn strip_subset_tag(name: &str) -> &str {
    if name.len() > 7 {
        let bytes = name.as_bytes();
        if bytes[..6].iter().all(|b| b.is_ascii_uppercase()) && bytes[6] == b'+' {
            return &name[7..];
        }
    }
    name
}

fn display_name(info: &crate::fonts::FontInfo) -> String {
    format!("{}{}", info.area, info.name)
}

fn load_default_map() -> Result<FontMap, FontError> {
    let Some((path, _display)) = Host::find_file("pdftex.map", lrs_kpse::Format::Map) else {
        return Err(FontError::new("pdftex.map not found"));
    };
    let data = Host::read_file(&path)
        .ok_or_else(|| FontError::new(format!("cannot read {}", path.display())))?;
    parse_font_map(&data)
}

/// Parse the first map line for each exact TFM name.  Unsupported entries
/// are kept as deferred errors and only fail if that TFM is selected, so an
/// unrelated `SlantFont` line in the full map cannot break a document.
pub fn parse_font_map(data: &[u8]) -> Result<FontMap, FontError> {
    let mut map = FontMap::default();
    for raw in String::from_utf8_lossy(data).lines() {
        let line = raw.split('%').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        let first = line.split_whitespace().next().unwrap_or("");
        match parse_map_line(line) {
            Ok(Some(entry)) => {
                // `avl_do_entry` in pinned mapfile.c returns before the
                // ps_name link when the TFM name is already present, so a
                // duplicate TFM line contributes no `ps_tree` entry.  This
                // matters for replacement selection: the duplicate must not
                // introduce an alias that the source never indexes.
                if map.entries.contains_key(&entry.tfm_name) {
                    continue;
                }
                if is_type1_program(&entry.font_file) {
                    let key = (entry.ps_name.clone(), 0, 0);
                    map.ps_entries.entry(key).or_insert_with(|| entry.clone());
                }
                map.entries.insert(entry.tfm_name.clone(), entry);
            }
            Ok(None) => {}
            Err(e) => {
                map.invalid.entry(first.to_string()).or_insert(e.0);
            }
        }
    }
    Ok(map)
}

fn is_type1_program(file: &str) -> bool {
    let ext = file.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    ext == "pfb" || ext == "pfa"
}

/// One map line: `tfm psname [options] <enc? <fontfile`.
fn parse_map_line(line: &str) -> Result<Option<MapEntry>, FontError> {
    let tokens = tokenize_map_line(line)?;
    if tokens.len() < 2 {
        return Err(FontError::new(format!("invalid pdftex.map line: {line}")));
    }
    let tfm_name = tokens[0].clone();
    let ps_name = tokens[1].clone();
    let mut font_file = None;
    let mut encoding_file = None;
    let mut included = false;
    let mut subsetted = false;
    let mut pending_embed: Option<bool> = None;
    let mut reencode = false;
    let mut options: Vec<String> = Vec::new();
    for token in tokens.iter().skip(2) {
        if token == "ReEncodeFont" {
            reencode = true;
            continue;
        }
        if let Some(rest) = token.strip_prefix('<') {
            let (name, whole) = if let Some(name) = rest.strip_prefix('<') {
                (name, true)
            } else if let Some(name) = rest.strip_prefix('[') {
                (name, true)
            } else {
                (rest, false)
            };
            if name.is_empty() {
                pending_embed = Some(whole);
                continue;
            }
            store_map_file(
                name,
                whole,
                &mut font_file,
                &mut encoding_file,
                &mut included,
                &mut subsetted,
            )?;
            continue;
        }
        if let Some(whole) = pending_embed.take() {
            store_map_file(
                token,
                whole,
                &mut font_file,
                &mut encoding_file,
                &mut included,
                &mut subsetted,
            )?;
            continue;
        }
        match token.as_str() {
            "" => {}
            "SlantFont" | "ExtendFont" => {
                return Err(FontError::new(format!(
                    "transformed fonts are unsupported ({token}): {line}"
                )));
            }
            "NoEmbed" => {
                return Err(FontError::new(format!(
                    "non-embedded font is unsupported: {line}"
                )));
            }
            "Synthetic" | "Pid" | "Cid" | "UCS" | "Imported" | "NoSubset" => {
                return Err(FontError::new(format!(
                    "unsupported map option {token}: {line}"
                )));
            }
            other => options.push(other.to_string()),
        }
    }
    // Option words that name an encoding are harmless only with
    // ReEncodeFont; transformations and non-embedded fonts are explicit
    // first-slice boundaries.  Encoding identifiers are map-local names
    // (T1Encoding, TeXnANSIEncoding, ...), not faces.
    if !reencode {
        if let Some(other) = options.first() {
            return Err(FontError::new(format!(
                "unsupported map option {other}: {line}"
            )));
        }
    }
    let Some(font_file) = font_file else {
        return Err(FontError::new(format!(
            "map line has no embedded font file: {line}"
        )));
    };
    if reencode && encoding_file.is_none() {
        return Err(FontError::new(format!(
            "ReEncodeFont without an .enc file: {line}"
        )));
    }
    Ok(Some(MapEntry {
        tfm_name,
        ps_name,
        font_file,
        encoding_file,
        included,
        subsetted,
    }))
}

fn store_map_file(
    name: &str,
    whole: bool,
    font_file: &mut Option<String>,
    encoding_file: &mut Option<String>,
    included: &mut bool,
    subsetted: &mut bool,
) -> Result<(), FontError> {
    if name.to_ascii_lowercase().ends_with(".enc") {
        *encoding_file = Some(name.to_string());
        return Ok(());
    }
    if font_file.is_some() {
        return Err(FontError::new(format!(
            "multiple font files are unsupported in map line: {name}"
        )));
    }
    *font_file = Some(name.to_string());
    *included = true;
    *subsetted = !whole;
    Ok(())
}

fn tokenize_map_line(line: &str) -> Result<Vec<String>, FontError> {
    let mut tokens = Vec::new();
    let mut chars = line.chars().peekable();
    while let Some(&c) = chars.peek() {
        if c.is_whitespace() {
            chars.next();
        } else if c == '"' {
            chars.next();
            let mut token = String::new();
            while let Some(&c) = chars.peek() {
                chars.next();
                if c == '"' {
                    break;
                }
                token.push(c);
            }
            for word in token.split_whitespace() {
                tokens.push(word.to_string());
            }
        } else {
            let mut token = String::new();
            while let Some(&c) = chars.peek() {
                if c.is_whitespace() {
                    break;
                }
                token.push(c);
                chars.next();
            }
            tokens.push(token);
        }
    }
    Ok(tokens)
}

fn load_face(entry: &MapEntry) -> Result<FontFace, FontError> {
    let ext = entry
        .font_file
        .rsplit('.')
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    if ext != "pfb" && ext != "pfa" {
        return Err(FontError::new(format!(
            "font format .{ext} is unsupported (Type 1 only): {}",
            entry.font_file
        )));
    }
    let Some((path, _)) = Host::find_file(&entry.font_file, lrs_kpse::Format::Type1) else {
        return Err(FontError::new(format!(
            "Type 1 font file not found: {}",
            entry.font_file
        )));
    };
    let bytes = Host::read_file(&path)
        .ok_or_else(|| FontError::new(format!("cannot read {}", path.display())))?;
    let parts = PfbParts::parse(&bytes)?;

    let clear = &parts.program[..parts.len1 as usize];
    let font_type = parse_font_type(clear);
    if let Some(font_type) = font_type {
        if font_type != 1 {
            return Err(FontError::new(format!(
                "Type{} fonts are unsupported: {}",
                font_type, entry.font_file
            )));
        }
    }
    let ps_name = parse_font_name(clear).unwrap_or_else(|| entry.ps_name.clone());
    let (bbox, italic_angle) = parse_descriptor_keys(clear);
    let private = if parts.len2 > 0 {
        type1_decrypt_private(
            &parts.program[parts.len1 as usize..(parts.len1 + parts.len2) as usize],
        )
    } else {
        Vec::new()
    };
    let (ascent, cap_height, descent, stroke_width, x_height) = parse_metric_keys(clear, &private);
    let (builtin_encoding, builtin_is_standard) = parse_builtin_program_encoding(clear)?;
    let encoding = if let Some(enc) = &entry.encoding_file {
        let Some((enc_path, _)) = Host::find_file(enc, lrs_kpse::Format::Enc) else {
            return Err(FontError::new(format!("encoding file not found: {enc}")));
        };
        let enc_data = Host::read_file(&enc_path)
            .ok_or_else(|| FontError::new(format!("cannot read {}", enc_path.display())))?;
        parse_enc_file(&enc_data)?
    } else {
        builtin_encoding.clone()
    };
    Ok(FontFace {
        tfm_name: entry.tfm_name.clone(),
        ps_name,
        program_key: entry.program_key(),
        descriptor_key: entry.descriptor_key(),
        program: parts.program,
        len1: parts.len1,
        len2: parts.len2,
        len3: parts.len3,
        encoding,
        builtin_encoding,
        builtin_is_standard,
        enc_file: entry.encoding_file.clone(),
        included: entry.included,
        subsetted: entry.subsetted,
        bbox,
        italic_angle,
        ascent,
        cap_height,
        descent,
        stem_v: stroke_width,
        x_height,
    })
}

/// PFB segments: clear text then encrypted binary.  The trailing 512-zero
/// clear segment is optional and is not needed in a PDF FontFile.
struct PfbParts {
    program: Vec<u8>,
    len1: u32,
    len2: u32,
    len3: u32,
}

impl PfbParts {
    fn parse(bytes: &[u8]) -> Result<PfbParts, FontError> {
        let mut i = 0usize;
        let mut clear = Vec::new();
        let mut encrypted = Vec::new();
        let mut saw_binary = false;
        while i + 6 <= bytes.len() {
            if bytes[i] != 0x80 {
                // A PFA font is plain PostScript; keep it as one clear part.
                if i == 0 && bytes.first() != Some(&0x80) {
                    return Ok(PfbParts {
                        program: bytes.to_vec(),
                        len1: bytes.len() as u32,
                        len2: 0,
                        len3: 0,
                    });
                }
                return Err(FontError::new("invalid PFB segment marker"));
            }
            let kind = bytes[i + 1];
            let len = u32::from_le_bytes([bytes[i + 2], bytes[i + 3], bytes[i + 4], bytes[i + 5]])
                as usize;
            i += 6;
            if i + len > bytes.len() {
                return Err(FontError::new("truncated PFB segment"));
            }
            let chunk = &bytes[i..i + len];
            match kind {
                1 if !saw_binary && clear.is_empty() => clear.extend_from_slice(chunk),
                1 => {} // trailing 512-zero clear segment: not needed in PDF
                2 => {
                    saw_binary = true;
                    encrypted.extend_from_slice(chunk);
                }
                3 => {}
                _ => return Err(FontError::new("invalid PFB segment type")),
            }
            i += len;
        }
        if clear.is_empty() && encrypted.is_empty() {
            return Err(FontError::new("empty Type 1 program"));
        }
        let mut program = clear;
        let len1 = program.len() as u32;
        program.extend_from_slice(&encrypted);
        Ok(PfbParts {
            program,
            len1,
            len2: encrypted.len() as u32,
            len3: 0,
        })
    }
}

fn clear_lines(clear: &[u8]) -> impl Iterator<Item = &[u8]> {
    clear.split(|&b| b == b'\n' || b == b'\r')
}

fn parse_font_type(clear: &[u8]) -> Option<i32> {
    for line in clear_lines(clear) {
        let line = trim(line);
        if let Some(rest) = line.strip_prefix(b"/FontType") {
            return parse_int_prefix(rest);
        }
    }
    None
}

fn parse_font_name(clear: &[u8]) -> Option<String> {
    for line in clear_lines(clear) {
        let line = trim(line);
        if let Some(rest) = line.strip_prefix(b"/FontName") {
            let rest = trim(rest);
            let name = rest.strip_prefix(b"/").unwrap_or(rest);
            let end = name
                .iter()
                .position(|&b| b.is_ascii_whitespace())
                .unwrap_or(name.len());
            if end > 0 {
                return Some(String::from_utf8_lossy(&name[..end]).into_owned());
            }
        }
    }
    None
}

/// `/FontBBox` and `/ItalicAngle`; PDF descriptor values are in 1000-unit
/// font space, exactly as written in the Type 1 cleartext.
fn parse_descriptor_keys(clear: &[u8]) -> ([i32; 4], i32) {
    let mut bbox = [0, 0, 0, 0];
    let mut italic = 0;
    for line in clear_lines(clear) {
        let line = trim(line);
        if let Some(rest) = line.strip_prefix(b"/FontBBox") {
            let values = numbers(rest);
            if values.len() >= 4 {
                for i in 0..4 {
                    bbox[i] = values[i].round() as i32;
                }
            }
        } else if let Some(rest) = line.strip_prefix(b"/ItalicAngle") {
            if let Some(v) = numbers(rest).first() {
                italic = v.round() as i32;
            }
        }
    }
    (bbox, italic)
}

fn parse_metric_int(line: &[u8], key: &[u8]) -> Option<i32> {
    let rest = trim(line).strip_prefix(key)?;
    numbers(rest).first().map(|value| value.round() as i32)
}

/// `t1_scan_keys`: descriptor keys can occur in the clear header or in the
/// decrypted Private dictionary.  `StdVW` is the source of the replacement
/// descriptor's `/StemV` for fonts such as CMBX10.
fn parse_metric_keys(
    clear: &[u8],
    private: &[u8],
) -> (
    Option<i32>,
    Option<i32>,
    Option<i32>,
    Option<i32>,
    Option<i32>,
) {
    let mut ascent = None;
    let mut cap_height = None;
    let mut descent = None;
    let mut stem_v = None;
    let mut x_height = None;
    for line in clear_lines(clear).chain(private.split(|&b| b == b'\n' || b == b'\r')) {
        ascent = ascent.or_else(|| parse_metric_int(line, b"/Ascent"));
        cap_height = cap_height.or_else(|| parse_metric_int(line, b"/CapHeight"));
        descent = descent.or_else(|| parse_metric_int(line, b"/Descent"));
        stem_v = stem_v.or_else(|| parse_metric_int(line, b"/StdVW"));
        x_height = x_height.or_else(|| parse_metric_int(line, b"/XHeight"));
    }
    (ascent, cap_height, descent, stem_v, x_height)
}

/// Type 1 `eexec` decryption with the fixed seed; the first four bytes are
/// random padding.  Used only to read Private-dictionary descriptor keys.
fn type1_decrypt_private(encrypted: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(encrypted.len());
    let mut state: u16 = 55_665;
    for &cipher in encrypted {
        let plain = (cipher as u16 ^ (state >> 8)) as u8;
        out.push(plain);
        state = (cipher as u16)
            .wrapping_add(state)
            .wrapping_mul(52_845)
            .wrapping_add(22_719);
    }
    if out.len() > 4 {
        out.drain(..4);
    }
    out
}

/// Built-in Type 1 encoding from a PFB/PFA program, for embedded-PDF font
/// replacement (`Gfx8BitFont`'s `FoFiType1::getEncoding`).
pub fn builtin_type1_encoding(program: &[u8]) -> Option<[Option<Vec<u8>>; 256]> {
    let clear = if program.first() == Some(&0x80) {
        match PfbParts::parse(program) {
            Ok(parts) => parts.program[..parts.len1 as usize].to_vec(),
            Err(_) => return None,
        }
    } else {
        // PFA: the cleartext ends at `currentfile eexec`.
        let end = find_bytes(program, b"currentfile eexec").unwrap_or(program.len());
        program[..end].to_vec()
    };
    parse_builtin_encoding(&clear).ok()
}

fn numbers(bytes: &[u8]) -> Vec<f64> {
    String::from_utf8_lossy(bytes)
        .split(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-' || c == '+'))
        .filter_map(|s| s.parse::<f64>().ok())
        .collect()
}

fn parse_int_prefix(bytes: &[u8]) -> Option<i32> {
    let s = String::from_utf8_lossy(bytes);
    let digits: String = s
        .trim()
        .chars()
        .take_while(|c| c.is_ascii_digit())
        .collect();
    digits.parse().ok()
}

fn trim(mut bytes: &[u8]) -> &[u8] {
    while bytes.first().is_some_and(|b| b.is_ascii_whitespace()) {
        bytes = &bytes[1..];
    }
    while bytes.last().is_some_and(|b| b.is_ascii_whitespace()) {
        bytes = &bytes[..bytes.len() - 1];
    }
    bytes
}

/// Built-in `/Encoding` from the Type 1 cleartext: `StandardEncoding` or an
/// actual array (`[ /a /b ... ]`) or a 256-entry `dup` vector.
fn parse_builtin_encoding(clear: &[u8]) -> Result<[Option<Vec<u8>>; 256], FontError> {
    let mut encoding: [Option<Vec<u8>>; 256] = std::array::from_fn(|_| None);
    let lines: Vec<&[u8]> = clear_lines(clear).collect();
    let Some(start) = lines
        .iter()
        .position(|line| trim(line).starts_with(b"/Encoding"))
    else {
        return Err(FontError::new("Type 1 program has no /Encoding"));
    };
    let first = trim(lines[start]);
    if first
        .windows(b"StandardEncoding".len())
        .any(|w| w == b"StandardEncoding")
    {
        return Ok(standard_encoding());
    }
    let mut text = Vec::new();
    for line in &lines[start..] {
        text.extend_from_slice(line);
        text.push(b'\n');
        if trim(line).ends_with(b"readonly def") || trim(line) == b"def" {
            break;
        }
    }
    if let Some(open) = find_bytes(&text, b"[") {
        let close = find_bytes(&text[open..], b"]")
            .map(|v| open + v)
            .ok_or_else(|| FontError::new("unterminated /Encoding array"))?;
        let mut code = 0usize;
        for token in names(&text[open + 1..close]) {
            if code >= 256 {
                return Err(FontError::new("encoding array has more than 256 names"));
            }
            if token != b".notdef" {
                encoding[code] = Some(token);
            }
            code += 1;
        }
    } else {
        parse_dup_encoding(&text, &mut encoding)?;
    }
    Ok(encoding)
}

/// Builtin encoding plus whether the program used the predefined
/// `StandardEncoding`, which the subset writer must emit verbatim.
fn parse_builtin_program_encoding(
    clear: &[u8],
) -> Result<([Option<Vec<u8>>; 256], bool), FontError> {
    let encoding = parse_builtin_encoding(clear)?;
    let standard = clear_lines(clear)
        .map(trim)
        .find(|line| line.starts_with(b"/Encoding"))
        .is_some_and(|line| {
            line.windows(b"StandardEncoding".len())
                .any(|window| window == b"StandardEncoding")
        });
    Ok((encoding, standard))
}

fn parse_dup_encoding(text: &[u8], encoding: &mut [Option<Vec<u8>>; 256]) -> Result<(), FontError> {
    let mut found = false;
    for line in text.split(|&b| b == b'\n') {
        let line = trim(line);
        let Some(rest) = line.strip_prefix(b"dup ") else {
            continue;
        };
        let fields: Vec<&[u8]> = rest
            .split(|b| b.is_ascii_whitespace())
            .filter(|f| !f.is_empty())
            .collect();
        // `dup <code> /<name> put`; the `dup dup` copy forms are not needed
        // by the pinned Type 1 programs in this slice but are rejected
        // visibly rather than misread.
        if fields.len() >= 3 && fields[2] == b"put" {
            let code = std::str::from_utf8(fields[0])
                .ok()
                .and_then(|s| s.parse::<usize>().ok())
                .ok_or_else(|| FontError::new("invalid dup code in /Encoding"))?;
            if code >= 256 || !fields[1].starts_with(b"/") {
                return Err(FontError::new("invalid dup name in /Encoding"));
            }
            let name = &fields[1][1..];
            if name != b".notdef" {
                encoding[code] = Some(name.to_vec());
            }
            found = true;
        } else if fields.first() == Some(&&b"dup".as_slice()) {
            return Err(FontError::new(
                "unsupported dup/dup Encoding form in Type 1 program",
            ));
        }
    }
    if !found {
        return Err(FontError::new(
            "Type 1 /Encoding is not an array or dup vector",
        ));
    }
    Ok(())
}

/// `.enc` files in TeX Live use both the array and the `dup ... put` forms.
pub fn parse_enc_file(data: &[u8]) -> Result<[Option<Vec<u8>>; 256], FontError> {
    let mut encoding: [Option<Vec<u8>>; 256] = std::array::from_fn(|_| None);
    let mut stripped = Vec::with_capacity(data.len());
    for line in data.split(|&b| b == b'\n') {
        let line = match line.iter().position(|&b| b == b'%') {
            Some(i) => &line[..i],
            None => line,
        };
        stripped.extend_from_slice(line);
        stripped.push(b'\n');
    }
    if let Some(open) = find_bytes(&stripped, b"[") {
        let close = find_bytes(&stripped[open..], b"]")
            .map(|v| open + v)
            .ok_or_else(|| FontError::new("unterminated .enc array"))?;
        let mut code = 0usize;
        for token in names(&stripped[open + 1..close]) {
            if code >= 256 {
                return Err(FontError::new(".enc array has more than 256 names"));
            }
            if token != b".notdef" {
                encoding[code] = Some(token);
            }
            code += 1;
        }
        return Ok(encoding);
    }
    parse_dup_encoding(&stripped, &mut encoding)?;
    Ok(encoding)
}

fn names(bytes: &[u8]) -> Vec<Vec<u8>> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'/' {
            i += 1;
            let start = i;
            while i < bytes.len()
                && !bytes[i].is_ascii_whitespace()
                && bytes[i] != b']'
                && bytes[i] != b'/'
            {
                i += 1;
            }
            out.push(bytes[start..i].to_vec());
        } else {
            i += 1;
        }
    }
    out
}

fn find_bytes(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack.windows(needle.len()).position(|w| w == needle)
}

fn standard_encoding() -> [Option<Vec<u8>>; 256] {
    let names: [&str; 256] = STANDARD_ENCODING;
    std::array::from_fn(|i| {
        let name = names[i];
        if name == ".notdef" {
            None
        } else {
            Some(name.as_bytes().to_vec())
        }
    })
}

/// Adobe StandardEncoding (`writet1.c:52`).
pub(crate) const STANDARD_ENCODING: [&str; 256] = [
    // 0x00
    ".notdef",
    ".notdef",
    ".notdef",
    ".notdef",
    ".notdef",
    ".notdef",
    ".notdef",
    ".notdef",
    ".notdef",
    ".notdef",
    ".notdef",
    ".notdef",
    ".notdef",
    ".notdef",
    ".notdef",
    ".notdef",
    // 0x10
    ".notdef",
    ".notdef",
    ".notdef",
    ".notdef",
    ".notdef",
    ".notdef",
    ".notdef",
    ".notdef",
    ".notdef",
    ".notdef",
    ".notdef",
    ".notdef",
    ".notdef",
    ".notdef",
    ".notdef",
    ".notdef",
    // 0x20
    "space",
    "exclam",
    "quotedbl",
    "numbersign",
    "dollar",
    "percent",
    "ampersand",
    "quoteright",
    "parenleft",
    "parenright",
    "asterisk",
    "plus",
    "comma",
    "hyphen",
    "period",
    "slash",
    // 0x30
    "zero",
    "one",
    "two",
    "three",
    "four",
    "five",
    "six",
    "seven",
    "eight",
    "nine",
    "colon",
    "semicolon",
    "less",
    "equal",
    "greater",
    "question",
    // 0x40
    "at",
    "A",
    "B",
    "C",
    "D",
    "E",
    "F",
    "G",
    "H",
    "I",
    "J",
    "K",
    "L",
    "M",
    "N",
    "O",
    // 0x50
    "P",
    "Q",
    "R",
    "S",
    "T",
    "U",
    "V",
    "W",
    "X",
    "Y",
    "Z",
    "bracketleft",
    "backslash",
    "bracketright",
    "asciicircum",
    "underscore",
    // 0x60
    "quoteleft",
    "a",
    "b",
    "c",
    "d",
    "e",
    "f",
    "g",
    "h",
    "i",
    "j",
    "k",
    "l",
    "m",
    "n",
    "o",
    // 0x70
    "p",
    "q",
    "r",
    "s",
    "t",
    "u",
    "v",
    "w",
    "x",
    "y",
    "z",
    "braceleft",
    "bar",
    "braceright",
    "asciitilde",
    ".notdef",
    // 0x80
    ".notdef",
    ".notdef",
    ".notdef",
    ".notdef",
    ".notdef",
    ".notdef",
    ".notdef",
    ".notdef",
    ".notdef",
    ".notdef",
    ".notdef",
    ".notdef",
    ".notdef",
    ".notdef",
    ".notdef",
    ".notdef",
    // 0x90
    ".notdef",
    ".notdef",
    ".notdef",
    ".notdef",
    ".notdef",
    ".notdef",
    ".notdef",
    ".notdef",
    ".notdef",
    ".notdef",
    ".notdef",
    ".notdef",
    ".notdef",
    ".notdef",
    ".notdef",
    ".notdef",
    // 0xa0
    ".notdef",
    "exclamdown",
    "cent",
    "sterling",
    "fraction",
    "yen",
    "florin",
    "section",
    "currency",
    "quotesingle",
    "quotedblleft",
    "guillemotleft",
    "guilsinglleft",
    "guilsinglright",
    "fi",
    "fl",
    // 0xb0
    ".notdef",
    "endash",
    "dagger",
    "daggerdbl",
    "periodcentered",
    ".notdef",
    "paragraph",
    "bullet",
    "quotesinglbase",
    "quotedblbase",
    "quotedblright",
    "guillemotright",
    "ellipsis",
    "perthousand",
    ".notdef",
    "questiondown",
    // 0xc0
    ".notdef",
    "grave",
    "acute",
    "circumflex",
    "tilde",
    "macron",
    "breve",
    "dotaccent",
    "dieresis",
    ".notdef",
    "ring",
    "cedilla",
    ".notdef",
    "hungarumlaut",
    "ogonek",
    "caron",
    // 0xd0
    "emdash",
    ".notdef",
    ".notdef",
    ".notdef",
    ".notdef",
    ".notdef",
    ".notdef",
    ".notdef",
    ".notdef",
    ".notdef",
    ".notdef",
    ".notdef",
    ".notdef",
    ".notdef",
    ".notdef",
    ".notdef",
    // 0xe0
    ".notdef",
    "AE",
    ".notdef",
    "ordfeminine",
    ".notdef",
    ".notdef",
    ".notdef",
    ".notdef",
    "Lslash",
    "Oslash",
    "OE",
    "ordmasculine",
    ".notdef",
    ".notdef",
    ".notdef",
    ".notdef",
    // 0xf0
    ".notdef",
    "ae",
    ".notdef",
    ".notdef",
    ".notdef",
    "dotlessi",
    ".notdef",
    ".notdef",
    "lslash",
    "oslash",
    "oe",
    "germandbls",
    ".notdef",
    ".notdef",
    ".notdef",
    ".notdef",
];

/// The `\pdfgentounicode`-driven ToUnicode contract (`tounicode.c`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UniRendered {
    /// A numeric code point, emitted through `utf16be_str`.
    Numeric(u32),
    /// Exact hexadecimal digits, emitted verbatim (raw values and multi-name
    /// `uniXXXX` groups).
    Hex(Vec<u8>),
}

/// Resolve one encoding glyph name exactly like `set_glyph_unicode`.
pub fn glyph_unicode(
    name: Option<&[u8]>,
    tfm_name: &str,
    map: &crate::tounicode::GlyphToUnicode,
) -> Option<UniRendered> {
    let name = name?;
    if name == b".notdef" {
        return None;
    }
    // Strip everything after the first dot.
    let name = match name.iter().position(|&b| b == b'.') {
        Some(p) => &name[..p],
        None => name,
    };
    if name.is_empty() {
        return None;
    }
    // Components separated by '_' are resolved recursively and concatenated.
    if name.contains(&b'_') {
        let mut hex = Vec::new();
        for component in name.split(|&b| b == b'_') {
            match glyph_unicode(Some(component), tfm_name, map) {
                Some(UniRendered::Numeric(code)) => hex.extend_from_slice(utf16be(code).as_bytes()),
                Some(UniRendered::Hex(digits)) => hex.extend(digits),
                None => {}
            }
        }
        return Some(UniRendered::Hex(hex));
    }

    let mut qualified = format!("tfm:{tfm_name}/").into_bytes();
    qualified.extend_from_slice(name);
    if let Some(value) = map.get(&qualified) {
        return mapped_value(value);
    }
    if let Some(value) = map.get(name) {
        return mapped_value(value);
    }

    if let Some(rest) = name.strip_prefix(b"uni") {
        // one or more 4-hex groups, each excluding surrogates
        if !rest.is_empty() && rest.len() % 4 == 0 {
            let mut ok = true;
            let mut last = 0u32;
            for chunk in rest.chunks(4) {
                match parse_hex(chunk) {
                    Some(code)
                        if (0..=0xD7FF).contains(&code) || (0xE000..=0xFFFF).contains(&code) =>
                    {
                        last = code;
                    }
                    _ => {
                        ok = false;
                        break;
                    }
                }
            }
            if ok {
                if rest.len() == 4 {
                    return Some(UniRendered::Numeric(last));
                }
                return Some(UniRendered::Hex(rest.to_vec()));
            }
        }
        return None;
    }
    if let Some(rest) = name.strip_prefix(b"u") {
        if (4..=6).contains(&rest.len()) {
            if let Some(code) = parse_hex(rest) {
                if (0..=0xD7FF).contains(&code) || (0xE000..=0x10FFFF).contains(&code) {
                    return Some(UniRendered::Numeric(code));
                }
            }
        }
    }
    None
}

fn mapped_value(value: &crate::tounicode::GlyphUnicodeValue) -> Option<UniRendered> {
    use crate::tounicode::GlyphUnicodeValue;
    match value {
        GlyphUnicodeValue::Numeric(code) => Some(UniRendered::Numeric(*code)),
        GlyphUnicodeValue::RawHex(digits) => Some(UniRendered::Hex(digits.clone())),
        // A present but unusable entry still blocks every fallback.
        GlyphUnicodeValue::Undefined => None,
    }
}

fn parse_hex(bytes: &[u8]) -> Option<u32> {
    let mut value = 0u32;
    for &b in bytes {
        let digit = match b {
            b'0'..=b'9' => b - b'0',
            b'a'..=b'f' => b - b'a' + 10,
            b'A'..=b'F' => b - b'A' + 10,
            _ => return None,
        } as u32;
        value = value.checked_mul(16)?.checked_add(digit)?;
    }
    Some(value)
}

/// `utf16be_str` (`tounicode.c:171`).
pub fn utf16be(code: u32) -> String {
    if code <= 0xFFFF {
        format!("{code:04X}")
    } else {
        let v = code - 0x10000;
        let high = v / 0x400 + 0xD800;
        let low = v % 0x400 + 0xDC00;
        format!("{high:04X}{low:04X}")
    }
}

/// Generate the complete CMap stream for one font (`write_tounicode`).
pub fn write_tounicode(
    encoding: &[Option<Vec<u8>>; 256],
    tfm_name: &str,
    enc_file: Option<&str>,
    map: &crate::tounicode::GlyphToUnicode,
) -> String {
    let mut name = String::from(tfm_name);
    name.push('-');
    match enc_file {
        Some(enc) => {
            let stripped = enc.strip_suffix(".enc").unwrap_or(enc);
            name.push_str(stripped);
        }
        None => name.push_str("builtin"),
    }

    // `gtab[257]` in tounicode.c: the extra slot is the UNI_UNDEF sentinel
    // that bounds the lookahead at slot 255.
    let mut gtab: [Option<UniRendered>; 257] = std::array::from_fn(|_| None);
    for (i, glyph) in encoding.iter().enumerate() {
        gtab[i] = glyph_unicode(glyph.as_deref(), tfm_name, map);
    }

    // range_size[i]: 0 = no entry, 1 = bfchar, >1 = bfrange run.
    let mut range_size = [0usize; 257];
    let mut i = 0;
    while i < 256 {
        if let Some(UniRendered::Hex(_)) = gtab[i] {
            range_size[i] = 1;
            i += 1;
        } else if gtab[i].is_none() {
            range_size[i] = 0;
            i += 1;
        } else {
            let j = i;
            // tounicode.c compares each *current* code with its successor
            // and validates the last byte at the current position, not the
            // initial one.  gtab[256] is UNI_UNDEF, so the lookahead fails
            // there naturally.
            while i < 256 {
                let Some(UniRendered::Numeric(current)) = gtab[i] else {
                    unreachable!()
                };
                let Some(UniRendered::Numeric(next)) = gtab[i + 1] else {
                    break;
                };
                if current.checked_add(1) != Some(next) || !last_byte_valid(j, i, current) {
                    break;
                }
                i += 1;
            }
            i += 1;
            range_size[j] = i - j;
        }
    }

    let mut bfrange_count = 0usize;
    let mut bfchar_count = 0usize;
    i = 0;
    while i < 256 {
        match range_size[i] {
            1 => {
                bfchar_count += 1;
                i += 1;
            }
            0 => i += 1,
            n => {
                bfrange_count += 1;
                i += n;
            }
        }
    }

    let mut out = String::new();
    out.push_str("%!PS-Adobe-3.0 Resource-CMap\n");
    out.push_str("%%DocumentNeededResources: ProcSet (CIDInit)\n");
    out.push_str("%%IncludeResource: ProcSet (CIDInit)\n");
    out.push_str(&format!("%%BeginResource: CMap (TeX-{name}-0)\n"));
    out.push_str(&format!("%%Title: (TeX-{name}-0 TeX {name} 0)\n"));
    out.push_str("%%Version: 1.000\n");
    out.push_str("%%EndComments\n");
    out.push_str("/CIDInit /ProcSet findresource begin\n12 dict begin\nbegincmap\n");
    out.push_str("/CIDSystemInfo\n<< /Registry (TeX)\n");
    out.push_str(&format!("/Ordering ({name})\n/Supplement 0\n>> def\n"));
    out.push_str(&format!("/CMapName /TeX-{name}-0 def\n/CMapType 2 def\n"));
    out.push_str("1 begincodespacerange\n<00> <FF>\nendcodespacerange\n");

    let mut i = 0;
    loop {
        let sub = bfrange_count.min(100);
        bfrange_count -= sub;
        out.push_str(&format!("{sub} beginbfrange\n"));
        for _ in 0..sub {
            while range_size[i] <= 1 && i < 256 {
                i += 1;
            }
            let n = range_size[i];
            let Some(UniRendered::Numeric(code)) = gtab[i] else {
                unreachable!()
            };
            out.push_str(&format!(
                "<{:02X}> <{:02X}> <{}>\n",
                i,
                i + n - 1,
                utf16be(code)
            ));
            i += n;
        }
        out.push_str("endbfrange\n");
        if bfrange_count == 0 {
            break;
        }
    }
    i = 0;
    loop {
        let sub = bfchar_count.min(100);
        bfchar_count -= sub;
        out.push_str(&format!("{sub} beginbfchar\n"));
        for _ in 0..sub {
            while i < 256 {
                if range_size[i] > 1 {
                    i += range_size[i];
                } else if range_size[i] == 0 {
                    i += 1;
                } else {
                    break;
                }
            }
            match &gtab[i] {
                Some(UniRendered::Hex(digits)) => {
                    out.push_str(&format!(
                        "<{i:02X}> <{}>\n",
                        String::from_utf8_lossy(digits)
                    ));
                }
                Some(UniRendered::Numeric(code)) => {
                    out.push_str(&format!("<{i:02X}> <{}>\n", utf16be(*code)));
                }
                None => unreachable!(),
            }
            i += 1;
        }
        out.push_str("endbfchar\n");
        if bfchar_count == 0 {
            break;
        }
    }
    out.push_str("endcmap\nCMapName currentdict /CMap defineresource pop\nend\nend\n");
    out.push_str("%%EndResource\n%%EOF\n");
    out
}

/// `is_last_byte_valid`: the last UTF-16 byte must not overflow a bfrange
/// when code increments.
fn last_byte_valid(first: usize, last: usize, code: u32) -> bool {
    let rendered = utf16be(code);
    let l = u32::from_str_radix(&rendered[rendered.len() - 2..], 16).unwrap_or(0);
    l < 255 - (last as u32 - first as u32)
}

/// First and last marked code (pdfTeX's `get_char_range`).
pub fn char_range(bc: u8, ec: u8, used: &BTreeSet<u8>) -> (u8, u8) {
    let mut first = 1u8;
    let mut last = 0u8;
    for c in bc..=ec {
        if used.contains(&c) {
            first = c;
            break;
        }
    }
    if used.contains(&first) {
        for c in (bc..=ec).rev() {
            if used.contains(&c) {
                last = c;
                break;
            }
        }
    }
    (first, last)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn map_line_selects_exact_tfm_and_reencoding() {
        let map = parse_font_map(
            b"cmr10 CMR10 <cmr10.pfb\necrm1000 SFRM1000 \" T1Encoding ReEncodeFont \" <cm-super-t1.enc <sfrm1000.pfb\n% comment\n",
        )
        .unwrap();
        let cmr = map.get("cmr10").unwrap();
        assert_eq!(cmr.ps_name, "CMR10");
        assert_eq!(cmr.font_file, "cmr10.pfb");
        assert!(cmr.encoding_file.is_none());
        let ec = map.get("ecrm1000").unwrap();
        assert_eq!(ec.encoding_file.as_deref(), Some("cm-super-t1.enc"));
        assert_eq!(ec.font_file, "sfrm1000.pfb");
        assert!(map.get("CMR10").is_none());
        assert!(cmr.included && cmr.subsetted);
    }

    #[test]
    fn map_embedding_flags_distinguish_subset_from_whole_embedding() {
        let map = parse_font_map(
            b"a A <a.pfb\nb B <<b.pfb\nc C << c.pfb\nd D <[d.pfb\ne E \" enc ReEncodeFont \" <e.enc <e.pfb\n",
        )
        .unwrap();
        assert!(map.get("a").unwrap().subsetted);
        assert!(map.get("a").unwrap().included);
        for tfm in ["b", "c", "d"] {
            let entry = map.get(tfm).unwrap();
            assert!(entry.included, "{tfm}");
            assert!(!entry.subsetted, "{tfm} must be whole embedding");
            assert_eq!(entry.font_file, format!("{tfm}.pfb"));
        }
        let reencoded = map.get("e").unwrap();
        assert!(reencoded.subsetted);
        assert_eq!(reencoded.encoding_file.as_deref(), Some("e.enc"));
        assert_eq!(reencoded.font_file, "e.pfb");
    }

    #[test]
    fn unsupported_map_transformations_fail() {
        for line in [
            "x X \" SlantFont \" <x.pfb",
            "x X \" ExtendFont \" <x.pfb",
            "x X NoEmbed <x.pfb",
        ] {
            assert!(parse_map_line(line).is_err(), "{line}");
        }
    }

    #[test]
    fn map_errors_are_deferred_to_the_selected_font() {
        let map = parse_font_map(
            b"slanted S \" .167 SlantFont T1Encoding ReEncodeFont \" <e.enc <s.pfb\ncmr10 CMR10 <cmr10.pfb\n",
        )
        .unwrap();
        assert!(map.get("cmr10").is_some());
        assert!(map.error_for("slanted").is_some());
    }

    fn tounicode_map() -> crate::tounicode::GlyphToUnicode {
        let mut map = crate::tounicode::GlyphToUnicode::new();
        let _ = map.define(b"A", b"0041");
        let _ = map.define(b"tfm:cmr10/V", b"0056");
        let _ = map.define(b"tfm:cmr10/I", b"110000");
        let _ = map.define(b"fi", b"0066 0069");
        let _ = map.define(b"smile", b"1F600");
        let _ = map.define(b"f", b"0066");
        let _ = map.define(b"i", b"0069");
        let _ = map.define(b"surrogate", b"D800");
        map
    }

    #[test]
    fn glyph_names_follow_qualified_exact_then_algorithmic_order() {
        let map = tounicode_map();
        assert_eq!(
            glyph_unicode(Some(b"A"), "cmr10", &map),
            Some(UniRendered::Numeric(0x41))
        );
        assert_eq!(
            glyph_unicode(Some(b"V"), "cmr10", &map),
            Some(UniRendered::Numeric(0x56))
        );
        // Present Undefined in the TFM namespace blocks the global entry.
        assert_eq!(glyph_unicode(Some(b"I"), "cmr10", &map), None);
        assert_eq!(
            glyph_unicode(Some(b"fi"), "cmr10", &map),
            Some(UniRendered::Hex(b"00660069".to_vec()))
        );
        assert_eq!(
            glyph_unicode(Some(b"smile"), "cmr10", &map),
            Some(UniRendered::Numeric(0x1F600))
        );
        // `uniXXXX` and `uXXXX`; lowercase hex is accepted by the algorithm.
        assert_eq!(
            glyph_unicode(Some(b"uni0041"), "cmr10", &map),
            Some(UniRendered::Numeric(0x41))
        );
        assert_eq!(
            glyph_unicode(Some(b"uni00410042"), "cmr10", &map),
            Some(UniRendered::Hex(b"00410042".to_vec()))
        );
        assert_eq!(
            glyph_unicode(Some(b"u1f600"), "cmr10", &map),
            Some(UniRendered::Numeric(0x1F600))
        );
        assert_eq!(glyph_unicode(Some(b"uniD800"), "cmr10", &map), None);
        assert_eq!(glyph_unicode(Some(b"uD800"), "cmr10", &map), None);
        assert_eq!(glyph_unicode(Some(b"u110000"), "cmr10", &map), None);
        assert_eq!(glyph_unicode(Some(b"unknown"), "cmr10", &map), None);
    }

    #[test]
    fn suffixes_and_components_resolve_recursively() {
        let map = tounicode_map();
        assert_eq!(
            glyph_unicode(Some(b"A.sc"), "cmr10", &map),
            Some(UniRendered::Numeric(0x41))
        );
        assert_eq!(
            glyph_unicode(Some(b"f_i"), "cmr10", &map),
            Some(UniRendered::Hex(b"00660069".to_vec()))
        );
        assert_eq!(
            glyph_unicode(Some(b"f_i.alt"), "cmr10", &map),
            Some(UniRendered::Hex(b"00660069".to_vec()))
        );
        assert_eq!(glyph_unicode(Some(b".notdef"), "cmr10", &map), None);
        assert_eq!(glyph_unicode(None, "cmr10", &map), None);
    }

    #[test]
    fn cmap_names_and_utf16_surrogates_match_pdftex() {
        let map = tounicode_map();
        let mut encoding: [Option<Vec<u8>>; 256] = std::array::from_fn(|_| None);
        encoding[65] = Some(b"A".to_vec());
        encoding[66] = Some(b"smile".to_vec());
        encoding[67] = Some(b"surrogate".to_vec());
        let cmap = write_tounicode(&encoding, "cmr10", None, &map);
        assert!(cmap.contains("/CMapName /TeX-cmr10-builtin-0 def"));
        assert!(cmap.contains("<41> <0041>"));
        assert!(cmap.contains("<42> <D83DDE00>"));
        assert!(cmap.contains("<43> <D800>"));
        assert!(cmap.contains("1 begincodespacerange"));
        let cmap = write_tounicode(&encoding, "ecrm1000", Some("cm-super-t1.enc"), &map);
        assert!(cmap.contains("/CMapName /TeX-ecrm1000-cm-super-t1-0 def"));
    }

    #[test]
    fn consecutive_numeric_codes_use_bfrange() {
        let mut map = crate::tounicode::GlyphToUnicode::new();
        for (name, value) in [
            (b"A".as_slice(), b"0041".as_slice()),
            (b"B".as_slice(), b"0042".as_slice()),
            (b"C".as_slice(), b"0043".as_slice()),
        ] {
            let _ = map.define(name, value);
        }
        let mut encoding: [Option<Vec<u8>>; 256] = std::array::from_fn(|_| None);
        for (code, name) in [(65u8, b"A"), (66, b"B"), (67, b"C")] {
            encoding[code as usize] = Some(name.to_vec());
        }
        let cmap = write_tounicode(&encoding, "cmr10", None, &map);
        assert!(
            cmap.contains("1 beginbfrange\n<41> <43> <0041>\nendbfrange"),
            "{cmap}"
        );
        assert!(cmap.contains("0 beginbfchar\nendbfchar"));
    }

    #[test]
    fn cmap_sentinel_at_255_keeps_lookahead_bounded() {
        // tounicode.c allocates gtab[257] and sets gtab[256] = UNI_UNDEF.
        // A numeric entry in the last encoding slot must not read past it.
        let mut map = crate::tounicode::GlyphToUnicode::new();
        let _ = map.define(b"germandbls", b"00FF");
        let mut encoding: [Option<Vec<u8>>; 256] = std::array::from_fn(|_| None);
        encoding[65] = Some(b"A".to_vec());
        encoding[255] = Some(b"germandbls".to_vec());
        let cmap = write_tounicode(&encoding, "ecrm1000", Some("cm-super-t1.enc"), &map);
        assert!(cmap.contains("<FF> <00FF>"), "{cmap}");
        // The dummy `A` name has no mapping and must stay absent; the point
        // is that slot 255 still completes without reading gtab[256].
        assert!(!cmap.contains("<41>"), "{cmap}");
    }

    #[test]
    fn cmap_ranges_use_the_current_code_and_its_last_byte() {
        // CMap range <41>..<42> increment 00FD..00FE; FF cannot join because
        // the last byte of <00FF> at position 67 would exceed 255-(67-65),
        // and <FF> itself is invalid at any width.  pdfTeX emits C and D as
        // bfchar entries.
        let mut map = crate::tounicode::GlyphToUnicode::new();
        for (name, value) in [
            (b"A".as_slice(), b"00FD".as_slice()),
            (b"B".as_slice(), b"00FE".as_slice()),
            (b"C".as_slice(), b"00FF".as_slice()),
            (b"D".as_slice(), b"0100".as_slice()),
        ] {
            let _ = map.define(name, value);
        }
        let mut encoding: [Option<Vec<u8>>; 256] = std::array::from_fn(|_| None);
        for (code, name) in [(65u8, b"A"), (66, b"B"), (67, b"C"), (68, b"D")] {
            encoding[code as usize] = Some(name.to_vec());
        }
        let cmap = write_tounicode(&encoding, "cmr10", None, &map);
        assert!(
            cmap.contains("1 beginbfrange\n<41> <42> <00FD>\nendbfrange"),
            "{cmap}"
        );
        assert!(
            cmap.contains("2 beginbfchar\n<43> <00FF>\n<44> <0100>\nendbfchar"),
            "{cmap}"
        );
    }

    #[test]
    fn cmap_chunks_at_one_hundred_deterministically() {
        // 102 two-code ranges (each separated from the next by a gap) must
        // become `100 beginbfrange` then `2 beginbfrange`.
        let mut map = crate::tounicode::GlyphToUnicode::new();
        let mut encoding: [Option<Vec<u8>>; 256] = std::array::from_fn(|_| None);
        for run in 0..102usize {
            let code = run * 2;
            let first = format!("uni{:04X}", 0x100 + 2 * code);
            let second = format!("uni{:04X}", 0x101 + 2 * code);
            encoding[code] = Some(first.into_bytes());
            encoding[code + 1] = Some(second.into_bytes());
        }
        let cmap = write_tounicode(&encoding, "cmr10", None, &map);
        assert!(cmap.contains("100 beginbfrange"), "{cmap}");
        assert!(cmap.contains("2 beginbfrange"), "{cmap}");

        // 102 single raw entries: `100 beginbfchar` then `2 beginbfchar`.
        let mut raw_encoding: [Option<Vec<u8>>; 256] = std::array::from_fn(|_| None);
        for run in 0..102usize {
            let name = format!("raw{run}");
            let _ = map.define(name.as_bytes(), b"0041 0042");
            raw_encoding[run] = Some(name.into_bytes());
        }
        let cmap = write_tounicode(&raw_encoding, "cmr10", None, &map);
        assert!(cmap.contains("100 beginbfchar"), "{cmap}");
        assert!(cmap.contains("2 beginbfchar"), "{cmap}");
    }

    #[test]
    fn builtin_encoding_forms_are_parsed() {
        let standard = b"/Encoding StandardEncoding def\n";
        let encoding = parse_builtin_encoding(standard).unwrap();
        assert_eq!(encoding[65].as_deref(), Some(b"A".as_slice()));
        assert_eq!(encoding[39].as_deref(), Some(b"quoteright".as_slice()));
        assert!(encoding[0].is_none());

        let array = b"/Encoding [ /grave /A /.notdef /C ] readonly def\n";
        let encoding = parse_builtin_encoding(array).unwrap();
        assert_eq!(encoding[0].as_deref(), Some(b"grave".as_slice()));
        assert_eq!(encoding[1].as_deref(), Some(b"A".as_slice()));
        assert!(encoding[2].is_none());
        assert_eq!(encoding[3].as_deref(), Some(b"C".as_slice()));

        let dup = b"/Encoding 256 array\n0 1 255 {1 index exch /.notdef put} for\ndup 65 /A put\ndup 66 /.notdef put\nreadonly def\n";
        let encoding = parse_builtin_encoding(dup).unwrap();
        assert_eq!(encoding[65].as_deref(), Some(b"A".as_slice()));
        assert!(encoding[66].is_none());
    }

    #[test]
    fn enc_file_array_and_dup_forms_are_parsed() {
        let array = b"% comment\n/T1Encoding [ /grave /A /B ] def\n";
        let encoding = parse_enc_file(array).unwrap();
        assert_eq!(encoding[0].as_deref(), Some(b"grave".as_slice()));
        assert_eq!(encoding[2].as_deref(), Some(b"B".as_slice()));
        let dup = b"/Encoding 256 array def\ndup 0 /A put\ndup 1 /B put\n";
        let encoding = parse_enc_file(dup).unwrap();
        assert_eq!(encoding[0].as_deref(), Some(b"A".as_slice()));
        assert_eq!(encoding[1].as_deref(), Some(b"B".as_slice()));
        assert!(parse_enc_file(b"/Empty [ /A ]\n").is_ok());
        assert!(parse_enc_file(b"").is_err());
    }

    #[test]
    fn postscript_replacement_index_keeps_the_first_source_link() {
        // `avl_do_entry` keeps the first ps_name/slant/extend link.  The
        // TFM alias order must not change the selected program.
        let first = parse_font_map(b"cmr10 CMR10 <cmr10.pfb\nother CMR10 <cmbx10.pfb\n").unwrap();
        assert_eq!(
            first.replacement_entry("CMR10").unwrap().font_file,
            "cmr10.pfb"
        );
        let reversed =
            parse_font_map(b"other CMR10 <cmbx10.pfb\ncmr10 CMR10 <cmr10.pfb\n").unwrap();
        assert_eq!(
            reversed.replacement_entry("CMR10").unwrap().font_file,
            "cmbx10.pfb"
        );
        // A duplicate TFM line exits avl_do_entry before the ps link, so it
        // cannot smuggle a second PostScript alias into replacement.
        let duplicate_tfm =
            parse_font_map(b"cmr10 CMR10 <cmr10.pfb\ncmr10 CMBX10 <cmbx10.pfb\n").unwrap();
        assert_eq!(
            duplicate_tfm.replacement_entry("CMR10").unwrap().font_file,
            "cmr10.pfb"
        );
        assert!(duplicate_tfm.replacement_entry("CMBX10").is_none());
        // ps_tree only receives embedded Type1 font files.
        let non_type1 = parse_font_map(b"t CMR10 <cmr10.ttf\np CMR10 <cmr10.pfb\n").unwrap();
        assert_eq!(
            non_type1.replacement_entry("CMR10").unwrap().font_file,
            "cmr10.pfb"
        );
        let noembed = parse_font_map(b"a CMR10 cmr10.pfb\n").unwrap();
        assert!(noembed.replacement_entry("CMR10").is_none());
        assert!(noembed.error_for("a").is_some());
    }

    #[test]
    fn descriptor_keys_follow_the_map_font_file_not_the_postscript_name() {
        let regular = parse_map_line("cmr10 CMR10 <cmr10.pfb").unwrap().unwrap();
        let same_file_alias = parse_map_line("other CMR10 <cmr10.pfb").unwrap().unwrap();
        let bold_alias = parse_map_line("cmbx10 AliasLabel <boldalias.pfb")
            .unwrap()
            .unwrap();
        assert_eq!(regular.descriptor_key(), same_file_alias.descriptor_key());
        assert_ne!(regular.descriptor_key(), bold_alias.descriptor_key());
        assert_ne!(regular.program_key(), bold_alias.program_key());
        assert_eq!(regular.descriptor_key().program, regular.program_key());
    }
}
