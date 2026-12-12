//! Fonts (`tex.web` §552-592, §1253-1258).
//!
//! The TFM reader is a direct port of `read_font_info` and its subroutines:
//! the size-field consistency checks, the four `store_scaled` tables, the
//! ligature/kern program validation and the final boundary-character
//! adjustment all follow `tex.web` §560-575.  Fonts are plain data so that a
//! format snapshot carries them unchanged.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use crate::State;
use crate::cmd::*;
use crate::eqtb::*;
use crate::host::Host;
use crate::ids::{CsId, FontId, FontParamTableId};
use crate::pdf::content::round_xn_over_d;
use crate::pdf::vf::{self, ParsedVf, VfKind, VfLocal};
use crate::registry::Registry;

/// One persistent `font_info` parameter block (`param_base`).
///
/// [`FontInfo`] refers to a table through [`FontParamTableId`].  The values
/// are the mutable `\fontdimen` words: every font sharing a table observes
/// the same updates.  Real TFMs get a fresh table; only
/// [`crate::Vm::auto_expand_font`] reuses its base font's table
/// (`pdftex.web:17440`), matching the source's `param_base` identity.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct FontParamTable {
    pub values: Vec<i32>,
}

// A .lfmt parameter table stores its logical length, a boolean selecting
// sparse blocks, and the words. In sparse mode a bitmap precedes the words
// and a clear bit represents a block of zeros. Large expl3 integer arrays
// routinely have long zero spans; normal TFM parameters stay as raw words.
// The budget limits expansion from bitmap data alone to TeX's font memory.
const FONT_PARAM_BLOCK_WORDS: usize = 64;

impl FontParamTable {
    pub(crate) fn write_format(tables: &[Self], out: &mut Vec<u8>) -> bincode::Result<()> {
        bincode::serialize_into(&mut *out, &tables.len())?;
        let mut sparse_words_left = FONT_MEM_SIZE;
        for table in tables {
            let values = &table.values;
            bincode::serialize_into(&mut *out, &values.len())?;
            if let Some(bitmap) = Self::sparse_bitmap(values, sparse_words_left) {
                out.push(1);
                out.extend_from_slice(&bitmap);
                for (index, block) in values.chunks(FONT_PARAM_BLOCK_WORDS).enumerate() {
                    if font_param_block_present(&bitmap, index) {
                        write_font_param_words(out, block);
                    }
                }
                sparse_words_left -= values.len();
            } else {
                out.push(0);
                write_font_param_words(out, values);
            }
        }
        Ok(())
    }

    fn sparse_bitmap(values: &[i32], words_left: usize) -> Option<Vec<u8>> {
        if values.len() < FONT_PARAM_BLOCK_WORDS || values.len() > words_left {
            return None;
        }
        let mut bitmap = vec![0; values.len().div_ceil(FONT_PARAM_BLOCK_WORDS * 8)];
        let mut literal_words = 0;
        for (index, block) in values.chunks(FONT_PARAM_BLOCK_WORDS).enumerate() {
            if block.iter().any(|&value| value != 0) {
                bitmap[index / 8] |= 1 << (index % 8);
                literal_words += block.len();
            }
        }
        (bitmap.len() + literal_words * 4 < values.len() * 4).then_some(bitmap)
    }

    pub(crate) fn read_format(
        reader: &mut crate::dump::SliceBincodeReader<'_>,
    ) -> bincode::Result<Vec<Self>> {
        let count = reader.sequence_len(9)?;
        let mut tables = Vec::with_capacity(count);
        let mut sparse_words_left = FONT_MEM_SIZE;
        for _ in 0..count {
            let len: usize = reader.deserialize()?;
            let sparse: bool = reader.deserialize()?;
            let values = if sparse {
                sparse_words_left = sparse_words_left
                    .checked_sub(len)
                    .ok_or_else(|| Box::new(bincode::ErrorKind::SizeLimit))?;
                Self::read_sparse_words(reader, len)?
            } else {
                let byte_len = len
                    .checked_mul(4)
                    .ok_or_else(|| Box::new(bincode::ErrorKind::SizeLimit))?;
                font_param_words(reader.take_slice(byte_len)?).collect()
            };
            tables.push(Self { values });
        }
        Ok(tables)
    }

    fn read_sparse_words(
        reader: &mut crate::dump::SliceBincodeReader<'_>,
        len: usize,
    ) -> bincode::Result<Vec<i32>> {
        let blocks = len.div_ceil(FONT_PARAM_BLOCK_WORDS);
        let bitmap = reader.take_slice(blocks.div_ceil(8))?;
        let literal_blocks = (0..blocks).filter(|&index| font_param_block_present(bitmap, index));
        let range = |index: usize| {
            let start = index * FONT_PARAM_BLOCK_WORDS;
            start..(start + FONT_PARAM_BLOCK_WORDS).min(len)
        };
        // Validate the entire literal span before allocating zero-filled words.
        let literal_words: usize = literal_blocks.clone().map(|index| range(index).len()).sum();
        let mut words = font_param_words(reader.take_slice(literal_words * 4)?);
        let mut values = vec![0; len];
        for index in literal_blocks {
            for value in &mut values[range(index)] {
                *value = words.next().unwrap();
            }
        }
        Ok(values)
    }
}

fn font_param_block_present(bitmap: &[u8], index: usize) -> bool {
    bitmap[index / 8] & (1 << (index % 8)) != 0
}

fn write_font_param_words(out: &mut Vec<u8>, values: &[i32]) {
    #[cfg(target_endian = "little")]
    out.extend_from_slice(bytemuck::cast_slice(values));
    #[cfg(target_endian = "big")]
    for word in values {
        out.extend_from_slice(&word.to_le_bytes());
    }
}

fn font_param_words(bytes: &[u8]) -> impl Iterator<Item = i32> + '_ {
    bytes
        .chunks_exact(4)
        .map(|bytes| i32::from_le_bytes(bytes.try_into().unwrap()))
}

/// A typed handle to one runtime code table.  pdfTeX stores the table in
/// `pdf_mem` and keeps a raw `pdf_font_*_base` index per font; expanded fonts
/// alias their base font's index (`copy_expand_params`, `pdftex.web:17469`).
/// Keeping the same indirection here makes that future aliasing explicit
/// without pretending expansion exists today.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FontCodeId(u32);

#[derive(Clone, Debug, PartialEq, Eq)]
struct FontCodeTable {
    lp: [i16; 256],
    rp: [i16; 256],
    ef: [i16; 256],
}

impl Default for FontCodeTable {
    fn default() -> FontCodeTable {
        FontCodeTable {
            lp: [0; 256],
            rp: [0; 256],
            ef: [1000; 256],
        }
    }
}

/// Runtime per-font lp/rp/ef code tables.
///
/// pdfTeX's `pdf_mem` blocks are format bytes, but `pdf_font_lp_base` and
/// friends are plain C arrays that `store_fmt_file` does not dump.  A loaded
/// format therefore observes the getter defaults even when the dumped
/// `pdf_mem` happens to contain old words.  This store reproduces that public
/// behaviour: it is runtime-only and is cleared by `load_format`, while
/// assignments inside one process deliberately ignore grouping and `\global`
/// like the source arrays.
#[derive(Default)]
#[derive(Clone)]
pub struct FontCodeStore {
    tables: Vec<FontCodeTable>,
    bindings: Vec<Option<FontCodeId>>,
}

impl FontCodeStore {
    /// pdfTeX `get_lp_code`: zero when no table is bound.
    pub fn lp(&self, font: FontId, c: u8) -> i16 {
        self.bound(font).map_or(0, |t| t.lp[c as usize])
    }

    /// pdfTeX `get_rp_code`.
    pub fn rp(&self, font: FontId, c: u8) -> i16 {
        self.bound(font).map_or(0, |t| t.rp[c as usize])
    }

    /// pdfTeX `get_ef_code`: 1000 when no table is bound.
    pub fn ef(&self, font: FontId, c: u8) -> i16 {
        self.bound(font).map_or(1000, |t| t.ef[c as usize])
    }

    /// pdfTeX `set_lp_code` (`pdftex.web:17279`): lazily allocate a table
    /// and clamp to `[-1000,1000]`.
    pub fn set_lp(&mut self, font: FontId, c: u8, value: i32) {
        self.table_mut(font).lp[c as usize] = fix_int(value, -1000, 1000);
    }

    /// pdfTeX `set_rp_code`: clamp to `[-1000,1000]`.
    pub fn set_rp(&mut self, font: FontId, c: u8, value: i32) {
        self.table_mut(font).rp[c as usize] = fix_int(value, -1000, 1000);
    }

    /// pdfTeX `set_ef_code` (`pdftex.web:17292`): clamp to `[0,1000]`.
    pub fn set_ef(&mut self, font: FontId, c: u8, value: i32) {
        self.table_mut(font).ef[c as usize] = fix_int(value, 0, 1000);
    }

    /// Format load (`load_fmt_file`) does not restore the per-font base
    /// bindings, so every public query sees its unset default afterwards.
    pub fn reset(&mut self) {
        self.tables.clear();
        self.bindings.clear();
    }

    /// True only for the post-`Vm::new` shape: no code table has been
    /// allocated and no font is bound.  The experimental checkpoint profile
    /// asserts this instead of serializing `pdf_font_*_base`.
    pub(crate) fn is_unbound(&self) -> bool {
        self.tables.is_empty() && self.bindings.is_empty()
    }

    /// `init_font_base` for an unbound font: lazily allocate the 0/0/1000
    /// defaults.  `copy_expand_params` calls this on the base font before
    /// aliasing an expanded font.
    pub fn ensure(&mut self, font: FontId) -> FontCodeId {
        let index = font.0 as usize;
        if self.bindings.len() <= index {
            self.bindings.resize(index + 1, None);
        }
        match self.bindings[index] {
            Some(id) => id,
            None => {
                let id = FontCodeId(self.tables.len() as u32);
                self.tables.push(FontCodeTable::default());
                self.bindings[index] = Some(id);
                id
            }
        }
    }

    /// Bind `font` to an already allocated table (`copy_expand_params`'s
    /// `pdf_font_ef_base[k] := pdf_font_ef_base[f]`).  Any previous binding
    /// is replaced exactly like the source's raw index assignment.
    pub fn bind(&mut self, font: FontId, id: FontCodeId) {
        let index = font.0 as usize;
        if self.bindings.len() <= index {
            self.bindings.resize(index + 1, None);
        }
        self.bindings[index] = Some(id);
    }

    fn bound(&self, font: FontId) -> Option<&FontCodeTable> {
        let id = (*self.bindings.get(font.0 as usize)?)?;
        self.tables.get(id.0 as usize)
    }

    fn table_mut(&mut self, font: FontId) -> &mut FontCodeTable {
        let index = font.0 as usize;
        if self.bindings.len() <= index {
            self.bindings.resize(index + 1, None);
        }
        let id = match self.bindings[index] {
            Some(id) => id,
            None => {
                let id = FontCodeId(self.tables.len() as u32);
                self.tables.push(FontCodeTable::default());
                self.bindings[index] = Some(id);
                id
            }
        };
        &mut self.tables[id.0 as usize]
    }
}

/// pdfTeX `fix_int` (`pdftex.web:15443`): saturate a scanned integer.
fn fix_int(value: i32, min: i32, max: i32) -> i16 {
    value.clamp(min, max) as i16
}

/// `non_char`: a character code that cannot match a real character (§575).
pub const NON_CHAR: u16 = 256;

/// `font_max`/`font_mem_size` (§406) from the pinned pdfTeX 1.40.29
/// configuration (`$TEXMFDIST/web2c/texmf.cnf`: 9000 and 8000000 words).
/// The null font occupies slot 0.  Automatic expansion consumes a real slot
/// and only its new width/italic/kern words, exactly as `auto_expand_font`
/// does (`pdftex.web:17411-17463`).
pub const FONT_MAX: usize = 9_000;
pub const FONT_MEM_SIZE: usize = 8_000_000;

/// `no_tag` .. `ext_tag` in a character's `char_info_word` (§571).
pub const NO_TAG: u8 = 0;
pub const LIG_TAG: u8 = 1;
pub const LIST_TAG: u8 = 2;
pub const EXT_TAG: u8 = 3;
/// `kern_flag`/`stop_flag` (`tex.web` §571): a kern instruction has
/// `op_byte>=kern_flag`; `skip_byte>=stop_flag` ends the scan.
const KERN_FLAG: u8 = 128;
const STOP_FLAG: u8 = 128;

/// One `char_info_word` (§571): three table indices and the tag/remainder.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct CharInfo {
    pub width_index: u8,
    pub height_index: u8,
    pub depth_index: u8,
    pub italic_index: u8,
    pub tag: u8,
    pub remainder: u8,
}

impl CharInfo {
    /// `char_exists` (§571): a character exists iff its width index is nonzero.
    #[inline]
    pub fn exists(&self) -> bool {
        self.width_index != 0
    }
}

/// Persistent `char_base[f]` identity (`pdftex.web:12939`, `17435`,
/// `33119`, `33150`).
///
/// pdfTeX points `char_base[f]` into the shared `font_info` array.
/// `auto_expand_font` assigns `char_base[k] := char_base[f]`, so the
/// synthesized variant observes every `\tagcode`/`set_no_ligatures` write to
/// the base's character-info words, while a real TFM (`read_font_info`) gets
/// a fresh block.  `store_fmt_file` dumps the raw `char_base` offsets, so the
/// identity survives dump/load even though the runtime expansion arrays do
/// not.  The store below keeps that identity explicit instead of inferring
/// it from equal names, values or runtime flags: [`Clone`] is a deep copy and
/// only [`CharInfoStore::shared`] creates an alias.
#[derive(Debug)]
pub struct CharInfoStore {
    entries: Rc<RefCell<Vec<CharInfo>>>,
}

impl CharInfoStore {
    pub fn new(entries: Vec<CharInfo>) -> CharInfoStore {
        CharInfoStore {
            entries: Rc::new(RefCell::new(entries)),
        }
    }

    /// The one explicit way to create a source `char_base` alias.  Ordinary
    /// `clone()` deep-copies the words, so a fresh TFM stays independent.
    pub fn shared(&self) -> CharInfoStore {
        CharInfoStore {
            entries: Rc::clone(&self.entries),
        }
    }

    /// Process-local identity used only while capturing a format.  It is
    /// never serialized; the format stores explicit owner indices instead.
    pub(crate) fn identity(&self) -> usize {
        Rc::as_ptr(&self.entries) as *const () as usize
    }

    #[inline]
    pub fn get(&self, c: u8) -> CharInfo {
        self.entries.borrow()[c as usize]
    }

    #[inline]
    pub fn set(&self, c: u8, value: CharInfo) {
        self.entries.borrow_mut()[c as usize] = value;
    }

    #[inline]
    pub fn with_mut<R>(&self, c: u8, f: impl FnOnce(&mut CharInfo) -> R) -> R {
        f(&mut self.entries.borrow_mut()[c as usize])
    }

    #[inline]
    pub fn len(&self) -> usize {
        self.entries.borrow().len()
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

impl Default for CharInfoStore {
    fn default() -> CharInfoStore {
        CharInfoStore::new(vec![CharInfo::default(); 256])
    }
}

impl From<Vec<CharInfo>> for CharInfoStore {
    fn from(entries: Vec<CharInfo>) -> CharInfoStore {
        CharInfoStore::new(entries)
    }
}

/// Default `Clone` is a deep copy: a source `char_base` alias must be
/// requested through [`CharInfoStore::shared`].
impl Clone for CharInfoStore {
    fn clone(&self) -> CharInfoStore {
        CharInfoStore::new(self.entries.borrow().clone())
    }
}

impl PartialEq for CharInfoStore {
    fn eq(&self, other: &CharInfoStore) -> bool {
        *self.entries.borrow() == *other.entries.borrow()
    }
}

impl Eq for CharInfoStore {}

impl serde::Serialize for CharInfoStore {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.entries.borrow().serialize(serializer)
    }
}

impl<'de> serde::Deserialize<'de> for CharInfoStore {
    fn deserialize<D: serde::Deserializer<'de>>(
        deserializer: D,
    ) -> Result<CharInfoStore, D::Error> {
        let entries = Vec::<CharInfo>::deserialize(deserializer)?;
        Ok(CharInfoStore::new(entries))
    }
}

/// One four-byte ligature/kern instruction (§571).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct LigKern {
    pub skip_byte: u8,
    pub next_char: u8,
    pub op_byte: u8,
    pub remainder: u8,
}

impl LigKern {
    /// §571: a kern step (`op_byte>=128`) names
    /// `kern[256*(op_byte-128)+remainder]`.  TeX's `char_kern` macro
    /// includes the `kern_base_offset`, which cancels `kern_flag*256`
    /// in `kern_base`; relative to the `kern` table the index starts at 0.
    pub fn kern_index(self) -> Option<usize> {
        if self.op_byte >= 128 {
            Some(256 * (self.op_byte as usize - 128) + self.remainder as usize)
        } else {
            None
        }
    }

    /// §571: if the first instruction of a character's program has
    /// `skip_byte>128`, the program begins at `256*op_byte+remainder`
    /// relative to the `lig_kern` array.
    pub fn restart_index(self) -> Option<usize> {
        if self.skip_byte > 128 {
            Some(256 * self.op_byte as usize + self.remainder as usize)
        } else {
            None
        }
    }
}

/// One extensible-character recipe (§571).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Exten {
    pub top: u8,
    pub middle: u8,
    pub bottom: u8,
    pub repeat: u8,
}

/// All metric data for one internal font (`tex.web` §552-575).
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct FontInfo {
    /// `font_name`: the file name as scanned (without area or extension).
    pub name: String,
    /// `font_area`: the area part as scanned.
    pub area: String,
    /// `font_id_text`: the user identifier most recently used for this font.
    pub id_text: String,
    /// `font_check`.
    pub check_sum: u32,
    /// `font_size`: the `at` size in scaled points.
    pub size: i32,
    /// `font_dsize`: the design size in scaled points.
    pub design_size: i32,
    /// `font_bc` and `font_ec`.
    pub bc: u8,
    pub ec: u8,
    pub widths: Vec<i32>,
    pub heights: Vec<i32>,
    pub depths: Vec<i32>,
    pub italics: Vec<i32>,
    /// `char_info` indexed by character code.  The store carries the source
    /// `char_base` identity: `auto_expand_font` explicitly shares its base's
    /// store, while a real TFM receives an independent one.
    pub char_info: CharInfoStore,
    /// `lig_kern`: `nl` four-byte instructions.
    pub lig_kern: Vec<LigKern>,
    /// The `kern` table of scaled values.
    pub kern: Vec<i32>,
    /// `exten`: `ne` extensible-character recipes.
    pub exten: Vec<Exten>,
    /// `param_base[f]`: the persistent mutable parameter table.  This is the
    /// source's dumped `param_base` identity, deliberately separate from the
    /// non-dumped `pdf_font_blink`/`auto_expand` runtime state.
    pub param_table: FontParamTableId,
    /// `font_params[f]`: how many parameters this particular font exposes
    /// for `\fontdimen` bounds checks.  Aliases share values but keep the
    /// source's per-font count (an extension of the last font does not raise
    /// an earlier alias's advertised count).
    pub param_count: usize,
    /// `font_glue[f]`: the lazily built interword glue specification.
    /// `None` is the source's `null` pointer.  The cache belongs to this
    /// exact font, not to its (possibly shared) `param_base` table; a write
    /// to parameter 2, 3 or 4 through one font clears only that font's
    /// entry (`pdftex.web:13499-13504`).  pdfTeX also dumps and undumps this
    /// pointer (`pdftex.web:33128`, `33159`), so it is part of the
    /// serialized font record.
    pub font_glue: Option<GlueSpec>,
    pub hyphen_char: i32,
    pub skew_char: i32,
    /// `font_bchar` (`NON_CHAR` when there is none).
    pub bchar: u16,
    /// `font_false_bchar`: `bchar` if it does not exist, else `NON_CHAR`.
    pub false_bchar: u16,
    /// `bchar_label`, an index into `lig_kern`.
    pub bchar_label: Option<usize>,
    /// Words this font occupies in TeX's `font_info` (§564), for the
    /// `Not enough room left` check.
    pub words: usize,
}

impl FontInfo {
    /// The null font (§552): no characters, seven zero parameters.
    pub fn null() -> FontInfo {
        FontInfo {
            name: "nullfont".to_string(),
            area: String::new(),
            id_text: "nullfont".to_string(),
            check_sum: 0,
            size: 0,
            design_size: 0,
            bc: 1,
            ec: 0,
            widths: Vec::new(),
            heights: Vec::new(),
            depths: Vec::new(),
            italics: Vec::new(),
            char_info: CharInfoStore::default(),
            lig_kern: Vec::new(),
            kern: Vec::new(),
            exten: Vec::new(),
            param_table: FontParamTableId::UNASSIGNED,
            param_count: 7,
            font_glue: None,
            hyphen_char: b'-' as i32,
            skew_char: -1,
            bchar: NON_CHAR,
            false_bchar: NON_CHAR,
            bchar_label: None,
            words: 7,
        }
    }

    #[inline]
    pub fn char_info(&self, c: u8) -> CharInfo {
        self.char_info.get(c)
    }

    /// `char_exists`: within `[bc, ec]` and with a nonzero width index.
    #[inline]
    pub fn char_exists(&self, c: u8) -> bool {
        self.bc <= c && c <= self.ec && self.char_info(c).exists()
    }

    /// The width of character `c`, or 0 when it does not exist.
    #[inline]
    pub fn char_width(&self, c: u8) -> i32 {
        if self.bc <= c && c <= self.ec {
            let info = self.char_info(c);
            if info.exists() {
                return self.widths[info.width_index as usize];
            }
        }
        0
    }

    #[inline]
    pub fn char_height(&self, c: u8) -> i32 {
        if self.bc <= c && c <= self.ec {
            let info = self.char_info(c);
            if info.exists() {
                return self.heights[info.height_index as usize];
            }
        }
        0
    }

    #[inline]
    pub fn char_depth(&self, c: u8) -> i32 {
        if self.bc <= c && c <= self.ec {
            let info = self.char_info(c);
            if info.exists() {
                return self.depths[info.depth_index as usize];
            }
        }
        0
    }

    #[inline]
    pub fn char_italic(&self, c: u8) -> i32 {
        if self.bc <= c && c <= self.ec {
            let info = self.char_info(c);
            if info.exists() {
                return self.italics[info.italic_index as usize];
            }
        }
        0
    }

    /// pdfTeX `get_tag_code` (`pdftex.web:13455-13471`): 1 for a ligature,
    /// 2 for a kern/list step, 4 for an extensible recipe, 0 for any other
    /// existing character, and -1 outside `[bc,ec]` or when the character
    /// does not exist.
    pub fn get_tag_code(&self, c: u8) -> i32 {
        if !self.char_exists(c) {
            return -1;
        }
        match self.char_info(c).tag {
            LIG_TAG => 1,
            LIST_TAG => 2,
            EXT_TAG => 4,
            _ => 0,
        }
    }

    /// pdfTeX `set_tag_code` (`pdftex.web:17234-17260`): `abs(fix_int(i,-7,0))`
    /// is a mask; 4/2/1 clear the extensible/list/ligature tag.  Positive and
    /// zero values are no-ops.  The mutation is a direct `char_info` write:
    /// it ignores grouping and `\global`, like the source's packed word.
    pub fn set_tag_code(&mut self, c: u8, i: i32) {
        if !self.char_exists(c) {
            return;
        }
        let mut fixed = i.clamp(-7, 0).abs();
        self.char_info.with_mut(c, |info| {
            if fixed >= 4 {
                if info.tag == EXT_TAG {
                    info.tag = NO_TAG;
                }
                fixed -= 4;
            }
            if fixed >= 2 {
                if info.tag == LIST_TAG {
                    info.tag = NO_TAG;
                }
                fixed -= 2;
            }
            if fixed >= 1 && info.tag == LIG_TAG {
                info.tag = NO_TAG;
            }
        });
    }

    /// pdfTeX `set_no_ligatures` (`pdftex.web:17256-17265`): clear the
    /// ligature tag of every existing character in `[bc,ec]`.
    pub fn set_no_ligatures(&mut self) {
        for c in self.bc..=self.ec {
            self.char_info.with_mut(c, |info| {
                if info.exists() && info.tag == LIG_TAG {
                    info.tag = NO_TAG;
                }
            });
        }
    }

    /// pdfTeX `get_kern` (`pdftex.web:20726`): the explicit kern between two
    /// characters in this font's ligature/kern program, or zero when the
    /// program has no matching kern step.  Ligature instructions are not
    /// returned; only `op_byte>=kern_flag` steps count.
    pub fn get_kern(&self, left: u8, right: u8) -> i32 {
        let info = self.char_info(left);
        if info.tag != LIG_TAG {
            return 0;
        }
        let mut k = info.remainder as usize;
        let Some(first) = self.lig_kern.get(k) else {
            return 0;
        };
        if first.skip_byte > STOP_FLAG {
            k = 256 * first.op_byte as usize + first.remainder as usize;
        }
        loop {
            let Some(inst) = self.lig_kern.get(k) else {
                return 0;
            };
            if inst.next_char == right && inst.skip_byte <= STOP_FLAG && inst.op_byte >= KERN_FLAG {
                return inst
                    .kern_index()
                    .and_then(|index| self.kern.get(index))
                    .copied()
                    .unwrap_or(0);
            }
            if inst.skip_byte == 0 {
                k += 1;
            } else if inst.skip_byte >= STOP_FLAG {
                return 0;
            } else {
                k += inst.skip_byte as usize + 1;
            }
        }
    }
}

/// Why `read_font_info` could not produce a font.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TfmError {
    /// The file could not be opened (`file_opened` false).
    NotFound,
    /// The file opened but failed a consistency check.
    BadMetric,
}

impl TfmError {
    pub fn message(self) -> &'static str {
        match self {
            TfmError::NotFound => " not loadable: Metric (TFM) file not found",
            TfmError::BadMetric => " not loadable: Bad metric (TFM) file",
        }
    }
}

struct Reader<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    fn new(data: &'a [u8]) -> Reader<'a> {
        Reader { data, pos: 0 }
    }

    fn byte(&mut self) -> Option<u8> {
        let b = *self.data.get(self.pos)?;
        self.pos += 1;
        Some(b)
    }

    /// `read_sixteen` (§568): the first byte must be at most 127.
    fn sixteen(&mut self) -> Option<u16> {
        let a = self.byte()?;
        if a > 127 {
            return None;
        }
        let b = self.byte()?;
        Some((a as u16) << 8 | b as u16)
    }

    fn word(&mut self) -> Option<[u8; 4]> {
        let p = self.pos;
        let bytes = self.data.get(p..p + 4)?;
        self.pos += 4;
        Some([bytes[0], bytes[1], bytes[2], bytes[3]])
    }

    fn skip_words(&mut self, n: usize) -> Option<()> {
        let p = self.pos;
        self.data.get(p..p + 4 * n)?;
        self.pos += 4 * n;
        Some(())
    }
}

/// `xn_over_d` (§107): the scaled-size ratio used by `read_font_info`.
fn xn_over_d(x: i64, y: i64, z: i64) -> i64 {
    if z == 0 {
        return i32::MAX as i64;
    }
    x * y / z
}

/// `store_scaled` (§571): multiply a TFM fix_word by the scaled size `z`.
fn store_scaled(bytes: [u8; 4], z: i32) -> Option<i32> {
    let [a, b, c, d] = bytes;
    let mut zz = z as i64;
    let mut alpha: i64 = 16;
    while zz >= 0x4000_0000 {
        zz /= 2;
        alpha += alpha;
    }
    let beta = 256 / alpha;
    let sw = ((((d as i64 * zz) / 256 + c as i64 * zz) / 256 + b as i64 * zz) / beta) as i32;
    match a {
        0 => Some(sw),
        255 => Some(sw - (alpha * zz) as i32),
        _ => None,
    }
}

/// Read one fix_word (§571) into a scaled value.
fn read_scaled(r: &mut Reader, z: i32) -> Option<i32> {
    store_scaled(r.word()?, z)
}

fn read_table(r: &mut Reader, z: i32, n: usize) -> Result<Vec<i32>, TfmError> {
    let mut v = Vec::with_capacity(n);
    for _ in 0..n {
        v.push(read_scaled(r, z).ok_or(TfmError::BadMetric)?);
    }
    Ok(v)
}

/// A freshly parsed TFM that has not acquired a persistent parameter table
/// yet.  The VM installs it through `State::install_parsed_font`, which
/// allocates an independent [`FontParamTable`]; only automatic expansion
/// shares a table.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParsedFont {
    pub info: FontInfo,
    pub params: Vec<i32>,
}

/// `read_font_info` (§560-575) for an already opened file's bytes.
///
/// `s` follows TeX's convention: nonnegative is an explicit `at` size,
/// negative is the negative of a `scaled` magnification (`-1000` = normal).
pub fn parse_tfm(data: &[u8], nom: &str, aire: &str, s: i32) -> Result<ParsedFont, TfmError> {
    let bad = TfmError::BadMetric;
    let mut r = Reader::new(data);

    // §563: size fields.
    let lf = r.sixteen().ok_or(bad)? as usize;
    let lh = r.sixteen().ok_or(bad)? as usize;
    let mut bc = r.sixteen().ok_or(bad)?;
    let mut ec = r.sixteen().ok_or(bad)?;
    if bc > ec + 1 || ec > 255 {
        return Err(bad);
    }
    if bc > 255 {
        // bc=256, ec=255: a font with no characters.
        bc = 1;
        ec = 0;
    }
    let nw = r.sixteen().ok_or(bad)? as usize;
    let nh = r.sixteen().ok_or(bad)? as usize;
    let nd = r.sixteen().ok_or(bad)? as usize;
    let ni = r.sixteen().ok_or(bad)? as usize;
    let nl = r.sixteen().ok_or(bad)? as usize;
    let nk = r.sixteen().ok_or(bad)? as usize;
    let ne = r.sixteen().ok_or(bad)? as usize;
    let np = r.sixteen().ok_or(bad)? as usize;
    let expected = 6 + lh + (ec as usize - bc as usize + 1) + nw + nh + nd + ni + nl + nk + ne + np;
    if lf != expected {
        return Err(bad);
    }
    if nw == 0 || nh == 0 || nd == 0 || ni == 0 {
        return Err(bad);
    }
    if data.len() < lf * 4 {
        return Err(bad);
    }

    // §565: header.  `read_sixteen` rejects a negative design size.
    if lh < 2 {
        return Err(bad);
    }
    let check_word = r.word().ok_or(bad)?;
    let check_sum = u32::from_be_bytes(check_word);
    let design_raw = r.word().ok_or(bad)?;
    if design_raw[0] > 127 {
        return Err(bad);
    }
    let design_size = (u32::from_be_bytes(design_raw) >> 4) as i32;
    if design_size < 65536 {
        return Err(bad);
    }
    r.skip_words(lh - 2).ok_or(bad)?;

    // §566-567: character data, including the charlist cycle check.
    let mut char_info = vec![CharInfo::default(); 256];
    let bc_u = bc as u8;
    let ec_u = ec as u8;
    for c in bc_u..=ec_u {
        let word = r.word().ok_or(bad)?;
        let [a, b, cbyte, d] = word;
        let height = b >> 4;
        let depth = b & 15;
        let italic = cbyte >> 2;
        let tag = cbyte & 3;
        if a as usize >= nw
            || height as usize >= nh
            || depth as usize >= nd
            || italic as usize >= ni
        {
            return Err(bad);
        }
        match tag {
            LIG_TAG => {
                if d as usize >= nl {
                    return Err(bad);
                }
            }
            EXT_TAG => {
                if d as usize >= ne {
                    return Err(bad);
                }
            }
            LIST_TAG => {
                // §567: detect a cycle when processing its largest code.
                let mut q = d;
                if q < bc_u || q > ec_u {
                    return Err(bad);
                }
                while q < c {
                    let next = char_info[q as usize];
                    if next.tag != LIST_TAG {
                        break;
                    }
                    q = next.remainder;
                    if q < bc_u || q > ec_u {
                        return Err(bad);
                    }
                }
                if q == c {
                    return Err(bad);
                }
            }
            _ => {}
        }
        char_info[c as usize] = CharInfo {
            width_index: a,
            height_index: height,
            depth_index: depth,
            italic_index: italic,
            tag,
            remainder: d,
        };
    }

    // §568-570: box dimensions, scaled by `z`.
    let mut z = design_size;
    if s != -1000 {
        z = if s >= 0 {
            s
        } else {
            xn_over_d(design_size as i64, -s as i64, 1000) as i32
        };
    }
    let widths = read_table(&mut r, z, nw)?;
    let heights = read_table(&mut r, z, nh)?;
    let depths = read_table(&mut r, z, nd)?;
    let italics = read_table(&mut r, z, ni)?;
    if widths[0] != 0 || heights[0] != 0 || depths[0] != 0 || italics[0] != 0 {
        return Err(bad);
    }

    // §571: ligature/kern program.
    let mut lig_kern = Vec::with_capacity(nl);
    let mut bchar: u16 = NON_CHAR;
    let mut bch_label: Option<usize> = None;
    let mut last_skip = 0u8;
    let mut last_op = 0u8;
    let mut last_rem = 0u8;
    for k in 0..nl {
        let [a, b, c, d] = r.word().ok_or(bad)?;
        last_skip = a;
        last_op = c;
        last_rem = d;
        if a > 128 {
            if 256 * c as usize + d as usize >= nl {
                return Err(bad);
            }
            if a == 255 && k == 0 {
                bchar = b as u16;
            }
        } else {
            if b as u16 != bchar {
                check_existence(&char_info, bc_u, ec_u, b)?;
            }
            if c < 128 {
                check_existence(&char_info, bc_u, ec_u, d)?;
            } else if 256 * (c as usize - 128) + d as usize >= nk {
                return Err(bad);
            }
            if a < 128 && k + a as usize + 1 >= nl {
                return Err(bad);
            }
        }
        lig_kern.push(LigKern {
            skip_byte: a,
            next_char: b,
            op_byte: c,
            remainder: d,
        });
    }
    if nl > 0 && last_skip == 255 {
        bch_label = Some(256 * last_op as usize + last_rem as usize);
    }
    let kern = read_table(&mut r, z, nk)?;

    // §572: extensible character recipes.
    let mut exten = Vec::with_capacity(ne);
    for _ in 0..ne {
        let [a, b, c, d] = r.word().ok_or(bad)?;
        if a != 0 {
            check_existence(&char_info, bc_u, ec_u, a)?;
        }
        if b != 0 {
            check_existence(&char_info, bc_u, ec_u, b)?;
        }
        if c != 0 {
            check_existence(&char_info, bc_u, ec_u, c)?;
        }
        check_existence(&char_info, bc_u, ec_u, d)?;
        exten.push(Exten {
            top: a,
            middle: b,
            bottom: c,
            repeat: d,
        });
    }

    // §573: font parameters.  The slant is a pure number; the rest are
    // fix_words scaled by the size.
    let mut params = Vec::with_capacity(np.max(7));
    for k in 0..np {
        if k == 0 {
            let raw = r.word().ok_or(bad)?;
            params.push((i32::from_be_bytes(raw)) >> 4);
        } else {
            params.push(read_scaled(&mut r, z).ok_or(bad)?);
        }
    }
    while params.len() < 7 {
        params.push(0);
    }
    if r.pos > data.len() {
        return Err(bad);
    }

    // §575: final adjustments.
    let false_bchar = if bchar <= ec_u as u16 && bchar >= bc_u as u16 {
        if char_info[bchar as usize].exists() {
            NON_CHAR
        } else {
            bchar
        }
    } else {
        bchar
    };
    let bchar_label = bch_label.filter(|&label| label < nl);
    let words = (ec as usize - bc as usize + 1) + nw + nh + nd + ni + nl + nk + ne + params.len();

    let param_count = params.len();
    Ok(ParsedFont {
        info: FontInfo {
            name: nom.to_string(),
            area: aire.to_string(),
            id_text: nom.to_string(),
            check_sum,
            size: z,
            design_size,
            bc: bc_u,
            ec: ec_u,
            widths,
            heights,
            depths,
            italics,
            char_info: CharInfoStore::new(char_info),
            lig_kern,
            kern,
            exten,
            param_table: FontParamTableId::UNASSIGNED,
            param_count,
            font_glue: None,
            hyphen_char: 0,
            skew_char: 0,
            bchar,
            false_bchar,
            bchar_label,
            words,
        },
        params,
    })
}

fn check_existence(char_info: &[CharInfo], bc: u8, ec: u8, c: u8) -> Result<(), TfmError> {
    if c < bc || c > ec || !char_info[c as usize].exists() {
        return Err(TfmError::BadMetric);
    }
    Ok(())
}

/// `read_font_info` (§560): open §568's `.tfm` through the host lookup and
/// parse it.
pub fn read_font_info(nom: &str, aire: &str, s: i32) -> Result<ParsedFont, TfmError> {
    let mut full = String::with_capacity(aire.len() + nom.len() + 4);
    full.push_str(aire);
    full.push_str(nom);
    full.push_str(".tfm");
    let Some((path, _display)) = Host::find_file(&full, pdflatex_rs_kpse::Format::Tfm) else {
        return Err(TfmError::NotFound);
    };
    let data = Host::read_file(&path).ok_or(TfmError::NotFound)?;
    parse_tfm(&data, nom, aire, s)
}

/// Session/native seam for the TFM read.  The native path delegates to the
/// static resolver exactly as before; an attempt consults its file view.
pub(crate) fn read_font_info_io(
    host: &mut Host,
    nom: &str,
    aire: &str,
    s: i32,
) -> Result<ParsedFont, TfmError> {
    let mut full = String::with_capacity(aire.len() + nom.len() + 4);
    full.push_str(aire);
    full.push_str(nom);
    full.push_str(".tfm");
    let Some((path, _display)) = host.find_file_io(&full, pdflatex_rs_kpse::Format::Tfm) else {
        return Err(TfmError::NotFound);
    };
    let data = host
        .read_file_io(&path, crate::session::ReadMode::Whole)
        .ok_or(TfmError::NotFound)?;
    parse_tfm(&data, nom, aire, s)
}

/// pdfTeX `vf_replace_z` (`pdftex.web:17703-17710`): scale a four-byte
/// fix_word for the synthetic letterspacing packets.  The loop threshold is
/// octal `@'40000000` = 2^23, and it mutates `vf_z` itself.
fn vf_replace_z(size: i32) -> (i32, i32, i32) {
    let mut z = size;
    let mut alpha: i32 = 16;
    while z >= 0o40_000_000 {
        z /= 2;
        alpha += alpha;
    }
    let beta = 256 / alpha;
    (z, alpha * z, beta)
}

/// Encode the half-tracking shift of `letter_space_font`
/// (`pdftex.web:17779-17805`) as the four bytes after a `RIGHT4`.
fn letterspace_shift(w: i32, size: i32) -> [u8; 4] {
    if size <= 0 {
        // A real font always has a positive size; the null-font error path
        // never reaches packet construction.
        return [0; 4];
    }
    let (z, alpha, beta) = vf_replace_z(size);
    let mut w = w as i64;
    let b0 = if w >= 0 {
        0
    } else {
        w += alpha as i64;
        255
    };
    let mut r = w * beta as i64;
    let b1 = (r / z as i64) as u8;
    r %= z as i64;
    let b2 = if r == 0 {
        0
    } else {
        r *= 256;
        let q = (r / z as i64) as u8;
        r %= z as i64;
        q
    };
    let b3 = if r == 0 {
        0
    } else {
        r *= 256;
        (r / z as i64) as u8
    };
    [b0, b1, b2, b3]
}

/// Build the `right4(w), char(c), right4(w)` packet for every `c` in
/// `bc..=ec` (`pdftex.web:17806-17817`).
fn letterspace_packets(
    info: &FontInfo,
    base_quad: i32,
    e: i32,
    size: i32,
) -> HashMap<u8, Rc<[u8]>> {
    let shift = letterspace_shift(round_xn_over_d(base_quad, e, 2000), size);
    let mut packets = HashMap::with_capacity(info.ec as usize + 1);
    for c in info.bc..=info.ec {
        let mut packet = Vec::with_capacity(12);
        packet.push(vf::RIGHT4);
        packet.extend_from_slice(&shift);
        if c < vf::SET1 {
            packet.push(c);
        } else {
            packet.push(vf::SET1);
            packet.push(c);
        }
        packet.push(vf::RIGHT4);
        packet.extend_from_slice(&shift);
        packets.insert(c, Rc::from(packet.into_boxed_slice()));
    }
    packets
}

impl State {
    /// Allocate a persistent parameter table, returning its typed handle.
    /// A newly read real TFM and the null font use this; automatic expansion
    /// deliberately reuses its base's existing handle instead.
    pub fn alloc_font_param_table(&mut self, values: Vec<i32>) -> FontParamTableId {
        let id = FontParamTableId(self.font_param_tables.len() as u32);
        self.font_param_tables.push(FontParamTable { values });
        id
    }

    /// Install a parsed TFM with an independent parameter table, exactly as
    /// `read_font_info` allocates a fresh `param_base` block for a real font.
    pub fn install_parsed_font(&mut self, parsed: ParsedFont) -> FontId {
        let mut info = parsed.info;
        info.param_table = self.alloc_font_param_table(parsed.params);
        info.param_count = self.font_param_tables[info.param_table.index()]
            .values
            .len();
        // `read_font_info` ends with `font_glue[f]:=null` (`13431`): a real
        // TFM never inherits a caller-supplied cache.
        info.font_glue = None;
        let id = FontId(self.fonts.len() as u32);
        self.fonts.push(info);
        id
    }

    /// The parameter words named by `font`'s persistent `param_base`.
    #[inline]
    pub fn font_param_values(&self, font: FontId) -> Option<&[i32]> {
        let table = self.fonts.get(font.0 as usize)?.param_table;
        self.font_param_tables
            .get(table.index())
            .map(|table| table.values.as_slice())
    }
}

impl crate::Vm {
    /// The internal font record for `id` (slot 0 is the null font, §552).
    #[inline]
    pub fn font(&self, id: FontId) -> &FontInfo {
        &self.fonts[id.0 as usize]
    }

    #[inline]
    pub fn font_mut(&mut self, id: FontId) -> &mut FontInfo {
        &mut self.fonts[id.0 as usize]
    }

    /// `font_ptr` (§552): the most recently loaded font, or `nullfont`.
    #[inline]
    pub fn font_ptr(&self) -> FontId {
        FontId((self.fonts.len() - 1) as u32)
    }

    /// The scaled value of a font parameter, if it exists.
    pub fn font_param(&self, id: FontId, n: i32) -> Option<i32> {
        if n <= 0 {
            return None;
        }
        self.font_param_values(id)?.get(n as usize - 1).copied()
    }

    /// `@<Find the glue specification...@>` (`pdftex.web:29102-29109`).
    ///
    /// The first interword space for a font copies parameters 2, 3 and 4
    /// from its `param_base` table into a per-font cache; later spaces reuse
    /// the cache even when another font sharing that table changes the
    /// values.  Only [`Self::find_font_dimen`]'s `writing` path clears the
    /// entry, and only for the font named in the assignment.
    pub(crate) fn interword_font_glue(&mut self, font: FontId) -> GlueSpec {
        if let Some(glue) = self.fonts[font.0 as usize].font_glue {
            return glue;
        }
        let p = |n: usize| self.font_param(font, n as i32).unwrap_or(0);
        let glue = GlueSpec {
            width: p(2),
            stretch: p(3),
            shrink: p(4),
            stretch_order: 0,
            shrink_order: 0,
            // A font-backed interword glue is a fresh specification, never
            // the shared `zero_glue` (`new_spec(zero_glue)`).
            shared_zero: false,
        };
        self.fonts[font.0 as usize].font_glue = Some(glue);
        glue
    }

    /// §455: one em of the current font (a zero parameter never occurs in a
    /// real TFM; the null font has none).
    pub fn quad(&self) -> i32 {
        self.font_param(self.eqtb.cur_font(), 6).unwrap_or(0)
    }

    /// §455: one ex of the current font.
    pub fn x_height(&self) -> i32 {
        self.font_param(self.eqtb.cur_font(), 5).unwrap_or(0)
    }
}

impl crate::Vm {
    // ---------------------------------------------------------------
    // Font identifiers (§575) and `\font` loading (§1253-1258).
    // ---------------------------------------------------------------

    /// `scan_font_ident` (§575).  Sets `cur_val` to the font identifier.
    pub fn scan_font_ident(&mut self) {
        loop {
            self.get_x_token();
            if self.cur_cmd != SPACER {
                break;
            }
        }
        let f = match self.cur_cmd {
            DEF_FONT => self.eqtb.cur_font(),
            SET_FONT => match self.current_payload() {
                Payload::Font(f) => f,
                _ => FontId::NULL,
            },
            DEF_FAMILY => {
                let base = self.cur_chr;
                self.scan_four_bit_int();
                let family = self.cur_val.int() as u16;
                let sub = match base {
                    0 => FontSub::Text,
                    256 => FontSub::Script,
                    _ => FontSub::ScriptScript,
                };
                self.eqtb.math_font(sub, family)
            }
            _ => {
                self.print_err("Missing font identifier");
                self.help(&[
                    "I was looking for a control sequence whose",
                    "current meaning has been defined by \\font.",
                ]);
                self.back_error();
                FontId::NULL
            }
        };
        self.cur_val = crate::scan::ScannedValue::Font(f);
    }

    /// Assign one font parameter.  The write lands in the font's persistent
    /// `param_base` table (`pdftex.web:13505`), so every automatically
    /// expanded font that shares that table observes the new value.  A real
    /// TFM keeps its own table and is intentionally unaffected.
    pub(crate) fn set_font_param(&mut self, font: usize, param: usize, value: i32) {
        let table = self.fonts[font].param_table;
        let Some(table) = self.font_param_tables.get_mut(table.index()) else {
            debug_assert!(false, "font {font} has an unassigned parameter table");
            return;
        };
        if table.values.len() <= param {
            table.values.resize(param + 1, 0);
        }
        table.values[param] = value;
    }

    /// `find_font_dimen` (§575): scan `n` and a font identifier.  Returns the
    /// mutable `(font, parameter)` location, or `None` after reporting the
    /// `Font x has only n fontdimen parameters` error.
    pub fn find_font_dimen(&mut self, writing: bool) -> Option<(usize, usize)> {
        self.scan_int();
        let n = self.cur_val.int();
        self.scan_font_ident();
        let fi = self.cur_val.font().map(|f| f.0 as usize).unwrap_or(0);
        let last = self.fonts.len() - 1;
        let params = self.fonts[fi].param_count;

        if n <= 0 {
            self.font_dimen_error(fi);
            return None;
        }
        let n = n as usize;
        // §575 (`pdftex.web:13499-13504`): a write to space, stretch or
        // shrink drops only the named font's cached interword glue.  The
        // shared parameter table is not the cache identity, so other fonts
        // aliasing it keep their cached specification.  The source does this
        // before its bounds checks, hence before the assignment.
        if writing && (2..=4).contains(&n) {
            self.fonts[fi].font_glue = None;
        }
        if n > params {
            if fi < last {
                self.font_dimen_error(fi);
                return None;
            }
            // §575: only the last font may grow its parameter count.  The
            // new words belong to its persistent table, so aliases that
            // share it keep the same underlying words (their own advertised
            // `font_params` count stays unchanged, as in the source).
            let table = self.fonts[fi].param_table;
            if let Some(table) = self.font_param_tables.get_mut(table.index()) {
                if table.values.len() < n {
                    table.values.resize(n, 0);
                }
            } else {
                debug_assert!(false, "font {fi} has an unassigned parameter table");
                self.font_dimen_error(fi);
                return None;
            }
            self.fonts[fi].param_count = n;
        }
        Some((fi, n - 1))
    }

    fn font_dimen_error(&mut self, fi: usize) {
        let id_text = self.fonts[fi].id_text.clone();
        let n = self.fonts[fi].param_count;
        self.print_err("Font ");
        self.print_esc(&id_text);
        self.print_str(" has only ");
        self.print_int(n as i32);
        self.print_str(" fontdimen parameters");
        self.help(&[
            "To increase the number of font parameters, you must",
            "use \\fontdimen immediately after the \\font is loaded.",
        ]);
        self.error();
    }

    /// `start_font_error_message` (§562).
    fn start_font_error_message(&mut self, u: CsId, nom: &str, aire: &str, s: i32) {
        self.print_err("Font ");
        self.sprint_cs(u);
        self.print_char(b'=' as i32);
        self.print_str(aire);
        self.print_str(nom);
        if s >= 0 {
            self.print_str(" at ");
            self.print_scaled(s);
            self.print_str("pt");
        } else if s != -1000 {
            self.print_str(" scaled ");
            self.print_int(-s);
        }
    }

    pub(crate) fn report_font_error(
        &mut self,
        u: CsId,
        nom: &str,
        aire: &str,
        s: i32,
        err: TfmError,
    ) {
        self.start_font_error_message(u, nom, aire, s);
        self.print_str(err.message());
        self.help(&[
            "I wasn't able to read the size data for this font,",
            "so I will ignore the font specification.",
            "[Wizards can fix TFM files using TFtoPL/PLtoTF.]",
            "You might try inserting a different font spec;",
            "e.g., type `I\\font<same font id>=<substitute font name>'.",
        ]);
        self.error();
    }

    pub(crate) fn report_font_no_room(&mut self, u: CsId, nom: &str, aire: &str, s: i32) {
        self.start_font_error_message(u, nom, aire, s);
        self.print_str(" not loaded: Not enough room left");
        self.help(&[
            "I'm afraid I won't be able to make use of this font,",
            "because my memory for character-size data is too small.",
            "If you're really stuck, ask a wizard to enlarge me.",
            "Or maybe try `I\\font<same font id>=<name of loaded font>'.",
        ]);
        self.error();
    }

    /// §1254/§17834: `get_r_token` and the text of the frozen font
    /// identifier `t`.  Both `\font` and `\letterspacefont` use it.
    fn r_token_identifier_text(&mut self) -> (CsId, String) {
        self.get_r_token();
        let u = self.cur_cs;
        let t = if u.0 as usize >= HASH_BASE {
            String::from_utf8_lossy(&self.eqtb.name(u).unwrap_or_default()).into_owned()
        } else if u.0 as usize >= SINGLE_BASE {
            if u.0 as usize == NULL_CS {
                "FONT".to_string()
            } else {
                String::from_utf8_lossy(&[(u.0 as usize - SINGLE_BASE) as u8]).into_owned()
            }
        } else {
            format!("FONT{}", u.0 as usize - ACTIVE_BASE)
        };
        (u, t)
    }

    /// `new_font` (§1253-1258).
    pub fn new_font(&mut self, global: bool) {
        let (u, t) = self.r_token_identifier_text();

        // The identifier selects the null font until loading succeeds.
        self.assign_meaning(
            u,
            Meaning::new(SET_FONT, Payload::Font(FontId::NULL)),
            global,
        );
        self.scan_optional_equals();
        let file = self.scan_file_name();

        // §1256: the size specification.
        self.name_in_progress = true;
        let mut s: i32;
        if self.scan_keyword("at") {
            self.scan_normal_dimen();
            s = self.cur_val.int();
            if s <= 0 || s >= 0x0800_0000 {
                self.print_err("Improper `at' size (");
                self.print_scaled(s);
                self.print_str("pt), replaced by 10pt");
                self.help(&[
                    "I can only handle fonts at positive sizes that are",
                    "less than 2048pt, so I've changed what you said to 10pt.",
                ]);
                self.error();
                s = 10 * 65536;
            }
        } else if self.scan_keyword("scaled") {
            self.scan_int();
            let mag = self.cur_val.int();
            s = -mag;
            if mag <= 0 || mag > 32768 {
                self.print_err("Illegal magnification has been changed to 1000");
                self.help(&["The magnification ratio must be between 1 and 32768."]);
                self.int_error(mag);
                s = -1000;
            }
        } else {
            s = -1000;
        }
        self.name_in_progress = false;

        // §1260: reuse an already loaded font with the same file and size.
        // pdftex.ch modifies this block: a font whose `pdf_font_step` is
        // nonzero (i.e. one that has been expanded) is skipped, so a later
        // `\font` declaration always creates a fresh unexpanded font.
        let mut found: Option<FontId> = None;
        for (i, f) in self.fonts.iter().enumerate().skip(1) {
            if self
                .font_expand
                .get(FontId(i as u32))
                .map(|info| info.step != 0)
                .unwrap_or(false)
            {
                continue;
            }
            if f.name == file.name && f.area == file.area {
                let same = if s > 0 {
                    s == f.size
                } else {
                    f.size == xn_over_d(f.design_size as i64, -s as i64, 1000) as i32
                };
                if same {
                    found = Some(FontId(i as u32));
                    break;
                }
            }
        }

        let font = match found {
            Some(f) => f,
            None => match read_font_info_io(&mut self.host, &file.name, &file.area, s) {
                Ok(mut parsed) => {
                    let used: usize = self.fonts.iter().map(|f| f.words).sum();
                    if self.font_ptr().0 as usize == FONT_MAX
                        || used + parsed.info.words > FONT_MEM_SIZE
                    {
                        self.report_font_no_room(u, &file.name, &file.area, s);
                        FontId::NULL
                    } else {
                        parsed.info.hyphen_char = self.eqtb.int_par(DEFAULT_HYPHEN_CHAR_CODE);
                        parsed.info.skew_char = self.eqtb.int_par(DEFAULT_SKEW_CHAR_CODE);
                        parsed.info.id_text = t.clone();
                        self.install_parsed_font(parsed)
                    }
                }
                Err(err) => {
                    self.report_font_error(u, &file.name, &file.area, s, err);
                    FontId::NULL
                }
            },
        };

        // §1258 common ending: the frozen identifier's text is updated even
        // when loading failed and `font` is the null font.
        self.fonts[font.0 as usize].id_text = t.clone();
        self.eqtb.define_font_identifier(font, &t);
        self.assign_meaning(u, Meaning::new(SET_FONT, Payload::Font(font)), global);
    }

    // ---------------------------------------------------------------
    // pdfTeX letter spacing (`pdftex.web:17722-17840`).
    // ---------------------------------------------------------------

    /// `new_letterspaced_font` (`pdftex.web:17819-17840`): scan the user
    /// identifier, base font, tracking count and optional `nolig` keyword,
    /// then define the new virtual font.
    pub fn new_letterspaced_font(&mut self, global: bool) {
        let (u, t) = self.r_token_identifier_text();
        // The identifier names the null font until construction succeeds.
        self.assign_meaning(
            u,
            Meaning::new(SET_FONT, Payload::Font(FontId::NULL)),
            global,
        );
        self.scan_optional_equals();
        self.scan_font_ident();
        let base = self.cur_val.font().unwrap_or(FontId::NULL);
        self.scan_int();
        // `fix_int(cur_val,-1000,1000)` saturates, never rejects.
        let e = self.cur_val.int().clamp(-1000, 1000);
        let font = self.letter_space_font(u, base, e);
        // §17839 common ending: `font_id_text(f):=t` and the frozen eqtb
        // copy are direct writes, independent of grouping.
        self.fonts[font.0 as usize].id_text = t.clone();
        self.eqtb.define_font_identifier(font, &t);
        self.assign_meaning(u, Meaning::new(SET_FONT, Payload::Font(font)), global);
    }

    /// `letter_space_font` (`pdftex.web:17722-17817`).  A fresh TFM is read
    /// in the base's name at the base's size (the source passes an empty
    /// area), so the new font never aliases the base's mutable
    /// `fontdimen` table.  Every width word gains
    /// `round_xn_over_d(quad(new),e,1000)`; the virtual packet shifts the
    /// glyph by `round_xn_over_d(quad(base),e,2000)` on each side and the
    /// outer TFM width supplies the full advance.
    pub(crate) fn letter_space_font(&mut self, u: CsId, base: FontId, e: i32) -> FontId {
        let (name, size) = {
            let info = self.font(base);
            (info.name.clone(), info.size)
        };
        // `read_font_info(u,font_name[f],"",font_size[f])` allocates a fresh
        // internal font and parameter block; it does not reuse the base.
        let mut parsed = match read_font_info_io(&mut self.host, &name, "", size) {
            Ok(parsed) => parsed,
            Err(err) => {
                self.report_font_error(u, &name, "", size, err);
                return FontId::NULL;
            }
        };
        // `read_font_info`'s room check runs before `scan_keyword("nolig")`.
        let used: usize = self.fonts.iter().map(|font| font.words).sum();
        if self.font_ptr().0 as usize == FONT_MAX || used + parsed.info.words > FONT_MEM_SIZE {
            self.report_font_no_room(u, &name, "", size);
            return FontId::NULL;
        }
        // §13420: a real TFM gets the current default hyphen/skew chars,
        // not the base font's.
        parsed.info.hyphen_char = self.eqtb.int_par(DEFAULT_HYPHEN_CHAR_CODE);
        parsed.info.skew_char = self.eqtb.int_par(DEFAULT_SKEW_CHAR_CODE);
        if self.scan_keyword("nolig") {
            parsed.info.set_no_ligatures();
        }

        let base_quad = self.font_param(base, 6).unwrap_or(0);
        let mut quad = parsed.params.get(5).copied().unwrap_or(0);
        if quad == 0 && base_quad > 0 {
            if parsed.params.len() < 6 {
                parsed.params.resize(6, 0);
            }
            parsed.params[5] = base_quad;
            quad = base_quad;
        }
        if quad == 0 {
            self.pdf_warning_web(
                "\\letterspacefont",
                b"font has zero em size (\\fontdimen6)",
                true,
                true,
            );
        }
        let delta = round_xn_over_d(quad, e, 1000);
        for width in &mut parsed.info.widths {
            *width = width.wrapping_add(delta);
        }

        // Append `+<e>ls` / `-<e>ls`; the source prints no '+' for e<=0, so
        // zero tracking yields `cmr100ls`.
        let mut suffixed = parsed.info.name;
        if e > 0 {
            suffixed.push('+');
        }
        suffixed.push_str(&e.to_string());
        suffixed.push_str("ls");
        parsed.info.name = suffixed;

        let font = self.install_parsed_font(parsed);
        // `vf_i_fnts` points at the original physical/base font, so shipout
        // reuses its face, subset, Encoding and ToUnicode.  Only the outer
        // advance comes from the letterspaced TFM width table.
        let local = VfLocal {
            external: 0,
            font: base,
        };
        let packets = letterspace_packets(self.font(font), base_quad, e, size);
        self.pdf_vf.insert(
            font,
            ParsedVf {
                locals: vec![local],
                default_local: 0,
                packets,
            },
        );
        self.pdf_vf.set_kind(font, VfKind::Virtual);
        font
    }

    // ---------------------------------------------------------------
    // Printing (§261, §472).
    // ---------------------------------------------------------------

    /// `\fontname` / `select font ...`: the file name, with `at` when the
    /// size differs from the design size (§472, §1258).
    pub fn print_font_name(&mut self, f: FontId) {
        let (name, size, design) = {
            let info = self.font(f);
            (info.name.clone(), info.size, info.design_size)
        };
        self.print_str(&name);
        if size != design {
            self.print_str(" at ");
            self.print_scaled(size);
            self.print_str("pt");
        }
    }

    /// Print a font's user identifier with `print_esc` (§575 errors, §472).
    pub fn print_font_id_text(&mut self, f: FontId) {
        let text = self.font(f).id_text.clone();
        self.print_esc(&text);
    }

    /// pdfTeX `print_font_identifier` (`pdftex.web:4103`): short displays and
    /// box dumps name an expanded font by its base identifier followed by
    /// the signed expansion ratio, unless `\pdftracingfonts` asks for the
    /// expanded font name/size instead.
    pub fn print_font_identifier(&mut self, f: FontId) {
        let base = self
            .font_expand
            .get(f)
            .and_then(|info| info.blink)
            .unwrap_or(f);
        let text = self.font(base).id_text.clone();
        self.print_esc(&text);
        if self.eqtb.int_par(PDF_TRACING_FONTS_CODE) > 0 {
            self.print_str(" (");
            let (name, size, design) = {
                let info = self.font(f);
                (info.name.clone(), info.size, info.design_size)
            };
            self.print_str(&name);
            if size != design {
                self.print_char(b'@' as i32);
                self.print_scaled(size);
                self.print_str("pt");
            }
            self.print_char(b')' as i32);
        } else {
            let ratio = self
                .font_expand
                .get(f)
                .map(|info| info.expand_ratio)
                .unwrap_or(0);
            if ratio != 0 {
                self.print_str(" (");
                if ratio > 0 {
                    self.print_char(b'+' as i32);
                }
                self.print_int(ratio);
                self.print_char(b')' as i32);
            }
        }
    }
}

pub fn register(r: &mut Registry) {
    r.frozen(
        FROZEN_NULL_FONT,
        "nullfont",
        SET_FONT,
        FontId::NULL.0 as i32,
    );
    r.primitive("nullfont", SET_FONT, FontId::NULL.0 as i32);
    r.primitive("font", DEF_FONT, 0);
    r.primitive("letterspacefont", DEF_FONT, 1);
    r.primitive("fontdimen", ASSIGN_FONT_DIMEN, 0);
    r.primitive("hyphenchar", ASSIGN_FONT_INT, 0);
    r.primitive("skewchar", ASSIGN_FONT_INT, 1);
    r.primitive("lpcode", ASSIGN_FONT_INT, 2);
    r.primitive("rpcode", ASSIGN_FONT_INT, 3);
    r.primitive("efcode", ASSIGN_FONT_INT, 4);
    r.primitive("tagcode", ASSIGN_FONT_INT, 5);
    r.primitive("textfont", DEF_FAMILY, FontSub::Text.base());
    r.primitive("scriptfont", DEF_FAMILY, FontSub::Script.base());
    r.primitive("scriptscriptfont", DEF_FAMILY, FontSub::ScriptScript.base());
    r.primitive("fontname", CONVERT, 4);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packed_font_params_round_trip_and_check_payload_sizes() {
        use crate::dump::SliceBincodeReader;

        let mut sparse = vec![0; FONT_PARAM_BLOCK_WORDS * 4 + 1];
        sparse[0] = i32::MIN;
        *sparse.last_mut().unwrap() = i32::MAX;
        let tables = [
            FontParamTable { values: vec![] },
            FontParamTable {
                values: vec![7; FONT_PARAM_BLOCK_WORDS],
            },
            FontParamTable { values: sparse },
        ];
        let mut encoded = Vec::new();
        FontParamTable::write_format(&tables, &mut encoded).unwrap();
        assert!(encoded.len() < bincode::serialized_size(&tables[..]).unwrap() as usize);
        let parsed = FontParamTable::read_format(&mut SliceBincodeReader::new(&encoded)).unwrap();
        assert_eq!(parsed, tables);
        assert!(
            FontParamTable::read_format(&mut SliceBincodeReader::new(
                &encoded[..encoded.len() - 1]
            ))
            .is_err()
        );

        let mut oversized = bincode::serialize(&(1usize, FONT_MEM_SIZE + 1, true)).unwrap();
        assert!(matches!(
            *FontParamTable::read_format(&mut SliceBincodeReader::new(&oversized)).unwrap_err(),
            bincode::ErrorKind::SizeLimit,
        ));
        oversized[16] = 2;
        assert!(matches!(
            *FontParamTable::read_format(&mut SliceBincodeReader::new(&oversized)).unwrap_err(),
            bincode::ErrorKind::InvalidBoolEncoding(2),
        ));
    }

    fn size_word(value: u32) -> [u8; 4] {
        value.to_be_bytes()
    }

    /// A minimal TFM with one real character: lf=21 words.
    fn minimal_tfm() -> Vec<u8> {
        let lf: u16 = 6 + 2 + 1 + 2 + 1 + 1 + 1 + 0 + 0 + 0 + 7;
        let mut v = Vec::new();
        for n in [lf, 2, 1, 1, 2, 1, 1, 1, 0, 0, 0, 7] {
            v.extend_from_slice(&n.to_be_bytes());
        }
        v.extend_from_slice(&[0x12, 0x34, 0x56, 0x78]); // check sum
        v.extend_from_slice(&size_word(10 * 65536 << 4)); // design size
        // char 1: width index 1, no height/depth/italic.
        v.extend_from_slice(&[1, 0, 0, 0]);
        v.extend_from_slice(&size_word(0)); // width[0]
        v.extend_from_slice(&size_word(0x100000)); // width[1] = 1.0
        v.extend_from_slice(&size_word(0)); // height[0]
        v.extend_from_slice(&size_word(0)); // depth[0]
        v.extend_from_slice(&size_word(0)); // italic[0]
        v.extend_from_slice(&size_word(0)); // slant
        for _ in 1..7 {
            v.extend_from_slice(&size_word(0));
        }
        assert_eq!(v.len(), lf as usize * 4);
        v
    }

    #[test]
    fn parses_minimal_tfm_and_scales() {
        let f = parse_tfm(&minimal_tfm(), "test", "", -1000).unwrap();
        assert_eq!(f.info.design_size, 10 * 65536);
        assert_eq!(f.info.size, 10 * 65536);
        assert!(f.info.char_exists(1));
        assert!(!f.info.char_exists(0));
        assert_eq!(f.info.char_width(1), 10 * 65536);
        assert_eq!(f.params.len(), 7);
        assert_eq!(f.info.param_count, 7);
        assert_eq!(f.info.param_table, FontParamTableId::UNASSIGNED);
        assert_eq!(f.info.bchar, NON_CHAR);
    }

    #[test]
    fn scales_to_at_size() {
        let f = parse_tfm(&minimal_tfm(), "test", "", 12 * 65536).unwrap();
        assert_eq!(f.info.size, 12 * 65536);
        assert_eq!(f.info.char_width(1), 12 * 65536);
    }

    #[test]
    fn rejects_truncated_and_inconsistent_files() {
        let mut data = minimal_tfm();
        data.pop();
        assert_eq!(
            parse_tfm(&data, "test", "", -1000),
            Err(TfmError::BadMetric)
        );
        let mut data = minimal_tfm();
        data[0] = 1;
        assert_eq!(
            parse_tfm(&data, "test", "", -1000),
            Err(TfmError::BadMetric)
        );
    }

    #[test]
    fn tag_code_setter_and_getter_follow_pdftex_masks() {
        let mut info = FontInfo::null();
        info.bc = 1;
        info.ec = 255;
        info.widths = vec![1, 1];
        info.char_info = CharInfoStore::from(vec![CharInfo::default(); 256]);
        info.char_info.set(
            b'a',
            CharInfo {
                width_index: 1,
                tag: LIG_TAG,
                ..CharInfo::default()
            },
        );
        info.char_info.set(
            b'b',
            CharInfo {
                width_index: 1,
                tag: LIST_TAG,
                ..CharInfo::default()
            },
        );
        info.char_info.set(
            b'c',
            CharInfo {
                width_index: 1,
                tag: EXT_TAG,
                ..CharInfo::default()
            },
        );
        info.char_info.set(
            b'd',
            CharInfo {
                width_index: 1,
                tag: NO_TAG,
                ..CharInfo::default()
            },
        );
        assert_eq!(info.get_tag_code(b'a'), 1);
        assert_eq!(info.get_tag_code(b'b'), 2);
        assert_eq!(info.get_tag_code(b'c'), 4);
        assert_eq!(info.get_tag_code(b'd'), 0);
        // Missing/nonexistent characters are invalid, not tag 0.
        assert_eq!(info.get_tag_code(200), -1);
        assert_eq!(info.get_tag_code(0), -1);

        // Positive and zero values are no-ops.
        info.set_tag_code(b'a', 1);
        info.set_tag_code(b'a', 0);
        assert_eq!(info.get_tag_code(b'a'), 1);
        // -1 clears only a ligature tag.
        info.set_tag_code(b'a', -1);
        assert_eq!(info.get_tag_code(b'a'), 0);
        // -2 clears only a list tag.
        info.set_tag_code(b'b', -2);
        assert_eq!(info.get_tag_code(b'b'), 0);
        // -4 clears only an extensible tag.
        info.set_tag_code(b'c', -4);
        assert_eq!(info.get_tag_code(b'c'), 0);
        // Values below -7 clamp, so -100 still clears all three.
        for (c, tag) in [(b'a', LIG_TAG), (b'b', LIST_TAG), (b'c', EXT_TAG)] {
            info.char_info.with_mut(c, |info| info.tag = tag);
        }
        info.set_tag_code(b'a', -100);
        info.set_tag_code(b'b', -100);
        info.set_tag_code(b'c', -100);
        assert_eq!(info.get_tag_code(b'a'), 0);
        assert_eq!(info.get_tag_code(b'b'), 0);
        assert_eq!(info.get_tag_code(b'c'), 0);
        // Invalid characters and no-ops leave the word untouched.
        info.char_info.with_mut(b'd', |info| info.tag = LIG_TAG);
        info.set_tag_code(200, -7);
        assert_eq!(info.get_tag_code(200), -1);
        assert_eq!(info.get_tag_code(b'd'), 1);
    }

    #[test]
    fn no_ligatures_clears_only_ligature_tags() {
        let mut info = FontInfo::null();
        info.bc = 1;
        info.ec = 3;
        info.widths = vec![1, 1];
        info.char_info = CharInfoStore::from(vec![CharInfo::default(); 256]);
        info.char_info.set(
            1,
            CharInfo {
                width_index: 1,
                tag: LIG_TAG,
                ..CharInfo::default()
            },
        );
        info.char_info.set(
            2,
            CharInfo {
                width_index: 1,
                tag: LIST_TAG,
                ..CharInfo::default()
            },
        );
        info.char_info.set(
            3,
            CharInfo {
                width_index: 1,
                tag: EXT_TAG,
                ..CharInfo::default()
            },
        );
        info.set_no_ligatures();
        assert_eq!(info.get_tag_code(1), 0);
        assert_eq!(info.get_tag_code(2), 2);
        assert_eq!(info.get_tag_code(3), 4);
    }

    #[test]
    fn letterspace_packets_encode_half_tracking_and_high_codes() {
        let mut info = FontInfo::null();
        info.bc = b'A';
        info.ec = 200;
        info.widths = vec![0];
        info.char_info = CharInfoStore::from(vec![CharInfo::default(); 256]);
        // 10pt em, e=100 -> w = round(0.05em) = 32768sp; the four-byte
        // fix_word after RIGHT4 is 0x0000CCCC in the source's scheme.
        let packets = letterspace_packets(&info, 10 * 65536, 100, 10 * 65536);
        assert_eq!(
            packets[&b'A'].as_ref(),
            &[vf::RIGHT4, 0, 0, 204, 204, b'A', vf::RIGHT4, 0, 0, 204, 204]
        );
        assert_eq!(
            packets[&200].as_ref(),
            &[
                vf::RIGHT4,
                0,
                0,
                204,
                204,
                vf::SET1,
                200,
                vf::RIGHT4,
                0,
                0,
                204,
                204
            ]
        );
        // No packet outside [bc,ec].
        assert!(!packets.contains_key(&(b'A' - 1)));
    }

    #[test]
    fn lig_kern_instruction_indexes_match_tex_571() {
        // Kern steps use 256*(op_byte-128)+remainder.  The edge values are
        // op_byte=128 (index 0..255) and op_byte=255 (index 32512..32767).
        let base = LigKern {
            skip_byte: 0,
            next_char: b'A',
            op_byte: 128,
            remainder: 0,
        };
        assert_eq!(base.kern_index(), Some(0));
        assert_eq!(
            LigKern {
                op_byte: 128,
                remainder: 200,
                ..base
            }
            .kern_index(),
            Some(200)
        );
        assert_eq!(
            LigKern {
                op_byte: 129,
                remainder: 0,
                ..base
            }
            .kern_index(),
            Some(256)
        );
        assert_eq!(
            LigKern {
                op_byte: 255,
                remainder: 255,
                ..base
            }
            .kern_index(),
            Some(32767)
        );
        assert_eq!(
            LigKern {
                op_byte: 0,
                remainder: 200,
                ..base
            }
            .kern_index(),
            None
        );

        // skip_byte=128 is the STOP flag, not a relocation; 129..255
        // relocate to 256*op_byte+remainder within `lig_kern`.
        assert_eq!(
            LigKern {
                skip_byte: 128,
                ..base
            }
            .restart_index(),
            None
        );
        assert_eq!(
            LigKern {
                skip_byte: 129,
                op_byte: 0,
                remainder: 7,
                ..base
            }
            .restart_index(),
            Some(7)
        );
        assert_eq!(
            LigKern {
                skip_byte: 255,
                op_byte: 2,
                remainder: 3,
                ..base
            }
            .restart_index(),
            Some(515)
        );
    }
}
